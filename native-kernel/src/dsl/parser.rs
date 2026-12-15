mod expressions;
use super::{
    lexer::{lex, position, Token},
    *,
};
use crate::{branches, characters, input::Buff, timeline::Element};
use expressions::Term;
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
            segmented: false,
            states: vec![Loadout::prepare(input, false)?],
            hits: Vec::new(),
            nodes: Vec::new(),
            printed: Vec::new(),
            target: None,
        },
    };
    // Segment declarations are independent of expression order. Resolve
    // their aliases before binding hits, retaining original token positions.
    let mut spans = HashMap::new();
    for keyword in ["buff", "state"] {
        for start in 0..p.tokens.len().saturating_sub(2) {
            if p.tokens[start].text == keyword && p.tokens[start + 2].text == "=" {
                p.cursor = start;
                p.statement()?;
                spans.insert(start, p.cursor);
            }
        }
    }
    p.plan.segmented = !spans.is_empty();
    p.cursor = 0;
    while !p.peek().is_empty() {
        if let Some(end) = spans.get(&p.cursor) {
            p.cursor = *end;
        } else {
            p.statement()?;
        }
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
        if self.take("null") {
            return Ok(Value::Null);
        }
        if self.peek().starts_with('"') {
            let v = serde_json::from_str(self.peek()).map_err(|e| self.error(e.to_string()))?;
            self.cursor += 1;
            return Ok(v);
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
            "state" => self.state(name).map_err(|e| {
                if e.stage == "dsl" {
                    e
                } else {
                    Failure::new("dsl", &pos, e.to_string())
                }
            })?,
            "prop" | "dmg" => {
                let role = self.id()?;
                let owner = &self.inputs[0].character.name;
                let model = owner
                    .strip_prefix("Lumine")
                    .is_some_and(|e| role.strip_prefix("Aether") == Some(e));
                if role != owner && !model {
                    return Err(Failure::new("dsl", pos, format!("wrong owner {role}")));
                }
                self.expect(".")?;
                let key = self.id()?;
                let mut config = json!("NoConfig");
                let mut infusion = None;
                if kind == "dmg" && self.take("(") && !self.take(")") {
                    let mut fields = self.literal()?;
                    let args = fields
                        .as_object_mut()
                        .ok_or_else(|| self.error("expected skill options"))?;
                    if let Some(element) = args.remove("fumo") {
                        if element != "None" {
                            infusion =
                                Some(serde_json::from_value(element).map_err(|e| {
                                    Failure::new("dsl", &pos, format!("fumo: {e}"))
                                })?);
                        }
                    }
                    if !args.is_empty() {
                        config = json!({(self.inputs[0].character.name.clone()):fields});
                    }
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
                if !updates.is_empty() {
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
}
