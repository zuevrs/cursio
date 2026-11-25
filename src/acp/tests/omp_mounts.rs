//! omp's mount facts, the whole way a Thread is told them (`build225`, item 2; the owner's A696 and A697: after the answer of a session that was
//! gone back to, three rows of raw words, `xd://: mounted mcp__hindsight_capture_initiative, mcp__hindsight_diagnose, ...`, which come again at every
//! load).
//!
//! Nothing in the tree says which line of omp's protocol carries those words, and no recorded wire holds one, so the stand-in of omp (`omp_standin`,
//! joined to the engine through the real bridge) says them in every way that a line of omp's can come to the Thread as words, and each is read the
//! way a window reads it. What the code did with each BEFORE this item (these tests run on it with the mend left out):
//! - `notify` (an extension's `ui.notify`) and `notice` (the frame of its own, with a message): one quiet NOTE for each fact, with the words as they
//!   came, `xd://: mounted ...`: the three rows that the owner saw, one for each fact, so they came by one of these two (a `setStatus` makes one row);
//! - `notice` with a `source` and the words after it: one NOTE for each fact too, without the `xd://: ` (the engine leaves the source of a notice out);
//! - `setStatus` and `setWidget` with the device as the key (`xd://`) and the words as the text: ONE THOUGHT that grows, `[xd://: mounted ...]` three
//!   times in brackets (the bridge says a status as a thought of the line);
//! - a message of the session with the role `custom` or `developer` in `get_messages`: no row at all, the replay reads `user`, `assistant` and
//!   `toolResult` alone (that stays, and the last test pins it).
//!
//! Each of the five is ONE quiet note now, and a session that is gone back to has none of them after its answer.
//!
//! A real omp was measured afterwards (2026-11-25, 19.0.0, 19.1.0 and 19.2.0, one stub MCP server): the line is a `notice` frame with a `source`, and 19.1.0 and later
//! word the fact as the roster of the tool commands, which the last test pins.

use super::omp_standin::*;
use super::*;

const SESSION: &str = "019a4c2e-7a31-7d11-8f41-5d2c0e8b1a99";

const HINDSIGHT: &str = "xd://: mounted mcp__hindsight_capture_initiative, mcp__hindsight_diagnose, mcp__hindsight_ingest_document";
const NODE_REPL: &str = "xd://: mounted mcp__node_repl_js, mcp__node_repl_js_add_node_module_dir, mcp__node_repl_js_reset";
const CONTEXT7: &str = "xd://: mounted mcp__context7_query_docs, mcp__context7_resolve_library_id";
const THREE: [&str; 3] = [HINDSIGHT, NODE_REPL, CONTEXT7];

/// What the note says of the three, in the order they came.
const THE_NOTE: &str = "Connected to MCP servers: hindsight, node_repl, context7\n\
    hindsight: capture_initiative, diagnose, ingest_document\n\
    node_repl: js, js_add_node_module_dir, js_reset\n\
    context7: query_docs, resolve_library_id";

/// The lines that omp prints for one fact, by the way it says it: the name of the way, and the line as it went over the pipe.
fn lines_of(fact: &str) -> Vec<(&'static str, String)> {
    let device_words = fact.strip_prefix("xd://: ").expect("a fact of the device");
    vec![
        ("notify", json!({"type": "extension_ui_request", "id": "u1", "method": "notify", "message": fact, "notifyType": "info"}).to_string()),
        ("notice", json!({"type": "notice", "level": "info", "message": fact}).to_string()),
        ("notice with its source", json!({"type": "notice", "level": "info", "message": device_words, "source": "xd://"}).to_string()),
        ("setStatus", json!({"type": "extension_ui_request", "id": "u2", "method": "setStatus", "statusKey": "xd://", "statusText": device_words}).to_string()),
        ("setWidget", json!({"type": "extension_ui_request", "id": "u3", "method": "setWidget", "widgetKey": "xd://", "widgetLines": [device_words]}).to_string()),
    ]
}

/// A Thread of omp that is up, with the rows the window has of it: a new session, or the one that was gone back to, with `said` told again.
fn up(name: &str, said: &[(&'static str, &str)]) -> (Wired, chat::ChatLog) {
    let folder = work_folder(name);
    let resumes = !said.is_empty();
    let kept = if resumes { vec![OmpSession::new(SESSION, &folder, said)] } else { Vec::new() };
    let mut wired = Wired::start(omp_rpc_options(&folder, resumes.then_some(SESSION)), kept);
    let mut log = chat::ChatLog::default();
    for event in wired.heard() {
        log.apply(event);
    }
    (wired, log)
}

/// omp says one line on its own, after it is up: it goes through the bridge and the engine, and the window applies what it is told.
fn omp_says(wired: &mut Wired, log: &mut chat::ChatLog, line: &str) {
    let (to_omp, told) = wired.bridge.from_rpc(line);
    for message in told {
        wired.talk.ev(Ev::Agent(message));
    }
    assert!(to_omp.is_empty(), "a fact of the device asks nothing of omp: {to_omp:?}");
    wired.run();
    for event in wired.heard() {
        log.apply(event);
    }
}

/// The rows of the log that carry the words of the device, whatever kind of row they are.
fn raw_rows(log: &chat::ChatLog) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Note { text, .. } | chat::Item::Thought(text) | chat::Item::Said(text) | chat::Item::User { text, .. } => Some(text.clone()),
            _ => None,
        })
        .filter(|text| text.contains("xd://"))
        .collect()
}

fn notes(log: &chat::ChatLog) -> Vec<String> {
    log.items.iter().filter_map(|item| match item { chat::Item::Note { text, .. } => Some(text.clone()), _ => None }).collect()
}

#[test]
fn what_omp_says_of_the_servers_it_mounted_is_one_quiet_note_at_the_top_of_a_new_thread_whichever_line_says_it() {
    let mut wrong = Vec::new();
    for (way, _) in lines_of(HINDSIGHT) {
        let (mut wired, mut log) = up(&format!("omp-mounts-new-{}", way.replace(' ', "-")), &[]);
        let before = log.items.len();
        for fact in THREE {
            let line = lines_of(fact).into_iter().find(|(named, _)| *named == way).expect("every way says every fact").1;
            omp_says(&mut wired, &mut log, &line);
        }
        let (raw, notes, added) = (raw_rows(&log), notes(&log), log.items.len() - before);
        if !raw.is_empty() || notes != [THE_NOTE] || added != 1 {
            wrong.push(format!("{way}: rows with the words of the device {raw:?}, notes {notes:?}, rows added {added}; the log: {:?}", log.items));
        }
    }
    assert!(wrong.is_empty(), "the three servers are ONE note and no row carries the words of the device:\n{}", wrong.join("\n"));
}

#[test]
fn a_session_that_was_gone_back_to_has_no_row_of_them_after_its_answer_however_they_are_said() {
    let said = [("user", "fix the build"), ("assistant", "It is fixed.")];
    let mut wrong = Vec::new();
    for (way, _) in lines_of(HINDSIGHT) {
        let (mut wired, mut log) = up(&format!("omp-mounts-back-{}", way.replace(' ', "-")), &said);
        let told_again = log.items.clone();
        assert_eq!(told_again.len(), 2, "{way}: the session's own two rows were told: {:?}", log.items);
        for fact in THREE {
            let line = lines_of(fact).into_iter().find(|(named, _)| *named == way).expect("every way says every fact").1;
            omp_says(&mut wired, &mut log, &line);
        }
        if !raw_rows(&log).is_empty() || log.items != told_again || log.history != 2 {
            wrong.push(format!("{way}: the log after the answer: {:?}", log.items));
        }
    }
    assert!(wrong.is_empty(), "the Thread of a session that was gone back to is the session's rows and nothing of the device:\n{}", wrong.join("\n"));
}

#[test]
fn the_messages_of_the_session_that_are_not_the_persons_or_the_agents_make_no_row_in_the_replay() {
    // `get_messages` lists what the session holds in the roles `custom` and `developer` too (the device's own words may be among them); the replay
    // reads three roles, so those are not where the rows came from, and they make none.
    let said = [("user", "fix the build"), ("custom", HINDSIGHT), ("developer", NODE_REPL), ("assistant", "It is fixed.")];
    let (_wired, log) = up("omp-mounts-roles", &said);
    assert_eq!(raw_rows(&log), Vec::<String>::new(), "{:?}", log.items);
    assert_eq!(log.items.len(), 2, "the person's message and the answer: {:?}", log.items);
}

#[test]
fn the_notice_that_a_real_omp_sends_for_a_server_is_the_one_quiet_note_in_the_words_of_every_version() {
    // The frames as a real omp sent them for ONE stub MCP server (a real run, 2026-11-25): 19.0.0 words the fact as the device, 19.1.0 and 19.2.0 as the
    // roster of the tool commands. The roster that takes the tool back is the words of omp's own source (`#notifyToolCommandMountDelta`), and it is no row.
    let frames = [
        r#"{"type":"notice","level":"info","message":"xd://: mounted mcp__stubmcp_echo","source":"xdev"}"#,
        r#"{"type":"notice","level":"info","message":"Tool commands: added mcp__stubmcp_echo","source":"toolCommands"}"#,
    ];
    let taken_back = r#"{"type":"notice","level":"info","message":"Tool commands: removed mcp__stubmcp_echo","source":"toolCommands"}"#;
    for (n, line) in frames.iter().enumerate() {
        let (mut wired, mut log) = up(&format!("omp-mounts-real-{n}"), &[]);
        let before = log.items.len();
        omp_says(&mut wired, &mut log, line);
        assert_eq!(notes(&log), ["Connected to MCP server: stubmcp\nstubmcp: echo"], "{line}: {:?}", log.items);
        assert_eq!(log.items.len() - before, 1, "{line}: {:?}", log.items);
        omp_says(&mut wired, &mut log, taken_back);
        assert_eq!(log.items.len() - before, 1, "{line}, then the tool taken back: {:?}", log.items);
    }
}
