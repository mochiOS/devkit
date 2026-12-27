use super::syntax::{Kind, Tokens, integer, reserved_c_name, valid_qualified};
use crate::{Error, Result, cbor::Array, linkage::Imports};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const POLICY: &str = "::ea::PolicyResult";
pub(super) const STATUS: &str = "::ea::ApiStatus";
pub(super) const REQUEST_KEY: &str = "::ea::RequestKey";
pub(super) const OBJECT_REF: &str = "::ea::ObjectRef";
pub(super) const RESOURCE_REF: &str = "::ea::ResourceRef";
pub(super) const MODE: &str = "::ea::RequestMode";
pub(super) const CONTEXT: &str = "::ea::Context";
pub(super) const VIEW: &str = "::ea::View";
pub(super) const TRANSITION: &str = "::ea::Transition";
pub(super) const BOOL: &str = "::ea::Bool";
pub(super) const I32: &str = "::ea::I32";
pub(super) const U32: &str = "::ea::U32";
pub(super) const I64: &str = "::ea::I64";
pub(super) const U64: &str = "::ea::U64";

#[derive(Clone, Debug)]
pub(super) struct ReferenceField {
    pub owner: bool,
    pub strong: bool,
    pub dependency: bool,
    pub owner_input: bool,
    pub revoke_owner: bool,
}

#[derive(Clone, Debug)]
pub(super) enum Protection {
    MemoryResource,
    ResourceAlias(String),
    Object {
        lifecycle: u8,
        references: BTreeMap<usize, ReferenceField>,
    },
    Relation {
        endpoints: [String; 2],
        strong: bool,
        dependency: bool,
    },
}

#[derive(Clone, Debug)]
pub(super) enum Type {
    Integer {
        bits: u8,
        signed: bool,
    },
    Bool,
    Enum(Vec<(String, u32)>),
    Record {
        fields: Vec<(String, String)>,
        protection: Option<Protection>,
    },
    Array {
        element: String,
        length: usize,
    },
    Reference(String),
    ResourceRef(String),
    Edge(String),
    Handle(u8),
    CoreRef(u8),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Authorize,
    Transition,
    Query,
    ResourceConstraint,
    OperationConstraint,
    Invariant,
}

#[derive(Default)]
pub(super) struct Schema {
    pub types: BTreeMap<String, Type>,
    pub operations: BTreeMap<String, Operation>,
    pub policies: BTreeMap<String, Policy>,
}

pub(super) struct Operation {
    pub request: String,
    pub reads: BTreeSet<String>,
    pub writes: BTreeSet<String>,
    pub modes: u8,
    pub query: Option<Query>,
}

pub(super) struct Query {
    pub value: String,
    pub budget: [u64; 2],
}

pub(super) struct Policy {
    pub role: Role,
    pub target: Option<String>,
    pub reads: BTreeSet<String>,
}

pub(super) struct Entry {
    pub role: Role,
    pub has_candidate: bool,
    pub request: Option<String>,
    pub reads: BTreeSet<String>,
    pub writes: BTreeSet<String>,
    pub output: Option<QueryOutput>,
}

pub(super) struct QueryOutput {
    pub value: String,
    pub result: String,
}

type Annotation = (String, Vec<Argument>);

struct Argument {
    key: Option<String>,
    kind: Kind,
    value: String,
}

impl Schema {
    pub fn new() -> Self {
        let mut schema = Self::default();
        for bits in [8, 16, 32, 64] {
            for (prefix, signed) in [('U', false), ('I', true)] {
                schema.types.insert(
                    format!("::ea::{prefix}{bits}"),
                    Type::Integer { bits, signed },
                );
            }
        }
        schema.types.insert(BOOL.into(), Type::Bool);
        for (name, kind) in [(CONTEXT, 0), (VIEW, 1), (TRANSITION, 2)] {
            schema.types.insert(name.into(), Type::Handle(kind));
        }
        for (name, names) in [
            (
                POLICY,
                &[
                    "POLICY_PASS",
                    "POLICY_REJECT",
                    "POLICY_ERROR",
                    "POLICY_LIMIT_EXCEEDED",
                ][..],
            ),
            (
                STATUS,
                &[
                    "API_OK",
                    "API_NOT_FOUND",
                    "API_INVALID",
                    "API_OUT_OF_RANGE",
                    "API_ERROR",
                    "API_LIMIT_EXCEEDED",
                    "API_UNRESOLVED_RESOURCE",
                ],
            ),
            (MODE, &["SELF", "DELEGATED"]),
        ] {
            schema.types.insert(
                name.into(),
                Type::Enum(
                    names
                        .iter()
                        .enumerate()
                        .map(|(value, name)| ((*name).into(), value as u32))
                        .collect(),
                ),
            );
        }
        schema
    }

    pub fn parse(&mut self, mut tokens: Tokens<'_>, owner: &str) -> Result<()> {
        self.scope(&mut tokens, owner, "", 0)?;
        if tokens.peek().kind != Kind::End {
            return Err(tokens.error("expected another module or end of IDL"));
        }
        Ok(())
    }

    fn scope(
        &mut self,
        tokens: &mut Tokens<'_>,
        owner: &str,
        scope: &str,
        depth: usize,
    ) -> Result<()> {
        if depth >= 32 {
            return Err(Error::Limit);
        }
        while tokens.peek().kind != Kind::End && !tokens.at("}") {
            let attrs = annotations(tokens)?;
            let declaration = tokens.identifier()?;
            if declaration == "typedef" {
                no_annotations(tokens, &attrs)?;
                let element = tokens.qualified()?;
                let name = format!("{scope}::{}", tokens.identifier()?);
                if !valid_qualified(&name) || !member_of(&name, owner) {
                    return Err(tokens.error("invalid array name or module"));
                }
                tokens.expect("[")?;
                if tokens.peek().kind != Kind::Number {
                    return Err(tokens.error("expected a fixed array length"));
                }
                let length = integer(tokens.peek().text)
                    .filter(|n| (1..=65536).contains(n))
                    .ok_or_else(|| tokens.error("expected a positive fixed array length"))?;
                tokens.next();
                tokens.expect("]")?;
                tokens.expect(";")?;
                self.add_type(
                    tokens,
                    name,
                    Type::Array {
                        element,
                        length: length as usize,
                    },
                )?;
                continue;
            }
            let name = format!("{scope}::{}", tokens.identifier()?);
            if !valid_qualified(&name) {
                return Err(tokens.error("invalid qualified IDL name"));
            }
            if declaration == "module" {
                no_annotations(tokens, &attrs)?;
                if name != owner && !member_of(&name, owner) && !member_of(owner, &name) {
                    return Err(tokens.error("IDL module must belong to --module"));
                }
                tokens.expect("{")?;
                self.scope(tokens, owner, &name, depth + 1)?;
                tokens.expect("}")?;
            } else {
                if scope != owner && !member_of(scope, owner) {
                    return Err(tokens.error("declaration is outside the selected EA module"));
                }
                tokens.expect("{")?;
                match declaration {
                    "struct" => {
                        let mut fields = Vec::new();
                        let mut references = BTreeMap::new();
                        let mut names = BTreeSet::new();
                        while !tokens.at("}") {
                            let field_attrs = annotations(tokens)?;
                            if !field_attrs.is_empty() {
                                references
                                    .insert(fields.len(), reference_field(tokens, &field_attrs)?);
                            }
                            let kind = tokens.qualified()?;
                            let field = tokens.identifier()?;
                            if reserved_c_name(field) || !names.insert(field.to_ascii_lowercase()) {
                                return Err(
                                    tokens.error("reserved, duplicate, or case-colliding field")
                                );
                            }
                            tokens.expect(";")?;
                            fields.push((field.into(), kind));
                        }
                        let kind = structure(tokens, attrs, fields, references)?;
                        self.add_type(tokens, name, kind)?;
                    }
                    "enum" => {
                        no_annotations(tokens, &attrs)?;
                        let mut entries = Vec::new();
                        let mut names = BTreeSet::new();
                        loop {
                            let value = tokens.identifier()?;
                            if !names.insert(value.to_ascii_lowercase()) {
                                return Err(tokens.error("duplicate or case-colliding enum member"));
                            }
                            entries.push((value.into(), entries.len() as u32));
                            if !tokens.eat(",") {
                                break;
                            }
                        }
                        self.add_type(tokens, name, Type::Enum(entries))?;
                    }
                    "interface" => {
                        no_annotations(tokens, &attrs)?;
                        while !tokens.at("}") {
                            self.parse_operation(tokens, &name)?;
                        }
                    }
                    _ => return Err(tokens.error("unsupported IDL declaration")),
                }
                tokens.expect("}")?;
            }
            tokens.expect(";")?;
        }
        Ok(())
    }

    fn add_type(&mut self, tokens: &Tokens<'_>, name: String, kind: Type) -> Result<()> {
        if self.types.contains_key(&name) {
            return Err(tokens.error("duplicate IDL type"));
        }
        // 関係ごとに独立した参照型を作り、他の辺やオブジェクトとの混用を防ぐ。
        if let Type::Record {
            protection: Some(Protection::Relation { .. } | Protection::ResourceAlias(_)),
            ..
        } = &kind
        {
            let reference = format!("{name}Ref");
            if !valid_qualified(&reference) || self.types.contains_key(&reference) {
                return Err(tokens.error("invalid or duplicate relation reference name"));
            }
            self.types.insert(reference, Type::Edge(name.clone()));
        }
        self.types.insert(name, kind);
        Ok(())
    }

    fn parse_operation(&mut self, tokens: &mut Tokens<'_>, interface: &str) -> Result<()> {
        let attrs = annotations(tokens)?;
        let return_type = tokens.qualified()?;
        let name = format!("{interface}::{}", tokens.identifier()?);
        if !valid_qualified(&name)
            || self.operations.contains_key(&name)
            || self.policies.contains_key(&name)
        {
            return Err(tokens.error("invalid or duplicate IDL operation name"));
        }
        tokens.expect("(")?;
        let mut arg_types = Vec::new();
        let mut arg_names = BTreeSet::new();
        while !tokens.eat(")") {
            tokens.expect("in")?;
            arg_types.push(tokens.qualified()?);
            if !arg_names.insert(tokens.identifier()?.to_ascii_lowercase()) {
                return Err(tokens.error("duplicate or case-colliding operation argument"));
            }
            if tokens.eat(")") {
                break;
            }
            tokens.expect(",")?;
        }
        tokens.expect(";")?;

        let mut reads = BTreeSet::new();
        let mut writes = BTreeSet::new();
        let mut modes = None;
        let mut budget = None;
        let mut role = None;
        for (annotation, args) in attrs {
            match annotation.as_str() {
                "reads" => access(tokens, &args, &mut reads)?,
                "writes" => access(tokens, &args, &mut writes)?,
                "modes" if modes.is_none() => {
                    let value = arg(tokens, &args, "mask", Kind::Number)?;
                    modes = Some(
                        integer(value)
                            .filter(|value| (1..=3).contains(value))
                            .ok_or_else(|| tokens.error("invalid operation mode mask"))?
                            as u8,
                    );
                }
                "return_budget" if budget.is_none() => budget = Some(return_budget(tokens, &args)?),
                "effect" | "query" | "invariant" if args.is_empty() && role.is_none() => {
                    role = Some((annotation, None));
                }
                "resource_constraint" | "operation_constraint" if role.is_none() => {
                    let name = arg(tokens, &args, "target", Kind::String)?;
                    if !valid_qualified(name) {
                        return Err(tokens.error("constraint target must be fully qualified"));
                    }
                    role = Some((annotation, Some(name.to_owned())));
                }
                _ => {
                    return Err(tokens.error(&format!("unsupported or repeated @ea::{annotation}")));
                }
            }
        }
        let (role, target) = role.ok_or_else(|| tokens.error("missing EA operation role"))?;
        if matches!(role.as_str(), "effect" | "query") {
            let query = if role == "query" {
                if !writes.is_empty() {
                    return Err(tokens.error("Query cannot declare writes"));
                }
                let budget = budget
                    .ok_or_else(|| tokens.error("Query requires a positive return budget"))?;
                Some(Query {
                    value: return_type,
                    budget,
                })
            } else {
                if !core_spelling(&return_type, "OperationResult") || budget.is_some() {
                    return Err(tokens.error("Effect without a value must return ea::OperationResult and omit return_budget"));
                }
                None
            };
            if arg_types
                .first()
                .is_some_and(|name| core_spelling(name, "RequestKey"))
            {
                arg_types.remove(0);
            }
            let request = match arg_types.as_slice() {
                [] => {
                    let empty = format!("{name}::Request");
                    self.add_type(
                        tokens,
                        empty.clone(),
                        Type::Record {
                            fields: Vec::new(),
                            protection: None,
                        },
                    )?;
                    empty
                }
                [request] => request.clone(),
                _ => return Err(tokens.error("operation has more than one request argument")),
            };
            self.operations.insert(
                name,
                Operation {
                    request,
                    reads,
                    writes,
                    modes: modes.unwrap_or(1),
                    query,
                },
            );
        } else {
            if !core_spelling(&return_type, "PolicyResult")
                || !arg_types.is_empty()
                || !writes.is_empty()
                || modes.is_some()
                || budget.is_some()
            {
                return Err(
                    tokens.error("invalid annotation or signature for a policy declaration")
                );
            }
            let role = match role.as_str() {
                "invariant" => Role::Invariant,
                "resource_constraint" => Role::ResourceConstraint,
                "operation_constraint" => Role::OperationConstraint,
                _ => unreachable!(),
            };
            self.policies.insert(
                name,
                Policy {
                    role,
                    target,
                    reads,
                },
            );
        }
        Ok(())
    }

    pub fn link_imports(&mut self, module: &str, imports: &Imports<'_>) -> Result<()> {
        imports.require_distinct_subject(module)?;
        for name in self.operations.keys().chain(self.policies.keys()) {
            if imports.module_of(name, module) != Some(module) {
                return Err(Error::Source(format!(
                    "operation {name} belongs to an imported namespace"
                )));
            }
        }
        let mut names: BTreeSet<_> = self.types.keys().cloned().collect();
        names.extend(imports.names(module).map(str::to_owned));
        let mut pending = BTreeSet::new();
        for (name, kind) in &self.types {
            if name.starts_with("::ea::") {
                continue;
            }
            if imports.module_of(name, module) != Some(module) {
                return Err(Error::Source(format!(
                    "type {name} belongs to an imported namespace"
                )));
            }
            for dependency in kind.dependencies() {
                pending.insert(resolve(&names, name, dependency)?);
            }
        }
        for (name, operation) in &self.operations {
            pending.insert(resolve(&names, name, &operation.request)?);
            if let Some(query) = &operation.query {
                pending.insert(resolve(&names, name, &query.value)?);
            }
            pending.extend(operation.reads.iter().chain(&operation.writes).cloned());
        }
        for (name, policy) in &self.policies {
            if policy.role == Role::ResourceConstraint
                && policy
                    .target
                    .as_ref()
                    .is_some_and(|target| imports.module_of(target, module) != Some(module))
            {
                return Err(Error::Source(format!(
                    "resource constraint {name} must target a local type"
                )));
            }
            pending.extend(policy.reads.iter().cloned());
        }
        while let Some(name) = pending.pop_first() {
            if self.types.contains_key(&name) {
                continue;
            }
            let kind = imported_type(&name, imports.descriptor(&name, module)?)?;
            if let Type::Record {
                protection:
                    Some(
                        Protection::Relation { .. }
                        | Protection::MemoryResource
                        | Protection::ResourceAlias(_),
                    ),
                ..
            } = &kind
            {
                pending.insert(format!("{name}Ref"));
            }
            pending.extend(kind.dependencies().cloned());
            self.types.insert(name, kind);
        }
        // 関係の端点と単独の保護対象は、どちらも定義元の参照型で操作する。
        // 対象を読み込んだ後に照合し、未使用の型や他モジュールの別名は取り込まない。
        if !self.types.values().any(Type::is_object) {
            return Ok(());
        }

        for name in imports.names(module) {
            let descriptor = imports.descriptor(name, module)?;
            let Ok([tag, target, kind]) = descriptor.fields() else {
                continue;
            };
            if tag.uint()? != 5 || kind.uint()? != 0 {
                continue;
            }
            let target = target.text()?;
            if imports.module_of(target, module) != imports.module_of(name, module) {
                continue;
            }
            if self.types.get(target).is_some_and(Type::is_object) {
                self.types
                    .insert(name.to_owned(), Type::Reference(target.to_owned()));
            }
        }
        Ok(())
    }

    pub fn reference_to(&self, target: &str) -> Result<&str> {
        let mut wrappers = self.types.iter().filter_map(|(name, ty)| {
            matches!(ty, Type::Reference(object) | Type::ResourceRef(object) if object == target).then_some(name.as_str())
        });
        match (wrappers.next(), wrappers.next()) {
            (Some(name), None) => Ok(name),
            _ => Err(Error::Source(format!(
                "relation endpoint {target} requires one typed reference wrapper"
            ))),
        }
    }

    // 評価専用の参照は要求や永続属性に格納しない。
    pub fn resource_ref(&self, ty: &Type) -> bool {
        match ty {
            Type::ResourceRef(_) => true,
            Type::Edge(name) => matches!(
                self.types.get(name),
                Some(Type::Record {
                    protection: Some(Protection::ResourceAlias(_)),
                    ..
                })
            ),
            _ => false,
        }
    }

    fn allows_embedding(&self, name: &str) -> bool {
        let ty = &self.types[name];
        !self.resource_ref(ty)
            && !matches!(
                ty,
                Type::Record {
                    protection: Some(_),
                    ..
                }
            )
    }

    pub fn resolve(&mut self) -> Result<()> {
        let names: BTreeSet<_> = self.types.keys().cloned().collect();
        let mut c_names = BTreeSet::new();
        for (name, kind) in &mut self.types {
            if !c_names.insert(c_prefix(name).to_ascii_lowercase()) {
                return Err(Error::Source(format!("C binding name collides for {name}")));
            }
            match kind {
                Type::Record { fields, .. } => {
                    for (_, field_type) in fields {
                        *field_type = resolve(&names, name, field_type)?;
                    }
                }
                Type::Array {
                    element: target, ..
                }
                | Type::ResourceRef(target)
                | Type::Edge(target)
                | Type::Reference(target) => *target = resolve(&names, name, target)?,
                _ => {}
            }
        }
        let mut sizes = BTreeMap::new();
        for (name, kind) in &self.types {
            if let Type::Record {
                fields,
                protection: Some(Protection::ResourceAlias(target)),
            } = kind
            {
                let reference = self.reference_to(target)?;
                let expected = [
                    ("source_ref", reference),
                    ("target_ref", reference),
                    ("source_offset", U64),
                    ("target_offset", U64),
                    ("length", U64),
                ];
                if !matches!(self.types[reference], Type::ResourceRef(_))
                    || !fields
                        .iter()
                        .map(|(field, ty)| (field.as_str(), ty.as_str()))
                        .eq(expected)
                {
                    return Err(Error::Source(format!("invalid resource alias {name}")));
                }
            }
            if let Type::ResourceRef(target) = kind
                && (!matches!(
                    self.types.get(target),
                    Some(Type::Record {
                        protection: Some(Protection::MemoryResource),
                        ..
                    })
                ) || name != &format!("{target}Ref"))
            {
                return Err(Error::Source(format!("invalid resource reference {name}")));
            }
            if let Type::Edge(target) = kind
                && (!matches!(
                    self.types.get(target),
                    Some(Type::Record {
                        protection: Some(
                            Protection::Relation { .. } | Protection::ResourceAlias(_)
                        ),
                        ..
                    })
                ) || name != &format!("{target}Ref"))
            {
                return Err(Error::Source(format!("invalid edge reference {name}")));
            }
            let targets = match kind {
                Type::Reference(target) => std::slice::from_ref(target),
                Type::Record {
                    protection: Some(Protection::Relation { endpoints, .. }),
                    ..
                } => endpoints.as_slice(),
                _ => &[],
            };
            for target in targets {
                if !matches!(
                    self.types.get(target),
                    Some(Type::Record {
                        protection: Some(Protection::Object { .. }),
                        ..
                    })
                ) {
                    return Err(Error::Source(format!(
                        "{name} must target a protected object: {target}"
                    )));
                }
            }
            if !matches!(kind, Type::Handle(_)) {
                self.value_bound(name, &mut sizes, &mut BTreeSet::new(), 0)?;
            }
        }
        let access = |list: &BTreeSet<String>, writes: bool| -> Result<()> {
            for name in list {
                if writes
                    && matches!(
                        self.types.get(name),
                        Some(Type::Record {
                            protection: Some(
                                Protection::MemoryResource | Protection::ResourceAlias(_)
                            ),
                            ..
                        })
                    )
                {
                    return Err(Error::Source(format!("resource {name} is read-only")));
                }
                if !matches!(
                    self.types.get(name),
                    Some(Type::Record {
                        protection: Some(_),
                        ..
                    })
                ) {
                    return Err(Error::Source(format!(
                        "invalid {} type {name}",
                        if writes { "writes" } else { "reads" }
                    )));
                }
            }
            Ok(())
        };
        let mut generated = Vec::new();
        for (name, operation) in &mut self.operations {
            operation.request = resolve(&names, name, &operation.request)?;
            if !matches!(
                self.types.get(&operation.request),
                Some(Type::Record {
                    protection: None,
                    ..
                })
            ) {
                return Err(Error::Source(format!(
                    "{name} expects a plain request struct"
                )));
            }
            access(&operation.reads, false)?;
            access(&operation.writes, true)?;
            if let Some(query) = &mut operation.query {
                query.value = resolve(&names, name, &query.value)?;
                if matches!(
                    self.types[&query.value],
                    Type::Handle(_)
                        | Type::Record {
                            protection: Some(_),
                            ..
                        }
                ) {
                    return Err(Error::Source(format!(
                        "{name} requires a plain Query value type"
                    )));
                }
                if sizes[&query.value].references {
                    return Err(Error::Source(format!(
                        "{name}: reference values in Query output are unsupported"
                    )));
                }
                generated.push((
                    query_result(name),
                    Type::Record {
                        fields: vec![
                            ("policy".into(), POLICY.into()),
                            ("value".into(), query.value.clone()),
                        ],
                        protection: None,
                    },
                ));
            }
        }
        for (name, policy) in &self.policies {
            access(&policy.reads, false)?;
            if let Some(target) = &policy.target {
                let found = match policy.role {
                    Role::ResourceConstraint => matches!(
                        self.types.get(target),
                        Some(Type::Record {
                            protection: Some(_),
                            ..
                        })
                    ),
                    Role::OperationConstraint => self.operations.contains_key(target),
                    _ => false,
                };
                if !found {
                    return Err(Error::Source(format!(
                        "unknown constraint target {target} for {name}"
                    )));
                }
            }
        }
        for (name, kind) in generated {
            if !valid_qualified(&name) || !c_names.insert(c_prefix(&name).to_ascii_lowercase()) {
                return Err(Error::Source(format!(
                    "generated Query result type collides or is too long: {name}"
                )));
            }
            self.types.insert(name.clone(), kind);
            self.value_bound(&name, &mut sizes, &mut BTreeSet::new(), 0)?;
        }
        Ok(())
    }

    pub(super) fn maximum_value_size(&self, name: &str) -> Result<usize> {
        self.value_bound(name, &mut BTreeMap::new(), &mut BTreeSet::new(), 0)
            .map(|layout| layout.bytes)
    }

    fn value_bound(
        &self,
        name: &str,
        sizes: &mut BTreeMap<String, ValueLayout>,
        open: &mut BTreeSet<String>,
        depth: usize,
    ) -> Result<ValueLayout> {
        if depth >= 24 {
            return Err(Error::Limit);
        }
        if let Some(&layout) = sizes.get(name) {
            if depth + layout.depth > 24 {
                return Err(Error::Limit);
            }
            return Ok(layout);
        }
        if !open.insert(name.to_owned()) {
            return Err(Error::Source(format!("recursive value type {name}")));
        }
        let (bytes, depth_needed, references) = match &self.types[name] {
            Type::Integer { bits, .. } => (usize::from(*bits) / 8 + 1, 1, false),
            Type::Bool => (1, 1, false),
            Type::Enum(_) => (5, 1, false),
            Type::Reference(_) | Type::ResourceRef(_) | Type::Edge(_) => (19, 2, true),
            Type::Array { element, length } => {
                if !self.allows_embedding(element) {
                    return Err(Error::Source(format!("protected array element {element}")));
                }
                let item = self.value_bound(element, sizes, open, depth + 1)?;
                let bytes = item
                    .bytes
                    .checked_mul(*length)
                    .filter(|n| *n <= 65536 - 9)
                    .ok_or(Error::Limit)?;
                (bytes + 9, item.depth + 1, item.references)
            }
            Type::Record { fields, protection } => {
                let (mut bytes, mut depth_needed, mut references) = (9, 1, false);
                for (index, (_, kind)) in fields.iter().enumerate() {
                    let endpoint =
                        index < 2 && matches!(protection, Some(Protection::ResourceAlias(_)));
                    if !endpoint && !self.allows_embedding(kind) {
                        return Err(Error::Source(format!(
                            "protected object {kind} cannot be embedded by value"
                        )));
                    }
                    let field = self.value_bound(kind, sizes, open, depth + 1)?;
                    bytes += field.bytes;
                    depth_needed = depth_needed.max(1 + field.depth);
                    let annotated = matches!(protection, Some(Protection::Object { references, .. })
                        if references.contains_key(&index));
                    if protection.is_some()
                        && !endpoint
                        && (annotated != field.references
                            || (annotated && !matches!(self.types[kind], Type::Reference(_))))
                    {
                        return Err(Error::Source(format!(
                            "{name}: protected attributes cannot contain references except direct object references with matching reference_field metadata"
                        )));
                    }
                    references |= field.references;
                    if bytes > 65536 {
                        return Err(Error::Limit);
                    }
                }
                (bytes, depth_needed, references)
            }
            Type::CoreRef(_) | Type::Handle(_) => {
                return Err(Error::Source(format!(
                    "handle {name} cannot occur in a value type"
                )));
            }
        };
        if depth + depth_needed > 24 {
            return Err(Error::Limit);
        }
        open.remove(name);
        let layout = ValueLayout {
            bytes,
            depth: depth_needed,
            references,
        };
        sizes.insert(name.to_owned(), layout);
        Ok(layout)
    }

    pub fn entries(&self) -> Result<BTreeMap<String, Entry>> {
        let mut entries = BTreeMap::new();
        let mut names = BTreeSet::new();
        let mut add = |operation: &str, suffix: &str, entry: Entry| -> Result<()> {
            let name = role_name(operation, suffix);
            if name.len() > 255 || !names.insert(name.to_ascii_lowercase()) {
                return Err(Error::Source(format!(
                    "C function name collides or is too long: {name}"
                )));
            }
            entries.insert(name, entry);
            Ok(())
        };
        for (name, operation) in &self.operations {
            let (action, kind) = operation.action();
            for (suffix, role) in [("authorize", Role::Authorize), (action, kind)] {
                let output = operation
                    .query
                    .as_ref()
                    .filter(|_| role == Role::Query)
                    .map(|query| QueryOutput {
                        value: query.value.clone(),
                        result: query_result(name),
                    });
                add(
                    name,
                    suffix,
                    Entry {
                        role,
                        has_candidate: false,
                        request: Some(operation.request.clone()),
                        reads: operation.reads.clone(),
                        writes: if role == Role::Transition {
                            operation.writes.clone()
                        } else {
                            BTreeSet::new()
                        },
                        output,
                    },
                )?;
            }
        }
        for (name, policy) in &self.policies {
            let (suffix, request, has_candidate) = match policy.role {
                Role::Invariant => ("invariant", None, false),
                Role::ResourceConstraint => ("constraint", None, true),
                Role::OperationConstraint => {
                    let operation = &self.operations[policy.target.as_ref().unwrap()];
                    (
                        "constraint",
                        Some(operation.request.clone()),
                        operation.query.is_none(),
                    )
                }
                _ => unreachable!(),
            };
            add(
                name,
                suffix,
                Entry {
                    role: policy.role,
                    has_candidate,
                    request,
                    reads: policy.reads.clone(),
                    writes: BTreeSet::new(),
                    output: None,
                },
            )?;
        }
        Ok(entries)
    }
}

#[derive(Clone, Copy)]
struct ValueLayout {
    bytes: usize,
    depth: usize,
    references: bool,
}

impl Type {
    fn is_object(&self) -> bool {
        matches!(
            self,
            Self::Record {
                protection: Some(Protection::Object { .. }),
                ..
            }
        )
    }

    fn dependencies(&self) -> impl Iterator<Item = &String> {
        let (fields, target) = match self {
            Self::Record { fields, .. } => (fields.as_slice(), None),
            Self::Array {
                element: target, ..
            }
            | Self::ResourceRef(target)
            | Self::Edge(target)
            | Self::Reference(target) => (&[][..], Some(target)),
            _ => (&[][..], None),
        };
        let endpoints = match self {
            Self::Record {
                protection: Some(Protection::Relation { endpoints, .. }),
                ..
            } => endpoints.as_slice(),
            _ => &[],
        };
        fields
            .iter()
            .map(|(_, kind)| kind)
            .chain(target)
            .chain(endpoints)
    }
}

fn structure(
    tokens: &Tokens<'_>,
    attrs: Vec<Annotation>,
    fields: Vec<(String, String)>,
    references: BTreeMap<usize, ReferenceField>,
) -> Result<Type> {
    if !references.is_empty() && !attrs.iter().any(|(name, _)| name == "object_type") {
        return Err(tokens.error("reference_field requires a protected object"));
    }
    if let [(annotation, args)] = attrs.as_slice()
        && matches!(annotation.as_str(), "reference" | "resource_reference")
    {
        let target = arg(tokens, args, "target", Kind::String)?;
        if !valid_qualified(target) {
            return Err(tokens.error("reference target must be fully qualified"));
        }
        if annotation == "resource_reference" {
            if !matches!(fields.as_slice(), [(name, kind)] if name == "value" && core_spelling(kind, "ResourceRef"))
            {
                return Err(tokens
                    .error("typed resource reference requires one ea::ResourceRef value field"));
            }
            return Ok(Type::ResourceRef(target.into()));
        }
        if !matches!(fields.as_slice(), [(name, kind)] if name == "value" && core_spelling(kind, "ObjectRef"))
        {
            return Err(tokens.error("typed reference requires one ea::ObjectRef value field"));
        }
        return Ok(Type::Reference(target.into()));
    }
    let protection = if let [(annotation, args)] = attrs.as_slice()
        && annotation == "resource_record"
    {
        let kind = arg(tokens, args, "kind", Kind::Name)?;
        if !core_spelling(kind, "RESOURCE_MEMORY_BYTES")
            || !matches!(fields.as_slice(), [(name, ty)] if name == "extent" && (ty == "uint64" || ty == U64))
        {
            return Err(tokens.error("memory resource requires one uint64 extent field"));
        }
        Some(Protection::MemoryResource)
    } else if let [(annotation, args)] = attrs.as_slice()
        && annotation == "resource_alias"
    {
        let target = arg(tokens, args, "target", Kind::String)?;
        if !valid_qualified(target) {
            return Err(tokens.error("resource alias target must be fully qualified"));
        }
        Some(Protection::ResourceAlias(target.into()))
    } else if attrs.iter().any(|(name, _)| name == "relation") {
        Some(relation(tokens, attrs)?)
    } else {
        lifecycle(tokens, attrs)?.map(|lifecycle| Protection::Object {
            lifecycle,
            references,
        })
    };
    Ok(Type::Record { fields, protection })
}

fn imported_type(name: &str, descriptor: Array<'_>) -> Result<Type> {
    let tag = descriptor
        .values()
        .next()
        .ok_or(Error::Format("empty type descriptor"))??
        .uint()?;
    match tag {
        0 => {
            let [_, bits, signed] = descriptor.fields()?;
            Ok(Type::Integer {
                bits: bits.uint()? as u8,
                signed: signed.boolean()?,
            })
        }
        1 => Ok(Type::Bool),
        2 => {
            let [_, entries] = descriptor.fields()?;
            let entries = entries
                .array()?
                .values()
                .map(|value| {
                    let [variant, discriminant] = value?.array()?.fields()?;
                    Ok((variant.text()?.to_owned(), discriminant.uint()? as u32))
                })
                .collect::<Result<_>>()?;
            Ok(Type::Enum(entries))
        }
        4 => {
            let [_, element, length] = descriptor.fields()?;
            let length = length.uint()?;
            if !(1..=65536).contains(&length) {
                return Err(Error::Limit);
            }
            Ok(Type::Array {
                element: element.text()?.to_owned(),
                length: length as usize,
            })
        }
        5 => {
            let [_, target, kind] = descriptor.fields()?;
            let target = target.text()?.to_owned();
            match kind.uint()? {
                0 => Ok(Type::Reference(target)),
                1 => Ok(Type::ResourceRef(target)),
                2 => Ok(Type::Edge(target)),
                _ => Err(Error::Source(format!("unknown reference kind in {name}"))),
            }
        }
        8 => {
            let [_, fields, kind] = descriptor.fields()?;
            let [field] = fields.array()?.fields()?;
            let [label, ty] = field.array()?.fields()?;
            if kind.uint()? != 0 || label.text()? != "extent" || ty.text()? != U64 {
                return Err(Error::Source(format!("invalid memory resource {name}")));
            }
            Ok(Type::Record {
                fields: vec![("extent".into(), U64.into())],
                protection: Some(Protection::MemoryResource),
            })
        }
        3 | 6 | 7 | 9 => {
            let (fields, protection) = if tag == 9 {
                let [_, fields, target] = descriptor.fields()?;
                (
                    fields,
                    Some(Protection::ResourceAlias(target.text()?.to_owned())),
                )
            } else if tag == 3 {
                let [_, fields] = descriptor.fields()?;
                (fields, None)
            } else if tag == 7 {
                let [_, fields, source, target, retention, dependency] = descriptor.fields()?;
                let endpoints = [source.text()?.to_owned(), target.text()?.to_owned()];
                (
                    fields,
                    Some(Protection::Relation {
                        endpoints,
                        strong: retention.uint()? == 1,
                        dependency: dependency.boolean()?,
                    }),
                )
            } else {
                let [_, fields, lifecycle, references] = descriptor.fields()?;
                let mut metadata = BTreeMap::new();
                for value in references.array()?.values() {
                    let [index, role, retention, dependency, authority, revocation] =
                        value?.array()?.fields()?;
                    let entry = ReferenceField {
                        owner: role.uint()? == 1,
                        strong: retention.uint()? == 1,
                        dependency: dependency.boolean()?,
                        owner_input: authority.uint()? == 1,
                        revoke_owner: revocation.uint()? == 1,
                    };
                    metadata.insert(index.uint()? as usize, entry);
                }
                (
                    fields,
                    Some(Protection::Object {
                        lifecycle: lifecycle.uint()? as u8,
                        references: metadata,
                    }),
                )
            };
            let fields = fields
                .array()?
                .values()
                .map(|field| {
                    let [name, kind] = field?.array()?.fields()?;
                    let name = name.text()?;
                    if reserved_c_name(name) {
                        return Err(Error::Source(format!(
                            "imported field name {name} is reserved in C"
                        )));
                    }
                    Ok((name.to_owned(), kind.text()?.to_owned()))
                })
                .collect::<Result<_>>()?;
            Ok(Type::Record { fields, protection })
        }
        _ => Err(Error::Source(format!(
            "unsupported imported EAM type {name} (descriptor {tag})"
        ))),
    }
}

impl Operation {
    pub fn action(&self) -> (&'static str, Role) {
        if self.query.is_some() {
            ("query", Role::Query)
        } else {
            ("transition", Role::Transition)
        }
    }
}

fn query_result(operation: &str) -> String {
    format!("{operation}::Result")
}

fn return_budget(tokens: &Tokens<'_>, args: &[Argument]) -> Result<[u64; 2]> {
    let mut budget = [0; 2];
    for arg in args {
        let index = match arg.key.as_deref() {
            Some("deliveries") => 0,
            Some("bytes") => 1,
            _ => return Err(tokens.error("return_budget requires named deliveries and bytes")),
        };
        if arg.kind != Kind::Number || budget[index] != 0 {
            return Err(tokens.error("invalid or duplicate return_budget argument"));
        }
        budget[index] = integer(&arg.value)
            .filter(|value| *value > 0)
            .ok_or_else(|| tokens.error("return_budget arguments must be positive u64 integers"))?;
    }
    if budget.contains(&0) {
        return Err(tokens.error("return_budget requires deliveries and bytes"));
    }
    Ok(budget)
}

pub(super) fn c_type(schema: &Schema, name: &str) -> String {
    match &schema.types[name] {
        Type::Integer { bits, signed } => format!("{}int{bits}_t", if *signed { "" } else { "u" }),
        Type::Bool => "bool".into(),
        Type::Enum(_) => match name {
            POLICY => "ea_policy_result_t".into(),
            STATUS => "ea_api_status_t".into(),
            MODE => "ea_request_mode_t".into(),
            _ => format!("{}_t", c_prefix(name)),
        },
        Type::Array { .. }
        | Type::Record { .. }
        | Type::Reference(_)
        | Type::ResourceRef(_)
        | Type::Edge(_) => {
            format!("{}_t", c_prefix(name))
        }
        Type::CoreRef(_) | Type::Handle(_) => unreachable!("handle has no Query output type"),
    }
}

fn resolve(names: &BTreeSet<String>, declaration: &str, name: &str) -> Result<String> {
    let builtin = match name {
        "uint8" => Some("::ea::U8"),
        "uint16" => Some("::ea::U16"),
        "uint32" => Some(U32),
        "uint64" => Some(U64),
        "int8" => Some("::ea::I8"),
        "int16" => Some("::ea::I16"),
        "int32" => Some(I32),
        "int64" => Some(I64),
        "boolean" => Some(BOOL),
        _ => None,
    };
    if let Some(name) = builtin {
        return Ok(name.into());
    }
    if name.starts_with("::") {
        if names.contains(name) {
            return Ok(name.into());
        }
    } else {
        let mut scope = declaration;
        while let Some((parent, _)) = scope.rsplit_once("::") {
            let candidate = format!("{parent}::{name}");
            if names.contains(&candidate) {
                return Ok(candidate);
            }
            scope = parent;
        }
    }
    Err(Error::Source(format!(
        "unresolved IDL type {name} in {declaration}"
    )))
}

fn member_of(name: &str, scope: &str) -> bool {
    name.strip_prefix(scope)
        .is_some_and(|suffix| suffix.starts_with("::"))
}

pub(super) fn c_prefix(name: &str) -> String {
    format!("ea_{}", name.trim_start_matches("::").replace("::", "_"))
}

pub(super) fn role_name(name: &str, suffix: &str) -> String {
    format!("{}_{suffix}", c_prefix(name))
}

fn core_spelling(name: &str, short: &str) -> bool {
    name.trim_start_matches("::").strip_prefix("ea::") == Some(short)
}

fn annotations(tokens: &mut Tokens<'_>) -> Result<Vec<Annotation>> {
    let mut result = Vec::new();
    while tokens.eat("@") {
        let qualified = tokens.qualified()?;
        let annotation = qualified
            .trim_start_matches("::")
            .strip_prefix("ea::")
            .ok_or_else(|| tokens.error("only EA annotations are supported"))?;
        let mut args = Vec::new();
        if tokens.eat("(") {
            loop {
                let (kind, value) = annotation_value(tokens)?;
                let (key, kind, value) = if kind == Kind::Name && tokens.eat("=") {
                    let (kind, argument) = annotation_value(tokens)?;
                    (Some(value), kind, argument)
                } else {
                    (None, kind, value)
                };
                args.push(Argument { key, kind, value });
                if tokens.eat(")") {
                    break;
                }
                tokens.expect(",")?;
            }
        }
        result.push((annotation.into(), args));
    }
    Ok(result)
}

fn annotation_value(tokens: &mut Tokens<'_>) -> Result<(Kind, String)> {
    let token = tokens.peek();
    match token.kind {
        Kind::Name => Ok((Kind::Name, tokens.qualified()?)),
        Kind::Symbol if tokens.at("::") => Ok((Kind::Name, tokens.qualified()?)),
        Kind::String | Kind::Number => Ok((token.kind, tokens.next().text.into())),
        _ => Err(tokens.error("expected an annotation argument")),
    }
}

fn arg<'a>(tokens: &Tokens<'_>, args: &'a [Argument], key: &str, kind: Kind) -> Result<&'a str> {
    match args {
        [arg] if arg.kind == kind && arg.key.as_deref().is_none_or(|name| name == key) => {
            Ok(&arg.value)
        }
        _ => Err(tokens.error(&format!(
            "expected the declared type for annotation argument {key}"
        ))),
    }
}

fn access(tokens: &Tokens<'_>, args: &[Argument], names: &mut BTreeSet<String>) -> Result<()> {
    let value = arg(tokens, args, "target", Kind::String)?;
    let mut annotation_targets = BTreeSet::new();
    for name in value.split(',') {
        if !valid_qualified(name) || !annotation_targets.insert(name.to_owned()) {
            return Err(tokens.error("invalid or duplicate fully qualified access target"));
        }
    }
    names.extend(annotation_targets);
    Ok(())
}

fn no_annotations(tokens: &Tokens<'_>, attrs: &[Annotation]) -> Result<()> {
    if attrs.is_empty() {
        Ok(())
    } else {
        Err(tokens.error("annotation is not supported here"))
    }
}

fn reference_field(tokens: &Tokens<'_>, attrs: &[Annotation]) -> Result<ReferenceField> {
    let [(name, args)] = attrs else {
        return Err(tokens.error("expected one reference_field annotation"));
    };
    if name != "reference_field" || args.len() != 5 {
        return Err(tokens.error("reference_field requires all five named arguments"));
    }

    let value = |key: &str| {
        args.iter()
            .find(|arg| arg.key.as_deref() == Some(key) && arg.kind == Kind::Name)
            .map(|arg| arg.value.as_str())
            .ok_or_else(|| tokens.error(&format!("missing reference_field argument {key}")))
    };
    let choice = |key, zero, one| {
        let item = value(key)?;
        if core_spelling(item, zero) {
            return Ok(false);
        }
        if core_spelling(item, one) {
            return Ok(true);
        }
        Err(tokens.error(&format!("invalid reference_field argument {key}")))
    };
    let dependency = match value("has_dependency")? {
        "TRUE" => true,
        "FALSE" => false,
        _ => return Err(tokens.error("has_dependency must be TRUE or FALSE")),
    };

    Ok(ReferenceField {
        owner: choice("role", "REF_ROLE_ASSOCIATION", "REF_ROLE_OWNER")?,
        strong: choice("retention", "REF_RETENTION_WEAK", "REF_RETENTION_STRONG")?,
        dependency,
        owner_input: choice("authority", "REF_AUTH_NONE", "REF_AUTH_OWNER_INPUT")?,
        revoke_owner: choice("revocation", "REF_REVOKE_NONE", "REF_REVOKE_OWNER_BINDING")?,
    })
}

fn lifecycle(tokens: &Tokens<'_>, attrs: Vec<Annotation>) -> Result<Option<u8>> {
    let mut object = false;
    let mut lifecycle = None;
    for (name, args) in attrs {
        match name.as_str() {
            "object_type" if args.is_empty() && !object => object = true,
            "lifecycle" if lifecycle.is_none() => {
                let value = arg(tokens, &args, "value", Kind::Name)?;
                let kind = ["AUTOMATIC", "EXPLICIT", "HYBRID", "PERSISTENT"]
                    .into_iter()
                    .position(|kind| core_spelling(value, kind))
                    .ok_or_else(|| tokens.error("invalid object lifecycle"))?;
                lifecycle = Some(kind as u8);
            }
            _ => {
                return Err(tokens.error(&format!("unsupported or repeated @ea::{name} on struct")));
            }
        }
    }
    match (object, lifecycle) {
        (false, None) | (true, Some(_)) => Ok(lifecycle),
        _ => Err(tokens.error("protected object must declare its lifecycle")),
    }
}

fn relation(tokens: &Tokens<'_>, attrs: Vec<Annotation>) -> Result<Protection> {
    let mut endpoints = None;
    let mut strong = None;
    let mut dependency = false;

    for (name, args) in attrs {
        match name.as_str() {
            "relation" if endpoints.is_none() && args.len() == 2 => {
                let endpoint = |key: &str| {
                    args.iter()
                        .find(|arg| arg.key.as_deref() == Some(key) && arg.kind == Kind::String)
                        .filter(|arg| valid_qualified(&arg.value))
                        .map(|arg| arg.value.clone())
                        .ok_or_else(|| tokens.error("expected fully qualified source and target"))
                };
                endpoints = Some([endpoint("source")?, endpoint("target")?]);
            }
            "dependency" if args.is_empty() && !dependency => dependency = true,
            "retention" if strong.is_none() => {
                let value = arg(tokens, &args, "value", Kind::Name)?;
                strong = Some(match value {
                    v if core_spelling(v, "REF_RETENTION_STRONG") => true,
                    v if core_spelling(v, "REF_RETENTION_WEAK") => false,
                    _ => return Err(tokens.error("invalid relation retention")),
                });
            }
            _ => return Err(tokens.error("invalid or repeated relation annotation")),
        }
    }

    Ok(Protection::Relation {
        endpoints: endpoints.ok_or_else(|| tokens.error("missing relation endpoints"))?,
        strong: strong.unwrap_or(false),
        dependency,
    })
}
