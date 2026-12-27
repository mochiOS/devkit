//! C の通常の識別子は typedef、列挙定数、関数で共有する。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use super::idl::{Protection, Schema, Type, c_prefix};
use crate::{Error, Result, cbor::Array};

// 共通ヘッダーの予約名は実際の宣言から取る。生成する名前はすべて ea_ で始まる。
static CORE: LazyLock<BTreeSet<&str>> = LazyLock::new(|| {
    include_str!("effect.h")
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|token| token.starts_with("ea_"))
        .collect()
});

const RELATION: &[&str] = &["count", "ref_at", "link", "unlink", "update"];
const ALIAS: &[&str] = &["count", "ref_at"];

#[derive(Default)]
pub(crate) struct Symbols {
    names: BTreeMap<String, String>,
}

impl Symbols {
    fn insert(&mut self, symbol: String, origin: &str) -> Result<()> {
        if CORE.contains(symbol.as_str()) {
            return Err(Error::Source(format!(
                "C binding {symbol} collides with effect.h"
            )));
        }
        // 直接依存する型を再掲しても同じ宣言は一度だけ扱う。
        if let Some(previous) = self.names.get(&symbol) {
            if previous != origin {
                return Err(Error::Source(format!(
                    "C binding {symbol} collides for {previous} and {origin}"
                )));
            }
            return Ok(());
        }
        self.names.insert(symbol, origin.to_owned());
        Ok(())
    }

    fn functions(&mut self, name: &str, suffixes: &[&str]) -> Result<()> {
        let prefix = c_prefix(name);
        for suffix in suffixes {
            self.insert(format!("{prefix}_{suffix}"), name)?;
        }
        Ok(())
    }

    fn enum_member(&mut self, name: &str, member: &str) -> Result<()> {
        self.insert(
            format!("{}_{member}", c_prefix(name)),
            &format!("{name}::{member}"),
        )
    }

    fn reference(&mut self, name: &str, target: &str, kind: u64) -> Result<()> {
        self.functions(name, &["equal"])?;
        match kind {
            0 => self.functions(
                target,
                &[
                    "ref_at",
                    "exists",
                    "read",
                    "ref_check",
                    "ref_erase",
                    "create",
                    "update",
                    "destroy",
                ],
            ),
            1 => self.functions(target, &["ref_at", "read", "overlap"]),
            2 => Ok(()),
            _ => Err(Error::Format("invalid reference kind")),
        }
    }

    // 入出力から到達する型だけに変換関数が生成される。型が循環しても再訪しない。
    fn codecs<'a>(
        &mut self,
        members: BTreeMap<&'a str, Vec<&'a str>>,
        mut pending: Vec<(&'a str, &'static str)>,
    ) -> Result<()> {
        let mut visited = BTreeSet::new();
        while let Some((name, direction)) = pending.pop() {
            if !visited.insert((name, direction)) {
                continue;
            }
            self.functions(name, &[direction])?;
            if let Some(fields) = members.get(name) {
                pending.extend(fields.iter().map(|&ty| (ty, direction)));
            }
        }
        Ok(())
    }

    fn operation(&mut self, name: &str, query: bool) -> Result<()> {
        self.functions(name, &["authorize", "submit"])?;
        if query {
            self.functions(name, &["query", "decode_reply", "status"])
        } else {
            self.functions(name, &["transition"])
        }
    }

    pub(super) fn schema(&mut self, schema: &Schema) -> Result<()> {
        let mut members = BTreeMap::new();
        for (name, kind) in &schema.types {
            if name.starts_with("::ea::") {
                continue;
            }
            self.insert(format!("{}_t", c_prefix(name)), name)?;
            match kind {
                Type::Enum(entries) => {
                    for (variant, _) in entries {
                        self.enum_member(name, variant)?;
                    }
                }
                Type::Reference(target) => self.reference(name, target, 0)?,
                Type::ResourceRef(target) => self.reference(name, target, 1)?,
                Type::Edge(target) => self.reference(name, target, 2)?,
                Type::Record { fields, protection } => {
                    members.insert(
                        name.as_str(),
                        fields.iter().map(|(_, ty)| ty.as_str()).collect(),
                    );
                    match protection {
                        Some(Protection::Relation { .. }) => self.functions(name, RELATION)?,
                        Some(Protection::ResourceAlias(_)) => self.functions(name, ALIAS)?,
                        Some(_) => self.functions(name, &["count"])?,
                        None => {}
                    }
                }
                Type::Array { element, .. } => {
                    members.insert(name.as_str(), vec![element.as_str()]);
                }
                _ => {}
            }
        }
        let mut pending = Vec::new();
        for (name, operation) in &schema.operations {
            self.operation(name, operation.query.is_some())?;
            pending.push((operation.request.as_str(), "encode"));
            if let Some(query) = &operation.query {
                pending.push((query.value.as_str(), "decode"));
            }
        }
        for (name, policy) in &schema.policies {
            self.functions(
                name,
                &[if policy.target.is_some() {
                    "constraint"
                } else {
                    "invariant"
                }],
            )?;
        }
        self.codecs(members, pending)
    }

    pub(crate) fn module(
        &mut self,
        types: &BTreeMap<&str, Array<'_>>,
        operations: Array<'_>,
        constraints: Array<'_>,
        invariants: Array<'_>,
    ) -> Result<()> {
        // 認証済みの型表から生成名に必要な部分だけを読む。未使用の型も名前の検査対象。
        let mut members = BTreeMap::new();
        for (&name, &descriptor) in types {
            if name.starts_with("::ea::") {
                continue;
            }
            self.insert(format!("{}_t", c_prefix(name)), name)?;
            let mut fields = descriptor.values();
            let mut next = || {
                fields
                    .next()
                    .ok_or(Error::Format("missing descriptor field"))?
            };
            match next()?.uint()? {
                2 => {
                    for entry in next()?.array()?.values() {
                        let [variant, _] = entry?.array()?.fields()?;
                        self.enum_member(name, variant.text()?)?;
                    }
                }
                3 => {
                    let children = next()?
                        .array()?
                        .values()
                        .map(|entry| {
                            let [_, member] = entry?.array()?.fields()?;
                            member.text()
                        })
                        .collect::<Result<_>>()?;
                    members.insert(name, children);
                }
                4 => {
                    members.insert(name, vec![next()?.text()?]);
                }
                5 => self.reference(name, next()?.text()?, next()?.uint()?)?,
                6 | 8 => self.functions(name, &["count"])?,
                7 => self.functions(name, RELATION)?,
                9 => self.functions(name, ALIAS)?,
                _ => {}
            }
        }
        let names: Vec<_> = types.keys().copied().collect();
        let at = |i: u64| {
            names
                .get(i as usize)
                .copied()
                .ok_or(Error::Format("unknown operation type"))
        };
        let mut pending = Vec::new();
        for entry in operations.values() {
            let [name, _, kind, request, value, ..] = entry?.array()?.fields::<12>()?;
            let query = kind.uint()? == 1;
            self.operation(name.text()?, query)?;
            pending.push((at(request.uint()?)?, "encode"));
            if query {
                pending.push((at(value.uint()?)?, "decode"));
            }
        }
        for entry in constraints.values() {
            let [name, ..] = entry?.array()?.fields::<5>()?;
            self.functions(name.text()?, &["constraint"])?;
        }
        for entry in invariants.values() {
            let [name, ..] = entry?.array()?.fields::<3>()?;
            self.functions(name.text()?, &["invariant"])?;
        }
        self.codecs(members, pending)
    }
}
