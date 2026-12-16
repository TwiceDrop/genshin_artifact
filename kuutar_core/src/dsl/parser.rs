mod expressions;
mod syntax;
use super::{
    lexer::{lex, position, Token},
    *,
};
use crate::{branches, characters, input::Buff, timeline::Element};
use expressions::Term;
use std::collections::HashMap;

pub(super) fn compile(input: &Input, source: &str) -> Result<Plan> {
    parse(Some(input), source)
}

/// Imports have no recipient, equipment or skill table to bind against.
/// Traverse the same declarations, literals and expression grammar without
/// producing an executable graph or requiring an objective.
pub(crate) fn validate_syntax(source: &str) -> Result<()> {
    parse(None, source).map(drop)
}

fn parse(input: Option<&Input>, source: &str) -> Result<Plan> {
    let tokens = lex(source)?;
    let mut p = Parser {
        import: input.is_none().then(|| syntax::Import::new(&tokens)),
        tokens,
        cursor: 0,
        source,
        buffs: HashMap::new(),
        states: HashMap::new(),
        inputs: input.cloned().into_iter().collect(),
        defs: HashMap::new(),
        variables: HashMap::new(),
        plan: Plan {
            segmented: false,
            states: input
                .map(|i| Loadout::prepare(i, false))
                .transpose()?
                .into_iter()
                .collect(),
            hits: Vec::new(),
            runs: Vec::new(),
            nodes: Vec::new(),
            printed: Vec::new(),
            target: None,
            power: None,
            paired: bounds::PairedHits::default(),
        },
    };
    // Segment declarations are independent of expression order. Resolve
    // their aliases before binding hits, retaining original token positions.
    let mut spans = HashMap::new();
    for keyword in ["buff", "state"] {
        for start in 0..p.tokens.len().saturating_sub(2) {
            if p.tokens[start].text == keyword && p.tokens[start + 2].text == "=" {
                p.plan.segmented = true;
                p.cursor = start;
                p.statement()?;
                spans.insert(start, p.cursor);
            }
        }
    }
    p.cursor = 0;
    while !p.peek().is_empty() {
        if let Some(end) = spans.get(&p.cursor) {
            p.cursor = *end;
        } else {
            p.statement()?;
        }
    }
    if p.syntax_only() {
        return Ok(p.plan);
    }
    p.plan.target = match p.variables.get("result") {
        Some(Term::Number(id)) => Some(*id),
        Some(v) => return Err(p.error(format!("result requires a number, got {}", v.kind()))),
        None => None,
    };
    if p.plan.target.is_none() && p.plan.printed.is_empty() {
        return Err(p.error("expected result or print(...)"));
    }
    Ok(p.plan)
}

struct Parser<'s> {
    import: Option<syntax::Import<'s>>,
    tokens: Vec<Token<'s>>,
    cursor: usize,
    source: &'s str,
    buffs: HashMap<&'s str, Buff>,
    states: HashMap<&'s str, usize>,
    inputs: Vec<Input>,
    defs: HashMap<&'s str, (usize, &'s str, Value, Option<Element>)>,
    variables: HashMap<&'s str, Term<'s>>,
    plan: Plan,
}

impl<'s> Parser<'s> {
    fn syntax_only(&self) -> bool {
        self.import.is_some()
    }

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
    fn field(&mut self) -> Result<String> {
        if !self.peek().starts_with('"') {
            return self.id().map(str::to_owned);
        }
        let value = serde_json::from_str(self.peek()).map_err(|e| self.error(e.to_string()))?;
        self.cursor += 1;
        Ok(value)
    }
    fn literal(&mut self, skill: bool) -> Result<Value> {
        if self.take("{") {
            let mut values = serde_json::Map::new();
            while !self.take("}") {
                let key = self.field()?;
                self.expect(":")?;
                if values.insert(key.clone(), self.literal(skill)?).is_some() {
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
                values.push(self.literal(skill)?);
                if !self.take(",") {
                    self.expect("]")?;
                    break;
                }
            }
            return Ok(Value::Array(values));
        }
        if self.take("null") {
            return Ok(Value::Null);
        }
        if self.peek().starts_with('"') {
            let v = serde_json::from_str(self.peek()).map_err(|e| self.error(e.to_string()))?;
            self.cursor += 1;
            return Ok(v);
        }
        if !skill && self.syntax_only() {
            return self.segment_scalar();
        }
        let term = self.expression(1)?;
        let value = match term {
            Term::Number(id) => {
                let n = self.constant(id)?;
                if n.fract() == 0. && n.abs() <= 9_007_199_254_740_991. {
                    json!(n as i64)
                } else {
                    json!(n)
                }
            }
            Term::Boolean(id) => json!(self.constant(id)? != 0.),
            _ => return Err(self.error("expected constant skill parameter")),
        };
        Ok(value)
    }

    fn constant(&self, id: Id) -> Result<f64> {
        let node = &self.plan.nodes[id];
        let value = match node.op {
            Op::Constant(n) => n,
            Op::Unary(_, a) => {
                let v = self.constant(a)?;
                node.op.eval(|_| v, |_| unreachable!(), &[])?
            }
            Op::Binary(op, a, b) => op.eval(self.constant(a)?, self.constant(b)?),
            Op::Select(c, a, b) => self.constant(if self.constant(c)? != 0. { a } else { b })?,
            _ => {
                return Err(Failure::new(
                    "dsl",
                    &node.position,
                    "expected constant skill parameter",
                ))
            }
        };
        finite("dsl", &node.position, value)
    }

    fn statement(&mut self) -> Result<()> {
        let pos = self.here();
        if self.syntax_only()
            && !matches!(self.peek(), "buff" | "state" | "dmg" | "prop")
            && !self
                .tokens
                .get(self.cursor + 1)
                .is_some_and(|t| t.text == "=")
        {
            self.expression(1)?;
            return Ok(());
        }
        let kind = self.id()?;
        if kind == "print" && self.take("(") {
            let args = self.arguments()?;
            for arg in args {
                let value = self.output(arg, &pos)?;
                self.plan.printed.push(value);
            }
            return Ok(());
        }
        let declaration = matches!(kind, "buff" | "state" | "dmg" | "prop");
        let name = if declaration { self.id()? } else { kind };
        self.expect("=")?;
        let duplicate = if let Some(import) = self.import.as_mut() {
            self.plan.segmented
                && matches!(kind, "prop" | "dmg")
                && !import.declarations.insert(name)
        } else {
            self.defs.contains_key(name) || declaration && self.variables.contains_key(name)
        };
        if duplicate {
            return Err(self.error(format!("duplicate declaration {name}")));
        }
        match kind {
            "buff" => {
                let rule_position = self.here();
                let rule = self.id()?;
                if self.syntax_only() && !crate::effects::known(rule) {
                    return Err(Failure::new(
                        "dsl",
                        rule_position,
                        format!("unknown BUFF {rule}"),
                    ));
                }
                self.expect("(")?;
                let params = self.literal(false)?;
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
            "state" => self.state(name).map_err(|e| {
                if e.stage == "dsl" {
                    e
                } else {
                    Failure::new("dsl", &pos, e.to_string())
                }
            })?,
            "prop" | "dmg" => {
                let role = self.id()?;
                if let Some(input) = self.inputs.first() {
                    let owner = &input.character.name;
                    let model = owner
                        .strip_prefix("Lumine")
                        .is_some_and(|e| role.strip_prefix("Aether") == Some(e));
                    if role != owner && !model {
                        return Err(Failure::new("dsl", pos, format!("wrong owner {role}")));
                    }
                }
                self.expect(".")?;
                let key_pos = self.here();
                let key = self.id()?;
                if self.syntax_only() {
                    Self::public_field(key, &key_pos)?;
                }
                let mut config = json!("NoConfig");
                let mut infusion = None;
                if kind == "dmg" && self.take("(") && !self.take(")") {
                    if self.syntax_only() && !self.plan.segmented {
                        self.expression(1)?;
                    } else {
                        if let Some(import) = &mut self.import {
                            import.skill_parameters = true;
                        }
                        let mut fields = self.literal(true)?;
                        if let Some(import) = &mut self.import {
                            import.skill_parameters = false;
                        }
                        let args = fields
                            .as_object_mut()
                            .ok_or_else(|| self.error("expected skill options"))?;
                        if let Some(input) = self.inputs.first() {
                            if let Some(element) = args.remove("fumo") {
                                if element != "None" {
                                    infusion =
                                        Some(serde_json::from_value(element).map_err(|e| {
                                            Failure::new("dsl", &pos, format!("fumo: {e}"))
                                        })?);
                                }
                            }
                            if !args.is_empty() {
                                config = json!({(input.character.name.clone()):fields});
                            }
                        }
                    }
                    self.expect(")")?;
                }
                let state = if self.take("@") {
                    let alias_pos = self.here();
                    let alias = self.id()?;
                    *self.states.get(alias).ok_or_else(|| {
                        Failure::new("dsl", alias_pos, format!("unknown state {alias}"))
                    })?
                } else {
                    0
                };
                if self.syntax_only() {
                    self.variables.insert(name, Term::Deferred);
                    return Ok(());
                }
                if kind == "dmg" {
                    if key == "transformative" {
                        if config != "NoConfig" || infusion.is_some() {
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
                    self.defs.insert(name, (state, key, config, infusion));
                } else {
                    use Stat::*;
                    if let Some(set) = match key {
                        "clam_four" => Some("OceanHuedClam"),
                        "noblesse_four" => Some("NoblesseOblige"),
                        "viridescent_four" => Some("ViridescentVenerer"),
                        "fury_four" => Some("ThunderingFury"),
                        "pavilion_four" => Some("DesertPavilionChronicle"),
                        _ => None,
                    } {
                        let id = self.push(Op::SetFour(state, set), pos);
                        self.variables.insert(name, Term::Number(id));
                        return Ok(());
                    }
                    let stat = match key {
                        "base_atk" => ATKBase,
                        "crit_attacking" => CriticalAttacking,
                        "crit_pyro" => CriticalPyro,
                        "crit_charged" => CriticalChargedAttack,
                        "crit_burst" => CriticalElementalBurst,
                        "extra_geo" => ExtraDmgGeo,
                        "extra_lunar_crystallize" => ExtraDmgDirectMoonCrystallize,
                        "nicole_grant" => NicoleGrant,
                        "atk" => ATK,
                        "hp" => HP,
                        "def" => DEF,
                        "recharge" => Recharge,
                        "em" => ElementalMastery,
                        "em_all" => ReactionMastery,
                        "crit0" => CriticalRate,
                        "cd0" => CriticalDamage,
                        "heal" => HealingBonus,
                        "stellar_swirl_bonus" => StellarSwirlBonus,
                        "stellar_swirl_flat" => StellarSwirlFlat,
                        "stellar_swirl_base_bonus" => StellarSwirlBaseBonus,
                        "stellar_swirl_crit_damage" => StellarSwirlCritDamage,
                        "stellar_swirl_elevation" => StellarSwirlElevation,
                        "vesna_discipline" => VesnaDiscipline,
                        _ => {
                            return Err(Failure::new("dsl", pos, format!("unknown property {key}")))
                        }
                    };
                    let id = self.push(Op::Property(state, stat), pos);
                    self.variables.insert(name, Term::Number(id));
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
        let mut input = self.inputs.first().cloned();
        let mut fields = std::collections::HashSet::new();
        self.expect("{")?;
        while !self.take("}") {
            let key = self.field()?;
            if !fields.insert(key.clone()) {
                return Err(self.error(format!("duplicate state field {key}")));
            }
            self.expect(":")?;
            if key == "buffs" {
                if let Some(input) = &mut input {
                    input.buffs.clear();
                }
                self.expect("[")?;
                while !self.take("]") {
                    let alias_pos = self.here();
                    let alias = self.id()?;
                    let buff = self.buffs.get(alias).ok_or_else(|| {
                        Failure::new("dsl", alias_pos, format!("unknown BUFF {alias}"))
                    })?;
                    if let Some(input) = &mut input {
                        input.buffs.push(buff.clone());
                    }
                    if !self.take(",") {
                        self.expect("]")?;
                        break;
                    }
                }
            } else {
                if !matches!(key.as_str(), "character" | "weapon") {
                    return Err(self.error(format!("unknown state field {key}")));
                }
                let edits = self.literal(false)?;
                let updates = edits
                    .as_object()
                    .ok_or_else(|| self.error("expected state options"))?;
                if let Some(input) = input.as_mut().filter(|_| !updates.is_empty()) {
                    let (owner, params) = if key == "character" {
                        (&input.character.name, &mut input.character.params)
                    } else {
                        (&input.weapon.name, &mut input.weapon.params)
                    };
                    let target = params
                        .get_mut(owner.as_str())
                        .and_then(Value::as_object_mut)
                        .ok_or_else(|| {
                            self.error(format!(
                                "no options on {owner}: {:?}",
                                updates.keys().collect::<Vec<_>>()
                            ))
                        })?;
                    target.extend(updates.clone());
                }
            }
            if !self.take(",") {
                self.expect("}")?;
                break;
            }
        }
        if !fields.contains("buffs") {
            return Err(self.error("state requires buffs"));
        }
        let state = if let Some(input) = input {
            if let Some(n) = self.inputs.iter().position(|i| i == &input) {
                n
            } else {
                let next = self.inputs.len();
                self.plan.states.push(
                    Loadout::prepare(&input, false).map_err(|e| e.at(format!("state.{name}")))?,
                );
                self.inputs.push(input);
                next
            }
        } else {
            self.states.len()
        };
        if self.states.insert(name, state).is_some() {
            return Err(self.error(format!("duplicate state {name}")));
        }
        Ok(())
    }
}
