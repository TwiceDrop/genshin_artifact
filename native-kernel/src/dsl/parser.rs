use super::{
    lexer::{lex, position, Token},
    *,
};
use crate::{
    branches, characters,
    input::{Buff, Skill},
};
use std::collections::HashMap;

pub(super) fn compile(input: &Input, source: &str) -> Result<Plan> {
    let mut p = Parser {
        tokens: lex(source)?,
        cursor: 0,
        source,
        buffs: HashMap::new(),
        states: HashMap::new(),
        inputs: vec![input.clone()],
        defs: HashMap::new(),
        variables: HashMap::new(),
        plan: Plan {
            states: vec![Loadout::prepare(input, false)?],
            hits: Vec::new(),
            nodes: Vec::new(),
            printed: Vec::new(),
            target: None,
        },
    };
    while !p.peek().is_empty() {
        p.statement()?;
    }
    p.plan.target = p.variables.get("result").copied();
    if p.plan.target.is_none() && p.plan.printed.is_empty() {
        return Err(p.error("expected result or print(...)"));
    }
    Ok(p.plan)
}

struct Parser<'s> {
    tokens: Vec<Token<'s>>,
    cursor: usize,
    source: &'s str,
    buffs: HashMap<&'s str, Buff>,
    states: HashMap<&'s str, usize>,
    inputs: Vec<Input>,
    defs: HashMap<&'s str, (usize, &'s str, Value)>,
    variables: HashMap<&'s str, Id>,
    plan: Plan,
}

impl<'s> Parser<'s> {
    fn peek(&self) -> &'s str {
        self.tokens[self.cursor].text
    }
    fn here(&self) -> String {
        position(self.source, self.tokens[self.cursor].offset)
    }
    fn error(&self, reason: impl Into<String>) -> Failure {
        Failure::new("dsl", self.here(), reason)
    }
    fn take(&mut self, expected: &str) -> bool {
        if self.peek() == expected {
            self.cursor += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, expected: &str) -> Result<()> {
        if self.take(expected) {
            Ok(())
        } else {
            Err(self.error(format!("expected '{expected}', got '{}'", self.peek())))
        }
    }
    fn id(&mut self) -> Result<&'s str> {
        let text = self.peek();
        if !text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            return Err(self.error("expected identifier"));
        }
        self.cursor += 1;
        Ok(text)
    }
    fn push(&mut self, op: Op, position: String) -> Id {
        let id = self.plan.nodes.len();
        self.plan.nodes.push(Node { op, position });
        id
    }
    fn literal(&mut self) -> Result<Value> {
        if self.take("{") {
            let mut values = serde_json::Map::new();
            while !self.take("}") {
                let key = if self.peek().starts_with('"') {
                    self.literal()?.as_str().unwrap().to_owned()
                } else {
                    self.id()?.to_owned()
                };
                self.expect(":")?;
                if values.insert(key.clone(), self.literal()?).is_some() {
                    return Err(self.error(format!("duplicate key {key}")));
                }
                if !self.take(",") {
                    self.expect("}")?;
                    break;
                }
            }
            return Ok(Value::Object(values));
        }
        if self.take("[") {
            let mut values = Vec::new();
            while !self.take("]") {
                values.push(self.literal()?);
                if !self.take(",") {
                    self.expect("]")?;
                    break;
                }
            }
            return Ok(Value::Array(values));
        }
        let negative = self.take("-");
        let word = self.peek();
        let value = if word.starts_with(|c: char| c.is_ascii_digit()) {
            let mut number = word
                .parse::<f64>()
                .map_err(|_| self.error("invalid number"))?;
            if negative {
                number = -number;
            }
            finite("dsl", &self.here(), number)?;
            if number.fract() == 0. && number.abs() <= 9_007_199_254_740_991. {
                json!(number as i64)
            } else {
                json!(number)
            }
        } else if !negative && (word.starts_with('"') || matches!(word, "true" | "false" | "null"))
        {
            serde_json::from_str(word).map_err(|e| self.error(e.to_string()))?
        } else {
            return Err(self.error("expected constant value"));
        };
        self.cursor += 1;
        Ok(value)
    }

    fn statement(&mut self) -> Result<()> {
        let pos = self.here();
        let kind = self.id()?;
        if kind == "print" && self.take("(") {
            let args = self.arguments()?;
            self.plan.printed.extend(args);
            return Ok(());
        }
        let declaration = matches!(kind, "buff" | "state" | "dmg" | "prop");
        let name = if declaration { self.id()? } else { kind };
        self.expect("=")?;
        if self.defs.contains_key(name) || declaration && self.variables.contains_key(name) {
            return Err(self.error(format!("duplicate declaration {name}")));
        }
        match kind {
            "buff" => {
                let rule = self.id()?;
                self.expect("(")?;
                let params = self.literal()?;
                self.expect(")")?;
                if !params.is_object() {
                    return Err(self.error("expected BUFF options"));
                }
                let buff = Buff {
                    name: rule.to_owned(),
                    config: json!({(rule):params}),
                    lock: None,
                    source: None,
                    recipient: None,
                };
                if self.buffs.insert(name, buff).is_some() {
                    return Err(self.error(format!("duplicate BUFF {name}")));
                }
            }
            "state" => self.state(name)?,
            "prop" | "dmg" => {
                let role = self.id()?;
                if role != self.inputs[0].character.name {
                    return Err(Failure::new("dsl", pos, format!("wrong owner {role}")));
                }
                self.expect(".")?;
                let key = self.id()?;
                let mut config = json!("NoConfig");
                if kind == "dmg" && self.take("(") && !self.take(")") {
                    let fields = self.literal()?;
                    if !fields.is_object() {
                        return Err(self.error("expected skill options"));
                    }
                    config = json!({(role):fields});
                    self.expect(")")?;
                }
                let state = if self.take("@") {
                    let alias = self.id()?;
                    *self
                        .states
                        .get(alias)
                        .ok_or_else(|| self.error(format!("unknown state {alias}")))?
                } else {
                    0
                };
                if kind == "dmg" {
                    if key == "transformative" {
                        if config != "NoConfig" {
                            return Err(Failure::new(
                                "dsl",
                                pos,
                                "transformative has no skill parameters",
                            ));
                        }
                    } else if !branches::supports(role) {
                        characters::index(role, key)
                            .map_err(|e| Failure::new("dsl", &pos, e.reason))?;
                    }
                    self.defs.insert(name, (state, key, config));
                } else {
                    use Stat::*;
                    let stat = match key {
                        "atk" => ATK,
                        "hp" => HP,
                        "def" => DEF,
                        "recharge" => Recharge,
                        "em" => ElementalMastery,
                        "em_all" => ReactionMastery,
                        "crit0" => CriticalRate,
                        "cd0" => CriticalDamage,
                        "heal" => HealingBonus,
                        _ => {
                            return Err(Failure::new("dsl", pos, format!("unknown property {key}")))
                        }
                    };
                    let id = self.push(Op::Property(state, stat), pos);
                    self.variables.insert(name, id);
                }
            }
            _ => {
                let value = self.expression(1)?;
                self.variables.insert(name, value);
            }
        }
        Ok(())
    }

    fn state(&mut self, name: &'s str) -> Result<()> {
        let mut input = self.inputs[0].clone();
        let mut fields = std::collections::HashSet::new();
        self.expect("{")?;
        while !self.take("}") {
            let key = self.id()?;
            if !fields.insert(key) {
                return Err(self.error(format!("duplicate state field {key}")));
            }
            self.expect(":")?;
            if key == "buffs" {
                input.buffs.clear();
                self.expect("[")?;
                while !self.take("]") {
                    let alias = self.id()?;
                    let buff = self
                        .buffs
                        .get(alias)
                        .ok_or_else(|| self.error(format!("unknown BUFF {alias}")))?;
                    input.buffs.push(buff.clone());
                    if !self.take(",") {
                        self.expect("]")?;
                        break;
                    }
                }
            } else {
                let (owner, params) = match key {
                    "character" => (&input.character.name, &mut input.character.params),
                    "weapon" => (&input.weapon.name, &mut input.weapon.params),
                    _ => return Err(self.error(format!("unknown state field {key}"))),
                };
                let edits = self.literal()?;
                let updates = edits
                    .as_object()
                    .ok_or_else(|| self.error("expected state options"))?;
                let target = params
                    .get_mut(owner.as_str())
                    .and_then(Value::as_object_mut)
                    .ok_or_else(|| self.error(format!("no options on {owner}")))?;
                target.extend(updates.clone());
            }
            if !self.take(",") {
                self.expect("}")?;
                break;
            }
        }
        if !fields.contains("buffs") {
            return Err(self.error("state requires buffs"));
        }
        let state = if let Some(n) = self.inputs.iter().position(|i| i == &input) {
            n
        } else {
            let next = self.inputs.len();
            self.plan
                .states
                .push(Loadout::prepare(&input, false).map_err(|e| e.at(format!("state.{name}")))?);
            self.inputs.push(input);
            next
        };
        if self.states.insert(name, state).is_some() {
            return Err(self.error(format!("duplicate state {name}")));
        }
        Ok(())
    }

    fn arguments(&mut self) -> Result<Vec<Id>> {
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

    fn expression(&mut self, min: u8) -> Result<Id> {
        let mut left = self.primary()?;
        while let Some((op, priority)) = Binary::infix(self.peek()) {
            if priority < min {
                break;
            }
            let pos = self.here();
            self.cursor += 1;
            let right = self.expression(priority + u8::from(!matches!(op, Binary::Pow)))?;
            left = self.push(Op::Binary(op, left, right), pos);
        }
        Ok(left)
    }

    fn primary(&mut self) -> Result<Id> {
        let pos = self.here();
        let word = self.peek();
        let op = if self.take("(") {
            let result = self.expression(1)?;
            self.expect(")")?;
            return Ok(result);
        } else if self.take("-") {
            Op::Unary(Unary::Neg, self.expression(7)?)
        } else if word.starts_with(|c: char| c.is_ascii_digit()) {
            self.cursor += 1;
            Op::Constant(
                word.parse::<f64>()
                    .map_err(|_| Failure::new("dsl", &pos, "invalid number"))?,
            )
        } else {
            let name = self.id()?;
            if self.take("(") {
                let args = self.arguments()?;
                match (name, args.as_slice()) {
                    ("select", [c, a, b]) => Op::Select(*c, *a, *b),
                    ("min", [a, b]) => Op::Binary(Binary::Min, *a, *b),
                    ("max", [a, b]) => Op::Binary(Binary::Max, *a, *b),
                    ("abs", [a]) => Op::Unary(Unary::Abs, *a),
                    ("floor", [a]) => Op::Unary(Unary::Floor, *a),
                    ("ceil", [a]) => Op::Unary(Unary::Ceil, *a),
                    ("sqrt", [a]) => Op::Unary(Unary::Sqrt, *a),
                    ("round", [a]) => Op::Unary(Unary::Round, *a),
                    _ => {
                        return Err(Failure::new(
                            "dsl",
                            pos,
                            format!("unknown function or arity {name}/{}", args.len()),
                        ))
                    }
                }
            } else if let Some((state, token, config)) = self.defs.get(name).cloned() {
                self.expect(".")?;
                if token == "transformative" {
                    let field = self.id()?;
                    let rule =
                        crate::transformative::Transform::prepare(&self.inputs[state], field)
                            .map_err(|e| Failure::new("dsl", &pos, e.to_string()))?;
                    return Ok(self.push(Op::Transform(state, rule), pos));
                }
                let branch = match self.id()? {
                    "n" => "normal",
                    "m" => "melt",
                    "v" => "vaporize",
                    key => key,
                };
                self.expect(".")?;
                let part = match self.id()? {
                    "expect" | "expectation" | "e" => Component::Expectation,
                    "critical" | "crit" | "c" => Component::Critical,
                    "non_critical" | "non_crit" | "n" => Component::Plain,
                    key => {
                        return Err(Failure::new("dsl", pos, format!("unknown component {key}")))
                    }
                };
                let input = &self.inputs[state];
                let role = &input.character.name;
                let index = if branches::supports(role) {
                    branches::index(role, token, branch).ok_or_else(|| {
                        Failure::new("dsl", &pos, format!("unsupported {role}.{token}.{branch}"))
                    })?
                } else {
                    characters::index(role, token)?
                };
                let hit = Bound::bind(input, &Skill { index, config }, branch)
                    .map_err(|e| Failure::new("dsl", &pos, e.to_string()))?;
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
                Op::Hit(id, part)
            } else if let Some(id) = self.variables.get(name) {
                return Ok(*id);
            } else if matches!(name, "true" | "false") {
                Op::Constant(f64::from(name == "true"))
            } else {
                return Err(Failure::new("dsl", pos, format!("unknown name {name}")));
            }
        };
        Ok(self.push(op, pos))
    }
}
