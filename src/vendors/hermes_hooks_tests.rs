//! Hermes Agent's hooks (`hermes_hooks.rs`): what its events come to, the command that Cursio writes and how it is known again when the program has moved, the block of `config.yaml`
//! and the pairs of the allowlist (put in, put in twice, taken out with every other byte as it was), and what the status says. The reports are the shapes that a real Hermes 0.23.2 dumped
//! on 2026-11-21 (nine events of a protocol run, `FACTS_2.md` points 8 and 9: `hook_event_name`, `tool_name`, `tool_input`, `session_id`, `cwd`, `profile` and `extra`), with the paths of
//! the run replaced; the screen's own events are the same with `platform` `cli`, as point 8 says, and none for the tool events and the end of a turn. Every file here is made under
//! a folder of the test's own; no real Hermes is started and nothing of a person's `~/.hermes` is read.

use super::VendorHooks;
use super::hermes_hooks::{
    ALLOWLIST_FILE, CONFIG_FILE, HERMES_EVENTS, HOOKS, allowlist_add, allowlist_has, allowlist_remove, banner_eight, banner_for, body_for, command_at, command_for, command_words, config_add,
    config_remove, hermes, is_ours_command, iso_utc,
};
use crate::hooks::{ScreenMark, Told, Verdict};
use crate::install::Hooked;
// The words of the lines that an install and an uninstall say and the file kept beside a config: read only by the tests that run where Cursio writes (`command_at` writes nothing on Windows).
#[cfg(not(windows))]
use crate::install::{ADDED, HAS, HAS_NONE, TOOK, backup_path};
use crate::testkit::scratch::Scratch;
use crate::wire::AgentState;
use serde_json::{Value, json};
use std::path::Path;

/// What a test is run as, which `program_here` says in a test: no program that a test could start by mistake.
const PROGRAM: &str = "/nonexistent/Cursio.app/Contents/MacOS/cursio";
const SESSION: &str = "local-226a7baa48acefb6d8e9dcae6fadecd201098dd85883c3da21a7130c7613dc02";
const NOW: &str = "2026-11-22T01:30:00Z";

fn command() -> String {
    command_for(PROGRAM)
}

/// A report as Hermes gave it to a hook: the fields of the nine that were dumped, the event's own under `extra`.
fn recorded(event: &str, tool: Option<(&str, Value)>, platform: Option<&str>, more: Value) -> Value {
    let mut extra = json!({ "telemetry_schema_version": "hermes.observer.v1", "kanban_task_id": "" });
    if let Some(platform) = platform {
        extra["platform"] = json!(platform);
    }
    for (key, value) in more.as_object().cloned().unwrap_or_default() {
        extra[key] = value;
    }
    let (name, input) = tool.map_or((Value::Null, Value::Null), |(name, input)| (json!(name), input));
    json!({ "hook_event_name": event, "tool_name": name, "tool_input": input, "session_id": SESSION, "cwd": "/home/someone/.hermes/hermes-agent", "profile": "default", "extra": extra })
}

fn ending(more: Value) -> Value {
    let mut extra = json!({ "task_id": SESSION, "turn_id": SESSION, "model": "glm-5.3-flash" });
    for (key, value) in more.as_object().cloned().unwrap_or_default() {
        extra[key] = value;
    }
    recorded("on_session_end", None, None, extra)
}

// ---- what a report comes to ----------------------------------------------------------------------------------------------------

#[test]
fn a_turn_that_begins_is_work_and_the_words_it_was_asked_are_the_task() {
    for platform in [Some("acp"), Some("cli"), None] {
        let said = hermes(&recorded(
            "pre_llm_call",
            None,
            platform,
            json!({ "user_message": "Read the file notes.txt in the current folder with your read tool and tell me its first word.", "is_first_turn": true, "model": "glm-5.3-flash", "sender_id": "uid:501" }),
        ));
        let task = "Read the file notes.txt in the current folder with your read tool and tell me its first word.";
        assert_eq!(said, Verdict::Say(Told { state: Some(AgentState::Working), task: Some(task.to_string()), ..Told::default() }), "{platform:?}");
    }
    let bare = hermes(&recorded("pre_llm_call", None, Some("cli"), json!({})));
    assert_eq!(bare, Verdict::Say(Told { state: Some(AgentState::Working), ..Told::default() }), "no words of the person: work, and no task");
}

#[test]
fn a_tool_about_to_run_and_a_tool_that_has_run_are_work_with_the_step_named() {
    let read = json!({ "path": "notes.txt" });
    let before = hermes(&recorded("pre_tool_call", Some(("read_file", read.clone())), None, json!({ "tool_call_id": "call_d7aa5e0e8dc54ef4952abcf5", "middleware_trace": [] })));
    let after = hermes(&recorded(
        "post_tool_call",
        Some(("read_file", read)),
        None,
        json!({ "result": "{\"content\": \"1|orb scratch file\"}", "duration_ms": 83, "status": "ok", "error_type": null, "error_message": null }),
    ));
    let said = Verdict::Say(Told { state: Some(AgentState::Working), activity: Some("Read notes.txt".to_string()), ..Told::default() });
    assert_eq!(before, said, "SEEN: `read_file` with `path`");
    assert_eq!(after, said);
    let terminal = hermes(&recorded("pre_tool_call", Some(("terminal", json!({ "command": "cargo test" }))), None, json!({})));
    let Verdict::Say(told) = terminal else { panic!("a command is told: {terminal:?}") };
    assert_eq!(told.state, Some(AgentState::Working));
    assert!(told.activity.as_deref().is_some_and(|step| step.contains("cargo test")), "its docs' name for a shell is told as a command: {:?}", told.activity);
    let patch = hermes(&recorded("pre_tool_call", Some(("patch", json!({ "path": "src/a.rs" }))), None, json!({})));
    let Verdict::Say(told) = patch else { panic!("{patch:?}") };
    assert!(told.activity.as_deref().is_some_and(|step| step.contains("a.rs")), "{:?}", told.activity);
    let unknown = hermes(&recorded("pre_tool_call", Some(("something_new", json!({ "x": 1 }))), None, json!({})));
    assert!(matches!(unknown, Verdict::Say(Told { state: Some(AgentState::Working), .. })), "a tool that nothing knows is still work: {unknown:?}");
    let nameless = hermes(&recorded("pre_tool_call", None, None, json!({})));
    assert_eq!(nameless, Verdict::Say(Told { state: Some(AgentState::Working), ..Told::default() }), "a tool with no name is work, and no step is made up");
}

#[test]
fn the_end_of_the_answer_is_done_and_says_the_answer() {
    let said = hermes(&recorded(
        "post_llm_call",
        None,
        Some("acp"),
        json!({ "user_message": "x", "assistant_response": "The first word of notes.txt is **\"orb\"**.", "side_question_token": null, "review_signals": { "tool_iterations_since_skill_review": 2 } }),
    ));
    assert_eq!(said, Verdict::state(AgentState::Done, Some("The first word of notes.txt is **\"orb\"**.".to_string())));
    assert_eq!(hermes(&recorded("post_llm_call", None, None, json!({ "user_message": "x" }))), Verdict::state(AgentState::Done, None), "no answer: done, and nothing to quote");
}

#[test]
fn the_end_of_a_turn_is_done_unless_it_failed_and_a_reduced_shape_ends_nothing() {
    let completed = ending(json!({ "completed": true, "failed": false, "interrupted": false, "turn_exit_reason": "text_response(finish_reason=stop)", "platform": "acp" }));
    assert_eq!(hermes(&completed), Verdict::state(AgentState::Done, None), "SEEN: the nine of the run had this one");
    let interrupted = ending(json!({ "completed": false, "failed": false, "interrupted": true, "turn_exit_reason": "interrupted_by_user" }));
    assert_eq!(hermes(&interrupted), Verdict::state(AgentState::Done, None));
    let failed = ending(json!({ "completed": false, "failed": true, "interrupted": false, "turn_exit_reason": "max_iterations_reached" }));
    assert_eq!(hermes(&failed), Verdict::state(AgentState::Error, Some("max_iterations_reached".to_string())));
    let failed_bare = ending(json!({ "failed": true }));
    assert_eq!(hermes(&failed_bare), Verdict::state(AgentState::Error, None), "a failure with no reason is still a failure");
    // Failed beats completed when both are said.
    let both = ending(json!({ "completed": true, "failed": true }));
    assert_eq!(hermes(&both), Verdict::state(AgentState::Error, None));
    for reduced in [json!({}), json!({ "reason": "cli_close" }), json!({ "completed": false, "failed": false, "interrupted": false })] {
        assert_eq!(hermes(&ending(reduced.clone())), Verdict::Nothing, "{reduced}: no flag that says how the turn ended");
    }
}

#[test]
fn a_session_that_opens_or_closes_and_an_event_nobody_saw_tell_nothing() {
    for event in ["on_session_open", "on_session_start", "on_session_finalize", "subagent_stop", "post_compaction", "SomethingNew", "PreToolUse"] {
        assert_eq!(hermes(&recorded(event, None, Some("cli"), json!({ "reason": "create" }))), Verdict::Nothing, "{event}");
    }
    assert_eq!(hermes(&json!({ "session_id": SESSION })), Verdict::Nothing, "a report with no event name");
    assert_eq!(hermes(&json!([1, 2])), Verdict::Nothing);
    assert_eq!(hermes(&json!({ "hook_event_name": 7 })), Verdict::Nothing);
}

#[test]
fn the_events_that_are_set_up_are_the_four_that_say_something_a_pane_shows() {
    assert_eq!(HERMES_EVENTS, ["pre_llm_call", "pre_tool_call", "post_llm_call", "on_session_end"]);
    for event in ["on_session_open", "on_session_start", "post_tool_call", "on_session_finalize", "subagent_stop", "post_compaction"] {
        assert!(!HERMES_EVENTS.contains(&event), "{event} is seen or not seen, and is not set up");
    }
    for event in HERMES_EVENTS {
        let report = match event {
            "on_session_end" => ending(json!({ "completed": true })),
            "pre_tool_call" => recorded(event, Some(("read_file", json!({ "path": "a.txt" }))), None, json!({})),
            _ => recorded(event, None, Some("cli"), json!({ "user_message": "hi" })),
        };
        assert_ne!(hermes(&report), Verdict::Nothing, "{event}");
    }
}

#[test]
fn the_platform_of_a_report_says_whether_a_screen_is_looked_for_and_what_it_is_looked_for_by() {
    let mark = |platform: Option<&str>| HOOKS.screen_mark(&recorded("pre_llm_call", None, platform, json!({})));
    assert_eq!(mark(Some("cli")), Some(ScreenMark { session: SESSION.to_string(), mark: Some("Session: 226a7baa".to_string()) }), "SEEN: a screen's banner shows eight characters");
    assert_eq!(mark(None), Some(ScreenMark { session: SESSION.to_string(), mark: None }), "the tool events and the end of a turn have no platform: the session alone");
    for platform in ["acp", "tui", "telegram", "discord", "cron"] {
        assert_eq!(mark(Some(platform)), None, "{platform:?}: a Thread tells Cursio itself, and no other platform has a banner that was seen");
    }
    assert_eq!(mark(Some("")), mark(None), "a platform with no word in it says nothing, as a report with none does");
    let no_session = json!({ "hook_event_name": "pre_llm_call", "extra": { "platform": "cli" } });
    assert_eq!(HOOKS.screen_mark(&no_session), None, "no session: nothing to find a pane by");
    let other_form = json!({ "hook_event_name": "pre_llm_call", "session_id": "20260101_abcdef", "extra": { "platform": "cli" } });
    assert_eq!(HOOKS.screen_mark(&other_form), Some(ScreenMark { session: "20260101_abcdef".to_string(), mark: None }), "an id of a form that was not seen has no banner to look for");
    assert!(HOOKS.runs_apart(), "its hooks run apart from the pane");
}

#[test]
fn the_variable_that_names_the_session_of_a_command_and_the_mark_that_finds_its_screen_are_the_cards() {
    assert_eq!(HOOKS.session_variable(), Some("HERMES_SESSION_ID"), "READ in its gateway's source: each command of a tool is given its session's own id");
    assert_eq!(HOOKS.mark_of_session(SESSION), Some(ScreenMark { session: SESSION.to_string(), mark: Some("Session: 226a7baa".to_string()) }));
    assert_eq!(
        HOOKS.mark_of_session("20260101_abcdef"),
        Some(ScreenMark { session: "20260101_abcdef".to_string(), mark: None }),
        "an id of a form that was not seen is looked for by the session alone, and never by a banner that was guessed"
    );
}

#[test]
fn the_banner_shows_the_first_eight_hex_characters_after_local_and_nothing_is_guessed_of_another_form() {
    assert_eq!(banner_eight(SESSION), Some("226a7baa"));
    assert_eq!(banner_for(SESSION).as_deref(), Some("Session: 226a7baa"));
    for odd in ["", "local-", "local-226a7ba", "226a7baa48acefb6", "local-226A7BAA48", "local-226a7baz48", "session-226a7baa48", "local-ééééééééé"] {
        assert_eq!(banner_eight(odd), None, "{odd:?}");
    }
}

// ---- the command ---------------------------------------------------------------------------------------------------------------

#[test]
fn the_command_is_the_program_of_cursio_and_two_words_that_hermes_can_run_with_no_shell() {
    assert_eq!(command(), "/nonexistent/Cursio.app/Contents/MacOS/cursio hook hermes");
    assert!(!command().contains('$') && !command().contains("CURSIO_BIN"), "no shell expands a name in it: Hermes splits the line and runs the words");
    assert_eq!(command_words(&command()).unwrap(), [PROGRAM, "hook", "hermes"]);
}

#[test]
fn a_path_with_a_space_or_a_quote_comes_through_the_split_as_the_one_word_it_is() {
    for program in ["/Applications/My Apps/Cursio.app/Contents/MacOS/cursio", "/Users/o'brien/Apps/Cursio.app/Contents/MacOS/cursio", "/Users/a\"b/c d/cursio", "/Users/tab\there/cursio", "/Users/é — 日本/cursio", "/p/with$dollar/and`tick`/cursio"] {
        let line = command_for(program);
        assert_eq!(command_words(&line).unwrap(), [program, "hook", "hermes"], "{line}");
        assert!(is_ours_command(&line), "{line}: a Cursio that is in such a folder is still Cursio");
    }
    assert_eq!(command_for("/a b/cursio"), "'/a b/cursio' hook hermes");
    assert_eq!(command_for("/o'b/cursio"), "'/o'\\''b/cursio' hook hermes");
}

#[test]
fn the_split_is_the_one_a_shell_makes_of_a_line_without_expanding_anything() {
    assert_eq!(command_words("a b  c").unwrap(), ["a", "b", "c"]);
    assert_eq!(command_words("'a b' \"c d\" e\\ f").unwrap(), ["a b", "c d", "e f"]);
    assert_eq!(command_words("\"a \\\" \\\\ \\n\"").unwrap(), ["a \" \\ \\n"], "inside double quotes a backslash only escapes a quote and a backslash");
    assert_eq!(command_words("a'b c'd").unwrap(), ["ab cd"], "a quote in the middle of a word joins");
    assert_eq!(command_words("''").unwrap(), [""], "an empty pair of quotes is an empty word");
    assert_eq!(command_words("").unwrap(), Vec::<String>::new());
    assert_eq!(command_words("$HOME `x` $(y)").unwrap(), ["$HOME", "`x`", "$(y)"], "nothing is expanded");
    assert!(command_words("'open").is_none() && command_words("\"open").is_none() && command_words("a\\").is_none(), "a quote that is never closed is no command");
}

/// The split that Hermes makes of a hook's command is Python's `shlex.split` (its page says `runs via shlex.split, shell=False`): the words of every line that Cursio writes, and of the odd lines above,
/// are the ones that a real `python3` reads, asked of one where there is one (a computer with none says so and passes: the table above is the rule for it).
#[test]
fn the_words_of_a_command_are_the_ones_that_pythons_shlex_makes_of_it() {
    use std::io::Write as _;
    use std::process::{Command, Stdio};
    let mut lines: Vec<String> = ["/Applications/My Apps/Cursio.app/Contents/MacOS/cursio", "/Users/o'brien/Apps/Cursio.app/Contents/MacOS/cursio", "/Users/a\"b/c d/cursio", "/Users/tab\there/cursio", "/Users/é — 日本/cursio", "/p/with$dollar/and`tick`/cursio", "/p/back\\slash/cursio", PROGRAM]
        .iter()
        .map(|program| command_for(program))
        .collect();
    lines.extend(["a b  c", "'a b' \"c d\" e\\ f", "\"a \\\" \\\\ \\n\"", "a'b c'd", "''", "", "$HOME `x` $(y)", "'open", "\"open", "a\\", "  lead and trail  "].map(str::to_string));
    let code = "import json, shlex, sys\nout = []\nfor line in json.load(sys.stdin):\n    try:\n        out.append(shlex.split(line))\n    except ValueError:\n        out.append(None)\nprint(json.dumps(out))\n";
    let started = Command::new("python3").args(["-c", code]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = started else {
        println!("SKIPPED: no python3 to ask what shlex.split makes of a line");
        return;
    };
    child.stdin.take().expect("its input").write_all(serde_json::to_string(&lines).unwrap().as_bytes()).expect("the lines go in");
    let (told, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = told.send(child.wait_with_output());
    });
    let done = heard.recv_timeout(crate::testkit::slack_for(std::time::Duration::from_secs(20))).expect("python3 answers in time").expect("python3 ends");
    assert!(done.status.success(), "python3 failed: {:?}", done.status);
    let theirs: Vec<Option<Vec<String>>> = serde_json::from_slice(&done.stdout).expect("python3 printed JSON");
    assert_eq!(theirs.len(), lines.len());
    for (line, theirs) in lines.iter().zip(theirs) {
        assert_eq!(command_words(line), theirs, "{line:?}");
    }
}

#[test]
fn a_command_is_cursios_by_the_program_it_names_wherever_that_has_moved_to() {
    for ours in [
        PROGRAM,
        "/Applications/Cursio.app/Contents/MacOS/cursio",
        "/Users/someone/Applications/Cursio Beta.app/Contents/MacOS/cursio",
        "/home/me/.cursio/bin/cursio-9d8b40f1",
        "/home/me/.cursio/bin/cursio-9d8b40f1b2c3",
        "/home/me/.cursio/bin/current",
        "cursio",
    ] {
        assert!(is_ours_command(&command_for(ours)), "{ours}");
        assert!(crate::install::ours(&command_for(ours), "hermes"), "{ours}: `hooks uninstall` finds it by the same rule");
        assert!(!crate::install::ours(&command_for(ours), "claude"), "{ours}: and it is Hermes's and no other agent's");
    }
    for not_ours in [
        "/home/me/audit.sh hook hermes",
        "/home/me/bin/current hook hermes",
        "cursio hook claude",
        "cursio hook hermes --more",
        "echo cursio hook hermes",
        "python3 /x/cursio hook hermes",
        "/x/cursio hook hermes;rm -rf",
        "/x/cursio-notahash hook hermes",
        "/x/cursio hook",
        "hook hermes",
        "",
        "'/x/cursio hook hermes",
    ] {
        assert!(!is_ours_command(not_ours), "{not_ours:?} is somebody else's");
    }
    // The form the other agents run is found by `hooks uninstall` too: a line that somebody wrote after one of those.
    assert!(crate::install::ours("\"$CURSIO_BIN\" hook hermes", "hermes"));
    assert!(!is_ours_command("\"$CURSIO_BIN\" hook hermes"), "but it is not a command that Hermes could run");
}

// ---- the block of config.yaml --------------------------------------------------------------------------------------------------

/// A `config.yaml` as a fresh home of Hermes makes it, with some of a person's own changes: comments, keys, a nested mapping, and the examples of `hooks:` and `mcp_servers:` that are
/// commented out. (The real one that was seen is 2,457 lines of this kind; `a_real_config_of_hermes_comes_back_byte_for_byte` runs a copy of it where one is given.)
const CONFIG: &str = "# Hermes Agent configuration\n# Everything here is read at start.\n\nmodel:\n  default: \"glm-5.3-flash\"\n  provider: \"custom\"\n  base_url: \"http://127.0.0.1:8790/v1\"\n\nterminal:\n  backend: \"local\"\n  cwd: \".\"   # where it works\n\n# Shell hooks run a program when an event fires.\n# hooks:\n#   pre_llm_call:\n#     - command: \"~/.hermes/agent-hooks/audit.sh\"\n# hooks_auto_accept: false\n\n# mcp_servers:\n#   github:\n#     command: \"npx\"\n\ndisplay:\n  skin: \"default\"\n  tool_progress: all\n";

fn block_of(text: &str) -> &str {
    &text[text.find("# >>> Cursio hooks >>>").expect("a block")..]
}

#[test]
fn the_block_is_the_four_events_with_one_hook_each_a_short_timeout_and_no_matcher() {
    let lines = body_for(&command());
    assert_eq!(lines.len(), 1 + 3 * HERMES_EVENTS.len());
    assert_eq!(lines[0], "hooks:");
    for (at, event) in HERMES_EVENTS.iter().enumerate() {
        assert_eq!(lines[1 + 3 * at], format!("  {event}:"));
        assert_eq!(lines[2 + 3 * at], format!("    - command: \"{PROGRAM} hook hermes\""));
        assert_eq!(lines[3 + 3 * at], "      timeout: 5");
    }
    assert!(!lines.join("\n").contains("matcher"), "its docs: an omitted matcher matches every tool");
}

#[test]
fn a_command_with_a_quote_and_a_backslash_is_a_double_quoted_scalar_that_reads_back_as_it_was() {
    let line = command_for("/Users/a\"b\\c d/cursio");
    let lines = body_for(&line);
    let scalar = lines[2].strip_prefix("    - command: ").unwrap();
    let back: String = serde_json::from_str(scalar).expect("a YAML double-quoted scalar of this shape is a JSON string too");
    assert_eq!(back, line);
}

#[test]
fn the_block_goes_after_the_last_line_and_takes_out_again_to_the_byte() {
    let new = config_add(Some(CONFIG), &command()).unwrap().expect("a change");
    assert!(new.starts_with(CONFIG) && new.ends_with("# <<< Cursio hooks <<<\n"));
    let block = block_of(&new);
    assert!(block.contains("\nhooks:\n  pre_llm_call:\n    - command: "), "{block}");
    assert!(new.contains("# hooks_auto_accept: false"), "the person's lines stay");
    assert_eq!(config_add(Some(&new), &command()).unwrap(), None, "again: nothing to change");
    assert_eq!(config_remove(Some(&new)).unwrap().as_deref(), Some(CONFIG));
    assert_eq!(config_remove(Some(CONFIG)).unwrap(), None);
}

#[test]
fn a_file_with_no_final_line_end_or_with_crlf_comes_back_as_it_was() {
    let bare = CONFIG.trim_end_matches('\n');
    let crlf = CONFIG.replace('\n', "\r\n");
    let crlf_bare = crlf.trim_end_matches("\r\n").to_string();
    for first in [bare.to_string(), crlf.clone(), crlf_bare, String::new()] {
        let new = config_add(Some(&first), &command()).unwrap().expect("a change");
        if first.contains('\r') {
            assert_eq!(new.matches("\r\n").count(), new.matches('\n').count(), "every line end is CRLF");
        }
        assert_eq!(config_remove(Some(&new)).unwrap().as_deref(), Some(first.as_str()), "{} bytes", first.len());
    }
}

#[test]
fn a_hooks_key_of_the_persons_is_refused_in_words_and_a_neighbour_of_the_name_is_not() {
    let own = format!("{CONFIG}hooks:\n  pre_llm_call:\n    - command: \"/home/me/audit.sh\"\n");
    let problem = config_add(Some(&own), &command()).unwrap_err();
    assert!(problem.contains("`hooks:` of its own") && problem.contains(&format!("line {}", CONFIG.lines().count() + 1)), "{problem}");
    assert!(problem.contains("never changes a line of yours"), "{problem}");
    // `hooks_auto_accept` is another key, whatever its value is; it is never written, never turned on and never touched.
    let accepting = format!("{CONFIG}hooks_auto_accept: true\n");
    let new = config_add(Some(&accepting), &command()).unwrap().expect("not refused");
    assert!(new.starts_with(&accepting));
    assert_eq!(new.matches("accept").count(), accepting.matches("accept").count(), "Cursio's block says nothing of accepting hooks");
    assert_eq!(config_remove(Some(&new)).unwrap().as_deref(), Some(accepting.as_str()));
}

#[test]
fn a_block_that_was_written_for_a_program_that_has_moved_is_replaced_in_place() {
    let old = command_for("/old/place/Cursio.app/Contents/MacOS/cursio");
    let mut first = config_add(Some(CONFIG), &old).unwrap().unwrap();
    first.push_str("after_the_block: 1\n");
    let new = config_add(Some(&first), &command()).unwrap().expect("brought up to date");
    assert!(new.contains(PROGRAM) && !new.contains("/old/place"), "{new}");
    assert!(new.ends_with("# <<< Cursio hooks <<<\nafter_the_block: 1\n"), "what the person wrote after the block stays after it");
    assert_eq!(config_remove(Some(&new)).unwrap().as_deref(), Some(format!("{CONFIG}after_the_block: 1\n").as_str()));
    assert_eq!(config_remove(Some(&first)).unwrap().as_deref(), Some(format!("{CONFIG}after_the_block: 1\n").as_str()), "and the old form comes out as well");
}

// ---- the allowlist -------------------------------------------------------------------------------------------------------------

/// The allowlist as Hermes writes it: two spaces, the keys of an entry in sorted order, the entries in the order they were allowed.
const THEIRS: &str = "{\n  \"approvals\": [\n    {\n      \"approved_at\": \"2026-11-20T10:00:00Z\",\n      \"command\": \"/home/me/audit.sh\",\n      \"event\": \"pre_llm_call\",\n      \"script_mtime_at_approval\": \"2026-11-19T09:00:00Z\"\n    },\n    {\n      \"approved_at\": \"2026-11-20T10:05:00Z\",\n      \"command\": \"/home/me/after.sh --fast\",\n      \"event\": \"on_session_end\",\n      \"script_mtime_at_approval\": null\n    }\n  ]\n}";

fn entries(text: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(text).unwrap()["approvals"].as_array().unwrap().clone()
}

#[test]
fn a_new_allowlist_has_one_pair_for_each_event_in_the_way_hermes_writes_it() {
    let new = allowlist_add(None, &command(), NOW).unwrap().expect("a new file");
    assert!(new.ends_with("}\n"), "{new:?}");
    let all = entries(&new);
    assert_eq!(all.len(), HERMES_EVENTS.len());
    for (entry, event) in all.iter().zip(HERMES_EVENTS) {
        assert_eq!(entry["event"], event);
        assert_eq!(entry["command"], command().as_str());
        assert_eq!(entry["approved_at"], NOW);
        assert!(entry["script_mtime_at_approval"].is_null(), "the time that the program was changed is not Cursio's to say: it changes with every update");
        let keys: Vec<&str> = entry.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["approved_at", "command", "event", "script_mtime_at_approval"], "sorted, as Hermes saves them");
    }
    assert!(new.starts_with("{\n  \"approvals\": [\n    {\n      \"approved_at\""), "two spaces, as Hermes writes it: {new}");
    assert_eq!(allowlist_add(Some(&new), &command(), NOW).unwrap(), None, "again: nothing to change");
    assert_eq!(allowlist_has(Some(&new), &command()).unwrap(), HERMES_EVENTS.len());
    assert_eq!(allowlist_has(Some(&new), "/other/cursio hook hermes").unwrap(), 0);
}

#[test]
fn what_a_person_allowed_stays_where_it_is_when_cursios_pairs_go_in_and_out() {
    let with = allowlist_add(Some(THEIRS), &command(), NOW).unwrap().expect("a change");
    let all = entries(&with);
    assert_eq!(all.len(), 2 + HERMES_EVENTS.len());
    assert_eq!(&all[..2], &entries(THEIRS)[..], "their entries come first, as they were");
    assert!(!with.ends_with('\n'), "the file had no final line end, and has none: {with:?}");
    assert_eq!(allowlist_remove(Some(&with)).unwrap().as_deref(), Some(THEIRS), "every byte of the file as it was");
    assert_eq!(allowlist_remove(Some(THEIRS)).unwrap(), None, "none of Cursio's: nothing to take out");
}

#[test]
fn an_entry_of_another_command_on_the_same_events_is_never_taken_and_neither_is_one_that_only_looks_like_ours() {
    let theirs = json!({ "approvals": [
        { "approved_at": "a", "command": "/home/me/audit.sh", "event": "pre_llm_call", "script_mtime_at_approval": null },
        { "approved_at": "b", "command": "/home/me/cursio-wrapper hook hermes extra", "event": "pre_tool_call", "script_mtime_at_approval": null },
        { "approved_at": "c", "command": "/home/me/audit.sh hook hermes", "event": "post_llm_call", "script_mtime_at_approval": null },
        { "approved_at": "d", "command": "echo cursio hook hermes", "event": "on_session_end", "script_mtime_at_approval": null }
    ] });
    let text = serde_json::to_string_pretty(&theirs).unwrap();
    let with = allowlist_add(Some(&text), &command(), NOW).unwrap().unwrap();
    assert_eq!(entries(&with).len(), 4 + HERMES_EVENTS.len());
    assert_eq!(allowlist_remove(Some(&with)).unwrap().as_deref(), Some(text.as_str()));
}

#[test]
fn the_keys_of_an_entry_of_the_persons_keep_their_order_and_other_keys_of_the_file_stay() {
    let text = "{\n  \"approvals\": [\n    {\n      \"event\": \"pre_llm_call\",\n      \"command\": \"/home/me/audit.sh\",\n      \"note\": \"mine\",\n      \"approved_at\": \"x\"\n    }\n  ],\n  \"version\": 2\n}\n";
    let with = allowlist_add(Some(text), &command(), NOW).unwrap().unwrap();
    // The person's entry up to its closing brace is as it was; what follows it is a comma, the line end that the comma needs, and Cursio's entries.
    let theirs = &text[..text.find("    }").unwrap() + "    }".len()];
    assert!(with.starts_with(theirs), "the entry of the person's is as it was, keys in its order:\n{with}");
    assert!(with.contains("\"version\": 2"), "{with}");
    assert_eq!(allowlist_remove(Some(&with)).unwrap().as_deref(), Some(text));
}

#[test]
fn a_pair_for_a_program_that_has_moved_is_swapped_for_the_new_one_in_the_same_change() {
    let old = command_for("/old/place/Cursio.app/Contents/MacOS/cursio");
    let first = allowlist_add(Some(THEIRS), &old, NOW).unwrap().unwrap();
    assert_eq!(allowlist_has(Some(&first), &old).unwrap(), HERMES_EVENTS.len());
    let new = allowlist_add(Some(&first), &command(), NOW).unwrap().expect("a change");
    assert_eq!(allowlist_has(Some(&new), &old).unwrap(), 0, "a pair that can never run is not left to be taken for consent");
    assert_eq!(allowlist_has(Some(&new), &command()).unwrap(), HERMES_EVENTS.len());
    assert_eq!(&entries(&new)[..2], &entries(THEIRS)[..]);
    assert_eq!(allowlist_remove(Some(&first)).unwrap().as_deref(), Some(THEIRS), "and a pair of the old program comes out on its own");
}

#[test]
fn an_allowlist_that_cannot_be_read_is_told_in_words_and_left_as_it_is() {
    assert!(allowlist_add(Some("{ \"approvals\": ["), &command(), NOW).is_err());
    assert!(allowlist_remove(Some("not json")).is_err());
    let not_a_list = "{ \"approvals\": {} }";
    for result in [allowlist_add(Some(not_a_list), &command(), NOW), allowlist_remove(Some(not_a_list))] {
        assert!(result.unwrap_err().contains("`approvals` that is not a list"));
    }
    assert!(allowlist_has(Some("[1]"), &command()).is_err());
    assert_eq!(allowlist_remove(Some("{}")).unwrap(), None, "no list: nothing of Cursio's to take");
    assert_eq!(allowlist_add(Some("{}"), &command(), NOW).unwrap().map(|text| entries(&text).len()), Some(HERMES_EVENTS.len()));
}

#[test]
fn the_time_is_written_as_hermes_writes_it() {
    assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso_utc(951_782_400), "2000-02-29T00:00:00Z");
    assert_eq!(iso_utc(1_795_300_000), "2026-11-21T22:26:40Z");
    assert_eq!(iso_utc(4_102_444_800), "2100-01-01T00:00:00Z");
}

// ---- the files in Hermes's folder ----------------------------------------------------------------------------------------------
// What Cursio writes there is proved where it writes: `command_at` says that Hermes was never run on Windows and writes nothing, so the tests of this part that read what was written are not built
// there, and `on_windows_every_verb_says_why_and_writes_nothing` is the one that proves, on Windows, what it does instead.

fn home(name: &str) -> Scratch {
    let folder = Scratch::new(name);
    folder.create();
    folder
}

fn write(folder: &Path, name: &str, text: &str) -> std::path::PathBuf {
    let path = folder.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// The names in a folder, sorted: nothing may be left there that was not put there on purpose.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[cfg(windows)]
#[test]
fn on_windows_every_verb_says_why_and_writes_nothing() {
    let folder = home("hermes_hooks_windows");
    write(&folder, CONFIG_FILE, CONFIG);
    for verb in ["status", "install", "uninstall"] {
        for dry in [false, true] {
            let (lines, problem) = command_at(&folder, verb, dry);
            assert!(lines.is_empty(), "{verb}: {lines:?}");
            assert!(problem.is_some_and(|problem| problem.contains("never run on Windows")), "{verb} dry {dry}");
        }
    }
    assert_eq!(names(&folder), [CONFIG_FILE], "nothing is made beside the config");
    assert!(!folder.join(ALLOWLIST_FILE).exists(), "least of all the consent for hooks that were not put in");
    assert_eq!(read(&folder.join(CONFIG_FILE)), CONFIG, "and the config is as it was");
}

#[cfg(not(windows))]
#[test]
fn installing_writes_the_block_and_the_pairs_and_leaves_every_other_byte_as_it_was() {
    let folder = home("hermes_hooks_install");
    let config = write(&folder, CONFIG_FILE, CONFIG);
    let allowlist = folder.join(ALLOWLIST_FILE);
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::No);

    let (lines, problem) = command_at(&folder, "install", false);
    assert_eq!(problem, None);
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("allowed Cursio's hooks in") && lines[1].contains(ADDED), "{lines:?}");
    let text = read(&config);
    assert!(text.starts_with(CONFIG) && text.ends_with("# <<< Cursio hooks <<<\n"));
    assert_eq!(read(&backup_path(&config)), CONFIG, "the file as the person had it is kept beside it");
    assert_eq!(entries(&read(&allowlist)).len(), HERMES_EVENTS.len());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(std::fs::metadata(&allowlist).unwrap().permissions().mode() & 0o777, 0o600, "Hermes saves it for the person alone, and so does Cursio");
    }
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::Yes);
    let (status, problem) = command_at(&folder, "status", false);
    assert_eq!(problem, None);
    assert!(status[0].contains("installed in") && status[0].contains("allowed in"), "{status:?}");
    assert!(!names(&folder).iter().any(|name| name.contains("lock")), "no stray file is made for a lock: {:?}", names(&folder));
}

#[cfg(not(windows))]
#[test]
fn installing_twice_changes_nothing_the_second_time_and_a_dry_run_changes_nothing_at_all() {
    let folder = home("hermes_hooks_twice");
    let config = write(&folder, CONFIG_FILE, CONFIG);

    let (lines, problem) = command_at(&folder, "install", true);
    assert_eq!(problem, None);
    assert!(lines.iter().all(|line| line.contains("would change") || line.contains("would")), "{lines:?}");
    assert_eq!(read(&config), CONFIG, "a dry run writes nothing");
    assert_eq!(names(&folder), [CONFIG_FILE], "and makes nothing");

    command_at(&folder, "install", false);
    let (text, allowed) = (read(&config), read(&folder.join(ALLOWLIST_FILE)));
    let (lines, problem) = command_at(&folder, "install", false);
    assert_eq!(problem, None);
    assert!(lines[0].contains("already allows") && lines[1].contains(HAS), "{lines:?}");
    assert_eq!((read(&config), read(&folder.join(ALLOWLIST_FILE))), (text, allowed), "the second install leaves both files as they are");
}

#[cfg(not(windows))]
#[test]
fn uninstalling_takes_only_cursios_lines_and_pairs_out_and_the_folder_is_as_it_was() {
    let folder = home("hermes_hooks_uninstall");
    let config = write(&folder, CONFIG_FILE, CONFIG);
    let allowlist = write(&folder, ALLOWLIST_FILE, THEIRS);
    command_at(&folder, "install", false);
    assert_ne!(read(&allowlist), THEIRS);

    let (lines, problem) = command_at(&folder, "uninstall", false);
    assert_eq!(problem, None);
    assert!(lines[0].contains(TOOK) && lines[1].contains("took Cursio's hooks out of"), "{lines:?}");
    assert_eq!(read(&config), CONFIG, "every byte of the person's file");
    assert_eq!(read(&allowlist), THEIRS, "and of the list of what they allowed");
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::No);

    let (lines, problem) = command_at(&folder, "uninstall", false);
    assert_eq!(problem, None);
    assert!(lines[0].contains(HAS_NONE) && lines[1].contains("has none of Cursio's hooks"), "a second uninstall has nothing to take: {lines:?}");
    assert_eq!(read(&config), CONFIG);
}

#[cfg(not(windows))]
#[test]
fn the_copies_beside_the_config_and_the_allowlist_stay_the_first_ones_through_uninstall_and_install_again() {
    let folder = home("hermes_hooks_first_copy");
    let config = write(&folder, CONFIG_FILE, CONFIG);
    let allowlist = write(&folder, ALLOWLIST_FILE, THEIRS);
    command_at(&folder, "install", false);
    let kept = || (read(&backup_path(&config)), read(&backup_path(&allowlist)));
    assert_eq!(kept(), (CONFIG.to_string(), THEIRS.to_string()), "the files as the person had them before Cursio first changed them");
    // Taken out and put in again: a copy made again at each change was the file with Cursio's own block and pairs in it by the second (b4623).
    for verb in ["uninstall", "install", "uninstall"] {
        let (_, problem) = command_at(&folder, verb, false);
        assert_eq!(problem, None, "{verb}");
        assert_eq!(kept(), (CONFIG.to_string(), THEIRS.to_string()), "{verb}: the first copies stay");
    }
}

#[cfg(not(windows))]
#[test]
fn a_file_that_was_made_for_the_install_has_no_pair_of_cursios_after_it_goes_and_the_config_is_as_it_was() {
    let folder = home("hermes_hooks_made");
    let config = write(&folder, CONFIG_FILE, CONFIG);
    command_at(&folder, "install", false);
    command_at(&folder, "uninstall", false);
    assert_eq!(read(&config), CONFIG);
    let left = read(&folder.join(ALLOWLIST_FILE));
    assert_eq!(entries(&left).len(), 0, "the file that Cursio made holds no pair of Cursio's: {left}");
    assert_eq!(allowlist_has(Some(&left), &command()).unwrap(), 0);
}

#[cfg(not(windows))]
#[test]
fn a_config_with_a_hooks_key_of_its_own_is_refused_and_the_allowlist_is_not_touched_either() {
    let folder = home("hermes_hooks_refused");
    let own = format!("{CONFIG}hooks:\n  pre_llm_call:\n    - command: \"/home/me/audit.sh\"\n");
    let config = write(&folder, CONFIG_FILE, &own);
    let (lines, problem) = command_at(&folder, "install", false);
    assert!(lines.is_empty(), "{lines:?}");
    let problem = problem.expect("the person is told why");
    assert!(problem.contains("`hooks:` of its own") && problem.contains("never changes a line of yours"), "{problem}");
    assert_eq!(read(&config), own, "the file is as it was");
    assert_eq!(names(&folder), [CONFIG_FILE], "no backup, no allowlist: nothing was consented to for hooks that were not put in");
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::No, "theirs are not Cursio's");
}

#[cfg(not(windows))]
#[test]
fn a_home_where_hermes_has_not_run_has_no_config_and_none_is_made_for_it() {
    let folder = home("hermes_hooks_not_run");
    let (lines, problem) = command_at(&folder, "install", false);
    assert!(lines.is_empty(), "{lines:?}");
    let problem = problem.expect("the person is told why");
    assert!(problem.contains("is not there yet") && problem.contains("start it once"), "{problem}");
    assert!(names(&folder).is_empty(), "Cursio does not make a file that Hermes then reads as its whole settings: {:?}", names(&folder));
    let (lines, problem) = command_at(&folder, "status", false);
    assert!(problem.is_none() && lines[0].contains("no hooks in"), "{lines:?}");
    let (lines, problem) = command_at(&folder, "uninstall", false);
    assert_eq!((problem, lines[0].contains(HAS_NONE)), (None, true), "{lines:?}");
    assert!(names(&folder).is_empty());
    let there = Scratch::new("hermes_hooks_no_folder");
    assert_eq!(HOOKS.is_installed_in(&there).0, Hooked::NotHere, "no folder: Hermes is not here");
}

#[cfg(not(windows))]
#[test]
fn the_status_says_how_it_stands_in_each_of_its_five_ways() {
    let folder = home("hermes_hooks_standing");
    write(&folder, CONFIG_FILE, CONFIG);
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::No);
    let (lines, problem) = HOOKS.install_or_remove_in(&folder, "install", false, true);
    assert_eq!(problem, None);
    assert_eq!(lines.len(), 2);
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::Yes);

    // The consent is partly there: Hermes skips what is not allowed.
    let allowlist = folder.join(ALLOWLIST_FILE);
    let mut all = entries(&read(&allowlist));
    all.truncate(3);
    write(&folder, ALLOWLIST_FILE, &serde_json::to_string_pretty(&json!({ "approvals": all })).unwrap());
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::Untrusted(1));
    std::fs::remove_file(&allowlist).unwrap();
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::Untrusted(HERMES_EVENTS.len()));
    let (lines, _) = command_at(&folder, "status", false);
    assert!(lines[0].contains("skips 4 of them until they are allowed"), "{lines:?}");
    // And it is put right by installing again.
    command_at(&folder, "install", false);
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::Yes);

    // Unreadable: a hooks key of the person's beside the block, a mark with no mate, a list that is not JSON.
    let config = folder.join(CONFIG_FILE);
    let text = read(&config);
    write(&folder, CONFIG_FILE, &format!("hooks:\n  mine: []\n{text}"));
    let Hooked::Unreadable(why) = HOOKS.is_installed_in(&folder).0 else { panic!("two hooks keys") };
    assert!(why.contains("`hooks:` of its own") && why.contains("line 1"), "{why}");
    write(&folder, CONFIG_FILE, &text.replace("# <<< Cursio hooks <<<", "# gone"));
    assert!(matches!(HOOKS.is_installed_in(&folder).0, Hooked::Unreadable(_)), "a mark with no mate");
    write(&folder, CONFIG_FILE, &text);
    write(&folder, ALLOWLIST_FILE, "not json");
    assert!(matches!(HOOKS.is_installed_in(&folder).0, Hooked::Unreadable(_)), "an allowlist that is not JSON");
}

#[cfg(not(windows))]
#[test]
fn a_program_that_has_moved_leaves_a_block_that_the_status_calls_old_and_install_brings_up_and_uninstall_takes_out() {
    let folder = home("hermes_hooks_moved");
    let config = write(&folder, CONFIG_FILE, CONFIG);
    let allowlist = write(&folder, ALLOWLIST_FILE, THEIRS);
    // What an older Cursio, or one that was somewhere else, wrote.
    let old = command_for("/old/place/Cursio.app/Contents/MacOS/cursio");
    write(&folder, CONFIG_FILE, &config_add(Some(CONFIG), &old).unwrap().unwrap());
    write(&folder, ALLOWLIST_FILE, &allowlist_add(Some(THEIRS), &old, NOW).unwrap().unwrap());

    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::Old);
    let (lines, problem) = command_at(&folder, "status", false);
    assert_eq!(problem, None);
    assert!(lines[0].contains("not what this Cursio would write") && lines[0].contains("cannot reach Cursio"), "{lines:?}");

    command_at(&folder, "install", false);
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::Yes);
    assert!(!read(&config).contains("/old/place") && !read(&allowlist).contains("/old/place"), "the old program is in neither file now");
    assert_eq!(entries(&read(&allowlist)).len(), 2 + HERMES_EVENTS.len(), "and the pairs were swapped, not added to");

    // Uninstalling from the old state takes the old form out as well.
    write(&folder, CONFIG_FILE, &config_add(Some(CONFIG), &old).unwrap().unwrap());
    write(&folder, ALLOWLIST_FILE, &allowlist_add(Some(THEIRS), &old, NOW).unwrap().unwrap());
    command_at(&folder, "uninstall", false);
    assert_eq!((read(&config), read(&allowlist)), (CONFIG.to_string(), THEIRS.to_string()));
}

#[cfg(not(windows))]
#[test]
fn a_config_with_crlf_or_with_no_final_line_end_comes_back_whole_through_the_whole_install_and_uninstall() {
    for (name, first) in [("crlf", CONFIG.replace('\n', "\r\n")), ("bare", CONFIG.trim_end().to_string()), ("empty", String::new())] {
        let folder = home(&format!("hermes_hooks_shape_{name}"));
        let config = write(&folder, CONFIG_FILE, &first);
        let (_, problem) = command_at(&folder, "install", false);
        assert_eq!(problem, None, "{name}");
        assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::Yes, "{name}");
        command_at(&folder, "uninstall", false);
        assert_eq!(read(&config), first, "{name}");
    }
}

#[cfg(unix)]
#[test]
fn a_config_that_is_a_link_is_written_through_and_stays_a_link() {
    let folder = home("hermes_hooks_link");
    let dotfiles = home("hermes_hooks_dotfiles");
    let target = write(&dotfiles, "hermes.yaml", CONFIG);
    let config = folder.join(CONFIG_FILE);
    std::os::unix::fs::symlink(&target, &config).unwrap();
    let (_, problem) = command_at(&folder, "install", false);
    assert_eq!(problem, None);
    assert!(std::fs::symlink_metadata(&config).unwrap().file_type().is_symlink(), "the link is still a link");
    assert!(read(&target).contains("# >>> Cursio hooks >>>"), "the file it points to has the block");
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::Yes);
    command_at(&folder, "uninstall", false);
    assert!(std::fs::symlink_metadata(&config).unwrap().file_type().is_symlink());
    assert_eq!(read(&target), CONFIG);
}

#[cfg(unix)]
#[test]
fn a_config_that_cannot_be_written_is_told_and_nothing_else_is_written_for_it() {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = home("hermes_hooks_readonly");
    let config = write(&folder, CONFIG_FILE, CONFIG);
    std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o444)).unwrap();
    let (lines, problem) = command_at(&folder, "install", false);
    let problem = problem.expect("told");
    assert!(lines.is_empty() || lines.len() == 1, "{lines:?}");
    assert!(!problem.is_empty());
    assert_eq!(read(&config), CONFIG);
    assert!(HOOKS.is_installed_in(&folder).0 == Hooked::No, "nothing of Cursio's is in the config");
    std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o644)).unwrap();
}

/// A copy of a real `config.yaml` (the one that a fresh home of Hermes 0.23.2 made, 2,457 lines, `config.yaml.before_hooks_probe` of the evidence), given by the variable
/// `CURSIO_HERMES_CONFIG_COPY`. Not in the gate: the file is not in the repository, and a test never reads a person's own. What it does not print is the file.
#[test]
fn a_real_config_of_hermes_comes_back_byte_for_byte() {
    let Some(copy) = std::env::var_os("CURSIO_HERMES_CONFIG_COPY") else {
        println!("SKIPPED: no copy of a real config.yaml was given (CURSIO_HERMES_CONFIG_COPY)");
        return;
    };
    let first = std::fs::read(&copy).expect("the copy");
    let first = String::from_utf8(first).expect("UTF-8");
    let folder = home("hermes_hooks_real");
    let config = write(&folder, CONFIG_FILE, &first);
    let (_, problem) = command_at(&folder, "install", false);
    assert_eq!(problem, None, "a fresh config has no active `hooks:` of its own");
    let once = read(&config);
    assert!(once.starts_with(&first) && once.len() > first.len());
    assert_eq!(HOOKS.is_installed_in(&folder).0, Hooked::Yes);
    command_at(&folder, "install", false);
    assert!(read(&config) == once, "installing twice changed the file");
    command_at(&folder, "uninstall", false);
    let back = read(&config);
    let at = back.bytes().zip(first.bytes()).position(|(a, b)| a != b);
    assert!(back == first, "the real config did not come back: it differs at byte {at:?}, {} bytes against {}", back.len(), first.len());
    // And with an active `hooks:` of its own, put at its end, the install is refused.
    let own = format!("{first}\nhooks:\n  pre_llm_call: []\n");
    write(&folder, CONFIG_FILE, &own);
    let (_, problem) = command_at(&folder, "install", false);
    assert!(problem.is_some_and(|problem| problem.contains("`hooks:` of its own")));
    assert!(read(&config) == own);
}
