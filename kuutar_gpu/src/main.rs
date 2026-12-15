use kuutar_core::{Failure, Result};
use serde_json::{json, Value};

fn run() -> Result<Value> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["devices"] {
        return Ok(json!({"adapters":kuutar_gpu::adapters()?}));
    }
    #[cfg(windows)]
    if args.len() == 2 && args[0] == "execute"
        || args.len() >= 2
            && args[0] == "score"
            && (args.len() == 2 || args.len() == 3 && args[2] == "--detail")
    {
        let adapter = args[1]
            .parse::<u32>()
            .map_err(|e| Failure::new("input", "adapter", e.to_string()))?;
        let start = std::time::Instant::now();
        let mut gpu = kuutar_gpu::Gpu::open(adapter)?;
        let open_us = start.elapsed().as_micros();
        let mut report = if args[0] == "execute" {
            let request = serde_json::from_reader(std::io::stdin().lock())
                .map_err(|e| Failure::new("input", "request", e.to_string()))?;
            let flag = std::sync::atomic::AtomicBool::new(false);
            gpu.execute_with_control(
                request,
                &kuutar_core::SearchControl {
                    cancelled: &flag,
                    progress: &|_| {},
                },
            )?
        } else {
            let request = serde_json::from_reader(std::io::stdin().lock())
                .map_err(|e| Failure::new("input", "request", e.to_string()))?;
            json!(gpu.score(&request, args.len() == 3)?)
        };
        report["open_us"] = json!(open_us);
        return Ok(report);
    }
    Err(Failure::new(
        "input",
        "arguments",
        "Use devices, execute <adapter> or score <adapter> [--detail]",
    ))
}

fn main() {
    match run() {
        Ok(out) => println!("{out}"),
        Err(error) => {
            eprintln!("{}", serde_json::json!({"error":error}));
            std::process::exit(1);
        }
    }
}
