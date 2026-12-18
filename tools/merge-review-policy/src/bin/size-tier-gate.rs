//! Size-tier AI approval gate CLI.
//!
//! Reads one GitHub PR JSON payload from a file (`--pr-json PATH`) or stdin
//! and prints the `size_tier::evaluate_pr` verdict. Exit status:
//! - 0 when the verdict passes (or the PR is exempt),
//! - 1 when the tier is not satisfied,
//! - 2 on malformed/missing input (fail closed).
//!
//! The payload needs `createdAt` (string), a changed-file count
//! (`filesChanged` number and/or `files` array), and `labels` (array of
//! `{name}`). See `src/size_tier.rs` for the policy.
use atto_merge_review_policy::size_tier::evaluate_pr;
use std::env;
use std::fs;
use std::io::Read;
use std::process::ExitCode;

fn run() -> Result<ExitCode, String> {
    let raw: Vec<String> = env::args().skip(1).collect();
    let payload = match raw.as_slice() {
        [] => {
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .map_err(|e| format!("failed reading PR JSON from stdin: {e}"))?;
            buf
        }
        [first] if first == "--help" || first == "-h" => {
            eprintln!("usage: size-tier-gate [--pr-json PATH]   (reads PR JSON from stdin when PATH omitted)");
            return Ok(ExitCode::SUCCESS);
        }
        _ => {
            let mut it = raw.iter();
            let flag = it.next().expect("checked above");
            if flag != "--pr-json" {
                return Err(format!("unknown argument: {flag}"));
            }
            let path = it.next().ok_or("--pr-json requires a path")?;
            if it.next().is_some() {
                return Err("unexpected trailing arguments".into());
            }
            fs::read_to_string(path).map_err(|e| format!("failed reading {path}: {e}"))?
        }
    };
    let pr: serde_json::Value =
        serde_json::from_str(&payload).map_err(|e| format!("PR JSON does not parse: {e}"))?;
    let verdict = evaluate_pr(&pr)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&verdict).expect("verdict is serializable")
    );
    let pass = verdict
        .get("pass")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    Ok(if pass {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("size-tier-gate: {message}");
            ExitCode::from(2)
        }
    }
}
