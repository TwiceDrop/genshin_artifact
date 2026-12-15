use serde::Serialize;
use std::fmt;

/// The stage and field are stable across command-line and embedded callers.
#[derive(Clone, Debug, Serialize)]
pub struct Failure {
    pub stage: &'static str,
    pub field: String,
    pub reason: String,
}

pub type Result<T> = std::result::Result<T, Failure>;

impl Failure {
    pub fn new(stage: &'static str, field: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            stage,
            field: field.into(),
            reason: reason.into(),
        }
    }

    pub fn unsupported(field: impl Into<String>, value: impl fmt::Display) -> Self {
        Self::new("input", field, format!("unsupported value {value}"))
    }

    pub fn at(mut self, path: impl fmt::Display) -> Self {
        self.field = format!("{path}.{}", self.field);
        self
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}: {}", self.stage, self.field, self.reason)
    }
}
impl std::error::Error for Failure {}

#[inline]
pub(crate) fn finite(stage: &'static str, field: &str, value: f64) -> Result<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Failure::new(stage, field, "non-finite result"))
    }
}
