use super::storage;
use std::fmt::Write as _;
use std::path::Path;

const USAGE: &str = "usage: cursio screen trace list|show <id>|clean [--json]\n";

pub fn command(args: &[String]) -> Result<(i32, String), String> {
    run(&crate::config::data_dir(), args)
}

fn json(value: &impl serde::Serialize) -> Result<String, String> {
    serde_json::to_string(value).map(|s| s + "\n").map_err(|e| e.to_string())
}

pub(super) fn run(data_dir: &Path, args: &[String]) -> Result<(i32, String), String> {
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    let (words, as_json) = match words.as_slice() {
        [rest @ .., "--json"] => (rest, true),
        rest => (rest, false),
    };
    let explain = |e: std::io::Error| crate::io_words::why(&e);
    let mut out = String::new();
    match words {
        ["list"] => {
            let sessions = storage::list_sessions(data_dir).map_err(explain)?;
            if as_json {
                out = json(&sessions)?;
            } else {
                for session in sessions {
                    let _ = writeln!(out, "{}\t{}\t{} events", session.id, session.started_ms, session.count);
                }
            }
        }
        ["show", id] if *id != "--json" => {
            let session = storage::load_session(data_dir, id).map_err(explain)?;
            if as_json {
                out = json(&session)?;
            } else {
                let _ = writeln!(out, "{}\t{}", session.manifest.id, session.manifest.started_ms);
                for event in session.events {
                    let _ = writeln!(out, "{}\t{:?}\t{:?}", event.at_ms, event.kind, event.summary);
                }
            }
        }
        ["clean"] => {
            let removed = storage::clean_sessions(data_dir).map_err(explain)?;
            out = if as_json { json(&serde_json::json!({ "removed": removed }))? } else { format!("Removed {removed}\n") };
        }
        ["--help" | "-h" | "help"] if !as_json => out.push_str(USAGE),
        _ => return Err(USAGE.trim_end().to_owned()),
    }
    Ok((0, out))
}
