#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObjectRef {
    pub id: u64,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RequestKey {
    pub scope: ObjectRef,
    pub serial: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RequestOptions {
    pub key: RequestKey,
    pub mode: u32,
    pub principal: ObjectRef,
    pub authority: ObjectRef,
    pub delegation: Option<ObjectRef>,
    pub recipient: ObjectRef,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OperationResult {
    pub key: RequestKey,
    pub phase: u32,
    pub outcome: u32,
    pub reason: u32,
}

pub struct OperationReply<'a> {
    pub result: OperationResult,
    pub value: Option<&'a [u8]>,
}

/// The platform authenticates the channel, assigns a frame sequence and
/// checks the reply. A status request must match the stored operation/version.
pub trait Client {
    fn exchange_operation<'a>(
        &'a mut self,
        kind: u16,
        operation: &str,
        version: u32,
        key: RequestKey,
        payload: &[u8],
    ) -> Option<OperationReply<'a>>;
}

struct Writer<'a> {
    bytes: &'a mut [u8],
    position: usize,
}

impl Writer<'_> {
    fn put_slice(&mut self, bytes: &[u8]) -> Option<()> {
        let end = self.position.checked_add(bytes.len())?;
        self.bytes.get_mut(self.position..end)?.copy_from_slice(bytes);
        self.position = end;
        Some(())
    }

    fn put(&mut self, major: u8, number: u64) -> Option<()> {
        let prefix = major << 5;
        match number {
            0..=23 => self.put_slice(&[prefix | number as u8]),
            24..=255 => self.put_slice(&[prefix | 24, number as u8]),
            256..=65535 => {
                self.put_slice(&[prefix | 25])?;
                self.put_slice(&(number as u16).to_be_bytes())
            }
            65536..=4294967295 => {
                self.put_slice(&[prefix | 26])?;
                self.put_slice(&(number as u32).to_be_bytes())
            }
            _ => {
                self.put_slice(&[prefix | 27])?;
                self.put_slice(&number.to_be_bytes())
            }
        }
    }

    fn put_text(&mut self, text: &str) -> Option<()> {
        self.put(3, text.len() as u64)?;
        self.put_slice(text.as_bytes())
    }

    fn key(&mut self, key: RequestKey) -> Option<()> {
        if key.serial == 0 {
            return None;
        }
        key.scope.encode(self)?;
        key.serial.encode(self)
    }

    fn submit(&mut self, operation: &str, modes: u8, options: &RequestOptions) -> Option<()> {
        if options.mode > 1
            || modes & (1 << options.mode) == 0
            || (options.mode == 1) != options.delegation.is_some()
        {
            return None;
        }
        self.put(4, 10)?;
        self.key(options.key)?;
        options.mode.encode(self)?;
        self.put_text(operation)?;
        self.put(0, 1)?;
        options.principal.encode(self)?;
        options.authority.encode(self)?;
        match options.delegation {
            Some(reference) => reference.encode(self)?,
            None => self.put_slice(&[0xf6])?,
        }
        options.recipient.encode(self)
    }

    fn finish(&self) -> &[u8] {
        &self.bytes[..self.position]
    }
}

struct Reader<'a> {
    remaining: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.remaining.split_at_checked(count)?;
        self.remaining = rest;
        Some(head)
    }

    fn get(&mut self, major: u8) -> Option<u64> {
        let tag = self.take(1)?[0];
        if tag >> 5 != major {
            return None;
        }
        let (width, minimum) = match tag & 31 {
            number @ 0..=23 => return Some(number.into()),
            24 => (1, 24),
            25 => (2, 1 << 8),
            26 => (4, 1 << 16),
            27 => (8, 1 << 32),
            _ => return None,
        };
        let number = self.take(width)?.iter().fold(0, |number, &byte| (number << 8) | u64::from(byte));
        (number >= minimum).then_some(number)
    }

    fn array(&mut self, count: u64) -> Option<()> {
        (self.get(4)? == count).then_some(())
    }
}

trait Value: Sized {
    fn encode(&self, wire: &mut Writer<'_>) -> Option<()>;
    fn decode(wire: &mut Reader<'_>) -> Option<Self>;
}

macro_rules! unsigned_values {
    ($($ty:ty),*) => {$(
        impl Value for $ty {
            fn encode(&self, wire: &mut Writer<'_>) -> Option<()> {
                wire.put(0, *self as u64)
            }
            fn decode(wire: &mut Reader<'_>) -> Option<Self> {
                <Self as core::convert::TryFrom<u64>>::try_from(wire.get(0)?).ok()
            }
        }
    )*};
}
macro_rules! signed_values {
    ($($ty:ty),*) => {$(
        impl Value for $ty {
            fn encode(&self, wire: &mut Writer<'_>) -> Option<()> {
                let number = *self as i64;
                if number >= 0 { wire.put(0, number as u64) } else { wire.put(1, (-(number + 1)) as u64) }
            }
            fn decode(wire: &mut Reader<'_>) -> Option<Self> {
                let major = *wire.remaining.first()? >> 5;
                let raw = <i64 as core::convert::TryFrom<u64>>::try_from(wire.get(major)?).ok()?;
                let signed = match major { 0 => raw, 1 => -1 - raw, _ => return None };
                <Self as core::convert::TryFrom<i64>>::try_from(signed).ok()
            }
        }
    )*};
}
unsigned_values!(u8, u16, u32, u64);
signed_values!(i8, i16, i32, i64);

impl Value for bool {
    fn encode(&self, wire: &mut Writer<'_>) -> Option<()> {
        wire.put_slice(&[if *self { 0xf5 } else { 0xf4 }])
    }
    fn decode(wire: &mut Reader<'_>) -> Option<Self> {
        match wire.take(1)?[0] { 0xf4 => Some(false), 0xf5 => Some(true), _ => None }
    }
}

impl Value for ObjectRef {
    fn encode(&self, wire: &mut Writer<'_>) -> Option<()> {
        if self.id == 0 || self.generation == 0 {
            return None;
        }
        wire.put(4, 2)?;
        self.id.encode(wire)?;
        self.generation.encode(wire)
    }
    fn decode(wire: &mut Reader<'_>) -> Option<Self> {
        wire.array(2)?;
        let id = u64::decode(wire)?;
        let generation = u64::decode(wire)?;
        (id != 0 && generation != 0).then_some(Self { id, generation })
    }
}

fn decode_reply<V: Value>(reply: OperationReply<'_>) -> Option<(OperationResult, Option<V>)> {
    let value = if let Some(encoded) = reply.value {
        let mut wire = Reader { remaining: encoded };
        let value = V::decode(&mut wire)?;
        if !wire.remaining.is_empty() {
            return None;
        }
        Some(value)
    } else {
        None
    };
    Some((reply.result, value))
}

impl<T: Value + Copy, const N: usize> Value for [T; N] {
    fn encode(&self, wire: &mut Writer<'_>) -> Option<()> {
        wire.put(4, N as u64)?;
        for item in self {
            item.encode(wire)?;
        }
        Some(())
    }

    fn decode(wire: &mut Reader<'_>) -> Option<Self> {
        wire.array(N as u64)?;
        if N == 0 {
            return None;
        }
        let mut items = [T::decode(wire)?; N];
        for item in &mut items[1..] {
            *item = T::decode(wire)?;
        }
        Some(items)
    }
}
