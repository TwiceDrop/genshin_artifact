//! Resolve typed aliases while compiling. Only numeric and boolean operations
//! survive into the per-build scoring graph.
use super::*;

#[derive(Clone)]
pub(super) enum Term<'s> {
    /// A syntax-only reference whose value and type depend on execution.
    Deferred,
    Number(Id),
    Boolean(Id),
    Text(String),
    Skill(&'s str),
    Transform(&'s str),
    Hit(usize),
    Triple([Id; 3]),
    Function(&'s str),
}
use Term::*;

impl Term<'_> {
    pub(super) fn kind(&self) -> &'static str {
        match self {
            Deferred => "unbound",
            Number(_) => "number",
            Boolean(_) => "bool",
            Text(_) => "string",
            Skill(_) => "normal_damage",
            Transform(_) => "transformative_damage",
            Hit(_) | Triple(_) => "damage_number",
            Function(_) => "builtin_function",
        }
    }
    fn number(&self, pos: &str) -> Result<Id> {
        if let Number(n) = self {
            Ok(*n)
        } else {
            Err(Failure::new(
                "dsl",
                pos,
                format!("expected number, got {}", self.kind()),
            ))
        }
    }
    fn boolean(&self, pos: &str) -> Result<Id> {
        if let Boolean(n) = self {
            Ok(*n)
        } else {
            Err(Failure::new(
                "dsl",
                pos,
                format!("expected bool, got {}", self.kind()),
            ))
        }
    }
}

impl<'s> Parser<'s> {
    pub(super) fn public_field(field: &str, pos: &str) -> Result<()> {
        if matches!(
            field,
            "moonfall"
                | "moonelectro"
                | "mooncrystallize"
                | "stellarconduct"
                | "stellarswirl_anemo"
                | "stellarswirl_cryo"
        ) {
            return Err(Failure::new(
                "dsl",
                pos,
                format!("removed independent reaction {field}"),
            ));
        }
        Ok(())
    }

    fn triple(&mut self, t: &Term<'s>, pos: &str) -> Result<[Id; 3]> {
        match t {
            Hit(id) => Ok([
                Component::Expectation,
                Component::Critical,
                Component::Plain,
            ]
            .map(|c| self.push(Op::Hit(*id, c), pos.to_owned()))),
            Triple(ids) => Ok(*ids),
            _ => Err(Failure::new("dsl", pos, "expected damage_number")),
        }
    }
    pub(super) fn output(&mut self, t: Term<'s>, pos: &str) -> Result<Output> {
        Ok(match t {
            Number(id) => Output::Number(id),
            Boolean(id) => Output::Boolean(id),
            Text(s) => Output::Text(s),
            Function(name) => Output::Text(format!("[[function `{name}`]]")),
            Hit(_) | Triple(_) => Output::Hit(self.triple(&t, pos)?),
            _ => {
                return Err(Failure::new(
                    "dsl",
                    pos,
                    format!("cannot print {}", t.kind()),
                ))
            }
        })
    }

    pub(super) fn arguments(&mut self) -> Result<Vec<Term<'s>>> {
        let mut args = Vec::new();
        while !self.take(")") {
            args.push(self.expression(1)?);
            if !self.take(",") {
                self.expect(")")?;
                break;
            }
        }
        Ok(args)
    }
    pub(super) fn expression(&mut self, min: u8) -> Result<Term<'s>> {
        let mut left = self.primary()?;
        while let Some((op, priority)) = Binary::infix(self.peek()) {
            if priority < min {
                break;
            }
            let pos = self.here();
            self.cursor += 1;
            let right = self.expression(priority + u8::from(!matches!(op, Binary::Pow)))?;
            if self.syntax_only() {
                if matches!(op, Binary::Div) && matches!(right,Number(n) if self.constant(n)?==0.) {
                    return Err(Failure::new("dsl", pos, "divide by zero"));
                }
                if matches!(left, Deferred) || matches!(right, Deferred) {
                    left = Deferred;
                    continue;
                }
            }
            let (a, b) = match op {
                Binary::And | Binary::Or => (left.boolean(&pos)?, right.boolean(&pos)?),
                Binary::Eq | Binary::Ne if matches!(left, Boolean(_)) => {
                    (left.boolean(&pos)?, right.boolean(&pos)?)
                }
                Binary::Eq | Binary::Ne if matches!((&left, &right), (Text(_), Text(_))) => {
                    let (Text(x), Text(y)) = (&left, &right) else {
                        unreachable!()
                    };
                    let value = (x == y) == matches!(op, Binary::Eq);
                    left = Boolean(self.push(Op::Constant(f64::from(value)), pos));
                    continue;
                }
                _ => (left.number(&pos)?, right.number(&pos)?),
            };
            let id = self.push(Op::Binary(op, a, b), pos);
            left = if priority < 5 {
                Boolean(id)
            } else {
                Number(id)
            };
        }
        Ok(left)
    }
    fn primary(&mut self) -> Result<Term<'s>> {
        let pos = self.here();
        let word = self.peek();
        let mut term = if self.take("(") {
            let t = self.expression(1)?;
            self.expect(")")?;
            t
        } else if self.syntax_only() && self.take("{") {
            // Ordinary DSL accepts expressions as skill arguments. An
            // object's fields are only bound when the skill is executed.
            while !self.take("}") {
                self.id()?;
                self.expect(":")?;
                self.expression(1)?;
                if !self.take(",") {
                    self.expect("}")?;
                    break;
                }
            }
            Deferred
        } else if self.take("-") {
            match self.expression(7)? {
                Deferred => Deferred,
                value => Number(self.push(Op::Unary(Unary::Neg, value.number(&pos)?), pos.clone())),
            }
        } else if word.starts_with(|c: char| c.is_ascii_digit()) {
            self.cursor += 1;
            let value = word
                .parse::<f64>()
                .map_err(|_| Failure::new("dsl", &pos, "invalid number"))?;
            Number(self.push(Op::Constant(value), pos.clone()))
        } else if word.starts_with('"') {
            self.cursor += 1;
            serde_json::from_str::<String>(word)
                .map_err(|e| Failure::new("dsl", &pos, e.to_string()))?;
            Text(word.to_owned())
        } else {
            let name = self.id()?;
            if self.import.as_ref().is_some_and(|i| i.skill_parameters)
                && !matches!(name, "true" | "false")
            {
                return Err(Failure::new(
                    "dsl",
                    pos,
                    "expected constant skill parameter",
                ));
            }
            if let Some((_, token, _, _)) = self.defs.get(name) {
                if *token == "transformative" {
                    Transform(name)
                } else {
                    Skill(name)
                }
            } else if let Some(t) = self.variables.get(name) {
                t.clone()
            } else if matches!(name, "true" | "false") {
                Boolean(self.push(Op::Constant(f64::from(name == "true")), pos.clone()))
            } else if matches!(
                name,
                "type"
                    | "select"
                    | "print"
                    | "abs"
                    | "min"
                    | "max"
                    | "floor"
                    | "ceil"
                    | "round"
                    | "sqrt"
                    | "ln"
            ) {
                Function(name)
            } else if self.syntax_only() {
                Deferred
            } else {
                return Err(Failure::new("dsl", pos, format!("unknown name {name}")));
            }
        };
        loop {
            let member = self.here();
            if self.take("(") {
                if self.syntax_only() {
                    self.arguments()?;
                    term = Deferred;
                    continue;
                }
                let Function(name) = term else {
                    return Err(Failure::new("dsl", member, "not a function"));
                };
                let args = self.arguments()?;
                term = self.call(name, &args, &pos)?;
                continue;
            }
            let key = if self.take(".") {
                self.id()?.to_owned()
            } else if self.take("[") {
                let fixed = self
                    .peek()
                    .starts_with(|c: char| c == '"' || c.is_ascii_digit())
                    && self
                        .tokens
                        .get(self.cursor + 1)
                        .is_some_and(|t| t.text == "]");
                if !fixed
                    && self
                        .import
                        .as_ref()
                        .is_some_and(|i| i.fixed_member(self.tokens[self.cursor - 2].text))
                {
                    return Err(Failure::new("dsl", member, "expected fixed skill member"));
                }
                let value = self.expression(1)?;
                if self.syntax_only() && (!fixed || !matches!(value, Text(_))) {
                    self.expect("]")?;
                    term = Deferred;
                    continue;
                }
                let Text(raw) = value else {
                    return Err(Failure::new("dsl", member, "expected string member"));
                };
                self.expect("]")?;
                if raw.starts_with('"') {
                    serde_json::from_str(&raw)
                        .map_err(|e| Failure::new("dsl", &member, e.to_string()))?
                } else {
                    raw
                }
            } else {
                break;
            };
            term = if self.syntax_only() {
                Self::public_field(&key, &member)?;
                Deferred
            } else {
                self.member(term, &key, &member)?
            };
        }
        Ok(term)
    }

    fn call(&mut self, name: &str, args: &[Term<'s>], pos: &str) -> Result<Term<'s>> {
        match (name, args) {
            ("type", [x]) => Ok(Text(x.kind().to_owned())),
            ("select", [c, a, b]) => {
                let cond = c.boolean(pos)?;
                if a.kind() != b.kind() {
                    return Err(Failure::new(
                        "dsl",
                        pos,
                        "select branches have different types",
                    ));
                }
                let choose = |p: &mut Self, x, y| p.push(Op::Select(cond, x, y), pos.to_owned());
                Ok(match (a, b) {
                    (Number(x), Number(y)) => Number(choose(self, *x, *y)),
                    (Boolean(x), Boolean(y)) => Boolean(choose(self, *x, *y)),
                    (Hit(_) | Triple(_), _) => {
                        let x = self.triple(a, pos)?;
                        let y = self.triple(b, pos)?;
                        Triple(std::array::from_fn(|i| choose(self, x[i], y[i])))
                    }
                    _ => {
                        if self.constant(cond)? != 0. {
                            a.clone()
                        } else {
                            b.clone()
                        }
                    }
                })
            }
            ("min" | "max", [first, rest @ ..]) => {
                let op = if name == "min" {
                    Binary::Min
                } else {
                    Binary::Max
                };
                let mut n = first.number(pos)?;
                for t in rest {
                    n = self.push(Op::Binary(op, n, t.number(pos)?), pos.to_owned());
                }
                Ok(Number(n))
            }
            ("abs" | "floor" | "ceil" | "sqrt" | "round" | "ln", [t]) => {
                let op = match name {
                    "abs" => Unary::Abs,
                    "floor" => Unary::Floor,
                    "ceil" => Unary::Ceil,
                    "sqrt" => Unary::Sqrt,
                    "ln" => Unary::Ln,
                    _ => Unary::Round,
                };
                Ok(Number(
                    self.push(Op::Unary(op, t.number(pos)?), pos.to_owned()),
                ))
            }
            _ => Err(Failure::new(
                "dsl",
                pos,
                format!("unknown function or arity {name}/{}", args.len()),
            )),
        }
    }

    fn member(&mut self, t: Term<'s>, field: &str, pos: &str) -> Result<Term<'s>> {
        match t {
            Transform(name) => {
                let state = self.defs[name].0;
                let rule = crate::transformative::Transform::prepare(&self.inputs[state], field)
                    .map_err(|e| Failure::new("dsl", pos, e.to_string()))?;
                Ok(Number(
                    self.push(Op::Transform(state, rule), pos.to_owned()),
                ))
            }
            Skill(name) => {
                let (state, token, config, infusion) = self.defs[name].clone();
                let input = &self.inputs[state];
                let role = &input.character.name;
                let key = match field {
                    "n" => "normal",
                    "m" => "melt",
                    "v" => "vaporize",
                    n => n,
                };
                let branch = branches::dsl_branch(&input.character, token, key);
                let index = if branches::supports(role) {
                    branches::index(role, token, branch).ok_or_else(|| {
                        Failure::new("dsl", pos, format!("unsupported {role}.{token}.{branch}"))
                    })?
                } else {
                    characters::index(role, token)
                        .map_err(|e| Failure::new("dsl", pos, e.to_string()))?
                };
                let hit = Bound::bind_with_infusion(
                    input,
                    &crate::input::Skill { index, config },
                    branch,
                    infusion,
                )
                .map_err(|e| Failure::new("dsl", pos, e.to_string()))?;
                let id = if let Some(i) = self
                    .plan
                    .hits
                    .iter()
                    .position(|(s, h)| *s == state && h == &hit)
                {
                    i
                } else {
                    self.plan.hits.push((state, hit));
                    self.plan.hits.len() - 1
                };
                Ok(Hit(id))
            }
            Hit(_) | Triple(_) => {
                let part = match field {
                    "expect" | "expectation" | "e" => Component::Expectation,
                    "critical" | "crit" | "c" => Component::Critical,
                    "non_critical" | "non_crit" | "n" => Component::Plain,
                    _ => {
                        return Err(Failure::new(
                            "dsl",
                            pos,
                            format!("unknown component {field}"),
                        ))
                    }
                };
                Ok(Number(match t {
                    Hit(i) => self.push(Op::Hit(i, part), pos.to_owned()),
                    Triple(ids) => ids[part as usize],
                    _ => unreachable!(),
                }))
            }
            _ => Err(Failure::new(
                "dsl",
                pos,
                format!("no member {field} on {}", t.kind()),
            )),
        }
    }
}
