//! `cursio assistant`: what an assistant's own tools say to the window. `hand` asks the window to show a person work that the assistant would hand to another agent, and `status` says what became of
//! a task that it was given. The command never starts anything and never says yes: it leaves the request (`assistant_hand`), asks the window to show it over the field of the Thread that asks,
//! and tells what the window answered. The yes is a press of the person on that card, and nothing the command is given can stand in for it.

use crate::assistant_hand::{self, Passage, Request, Target};
use crate::assistant_tasks::store::Tasks;
use crate::control::{self, EXIT_REFUSED};
use crate::open_door::{self, Asked, Door, Said};
use std::io::Read;

pub mod extra;
mod webhook;

/// What `--help` says.
const HELP: &str = "cursio assistant hand --title <text> [--statement <text>|-] [--access read|edit] [--folder <dir>] [--file <path>]... [--passage <source>=<text>]... [--press <key>] [--assistant <id> --binding <id>] [--json]
    Asks the window to show a person work that the assistant of this Thread would hand to another agent: who would do it, what it may do, and what would go along. Nothing is started by it. The
    person says yes on the card over the field of this Thread, and only a press there starts the work. `--statement -` reads the words of the task from the standard input. `--access edit`
    means the other agent may change files in a Worktree of its own; the default, `read`, changes nothing. Says the task, which `status` is asked about. The same `--press` is the same request.
cursio assistant status <task> [--assistant <id> --binding <id>] [--json]
    On either command, give both IDs to require that exact assistant and Thread. They never select a different pane.
    Says where the task stands: `asked`, `waiting`, `running`, `blocked` (a question waits), `uncertain`, `stopped`, `failed`, `complete`, `withdrawn` or `dropped`, with what its Thread asks and, once it
    ended, what it said. It reads the record of the tasks and asks no window.
cursio assistant active|queued|memory --assistant <id> --binding <id> [--json]
    Inspect local tasks, queued message counts or memory review and journal counts for this Project.
    Memory uses the default review interval. Message text, paths and account names stay private.
cursio assistant webhook receive --assistant <id> --channel <id> [--header <value>]
    Read one JSON object from stdin (64 KiB maximum). Supply the shared secret with --header
    or CURSIO_WEBHOOK_HEADER. Prefer the environment to keep it out of command history.
cursio assistant webhook listen --assistant <id> --channel <id> --port <port>
    Accept HTTP/1.1 POST / on 127.0.0.1 only, with Content-Length and X-Cursio-Secret.
    Both commands require an enabled Webhook and JSON strings external_id, sender, chat_id and text.
    Use a unique external_id per message. Repeated deliveries are acknowledged once stored.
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
    if verb == "webhook" { return webhook::command(words) }
    let (words, target) = match targeted(words) {
        Ok(parsed) => parsed,
        Err(why) => {
            eprintln!("cursio assistant: {why}");
            return 2;
        }
    };
    match verb {
        "follow" | "stop" | "workspace" | "remember" | "offer_create" | "roster" | "ask_peer" => extra::command(verb, &words, target.as_ref()),
        "hand" => hand(&words, target.as_ref()),
        "status" => status(&words, target.as_ref()),
        "active" | "queued" | "memory" => inspect(verb, &words, target.as_ref()),
        "--help" | "-h" | "help" => {
            print!("{HELP}");
            0
        }
        other => {
            eprintln!("cursio assistant: {other}? (hand, status, active, queued, memory, webhook, follow, stop, workspace, remember, offer_create, roster or ask_peer)");
            2
        }
    }
}

fn targeted(words: &[String]) -> Result<(Vec<String>, Option<Target>), String> {
    let mut rest = Vec::new();
    let mut assistant = None;
    let mut binding = None;
    let mut args = words.iter();
    while let Some(word) = args.next() {
        let slot = match word.as_str() {
            "--assistant" => &mut assistant,
            "--binding" => &mut binding,
            _ => {
                rest.push(word.clone());
                continue;
            }
        };
        if slot.is_some() {
            return Err(format!("{word} was given twice"));
        }
        *slot = Some(args.next().ok_or_else(|| format!("{word} needs an id"))?.clone());
    }
    let target = match (assistant, binding) {
        (None, None) => None,
        (Some(owner), Some(chat)) => Some(Target { assistant: owner.try_into()?, binding: chat.try_into()? }),
        _ => return Err("give both --assistant and --binding".into()),
    };
    Ok((rest, target))
}

/// What the words of `hand` ask for.
fn read_request(words: &[String]) -> Result<(Request, bool), String> {
    let mut request = Request { access: "read".to_string(), ..Request::default() };
    let mut json = false;
    let mut statement: Option<String> = None;
    let mut seen = std::collections::HashSet::new();
    let mut at = 0;
    while at < words.len() {
        let word = words[at].as_str();
        if matches!(word, "--title" | "--statement" | "--access" | "--folder" | "--press") && !seen.insert(word) {
            return Err(format!("{word} was given twice"));
        }
        let mut value = || -> Result<String, String> {
            at += 1;
            let value = words.get(at).ok_or_else(|| format!("{word} needs a value"))?;
            if matches!(value.as_str(), "--title" | "--statement" | "--access" | "--folder" | "--file" | "--press" | "--passage" | "--json" | "--") {
                return Err(format!("{word} needs a value"));
            }
            Ok(value.clone())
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
    if request.folder.as_ref().is_some_and(|path| path.trim().is_empty()) || request.files.iter().any(|path| path.trim().is_empty()) {
        return Err("--folder and --file need a path".into());
    }
    if let Some(press) = &mut request.press {
        *press = crate::assistant_tasks::line(press, "press", false).map_err(|why| why.to_string())?;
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

/// Bind retries to one conversation. The caller chooses a retry key but
/// cannot collide with another conversation's press or supply CLI flags.
fn tool_press(target: &Target, key: &str) -> Result<String, String> {
    let key = crate::assistant_tasks::line(key, "press", false).map_err(|why| why.to_string())?;
    let identity = format!("{}:{}", target.assistant, target.binding);
    let prefix = format!("mcp-{}-", &crate::sha256::hex(identity.as_bytes())[..32]);
    // The CLI returns its stored key even when the reply is lost. Both
    // that key and the original tool argument must address the same card.
    if let Some(digest) = key.strip_prefix(&prefix)
        && digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Ok(key);
    }
    Ok(format!("{prefix}{}", crate::sha256::hex(key.as_bytes())))
}

/// The task body travels on stdin. The remaining arguments pass through
/// both CLI parsers, including the global help and target switches.
pub fn tool_words(target: &Target, request: &Request) -> Result<Vec<String>, String> {
    use crate::assistant_grants::packet::{MOST_FILES, MOST_PASSAGES, MOST_PASSAGE, MOST_STATEMENT};
    if request.statement.trim().is_empty() || request.statement.len() > MOST_STATEMENT
        || request.statement.contains('\0') || request.title.trim().is_empty()
    {
        return Err(format!("give a title and a statement of 1 to {MOST_STATEMENT} bytes"));
    }
    if request.files.len() > MOST_FILES || request.passages.len() > MOST_PASSAGES {
        return Err(format!("include at most {MOST_FILES} files and {MOST_PASSAGES} passages"));
    }
    let mut args = Vec::new();
    let mut add = |flag: &str, value: &str| -> Result<(), String> {
        if value.trim().is_empty() || value.starts_with("--") || value == "-h" || value.contains('\0') {
            return Err(format!("invalid value for {flag}"));
        }
        args.extend([flag.to_string(), value.to_string()]);
        Ok(())
    };
    add("--title", &request.title)?;
    add("--statement", "-")?;
    add("--access", &request.access)?;
    add("--press", &tool_press(target, request.press.as_deref().ok_or("press is needed")?)?)?;
    if let Some(folder) = &request.folder {
        add("--folder", folder)?;
    }
    for file in &request.files {
        add("--file", file)?;
    }
    for passage in &request.passages {
        if passage.text.len() > MOST_PASSAGE {
            return Err(format!("a passage may have at most {MOST_PASSAGE} bytes"));
        }
        if passage.source.contains('=') || passage.source.trim().is_empty() || passage.text.trim().is_empty() {
            return Err("a passage needs a source without '=' and the selected text".into());
        }
        add("--passage", &format!("{}={}", passage.source, passage.text))?;
    }
    Ok(args)
}

fn hand(words: &[String], target: Option<&Target>) -> i32 {
    let (mut request, json) = match read_request(words) {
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
    let press = request.press.get_or_insert_with(|| format!("hand-{}", crate::assistant_tasks::id::run_token()));
    let press = press.clone();
    // A retry can reach an existing proposal before the window returns a receipt.
    if let Some(expected) = target {
        let book = Tasks::here().read();
        if let Some(prior) = book.by_press(&press) && !expected.matches(prior.owner.as_str(), &prior.caller) {
            eprintln!("cursio assistant hand: that press belongs to another assistant or Thread");
            return EXIT_REFUSED;
        }
    }
    let key = match assistant_hand::put_for(&request, pane, target) {
        Ok(key) => key,
        Err(why) => {
            eprintln!("cursio assistant hand: {why}");
            return 1;
        }
    };
    let question = open_door::question(&Asked::Hand { pane, key: key.clone() });
    let answer = open_door::ask(&question);
    let accepted = assistant_hand::finish(&key);
    resolve(answer, accepted.as_deref(), &press, |id| receipt(&Tasks::here(), &press, id, target, json))
}

// A lost reply can follow a committed proposal. Never send a second
// question. Only a consumed offer can have a matching receipt.
fn resolve(answer: Door, accepted: Option<&str>, press: &str, confirm: impl FnOnce(&str) -> bool) -> i32 {
    match answer {
        Door::Answered(text) => match Said::read(&text) {
            Said::Offered(task) | Said::Begun(task) => {
                if accepted == Some(task.as_str()) && confirm(&task) {
                    return 0;
                }
                eprintln!("cursio assistant hand: the window did not identify this request, retry with --press {press}");
                1
            }
            Said::Refused(why) => {
                eprintln!("cursio assistant hand: {why}");
                EXIT_REFUSED
            }
            other => {
                eprintln!("cursio assistant hand: the window answered {}, retry with --press {press}", other.line().trim());
                1
            }
        },
        Door::Nobody => {
            eprintln!("cursio assistant hand: no window of Cursio is open, so there is nobody to show it to");
            EXIT_REFUSED
        }
        Door::Failed(why) => {
            if accepted.is_some_and(confirm) {
                return 0;
            }
            eprintln!("cursio assistant hand: --press {press}");
            eprintln!("cursio assistant hand: {why}");
            1
        }
    }
}

fn receipt(tasks: &Tasks, press: &str, answer: &str, target: Option<&Target>, json: bool) -> bool {
    let book = tasks.read();
    let Some(task) = book.by_press(press) else { return false };
    if answer != task.id.as_str() || target.is_some_and(|want| !want.matches(task.owner.as_str(), &task.caller)) {
        return false;
    }
    let phase = assistant_hand::observed_phase(task);
    let state = assistant_hand::standing(phase, task.outcome);
    if json {
        let step = assistant_hand::progress(phase, task.round);
        println!("{}", serde_json::json!({
            "task": task.id.as_str(), "state": state, "press": press,
            "phase": step.phase, "round": step.round, "next_action": step.next_action,
        }));
    } else {
        println!("task: {}\nstate: {state}\npress: {press}", task.id.as_str());
    }
    true
}

fn status_args(words: &[String]) -> Option<(&str, bool)> {
    let json = words.iter().any(|word| word == "--json");
    let mut ids = words.iter().filter(|word| word.as_str() != "--json");
    let task = ids.next()?;
    (!task.starts_with("--") && ids.next().is_none()).then_some((task, json))
}

fn status(words: &[String], target: Option<&Target>) -> i32 {
    let Some((task, json)) = status_args(words) else {
        eprintln!("cursio assistant status: which task? (the id that `hand` said)");
        return 2;
    };
    let tasks = Tasks::here();
    let result = match target {
        Some(_) => assistant_hand::status_for(&tasks, task, target),
        None => assistant_hand::status_of(&tasks, task),
    };
    match result {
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

// The normal task loader moves damaged files aside. Inspection must leave even
// a corrupt file in place, and the journal must come from the same read as tidy.
fn document<T: serde::de::DeserializeOwned>(path: &std::path::Path, limit: u64, empty: fn() -> T) -> Option<T> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(empty()),
        Err(_) => return None,
    };
    if !file.metadata().ok()?.is_file() { return None }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).ok()?;
    if bytes.is_empty() { return Some(empty()) }
    if bytes.len() as u64 > limit { return None }
    serde_json::from_slice(&bytes).ok()
}

fn journal_counts(log: Option<&serde_json::Value>, owner: &str, project: &str) -> Option<(usize, u64)> {
    let Some(log) = log else { return Some((0, 0)) };
    let mut entries = 0;
    let mut latest = 0;
    for row in log.as_array()? {
        if row.get("assistant").and_then(|v| v.as_str()) == Some(owner)
            && row.get("project").and_then(|v| v.as_str()) == Some(project) {
            entries += 1;
            latest = latest.max(row.get("at")?.as_u64()?);
        }
    }
    Some((entries, latest))
}

fn inspection(verb: &str, target: &Target, people: &crate::assistants::snapshot::Snapshot,
    data: &std::path::Path) -> Option<serde_json::Value> {
    use crate::assistant_memory::{book::Book, file, scope::Anchor, tidy::TidyDraft};
    use crate::assistant_tasks::{book, file as ledger, phase::Phase, recover};
    use crate::assistants::{agent::Part, opening};
    use serde_json::json;

    if !opening::readable(people) { return None }
    let owner = people.get(&target.assistant)?;
    let binding = owner.bindings.iter().find(|b| b.id == target.binding)?;
    let who = &binding.who;
    let project = &binding.project;
    if binding.part != Part::Talks || !owner.host.is_empty() || !who.host.is_empty() || who.agent != owner.talks.agent
        || !who.account.is_empty() || !binding.is_active()
        || !people.sole_holder_of(binding.conversation.as_deref()?).is_some_and(|(one, b)| one.id == owner.id && b.id == binding.id)
        || people.binding_for_use(&owner.id, &binding.id, who, project).is_err() {
        return None;
    }
    let at = Anchor::check(people, &owner.id, project).ok()?;
    if verb == "memory" {
        let doc = document(&file::place_in(data), file::READ_AT_MOST, file::Doc::empty)?;
        if !(1..=file::VERSION).contains(&doc.version) { return None }
        let (entries, latest) = journal_counts(doc.other.get("memory_journal"), owner.id.as_str(), project.as_str())?;
        let memory = Book::from_loaded(file::Loaded { doc, found: file::Found::Read });
        if memory.has_unread_rows() { return None }
        let groups = memory.groups(&owner.id).ok()?.unwrap_or_default();
        let days = crate::assistant_memory::book::review::DEFAULT_DAYS;
        let draft = TidyDraft::analyze(&memory, at, groups, crate::manager_notes::now(), days);
        return Some(json!({"tidy_actions": draft.review().count(), "review_days": days,
            "journal_entries": entries, "last_entry": latest}));
    }
    let doc = document(&ledger::place_in(data), ledger::READ_AT_MOST, ledger::Doc::empty)?;
    if doc.version != ledger::VERSION { return None }
    let tasks = book::Book::from_loaded(ledger::Loaded { doc, found: ledger::Found::Read });
    if !tasks.unread().is_empty() { return None }
    let mut rows = Vec::new();
    for task in tasks.all() {
        if task.project != *project || task.account != who.account || task.replaced_by.is_some()
            || !recover::current_agents(task, owner) || !recover::supervised_by(task, &owner.id, binding)
            || people.held_for(&owner.id, project, &who.host, task.made).is_err()
            || !people.clear(&owner.id, &who.host, std::path::Path::new(&task.folder)).is_ok_and(|clear| clear.project == *project) {
            continue;
        }
        if verb == "queued" {
            if task.queued() {
                rows.push(json!({"task": task.id.as_str(), "pending": task.carry().ok()?.len()}));
            }
        } else if task.phase != Phase::Ended || task.owes_delivery() {
            rows.push(json!({"task": task.id.as_str(), "state": assistant_hand::standing(task.phase, task.outcome),
                "round": task.round}));
        }
    }
    Some(json!({"tasks": rows}))
}

fn inspect(verb: &str, words: &[String], target: Option<&Target>) -> i32 {
    let Some(target) = target.filter(|_| words.is_empty() || words == ["--json"]) else {
        eprintln!("cursio assistant {verb} --assistant <id> --binding <id> [--json]");
        return 2;
    };
    let people = crate::assistants::store::Store::here().inspect();
    let Some(output) = inspection(verb, target, &people, &crate::config::data_dir()) else {
        eprintln!("cursio assistant {verb}: local records unavailable for this Thread");
        return EXIT_REFUSED;
    };
    if words.is_empty() {
        println!("{output:#}");
    } else {
        println!("{output}");
    }
    0
}

#[cfg(test)]
#[path = "assistant_cmd_inspection_tests.rs"]
mod inspection_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn words(input: &str) -> Vec<String> {
        input.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn only_a_matching_window_and_record_can_report_success() {
        let id = crate::assistant_tasks::id::OperationId::fresh(|_| false).unwrap().to_string();
        let other = crate::assistant_tasks::id::OperationId::fresh(|_| false).unwrap().to_string();
        let accepted = Some(id.as_str());
        for reply in [Said::Offered(id.clone()), Said::Begun(id.clone())] {
            assert_eq!(resolve(Door::Answered(reply.line()), accepted, "p", |task| task == id), 0);
            assert_ne!(resolve(Door::Answered(reply.line()), accepted, "p", |_| false), 0);
            assert_ne!(resolve(Door::Answered(reply.line()), None, "p", |_| panic!("no receipt")), 0);
        }
        for reply in [Said::Offered(other), Said::Begun("bad".into()), Said::Refused(id.clone()), Said::Shown] {
            assert_ne!(resolve(Door::Answered(reply.line()), accepted, "p", |_| panic!("unrelated")), 0);
        }
        assert_eq!(resolve(Door::Failed(String::new()), accepted, "p", |task| task == id), 0);
        assert_ne!(resolve(Door::Failed(String::new()), None, "p", |_| panic!("lost")), 0);
        assert_eq!(resolve(Door::Nobody, None, "p", |_| panic!("offline")), EXIT_REFUSED);
    }

    #[test]
    fn exact_target_requires_two_distinct_kinds_of_id() {
        let owner = crate::assistants::id::AssistantId::fresh(|_| false).unwrap();
        let chat = crate::assistants::id::BindingId::fresh(|_| false).unwrap();
        let flags = format!("--binding {chat} --assistant {owner}");
        let (args, target) = targeted(&words(&format!("--json {flags} task"))).unwrap();
        assert_eq!(args, ["--json", "task"]);
        assert_eq!(target, Some(Target { assistant: owner.clone(), binding: chat.clone() }));
        for bad in [format!("--assistant {owner}"), format!("--binding {chat}"), format!("{flags} {flags}"), format!("--assistant {chat} --binding {owner}")] {
            assert!(targeted(&words(&bad)).is_err());
        }
    }

    #[test]
    fn tool_arguments_round_trip_without_interpreting_task_text_as_flags() {
        let target = Target {
            assistant: crate::assistants::id::AssistantId::fresh(|_| false).unwrap(),
            binding: crate::assistants::id::BindingId::fresh(|_| false).unwrap(),
        };
        let request = Request {
            title: "Check repeated import".into(),
            statement: "--binding is part of the task\n--access edit".into(),
            access: "read".into(),
            files: vec!["input data".into()],
            passages: vec![Passage { source: "notes".into(), text: "a=b".into() }],
            press: Some("retry/review".into()),
            ..Request::default()
        };
        let mut args = tool_words(&target, &request).unwrap();
        assert_eq!(args, tool_words(&target, &request).unwrap());
        let mut other = target.clone();
        other.binding = crate::assistants::id::BindingId::fresh(|_| false).unwrap();
        assert_ne!(args, tool_words(&other, &request).unwrap());
        other.binding = target.binding.clone();
        other.assistant = crate::assistants::id::AssistantId::fresh(|_| false).unwrap();
        assert_ne!(args, tool_words(&other, &request).unwrap());
        let at = args.iter().position(|word| word == "--statement").unwrap();
        assert_eq!(args[at + 1], "-");
        args[at + 1] = request.statement.clone();
        let (words, scope) = targeted(&args).unwrap();
        assert!(scope.is_none());
        let mut expected = request.clone();
        expected.press = Some(tool_press(&target, request.press.as_deref().unwrap()).unwrap());
        assert_eq!(read_request(&words).unwrap().0, expected);
        for bad in ["--assistant", "--binding", "--access", "--help", "--", "-h", "x\0y"] {
            let mut changed = request.clone();
            changed.files.push(bad.into());
            assert!(tool_words(&target, &changed).is_err());
        }
    }

    #[test]
    fn both_the_original_key_and_the_returned_receipt_recover_the_same_offer() {
        let target = Target {
            assistant: crate::assistants::id::AssistantId::fresh(|_| false).unwrap(),
            binding: crate::assistants::id::BindingId::fresh(|_| false).unwrap(),
        };
        let key = tool_press(&target, "review-delta").unwrap();
        assert_eq!(tool_press(&target, &key).unwrap(), key);
        assert_ne!(tool_press(&target, "recheck").unwrap(), key);
        let mut next = target.clone();
        next.binding = crate::assistants::id::BindingId::fresh(|_| false).unwrap();
        assert_ne!(tool_press(&next, &key).unwrap(), key);
    }

    #[test]
    fn hand_preserves_scope_and_retry_identity() {
        let args = words("--title Check --statement Review --file a --file b --passage log=a=b --press p1 --json");
        let (request, json) = read_request(&args).unwrap();
        assert!(json);
        assert_eq!(request.access, "read");
        assert_eq!(request.files, ["a", "b"]);
        assert_eq!(request.passages[0].text, "a=b");
        assert_eq!(request.press.as_deref(), Some("p1"));
        assert_eq!(read_request(&args).unwrap().0, request);
    }

    #[test]
    fn ambiguous_or_incomplete_arguments_never_reach_the_window() {
        for tail in ["--press", "--press --json", "--press p --press q", "--access read --access edit", "--access delete", "--passage log", "--unknown"] {
            assert!(read_request(&words(&format!("--title Check --statement Review {tail}"))).is_err(), "{tail}");
        }
        for args in ["--json", "a b", "a --other", "--other a"] {
            assert!(status_args(&words(args)).is_none());
        }
        assert_eq!(status_args(&words("--json a")), Some(("a", true)));
    }
}
