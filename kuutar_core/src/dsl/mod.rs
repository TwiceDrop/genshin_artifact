//! MONA-DSL declarations bind to the same hits used by damage analysis.
mod bounds;
mod powers;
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

#[derive(Clone, Copy, PartialEq)]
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
    #[inline]
    fn eval(
        &self,
        read: impl Fn(Id) -> f64,
        hit: impl Fn(usize) -> Result<Damage>,
        panels: &[Panel],
    ) -> Result<f64> {
        Ok(match *self {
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

struct Run {
    first: Id,
    following: Box<[crate::skills::SharedHit]>,
}

pub struct Plan {
    pub(crate) segmented: bool,
    states: Vec<Loadout>,
    hits: Vec<(usize, Bound)>,
    runs: Vec<Run>,
    nodes: Vec<Node>,
    printed: Vec<Output>,
    target: Option<Id>,
    power: Option<powers::CappedPower>,
    paired: bounds::PairedHits,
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
    panels: Vec<Panel>,
    graph: GraphBuffers,
    ranges: bounds::Buffers,
}

#[derive(Default)]
struct GraphBuffers {
    values: Vec<f64>,
    hits: Vec<Damage>,
}

impl Plan {
    pub fn compile(input: &Input, source: &str) -> Result<Self> {
        let mut plan = parser::compile(input, source)?;
        // Bind consecutive compatible hits once. Their per-build damage values
        // keep the same indices, evaluation order and original skill labels.
        let mut first = 0;
        while first < plan.hits.len() {
            let (state, head) = &plan.hits[first];
            let following: Box<[_]> = plan.hits[first + 1..]
                .iter()
                .map_while(|(next, hit)| match (head, hit) {
                    (Bound::Catalog(a), Bound::Catalog(b)) if state == next => b.shared_hit(a),
                    _ => None,
                })
                .collect();
            let count = 1 + following.len();
            plan.runs.push(Run { first, following });
            first += count;
        }
        Ok(plan)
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
        self.graph::<false>(&scratch.panels, &mut scratch.graph)?;
        self.compare(&direct, &scratch.graph.values)?;
        let printed: Vec<_> = self.printed.iter().map(|v| v.resolve(&direct)).collect();
        Ok(json!({"result":self.target.map(|i|direct[i]),"output":printed}))
    }

    /// The batch path evaluates each bound hit once, then executes the
    /// topologically ordered scalar graph without parsing or allocating per node.
    fn graph<const UPPER: bool>(&self, panels: &[Panel], scratch: &mut GraphBuffers) -> Result<()> {
        scratch.hits.clear();
        for run in &self.runs {
            let (state, hit) = &self.hits[run.first];
            if run.following.is_empty() {
                let panel = &panels[*state];
                let value = match hit {
                    Bound::Catalog(h) if UPPER => h.damage_upper(panel)?,
                    _ => hit.calculate(panel)?,
                };
                scratch.hits.push(value);
            } else if let Bound::Catalog(first) = hit {
                first.calculate_group(&panels[*state], &run.following, &mut scratch.hits)?;
            } else {
                unreachable!("only catalog hits share factors");
            }
        }
        scratch.values.resize(self.nodes.len(), 0.);
        for (index, node) in self.nodes.iter().enumerate() {
            let value = match node.op {
                Op::Hit(i, part) => part.get(scratch.hits[i]),
                Op::Constant(x) => x,
                Op::Binary(op, a, b) => op.eval(scratch.values[a], scratch.values[b]),
                _ => node
                    .op
                    .eval(|i| scratch.values[i], |i| Ok(scratch.hits[i]), panels)?,
            };
            scratch.values[index] = finite("graph", &node.position, value)?;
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
        self.score_panels(&scratch.panels, verify, &mut scratch.graph)
    }

    pub(crate) fn base(&self) -> &Loadout {
        &self.states[0]
    }

    /// Compiled work per build. Multiple references to one bound hit share it.
    pub(crate) fn work_counts(&self) -> (usize, usize, usize) {
        (self.states.len(), self.hits.len(), self.nodes.len())
    }

    /// Check the entire eager graph, including unused expressions. Nonnegative
    /// registers stay monotone under sums, products, min and division by a
    /// strictly positive literal, in the original floating-point order.
    pub(crate) fn supports_damage_bound(&self) -> bool {
        self.states.len() == 1
            && !self.hits.is_empty()
            && self
                .hits
                .iter()
                .all(|(_, hit)| matches!(hit,Bound::Catalog(h) if h.supports_damage_bound()))
            && self.nodes.iter().all(|node| match node.op {
                Op::Constant(x) => x.is_finite() && x >= 0.,
                Op::Hit(..)
                | Op::Property(_, Stat::Recharge)
                | Op::Binary(Binary::Add | Binary::Mul | Binary::Min, ..) => true,
                Op::Binary(Binary::Div, _, denominator) => {
                    matches!(self.nodes[denominator].op,Op::Constant(x) if x>0. && x.is_finite())
                }
                _ => false,
            })
    }

    /// Rank splits by the inputs of the requested score. This hint never
    /// removes a build or changes a bound. Certification still checks every
    /// eager node, including unused hits and zero-weight terms.
    pub(crate) fn damage_inputs(&self, add: &mut impl FnMut(Stat)) {
        use Stat::*;
        for state in &self.states {
            state.conversion_inputs().for_each(&mut *add);
        }
        let mut active = vec![false; self.nodes.len()];
        active[self.target.expect("checked search target")] = true;
        let zero = |i: Id| matches!(self.nodes[i].op, Op::Constant(0.));
        for (i, node) in self.nodes.iter().enumerate().rev() {
            if !active[i] {
                continue;
            }
            match node.op {
                Op::Hit(h, part) => {
                    match &self.hits[h].1 {
                        Bound::Catalog(hit) => hit.damage_inputs(add),
                        Bound::Specific(hit) => hit.damage_inputs(add),
                    }
                    if matches!(part, Component::Expectation) {
                        add(CriticalRate);
                    }
                    if !matches!(part, Component::Plain) {
                        add(CriticalDamage);
                    }
                }
                Op::Property(_, stat) => add(stat),
                Op::Transform(_, rule) => rule.damage_inputs(add),
                Op::Unary(_, a) => active[a] = true,
                Op::Select(c, a, b) => { active[c] = true; active[a] = true; active[b] = true; },
                Op::Binary(Binary::Mul, a, b) if zero(a) || zero(b) => {}
                Op::Binary(_, a, b) => {
                    active[a] = true;
                    active[b] = true;
                }
                _ => {}
            }
        }
    }

    /// Category ratios are fixed for a given set combination. They must
    /// preserve the ordering of the HP, ATK and DEF components of each hit.
    pub(crate) fn monotone_at(&self, p: &Panel) -> bool {
        use Stat::*;
        Loadout::CATEGORY_RATIOS
            .iter()
            .all(|&(key, _)| p[key] >= 0.)
            && p[Recharge] >= 0.
            && self
                .hits
                .iter()
                .all(|(_, h)| matches!(h,Bound::Catalog(a) if a.nonnegative_at(p)))
    }

    /// Used only after the complete plan and all set effects are certified.
    /// The usual graph and direct interpreter always calculate actual scores.
    pub(crate) fn damage_upper(&self, p: &Panel, scratch: &mut Scratch) -> Result<f64> {
        self.graph::<true>(std::slice::from_ref(p), &mut scratch.graph)?;
        Ok(scratch.graph.values[self.target.expect("damage target was checked")])
    }

    pub(crate) fn score_prepared(
        &self,
        gear: &[&Piece],
        base: &Panel,
        verify: bool,
        scratch: &mut Scratch,
    ) -> Result<f64> {
        // The search already built this panel to check the constraints.
        // Only a plan with additional states needs a contiguous owned list.
        if self.states.len() == 1 {
            return self.score_panels(std::slice::from_ref(base), verify, &mut scratch.graph);
        }
        scratch.panels.clear();
        scratch.panels.push(base.clone());
        for state in &self.states[1..] {
            scratch.panels.push(state.equip(gear, None)?);
        }
        self.score_panels(&scratch.panels, verify, &mut scratch.graph)
    }

    fn score_panels(
        &self,
        panels: &[Panel],
        verify: bool,
        scratch: &mut GraphBuffers,
    ) -> Result<f64> {
        // A single bound skill needs neither a hit cache nor scalar registers.
        // Verification and plans with any other hits still use the full graph.
        if let (false, [node], [(state, hit)]) = (verify, &self.nodes[..], &self.hits[..]) {
            if let Op::Hit(0, component) = node.op {
                let value = component.get(hit.calculate(&panels[*state])?);
                return finite("graph", &node.position, value);
            }
        }
        self.graph::<false>(panels, scratch)?;
        if verify {
            let direct = self.direct(panels)?;
            self.compare(&direct, &scratch.values)?;
        }
        Ok(scratch.values[self.target.expect("checked when preparing the objective")])
    }
}
