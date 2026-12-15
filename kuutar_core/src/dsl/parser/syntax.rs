use super::*;
use std::collections::HashSet;

/// Only imports need to recognize possible damage aliases before resolving
/// objects. At execution the bound types themselves identify each member.
pub(super) struct Import<'s> {
    pub declarations: HashSet<&'s str>,
    pub skill_parameters: bool,
    damage: HashSet<&'s str>,
}

impl<'s> Import<'s> {
    pub fn new(tokens: &[Token<'s>]) -> Self {
        let mut damage = HashSet::new();
        if tokens.iter().any(|t| t.text == "[") {
            let mut aliases = HashMap::<&str, Vec<&str>>::new();
            let mut pending = Vec::new();
            for (i, pair) in tokens.windows(2).enumerate() {
                if pair[0].text == "dmg" {
                    pending.push(pair[1].text);
                }
                if pair[1].text == "=" {
                    if let Some(head) = tokens[i + 2..].iter().find(|t| t.text != "(") {
                        aliases.entry(head.text).or_default().push(pair[0].text);
                    }
                }
            }
            while let Some(name) = pending.pop() {
                if damage.insert(name) {
                    if let Some(next) = aliases.remove(name) {
                        pending.extend(next);
                    }
                }
            }
        }
        Self {
            damage,
            declarations: HashSet::new(),
            skill_parameters: false,
        }
    }

    pub fn fixed_member(&self, receiver: &str) -> bool {
        receiver == ")" || self.damage.contains(receiver)
    }
}

impl Parser<'_> {
    /// BUFF and equipment state fields are data, unlike skill expressions.
    pub(super) fn segment_scalar(&mut self) -> Result<Value> {
        if self.take("true") {
            return Ok(Value::Bool(true));
        }
        if self.take("false") {
            return Ok(Value::Bool(false));
        }
        let negative = self.take("-");
        let text = self.peek();
        let value = text
            .parse::<f64>()
            .map_err(|_| self.error("expected a literal value"))?;
        let value = finite("dsl", &self.here(), value)?;
        self.cursor += 1;
        Ok(json!(if negative { -value } else { value }))
    }
}
