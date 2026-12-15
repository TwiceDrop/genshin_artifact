//! MONA-DSL declarations bind to the same hits used by damage analysis.
mod lexer;
mod parser;
pub(crate) use parser::validate_syntax;

use crate::{
    equipment::Loadout,
    error::finite,
    hit::Bound,
    input::Input,
    panel::{Panel, Piece, Stat},
    special::Damage,
    Failure, Result,
};
use serde_json::{json, Value};

type Id = usize;

#[derive(Clone, Copy)]
enum Component {
    Expectation,
    Critical,
    Plain,
}

impl Component {
    fn get(self, value: Damage) -> f64 {
        match self {
            Self::Expectation => value.expectation,
            Self::Critical => value.critical,
            Self::Plain => value.non_critical,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Binary {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Less,
    Le,
    Greater,
    Ge,
    Eq,
    Ne,
    And,
    Or,
    Min,
    Max,
}

impl Binary {
    fn infix(op: &str) -> Option<(Self, u8)> {
        use Binary::*;
        Some(match op {
            "||" => (Or, 1),
            "&&" => (And, 2),
            "==" => (Eq, 3),
            "!=" => (Ne, 3),
            "<" => (Less, 4),
            "<=" => (Le, 4),
            ">" => (Greater, 4),
            ">=" => (Ge, 4),
            "+" => (Add, 5),
            "-" => (Sub, 5),
            "*" => (Mul, 6),
            "/" => (Div, 6),
            "^" => (Pow, 7),
            _ => return None,
        })
    }
    fn eval(self, a: f64, b: f64) -> f64 {
        use Binary::*;
        match self {
            Add => a + b,
            Sub => a - b,
            Mul => a * b,
            Div => a / b,
            Pow => a.powf(b),
            Less => f64::from(a < b),
            Le => f64::from(a <= b),
            Greater => f64::from(a > b),
            Ge => f64::from(a >= b),
            Eq => f64::from(a == b),
            Ne => f64::from(a != b),
            And => f64::from(a != 0. && b != 0.),
            Or => f64::from(a != 0. || b != 0.),
            Min => a.min(b),
            Max => a.max(b),
        }
    }
}

#[derive(Clone, Copy)]
enum Unary {
    Neg,
    Abs,
    Floor,
    Ceil,
    Sqrt,
    Round,
    Ln,
}

#[derive(Clone, Copy)]
enum Op {
    Constant(f64),
    Property(usize, Stat),
    SetFour(usize, &'static str),
    Transform(usize, crate::transformative::Transform),
    Hit(usize, Component),
    Unary(Unary, Id),
    Binary(Binary, Id, Id),
    Select(Id, Id, Id),
}

impl Op {
    fn eval(
        self,
        read: impl Fn(Id) -> f64,
        hit: impl Fn(usize) -> Result<Damage>,
        panels: &[Panel],
    ) -> Result<f64> {
        Ok(match self {
            Self::Constant(x) => x,
            Self::Property(state, key) => panels[state][key],
            Self::SetFour(state, name) => f64::from(panels[state].has_four_piece(name)),
            Self::Transform(state, rule) => rule.calculate(&panels[state])?,
            Self::Hit(id, part) => part.get(hit(id)?),
            Self::Unary(op, id) => {
                let v = read(id);
                match op {
                    Unary::Neg => -v,
                    Unary::Abs => v.abs(),
                    Unary::Floor => v.floor(),
                    Unary::Ceil => v.ceil(),
                    Unary::Sqrt => v.sqrt(),
                    Unary::Round => v.round(),
                    Unary::Ln => v.ln(),
                }
            }
            Self::Binary(op, a, b) => op.eval(read(a), read(b)),
            Self::Select(cond, a, b) => read(if read(cond) != 0. { a } else { b }),
        })
    }
}

struct Node {
    op: Op,
    position: String,
}

pub struct Plan {
    pub(crate) segmented: bool,
    states: Vec<Loadout>,
    hits: Vec<(usize, Bound)>,
    nodes: Vec<Node>,
    printed: Vec<Output>,
    target: Option<Id>,
}

// A print statement can label numeric results or inspect a whole damage
// branch. Only scalar node IDs are needed by the ranking loop.
enum Output {
    Number(Id),
    Boolean(Id),
    Text(String),
    Hit([Id; 3]),
}

impl Output {
    fn resolve(&self, values: &[f64]) -> Value {
        match self {
            Self::Number(i) => json!(values[*i]),
            Self::Boolean(i) => json!(values[*i] != 0.),
            Self::Text(s) => Value::String(s.clone()),
            Self::Hit([e, c, n]) => {
                json!({"expectation":values[*e],"critical":values[*c],"non_critical":values[*n]})
            }
        }
    }
}

/// Mutable buffers belong to one evaluation thread, never to the shared plan.
#[derive(Default)]
pub struct Scratch {
    pub panels: Vec<Panel>,
    values: Vec<f64>,
    hits: Vec<Damage>,
}

impl Plan {
    pub fn compile(input: &Input, source: &str) -> Result<Self> {
        parser::compile(input, source)
    }
    pub fn require_target(&self) -> Result<()> {
        if self.target.is_none() {
            return Err(Failure::new(
                "dsl",
                "result",
                "a numeric result is required",
            ));
        }
        Ok(())
    }
    fn prepare_panels(
        &self,
        gear: &[&Piece],
        bonus: Option<(Stat, f64)>,
        scratch: &mut Scratch,
    ) -> Result<()> {
        scratch.panels.clear();
        for state in &self.states {
            scratch.panels.push(state.equip(gear, bonus)?);
        }
        Ok(())
    }

    /// Reference interpreter. Resolve each occurrence at the point of use.
    fn direct(&self, panels: &[Panel]) -> Result<Vec<f64>> {
        let mut results = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let value = node.op.eval(
                |i| results[i],
                |i| {
                    let (state, hit) = &self.hits[i];
                    hit.calculate(&panels[*state])
                },
                panels,
            )?;
            results.push(finite("dsl", &node.position, value)?);
        }
        Ok(results)
    }

    pub fn preview(&self, gear: &[&Piece]) -> Result<Value> {
        let mut scratch = Scratch::default();
        self.prepare_panels(gear, None, &mut scratch)?;
        let direct = self.direct(&scratch.panels)?;
        self.graph(&mut scratch)?;
        self.compare(&direct, &scratch.values)?;
        let printed: Vec<_> = self.printed.iter().map(|v| v.resolve(&direct)).collect();
        Ok(json!({"result":self.target.map(|i|direct[i]),"output":printed}))
    }

    /// The batch path evaluates each bound hit once, then executes the
    /// topologically ordered scalar graph without parsing or allocating per node.
    fn graph(&self, scratch: &mut Scratch) -> Result<()> {
        scratch.hits.clear();
        for (state, hit) in &self.hits {
            scratch.hits.push(hit.calculate(&scratch.panels[*state])?);
        }
        scratch.values.clear();
        for node in &self.nodes {
            let value = node.op.eval(
                |i| scratch.values[i],
                |i| Ok(scratch.hits[i]),
                &scratch.panels,
            )?;
            scratch.values.push(finite("graph", &node.position, value)?);
        }
        Ok(())
    }

    fn compare(&self, direct: &[f64], graph: &[f64]) -> Result<()> {
        if let Some((id, (a, b))) = direct
            .iter()
            .zip(graph)
            .enumerate()
            .find(|(_, (a, b))| a != b)
        {
            return Err(Failure::new(
                "compare",
                &self.nodes[id].position,
                format!("direct {a}, graph {b}"),
            ));
        }
        Ok(())
    }

    pub fn score(
        &self,
        gear: &[&Piece],
        bonus: Option<(Stat, f64)>,
        verify: bool,
        scratch: &mut Scratch,
    ) -> Result<f64> {
        self.prepare_panels(gear, bonus, scratch)?;
        self.score_panels(verify, scratch)
    }

    pub(crate) fn base(&self) -> &Loadout {
        &self.states[0]
    }

    pub(crate) fn score_prepared(
        &self,
        gear: &[&Piece],
        base: Panel,
        verify: bool,
        scratch: &mut Scratch,
    ) -> Result<f64> {
        scratch.panels.clear();
        scratch.panels.push(base);
        for state in &self.states[1..] {
            scratch.panels.push(state.equip(gear, None)?);
        }
        self.score_panels(verify, scratch)
    }

    fn score_panels(&self, verify: bool, scratch: &mut Scratch) -> Result<f64> {
        self.graph(scratch)?;
        if verify {
            let direct = self.direct(&scratch.panels)?;
            self.compare(&direct, &scratch.values)?;
        }
        Ok(scratch.values[self.target.expect("checked when preparing the objective")])
    }
}
