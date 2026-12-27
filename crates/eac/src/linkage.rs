use crate::{
    Envelope, Error, Result,
    cbor::{self, Array},
    payload,
};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_IMPORTS: usize = 64;
pub const MAX_IMPORT_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pin {
    pub version: [u16; 3],
    pub hash: [u8; 32],
}

pub(crate) fn c_prefix(name: &str) -> String {
    format!("ea_{}", name.trim_start_matches("::").replace("::", "_"))
}

// 第26.2節。ヘッダーのガード、型、公開操作はそれぞれ別の名前空間で照合する。
// 補助関数の名前はモジュール内で閉じる。
#[derive(Default)]
pub(crate) struct Bindings<'a> {
    pub(crate) symbols: crate::compile::symbols::Symbols,
    modules: BTreeMap<String, &'a str>,
    types: BTreeMap<String, &'a str>,
    operations: BTreeMap<String, &'a str>,
}

impl<'a> Bindings<'a> {
    fn insert(names: &mut BTreeMap<String, &'a str>, name: &'a str, shared: bool) -> Result<()> {
        let key = c_prefix(name).to_ascii_lowercase();
        if let Some(previous) = names.insert(key, name)
            && (!shared || previous != name)
        {
            return Err(Error::Source(format!(
                "C binding names collide: {previous} and {name}"
            )));
        }
        Ok(())
    }

    pub(crate) fn module(&mut self, name: &'a str) -> Result<()> {
        let key = c_prefix(name).to_ascii_lowercase();
        match self.modules.insert(key, name) {
            None => Ok(()),
            Some(previous) if previous == name => {
                Err(Error::Source(format!("duplicate EAM import {name}")))
            }
            Some(previous) => Err(Error::Source(format!(
                "C module guards collide: {previous} and {name}"
            ))),
        }
    }

    pub(crate) fn declaration(&mut self, name: &'a str) -> Result<()> {
        // 同一の型の再掲は許す。定義元と記述子の一致は依存関係の検査で確認する。
        Self::insert(&mut self.types, name, true)
    }

    pub(crate) fn operation(&mut self, name: &'a str) -> Result<()> {
        Self::insert(&mut self.operations, name, false)
    }
}

struct Module<'a> {
    name: &'a str,
    pin: Pin,
    imports: BTreeMap<&'a str, Pin>,
    types: BTreeMap<&'a str, Array<'a>>,
}

impl<'a> Module<'a> {
    fn read(envelope: &Envelope<'a>, bindings: &mut Bindings<'a>) -> Result<Self> {
        let [
            name,
            version,
            requires,
            types,
            _,
            operations,
            constraints,
            invariants,
            _,
        ] = cbor::decode(envelope.payload)?.array()?.fields::<9>()?;
        let name = name.text()?;
        bindings.module(name)?;
        for table in [operations, constraints, invariants] {
            for item in table.array()?.values() {
                let field = item?
                    .array()?
                    .values()
                    .next()
                    .ok_or(Error::Format("missing operation name"))??;
                bindings.operation(field.text()?)?;
            }
        }

        let pin = Pin {
            version: read_version(version.array()?)?,
            hash: envelope.header[24..56].try_into().unwrap(),
        };
        let imports = requires
            .array()?
            .values()
            .map(|entry| {
                let [name, version, hash] = entry?.array()?.fields()?;
                Ok((
                    name.text()?,
                    Pin {
                        version: read_version(version.array()?)?,
                        hash: hash
                            .bytes()?
                            .try_into()
                            .map_err(|_| Error::Format("expected a 32-byte import hash"))?,
                    },
                ))
            })
            .collect::<Result<_>>()?;
        let types = types
            .array()?
            .values()
            .map(|entry| {
                let [name, description] = entry?.array()?.fields()?;
                let name = name.text()?;
                bindings.declaration(name)?;
                Ok((name, description.array()?))
            })
            .collect::<Result<_>>()?;
        bindings.symbols.module(
            &types,
            operations.array()?,
            constraints.array()?,
            invariants.array()?,
        )?;
        Ok(Self {
            name,
            pin,
            imports,
            types,
        })
    }
}

fn read_version(version: Array<'_>) -> Result<[u16; 3]> {
    let [major, minor, patch] = version.fields()?;
    let parse = |part: cbor::Value<'_>| -> Result<u16> {
        part.uint()?
            .try_into()
            .map_err(|_| Error::Format("version component exceeds u16"))
    };
    Ok([parse(major)?, parse(minor)?, parse(patch)?])
}

pub(crate) struct Imports<'a> {
    modules: BTreeMap<&'a str, Module<'a>>,
    pub(crate) bindings: Bindings<'a>,
}

impl<'a> Imports<'a> {
    pub(crate) fn read(artifacts: &[&'a [u8]]) -> Result<Self> {
        if artifacts.len() > MAX_IMPORTS
            || artifacts
                .iter()
                .try_fold(0usize, |len, item| len.checked_add(item.len()))
                .is_none_or(|len| len > MAX_IMPORT_BYTES)
        {
            return Err(Error::Limit);
        }
        let mut modules = BTreeMap::new();
        let mut bindings = Bindings::default();
        for data in artifacts {
            let envelope = Envelope::parse(data)?;
            payload::validate(envelope.payload)?;
            let module = Module::read(&envelope, &mut bindings)?;
            modules.insert(module.name, module);
        }
        Ok(Self { modules, bindings })
    }

    pub(crate) fn pins(&self) -> impl ExactSizeIterator<Item = (&str, Pin)> + '_ {
        self.modules
            .iter()
            .map(|(&name, module)| (name, module.pin))
    }

    pub(crate) fn module_of<'s>(&'s self, name: &'s str, subject: &'s str) -> Option<&'s str> {
        let mut prefix = name;
        while let Some((owner, _)) = prefix.rsplit_once("::") {
            if owner == subject {
                return Some(subject);
            }
            if let Some((&owner, _)) = self.modules.get_key_value(owner) {
                return Some(owner);
            }
            prefix = owner;
        }
        None
    }

    pub(crate) fn names(&self, subject: &str) -> impl Iterator<Item = &str> {
        self.modules.values().flat_map(move |module| {
            module
                .types
                .keys()
                .copied()
                .filter(move |name| self.module_of(name, subject) == Some(module.name))
        })
    }

    pub(crate) fn descriptor(&self, name: &str, subject: &str) -> Result<Array<'a>> {
        self.module_of(name, subject)
            .and_then(|owner| self.modules.get(owner))
            .and_then(|owner| owner.types.get(name).copied())
            .ok_or_else(|| Error::Source(format!("no imported definition for {name}")))
    }

    pub(crate) fn require_distinct_subject(&self, subject: &str) -> Result<()> {
        if self.modules.contains_key(subject) {
            return Err(Error::Source(format!(
                "module {subject} cannot import itself"
            )));
        }
        Ok(())
    }

    pub(crate) fn check_subject(mut self, envelope: &Envelope<'a>) -> Result<()> {
        let subject = Module::read(envelope, &mut self.bindings)?;
        self.check_graph(&subject)
    }

    pub(crate) fn check_inputs(&self, subject: &str) -> Result<()> {
        self.check_graph(&Module {
            name: subject,
            pin: Pin {
                version: [0; 3],
                hash: [0; 32],
            },
            imports: self.pins().collect(),
            types: BTreeMap::new(),
        })
    }

    fn check_graph(&self, subject: &Module<'_>) -> Result<()> {
        self.require_distinct_subject(subject.name)?;
        let mut pending = vec![subject];
        let mut seen = BTreeSet::new();
        let mut core = BTreeMap::new();
        while let Some(module) = pending.pop() {
            for (&name, &pin) in &module.imports {
                let provider = self.modules.get(name).ok_or_else(|| {
                    Error::Source(format!(
                        "missing EAM import {name} required by {}",
                        module.name
                    ))
                })?;
                if provider.pin != pin {
                    return Err(Error::Source(format!(
                        "EAM import {name} has a different version or payload hash"
                    )));
                }
                if seen.insert(name) {
                    pending.push(provider);
                }
            }
            for (&name, &descriptor) in &module.types {
                if name.starts_with("::ea::") {
                    let expected = core.entry(name).or_insert(descriptor);
                    if *expected != descriptor {
                        return Err(Error::Source(format!(
                            "conflicting Core descriptor {name} in {}",
                            module.name
                        )));
                    }
                    continue;
                }
                let owner = self
                    .module_of(name, subject.name)
                    .ok_or_else(|| Error::Source(format!("no owning EAM module for {name}")))?;
                if owner == module.name {
                    continue;
                }
                let provider = self
                    .modules
                    .get(owner)
                    .filter(|_| module.imports.contains_key(owner))
                    .ok_or_else(|| {
                        Error::Source(format!(
                            "type {name} in {} requires a pinned import of {owner}",
                            module.name
                        ))
                    })?;
                if provider.types.get(name) != Some(&descriptor) {
                    return Err(Error::Source(format!(
                        "imported descriptor {name} differs from its definition in {owner}"
                    )));
                }
            }
        }
        if seen.len() != self.modules.len() {
            let extra = self
                .modules
                .keys()
                .find(|name| !seen.contains(*name))
                .unwrap();
            return Err(Error::Source(format!("unexpected EAM import {extra}")));
        }
        Ok(())
    }
}
