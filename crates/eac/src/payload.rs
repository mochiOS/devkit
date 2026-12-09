use crate::cbor::{self, Array, Value};
use crate::{Error, Result};
use std::collections::HashSet;

const MAX_FUNCTIONS: usize = 4096;
const MAX_LOCALS: usize = 256;

pub(crate) fn validate(payload: &[u8]) -> Result<()> {
    let [
        name,
        version,
        imports,
        types,
        functions,
        operations,
        constraints,
        invariants,
        resources,
    ] = cbor::decode(payload)?.array()?.fields()?;
    let name = qualified(name)?;
    if name == "::ea" || name.starts_with("::ea::") {
        return Err(Error::Format("module owns a reserved namespace"));
    }
    check_version(version)?;
    let types = types.array()?;
    let functions = functions.array()?;
    if functions.len() > MAX_FUNCTIONS {
        return Err(Error::Limit);
    }
    let type_count = types.len();
    let function_count = functions.len();
    ordered(imports.array()?, |record| {
        let [name, version, hash] = record.array()?.fields()?;
        check_version(version)?;
        if !hash.has_bytes(32) {
            return Err(Error::Format("import hash must be 32 bytes"));
        }
        qualified(name)
    })?;
    ordered(types, |record| {
        let [name, descriptor] = record.array()?.fields()?;
        check_descriptor(descriptor.array()?)?;
        qualified(name)
    })?;
    ordered(functions, |record| {
        let [name, params, locals, result, code] = record.array()?.fields()?;
        let (params, locals) = (params.array()?, locals.array()?);
        let slots = params.len() + locals.len();
        if slots > MAX_LOCALS {
            return Err(Error::Limit);
        }
        for item in params.values().chain(locals.values()) {
            index(item?, type_count)?;
        }
        index(result, type_count)?;
        let code = code.array()?;
        if code.len() == 0 {
            return Err(Error::Format("empty function"));
        }
        for item in code.values() {
            check_instruction(
                item?.array()?,
                slots,
                type_count,
                function_count,
                code.len(),
            )?;
        }
        identifier(name)
    })?;
    ordered(operations.array()?, |record| {
        let [
            name,
            version,
            kind,
            request,
            value,
            modes,
            authorize,
            action,
            reads,
            writes,
            enforcement,
            budget,
        ] = record.array()?.fields()?;
        if !(1..=u32::MAX as u64).contains(&version.uint()?) {
            return Err(Error::Format("invalid contract version"));
        }
        let kind = bounded(kind, 1)?;
        let modes = bounded(modes, 3)?;
        if modes == 0 {
            return Err(Error::Format("operation has no request mode"));
        }
        index(request, type_count)?;
        index(authorize, function_count)?;
        index(action, function_count)?;
        indexes(reads, type_count)?;
        indexes(writes, type_count)?;
        if !matches!(enforcement, Value::Null) {
            ascii(enforcement)?;
        }
        let [deliveries, bytes] = budget.array()?.fields()?;
        let (deliveries, bytes) = (deliveries.uint()?, bytes.uint()?);
        if matches!(value, Value::Null) {
            if kind == 1 || deliveries != 0 || bytes != 0 {
                return Err(Error::Format("invalid operation result budget"));
            }
        } else {
            index(value, type_count)?;
        }
        if kind == 1 && (writes.array()?.len() != 0 || deliveries == 0 || bytes == 0) {
            return Err(Error::Format("invalid query writes or result budget"));
        }
        qualified(name)
    })?;
    ordered(constraints.array()?, |record| {
        let [name, kind, target, function, reads] = record.array()?.fields()?;
        bounded(kind, 1)?;
        qualified(target)?;
        index(function, function_count)?;
        indexes(reads, type_count)?;
        ascii(name)
    })?;
    ordered(invariants.array()?, |record| {
        let [name, function, reads] = record.array()?.fields()?;
        index(function, function_count)?;
        indexes(reads, type_count)?;
        ascii(name)
    })?;
    ordered(resources.array()?, |record| {
        let [object, backing, offset, length, exclusive, resolver] = record.array()?.fields()?;
        let object = index(object, type_count)?;
        for field in [backing, offset, length, exclusive] {
            field.uint()?;
        }
        ascii(resolver)?;
        Ok(object)
    })
}

fn check_version(value: Value<'_>) -> Result<()> {
    for part in value.array()?.fields::<3>()? {
        bounded(part, u16::MAX.into())?;
    }
    Ok(())
}

fn check_descriptor(record: Array<'_>) -> Result<()> {
    let tag = record
        .values()
        .next()
        .transpose()?
        .ok_or(Error::Format("missing type descriptor tag"))?
        .uint()?;
    match tag {
        0 => {
            let [_, bits, signed] = record.fields()?;
            if !matches!(bits.uint()?, 8 | 16 | 32 | 64) {
                return Err(Error::Format("invalid integer width"));
            }
            boolean(signed)
        }
        1 | 11 | 12 => {
            record.fields::<1>()?;
            Ok(())
        }
        2 => {
            let [_, entries] = record.fields()?;
            let (mut names, mut values) = (HashSet::new(), HashSet::new());
            for entry in entries.array()?.values() {
                let [name, value] = entry?.array()?.fields()?;
                if !names.insert(identifier(name)?)
                    || !values.insert(bounded(value, u32::MAX.into())?)
                {
                    return Err(Error::Format("duplicate enumeration entry"));
                }
            }
            Ok(())
        }
        3 => {
            let [_, fields] = record.fields()?;
            check_fields(fields)
        }
        4 => {
            let [_, element, length] = record.fields()?;
            qualified(element)?;
            if length.uint()? == 0 {
                return Err(Error::Format("zero-length array type"));
            }
            Ok(())
        }
        5 => {
            let [_, target, kind] = record.fields()?;
            qualified(target)?;
            bounded(kind, 2)?;
            Ok(())
        }
        6 => {
            let [_, fields, lifecycle, references] = record.fields()?;
            check_fields(fields)?;
            bounded(lifecycle, 3)?;
            ordered(references.array()?, |entry| {
                let [field, role, retention, dependency, authority, revocation] =
                    entry.array()?.fields()?;
                bounded(role, 1)?;
                bounded(retention, 1)?;
                boolean(dependency)?;
                bounded(authority, 1)?;
                bounded(revocation, 1)?;
                index(field, fields.array()?.len())
            })
        }
        7 => {
            let [_, fields, source, target, retention, dependency] = record.fields()?;
            check_fields(fields)?;
            qualified(source)?;
            qualified(target)?;
            bounded(retention, 1)?;
            boolean(dependency)
        }
        8 => {
            let [_, fields, kind] = record.fields()?;
            bounded(kind, 6)?;
            check_fields(fields)
        }
        9 => {
            let [_, fields, target] = record.fields()?;
            qualified(target)?;
            check_fields(fields)
        }
        10 => {
            let [_, kind, target] = record.fields()?;
            bounded(kind, 3)?;
            if !matches!(target, Value::Null) {
                qualified(target)?;
            }
            Ok(())
        }
        _ => Err(Error::Format("unknown type descriptor")),
    }
}

fn check_fields(value: Value<'_>) -> Result<()> {
    let mut names = HashSet::new();
    for field in value.array()?.values() {
        let [name, kind] = field?.array()?.fields()?;
        if !names.insert(identifier(name)?) {
            return Err(Error::Format("duplicate field name"));
        }
        qualified(kind)?;
    }
    Ok(())
}

fn check_instruction(
    record: Array<'_>,
    local_count: usize,
    type_count: usize,
    function_count: usize,
    code_len: usize,
) -> Result<()> {
    let opcode = record
        .values()
        .next()
        .transpose()?
        .ok_or(Error::Format("missing opcode"))?
        .uint()?;
    match opcode {
        0x00 | 0x05..=0x08 | 0x23..=0x25 | 0x33 => {
            record.fields::<1>()?;
        }
        0x01 | 0x09..=0x0a => {
            let [_, kind, operand] = record.fields()?;
            index(kind, type_count)?;
            if opcode != 0x01 {
                operand.uint()?;
            }
        }
        0x34 => {
            let [_, host, args] = record.fields()?;
            let args = args.array()?;
            let expected = match host.uint()? {
                1..=4 | 6 => 0,
                5 | 7..=8 | 10..=15 | 20..=25 => 1,
                16 => 2,
                _ => return Err(Error::Format("unknown host call")),
            };
            if args.len() != expected {
                return Err(Error::Format("wrong number of host type arguments"));
            }
            for kind in args.values() {
                index(kind?, type_count)?;
            }
        }
        0x02..=0x04 | 0x0b..=0x0e | 0x10..=0x1c | 0x20..=0x22 | 0x30..=0x32 => {
            let [_, operand] = record.fields()?;
            let bound = match opcode {
                0x02..=0x04 => local_count,
                0x30 | 0x31 => code_len,
                0x32 => function_count,
                _ => type_count,
            };
            index(operand, bound)?;
        }
        _ => return Err(Error::Format("unknown opcode")),
    }
    Ok(())
}

fn ordered<'a, K: Ord>(
    table: Array<'a>,
    mut check: impl FnMut(Value<'a>) -> Result<K>,
) -> Result<()> {
    let mut previous = None;
    for item in table.values() {
        let key = check(item?)?;
        if previous.as_ref().is_some_and(|previous| previous >= &key) {
            return Err(Error::Format("unordered or duplicate table entries"));
        }
        previous = Some(key);
    }
    Ok(())
}

fn indexes(list: Value<'_>, len: usize) -> Result<()> {
    ordered(list.array()?, |value| index(value, len))
}

fn index(value: Value<'_>, len: usize) -> Result<usize> {
    let value = usize::try_from(value.uint()?).map_err(|_| Error::Limit)?;
    if value >= len {
        return Err(Error::Format("table index out of range"));
    }
    Ok(value)
}

fn bounded(value: Value<'_>, maximum: u64) -> Result<u64> {
    let value = value.uint()?;
    if value > maximum {
        return Err(Error::Format("integer outside allowed range"));
    }
    Ok(value)
}

fn boolean(value: Value<'_>) -> Result<()> {
    if !matches!(value, Value::Bool) {
        return Err(Error::Format("expected a boolean"));
    }
    Ok(())
}

fn ascii(value: Value<'_>) -> Result<&str> {
    let value = value.text()?;
    if value.is_empty() || value.len() > 255 || !value.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(Error::Format("invalid ASCII name"));
    }
    Ok(value)
}

fn identifier(value: Value<'_>) -> Result<&str> {
    let value = ascii(value)?;
    if !valid_identifier(value) {
        return Err(Error::Format("invalid identifier"));
    }
    Ok(value)
}

fn qualified(value: Value<'_>) -> Result<&str> {
    let value = ascii(value)?;
    if !value
        .strip_prefix("::")
        .is_some_and(|parts| parts.split("::").all(valid_identifier))
    {
        return Err(Error::Format("invalid qualified name"));
    }
    Ok(value)
}

fn valid_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.split_first().is_some_and(|(first, rest)| {
        (first.is_ascii_alphabetic() || *first == b'_')
            && rest
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module_with_code(instruction: &[u8]) -> Vec<u8> {
        let mut payload = b"\x89\x66::test\x83\x01\x00\x00\x80".to_vec();
        payload.extend_from_slice(b"\x81\x82\x6c::test::Flag\x81\x01");
        payload.extend_from_slice(b"\x81\x85\x62fn\x80\x80\x00\x82");
        payload.extend_from_slice(instruction);
        payload.extend_from_slice(b"\x81\x18\x33\x80\x80\x80\x80");
        payload
    }

    #[test]
    fn validates_instruction_encoding_and_static_operand_bounds() {
        // CONST Flag true, then RETURN.
        assert!(validate(&module_with_code(b"\x83\x01\x00\xf5")).is_ok());
        for instruction in [
            &b"\x81\x0f"[..],
            b"\x82\x18\x30\x02",
            b"\x83\x01\x01\xf5",
            b"\x82\x03\x00",
            b"\x83\x18\x34\x09\x80",
            b"\x83\x18\x34\x07\x80",
        ] {
            assert!(
                validate(&module_with_code(instruction)).is_err(),
                "{instruction:x?}"
            );
        }
    }
}
