use crate::{Error, Result};
use std::str;

const MAX_DEPTH: usize = 32;

#[derive(Clone, Copy)]
pub(crate) enum Value<'a> {
    Unsigned(u64),
    Negative,
    Bytes(&'a [u8]),
    Text(&'a str),
    Array(Array<'a>),
    Bool(bool),
    Null,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Array<'a> {
    bytes: &'a [u8],
    len: usize,
}

impl<'a> Array<'a> {
    pub(crate) fn len(self) -> usize {
        self.len
    }

    pub(crate) fn values(self) -> impl Iterator<Item = Result<Value<'a>>> {
        let mut reader = Reader {
            remaining: self.bytes,
        };
        (0..self.len).map(move |_| reader.value(0))
    }

    pub(crate) fn fields<const N: usize>(self) -> Result<[Value<'a>; N]> {
        if self.len != N {
            return Err(Error::Format("wrong number of record fields"));
        }
        let mut fields = [Value::Null; N];
        for (field, value) in fields.iter_mut().zip(self.values()) {
            *field = value?;
        }
        Ok(fields)
    }
}

impl<'a> Value<'a> {
    pub(crate) fn array(self) -> Result<Array<'a>> {
        match self {
            Self::Array(value) => Ok(value),
            _ => Err(Error::Format("expected an array")),
        }
    }

    pub(crate) fn uint(self) -> Result<u64> {
        match self {
            Self::Unsigned(value) => Ok(value),
            _ => Err(Error::Format("expected an unsigned integer")),
        }
    }

    pub(crate) fn text(self) -> Result<&'a str> {
        match self {
            Self::Text(value) => Ok(value),
            _ => Err(Error::Format("expected a text string")),
        }
    }

    pub(crate) fn bytes(self) -> Result<&'a [u8]> {
        match self {
            Self::Bytes(value) => Ok(value),
            _ => Err(Error::Format("expected a byte string")),
        }
    }

    pub(crate) fn boolean(self) -> Result<bool> {
        match self {
            Self::Bool(value) => Ok(value),
            _ => Err(Error::Format("expected a boolean")),
        }
    }
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Value<'_>> {
    let mut reader = Reader { remaining: bytes };
    let value = reader.value(0)?;
    if !reader.remaining.is_empty() {
        return Err(Error::Format("trailing bytes after the CBOR value"));
    }
    Ok(value)
}

struct Reader<'a> {
    remaining: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let (bytes, rest) = self
            .remaining
            .split_at_checked(count)
            .ok_or(Error::Format("truncated CBOR value"))?;
        self.remaining = rest;
        Ok(bytes)
    }

    fn argument(&mut self, info: u8) -> Result<u64> {
        let (bytes, minimum) = match info {
            0..=23 => return Ok(u64::from(info)),
            24 => (1, 24),
            25 => (2, 1 << 8),
            26 => (4, 1 << 16),
            27 => (8, 1 << 32),
            _ => return Err(Error::Format("indefinite or reserved CBOR argument")),
        };
        let value = self
            .take(bytes)?
            .iter()
            .fold(0, |value, byte| (value << 8) | u64::from(*byte));
        if value < minimum {
            return Err(Error::Format("non-minimal CBOR argument"));
        }
        Ok(value)
    }

    fn value(&mut self, depth: usize) -> Result<Value<'a>> {
        let initial = self.take(1)?[0];
        let major = initial >> 5;
        let info = initial & 31;
        if major == 7 {
            return match info {
                20 | 21 => Ok(Value::Bool(info == 21)),
                22 => Ok(Value::Null),
                _ => Err(Error::Format("unsupported CBOR simple value")),
            };
        }
        if major > 4 {
            return Err(Error::Format("CBOR maps and tags are unsupported"));
        }
        let argument = self.argument(info)?;
        match major {
            0 => Ok(Value::Unsigned(argument)),
            1 if argument <= i64::MAX as u64 => Ok(Value::Negative),
            1 => Err(Error::Format("negative integer exceeds i64")),
            2 | 3 => {
                let length = usize::try_from(argument).map_err(|_| Error::Limit)?;
                let bytes = self.take(length)?;
                if major == 2 {
                    Ok(Value::Bytes(bytes))
                } else {
                    Ok(Value::Text(
                        str::from_utf8(bytes).map_err(|_| Error::Format("invalid UTF-8"))?,
                    ))
                }
            }
            4 => {
                if depth == MAX_DEPTH {
                    return Err(Error::Limit);
                }
                let len = usize::try_from(argument).map_err(|_| Error::Limit)?;
                let start = self.remaining;
                if len > start.len() {
                    return Err(Error::Format("truncated CBOR array"));
                }
                for _ in 0..len {
                    self.value(depth + 1)?;
                }
                Ok(Value::Array(Array {
                    bytes: &start[..start.len() - self.remaining.len()],
                    len,
                }))
            }
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_canonical_examples_and_rejects_extra_or_unsupported_encodings() {
        for input in [
            &b"\x82\x01\x02"[..],
            b"\x83\x00\xf5\xf6",
            b"\x81\x18\x18",
            b"\x3b\x7f\xff\xff\xff\xff\xff\xff\xff",
        ] {
            assert!(decode(input).is_ok());
        }
        for input in [
            &b"\x81\x19\x00\x18"[..],
            b"\x9f\x01\xff",
            b"\x82\x01\x02\x00",
            b"\x98\x01\x00",
            b"\x61\xff",
            b"\xa0",
            b"\xc0\x00",
            b"\xf9\x00\x00",
            b"\x3b\x80\x00\x00\x00\x00\x00\x00\x00",
            b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff",
        ] {
            assert!(decode(input).is_err(), "{input:x?}");
        }
    }

    #[test]
    fn bounds_nested_arrays() {
        let mut nested = vec![0x81; MAX_DEPTH];
        nested.push(0);
        assert!(decode(&nested).is_ok());
        nested.insert(0, 0x81);
        assert!(matches!(decode(&nested), Err(Error::Limit)));
    }
}

#[derive(Default)]
pub(crate) struct Encoder(Vec<u8>);

impl Encoder {
    pub(crate) fn finish(self) -> Vec<u8> {
        self.0
    }

    fn item(&mut self, major: u8, number: u64) {
        let prefix = major << 5;
        match number {
            0..=23 => self.0.push(prefix | number as u8),
            24..=0xff => self.0.extend([prefix | 24, number as u8]),
            0x100..=0xffff => {
                self.0.push(prefix | 25);
                self.0.extend((number as u16).to_be_bytes());
            }
            0x1_0000..=0xffff_ffff => {
                self.0.push(prefix | 26);
                self.0.extend((number as u32).to_be_bytes());
            }
            _ => {
                self.0.push(prefix | 27);
                self.0.extend(number.to_be_bytes());
            }
        }
    }

    pub(crate) fn uint(&mut self, number: impl TryInto<u64>) {
        self.item(0, number.try_into().ok().expect("nonnegative EAM field"));
    }

    pub(crate) fn boolean(&mut self, value: bool) {
        self.0.push(if value { 0xf5 } else { 0xf4 });
    }

    pub(crate) fn nil(&mut self) {
        self.0.push(0xf6);
    }

    pub(crate) fn bytes(&mut self, value: &[u8]) {
        self.item(2, value.len() as u64);
        self.0.extend(value);
    }

    pub(crate) fn text(&mut self, value: &str) {
        self.item(3, value.len() as u64);
        self.0.extend(value.as_bytes());
    }

    pub(crate) fn array(&mut self, length: usize) {
        self.item(4, length as u64);
    }
}
