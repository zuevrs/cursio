//! The second start of a recording. A file `NAME-reopen.jsonl` beside `NAME.jsonl` is the same session opened again in a new program: the window asks for it (`session/load`, or
//! `session/resume` where the agent can only go on from it), the agent tells what was said in it, and the Thread is up again. The case of `NAME` runs both: the first file as the live
//! Thread, the second as the Thread that went back to it, and holds the second to what a person finds when a Thread comes back:
//!
//! - it is asked for the way the agent says it can, with the session's own id, and no new session is made in its place (`reopen-way`);
//! - nothing of what the agent told is left over: every answer of the recording finds the request that the Thread made (`reopen-left`);
//! - the Thread is up again (`reopen-up`) and shows no fault (`reopen-fault`);
//! - its rows are what the wire of the second start says of each call (the rules of `problems_of`);
//! - every row that the first start showed is there again with the same title and the same lines (`details`: what the call printed, the file it changed, the lines that went and came),
//!   and the person's first words are shown once (`history`).
//!
//! A second start has no case of its own. What only it shows, and the Thread gets wrong today, is written in `REOPEN_KNOWN` under the name of the case, with the codes of `Case::known`
//! (the call, or `session` for what is of the whole Thread) and leaves the table with the mend.

use super::*;

/// The ending of the file of a second start.
const REOPEN: &str = "-reopen";

/// One line of what a case gets wrong, as `Case::known` has it: the call, the rule it breaks and what is wrong.
type KnownLine = (&'static str, &'static str, &'static str);

/// What the second start of a case gets wrong today: the name of the case, and its lines as those of `Case::known`.
const REOPEN_KNOWN: &[(&str, &[KnownLine])] = &[
    (
        "claude-2026-12-10-history",
        &[(
            "T3",
            "details",
            "the adapter tells a write that its session is loaded again as one call whose diff has no `diffPatch`: the loaded row has the lines of the file and not the line number that the live row has from the patch (`claude.rs`)",
        )],
    ),
    (
        "devin-2026-12-11-history",
        &[(
            "T2",
            "details",
            "the live read ends with the count that the agent gives of the file (`2 lines`) and the same call told again by `session/load` has no content at all: the count is in no frame of the loaded wire, so the loaded row says nothing (`devin.rs`)",
        )],
    ),
    ("dsh-0.0.1-history", &[("session", "history", "dsh tells nothing of the past in `session/load` (its answer is all it says): what was said is read from dsh's own log of the session (`dsh_history`), which this replay has not")]),
    ("dsh-2026-12-12-commands", &[("session", "history", "dsh tells nothing of the past in its answer to `session/resume` either: what was said is read from dsh's own log of the session (`dsh_history`), which this replay has not")]),
    (
        "hermes-1.0.0-history",
        &[(
            "T3",
            "details",
            "the agent's database keeps the arguments of a write as the model gave them, with the file as `notes.txt`, where the live row has the whole path of the approval's diff (`hermes_written`)",
        )],
    ),
    (
        "hermes-2026-12-12-writes",
        &[(
            "T3",
            "details",
            "the database keeps the two strings of a patch and not the file, so the loaded row shows the line that went and the line that came, and not the lines about them that the live approval's diff had (`hermes_written`)",
        )],
    ),
];

fn reopen_known(name: &str) -> &'static [KnownLine] {
    for (case, known) in REOPEN_KNOWN {
        if *case == name {
            return known;
        }
    }
    &[]
}

/// Whether a recording is the second start of another.
fn is_reopen(name: &str) -> bool {
    name.ends_with(REOPEN)
}

/// What is wrong between the names of the table and the files of the folder: a recording with no case, a case with no recording, and a second start whose first start has no case.
pub(super) fn missing_of(named: &[String], on_disk: &[String]) -> Vec<String> {
    let mut wrong: Vec<String> = on_disk.iter().filter(|name| !is_reopen(name) && !named.contains(name)).map(|name| format!("{name} has no case: it is never run")).collect();
    wrong.extend(named.iter().filter(|name| !on_disk.contains(name)).map(|name| format!("{name} is in the table and is no file")));
    wrong.extend(
        on_disk
            .iter()
            .filter_map(|name| name.strip_suffix(REOPEN).map(|first| (name, first)))
            .filter(|(_, first)| !named.iter().any(|case| case.as_str() == *first))
            .map(|(name, first)| format!("{name} is the second start of {first}, which has no case: it is never run")),
    );
    wrong
}

/// The second start of a case as the moves of a replay; none where the folder has no file of it.
fn reopened_steps(case: &Case) -> Option<Vec<Step>> {
    let name = format!("{}{REOPEN}", case.name);
    folder().join(format!("{name}.jsonl")).is_file().then(|| steps_of(&read(&name)))
}

fn of_session(rule: &'static str, words: String) -> (String, &'static str, String) {
    ("session".to_string(), rule, words)
}

/// Where two rows that are the same call say it differently, in a few words: how many lines each has and the first line that is not the same in both.
fn how_they_differ(first: &[chat::Detail], second: &[chat::Detail]) -> String {
    let at = first.iter().zip(second).position(|(one, other)| one != other).unwrap_or(first.len().min(second.len()));
    let line = |lines: &[chat::Detail]| lines.get(at).map_or("nothing".to_string(), |line| crate::graphemes::head(&format!("{line:?}"), 90).to_string());
    format!("{} lines in the first start and {} in the second, and at line {} the first says {} and the second {}", first.len(), second.len(), at + 1, line(first), line(second))
}

/// What is wrong with the Thread that went back to the session of a recording, as `problems_of` says it: the call (`session` for what is of the whole Thread), the rule and the words.
/// `first` and `wire` are the first start, `live` the Thread that ran it, `second` the second start and `back` the Thread that ran that.
fn reopen_checks(case: &Case, session: &str, first: &[Step], wire: &[WireCall], live: &Rig, second: &[Step], back: &Rig) -> Vec<(String, &'static str, String)> {
    let mut found: Vec<(String, &'static str, String)> = Vec::new();
    // It asked the agent for its session the way the agent says it can, and made no new one.
    let asked: Vec<&str> = back.talk.sent.iter().filter_map(|frame| frame["method"].as_str()).filter(|method| method.starts_with("session/")).collect();
    let went_back = back.talk.sent.iter().any(|frame| matches!(frame["method"].as_str(), Some("session/load" | "session/resume")) && frame["params"]["sessionId"].as_str() == Some(session));
    if !went_back || asked.contains(&"session/new") {
        let sent: Vec<&str> = back.talk.sent.iter().filter_map(|frame| frame["method"].as_str()).collect();
        found.push(of_session("reopen-way", format!("the Thread asked {asked:?} (it sent {sent:?}) and did not go back to the session {session} by session/load or session/resume")));
    }
    // Nothing that the recording tells is left over, and the Thread is up and shows no fault.
    if !back.left_out.is_empty() {
        found.push(of_session("reopen-left", format!("what the second start tells does not fit what the Thread asked: {}", back.left_out.join("; "))));
    }
    if !back.log.ready {
        let screen = crate::graphemes::tail(&back.talk.screen, 160);
        let words = format!("the Thread is not up when the second start has told all that it told (before its session: {}; its screen ends {screen:?})", back.talk.engine.before_session());
        found.push(of_session("reopen-up", words));
    }
    let fault = back.log.items.iter().find_map(|item| match item {
        chat::Item::Note { text, bad: true } => Some(text.clone()),
        chat::Item::Failure(_) => Some("a card of a failure".to_string()),
        _ => None,
    });
    if let Some(fault) = fault {
        found.push(of_session("reopen-fault", format!("the Thread shows a fault after it went back: {fault}")));
    }
    // Its rows are what the wire of the second start says of each call.
    let reopened = Case { name: case.name, vendor: case.vendor, no_row: case.no_row, at_work: case.at_work, known: &[] };
    found.extend(problems_of(&wire_calls(second), &back.log, &reopened));
    // Every row that the first start showed is there again, found by what it is and what it says (the ids of two files are of their own), each of the second start's used once. A row of the
    // same kind and title with other lines is the same call told differently, and the lines it lacks or adds are a fault of their own (`details`): the second start has the call's words as the
    // first one had them, or `REOPEN_KNOWN` says why not.
    let (live_rows, back_rows) = (rows_of(&live.log), rows_of(&back.log));
    let mut left: Vec<&chat::Tool> = back_rows.clone();
    for call in wire.iter().filter(|call| call.ours && !call.asked && ended(&call.status) && CORE.contains(&call.kind.as_str())) {
        let Some(row) = row_for(&live_rows, &call.id) else { continue };
        let alike = |had: &&chat::Tool| had.kind == row.kind && had.title == row.title;
        let at = left.iter().position(|had| alike(had) && had.details == row.details).or_else(|| left.iter().position(alike));
        match at {
            Some(at) => {
                let back_row = left.remove(at);
                if back_row.details != row.details {
                    let words = format!("the row of {} ({} {:?}) is not the same call told again: {}", call.id, row.kind, row.title, how_they_differ(&row.details, &back_row.details));
                    found.push((call.id.clone(), "details", words));
                }
            }
            None => found.push(of_session("history", format!("the row of {} ({} {:?}) that the first start showed is not among the rows of the second", call.id, row.kind, row.title))),
        }
    }
    // And the person's first words are shown once. A first prompt that went with Cursio's note (a recording of an agent that is told it with the first message) is shown as the words after the note: the replay of a session leaves the note out.
    let words = first
        .iter()
        .find_map(|step| if let Step::Say(words) = step { Some(words.trim().to_string()) } else { None })
        .map(|words| crate::acp::after_the_note(&words).map(str::to_string).unwrap_or(words))
        .filter(|words| !words.is_empty());
    if let Some(words) = words {
        let times = back.log.items.iter().filter(|item| matches!(item, chat::Item::User { text, .. } if text.trim() == words)).count();
        if times != 1 {
            found.push(of_session("history", format!("the person's first words ({words:?}) are shown {times} times in the second start, not once")));
        }
    }
    found
}

/// Runs the second start of each case that `reopened` has one for, as a Thread that goes back to the session that the first start made, and says what is wrong with it.
pub(super) fn reopen_problems_of(cases: &[Case], steps: impl Fn(&Case) -> Vec<Step>, reopened: impl Fn(&Case) -> Option<Vec<Step>>) -> Vec<String> {
    let mut wrong = Vec::new();
    for case in cases {
        let Some(second) = reopened(case) else { continue };
        let first = steps(case);
        let session = main_session(&first);
        let wire = wire_calls(&first);
        let mut live = Rig::new(case.vendor, None);
        live.run(&first);
        // Gemini CLI tells a call that its session is loaded again by its tool's name, and its chat file of the session holds the rest: a recording has no such file, so the one it would have is made (`gemini_home`).
        let chat_home = (case.vendor == VendorId::Gemini).then(|| super::gemini_home::chat_home(&first, &second, &session)).flatten();
        let _home = chat_home.as_ref().map(|home| crate::vendors::forced_effort::pin_environment_in_test(&[("GEMINI_CLI_HOME", home.person.as_str())]));
        // Hermes Agent tells a write or a patch that its session is loaded again with words only, and its database holds the text: a recording has none, so the one it would have is made (`hermes_home`).
        // Where this computer has no `sqlite3` to make it, the second start of such a recording cannot be held to the first.
        if case.vendor == VendorId::Hermes && super::hermes_home::needs_a_database(&first) && !crate::vendors::session_picks_read::has_sqlite3() {
            continue;
        }
        let _database = (case.vendor == VendorId::Hermes).then(|| super::hermes_home::state_home(&first, &second, &session)).flatten();
        let mut back = Rig::new(case.vendor, Some(session.clone()));
        back.run(&second);
        let found = reopen_checks(case, &session, &first, &wire, &live, &second, &back);
        let known = Case { name: case.name, vendor: case.vendor, no_row: case.no_row, at_work: case.at_work, known: reopen_known(case.name) };
        wrong.extend(unknown_of(&known, &found).into_iter().map(|line| format!("(second start) {line}")));
        wrong.extend(mended_of(&known, &found).into_iter().map(|line| format!("(second start) {line}")));
    }
    wrong
}

fn reopen_problems() -> Vec<String> {
    reopen_problems_of(CASES, |case| steps_of(&read(case.name)), reopened_steps)
}

#[test]
fn a_session_that_a_recording_opens_again_comes_back_as_the_agent_says_and_shows_what_it_showed() {
    let wrong = reopen_problems();
    assert!(wrong.is_empty(), "{} things are wrong with the second starts of the recordings:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_second_start_is_the_pair_of_a_recording_and_has_no_case_of_its_own() {
    let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<String>>();
    assert!(missing_of(&names(&["a", "b"]), &names(&["a", "a-reopen", "b"])).is_empty());
    assert_eq!(missing_of(&names(&["a"]), &names(&["a", "b"])), ["b has no case: it is never run"]);
    assert_eq!(missing_of(&names(&["a", "b"]), &names(&["a"])), ["b is in the table and is no file"]);
    assert_eq!(missing_of(&names(&["a"]), &names(&["a", "b-reopen"])), ["b-reopen is the second start of b, which has no case: it is never run"]);
}

// ---- the check, held against a second start that is made of a recording

/// A second start made of a recording: what an agent tells when its session is loaded again (`as_history`), and the person's words said again as the agent says them in what it tells of
/// the past, each where the person said them. `loads` is what the agent says to `initialize` of loading a session, and `keep` says which of its notices it tells.
fn as_reopen(steps: &[Step], loads: bool, keep: impl Fn(&Value) -> bool) -> Vec<Step> {
    let session = main_session(steps);
    let mut told = Vec::new();
    let mut answer = None;
    for step in steps {
        match step {
            Step::Reply { method, nth: 0, body } if method == "initialize" => {
                let mut body = body.clone();
                body["result"]["agentCapabilities"]["loadSession"] = json!(loads);
                told.push(Step::Reply { method: method.clone(), nth: 0, body });
            }
            Step::Reply { method, nth: 0, body } if method == "session/new" => answer = Some(body.clone()),
            Step::Say(words) => told.push(Step::Agent(json!({
                "jsonrpc": "2.0",
                "method": "session/update",
                "params": {"sessionId": session, "update": {"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": words}}},
            }))),
            Step::Agent(line) if line["method"].is_string() && line.get("id").is_none_or(Value::is_null) && keep(line) => told.push(Step::Agent(line.clone())),
            _ => {}
        }
    }
    if let Some(body) = answer {
        told.push(Step::Reply { method: "session/load".to_string(), nth: 0, body });
    }
    told
}

fn tells_a_call(line: &Value) -> bool {
    matches!(line["params"]["update"]["sessionUpdate"].as_str(), Some("tool_call" | "tool_call_update"))
}

/// The cases that the tests below make a second start of: a command, a helper and the calls of one more agent each, none with a call that the agent leaves at work or a fault known.
const MADE_OF: &[&str] = &["claude-background-command", "codex-2.13.0-command-stopped", "dsh-0.0.1-four-tools", "droid-1.25.0-helper-task"];

fn made_problems(loads: bool, keep: fn(&Value) -> bool) -> Vec<String> {
    reopen_problems_of(CASES, |case| steps_of(&read(case.name)), |case| MADE_OF.contains(&case.name).then(|| as_reopen(&steps_of(&read(case.name)), loads, keep)))
}

#[test]
fn a_session_that_comes_back_the_way_the_agent_tells_it_passes_every_check() {
    let wrong = made_problems(true, |_| true);
    assert!(wrong.is_empty(), "{} things are wrong with a second start that is made of a recording:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_second_start_that_tells_none_of_the_calls_is_found_out_by_the_rows_of_the_first() {
    let wrong = made_problems(true, |line| !tells_a_call(line));
    assert!(wrong.iter().any(|line| line.contains("[history]") && line.contains("is not among the rows of the second")), "{wrong:#?}");
}

#[test]
fn an_agent_that_says_it_cannot_load_a_session_is_not_told_one_and_the_second_start_is_found_out() {
    let wrong = made_problems(false, |_| true);
    assert!(wrong.iter().any(|line| line.contains("[reopen-left]")), "{wrong:#?}");
}
