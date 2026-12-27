mod bind;
mod bind_rust;
mod idl;
mod policy;
pub(crate) mod symbols;
mod syntax;

use crate::{Envelope, Error, Result, cbor::Encoder, encode_unsigned, linkage::Imports};
use idl::{Protection, Role, Schema, Type, role_name};
use policy::{Function, Instruction, Literal};
use std::collections::BTreeMap;
use syntax::{Tokens, valid_qualified};

pub use bind::bind_c;
pub use bind_rust::bind_rust;

pub struct Source<'a> {
    pub name: &'a str,
    pub text: &'a str,
}

pub fn compile(
    module: &str,
    version: &str,
    idl: &[Source<'_>],
    sources: &[Source<'_>],
) -> Result<Vec<u8>> {
    compile_with_imports(module, version, idl, sources, &[])
}

pub fn compile_with_imports(
    module: &str,
    version: &str,
    idl: &[Source<'_>],
    sources: &[Source<'_>],
    artifacts: &[&[u8]],
) -> Result<Vec<u8>> {
    if !valid_qualified(module) || module == "::ea" || module.starts_with("::ea::") {
        return Err(Error::Source(
            "module must be fully qualified and outside ::ea".into(),
        ));
    }
    let version = version
        .split('.')
        .map(|part| {
            if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(Error::Source(
                    "module version must have three unsigned u16 components".into(),
                ));
            }
            part.parse::<u16>()
                .map_err(|_| Error::Source("module version component exceeds u16".into()))
        })
        .collect::<Result<Vec<_>>>()?;
    let [major, minor, patch] = version.as_slice() else {
        return Err(Error::Source(
            "module version must have three unsigned u16 components".into(),
        ));
    };

    let size = idl
        .iter()
        .chain(sources)
        .try_fold(0usize, |size, source| size.checked_add(source.text.len()));
    if size.is_none_or(|size| size > 4 * 1024 * 1024) || idl.len() + sources.len() > 64 {
        return Err(Error::Limit);
    }
    let imports = Imports::read(artifacts)?;
    let mut schema = read_schema(module, idl, &imports)?;
    if schema.policies.is_empty() && schema.operations.is_empty() {
        check_shared_values(module, &schema, &imports, sources)?;
    }
    let entries = schema.entries()?;
    if entries.len() > 4096 {
        return Err(Error::Limit);
    }
    // 要求キーは評価専用。IDL の引数や永続属性の型解決後に追加する。
    schema
        .types
        .insert(idl::OBJECT_REF.into(), Type::CoreRef(11));
    schema
        .types
        .insert(idl::RESOURCE_REF.into(), Type::CoreRef(12));
    schema.types.insert(
        idl::REQUEST_KEY.into(),
        Type::Record {
            fields: vec![
                ("scope".into(), idl::OBJECT_REF.into()),
                ("serial".into(), idl::U64.into()),
            ],
            protection: None,
        },
    );
    let mut functions = BTreeMap::new();
    for source in sources {
        let tokens = Tokens::new(
            source.name,
            source.text,
            &["<effect.h>", "\"effect.h\"", "<stdint.h>", "<stdbool.h>"],
        )?;
        policy::parse(tokens, &schema, &entries, &mut functions)?;
    }
    for name in entries.keys() {
        if !functions.contains_key(name) {
            return Err(Error::Source(format!("missing C policy function {name}")));
        }
    }
    policy::check_calls(&functions)?;
    // 既存モジュールの型番号と署名対象は変えない。
    if !functions.values().any(|f| {
        f.code
            .iter()
            .any(|op| matches!(op, Instruction::Host(1 | 6..=8, _)))
            || f.locals
                .iter()
                .any(|ty| ty == idl::REQUEST_KEY || ty == idl::OBJECT_REF)
    }) {
        for name in [idl::OBJECT_REF, idl::RESOURCE_REF, idl::REQUEST_KEY] {
            schema.types.remove(name);
        }
    }
    let artifact = encode_module(
        module,
        [*major, *minor, *patch],
        &schema,
        &functions,
        &imports,
    )?;
    imports.check_subject(&Envelope::parse(&artifact)?)?;
    Ok(artifact)
}

// 第34.9節の共有型。実行コードも保護対象の定義も持たない。
fn check_shared_values(
    module: &str,
    schema: &Schema,
    imports: &Imports<'_>,
    sources: &[Source<'_>],
) -> Result<()> {
    let mut defined = false;
    for (name, ty) in &schema.types {
        if name.starts_with("::ea::") {
            continue;
        }
        if !matches!(
            ty,
            Type::Enum(_)
                | Type::Array { .. }
                | Type::Record {
                    protection: None,
                    ..
                }
        ) {
            return Err(Error::Source(format!("expected shared value type: {name}")));
        }
        defined |= imports.module_of(name, module) == Some(module);
    }
    if !defined || !sources.is_empty() {
        return Err(Error::Source(
            "a type-only module must define values without C sources".into(),
        ));
    }
    Ok(())
}

fn read_schema(module: &str, sources: &[Source<'_>], imports: &Imports<'_>) -> Result<Schema> {
    let mut schema = Schema::new();
    for source in sources {
        schema.parse(
            Tokens::new(
                source.name,
                source.text,
                &["\"effect.idl\"", "<effect.idl>"],
            )?,
            module,
        )?;
    }
    if imports.pins().len() != 0 {
        schema.link_imports(module, imports)?;
    }
    schema.resolve()?;
    Ok(schema)
}

fn encode_module(
    module: &str,
    version: [u16; 3],
    schema: &Schema,
    functions: &BTreeMap<String, Function>,
    imports: &Imports<'_>,
) -> Result<Vec<u8>> {
    let types: BTreeMap<_, _> = schema
        .types
        .keys()
        .enumerate()
        .map(|(id, key)| (key.as_str(), id))
        .collect();
    let function_ids: BTreeMap<_, _> = functions
        .keys()
        .enumerate()
        .map(|(id, key)| (key.as_str(), id))
        .collect();
    let mut out = Encoder::default();
    out.array(9);
    out.text(module);
    out.array(3);
    for value in version {
        out.uint(value);
    }
    let pins = imports.pins();
    out.array(pins.len());
    for (name, pin) in pins {
        out.array(3);
        out.text(name);
        out.array(3);
        for value in pin.version {
            out.uint(value);
        }
        out.bytes(&pin.hash);
    }
    out.array(schema.types.len());
    for (name, kind) in &schema.types {
        out.array(2);
        out.text(name);
        match kind {
            Type::Integer { bits, signed } => {
                out.array(3);
                out.uint(0);
                out.uint(*bits);
                out.boolean(*signed);
            }
            Type::Bool => {
                out.array(1);
                out.uint(1);
            }
            Type::Enum(entries) => {
                out.array(2);
                out.uint(2);
                out.array(entries.len());
                for (name, value) in entries {
                    out.array(2);
                    out.text(name);
                    out.uint(*value);
                }
            }
            Type::Record { fields, protection } => {
                let (size, tag) = match protection {
                    None => (2, 3),
                    Some(Protection::Object { .. }) => (4, 6),
                    Some(Protection::Relation { .. }) => (6, 7),
                    Some(Protection::MemoryResource) => (3, 8),
                    Some(Protection::ResourceAlias(_)) => (3, 9),
                };
                out.array(size);
                out.uint(tag);
                out.array(fields.len());
                for (name, kind) in fields {
                    out.array(2);
                    out.text(name);
                    out.text(kind);
                }
                match protection {
                    None => {}
                    Some(Protection::Object {
                        lifecycle,
                        references,
                    }) => {
                        out.uint(*lifecycle);
                        out.array(references.len());
                        for (index, field) in references {
                            out.array(6);
                            out.uint(*index);
                            out.uint(u64::from(field.owner));
                            out.uint(u64::from(field.strong));
                            out.boolean(field.dependency);
                            out.uint(u64::from(field.owner_input));
                            out.uint(u64::from(field.revoke_owner));
                        }
                    }
                    Some(Protection::MemoryResource) => out.uint(0),
                    Some(Protection::ResourceAlias(target)) => out.text(target),
                    Some(Protection::Relation {
                        endpoints,
                        strong,
                        dependency,
                    }) => {
                        out.text(&endpoints[0]);
                        out.text(&endpoints[1]);
                        out.uint(u64::from(*strong));
                        out.boolean(*dependency);
                    }
                }
            }
            Type::Array { element, length } => {
                out.array(3);
                out.uint(4);
                out.text(element);
                out.uint(*length);
            }
            Type::Reference(target) | Type::ResourceRef(target) | Type::Edge(target) => {
                out.array(3);
                out.uint(5);
                out.text(target);
                out.uint(match kind {
                    Type::Edge(_) => 2,
                    Type::ResourceRef(_) => 1,
                    _ => 0,
                });
            }
            Type::CoreRef(tag) => {
                out.array(1);
                out.uint(*tag);
            }
            Type::Handle(kind) => {
                out.array(3);
                out.uint(10);
                out.uint(*kind);
                out.nil();
            }
        }
    }
    out.array(functions.len());
    for (name, function) in functions {
        out.array(5);
        out.text(name);
        for slots in [&function.params, &function.locals] {
            out.array(slots.len());
            for kind in slots {
                out.uint(types[kind.as_str()]);
            }
        }
        out.uint(types[function.result.as_str()]);
        out.array(function.code.len());
        for item in &function.code {
            match item {
                Instruction::Simple(op) => {
                    out.array(1);
                    out.uint(*op);
                }
                Instruction::Index(op, index) => {
                    out.array(2);
                    out.uint(*op);
                    out.uint(*index);
                }
                Instruction::Typed(op, kind) => {
                    out.array(2);
                    out.uint(*op);
                    out.uint(types[kind.as_str()]);
                }
                Instruction::Field(op, kind, field) => {
                    out.array(3);
                    out.uint(*op);
                    out.uint(types[kind.as_str()]);
                    out.uint(*field);
                }
                Instruction::Constant(kind, value) => {
                    out.array(3);
                    out.uint(0x01);
                    out.uint(types[kind.as_str()]);
                    match value {
                        Literal::Unsigned(value) => out.uint(*value),
                        Literal::Bool(value) => out.boolean(*value),
                        Literal::Null => out.nil(),
                    }
                }
                Instruction::Host(id, kind) => {
                    out.array(3);
                    out.uint(0x34);
                    out.uint(*id);
                    if let Some(kind) = kind {
                        // 現在の実資源提供元はメモリのみ。両辺の型を明示する。
                        let count = if *id == 16 { 2 } else { 1 };
                        out.array(count);
                        for _ in 0..count {
                            out.uint(types[kind.as_str()]);
                        }
                    } else {
                        out.array(0);
                    }
                }
            }
        }
    }
    out.array(schema.operations.len());
    for (name, operation) in &schema.operations {
        out.array(12);
        out.text(name);
        out.uint(1); // Initial public contract version.
        out.uint(u8::from(operation.query.is_some()));
        out.uint(types[operation.request.as_str()]);
        if let Some(query) = &operation.query {
            out.uint(types[query.value.as_str()]);
        } else {
            out.nil();
        }
        out.uint(operation.modes);
        out.uint(function_ids[role_name(name, "authorize").as_str()]);
        let (action, _) = operation.action();
        out.uint(function_ids[role_name(name, action).as_str()]);
        for list in [&operation.reads, &operation.writes] {
            out.array(list.len());
            for name in list {
                out.uint(types[name.as_str()]);
            }
        }
        out.nil();
        out.array(2);
        for value in operation
            .query
            .as_ref()
            .map_or([0, 0], |query| query.budget)
        {
            out.uint(value);
        }
    }
    let constraints = schema
        .policies
        .values()
        .filter(|policy| policy.target.is_some())
        .count();
    out.array(constraints);
    for (name, policy) in schema
        .policies
        .iter()
        .filter(|(_, policy)| policy.target.is_some())
    {
        out.array(5);
        out.text(name);
        out.uint(if policy.role == Role::ResourceConstraint {
            0
        } else {
            1
        });
        out.text(policy.target.as_deref().unwrap());
        out.uint(function_ids[role_name(name, "constraint").as_str()]);
        out.array(policy.reads.len());
        for name in &policy.reads {
            out.uint(types[name.as_str()]);
        }
    }
    out.array(schema.policies.len() - constraints);
    for (name, policy) in schema
        .policies
        .iter()
        .filter(|(_, policy)| policy.role == Role::Invariant)
    {
        out.array(3);
        out.text(name);
        out.uint(function_ids[role_name(name, "invariant").as_str()]);
        out.array(policy.reads.len());
        for name in &policy.reads {
            out.uint(types[name.as_str()]);
        }
    }
    out.array(0);
    encode_unsigned(&out.finish())
}
