//! Optional desktop compute backend. The native engine remains usable without
//! this crate on Windows and Android. Unsupported devices are reported.
use kuutar_core::{Failure, Result};
use serde::Serialize;

#[cfg(windows)]
mod batch;
#[cfg(windows)]
mod d3d;
#[cfg(windows)]
mod request;
#[cfg(windows)]
pub use batch::{Batch, Gpu, Hit, Path, Row, Stats};
pub use kuutar_core::numeric::Request;

#[derive(Clone, Debug, Serialize)]
pub struct Adapter {
    pub index: u32,
    pub name: String,
    pub vendor: u32,
    pub device: u32,
    pub dedicated_bytes: usize,
    pub software: bool,
    pub double_precision: bool,
    pub extended_doubles: bool,
    pub unavailable: Option<String>,
}

pub fn adapters() -> Result<Vec<Adapter>> {
    #[cfg(windows)]
    {
        d3d::enumerate()
    }
    #[cfg(not(windows))]
    {
        Err(Failure::unsupported("gpu.platform", std::env::consts::OS))
    }
}

fn error(at: &str, msg: impl ToString) -> Failure {
    Failure::new("gpu", at, msg.to_string())
}
