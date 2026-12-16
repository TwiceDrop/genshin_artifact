use kuutar_core::{execute_json, Failure};
use std::io::{self, BufRead, Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--json-lines") {
        return match process_lines() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!(
                    "{}",
                    serde_json::json!({"error":Failure::new("transport","stdio",e.to_string())})
                );
                ExitCode::FAILURE
            }
        };
    }
    let mut body = String::new();
    let result = io::stdin()
        .read_to_string(&mut body)
        .map_err(|e| Failure::new("read", "stdin", e.to_string()))
        .and_then(|_| execute_json(&body));
    match result {
        Ok(output) => {
            println!("{output}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{}", serde_json::json!({"error":error}));
            ExitCode::FAILURE
        }
    }
}

/// A long-lived caller can keep the compiled rule tables in memory. Each line
/// is an independent request and receives a single result or structured error.
fn process_lines() -> io::Result<()> {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let result = execute_json(&line?).unwrap_or_else(|e| serde_json::json!({"error":e}));
        writeln!(out, "{result}")?;
        out.flush()?;
    }
    Ok(())
}
