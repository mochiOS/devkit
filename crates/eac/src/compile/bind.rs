use std::collections::BTreeSet;
use std::fmt::Write;

use crate::{Error, Result, linkage::Imports};

use super::idl::{Operation, Protection, Role, Schema, Type, c_prefix, c_type};
use super::syntax::{Tokens, valid_qualified};
use super::{Source, read_schema};

pub fn bind_c(module: Option<&str>, sources: &[Source<'_>], artifacts: &[&[u8]]) -> Result<String> {
    let (owner, schema) = binding_schema(module, sources, artifacts)?;
    let mut out = include_str!("effect.h").to_owned();
    let guard = format!("EA_BINDINGS_{}", c_prefix(&owner));
    writeln!(out, "\n#ifndef {guard}\n#define {guard}\n").unwrap();
    let mut declared = BTreeSet::new();
    for name in schema
        .types
        .keys()
        .filter(|name| !name.starts_with("::ea::"))
    {
        declare_type(&mut out, &schema, name, &mut declared);
    }
    declare_object_calls(&mut out, &schema)?;
    for (name, entry) in schema.entries()? {
        let mut params = Vec::new();
        if entry.role == Role::Invariant {
            params.push("const ea_state_t *state".into());
        } else {
            params.push("const ea_context_t *context".into());
        }
        if let Some(request) = entry.request {
            params.push(format!("const {} *request", c_type(&schema, &request)));
        }
        if entry.role == Role::Transition {
            params.push("ea_transition_t *transition".into());
        }
        if let Some(output) = entry.output {
            params.push(format!("{} *value", c_type(&schema, &output.value)));
        }
        writeln!(out, "ea_policy_result_t {name}({});", params.join(", ")).unwrap();
    }
    let mut encoded = BTreeSet::new();
    let mut decoded = BTreeSet::new();
    for (name, operation) in &schema.operations {
        emit_codec(
            &mut out,
            &schema,
            &operation.request,
            Direction::Encode,
            &mut encoded,
        );
        if let Some(query) = &operation.query {
            emit_codec(
                &mut out,
                &schema,
                &query.value,
                Direction::Decode,
                &mut decoded,
            );
        }
        emit_operation(&mut out, &schema, name, operation)?;
    }
    out.push_str("\n#endif\n");
    Ok(out)
}

pub(super) fn binding_schema(
    module: Option<&str>,
    sources: &[Source<'_>],
    artifacts: &[&[u8]],
) -> Result<(String, Schema)> {
    let size = sources
        .iter()
        .try_fold(0usize, |total, source| total.checked_add(source.text.len()));
    if size.is_none_or(|size| size > 4 * 1024 * 1024) || sources.len() > 64 {
        return Err(Error::Limit);
    }
    let first = sources
        .first()
        .ok_or_else(|| Error::Source("missing IDL source".into()))?;
    let inferred;
    let owner = if let Some(module) = module {
        module
    } else {
        let mut tokens = Tokens::new(first.name, first.text, &["\"effect.idl\"", "<effect.idl>"])?;
        tokens.expect("module")?;
        inferred = format!("::{}", tokens.identifier()?);
        &inferred
    };
    if !valid_qualified(owner) || owner == "::ea" || owner.starts_with("::ea::") {
        return Err(Error::Source(
            "module must be fully qualified and outside ::ea".into(),
        ));
    }
    let imports = Imports::read(artifacts)?;
    imports.check_inputs(owner)?;
    let schema = read_schema(owner, sources, &imports)?;
    let mut bindings = imports.bindings;
    bindings.module(owner)?;
    for name in schema.types.keys() {
        bindings.declaration(name)?;
    }
    for name in schema.operations.keys().chain(schema.policies.keys()) {
        bindings.operation(name)?;
    }
    bindings.symbols.schema(&schema)?;
    Ok((owner.into(), schema))
}

fn declare_type<'a>(
    out: &mut String,
    schema: &'a Schema,
    name: &'a str,
    emitted: &mut BTreeSet<&'a str>,
) {
    if name.starts_with("::ea::") || !emitted.insert(name) {
        return;
    }
    let ty = c_type(schema, name);
    let kind = &schema.types[name];
    if let Type::Record { fields, .. } = kind {
        for (_, member) in fields {
            declare_type(out, schema, member, emitted);
        }
    }
    if let Type::Array { element, .. } = kind {
        declare_type(out, schema, element, emitted);
    }
    let guard = format!("EA_BINDING_TYPE_{ty}");
    writeln!(out, "#ifndef {guard}\n#define {guard}").unwrap();
    match kind {
        Type::Edge(_) => writeln!(out, "typedef struct {{ ea_edge_ref_t value; }} {ty};").unwrap(),
        Type::ResourceRef(_) => {
            writeln!(out, "typedef struct {{ ea_resource_ref_t value; }} {ty};").unwrap()
        }
        Type::Reference(_) => {
            writeln!(out, "typedef struct {{ ea_object_ref_t value; }} {ty};").unwrap()
        }
        Type::Enum(values) => {
            let prefix = c_prefix(name);
            writeln!(out, "typedef uint32_t {ty};\nenum {{").unwrap();
            for (variant, value) in values {
                writeln!(out, "    {prefix}_{variant} = {value}u,").unwrap();
            }
            out.push_str("};\n");
        }
        Type::Record { fields, .. } => {
            out.push_str("typedef struct {\n");
            if fields.is_empty() {
                out.push_str("    uint8_t reserved;\n");
            }
            for (name, member) in fields {
                writeln!(out, "    {} {name};", c_type(schema, member)).unwrap();
            }
            writeln!(out, "}} {ty};").unwrap();
        }
        Type::Array { element, length } => {
            writeln!(out, "typedef {} {ty}[{length}];", c_type(schema, element)).unwrap();
        }
        Type::Integer { .. } | Type::Bool | Type::CoreRef(_) | Type::Handle(_) => {}
    }
    if matches!(
        kind,
        Type::Reference(_) | Type::ResourceRef(_) | Type::Edge(_)
    ) {
        let prefix = c_prefix(name);
        writeln!(out, "static inline bool {prefix}_equal({ty} a, {ty} b)").unwrap();
        out.push_str("{\n    return a.value.id == b.value.id && a.value.generation == b.value.generation;\n}\n");
    }
    out.push_str("#endif\n\n");
}

fn declare_object_calls(out: &mut String, schema: &Schema) -> Result<()> {
    for (name, ty) in &schema.types {
        let Type::Record {
            protection: Some(protection),
            ..
        } = ty
        else {
            continue;
        };
        let endpoints = match protection {
            Protection::Relation { endpoints, .. } => Some([&endpoints[0], &endpoints[1]]),
            Protection::ResourceAlias(target) => Some([target, target]),
            _ => None,
        };
        if let Some([from, to]) = endpoints {
            let prefix = c_prefix(name);
            let source = c_type(schema, schema.reference_to(from)?);
            let target = c_type(schema, schema.reference_to(to)?);
            let attrs = c_type(schema, name);
            let edge = c_type(schema, &format!("{name}Ref"));
            writeln!(out, "ea_api_status_t {prefix}_count(const ea_state_t *, const {source} *, const {target} *, uint64_t *);").unwrap();
            writeln!(out, "ea_api_status_t {prefix}_ref_at(const ea_state_t *, const {source} *, const {target} *, uint64_t, {edge} *, {source} *, {target} *, {attrs} *);").unwrap();
            if matches!(protection, Protection::ResourceAlias(_)) {
                continue;
            }
            writeln!(out, "ea_api_status_t {prefix}_link(ea_transition_t *, {source}, {target}, const {attrs} *, {edge} *);").unwrap();
            writeln!(
                out,
                "ea_api_status_t {prefix}_unlink(ea_transition_t *, {edge});"
            )
            .unwrap();
            writeln!(
                out,
                "ea_api_status_t {prefix}_update(ea_transition_t *, {edge}, const {attrs} *);"
            )
            .unwrap();
            continue;
        }

        let prefix = c_prefix(name);
        let ty = c_type(schema, name);
        writeln!(
            out,
            "ea_api_status_t {prefix}_count(const ea_state_t *, uint64_t *);"
        )
        .unwrap();
        let mut wrappers = schema.types.iter().filter_map(|(reference, kind)| {
            matches!(kind, Type::Reference(target) | Type::ResourceRef(target) if target == name).then_some(reference)
        });
        let Some(reference) = wrappers.next() else {
            continue;
        };
        if wrappers.next().is_some() {
            return Err(Error::Source(format!(
                "C object bindings require an unambiguous reference wrapper for {name}"
            )));
        }
        let resource = matches!(schema.types[reference], Type::ResourceRef(_));
        let reference = c_type(schema, reference);
        writeln!(
            out,
            "ea_api_status_t {prefix}_ref_at(const ea_state_t *, uint64_t, {reference} *);"
        )
        .unwrap();
        if resource {
            writeln!(
                out,
                "ea_api_status_t {prefix}_read(const ea_state_t *, {reference}, {ty} *);"
            )
            .unwrap();
            writeln!(out, "ea_api_status_t {prefix}_overlap(const ea_state_t *, {reference}, uint64_t, uint64_t, {reference}, uint64_t, uint64_t, bool *);").unwrap();
            continue;
        }
        writeln!(
            out,
            "ea_api_status_t {prefix}_exists(const ea_state_t *, {reference}, bool *);"
        )
        .unwrap();
        writeln!(
            out,
            "ea_api_status_t {prefix}_read(const ea_state_t *, {reference}, {ty} *);"
        )
        .unwrap();
        writeln!(out, "ea_api_status_t {prefix}_ref_check(const ea_state_t *, ea_object_ref_t, {reference} *);").unwrap();
        writeln!(out, "ea_object_ref_t {prefix}_ref_erase({reference});").unwrap();
        writeln!(
            out,
            "ea_api_status_t {prefix}_create(ea_transition_t *, const {ty} *, {reference} *);"
        )
        .unwrap();
        writeln!(
            out,
            "ea_api_status_t {prefix}_update(ea_transition_t *, {reference}, const {ty} *);"
        )
        .unwrap();
        writeln!(
            out,
            "ea_api_status_t {prefix}_destroy(ea_transition_t *, {reference});\n"
        )
        .unwrap();
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Direction {
    Encode,
    Decode,
}

impl Direction {
    fn function(self, name: &str) -> String {
        let direction = match self {
            Self::Encode => "encode",
            Self::Decode => "decode",
        };
        format!("{}_{direction}", c_prefix(name))
    }
}

fn emit_codec<'a>(
    out: &mut String,
    schema: &'a Schema,
    name: &'a str,
    direction: Direction,
    emitted: &mut BTreeSet<&'a str>,
) {
    if !emitted.insert(name) {
        return;
    }
    let kind = &schema.types[name];
    if let Type::Record { fields, .. } = kind {
        for (_, member) in fields {
            emit_codec(out, schema, member, direction, emitted);
        }
    }
    if let Type::Array { element, .. } = kind {
        emit_codec(out, schema, element, direction, emitted);
    }
    let name_fn = direction.function(name);
    let ty = c_type(schema, name);
    writeln!(
        out,
        "\n#ifndef EA_BINDING_CODEC_{name_fn}\n#define EA_BINDING_CODEC_{name_fn}"
    )
    .unwrap();
    match direction {
        Direction::Encode => {
            writeln!(
                out,
                "static inline bool {name_fn}(ea_cbor_writer *wire, const {ty} *value)\n{{"
            )
            .unwrap();
            emit_encode(out, kind, direction);
        }
        Direction::Decode => {
            writeln!(
                out,
                "static inline bool {name_fn}(ea_cbor_reader *wire, {ty} *value)\n{{"
            )
            .unwrap();
            emit_decode(out, kind, direction);
        }
    }
    out.push_str("}\n#endif\n");
}

fn emit_enum_check(out: &mut String, variants: &[(String, u32)], expr: &str, valid: &str) {
    writeln!(out, "    switch ({expr}) {{").unwrap();
    for (_, number) in variants {
        writeln!(out, "    case {number}u:").unwrap();
    }
    writeln!(out, "        {valid}\n    default: return false;\n    }}").unwrap();
}

fn emit_encode(out: &mut String, ty: &Type, direction: Direction) {
    match ty {
        Type::Integer { signed: false, .. } => {
            out.push_str("    return ea_cbor_put(wire, 0, *value);\n")
        }
        Type::Integer { signed: true, .. } => {
            out.push_str("    return ea_cbor_put_int(wire, *value);\n")
        }
        Type::Bool => out.push_str("    return ea_cbor_put_byte(wire, *value ? 0xf5 : 0xf4);\n"),
        Type::Edge(_) => out.push_str("    ea_object_ref_t ref = {value->value.id, value->value.generation};\n    return ea_cbor_put_ref(wire, ref);\n"),
        Type::Reference(_) => out.push_str("    return ea_cbor_put_ref(wire, value->value);\n"),
        Type::Enum(variants) => emit_enum_check(
            out,
            variants,
            "*value",
            "return ea_cbor_put(wire, 0, *value);",
        ),
        Type::Array { element, length } => {
            writeln!(
                out,
                "    if (!ea_cbor_put(wire, 4, {length})) return false;"
            )
            .unwrap();
            writeln!(out, "    for (size_t i = 0; i < {length}; ++i) {{").unwrap();
            writeln!(
                out,
                "        if (!{}(wire, &(*value)[i])) return false;",
                direction.function(element)
            )
            .unwrap();
            out.push_str("    }\n    return true;\n");
        }
        Type::Record { fields, .. } => {
            if fields.is_empty() {
                out.push_str("    (void)value;\n");
            }
            write!(out, "    return ea_cbor_put(wire, 4, {})", fields.len()).unwrap();
            for (name, kind) in fields {
                write!(
                    out,
                    " &&\n           {}(wire, &value->{name})",
                    direction.function(kind)
                )
                .unwrap();
            }
            out.push_str(";\n");
        }
        Type::ResourceRef(_) | Type::CoreRef(_) | Type::Handle(_) => unreachable!("handle in wire type"),
    }
}

fn emit_decode(out: &mut String, ty: &Type, direction: Direction) {
    match ty {
        Type::Integer { signed, bits } => {
            let (number_type, read) = if *signed {
                ("int64_t", "ea_cbor_get_int(wire, &number)")
            } else {
                ("uint64_t", "ea_cbor_get(wire, 0, &number)")
            };
            writeln!(
                out,
                "    {number_type} number;\n    if (!{read}) return false;"
            )
            .unwrap();
            if *bits < 64 {
                if *signed {
                    writeln!(
                        out,
                        "    if (number < INT{bits}_MIN || number > INT{bits}_MAX) return false;"
                    )
                    .unwrap();
                } else {
                    writeln!(out, "    if (number > UINT{bits}_MAX) return false;").unwrap();
                }
            }
            writeln!(
                out,
                "    *value = ({}int{bits}_t)number;\n    return true;",
                if *signed { "" } else { "u" }
            )
            .unwrap();
        }
        Type::Bool => out.push_str("    return ea_cbor_get_bool(wire, value);\n"),
        Type::Edge(_) => out.push_str("    ea_object_ref_t ref;\n    if (!ea_cbor_get_ref(wire, &ref)) return false;\n    value->value.id = ref.id;\n    value->value.generation = ref.generation;\n    return true;\n"),
        Type::Reference(_) => out.push_str("    return ea_cbor_get_ref(wire, &value->value);\n"),
        Type::Enum(variants) => {
            out.push_str(
                "    uint64_t number;\n    if (!ea_cbor_get(wire, 0, &number)) return false;\n",
            );
            emit_enum_check(
                out,
                variants,
                "number",
                "*value = (uint32_t)number; return true;",
            );
        }
        Type::Array { element, length } => {
            writeln!(
                out,
                "    if (!ea_cbor_get_array(wire, {length})) return false;"
            )
            .unwrap();
            writeln!(out, "    for (size_t i = 0; i < {length}; ++i) {{").unwrap();
            writeln!(
                out,
                "        if (!{}(wire, &(*value)[i])) return false;",
                direction.function(element)
            )
            .unwrap();
            out.push_str("    }\n    return true;\n");
        }
        Type::Record { fields, .. } => {
            if fields.is_empty() {
                out.push_str("    value->reserved = 0;\n");
            }
            write!(out, "    return ea_cbor_get_array(wire, {})", fields.len()).unwrap();
            for (name, kind) in fields {
                write!(
                    out,
                    " &&\n           {}(wire, &value->{name})",
                    direction.function(kind)
                )
                .unwrap();
            }
            out.push_str(";\n");
        }
        Type::ResourceRef(_) | Type::CoreRef(_) | Type::Handle(_) => unreachable!("handle in wire type"),
    }
}

fn emit_operation(out: &mut String, schema: &Schema, name: &str, op: &Operation) -> Result<()> {
    let prefix = c_prefix(name);
    let request = c_type(schema, &op.request);
    let encode = Direction::Encode.function(&op.request);
    let value_type = op.query.as_ref().map(|query| c_type(schema, &query.value));
    let value_param = value_type
        .as_ref()
        .map(|ty| format!(", {ty} *value"))
        .unwrap_or_default();
    let require_value = if op.query.is_some() { " || !value" } else { "" };
    let buffer_len = schema.maximum_value_size(&op.request)? + name.len() + 128;
    let name_len = name.len();
    let modes = op.modes;
    if let Some(query) = &op.query {
        let ty = value_type.as_ref().unwrap();
        let decode = Direction::Decode.function(&query.value);
        writeln!(
            out,
            "
static inline ea_call_status_t {prefix}_decode_reply(
    ea_call_status_t status, const ea_operation_result_t *staged, const uint8_t *encoded,
    size_t length, ea_operation_result_t *result, {ty} *value)
{{
    if (status != EA_CALL_RESPONSE)
        return EA_CALL_NO_RESULT;
    if (staged->has_value) {{
        {ty} decoded;
        ea_cbor_reader wire = {{encoded, length}};
        if (!encoded || length == 0 || !{decode}(&wire, &decoded) || wire.remaining != 0)
            return EA_CALL_NO_RESULT;
        *value = decoded;
    }}
    *result = *staged;
    return EA_CALL_RESPONSE;
}}"
        )
        .unwrap();
    }
    writeln!(
        out,
        "
static inline ea_call_status_t {prefix}_submit(
    ea_client_t *client, const ea_request_options_t *options, const {request} *request,
    ea_operation_result_t *result{value_param})
{{
    if (!client || !options || !request || !result{require_value})
        return EA_CALL_NO_RESULT;
    uint8_t bytes[{buffer_len}];
    ea_cbor_writer wire = {{bytes, sizeof bytes}};
    if (!ea_cbor_put_submission(&wire, options, \"{name}\", {name_len}u, {modes}u)
        || !{encode}(&wire, request))
        return EA_CALL_NO_RESULT;
    ea_operation_result_t staged;
    const uint8_t *encoded = NULL;
    size_t length = 0;
    ea_call_status_t status = ea_client_exchange_operation(
        client, 1, \"{name}\", 1, options->key, bytes, sizeof bytes - wire.remaining,
        &staged, &encoded, &length);"
    )
    .unwrap();
    if op.query.is_some() {
        writeln!(
            out,
            "    return {prefix}_decode_reply(status, &staged, encoded, length, result, value);\n}}"
        )
        .unwrap();
        writeln!(
            out,
            "
static inline ea_call_status_t {prefix}_status(
    ea_client_t *client, ea_request_key_t key, ea_operation_result_t *result{value_param})
{{
    if (!client || !result || !value)
        return EA_CALL_NO_RESULT;
    uint8_t bytes[32];
    ea_cbor_writer wire = {{bytes, sizeof bytes}};
    if (!ea_cbor_put(&wire, 4, 3) || !ea_cbor_put_key(&wire, key) || !ea_cbor_put_byte(&wire, 0xf5))
        return EA_CALL_NO_RESULT;
    ea_operation_result_t staged;
    const uint8_t *encoded = NULL;
    size_t length = 0;
    ea_call_status_t status = ea_client_exchange_operation(
        client, 2, \"{name}\", 1, key, bytes, sizeof bytes - wire.remaining,
        &staged, &encoded, &length);
    return {prefix}_decode_reply(status, &staged, encoded, length, result, value);
}}"
        )
        .unwrap();
    } else {
        out.push_str("    if (status != EA_CALL_RESPONSE || staged.has_value)\n        return EA_CALL_NO_RESULT;\n    *result = staged;\n    return EA_CALL_RESPONSE;\n}\n");
    }
    Ok(())
}
