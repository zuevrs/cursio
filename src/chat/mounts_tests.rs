//! omp's mount facts (`build225`, item 2): what omp says of the tools its servers brought (`xd://: mounted mcp__hindsight_diagnose, ...`) is ONE
//! quiet note of the Thread, `Connected to MCP servers: ...`, with the tools of each server behind `Details`. It stands at the top of a Thread that
//! has said nothing yet, and nowhere else: the facts come again at every load of a session, long after its answer, and a row of raw words there was
//! what the owner found in the trial window (his A696, A697: `xd://: mounted mcp__hindsight_capture_initiative, mcp__hindsight_diagnose, ...`).
//!
//! The words are the ones that the window showed. The two long ones were cut by the window's own ellipsis, so their lists here end where it cut them.

use super::*;

const HINDSIGHT: &str = "xd://: mounted mcp__hindsight_capture_initiative, mcp__hindsight_diagnose, mcp__hindsight_ingest_document";
const NODE_REPL: &str = "xd://: mounted mcp__node_repl_js, mcp__node_repl_js_add_node_module_dir, mcp__node_repl_js_reset";
const CONTEXT7: &str = "xd://: mounted mcp__context7_query_docs, mcp__context7_resolve_library_id";
const THREE: [&str; 3] = [HINDSIGHT, NODE_REPL, CONTEXT7];

/// What the three facts are as one note, in the order they came.
const THE_NOTE: &str = "Connected to MCP servers: hindsight, node_repl, context7\n\
    hindsight: capture_initiative, diagnose, ingest_document\n\
    node_repl: js, js_add_node_module_dir, js_reset\n\
    context7: query_docs, resolve_library_id";

fn note(text: &str) -> Event {
    Event::Note { text: text.into(), bad: false }
}

/// A status that the bridge words as a thought of the line, on lines of its own and in brackets (`translate_event_to_acp`).
fn thought(text: &str) -> Event {
    Event::Thought { text: format!("\n[{text}]\n") }
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

/// The rows of the log that carry the raw words of a mount, whatever kind of row they are.
fn raw_rows(log: &ChatLog) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, .. } | Item::Thought(text) | Item::Said(text) => Some(text.clone()),
            _ => None,
        })
        .filter(|text| text.contains("xd://"))
        .collect()
}

fn notes(log: &ChatLog) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A Thread whose agent told the session's history (`Resumed`), as a load of it does.
fn loaded() -> ChatLog {
    let mut log = ChatLog::default();
    for event in [user("fix the build"), said("It is fixed."), Event::Resumed { loaded: true, told: 2 }] {
        log.apply(event);
    }
    log
}

#[test]
fn the_mounts_of_a_session_that_just_began_are_one_quiet_note_and_no_raw_row() {
    let mut log = ChatLog::default();
    for fact in THREE {
        log.apply(note(fact));
    }
    assert_eq!(raw_rows(&log), Vec::<String>::new(), "the words of the device are nobody's to read: {:?}", log.items);
    assert_eq!(notes(&log), [THE_NOTE], "one note for the three servers, in the order they came: {:?}", log.items);
    assert_eq!(log.items.len(), 1, "and no other row: {:?}", log.items);
}

#[test]
fn a_status_worded_as_a_thought_is_the_same_note_and_no_thought() {
    let mut log = ChatLog::default();
    for fact in THREE {
        log.apply(thought(fact));
    }
    assert_eq!(raw_rows(&log), Vec::<String>::new(), "{:?}", log.items);
    assert_eq!(notes(&log), [THE_NOTE], "{:?}", log.items);
    assert_eq!(log.items.len(), 1, "a thought that was a mount is not a thought row either: {:?}", log.items);
}

#[test]
fn facts_told_again_in_any_other_kind_change_nothing() {
    let mut log = ChatLog::default();
    for fact in THREE {
        log.apply(note(fact));
    }
    // Another window is told everything again (`Event::Resend`), and the agent that reconnects says it all once more, as thoughts this time.
    for fact in THREE {
        log.apply(thought(fact));
        log.apply(note(fact));
    }
    assert_eq!(notes(&log), [THE_NOTE]);
    assert_eq!(log.items.len(), 1, "{:?}", log.items);
}

#[test]
fn a_list_that_omp_itself_cut_with_an_ellipsis_is_read_as_far_as_it_goes() {
    let mut log = ChatLog::default();
    log.apply(note(&format!("{HINDSIGHT}...")));
    log.apply(note(&format!("{CONTEXT7}\u{2026}")));
    assert_eq!(
        notes(&log),
        ["Connected to MCP servers: hindsight, context7\nhindsight: capture_initiative, diagnose, ingest_document\ncontext7: query_docs, resolve_library_id"]
    );
}

#[test]
fn a_server_that_is_alone_is_a_server_and_the_words_follow_the_count() {
    let mut log = ChatLog::default();
    log.apply(note(CONTEXT7));
    assert_eq!(notes(&log), ["Connected to MCP server: context7\ncontext7: query_docs, resolve_library_id"]);
    // The next fact takes the same note into more words, in the same place.
    log.apply(note(NODE_REPL));
    assert_eq!(
        notes(&log),
        ["Connected to MCP servers: context7, node_repl\ncontext7: query_docs, resolve_library_id\nnode_repl: js, js_add_node_module_dir, js_reset"]
    );
    assert_eq!(log.items.len(), 1);
}

#[test]
fn the_facts_of_a_session_that_was_gone_back_to_have_no_place_after_its_answer() {
    let mut log = loaded();
    let before = log.items.clone();
    for fact in THREE {
        log.apply(note(fact));
    }
    assert_eq!(raw_rows(&log), Vec::<String>::new(), "no row of raw words after the answer: {:?}", log.items);
    assert_eq!(log.items, before, "and none of the words in another form: the session's own rows are all that the Thread has");
    assert_eq!(log.history, 2, "what was told again is still what was told again");
}

#[test]
fn facts_that_come_after_the_conversation_began_are_not_a_row_after_it() {
    let mut log = ChatLog::default();
    log.apply(user("what can you reach?"));
    log.apply(said("Let me look."));
    for fact in THREE {
        log.apply(note(fact));
    }
    assert_eq!(raw_rows(&log), Vec::<String>::new(), "{:?}", log.items);
    assert_eq!(log.items.len(), 2, "{:?}", log.items);
}

#[test]
fn a_note_that_stands_at_the_top_takes_a_server_that_comes_later_in_its_place() {
    let mut log = ChatLog::default();
    log.apply(note(HINDSIGHT));
    log.apply(user("go"));
    log.apply(said("On it."));
    log.apply(note(NODE_REPL));
    assert_eq!(log.items.len(), 3, "the note, the message and the answer: {:?}", log.items);
    assert_eq!(
        notes(&log),
        ["Connected to MCP servers: hindsight, node_repl\nhindsight: capture_initiative, diagnose, ingest_document\nnode_repl: js, js_add_node_module_dir, js_reset"],
        "the first row of the Thread says it, and nothing was put after the answer"
    );
    assert!(matches!(log.items[0], Item::Note { .. }), "{:?}", log.items);
}

#[test]
fn a_session_with_nothing_in_it_that_was_gone_back_to_has_its_note() {
    // A load that found nothing to tell: the Thread has no rows, so the top of it is where the facts go.
    let mut log = ChatLog::default();
    log.apply(Event::Resumed { loaded: true, told: 0 });
    log.apply(note(CONTEXT7));
    assert_eq!(notes(&log), ["Connected to MCP server: context7\ncontext7: query_docs, resolve_library_id"]);
}

#[test]
fn words_that_only_begin_like_a_mount_stay_the_notes_they_were() {
    let mut log = ChatLog::default();
    for text in [
        // Not tools: words with spaces in them.
        "xd://: mounted nothing at all, the device is busy",
        // Not a mount of tools of an MCP server.
        "xd://propose: the plan was written",
        "mounted the drive at /mnt",
        // A device that has no name of a tool in its list.
        "xd://: mounted",
    ] {
        log.apply(note(text));
    }
    assert_eq!(log.items.len(), 4, "{:?}", log.items);
    assert_eq!(raw_rows(&log).len(), 3, "the three that say xd:// are what they said: {:?}", log.items);
    // A failure is told as it is, whatever its words are.
    let mut log = ChatLog::default();
    log.apply(Event::Note { text: HINDSIGHT.into(), bad: true });
    assert_eq!(raw_rows(&log), [HINDSIGHT], "{:?}", log.items);
}

#[test]
fn what_omp_says_when_it_takes_tools_back_is_no_row_and_changes_no_note() {
    // His A937: two rows of `xd://: unmounted mcp__hindsight_...` stood in a Thread in the words of the device.
    const UNMOUNTED: &str = "xd://: unmounted mcp__hindsight_capture_initiative, mcp__hindsight_diagnose, mcp__hindsight_ingest_document";
    // A Thread that has its note of the servers keeps it as it was, whether the fact came as a note or as a thought in brackets.
    let mut log = ChatLog::default();
    log.apply(note(HINDSIGHT));
    let before = log.items.clone();
    log.apply(note(UNMOUNTED));
    log.apply(thought(UNMOUNTED));
    assert_eq!(log.items, before, "no row of the words and no change of the note: {:?}", log.items);
    // A Thread that heard nothing else has no row of them, and no note of servers either.
    let mut log = ChatLog::default();
    log.apply(note(UNMOUNTED));
    log.apply(thought(UNMOUNTED));
    assert!(log.items.is_empty(), "{:?}", log.items);
    // A failure is told as it is, whatever its words are.
    log.apply(Event::Note { text: UNMOUNTED.into(), bad: true });
    assert_eq!(raw_rows(&log), [UNMOUNTED], "{:?}", log.items);
}

#[test]
fn the_servers_are_named_by_the_words_that_their_tools_share() {
    // A server whose name has an underscore in it (`node_repl`) and whose first tool is called `js`: the tools share `node_repl_js`, and the one
    // that is all of it gave its name to the words, so the server is what stands before its last word.
    assert_eq!(
        mounts::servers_of(&["mcp__node_repl_js", "mcp__node_repl_js_reset"]),
        [("node_repl".to_string(), vec!["js".to_string(), "js_reset".to_string()])]
    );
    // Tools that part after the server's name.
    assert_eq!(
        mounts::servers_of(&["mcp__hindsight_diagnose", "mcp__hindsight_ingest_document"]),
        [("hindsight".to_string(), vec!["diagnose".to_string(), "ingest_document".to_string()])]
    );
    // One tool says one word less than its name, and a name of one word is the server's own.
    assert_eq!(mounts::servers_of(&["mcp__hindsight_diagnose"]), [("hindsight".to_string(), vec!["diagnose".to_string()])]);
    assert_eq!(mounts::servers_of(&["mcp__ping"]), [("ping".to_string(), vec!["ping".to_string()])]);
    // Tools of two servers in one fact are told apart by their first word.
    assert_eq!(
        mounts::servers_of(&["mcp__alpha_one", "mcp__beta_two", "mcp__alpha_three"]),
        [("alpha".to_string(), vec!["one".to_string(), "three".to_string()]), ("beta".to_string(), vec!["two".to_string()])]
    );
}

/// What a real omp 19.1.0 and 19.2.0 sent for one stub MCP server in the `notice` frame of the source `toolCommands` (a real run, 2026-11-25); a real
/// omp 19.0.0 sent `xd://: mounted mcp__stubmcp_echo` for the same server. The words of a roster that takes tools back are those of omp's own source (`#notifyToolCommandMountDelta`).
const ROSTER: &str = "Tool commands: added mcp__stubmcp_echo";

#[test]
fn the_roster_of_omp_19_1_and_later_is_the_same_one_quiet_note_and_no_raw_row() {
    let mut log = ChatLog::default();
    log.apply(note(ROSTER));
    assert_eq!(notes(&log), ["Connected to MCP server: stubmcp\nstubmcp: echo"], "{:?}", log.items);
    assert_eq!(log.items.len(), 1, "and no other row: {:?}", log.items);
    // The same fact told again as a thought changes nothing; a second server joins the note in its place, and what the roster takes back in the same line is not read.
    log.apply(thought(ROSTER));
    log.apply(note("Tool commands: added mcp__hindsight_diagnose, mcp__hindsight_ingest_document; removed mcp__stubmcp_echo"));
    assert_eq!(notes(&log), ["Connected to MCP servers: stubmcp, hindsight\nstubmcp: echo\nhindsight: diagnose, ingest_document"], "{:?}", log.items);
    assert_eq!(log.items.len(), 1, "{:?}", log.items);
}

#[test]
fn a_roster_that_takes_tools_back_or_adds_what_is_no_mcp_tool_is_no_row_and_changes_no_note() {
    for text in [
        "Tool commands: removed mcp__hindsight_diagnose",
        "Tool commands: removed resolve, reject",
        "Tool commands: added resolve, reject, propose",
        "Tool commands: added resolve; removed mcp__stubmcp_echo",
    ] {
        // A Thread that has its note of the servers keeps it as it was; one that heard nothing else has no row of the words and no note.
        let mut log = ChatLog::default();
        log.apply(note(ROSTER));
        let before = log.items.clone();
        log.apply(note(text));
        log.apply(thought(text));
        assert_eq!(log.items, before, "{text}: {:?}", log.items);
        let mut log = ChatLog::default();
        log.apply(note(text));
        log.apply(thought(text));
        assert!(log.items.is_empty(), "{text}: {:?}", log.items);
    }
    // A failure is told as it is, and a sentence that only begins with the label is the note it was.
    let mut log = ChatLog::default();
    log.apply(Event::Note { text: "Tool commands: removed mcp__stubmcp_echo".into(), bad: true });
    assert_eq!(log.items.len(), 1, "{:?}", log.items);
    for text in ["Tool commands: added the new ones and removed the old", "Tool commands: none are mounted yet", "Tool commands: added", "Tool commands: added mcp__a_x and mcp__b_y"] {
        let mut log = ChatLog::default();
        log.apply(note(text));
        assert_eq!(log.items.len(), 1, "{text}: {:?}", log.items);
        assert!(notes(&log).iter().all(|words| !words.starts_with(mounts::HEAD)), "{text}: {:?}", log.items);
    }
}
