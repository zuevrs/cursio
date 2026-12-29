//! The adapter's slash commands on pi's own road: `/name`, `/export`, `/session` and `/autocompact` are listed beside pi's, answered with pi's RPC commands, and said in the adapter's words as the
//! agent's own message.

use super::own::{Own, own_command};
use super::stand_in::*;
use super::*;
use crate::chat;

const SESSION: &str = "11111111-2222-3333-4444-555555555555";

/// A bridge whose session is open, in `cwd` (none says none), after `tweak` has set the stand-in up.
fn open_with(tweak: impl FnOnce(&mut StandIn), cwd: Option<&str>) -> Wire {
    let mut wire = Wire::new();
    tweak(&mut wire.pi);
    wire.asks(1, "initialize", json!({"protocolVersion": 1}));
    let mut params = json!({"mcpServers": []});
    if let Some(cwd) = cwd {
        params["cwd"] = json!(cwd);
    }
    wire.asks(2, "session/new", params);
    assert!(wire.answer(2).is_some_and(|result| result.is_ok()), "the session opens: {:?}", wire.kept);
    wire.heard.clear();
    wire.wrote.clear();
    wire.pi.received.clear();
    wire
}

/// The words (and links) that the bridge said as the agent's own message since the last look, one block each.
fn said(wire: &mut Wire) -> Vec<Value> {
    wire.updates().iter().filter(|update| update["sessionUpdate"] == "agent_message_chunk").map(|update| update["content"].clone()).collect()
}

fn said_text(wire: &mut Wire) -> String {
    said(wire).iter().filter_map(|block| block["text"].as_str()).collect()
}

fn ended_well(wire: &Wire, id: u64) {
    assert_eq!(wire.answer(id).and_then(Result::ok), Some(json!({"stopReason": "end_turn"})));
    assert_eq!(wire.answers(id), 1);
    assert!(wire.bridge.turn.is_none(), "the turn is over");
}

// ---- the list

#[test]
fn the_adapters_commands_are_listed_beside_pis_own_in_the_adapters_words() {
    let list = available_commands(&commands());
    let names: Vec<&str> = list.iter().filter_map(|command| command["name"].as_str()).collect();
    assert_eq!(names, ["review", "skill:deploy", "stats", "compact", "autocompact", "export", "session", "name"]);
    let entry = |name: &str| list.iter().find(|command| command["name"] == name).cloned().expect(name);
    assert_eq!(entry("autocompact"), json!({"name": "autocompact", "description": "Toggle automatic context compaction", "input": {"hint": "on|off|toggle"}}));
    assert_eq!(entry("export"), json!({"name": "export", "description": "Export session to an HTML file in the session cwd"}));
    assert_eq!(entry("session"), json!({"name": "session", "description": "Show session stats (messages, tokens, cost, session file)"}));
    assert_eq!(entry("name"), json!({"name": "name", "description": "Set session display name", "input": {"hint": "<name>"}}));
}

#[test]
fn a_command_that_pi_lists_by_the_same_name_keeps_pis_words_and_is_listed_once() {
    let pis = vec![json!({"name": "name", "description": "Rename it my way", "source": "extension"}), json!({"name": "/export", "source": "extension"})];
    let list = available_commands(&pis);
    let names: Vec<&str> = list.iter().filter_map(|command| command["name"].as_str()).collect();
    assert_eq!(names, ["name", "export", "compact", "autocompact", "session"]);
    assert_eq!(list[0]["description"], "Rename it my way");
    assert_eq!(list[1]["description"], "Extension command");
}

// ---- which lines are these commands

#[test]
fn a_line_is_one_of_the_commands_by_its_whole_first_word_and_nothing_else_is() {
    let own = |text: &str| own_command(text, &[]);
    assert_eq!(own("/name Fix the parser"), Some(Own::Name("Fix the parser".into())));
    assert_eq!(own("  /name   Fix \t the   parser \n"), Some(Own::Name("Fix the parser".into())), "a run of blanks is one");
    assert_eq!(own("/name \"Fix the parser\""), Some(Own::Name("Fix the parser".into())), "quotes that wrap the whole name are not part of it");
    assert_eq!(own("/name 'Fix it'"), Some(Own::Name("Fix it".into())));
    assert_eq!(own("/name Bob's session"), Some(Own::Name("Bob's session".into())), "an apostrophe in the middle is a letter");
    assert_eq!(own("/name"), Some(Own::Name(String::new())));
    assert_eq!(own("/name   "), Some(Own::Name(String::new())));
    assert_eq!(own("/name \"\""), Some(Own::Name(String::new())));
    assert_eq!(own("/name first\nsecond"), Some(Own::Name("first second".into())));
    assert_eq!(own("/export"), Some(Own::Export));
    assert_eq!(own("/export now, please"), Some(Own::Export), "the words after it are not read");
    assert_eq!(own("/session"), Some(Own::Session));
    assert_eq!(own("/session extra words"), Some(Own::Session));
    assert_eq!(own("/autocompact"), Some(Own::AutoCompact(None)));
    assert_eq!(own("/autocompact toggle"), Some(Own::AutoCompact(None)));
    for on in ["on", "ON", "True", "enable", "enabled", "\"on\"", "on please"] {
        assert_eq!(own(&format!("/autocompact {on}")), Some(Own::AutoCompact(Some(true))), "{on}");
    }
    for off in ["off", "Off", "false", "disable", "disabled", "'off'", "off for now"] {
        assert_eq!(own(&format!("/autocompact {off}")), Some(Own::AutoCompact(Some(false))), "{off}");
    }
    assert_eq!(own("/autocompact maybe"), Some(Own::AutoCompactUsage));
    assert_eq!(own("/autocompact 1"), Some(Own::AutoCompactUsage));

    // Not these: a word that only begins like one, another letter case, and a line that does not begin with the slash.
    for other in ["/names x", "/namex", "/exporter", "/export_html", "/sessions", "/session-info", "/autocompacting on", "/Name x", "/EXPORT", "name x", "hello /name x", "/", "/ name x", "", "   "] {
        assert_eq!(own(other), None, "{other:?} is for pi");
    }
}

#[test]
fn a_command_that_pi_lists_by_the_same_name_is_pis_and_goes_to_pi_as_it_was_typed() {
    let listed = vec![json!({"name": "name"}), json!({"name": "/session"})];
    assert_eq!(own_command("/name x", &listed), None);
    assert_eq!(own_command("/session", &listed), None);
    assert_eq!(own_command("/export", &listed), Some(Own::Export), "the others stay the bridge's own");

    let mut wire = open_with(|pi| pi.commands.push(json!({"name": "name", "description": "Rename it my way", "source": "extension", "location": "user"})), Some("/work"));
    wire.prompts(3, "/name Fix");
    assert_eq!(wire.commands_of("prompt").len(), 1);
    assert_eq!(wire.commands_of("prompt")[0]["message"], "/name Fix");
    assert!(wire.commands_of("set_session_name").is_empty());
}

#[test]
fn a_word_that_only_begins_like_a_command_and_a_line_with_a_picture_go_to_pi_as_prompts() {
    let mut wire = Wire::open();
    for (id, typed) in ["/names x", "/exporter", "/sessions", "/Name x"].into_iter().enumerate() {
        wire.prompts(3 + id as u64, typed);
        wire.play(&a_run_saying("ok"));
    }
    let prompts: Vec<String> = wire.commands_of("prompt").iter().map(|prompt| prompt["message"].as_str().unwrap_or_default().to_string()).collect();
    assert_eq!(prompts, ["/names x", "/exporter", "/sessions", "/Name x"]);
    for own in ["set_session_name", "export_html", "set_auto_compaction"] {
        assert!(wire.commands_of(own).is_empty(), "{own}");
    }
    // The bridge asks for the stats itself when a run ends (the ring of the context), so only what the picture line adds is counted.
    let stats_before = wire.commands_of("get_session_stats").len();
    // The adapter reads a command only where nothing else was sent with it: a picture makes the line a prompt.
    wire.asks(9, "session/prompt", json!({"sessionId": "s", "prompt": [{"type": "text", "text": "/session"}, {"type": "image", "data": "AAAA", "mimeType": "image/png"}]}));
    assert_eq!(wire.commands_of("prompt").len(), 5);
    assert_eq!(wire.commands_of("get_session_stats").len(), stats_before, "a line with a picture is no /session");
}

// ---- /name

#[test]
fn name_sets_pis_session_name_and_the_tab_follows_and_the_agent_says_so() {
    let mut wire = Wire::open();
    wire.prompts(3, "/name Fix the parser");
    assert_eq!(wire.kinds(), ["set_session_name"], "nothing else is asked, and it is no prompt for the model");
    assert_eq!(wire.commands_of("set_session_name")[0]["name"], "Fix the parser");
    let updates = wire.updates();
    assert_eq!(kinds_of(&updates), ["session_info_update", "agent_message_chunk"]);
    assert_eq!(updates[0]["title"], "Fix the parser");
    assert_eq!(updates[1]["content"], json!({"type": "text", "text": "Session name set: Fix the parser"}));
    ended_well(&wire, 3);
    // The next line is a prompt like any.
    wire.prompts(4, "go on");
    assert_eq!(wire.commands_of("prompt").len(), 1);
}

#[test]
fn name_with_no_text_says_how_to_use_it_and_sends_nothing() {
    for typed in ["/name", "/name   ", "/name \t ", "/name \"\"", "/name ''"] {
        let mut wire = Wire::open();
        wire.prompts(3, typed);
        assert!(wire.wrote.is_empty(), "{typed:?}: {:?}", wire.kinds());
        assert_eq!(said_text(&mut wire), "Usage: /name <name>", "{typed:?}");
        ended_well(&wire, 3);
    }
}

#[test]
fn name_that_pi_refuses_says_pis_words_in_lower_case_after_the_colon() {
    let mut wire = Wire::open();
    wire.pi.refuses.insert("set_session_name".into(), "Session is read only.".into());
    wire.prompts(3, "/name Fix");
    assert_eq!(said_text(&mut wire), "Failed to set session name: session is read only");
    ended_well(&wire, 3);
    // An older pi has no such command, and the adapter's hint says what to do.
    wire.pi.refuses.insert("set_session_name".into(), "Unknown command: set_session_name".into());
    wire.prompts(4, "/name Fix");
    let updates = wire.updates();
    assert!(updates.iter().all(|update| update["sessionUpdate"] != "session_info_update"), "no title is set for a name that was not set");
    let words = updates.iter().find(|update| update["sessionUpdate"] == "agent_message_chunk").and_then(|update| update["content"]["text"].as_str()).expect("words").to_string();
    assert_eq!(words, "Failed to set session name: unknown command: set_session_name This requires a newer pi version that supports `set_session_name` in RPC mode.");
    ended_well(&wire, 4);
}

// ---- /session

#[test]
fn session_says_the_lines_that_pi_gave_in_the_adapters_words() {
    let mut wire = Wire::open();
    wire.prompts(3, "/session");
    assert_eq!(wire.kinds(), ["get_session_stats"]);
    assert_eq!(
        said_text(&mut wire),
        format!("Session: {SESSION}\nSession file: /pi/sessions/s.jsonl\nMessages: 2\nCost: 0.0123\nTokens: in 1200, out 300, cache read 0, cache write 0, total 1500")
    );
    ended_well(&wire, 3);
    // The words after it are not read.
    wire.prompts(4, "/session extra words");
    assert_eq!(wire.commands_of("get_session_stats").len(), 2);
    assert!(said_text(&mut wire).starts_with("Session: "));
}

#[test]
fn session_with_less_from_pi_says_less() {
    let mut wire = Wire::open();
    // Right after a compaction pi says no usage of the window, and a session with no cost has none: those lines are not there.
    wire.pi.stats = Some(json!({"sessionId": "abc", "totalMessages": 4, "cost": null, "contextUsage": null, "tokens": {"input": 10, "total": 10}}));
    wire.prompts(3, "/session");
    assert_eq!(said_text(&mut wire), "Session: abc\nMessages: 4\nTokens: in 10, total 10");
    wire.pi.stats = Some(json!({"sessionFile": "/a b/s.jsonl", "tokens": {}}));
    wire.prompts(4, "/session");
    assert_eq!(said_text(&mut wire), "Session file: /a b/s.jsonl");
    wire.pi.stats = Some(json!({}));
    wire.prompts(5, "/session");
    assert_eq!(said_text(&mut wire), "pi gave no stats for this session.");
    for id in [3, 4, 5] {
        ended_well(&wire, id);
    }
}

#[test]
fn session_that_pi_refuses_says_so_and_the_turn_ends_well() {
    let mut wire = Wire::open();
    wire.pi.refuses.insert("get_session_stats".into(), "Unknown command: get_session_stats".into());
    wire.prompts(3, "/session");
    assert_eq!(said_text(&mut wire), "Failed to read session stats: unknown command: get_session_stats");
    ended_well(&wire, 3);
}

// ---- /export

/// Where the adapter asks pi to write `file` for a Thread in `folder`: the two joined as this computer joins a folder and a file (a backslash on Windows), which is the whole path that pi is given.
fn in_folder(folder: &str, file: &str) -> String {
    std::path::Path::new(folder).join(file).to_string_lossy().into_owned()
}

fn exported(wire: &mut Wire, name: &str, path: &str, uri: &str) {
    let blocks = said(wire);
    assert_eq!(blocks.len(), 2, "{blocks:?}");
    assert_eq!(blocks[0], json!({"type": "text", "text": "Session exported: "}));
    assert_eq!(blocks[1], json!({"type": "resource_link", "name": name, "uri": uri, "mimeType": "text/html", "title": "Session exported"}), "{path}");
}

#[test]
fn export_writes_the_page_in_the_threads_folder_and_shows_it_as_a_link() {
    let mut wire = Wire::open();
    wire.pi.message_count = 3;
    wire.prompts(3, "/export");
    assert_eq!(wire.kinds(), ["get_state", "export_html"]);
    let file = format!("pi-session-{SESSION}.html");
    assert_eq!(wire.commands_of("export_html")[0]["outputPath"], in_folder("/work", &file));
    exported(&mut wire, &file, &format!("/work/{file}"), &format!("file:///work/{file}"));
    ended_well(&wire, 3);
    // The words after it are not read.
    wire.prompts(4, "/export now, please");
    assert_eq!(wire.commands_of("export_html").len(), 2);
}

#[test]
fn export_of_a_session_with_no_messages_says_so_and_asks_pi_to_write_nothing() {
    let mut wire = Wire::open();
    wire.prompts(3, "/export");
    assert_eq!(wire.kinds(), ["get_state"], "{:?}", wire.kinds());
    assert_eq!(said_text(&mut wire), "Nothing to export yet (no session messages). Send a prompt first.");
    ended_well(&wire, 3);
}

#[test]
fn export_in_a_folder_with_a_space_makes_an_address_that_can_be_opened() {
    let mut wire = open_with(|pi| pi.message_count = 1, Some("/Users/me/My Project"));
    wire.prompts(3, "/export");
    let file = format!("pi-session-{SESSION}.html");
    assert_eq!(wire.commands_of("export_html")[0]["outputPath"], in_folder("/Users/me/My Project", &file));
    exported(&mut wire, &file, "", &format!("file:///Users/me/My%20Project/{file}"));
    ended_well(&wire, 3);
}

/// A folder on a volume that has no letter: no address tells a path in it (the long prefix names the volume, and an address would send a reader to a computer of that name). Nothing here is opened or asked about: the
/// folder is a string that the stand-in of pi hands back.
#[cfg(windows)]
#[test]
fn export_in_a_folder_that_no_address_tells_names_the_file_in_words_and_not_as_a_computer_that_is_not_there() {
    let folder = r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}\work";
    let mut wire = open_with(|pi| pi.message_count = 1, Some(folder));
    wire.prompts(3, "/export");
    let path = in_folder(folder, &format!("pi-session-{SESSION}.html"));
    assert_eq!(wire.commands_of("export_html")[0]["outputPath"], path);
    assert_eq!(said(&mut wire), [json!({"type": "text", "text": "Session exported: "}), json!({"type": "text", "text": path})]);
    ended_well(&wire, 3);
}

#[test]
fn export_names_the_file_by_the_session_with_every_odd_character_turned_into_an_underscore() {
    let mut wire = open_with(
        |pi| {
            pi.message_count = 2;
            pi.session = "ab c/é.d-e_f".to_string();
        },
        Some("/work"),
    );
    wire.prompts(3, "/export");
    assert_eq!(wire.commands_of("export_html")[0]["outputPath"], in_folder("/work", "pi-session-ab_c___d-e_f.html"));
    let blocks = said(&mut wire);
    assert_eq!(blocks[1]["name"], "pi-session-ab_c___d-e_f.html");
}

#[test]
fn export_with_no_folder_known_lets_pi_choose_and_links_the_file_that_pi_says() {
    let mut wire = open_with(|pi| pi.message_count = 2, None);
    wire.prompts(3, "/export");
    assert!(wire.commands_of("export_html")[0].get("outputPath").is_none());
    exported(&mut wire, "pi-session-default.html", "", "file:///pi/exports/pi-session-default.html");
    ended_well(&wire, 3);
}

#[test]
fn export_that_fails_says_pis_words_and_the_turn_ends_well() {
    let mut wire = Wire::open();
    wire.pi.message_count = 2;
    wire.pi.refuses.insert("export_html".into(), "Cannot export in-memory session to HTML".into());
    wire.prompts(3, "/export");
    assert_eq!(said_text(&mut wire), "Export failed: cannot export in-memory session to HTML");
    ended_well(&wire, 3);
    // The state could not be read.
    wire.pi.refuses.insert("get_state".into(), "pi is busy.".into());
    wire.prompts(4, "/export");
    assert_eq!(said_text(&mut wire), "Export failed: pi is busy");
    ended_well(&wire, 4);
    // pi said it wrote the file and did not say where.
    wire.pi.refuses.clear();
    wire.pi.ignores.insert("export_html".into());
    wire.prompts(5, "/export");
    let id = wire.commands_of("export_html").last().expect("the export was asked")["id"].clone();
    wire.pi_says(json!({"type": "response", "command": "export_html", "success": true, "id": id, "data": {}}));
    assert_eq!(said_text(&mut wire), "Export failed: no output path returned by pi.");
    ended_well(&wire, 5);
}

// ---- /autocompact

#[test]
fn autocompact_with_a_word_sets_it_and_says_so() {
    for (word, on) in [("on", true), ("ON", true), ("true", true), ("enable", true), ("enabled", true), ("off", false), ("false", false), ("disable", false), ("disabled", false)] {
        let mut wire = Wire::open();
        wire.prompts(3, &format!("/autocompact {word}"));
        assert_eq!(wire.kinds(), ["set_auto_compaction"], "{word}: pi is not asked what it has first");
        assert_eq!(wire.commands_of("set_auto_compaction")[0]["enabled"], on, "{word}");
        assert_eq!(said_text(&mut wire), if on { "Auto-compaction enabled." } else { "Auto-compaction disabled." }, "{word}");
        ended_well(&wire, 3);
    }
}

#[test]
fn autocompact_with_no_word_turns_it_the_other_way() {
    let mut wire = Wire::open();
    assert!(wire.pi.auto_compaction);
    wire.prompts(3, "/autocompact");
    assert_eq!(wire.kinds(), ["get_state", "set_auto_compaction"]);
    assert_eq!(wire.commands_of("set_auto_compaction")[0]["enabled"], false);
    assert_eq!(said_text(&mut wire), "Auto-compaction disabled.");
    ended_well(&wire, 3);
    wire.prompts(4, "/autocompact toggle");
    assert_eq!(wire.commands_of("set_auto_compaction")[1]["enabled"], true);
    assert_eq!(said_text(&mut wire), "Auto-compaction enabled.");
    ended_well(&wire, 4);
}

#[test]
fn autocompact_with_a_word_that_is_none_of_them_says_how_to_use_it_and_sends_nothing() {
    for typed in ["/autocompact maybe", "/autocompact 1", "/autocompact onn"] {
        let mut wire = Wire::open();
        wire.prompts(3, typed);
        assert!(wire.wrote.is_empty(), "{typed}: {:?}", wire.kinds());
        assert_eq!(said_text(&mut wire), "Usage: /autocompact on|off|toggle", "{typed}");
        ended_well(&wire, 3);
    }
}

#[test]
fn autocompact_that_pi_refuses_says_so_and_the_turn_ends_well() {
    let mut wire = Wire::open();
    wire.pi.refuses.insert("set_auto_compaction".into(), "Not available in this mode".into());
    wire.prompts(3, "/autocompact on");
    assert_eq!(said_text(&mut wire), "Failed to set auto-compaction: not available in this mode");
    ended_well(&wire, 3);
    // With no word the state is read first, and a state that cannot be read is told the same way.
    wire.pi.refuses.clear();
    wire.pi.refuses.insert("get_state".into(), "pi is busy".into());
    wire.prompts(4, "/autocompact");
    assert_eq!(wire.commands_of("set_auto_compaction").len(), 1, "nothing is set for a state that was not read");
    assert_eq!(said_text(&mut wire), "Failed to set auto-compaction: pi is busy");
    ended_well(&wire, 4);
}

// ---- a Stop, a run that is at work, a late answer

#[test]
fn a_stop_while_a_command_waits_for_pi_ends_the_turn_stopped_at_once_and_the_late_answer_is_dropped() {
    let mut wire = Wire::open();
    wire.pi.ignores.insert("set_session_name".into());
    wire.prompts(3, "/name Fix");
    wire.asks(4, "session/cancel", json!({"sessionId": "s"}));
    assert_eq!(wire.answer(3).and_then(Result::ok), Some(json!({"stopReason": "cancelled"})));
    assert!(wire.commands_of("abort").is_empty(), "there is no run for an abort to reach: {:?}", wire.kinds());
    assert!(wire.bridge.turn.is_none() && !wire.bridge.aborting);
    // pi answers after all: the person has gone on, and is told nothing of it.
    wire.take();
    wire.answer_late("set_session_name");
    assert!(wire.take().is_empty());
    assert_eq!(wire.answers(3), 1);
    // The next line is a prompt like any, and the stop left nothing over for it.
    wire.prompts(5, "go on");
    wire.pi_says(agent_start());
    assert_eq!(wire.commands_of("abort").len(), 0);
}

#[test]
fn the_late_answer_of_a_command_that_was_stopped_does_not_end_the_next_command() {
    let mut wire = Wire::open();
    wire.pi.ignores.insert("set_session_name".into());
    wire.prompts(3, "/name Fix");
    wire.asks(4, "session/cancel", json!({"sessionId": "s"}));
    // The next command waits for pi too, and the answer of the first comes while it does.
    wire.pi.ignores.insert("get_session_stats".into());
    wire.prompts(5, "/session");
    wire.take();
    wire.answer_late("set_session_name");
    assert_eq!(wire.answers(5), 0, "it is the answer of another turn");
    assert!(wire.take().is_empty());
    wire.answer_late("get_session_stats");
    assert!(said_text(&mut wire).starts_with("Session: "));
    ended_well(&wire, 5);
}

#[test]
fn a_command_typed_while_pi_is_at_work_on_a_run_of_its_own_is_sent_to_pi_as_compact_is() {
    let mut wire = Wire::open();
    // pi is at work on a run that the Thread did not begin: no turn is open, as for `/compact`, which is sent all the same.
    wire.pi_says(agent_start());
    wire.prompts(3, "/name Fix");
    assert_eq!(wire.commands_of("set_session_name").len(), 1);
    ended_well(&wire, 3);
    assert!(wire.bridge.streaming, "the run that was not the Thread's goes on");

    // A turn that the Thread began and that is not over refuses a second prompt, whichever it is.
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.prompts(4, "/name Fix");
    wire.prompts(5, "/compact");
    for id in [4, 5] {
        assert!(matches!(wire.answer(id), Some(Err(failure)) if failure.message == "pi has not ended the turn that it is at work on"), "{id}");
    }
    assert!(wire.commands_of("set_session_name").is_empty() && wire.commands_of("compact").is_empty());
}

// ---- through the engine

#[test]
fn a_name_typed_in_the_thread_titles_it_and_the_agent_says_so() {
    let mut rig = Rig::new(None);
    rig.up();
    rig.talk.heard();
    rig.talk.says(chat::Input::Say { text: "/name Fix the parser".into(), files: vec![] });
    rig.serve();
    assert_eq!(rig.commands_of("set_session_name").len(), 1, "{:?}", rig.kinds());
    assert!(rig.commands_of("prompt").is_empty());
    let told = rig.talk.heard();
    let title = told.iter().rev().find_map(|event| match event {
        chat::Event::Titled { title } => Some(title.clone()),
        _ => None,
    });
    assert_eq!(title, Some(Some("Fix the parser".to_string())), "{told:?}");
    let said: String = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(said.contains("Session name set: Fix the parser"), "{said:?} in {told:?}");
    assert_eq!(crate::acp::tests::dones(&told).iter().map(|(how, _)| *how).collect::<Vec<_>>(), [chat::How::Fine]);
}
