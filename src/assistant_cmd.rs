//! `cursio assistant`: what an assistant's own tools say to the window. `hand` asks the window to show a person work that the assistant would hand to another agent, and `status` says what became of
//! a task that it was given. The command never starts anything and never says yes: it leaves the request (`assistant_hand`), asks the window to show it over the field of the Thread that asks,
//! and tells what the window answered. The yes is a press of the person on that card, and nothing the command is given can stand in for it.

use crate::assistant_hand::{self, Passage, Request};
use crate::assistant_tasks::store::Tasks;
use crate::control::{self, EXIT_REFUSED};
use crate::open_door::{self, Asked, Door, Said};
use std::io::Read;

/// What `--help` says.
const HELP: &str = "cursio assistant hand --title <text> [--statement <text>|-] [--access read|edit] [--folder <dir>] [--file <path>]... [--passage <source>=<text>]... [--press <key>] [--json]
    Asks the window to show a person work that the assistant of this Thread would hand to another agent: who would do it, what it may do, and what would go along. Nothing is started by it. The
    person says yes on the card over the field of this Thread, and only a press there starts the work. `--statement -` reads the words of the task from the standard input. `--access edit`
    means the other agent may change files in a Worktree of its own; the default, `read`, changes nothing. Says the task, which `status` is asked about. The same `--press` is the same request.
cursio assistant status <task> [--json]
    Says where the task stands: `asked`, `waiting`, `running`, `blocked` (a question waits), `uncertain`, `stopped`, `failed`, `complete`, `withdrawn` or `dropped`, with what its Thread asks and, once it
    ended, what it said. It reads the record of the tasks and asks no window.
";

/// `cursio assistant ...`.
pub fn command(rest: &[String]) -> i32 {
    if rest.iter().take_while(|word| word.as_str() != "--").any(|word| word == "--help" || word == "-h") {
        print!("{HELP}");
        return 0;
    }
    let (verb, words) = match rest.split_first() {
        Some((verb, words)) => (verb.as_str(), words),
        None => ("--help", rest),
    };
    match verb {
        "hand" => hand(words),
        "status" => status(words),
        "--help" | "-h" | "help" => {
            print!("{HELP}");
            0
        }
        other => {
            eprintln!("cursio assistant: {other}? (hand or status)");
            2
        }
    }
}

/// What the words of `hand` ask for.
fn read_request(words: &[String]) -> Result<(Request, bool), String> {
    let mut request = Request { access: "read".to_string(), ..Request::default() };
    let mut json = false;
    let mut statement: Option<String> = None;
    let mut at = 0;
    while at < words.len() {
        let word = words[at].as_str();
        let mut value = || -> Result<String, String> {
            at += 1;
            words.get(at).cloned().ok_or_else(|| format!("{word} needs a value"))
        };
        match word {
            "--title" => request.title = value()?,
            "--statement" => statement = Some(value()?),
            "--access" => request.access = value()?,
            "--folder" => request.folder = Some(value()?),
            "--file" => request.files.push(value()?),
            "--press" => request.press = Some(value()?),
            "--passage" => {
                let given = value()?;
                let (source, text) = given.split_once('=').ok_or_else(|| "--passage is <source>=<text>".to_string())?;
                request.passages.push(Passage { source: source.to_string(), text: text.to_string() });
            }
            "--json" => json = true,
            other => return Err(format!("unknown word {other}")),
        }
        at += 1;
    }
    if request.title.trim().is_empty() {
        return Err("--title is needed".to_string());
    }
    if !matches!(request.access.as_str(), "read" | "edit") {
        return Err("--access is read or edit".to_string());
    }
    request.statement = match statement.as_deref() {
        Some("-") | None => {
            let mut text = String::new();
            std::io::stdin().take(assistant_hand::MOST_REQUEST as u64 + 1).read_to_string(&mut text).map_err(|error| crate::io_words::why(&error))?;
            text
        }
        Some(text) => text.to_string(),
    };
    if request.statement.trim().is_empty() {
        return Err("the words of the task are needed: --statement <text>, or the standard input".to_string());
    }
    Ok((request, json))
}

fn hand(words: &[String]) -> i32 {
    let (request, json) = match read_request(words) {
        Ok(read) => read,
        Err(why) => {
            eprintln!("cursio assistant hand: {why}");
            return 2;
        }
    };
    let Some(pane) = control::current_pane() else {
        eprintln!("cursio assistant hand: this is not run from a pane of Cursio, so no Thread is asking ($CURSIO_PANE is not set)");
        return EXIT_REFUSED;
    };
    let key = match assistant_hand::put(&request) {
        Ok(key) => key,
        Err(why) => {
            eprintln!("cursio assistant hand: {why}");
            return 1;
        }
    };
    match open_door::ask(&open_door::question(&Asked::Hand { pane, key: key.clone() })) {
        Door::Answered(text) => match Said::read(&text) {
            Said::Offered(task) => {
                say_task(&task, "asked", json);
                0
            }
            Said::Begun(task) => {
                say_task(&task, "waiting", json);
                0
            }
            Said::Refused(why) => {
                eprintln!("cursio assistant hand: {why}");
                EXIT_REFUSED
            }
            other => {
                eprintln!("cursio assistant hand: the window answered {}", other.line().trim());
                1
            }
        },
        Door::Nobody => {
            eprintln!("cursio assistant hand: no window of Cursio is open, so there is nobody to show it to");
            EXIT_REFUSED
        }
        Door::Failed(why) => {
            eprintln!("cursio assistant hand: {why}");
            1
        }
    }
}

fn say_task(task: &str, state: &str, json: bool) {
    if json {
        println!("{}", serde_json::json!({ "task": task, "state": state }));
    } else {
        println!("task: {task}\nstate: {state}");
    }
}

fn status(words: &[String]) -> i32 {
    let json = words.iter().any(|word| word == "--json");
    let Some(task) = words.iter().find(|word| !word.starts_with("--")) else {
        eprintln!("cursio assistant status: which task? (the id that `hand` said)");
        return 2;
    };
    match assistant_hand::status_of(&Tasks::here(), task) {
        Ok(status) => {
            if json {
                println!("{}", serde_json::to_string(&status).unwrap_or_default());
            } else {
                for line in status.lines() {
                    println!("{line}");
                }
            }
            0
        }
        Err(why) => {
            eprintln!("cursio assistant status: {why}");
            EXIT_REFUSED
        }
    }
}
