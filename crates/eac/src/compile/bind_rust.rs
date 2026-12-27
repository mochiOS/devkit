use std::fmt::Write;

use crate::{Result, compile::Source};

use super::bind::binding_schema;
use super::idl::{Schema, Type, c_prefix};

pub fn bind_rust(
    module: Option<&str>,
    sources: &[Source<'_>],
    imports: &[&[u8]],
) -> Result<String> {
    let (_, schema) = binding_schema(module, sources, imports)?;
    let mut out = String::from(
        "#[allow(non_camel_case_types, non_snake_case, dead_code)]\npub mod effect {\n",
    );
    out.push_str(include_str!("effect.rs.inc"));
    for (name, kind) in &schema.types {
        if matches!(kind, Type::Integer { .. } | Type::Bool | Type::Handle(_)) {
            continue;
        }
        let native = rust_type(&schema, name);
        match kind {
            Type::Integer { .. } | Type::Bool | Type::CoreRef(_) | Type::Handle(_) => {}
            Type::Array { element, length } => {
                writeln!(
                    out,
                    "pub type {native} = [{}; {length}];",
                    rust_type(&schema, element)
                )
                .unwrap();
            }
            Type::Enum(variants) => {
                writeln!(out, "\n#[derive(Clone, Copy, Debug, Eq, PartialEq)]\n#[repr(u32)]\npub enum {native} {{").unwrap();
                for (variant, value) in variants {
                    writeln!(out, "    V_{variant} = {value},").unwrap();
                }
                writeln!(out, "}}\nimpl Value for {native} {{\n    fn encode(&self, wire: &mut Writer<'_>) -> Option<()> {{ (*self as u32).encode(wire) }}\n    fn decode(wire: &mut Reader<'_>) -> Option<Self> {{\n        match u32::decode(wire)? {{").unwrap();
                for (variant, value) in variants {
                    writeln!(out, "            {value} => Some(Self::V_{variant}),").unwrap();
                }
                out.push_str("            _ => None,\n        }\n    }\n}\n");
            }
            Type::ResourceRef(_) | Type::Reference(_) | Type::Edge(_) => {
                if schema.resource_ref(kind) {
                    // 実資源の参照は評価中だけ有効で、要求の送信には使わない。
                    writeln!(out, "\n#[derive(Clone, Copy, Debug, Eq, PartialEq)]\npub struct {native} {{ pub id: u64, pub generation: u64 }}").unwrap();
                    continue;
                }
                writeln!(out, "\n#[derive(Clone, Copy, Debug, Eq, PartialEq)]\npub struct {native} {{ pub value: ObjectRef }}\nimpl Value for {native} {{\n    fn encode(&self, wire: &mut Writer<'_>) -> Option<()> {{ self.value.encode(wire) }}\n    fn decode(wire: &mut Reader<'_>) -> Option<Self> {{ Some(Self {{ value: ObjectRef::decode(wire)? }}) }}\n}}").unwrap();
            }
            Type::Record { fields, protection } => {
                writeln!(
                    out,
                    "\n#[derive(Clone, Copy, Debug, Eq, PartialEq)]\npub struct {native} {{"
                )
                .unwrap();
                for (field, kind) in fields {
                    writeln!(out, "    pub field_{field}: {},", rust_type(&schema, kind)).unwrap();
                }
                if matches!(protection, Some(super::idl::Protection::ResourceAlias(_))) {
                    out.push_str("}\n");
                    continue;
                }
                let count = fields.len();
                writeln!(out, "}}\nimpl Value for {native} {{\n    fn encode(&self, wire: &mut Writer<'_>) -> Option<()> {{\n        wire.put(4, {count})?;").unwrap();
                for (field, _) in fields {
                    writeln!(out, "        self.field_{field}.encode(wire)?;").unwrap();
                }
                writeln!(out, "        Some(())\n    }}\n    fn decode(wire: &mut Reader<'_>) -> Option<Self> {{\n        wire.array({count})?;\n        Some(Self {{").unwrap();
                for (field, _) in fields {
                    writeln!(out, "            field_{field}: Value::decode(wire)?,").unwrap();
                }
                out.push_str("        })\n    }\n}\n");
            }
        }
    }
    for (name, op) in &schema.operations {
        let prefix = c_prefix(name);
        let request = rust_type(&schema, &op.request);
        let buffer = schema.maximum_value_size(&op.request)? + name.len() + 128;
        let modes = op.modes;
        let returned = op.query.as_ref().map_or("OperationResult".into(), |query| {
            format!(
                "(OperationResult, Option<{}>)",
                rust_type(&schema, &query.value)
            )
        });
        writeln!(
            out,
            "
pub fn {prefix}_submit(
    client: &mut impl Client, options: &RequestOptions, request: &{request},
) -> Option<{returned}> {{
    let mut bytes = [0; {buffer}];
    let mut wire = Writer {{ bytes: &mut bytes, position: 0 }};
    wire.submit(\"{name}\", {modes}, options)?;
    request.encode(&mut wire)?;
    let reply = client.exchange_operation(1, \"{name}\", 1, options.key, wire.finish())?;
    if reply.result.key != options.key {{ return None; }}"
        )
        .unwrap();
        if op.query.is_some() {
            out.push_str("    decode_reply(reply)\n}\n");
            writeln!(
                out,
                "
pub fn {prefix}_status(client: &mut impl Client, key: RequestKey) -> Option<{returned}> {{
    let mut bytes = [0; 32];
    let mut wire = Writer {{ bytes: &mut bytes, position: 0 }};
    wire.put(4, 3)?;
    wire.key(key)?;
    true.encode(&mut wire)?;
    let reply = client.exchange_operation(2, \"{name}\", 1, key, wire.finish())?;
    if reply.result.key != key {{ return None; }}
    decode_reply(reply)
}}"
            )
            .unwrap();
        } else {
            out.push_str("    reply.value.is_none().then_some(reply.result)\n}\n");
        }
    }
    out.push_str("}\n");
    Ok(out)
}

fn rust_type(schema: &Schema, name: &str) -> String {
    match &schema.types[name] {
        Type::Integer { bits, signed } => format!("{}{bits}", if *signed { 'i' } else { 'u' }),
        Type::Bool => "bool".into(),
        Type::Enum(_)
        | Type::Array { .. }
        | Type::Record { .. }
        | Type::ResourceRef(_)
        | Type::Reference(_)
        | Type::Edge(_) => {
            format!("{}_t", c_prefix(name))
        }
        Type::CoreRef(_) | Type::Handle(_) => unreachable!("handle in Rust bindings"),
    }
}
