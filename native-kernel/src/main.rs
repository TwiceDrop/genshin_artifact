use mona_native::{execute_json, Failure};
use std::io::{self, Read};
use std::process::ExitCode;

fn main() -> ExitCode {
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
