use super::idl::{
    self, BOOL, CONTEXT, Entry, I32, I64, MODE, POLICY, Role, STATUS, Schema, TRANSITION, Type,
    U32, U64, VIEW,
};
use super::syntax::{Kind, Tokens, integer, reserved_c_name};
use crate::{Error, Result};
use std::collections::BTreeMap;

const MAX_NESTING: usize = 48;

pub(super) enum Literal {
    Null,
    Unsigned(u64),
    Bool(bool),
}

pub(super) enum Instruction {
    Simple(u8),
    Index(u8, usize),
    Typed(u8, String),
    Field(u8, String, usize),
    Constant(String, Literal),
    Host(u8, Option<String>),
}

pub(super) struct Function {
    pub params: Vec<String>,
    pub locals: Vec<String>,
    pub result: String,
    pub code: Vec<Instruction>,
}

struct Binding {
    slot: usize,
    ty: String,
    read_only: bool,
    pointer: bool,
    initialized: bool,
}

// 参照先の初期化状態は元の変数だけが持つ。
struct LocalReference {
    name: String,
    variable: usize,
    read_only: bool,
}

struct Initialization {
    query_fields: Vec<bool>,
    locals: Vec<bool>,
}

impl Initialization {
    fn intersect(&mut self, other: Self) {
        for (local, other) in self.locals.iter_mut().zip(other.locals) {
            *local &= other;
        }
        for (field, other) in self.query_fields.iter_mut().zip(other.query_fields) {
            *field &= other;
        }
    }
}

struct Expr {
    ty: String,
    node: Node,
    depth: usize,
    stack: usize,
    has_side_effect: bool,
}

enum Node {
    Constant(Literal),
    Local(usize),
    Dereference(usize),
    Field(Box<Expr>, usize),
    Unary(u8, Box<Expr>),
    Binary(u8, bool, Box<Expr>, Box<Expr>),
    ShortCircuit(bool, Box<Expr>, Box<Expr>),
    Host(u8, Box<Expr>),
    Call(usize, Box<Expr>),
    Construct(Vec<Expr>),
    TypedHost(u8, String, Vec<Expr>, Vec<usize>),
}

impl Expr {
    fn new(ty: &str, node: Node) -> Result<Self> {
        let (depth, stack, has_side_effect) = match &node {
            Node::Constant(_) | Node::Local(_) | Node::Dereference(_) => (1, 1, false),
            Node::Field(inner, _)
            | Node::Unary(_, inner)
            | Node::Host(_, inner)
            | Node::Call(_, inner) => (1 + inner.depth, inner.stack, inner.has_side_effect),
            Node::Binary(_, _, left, right) => (
                1 + left.depth.max(right.depth),
                left.stack.max(1 + right.stack),
                left.has_side_effect || right.has_side_effect,
            ),
            Node::ShortCircuit(_, left, right) => (
                1 + left.depth.max(right.depth),
                left.stack.max(right.stack),
                left.has_side_effect || right.has_side_effect,
            ),
            Node::Construct(values) | Node::TypedHost(_, _, values, _) => {
                let depth = values.iter().map(|value| value.depth).max().unwrap_or(0);
                let stack = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| index + value.stack)
                    .max()
                    .unwrap_or(1);
                let output_stack = if let Node::TypedHost(_, _, _, outputs) = &node {
                    1 + outputs.len()
                } else {
                    1
                };
                (
                    1 + depth,
                    stack.max(output_stack),
                    matches!(node, Node::TypedHost(..)),
                )
            }
        };
        if depth > MAX_NESTING || stack > 256 {
            return Err(Error::Limit);
        }
        Ok(Self {
            ty: ty.into(),
            node,
            depth,
            stack,
            has_side_effect,
        })
    }

    fn output_guard(&self) -> Option<(Vec<usize>, bool)> {
        let Node::Binary(0x20, inverted, left, right) = &self.node else {
            return None;
        };
        for (call, status) in [(left, right), (right, left)] {
            if let Node::TypedHost(_, _, _, slots) = &call.node
                && status.ty == STATUS
                && matches!(status.node, Node::Constant(Literal::Unsigned(0)))
            {
                return Some((slots.clone(), !inverted));
            }
        }
        None
    }

    fn emit(self, code: &mut Vec<Instruction>) {
        match self.node {
            Node::Constant(value) => code.push(Instruction::Constant(self.ty, value)),
            Node::Local(slot) => code.push(Instruction::Index(0x02, slot)),
            Node::Dereference(slot) => {
                code.push(Instruction::Index(0x04, slot));
                code.push(Instruction::Simple(0x05));
            }
            Node::Field(base, field) => {
                let kind = base.ty.clone();
                base.emit(code);
                code.push(Instruction::Field(0x09, kind, field));
            }
            Node::Unary(op, inner) => {
                inner.emit(code);
                if op == 0x23 {
                    code.push(Instruction::Simple(op));
                } else {
                    code.push(Instruction::Typed(op, self.ty));
                }
            }
            Node::Binary(op, invert, left, right) => {
                let kind = left.ty.clone();
                left.emit(code);
                right.emit(code);
                code.push(Instruction::Typed(op, kind));
                if invert {
                    code.push(Instruction::Simple(0x23));
                }
            }
            Node::ShortCircuit(and, left, right) => {
                left.emit(code);
                let branch = jump(code, 0x31);
                let end = if and {
                    right.emit(code);
                    let end = jump(code, 0x30);
                    patch(code, branch);
                    code.push(Instruction::Constant(BOOL.into(), Literal::Bool(false)));
                    end
                } else {
                    code.push(Instruction::Constant(BOOL.into(), Literal::Bool(true)));
                    let end = jump(code, 0x30);
                    patch(code, branch);
                    right.emit(code);
                    end
                };
                patch(code, end);
            }
            Node::Call(index, arg) => {
                arg.emit(code);
                code.push(Instruction::Index(0x32, index));
            }
            Node::Host(op, arg) => {
                arg.emit(code);
                code.push(Instruction::Host(op, None));
            }
            Node::Construct(values) => {
                for value in values {
                    value.emit(code);
                }
                code.push(Instruction::Typed(0x0b, self.ty));
            }
            Node::TypedHost(opcode, kind, arguments, output) => {
                for argument in arguments {
                    argument.emit(code);
                }
                code.push(Instruction::Host(opcode, Some(kind)));
                // 状態コードを残し、最後の出力から順に局所変数に移す。
                for slot in output.into_iter().rev() {
                    code.push(Instruction::Index(0x03, slot));
                }
            }
        }
    }
}

pub(super) fn parse(
    mut tokens: Tokens<'_>,
    schema: &Schema,
    entries: &BTreeMap<String, Entry>,
    compiled: &mut BTreeMap<String, Function>,
) -> Result<()> {
    while tokens.peek().kind != Kind::End {
        tokens.expect("ea_policy_result_t")?;
        let name = tokens.identifier()?;
        let entry = entries
            .get(name)
            .ok_or_else(|| tokens.error(&format!("unknown policy function {name}")))?;
        if compiled.contains_key(name) {
            return Err(tokens.error(&format!("duplicate function {name}")));
        }
        let compiler = Compiler {
            tokens: &mut tokens,
            schema,
            entry,
            entries,
            variables: Vec::new(),
            references: Vec::new(),
            output: None,
            function: Function {
                params: Vec::new(),
                locals: Vec::new(),
                result: POLICY.into(),
                code: Vec::new(),
            },
        };
        compiled.insert(name.into(), compiler.parse()?);
    }
    Ok(())
}

struct Compiler<'a, 's> {
    tokens: &'a mut Tokens<'s>,
    schema: &'a Schema,
    entry: &'a Entry,
    entries: &'a BTreeMap<String, Entry>,
    variables: Vec<(String, Binding)>,
    references: Vec<LocalReference>,
    output: Option<Output>,
    function: Function,
}

enum OutputStep {
    Field(String, usize),
    Index(String, usize),
}

impl OutputStep {
    fn position(&self) -> usize {
        match self {
            Self::Field(_, i) | Self::Index(_, i) => *i,
        }
    }

    fn read(&self, code: &mut Vec<Instruction>) {
        match self {
            Self::Field(parent, i) => code.push(Instruction::Field(0x09, parent.clone(), *i)),
            Self::Index(parent, i) => {
                code.push(Instruction::Constant(
                    U64.into(),
                    Literal::Unsigned(*i as u64),
                ));
                code.push(Instruction::Typed(0x0c, parent.clone()));
            }
        }
    }

    fn replace(self) -> Instruction {
        match self {
            Self::Field(parent, i) => Instruction::Field(0x0a, parent, i),
            Self::Index(parent, _) => Instruction::Typed(0x0d, parent),
        }
    }
}

// 更新後の子から親を順に組み直すため、元の親と添字をスタックに残す。
fn prepare_output(code: &mut Vec<Instruction>, slot: usize, steps: &[OutputStep]) {
    if steps.is_empty() {
        return;
    }
    code.push(Instruction::Index(0x02, slot));
    for (i, step) in steps.iter().enumerate() {
        let last = i + 1 == steps.len();
        match step {
            OutputStep::Field(..) if !last => {
                code.push(Instruction::Simple(0x08));
                step.read(code);
            }
            OutputStep::Index(_, index) => {
                code.push(Instruction::Constant(
                    U64.into(),
                    Literal::Unsigned(*index as u64),
                ));
                if last {
                    continue;
                }
                // 添字を消費せず、同じ出力変数から子を取り出す。
                code.push(Instruction::Index(0x02, slot));
                for part in &steps[..=i] {
                    part.read(code);
                }
            }
            _ => {}
        }
    }
}

struct Output {
    name: String,
    kind: String,
    slot: usize,
    fields: Vec<Vec<usize>>,
    assigned: Vec<bool>,
}

fn default_output(
    schema: &Schema,
    kind: &str,
    mut stack: usize,
    path: &mut Vec<usize>,
    fields: &mut Vec<Vec<usize>>,
    code: &mut Vec<Instruction>,
) -> Result<()> {
    if stack >= 256 {
        return Err(Error::Limit);
    }
    let value = match &schema.types[kind] {
        Type::Record {
            fields: members, ..
        } => {
            for (index, (_, member)) in members.iter().enumerate() {
                path.push(index);
                default_output(schema, member, stack, path, fields, code)?;
                path.pop();
                stack += 1;
            }
            code.push(Instruction::Typed(0x0b, kind.into()));
            return Ok(());
        }
        Type::Array { element, length } => {
            for index in 0..*length {
                path.push(index);
                default_output(schema, element, stack, path, fields, code)?;
                path.pop();
                stack += 1;
            }
            code.push(Instruction::Typed(0x0e, kind.into()));
            return Ok(());
        }
        Type::Integer { .. } => Literal::Unsigned(0),
        Type::Bool => Literal::Bool(false),
        Type::Enum(entries) => Literal::Unsigned(entries[0].1.into()),
        Type::Reference(_)
        | Type::ResourceRef(_)
        | Type::Edge(_)
        | Type::CoreRef(_)
        | Type::Handle(_) => {
            return Err(Error::Source(format!(
                "unsupported Query output type {kind}"
            )));
        }
    };
    fields.push(path.clone());
    code.push(Instruction::Constant(kind.into(), value));
    Ok(())
}

impl Compiler<'_, '_> {
    fn parse(mut self) -> Result<Function> {
        self.tokens.expect("(")?;
        if self.entry.role == Role::Invariant {
            self.parameter("ea_state_t", VIEW, true)?;
        } else {
            self.parameter("ea_context_t", CONTEXT, true)?;
        }
        if let Some(request) = &self.entry.request {
            self.tokens.expect(",")?;
            self.parameter(&format!("{}_t", idl::c_prefix(request)), request, true)?;
        }
        if self.entry.role == Role::Transition {
            self.tokens.expect(",")?;
            self.parameter("ea_transition_t", TRANSITION, false)?;
        }
        if let Some(output) = &self.entry.output {
            self.tokens.expect(",")?;
            self.tokens
                .expect(&idl::c_type(self.schema, &output.value))?;
            self.tokens.expect("*")?;
            let name = self.tokens.identifier()?;
            self.validate_name(name)?;
            let slot = self.function.params.len();
            let mut fields = Vec::new();
            default_output(
                self.schema,
                &output.value,
                0,
                &mut Vec::new(),
                &mut fields,
                &mut self.function.code,
            )?;
            self.function.code.push(Instruction::Index(0x03, slot));
            self.function.locals.push(output.value.clone());
            self.function.result = output.result.clone();
            self.output = Some(Output {
                name: name.into(),
                kind: output.value.clone(),
                slot,
                assigned: vec![false; fields.len()],
                fields,
            });
        }
        self.tokens.expect(")")?;
        if !self.block(0)? {
            return Err(self
                .tokens
                .error("policy function can reach its end without a return"));
        }
        Ok(self.function)
    }

    fn parameter(&mut self, c_type: &str, ty: &str, read_only: bool) -> Result<()> {
        let leading_const = self.tokens.eat("const");
        self.tokens.expect(c_type)?;
        let trailing_const = self.tokens.eat("const");
        if (leading_const || trailing_const) != read_only || (leading_const && trailing_const) {
            return Err(self
                .tokens
                .error("policy parameter qualifiers do not match its role"));
        }
        self.tokens.expect("*")?;
        let name = self.tokens.identifier()?;
        let slot = self.function.params.len();
        self.add(name, slot, ty, true, true)?;
        self.function.params.push(ty.into());
        Ok(())
    }

    fn add(
        &mut self,
        name: &str,
        slot: usize,
        ty: &str,
        read_only: bool,
        pointer: bool,
    ) -> Result<()> {
        self.validate_name(name)?;
        self.variables.push((
            name.into(),
            Binding {
                slot,
                ty: ty.into(),
                read_only,
                pointer,
                initialized: true,
            },
        ));
        Ok(())
    }

    fn validate_name(&self, name: &str) -> Result<()> {
        if name.starts_with("ea_")
            || self.binding(name).is_some()
            || self.references.iter().any(|r| r.name == name)
            || self
                .output
                .as_ref()
                .is_some_and(|output| output.name == name)
            || constant(self.schema, name).is_some()
            || self.c_type(name).is_some()
            || reserved_c_name(name)
        {
            return Err(self
                .tokens
                .error("reserved, duplicate, or shadowed C variable name"));
        }
        Ok(())
    }

    fn initialization(&self) -> Initialization {
        Initialization {
            query_fields: self
                .output
                .as_ref()
                .map(|output| output.assigned.clone())
                .unwrap_or_default(),
            locals: self
                .variables
                .iter()
                .map(|(_, binding)| binding.initialized)
                .collect(),
        }
    }

    fn restore_initialization(&mut self, state: Initialization) {
        if let Some(output) = &mut self.output {
            output.assigned = state.query_fields;
        }
        for ((_, variable), initialized) in self.variables.iter_mut().zip(state.locals) {
            variable.initialized = initialized;
        }
    }

    fn initialize(&mut self, slot: usize) {
        self.variables
            .iter_mut()
            .find(|(_, binding)| binding.slot == slot)
            .expect("active local")
            .1
            .initialized = true;
    }

    fn apply_output_guard(&mut self, guard: &Option<(Vec<usize>, bool)>, branch: bool) {
        if let Some((slots, success)) = guard
            && branch == *success
        {
            for &slot in slots {
                self.initialize(slot);
            }
        }
    }

    fn output_index(&mut self, length: usize) -> Result<usize> {
        // 初期化済みの要素を特定できる定数だけを許す。
        self.tokens.expect("[")?;
        let token = self.tokens.next();
        if token.kind != Kind::Number {
            return Err(self.tokens.error("expected a constant output index"));
        }
        let index = integer(token.text)
            .filter(|i| *i < length as u64)
            .ok_or_else(|| {
                self.tokens
                    .error("expected a constant output index in range")
            })?;
        self.tokens.expect("]")?;
        Ok(index as usize)
    }

    fn query_assignment(&mut self, indirect: bool) -> Result<()> {
        let output = self.output.as_ref().expect("Query output");
        let (slot, mut kind) = (output.slot, output.kind.clone());
        self.tokens.expect(&output.name)?;
        let mut steps = Vec::new();
        while !indirect && (steps.is_empty() || !self.tokens.at("=")) {
            if steps.len() >= MAX_NESTING {
                return Err(Error::Limit);
            }
            match &self.schema.types[&kind] {
                Type::Array { element, length } if !steps.is_empty() => {
                    let index = self.output_index(*length)?;
                    steps.push(OutputStep::Index(kind, index));
                    kind = element.clone();
                }
                Type::Record { fields, .. } => {
                    self.tokens
                        .expect(if steps.is_empty() { "->" } else { "." })?;
                    let field = self.tokens.identifier()?;
                    let (index, (_, member)) = fields
                        .iter()
                        .enumerate()
                        .find(|(_, (name, _))| name == field)
                        .ok_or_else(|| {
                            self.tokens
                                .error(&format!("unknown Query output field {field}"))
                        })?;
                    steps.push(OutputStep::Field(kind, index));
                    kind = member.clone();
                }
                _ => return Err(self.tokens.error("invalid Query output member")),
            }
        }
        if matches!(self.schema.types[&kind], Type::Array { .. }) {
            return Err(self.tokens.error("expected an output array element"));
        }
        self.tokens.expect("=")?;
        let value = self.expression(1, 0)?;
        let value = self.convert(value, &kind)?;
        self.tokens.expect(";")?;

        let path: Vec<_> = steps.iter().map(OutputStep::position).collect();
        let indices = steps
            .iter()
            .filter(|s| matches!(s, OutputStep::Index(..)))
            .count();
        if value.stack + steps.len() + indices > 256 {
            return Err(Error::Limit);
        }
        let code = &mut self.function.code;
        prepare_output(code, slot, &steps);
        value.emit(code);
        code.extend(steps.into_iter().rev().map(OutputStep::replace));
        code.push(Instruction::Index(0x03, slot));

        let output = self.output.as_mut().expect("Query output");
        for (leaf, assigned) in output.fields.iter().zip(&mut output.assigned) {
            *assigned |= leaf.starts_with(&path);
        }
        Ok(())
    }

    fn local_reference(&mut self, ty: &str, read_only: bool) -> Result<()> {
        self.tokens.expect("const")?;
        let name = self.tokens.identifier()?;
        self.validate_name(name)?;
        self.tokens.expect("=")?;
        self.tokens.expect("&")?;
        let target = self.tokens.identifier()?;
        self.tokens.expect(";")?;

        let variable = self
            .variables
            .iter()
            .position(|(key, value)| {
                key == target && !value.pointer && value.ty == ty && (read_only || !value.read_only)
            })
            .ok_or_else(|| self.tokens.error("expected a compatible local variable"))?;
        self.references.push(LocalReference {
            name: name.into(),
            variable,
            read_only,
        });
        Ok(())
    }

    fn referent(&self, name: &str, write: bool) -> Result<&Binding> {
        let reference = self
            .references
            .iter()
            .find(|r| r.name == name && !(write && r.read_only))
            .ok_or_else(|| self.tokens.error("expected an accessible local reference"))?;
        let (_, binding) = &self.variables[reference.variable];
        if !write && !binding.initialized {
            return Err(self
                .tokens
                .error("read through uninitialized local reference"));
        }
        Ok(binding)
    }

    fn binding(&self, name: &str) -> Option<&Binding> {
        self.variables
            .iter()
            .rev()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }

    fn block(&mut self, level: usize) -> Result<bool> {
        if level > MAX_NESTING {
            return Err(Error::Limit);
        }
        self.tokens.expect("{")?;
        let count = self.variables.len();
        let references = self.references.len();
        let mut returns = false;
        while !self.tokens.eat("}") {
            if returns {
                return Err(self
                    .tokens
                    .error("unreachable C statements are unsupported"));
            }
            returns = self.statement(level + 1, true)?;
        }
        self.references.truncate(references);
        self.variables.truncate(count);
        Ok(returns)
    }

    fn statement(&mut self, level: usize, declaration_allowed: bool) -> Result<bool> {
        if level > MAX_NESTING {
            return Err(Error::Limit);
        }
        if self.tokens.at("{") {
            return self.block(level);
        }
        if self.tokens.eat("return") {
            let value = self.expression(1, 0)?;
            self.tokens.expect(";")?;
            if value.ty != POLICY {
                return Err(self
                    .tokens
                    .error("policy must return an ea_policy_result_t value"));
            }
            if let Some(output) = &self.output {
                let explicit_failure =
                    matches!(value.node, Node::Constant(Literal::Unsigned(status)) if status != 0);
                if !explicit_failure && output.assigned.contains(&false) {
                    return Err(self
                        .tokens
                        .error("Query output must be initialized before a successful return"));
                }
            }
            value.emit(&mut self.function.code);
            if let Some(output) = &self.output {
                self.function
                    .code
                    .push(Instruction::Index(0x02, output.slot));
                self.function
                    .code
                    .push(Instruction::Typed(0x0b, self.function.result.clone()));
            }
            self.function.code.push(Instruction::Simple(0x33));
            return Ok(true);
        }
        if self.tokens.eat("if") {
            let condition = self.condition()?;
            let guard = condition.output_guard();
            condition.emit(&mut self.function.code);
            let otherwise = jump(&mut self.function.code, 0x31);
            let incoming = self.initialization();
            self.apply_output_guard(&guard, true);
            let then_returns = self.statement(level + 1, false)?;
            let then_state = self.initialization();
            self.restore_initialization(incoming);
            self.apply_output_guard(&guard, false);
            let (else_returns, end) = if self.tokens.eat("else") {
                let end = (!then_returns).then(|| jump(&mut self.function.code, 0x30));
                patch(&mut self.function.code, otherwise);
                (self.statement(level + 1, false)?, end)
            } else {
                patch(&mut self.function.code, otherwise);
                (false, None)
            };
            if !then_returns {
                if else_returns {
                    self.restore_initialization(then_state);
                } else {
                    let mut merged = self.initialization();
                    merged.intersect(then_state);
                    self.restore_initialization(merged);
                }
            }
            if let Some(end) = end {
                patch(&mut self.function.code, end);
            }
            return Ok(then_returns && else_returns);
        }
        if self.tokens.eat("while") {
            let start = self.function.code.len();
            let condition = self.condition()?;
            let guard = condition.output_guard();
            condition.emit(&mut self.function.code);
            let end = jump(&mut self.function.code, 0x31);
            let incoming = self.initialization();
            self.apply_output_guard(&guard, true);
            if !self.statement(level + 1, false)? {
                self.function.code.push(Instruction::Index(0x30, start));
            }
            patch(&mut self.function.code, end);
            self.restore_initialization(incoming);
            self.apply_output_guard(&guard, false);
            return Ok(false);
        }

        let indirect = self.tokens.eat("*");
        if self
            .output
            .as_ref()
            .is_some_and(|output| self.tokens.at(&output.name))
        {
            self.query_assignment(indirect)?;
            return Ok(false);
        }
        if indirect {
            return self.assign_local(true);
        }
        let read_only = self.tokens.eat("const");
        let token = self.tokens.peek();
        if token.kind == Kind::Name
            && let Some(kind) = self.c_type(token.text)
        {
            if !declaration_allowed {
                return Err(self.tokens.error("unsupported local declaration"));
            }
            self.tokens.next();
            if self.tokens.eat("*") {
                self.local_reference(&kind, read_only)?;
                return Ok(false);
            }
            let name = self.tokens.identifier()?;
            if self.binding(name).is_some() {
                return Err(self
                    .tokens
                    .error("C local would shadow an existing binding"));
            }
            let slot = self.function.params.len() + self.function.locals.len();
            if slot >= 256 {
                return Err(Error::Limit);
            }
            let value = if !read_only
                && matches!(
                    self.schema.types[&kind],
                    Type::Reference(_)
                        | Type::ResourceRef(_)
                        | Type::Edge(_)
                        | Type::Record {
                            protection: Some(
                                idl::Protection::Relation { .. }
                                    | idl::Protection::MemoryResource
                                    | idl::Protection::ResourceAlias(_)
                            ),
                            ..
                        }
                )
                && self.tokens.at(";")
            {
                None
            } else {
                self.tokens.expect("=")?;
                Some(self.initializer(&kind, 0)?)
            };
            self.tokens.expect(";")?;
            self.add(name, slot, &kind, read_only, false)?;
            self.function.locals.push(kind);
            if let Some(value) = value {
                value.emit(&mut self.function.code);
                self.function.code.push(Instruction::Index(0x03, slot));
            } else {
                self.variables
                    .last_mut()
                    .expect("declared local")
                    .1
                    .initialized = false;
            }
            return Ok(false);
        }
        if read_only {
            return Err(self.tokens.error("unsupported const declaration"));
        }
        self.assign_local(false)
    }

    fn assign_local(&mut self, indirect: bool) -> Result<bool> {
        let name = self.tokens.identifier()?;
        let binding = if indirect {
            self.referent(name, true)?
        } else {
            self.binding(name)
                .ok_or_else(|| self.tokens.error("expected an assignable local"))?
        };
        if binding.read_only {
            return Err(self
                .tokens
                .error("cannot assign to a const local or policy parameter"));
        }
        let (slot, ty) = (binding.slot, binding.ty.clone());
        self.tokens.expect("=")?;
        let value = self.expression(1, 0)?;
        let value = self.convert(value, &ty)?;
        self.tokens.expect(";")?;
        let store = if indirect {
            if value.stack >= 256 {
                return Err(Error::Limit);
            }
            self.function.code.push(Instruction::Index(0x04, slot));
            Instruction::Simple(0x06)
        } else {
            Instruction::Index(0x03, slot)
        };
        value.emit(&mut self.function.code);
        self.function.code.push(store);
        self.initialize(slot);
        Ok(false)
    }

    fn initializer(&mut self, kind: &str, level: usize) -> Result<Expr> {
        if level > MAX_NESTING {
            return Err(Error::Limit);
        }
        if !self.tokens.eat("{") {
            let value = self.expression(1, 0)?;
            return self.convert(value, kind);
        }
        if matches!(
            self.schema.types[kind],
            Type::Record {
                protection: Some(
                    idl::Protection::MemoryResource | idl::Protection::ResourceAlias(_)
                ),
                ..
            }
        ) {
            return Err(self
                .tokens
                .error("resource records must come from the registered provider"));
        }
        let Type::Record { fields, .. } = &self.schema.types[kind] else {
            return Err(self
                .tokens
                .error("brace initializer requires a record type"));
        };
        if kind == idl::REQUEST_KEY {
            return Err(self
                .tokens
                .error("request keys come from the evaluation context"));
        }
        if fields.is_empty() {
            return Err(self
                .tokens
                .error("empty C record initializers are unsupported"));
        }
        let mut values = Vec::with_capacity(fields.len());
        for (index, (_, field)) in fields.iter().enumerate() {
            if index != 0 {
                self.tokens.expect(",")?;
            }
            let value = self.initializer(field, level + 1)?;
            if value.has_side_effect {
                return Err(self
                    .tokens
                    .error("record initializer cannot contain side effects"));
            }
            values.push(value);
        }
        self.tokens.eat(",");
        self.tokens.expect("}")?;
        Expr::new(kind, Node::Construct(values))
    }

    fn condition(&mut self) -> Result<Expr> {
        self.tokens.expect("(")?;
        let value = self.expression(1, 0)?;
        self.tokens.expect(")")?;
        self.convert(value, BOOL)
    }

    fn expression(&mut self, minimum: u8, level: usize) -> Result<Expr> {
        if level > MAX_NESTING {
            return Err(Error::Limit);
        }
        let mut left = if self.tokens.eat("*") {
            let name = self.tokens.identifier()?;
            let binding = self.referent(name, false)?;
            Expr::new(&binding.ty, Node::Dereference(binding.slot))?
        } else if self.tokens.eat("!") {
            let inner = self.expression(8, level + 1)?;
            Expr::new(
                BOOL,
                Node::Unary(0x23, Box::new(self.convert(inner, BOOL)?)),
            )?
        } else if self.tokens.eat("-") {
            let inner = self.expression(8, level + 1)?;
            let promoted = self.promoted(&inner.ty)?;
            let inner = self.convert(inner, &promoted)?;
            let zero = Expr::new(&promoted, Node::Constant(Literal::Unsigned(0)))?;
            Expr::new(
                &promoted,
                Node::Binary(0x11, false, Box::new(zero), Box::new(inner)),
            )?
        } else {
            self.primary(level + 1)?
        };
        while self.tokens.peek().kind == Kind::Symbol {
            let operator = self.tokens.peek().text;
            let precedence = match operator {
                "||" => 1,
                "&&" => 2,
                "==" | "!=" => 3,
                "<" | "<=" | ">" | ">=" => 4,
                "+" | "-" => 5,
                "*" | "/" | "%" => 6,
                _ => break,
            };
            if precedence < minimum {
                break;
            }
            self.tokens.next();
            let right = self.expression(precedence + 1, level + 1)?;
            left = self.binary(operator, left, right)?;
        }
        Ok(left)
    }

    fn primary(&mut self, level: usize) -> Result<Expr> {
        let token = self.tokens.next();
        let (mut value, mut pointer) = match token.kind {
            Kind::Number => (
                number(token.text)
                    .ok_or_else(|| self.tokens.error("unsupported C integer literal"))?,
                false,
            ),
            Kind::Name if self.tokens.eat("(") => (self.call(token.text, level)?, false),
            Kind::Name => {
                if let Some(binding) = self.binding(token.text) {
                    if !binding.initialized {
                        return Err(self.tokens.error("reference may be uninitialized"));
                    }
                    (
                        Expr::new(&binding.ty, Node::Local(binding.slot))?,
                        binding.pointer,
                    )
                } else if let Some((ty, literal)) = constant(self.schema, token.text) {
                    (Expr::new(ty, Node::Constant(literal))?, false)
                } else {
                    return Err(self.tokens.error(&format!("unknown C name {}", token.text)));
                }
            }
            Kind::Symbol if token.text == "(" => {
                let value = self.expression(1, level)?;
                self.tokens.expect(")")?;
                (value, false)
            }
            _ => return Err(self.tokens.error("expected a supported C expression")),
        };
        while self.tokens.at(".") || self.tokens.at("->") || self.tokens.at("[") {
            if !pointer && self.tokens.eat("[") {
                let Type::Array { element, .. } = &self.schema.types[&value.ty] else {
                    return Err(self.tokens.error("index requires a fixed array"));
                };
                let index = self.expression(1, level + 1)?;
                let index = self.convert(index, U64)?;
                self.tokens.expect("]")?;
                value = Expr::new(
                    element,
                    Node::Binary(0x0c, false, Box::new(value), Box::new(index)),
                )?;
                continue;
            }
            let selector = self.tokens.next().text;
            if pointer != (selector == "->") {
                return Err(self
                    .tokens
                    .error("wrong member access operator for this value"));
            }
            let field = self.tokens.identifier()?;
            let Type::Record { fields, .. } = &self.schema.types[&value.ty] else {
                return Err(self.tokens.error("member access requires a record"));
            };
            let (index, (_, ty)) = fields
                .iter()
                .enumerate()
                .find(|(_, (name, _))| name == field)
                .ok_or_else(|| self.tokens.error(&format!("unknown record field {field}")))?;
            value = Expr::new(ty, Node::Field(Box::new(value), index))?;
            pointer = false;
        }
        if pointer && !matches!(self.schema.types[&value.ty], Type::Handle(_)) {
            return Err(self
                .tokens
                .error("request pointer must be used through a typed field"));
        }
        Ok(value)
    }

    fn call(&mut self, name: &str, level: usize) -> Result<Expr> {
        let input = self.expression(1, level)?;
        if let Some(target) = self.entries.get(name) {
            if self.entry.role != Role::Invariant
                || target.role != Role::Invariant
                || input.ty != VIEW
                || !target.reads.is_subset(&self.entry.reads)
            {
                return Err(self
                    .tokens
                    .error("incompatible invariant call or undeclared reads"));
            }
            self.tokens.expect(")")?;
            // 関数番号は出力時と同じ名前順で決める。
            let index = self
                .entries
                .keys()
                .position(|key| key == name)
                .ok_or(Error::Limit)?;
            return Expr::new(POLICY, Node::Call(index, Box::new(input)));
        }
        if input.ty == CONTEXT {
            if name == "ea_authority_check" {
                return self.authority_check(input, level);
            }
            let accessor = match name {
                "ea_context_subject" => Some((1, idl::OBJECT_REF)),
                "ea_context_request_key" => Some((6, idl::REQUEST_KEY)),
                "ea_context_mode" => Some((2, MODE)),
                "ea_context_before" => Some((3, VIEW)),
                "ea_context_after" if self.entry.has_candidate => Some((4, VIEW)),
                "ea_context_after" => {
                    return Err(self.tokens.error("no candidate view in this policy role"));
                }
                _ => None,
            };
            if let Some((opcode, result)) = accessor {
                self.tokens.expect(")")?;
                return Expr::new(result, Node::Host(opcode, Box::new(input)));
            }
        }
        // C の構造体比較を型ごとの関数で受け、同じ型の二つの参照だけを EQ に渡す。
        if let Some(prefix) = name.strip_suffix("_equal") {
            let valid = match &self.schema.types[&input.ty] {
                Type::Reference(_) | Type::ResourceRef(_) | Type::Edge(_) => {
                    prefix == idl::c_prefix(&input.ty)
                }
                _ => input.ty == idl::OBJECT_REF && prefix == "ea_object_ref",
            };
            self.tokens.expect(",")?;
            let other = self.expression(1, level)?;
            self.tokens.expect(")")?;
            if !valid || input.ty != other.ty {
                return Err(self.tokens.error("expected references of the same type"));
            }
            return Expr::new(
                BOOL,
                Node::Binary(0x20, false, Box::new(input), Box::new(other)),
            );
        }
        let (prefix, opcode) = [
            ("_ref_check", 7),
            ("_ref_erase", 8),
            ("_count", 10),
            ("_ref_at", 11),
            ("_exists", 12),
            ("_read", 13),
            ("_overlap", 16),
            ("_create", 20),
            ("_update", 21),
            ("_destroy", 22),
            ("_link", 23),
            ("_unlink", 24),
        ]
        .into_iter()
        .find_map(|(suffix, opcode)| name.strip_suffix(suffix).map(|prefix| (prefix, opcode)))
        .ok_or_else(|| self.tokens.error(&format!("unsupported C call {name}")))?;
        let kind = self
            .schema
            .types
            .iter()
            .find_map(|(kind, descriptor)| {
                (matches!(
                    descriptor,
                    Type::Record {
                        protection: Some(_),
                        ..
                    }
                ) && prefix == idl::c_prefix(kind))
                .then_some(kind)
            })
            .ok_or_else(|| self.tokens.error(&format!("unsupported C call {name}")))?;
        if let Type::Record {
            protection: Some(idl::Protection::ResourceAlias(target)),
            ..
        } = &self.schema.types[kind]
        {
            if !matches!(opcode, 10 | 11) {
                return Err(self
                    .tokens
                    .error("resource aliases are read-only relations"));
            }
            return self.relation_read(kind, [target, target], opcode + 4, input, level);
        }
        if let Type::Record {
            protection: Some(idl::Protection::Relation { endpoints, .. }),
            ..
        } = &self.schema.types[kind]
        {
            return match opcode {
                10 | 11 => self.relation_read(
                    kind,
                    [&endpoints[0], &endpoints[1]],
                    opcode + 4,
                    input,
                    level,
                ),
                21 => self.relation_change(kind, endpoints, 25, input, level),
                23 | 24 => self.relation_change(kind, endpoints, opcode, input, level),
                _ => Err(self.tokens.error("invalid relation operation")),
            };
        }
        let resource = matches!(
            &self.schema.types[kind],
            Type::Record {
                protection: Some(idl::Protection::MemoryResource),
                ..
            }
        );
        if resource && !matches!(opcode, 10 | 11 | 13 | 16) {
            return Err(self
                .tokens
                .error("invalid operation on a read-only resource"));
        }
        if opcode == 16 {
            if !resource {
                return Err(self.tokens.error("overlap requires a resource type"));
            }
            return self.resource_overlap(kind, input, level);
        }
        if opcode == 8 {
            if input.ty != self.schema.reference_to(kind)? {
                return Err(self
                    .tokens
                    .error("reference erasure requires the declared object type"));
            }
            self.tokens.expect(")")?;
            return Expr::new(
                idl::OBJECT_REF,
                Node::TypedHost(opcode, kind.into(), vec![input], vec![]),
            );
        }
        if opcode >= 23 {
            return Err(self.tokens.error("link and unlink require a relation"));
        }
        if opcode <= 13 {
            return self.object_read(kind, opcode, input, level);
        }
        self.object_change(kind, opcode, input, level)
    }

    fn relation_read(
        &mut self,
        kind: &str,
        endpoints: [&str; 2],
        opcode: u8,
        view: Expr,
        level: usize,
    ) -> Result<Expr> {
        if view.ty != VIEW || !self.entry.reads.contains(kind) {
            return Err(self
                .tokens
                .error("relation read requires a View and a declared read"));
        }

        let mut arguments = vec![view];
        for endpoint in endpoints {
            self.tokens.expect(",")?;
            let reference = self.schema.reference_to(endpoint)?;
            if self.tokens.eat("NULL") {
                arguments.push(Expr::new(reference, Node::Constant(Literal::Null))?);
                continue;
            }

            self.tokens.expect("&")?;
            let value = self.primary(level + 1)?;
            if value.ty != reference || !matches!(value.node, Node::Local(_) | Node::Field(..)) {
                return Err(self.tokens.error("incorrect relation endpoint reference"));
            }
            arguments.push(value);
        }

        let mut outputs = Vec::new();
        if opcode == 14 {
            outputs.push(self.relation_output(U64)?);
        } else {
            self.tokens.expect(",")?;
            let index = self.expression(1, level)?;
            arguments.push(self.convert(index, U64)?);
            outputs.push(self.relation_output(&format!("{kind}Ref"))?);
            for endpoint in endpoints {
                let slot = self.relation_output(self.schema.reference_to(endpoint)?)?;
                if outputs.contains(&slot) {
                    return Err(self.tokens.error("relation outputs must be distinct"));
                }
                outputs.push(slot);
            }
            outputs.push(self.relation_output(kind)?);
        }
        self.tokens.expect(")")?;
        Expr::new(
            STATUS,
            Node::TypedHost(opcode, kind.into(), arguments, outputs),
        )
    }

    fn relation_output(&mut self, expected: &str) -> Result<usize> {
        self.tokens.expect(",")?;
        self.tokens.expect("&")?;
        let name = self.tokens.identifier()?;
        let out = self
            .binding(name)
            .filter(|out| out.ty == expected && !out.pointer && !out.read_only)
            .ok_or_else(|| {
                self.tokens
                    .error("invalid relation output type or destination")
            })?;
        Ok(out.slot)
    }

    fn relation_change(
        &mut self,
        kind: &str,
        endpoints: &[String; 2],
        opcode: u8,
        transition: Expr,
        level: usize,
    ) -> Result<Expr> {
        if self.entry.role != Role::Transition
            || transition.ty != TRANSITION
            || !self.entry.writes.contains(kind)
        {
            return Err(self
                .tokens
                .error("relation mutation requires a Transition and declared writes"));
        }

        let mut arguments = vec![transition];
        let edge = format!("{kind}Ref");
        if opcode == 23 {
            for endpoint in endpoints {
                self.tokens.expect(",")?;
                let value = self.expression(1, level)?;
                if value.ty != self.schema.reference_to(endpoint)? {
                    return Err(self.tokens.error("incorrect link endpoint type"));
                }
                arguments.push(value);
            }
        } else {
            self.tokens.expect(",")?;
            let value = self.expression(1, level)?;
            if value.ty != edge {
                return Err(self.tokens.error("incorrect relation reference type"));
            }
            arguments.push(value);
        }

        if opcode != 24 {
            self.tokens.expect(",")?;
            self.tokens.expect("&")?;
            let name = self.tokens.identifier()?;
            let attrs = self
                .binding(name)
                .filter(|v| v.ty == kind && v.initialized && !v.pointer)
                .ok_or_else(|| self.tokens.error("invalid relation attributes"))?;
            arguments.push(Expr::new(kind, Node::Local(attrs.slot))?);
        }
        let mut outputs = Vec::new();
        if opcode == 23 {
            outputs.push(self.relation_output(&edge)?);
        }
        self.tokens.expect(")")?;
        Expr::new(
            STATUS,
            Node::TypedHost(opcode, kind.into(), arguments, outputs),
        )
    }

    fn authority_check(&mut self, context: Expr, level: usize) -> Result<Expr> {
        // C の引数は汎用参照だが、HOST 5 は型消去前の Ref(T) を受け取る。
        self.tokens.expect(",")?;
        let target = self.expression(1, level)?;
        let Node::TypedHost(8, kind, mut args, _) = target.node else {
            return Err(self
                .tokens
                .error("expected a typed ref_erase call as authority target"));
        };
        if !self.entry.reads.contains(&kind) {
            return Err(self
                .tokens
                .error("authority target requires a declared read"));
        }
        let reference = args.pop().expect("typed reference erasure");
        self.tokens.expect(",")?;
        let rights = self.expression(1, level)?;
        let rights = self.convert(rights, U64)?;
        self.tokens.expect(")")?;
        if reference.has_side_effect || rights.has_side_effect {
            return Err(self
                .tokens
                .error("authority arguments cannot contain side effects"));
        }
        Expr::new(
            POLICY,
            Node::TypedHost(5, kind, vec![context, reference, rights], Vec::new()),
        )
    }

    fn resource_overlap(&mut self, kind: &str, view: Expr, level: usize) -> Result<Expr> {
        if view.ty != VIEW || !self.entry.reads.contains(kind) {
            return Err(self
                .tokens
                .error("overlap requires a View and a declared resource read"));
        }

        let mut arguments = vec![view];
        for _ in 0..2 {
            self.tokens.expect(",")?;
            let reference = self.expression(1, level)?;
            if !matches!(&self.schema.types[&reference.ty], Type::ResourceRef(target) if target == kind)
            {
                return Err(self
                    .tokens
                    .error("overlap requires a matching resource reference"));
            }
            arguments.push(reference);
            for _ in 0..2 {
                self.tokens.expect(",")?;
                let value = self.expression(1, level)?;
                arguments.push(self.convert(value, U64)?);
            }
        }
        if arguments.iter().any(|arg| arg.has_side_effect) {
            return Err(self
                .tokens
                .error("overlap arguments cannot contain side effects"));
        }

        self.tokens.expect(",")?;
        self.tokens.expect("&")?;
        let name = self.tokens.identifier()?;
        let out = self
            .binding(name)
            .filter(|out| out.ty == BOOL && !out.read_only && !out.pointer)
            .ok_or_else(|| self.tokens.error("overlap requires a mutable bool output"))?;
        let slot = out.slot;
        self.tokens.expect(")")?;
        Expr::new(
            STATUS,
            Node::TypedHost(16, kind.into(), arguments, vec![slot]),
        )
    }

    fn object_read(&mut self, kind: &str, opcode: u8, view: Expr, level: usize) -> Result<Expr> {
        if view.ty != VIEW || !self.entry.reads.contains(kind) {
            return Err(self
                .tokens
                .error("object reads require a View and a declared reads target"));
        }
        let mut arguments = vec![view];
        if opcode != 10 {
            self.tokens.expect(",")?;
            let arg = self.expression(1, level)?;
            let arg = if opcode == 11 {
                self.convert(arg, U64)?
            } else if opcode == 7 {
                if arg.ty != idl::OBJECT_REF {
                    return Err(self
                        .tokens
                        .error("reference check requires an object identity"));
                }
                arg
            } else if matches!(&self.schema.types[&arg.ty], Type::Reference(object) | Type::ResourceRef(object) if object == kind)
            {
                arg
            } else {
                return Err(self
                    .tokens
                    .error("object read requires a reference to its target type"));
            };
            arguments.push(arg);
        }
        self.tokens.expect(",")?;
        self.tokens.expect("&")?;
        let name = self.tokens.identifier()?;
        let out = self
            .binding(name)
            .ok_or_else(|| self.tokens.error("unknown out variable"))?;
        let output_type = match opcode {
            10 => out.ty == U64,
            7 | 11 => {
                matches!(&self.schema.types[&out.ty], Type::Reference(object) | Type::ResourceRef(object) if object == kind)
            }
            12 => out.ty == BOOL,
            13 => out.ty == kind,
            _ => unreachable!(),
        };
        if !output_type || out.read_only || out.pointer {
            return Err(self
                .tokens
                .error("object read requires a mutable output of the declared type"));
        }
        let slot = out.slot;
        self.tokens.expect(")")?;
        Expr::new(
            STATUS,
            Node::TypedHost(opcode, kind.into(), arguments, vec![slot]),
        )
    }

    fn object_change(
        &mut self,
        kind: &str,
        opcode: u8,
        transition: Expr,
        level: usize,
    ) -> Result<Expr> {
        if self.entry.role != Role::Transition
            || transition.ty != TRANSITION
            || !self.entry.writes.contains(kind)
        {
            return Err(self
                .tokens
                .error("object mutation requires a Transition and a declared writes target"));
        }
        self.tokens.expect(",")?;
        let mut arguments = vec![transition];
        if opcode != 20 {
            let target = self.expression(1, level)?;
            if !matches!(&self.schema.types[&target.ty], Type::Reference(object) if object == kind)
            {
                return Err(self
                    .tokens
                    .error("object mutation requires a reference to the declared target type"));
            }
            arguments.push(target);
        }
        if matches!(opcode, 20 | 21) {
            if opcode == 21 {
                self.tokens.expect(",")?;
            }
            self.tokens.expect("&")?;
            let name = self.tokens.identifier()?;
            let attributes = self
                .binding(name)
                .ok_or_else(|| self.tokens.error("unknown attributes variable"))?;
            if attributes.pointer || !attributes.initialized || attributes.ty != kind {
                return Err(self.tokens.error(
                    "object mutation requires a local attributes value of the target type",
                ));
            }
            arguments.push(Expr::new(kind, Node::Local(attributes.slot))?);
        }
        let output = if opcode == 20 {
            self.tokens.expect(",")?;
            self.tokens.expect("&")?;
            let name = self.tokens.identifier()?;
            let out = self
                .binding(name)
                .ok_or_else(|| self.tokens.error("unknown out variable"))?;
            if out.read_only
                || out.pointer
                || !matches!(&self.schema.types[&out.ty], Type::Reference(object) if object == kind)
            {
                return Err(self
                    .tokens
                    .error("create requires a mutable output of the target reference type"));
            }
            Some(out.slot)
        } else {
            None
        };
        self.tokens.expect(")")?;
        Expr::new(
            STATUS,
            Node::TypedHost(opcode, kind.into(), arguments, output.into_iter().collect()),
        )
    }

    fn binary(&self, operator: &str, left: Expr, right: Expr) -> Result<Expr> {
        if matches!(operator, "&&" | "||") {
            return Expr::new(
                BOOL,
                Node::ShortCircuit(
                    operator == "&&",
                    Box::new(self.convert(left, BOOL)?),
                    Box::new(self.convert(right, BOOL)?),
                ),
            );
        }
        if (left.has_side_effect && !matches!(right.node, Node::Constant(_)))
            || (right.has_side_effect && !matches!(left.node, Node::Constant(_)))
        {
            return Err(self
                .tokens
                .error("expression has an unsequenced side effect"));
        }
        let (op, invert) = match operator {
            "+" => (0x10, false),
            "-" => (0x11, false),
            "*" => (0x12, false),
            "/" => (0x13, false),
            "%" => (0x14, false),
            "==" => (0x20, false),
            "!=" => (0x20, true),
            "<" => (0x21, false),
            "<=" => (0x22, false),
            ">" => (0x22, true),
            ">=" => (0x21, true),
            _ => unreachable!(),
        };
        let common = if op == 0x20
            && left.ty == right.ty
            && matches!(self.schema.types[&left.ty], Type::Bool | Type::Enum(_))
        {
            left.ty.clone()
        } else {
            self.common_integer(&left.ty, &right.ty)?
        };
        let result = if op >= 0x20 { BOOL } else { &common };
        Expr::new(
            result,
            Node::Binary(
                op,
                invert,
                Box::new(self.convert(left, &common)?),
                Box::new(self.convert(right, &common)?),
            ),
        )
    }

    fn convert(&self, value: Expr, target: &str) -> Result<Expr> {
        if value.ty == target {
            return Ok(value);
        }
        let source = &self.schema.types[&value.ty];
        let target_type = &self.schema.types[target];
        if !is_numeric(source) || !is_numeric(target_type) {
            return Err(self
                .tokens
                .error("conversion between incompatible EA types"));
        }
        Expr::new(target, Node::Unary(0x1c, Box::new(value)))
    }

    fn common_integer(&self, left: &str, right: &str) -> Result<String> {
        let l = self.promoted(left)?;
        let r = self.promoted(right)?;
        let (lb, ls) = self.integer_kind(&l)?;
        let (rb, rs) = self.integer_kind(&r)?;
        let bits = lb.max(rb);
        let signed = if ls == rs {
            ls
        } else if lb == rb {
            false
        } else if lb > rb {
            ls
        } else {
            rs
        };
        Ok(format!("::ea::{}{bits}", if signed { 'I' } else { 'U' }))
    }

    fn promoted(&self, ty: &str) -> Result<String> {
        if ty == BOOL {
            return Ok(I32.into());
        }
        let (bits, _) = self.integer_kind(ty)?;
        Ok(if bits < 32 { I32 } else { ty }.into())
    }

    fn integer_kind(&self, ty: &str) -> Result<(u8, bool)> {
        match self.schema.types[ty] {
            Type::Integer { bits, signed } => Ok((bits, signed)),
            _ => Err(self.tokens.error("expected fixed-width integer operands")),
        }
    }

    fn c_type(&self, name: &str) -> Option<String> {
        let core = match name {
            "int" | "int32_t" => Some(I32),
            "uint32_t" => Some(U32),
            "int64_t" => Some(I64),
            "uint64_t" => Some(U64),
            "int8_t" => Some("::ea::I8"),
            "uint8_t" => Some("::ea::U8"),
            "int16_t" => Some("::ea::I16"),
            "uint16_t" => Some("::ea::U16"),
            "bool" => Some(BOOL),
            "ea_policy_result_t" => Some(POLICY),
            "ea_api_status_t" => Some(STATUS),
            "ea_object_ref_t" => Some(idl::OBJECT_REF),
            "ea_request_key_t" => Some(idl::REQUEST_KEY),
            "ea_request_mode_t" => Some(MODE),
            _ => None,
        };
        core.map(str::to_owned).or_else(|| {
            self.schema.types.iter().find_map(|(kind, descriptor)| {
                (matches!(
                    descriptor,
                    Type::Enum(_)
                        | Type::Record { .. }
                        | Type::Reference(_)
                        | Type::ResourceRef(_)
                        | Type::Edge(_)
                ) && !kind.starts_with("::ea::")
                    && format!("{}_t", idl::c_prefix(kind)) == name)
                    .then(|| kind.clone())
            })
        })
    }
}

fn is_numeric(ty: &Type) -> bool {
    matches!(ty, Type::Integer { .. } | Type::Bool)
}

fn constant<'a>(schema: &'a Schema, name: &str) -> Option<(&'a str, Literal)> {
    if matches!(name, "true" | "false") {
        return Some((BOOL, Literal::Bool(name == "true")));
    }
    for (ty, descriptor) in &schema.types {
        if let Type::Enum(entries) = descriptor {
            // C spellings are independent of the enum names stored in EAMs.
            let member = match ty.as_str() {
                POLICY => match name {
                    "Pass" => Some("POLICY_PASS"),
                    "Reject" => Some("POLICY_REJECT"),
                    "Error" => Some("POLICY_ERROR"),
                    "PolicyLimitExceeded" => Some("POLICY_LIMIT_EXCEEDED"),
                    _ => None,
                },
                STATUS => match name {
                    "Ok" => Some("API_OK"),
                    "ApiLimitExceeded" => Some("API_LIMIT_EXCEEDED"),
                    "EA_API_NOT_FOUND"
                    | "EA_API_INVALID"
                    | "EA_API_OUT_OF_RANGE"
                    | "EA_API_ERROR"
                    | "EA_API_UNRESOLVED_RESOURCE" => name.strip_prefix("EA_"),
                    _ => None,
                },
                MODE => name.strip_prefix("EA_AUTH_"),
                _ => name
                    .strip_prefix(&idl::c_prefix(ty))
                    .and_then(|s| s.strip_prefix('_')),
            };
            if let Some(member) = member
                && let Some((_, value)) = entries.iter().find(|(variant, _)| member == variant)
            {
                return Some((ty, Literal::Unsigned((*value).into())));
            }
        }
    }
    None
}

fn number(text: &str) -> Option<Expr> {
    let end = text.trim_end_matches(['u', 'U', 'l', 'L']).len();
    let digits = &text[..end];
    let suffix = &text[end..];
    if suffix.contains("lL") || suffix.contains("Ll") {
        return None;
    }
    let value = integer(digits)?;
    let non_decimal = digits.len() > 1 && digits.starts_with('0');
    let ty = match suffix.to_ascii_lowercase().as_str() {
        "" if i32::try_from(value).is_ok() => I32,
        "" if non_decimal && u32::try_from(value).is_ok() => U32,
        "" | "ll" if i64::try_from(value).is_ok() => I64,
        "" | "ll" if non_decimal => U64,
        "u" if u32::try_from(value).is_ok() => U32,
        "u" | "ull" | "llu" => U64,
        _ => return None,
    };
    Expr::new(ty, Node::Constant(Literal::Unsigned(value))).ok()
}

fn jump(code: &mut Vec<Instruction>, op: u8) -> usize {
    let index = code.len();
    code.push(Instruction::Index(op, 0));
    index
}

fn patch(code: &mut [Instruction], index: usize) {
    let target = code.len();
    let Instruction::Index(_, address) = &mut code[index] else {
        unreachable!()
    };
    *address = target;
}

// 各関数の最長経路を記録し、共有された呼び出し先も残りの深さで検査する。
pub(super) fn check_calls(functions: &BTreeMap<String, Function>) -> Result<()> {
    let code: Vec<_> = functions.values().collect();
    let mut heights = vec![None; code.len()];
    for index in 0..code.len() {
        check_depth(&code, &mut heights, index, 32)?;
    }
    Ok(())
}

fn check_depth(
    code: &[&Function],
    heights: &mut [Option<usize>],
    index: usize,
    remaining: usize,
) -> Result<usize> {
    if remaining == 0 {
        return Err(Error::Limit);
    }
    match heights[index] {
        Some(0) => return Err(Error::Source("recursive invariant call".into())),
        Some(height) if height <= remaining => return Ok(height),
        Some(_) => return Err(Error::Limit),
        None => heights[index] = Some(0),
    }

    let mut height = 1;
    for ins in &code[index].code {
        if let Instruction::Index(0x32, target) = ins {
            height = height.max(1 + check_depth(code, heights, *target, remaining - 1)?);
        }
    }
    heights[index] = Some(height);
    Ok(height)
}
