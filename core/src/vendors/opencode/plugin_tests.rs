//! The plugin that Cursio puts in OpenCode's `plugins` folder (`extensions/opencode.js`), run as OpenCode runs a plugin, and what Cursio does about
//! the two forms in which the lines of OpenCode's versions take one.
//!
//! The plugin is a file of JavaScript, so it is run by node, once for all the tests of this file: the one function it exports is called with a host
//! of the test's own (a directory and a client that answers `session.get` and `session.messages`), the events of a session are given to the hooks
//! that it answers with, one by one, and what it says to the terminal is read back as the reports that it carries. Where there is no node here,
//! the tests that need it say `SKIPPED` and end, as the other tests that run a file of JavaScript do (the extension of pi). Nothing is said to a
//! terminal of a person's: the runner takes what the plugin says in both of the places that it says it in.

use super::*;
use serde_json::json;
use std::sync::OnceLock;

/// What the plugin says, as it says it: what every report has, and what is its own.
fn report(event: &str, session: &str, more: Value) -> Value {
    let mut said = json!({"v": 1, "agent": "opencode", "event": event, "session_id": session, "cwd": "/work/proj", "project": "proj"});
    if let (Some(said), Some(more)) = (said.as_object_mut(), more.as_object()) {
        said.extend(more.clone());
    }
    said
}

/// What the runner came to, as the one line of JSON that it ends on; none where there is no node here (said once, as `SKIPPED`).
fn ran() -> Option<&'static Value> {
    static RAN: OnceLock<Option<Value>> = OnceLock::new();
    RAN.get_or_init(run_in_node).as_ref()
}

/// One part of what the runner came to; none where there is no node here, and the test ends.
fn seen(part: &str) -> Option<&'static Value> {
    ran().map(|all| &all[part])
}

fn run_in_node() -> Option<Value> {
    let Some(node) = ["node", "/opt/homebrew/bin/node", "/usr/local/bin/node"]
        .into_iter()
        .find(|bin| std::process::Command::new(bin).arg("-v").output().is_ok_and(|done| done.status.success()))
    else {
        eprintln!("SKIPPED: no node here to run the plugin of OpenCode with");
        return None;
    };
    let dir = crate::testkit::scratch::fresh("opencode-plugin");
    // Both files are modules whatever the version of node and the folder they are in: `.mjs`.
    let plugin = dir.join("cursio.mjs");
    std::fs::write(&plugin, Which::OpenCode.source()).unwrap();
    let runner = dir.join("run.mjs");
    std::fs::write(&runner, RUNNER).unwrap();
    let done = std::process::Command::new(node).arg(&runner).arg(&plugin).output().unwrap();
    assert!(done.status.success(), "the runner failed: {}", String::from_utf8_lossy(&done.stderr));
    let said = String::from_utf8_lossy(&done.stdout);
    Some(serde_json::from_str(said.trim()).unwrap_or_else(|error| panic!("the runner did not end on a line of JSON ({error}): {said}")))
}

#[test]
fn the_file_carries_both_of_the_plugins_opencode_reads_and_one_named_copy_for_the_oldest() {
    // OpenCode 1.4 and later read a default export with an `id` and a `server`; OpenCode 2 reads a default export with an `id` and a `setup`;
    // an OpenCode older than 1.4 reads every export as a plugin function. So the file has ONE default object that carries both `server` and
    // `setup`, and one named function for the oldest — never a second shape that a 1 line would take for a plugin of its own.
    let exports: Vec<&str> = Which::OpenCode.source().lines().filter(|line| line.starts_with("export ")).collect();
    assert_eq!(exports.len(), 2, "{exports:?}");
    assert!(exports[0].contains("CursioPlugin = server"), "{}", exports[0]);
    assert!(exports[1].contains("default { id: \"cursio\", server, setup }"), "{}", exports[1]);
    let Some(seen) = ran() else { return };
    assert_eq!(seen["exports"], json!(["CursioPlugin", "default"]));
    assert_eq!(seen["defaultKind"], "object");
    // OpenCode 2's own decode of the default (Effect's `Schema.Struct` over `{id, effect|setup}`), run by the runner: it is read there.
    assert_eq!(seen["twoLine"]["ok"], true, "{}", seen["twoLine"]);
    assert_eq!(seen["twoLine"]["id"], "cursio");
    // OpenCode 1.19.5's `readV1Plugin` takes the default object and calls its `server`: the hooks are the 1 line's.
    assert_eq!(seen["oneLine"]["hooks"], json!(["chat.message", "event", "tool.execute.after", "tool.execute.before"]));
    // An OpenCode older than 1.4 reads every export as a function: the named one runs, and the default object is not a function, so it is
    // the one export such a line cannot use. It is counted here so that the cost is known: one failed plugin notice, and nothing else.
    assert_eq!(seen["oldest"]["ran"], json!(["CursioPlugin"]));
}

#[test]
fn outside_a_pane_of_cursio_it_has_no_hooks_and_says_nothing() {
    let Some(outside) = seen("outside") else { return };
    assert_eq!(outside["hooks"], json!([]));
    assert_eq!(outside["said"], json!([]));
}

#[test]
fn a_turn_is_told_from_the_prompt_to_the_stop() {
    let Some(turn) = seen("turn") else { return };
    // The hooks that it gives to OpenCode: the ones that the file asks for, and no more.
    let mut hooks: Vec<&str> = turn["hooks"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    hooks.sort_unstable();
    assert_eq!(hooks, ["chat.message", "event", "tool.execute.after", "tool.execute.before"]);
    // The prompt is said flat, on one line.
    assert_eq!(turn["prompt"], json!([report("prompt_submit", "s1", json!({"query": "fix the bug please"}))]));
    // What the agent put into the prompt itself, and a prompt with nothing in it, are no prompt of the user's.
    assert_eq!(turn["synthetic"], json!([]));
    assert_eq!(turn["empty"], json!([]));
    assert_eq!(turn["tool"], json!([report("tool_complete", "s1", json!({"tool_name": "bash"}))]));
    // A tool that is about to run says nothing; OpenCode's own tool for asking the user something is a question at once.
    assert_eq!(turn["before_a_tool"], json!([]));
    assert_eq!(turn["before_the_question_tool"], json!([report("question_asked", "s1", json!({"tool_name": "question"}))]));
    // An event of no interest to Cursio says nothing.
    assert_eq!(turn["other_event"], json!([]));
    // The stop has what the user asked and what the agent answered last: the text of its answer, and none of what its tools said.
    assert_eq!(turn["idle"], json!([report("stop", "s1", json!({"query": "fix the bug please", "response": "Fixed it."}))]));
}

// The briefing (his A1147b, part two): omp and pi take it on a flag of the start line and pi from an extension, and the card of OpenCode says that neither is known for it (`FlagWay::Unknown`,
// `ExtensionWay::Unknown`: no saved page of OpenCode shows a flag or a hook that adds words to the system prompt of a session). Nothing is invented in their place, and this holds it: the plugin
// asks `cursio` for no words (it imports no way to start a program), gives no hook that the news does not need, and changes nothing that OpenCode hands a hook to be changed.
#[test]
fn the_card_says_that_no_channel_for_the_briefing_is_known_and_the_plugin_adds_no_words_of_its_own() {
    use crate::vendors::delivery::{ExtensionWay, FlagWay};
    let delivery = crate::vendors::VendorId::OpenCode.spec().delivery;
    assert!(matches!(delivery.flag, FlagWay::Unknown(_)), "{delivery:?}");
    assert!(matches!(delivery.extension, ExtensionWay::Unknown(_)), "{delivery:?}");
    let source = Which::OpenCode.source();
    let imports: Vec<&str> = source.lines().filter(|line| line.starts_with("import ")).collect();
    // MENDED to the new fact: the two imports named `writeFileSync` and `basename` alone; the plugin now asks whether the program of its pane is still there (`existsSync`, `isAbsolute`)
    // and starts none, which is what this holds.
    assert_eq!(
        imports,
        ["import { existsSync, writeFileSync } from \"node:fs\";", "import { basename, isAbsolute } from \"node:path\";"],
        "the plugin starts no program, so it can ask `cursio` for nothing"
    );
    assert!(!source.contains("\"hint\"") && !source.contains("--start"), "the plugin asks for the words that no page shows it a place for");
    let Some(untouched) = seen("untouched") else { return };
    assert_eq!(untouched["hooks"], json!(["chat.message", "event", "tool.execute.after", "tool.execute.before"]));
    assert_eq!(untouched["before"], untouched["after"], "a hook of the plugin changed what OpenCode handed it");
}

#[test]
fn what_the_agent_asks_of_the_user_is_told_under_the_names_of_the_events_of_both_versions() {
    let Some(asks) = seen("asks") else { return };
    let wants = |summary: &str, tool: &str| json!([report("permission_request", "s1", json!({"summary": summary, "tool_name": tool}))]);
    assert_eq!(asks["asked"], wants("Wants to run bash: git push", "bash"));
    assert_eq!(asks["updated"], wants("Wants to run edit: src/a.rs", "edit"));
    // A list of patterns says the first of them.
    assert_eq!(asks["patterns"], wants("Wants to run read: src/*", "read"));
    assert_eq!(asks["bare"], wants("Wants to run a tool", "a tool"));
    let replied = json!([report("permission_replied", "s1", json!({}))]);
    assert_eq!(asks["allowed"], replied);
    // A permission that is refused is not told.
    assert_eq!(asks["rejected"], json!([]));
    assert_eq!(asks["question"], json!([report("question_asked", "s1", json!({"tool_name": "question"}))]));
    assert_eq!(asks["answered"], replied);
    assert_eq!(asks["dismissed"], replied);
}

#[test]
fn a_failure_is_told_once_and_the_escape_key_is_no_failure() {
    let Some(said) = seen("failure") else { return };
    let error = json!({"response": "rate limit reached", "error_type": "error"});
    assert_eq!(said["failed"], json!([report("stop_failure", "s1", error)]));
    // The idle that follows a failure is no stop; the next one is.
    assert_eq!(said["idle_after_failure"], json!([]));
    let stop = |query: &str| json!([report("stop", "s1", json!({"query": query, "response": "Done."}))]);
    assert_eq!(said["idle_again"], stop("go"));
    // The user's own Escape is an error to OpenCode: neither a failure nor a reason for the next idle to say nothing.
    assert_eq!(said["escape"], json!([]));
    assert_eq!(said["idle_after_escape"], stop("go"));
    // A new prompt takes a failure that nothing idled after out of the way.
    assert_eq!(said["idle_after_a_new_prompt"], stop("again"));
    // An error that names no session is told all the same.
    assert_eq!(said["error_of_no_session"], json!([report("stop_failure", "", json!({"response": "", "error_type": "error"}))]));
}

#[test]
fn a_host_that_does_not_say_what_the_agent_answered_does_not_keep_a_turn_from_being_done() {
    let Some(seen) = ran() else { return };
    let stop = json!([report("stop", "s9", json!({"query": "", "response": ""}))]);
    // A client that has no messages for the session.
    assert_eq!(seen["no_answer"], stop);
    // And one that never answers: the stop comes after the plugin's own wait for the answer, which is more than a second and not forever.
    assert_eq!(seen["slow"]["said"], stop);
    assert!(seen["slow"]["waited_ms"].as_u64().is_some_and(|ms| ms >= 1000), "{}", seen["slow"]);
}

#[test]
fn a_subagent_is_told_by_its_own_session_and_never_as_the_agent() {
    let Some(said) = seen("subagents") else { return };
    assert_eq!(said["created"], json!([report("subagent_start", "c1", json!({"name": "explore", "query": "look at the parser"}))]));
    // Once, and a session that has no parent is the user's own and a start of nothing.
    assert_eq!(said["created_again"], json!([]));
    assert_eq!(said["created_with_no_parent"], json!([]));
    assert_eq!(said["step"], json!([report("subagent_step", "c1", json!({"tool_name": "grep"}))]));
    assert_eq!(said["idle"], json!([report("subagent_stop", "c1", json!({"response": "Found three callers."}))]));
    // One that is first heard of in a tool is found by asking the client whose session it is, and is told as begun before its step.
    assert_eq!(
        said["found_by_a_tool"],
        json!([
            report("subagent_start", "c2", json!({"name": "general", "query": "read the tests"})),
            report("subagent_step", "c2", json!({"tool_name": "read"})),
        ])
    );
    // Stopped by the user, or failed: it is done, and says in a few words why.
    assert_eq!(said["stopped"], json!([report("subagent_stop", "c2", json!({"response": "Stopped"}))]));
    assert_eq!(said["untitled_kind"], json!([report("subagent_start", "c3", json!({"name": "subagent", "query": "no kind of its own"}))]));
    assert_eq!(said["failed"], json!([report("subagent_stop", "c3", json!({"response": "the model is gone"}))]));
    // A prompt in a session that the client does not know is the user's own.
    assert_eq!(said["prompt_of_a_session_that_is_unknown"], json!([report("prompt_submit", "c4", json!({"query": "count the files"}))]));
}

#[test]
fn a_session_that_the_client_cannot_place_is_taken_for_the_users_own() {
    let Some(said) = seen("unknown_session") else { return };
    assert_eq!(said, &json!([report("tool_complete", "lost", json!({"tool_name": "bash"}))]));
}

#[test]
fn it_speaks_through_standard_output_on_windows_and_to_the_terminal_device_on_the_others() {
    let Some(ways) = seen("ways") else { return };
    let told = json!([report("tool_complete", "s1", json!({"tool_name": "bash"}))]);
    // Windows has no /dev/tty: the pseudo-console of a pane reads what goes out through standard output.
    assert_eq!(ways["windows"], json!({"stdout": told, "tty": []}));
    assert_eq!(ways["elsewhere"], json!({"stdout": [], "tty": told}));
}

#[test]
fn the_runner_leaves_nothing_said_that_no_scenario_took() {
    let Some(left) = seen("left_over") else { return };
    assert_eq!(left, &json!({"stdout": [], "tty": []}));
}

#[test]
fn the_file_that_is_installed_is_the_source_whole_and_its_first_line_is_the_mark() {
    let first = Which::OpenCode.source().lines().next().unwrap_or_default();
    // The number after the mark is never read, only that the mark is there: so only its form is said, and not the number. It is 4 now (3 was the shape of two
    // defaults; 4 is the same with nothing said where the program of the pane is gone): a file of the shape before this one (a bare function, mark 2) is replaced
    // by `cursio hooks install opencode` like any other older Cursio's.
    let number = first.strip_prefix("// cursio-extension: ").unwrap_or_else(|| panic!("the first line is not the mark: {first}"));
    assert_eq!(number, "4", "{first}");
    let dir = crate::testkit::scratch::fresh("opencode-plugin-installed");
    let hooks = VendorId::OpenCode.spec().hooks.unwrap();
    let (lines, problem) = hooks.install_or_remove_in(&dir, "install", false, true);
    assert_eq!(problem, None, "{lines:?}");
    let path = Which::OpenCode.file_in(&dir);
    assert_eq!(path, dir.join("plugins").join("cursio.js"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), Which::OpenCode.source());
    assert_eq!(hooks.is_installed_in(&dir).0, Hooked::Yes);
}

#[test]
fn a_file_left_by_the_cursio_that_wrote_the_old_shape_is_replaced_as_an_older_one() {
    // A person who ran `cursio hooks install opencode` before this file was written has a bare function with mark 2 in the folder. The mark is
    // what says whose the file is, and `status` says what it is: an older Cursio's. Installing replaces it, so no one is left on a function
    // that OpenCode 2 does not read.
    let dir = crate::testkit::scratch::fresh("opencode-plugin-mark-two");
    let hooks = VendorId::OpenCode.spec().hooks.unwrap();
    let path = Which::OpenCode.file_in(&dir);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "// cursio-extension: 2\nexport const CursioPlugin = async () => ({});\n").unwrap();
    assert_eq!(hooks.is_installed_in(&dir).0, Hooked::Old);
    let (lines, problem) = hooks.install_or_remove_in(&dir, "status", false, true);
    assert_eq!(problem, None, "{lines:?}");
    assert!(lines[0].starts_with("an older Cursio's extension is in "), "{lines:?}");
    let (lines, problem) = hooks.install_or_remove_in(&dir, "install", false, true);
    assert_eq!(problem, None, "{lines:?}");
    assert!(lines[0].starts_with("replaced an older Cursio's extension in "), "{lines:?}");
    // What stands now is the file with both shapes in it, not the bare function.
    let installed = std::fs::read_to_string(&path).unwrap();
    assert!(installed.contains("export default { id: \"cursio\", server, setup }"), "{installed}");
    assert_eq!(hooks.is_installed_in(&dir).0, Hooked::Yes);
}

#[test]
fn an_older_mark_is_an_older_extension_that_install_replaces_and_status_says_so() {
    let dir = crate::testkit::scratch::fresh("opencode-plugin-older");
    let hooks = VendorId::OpenCode.spec().hooks.unwrap();
    let path = Which::OpenCode.file_in(&dir);
    // Nothing there yet.
    std::fs::create_dir_all(&dir).unwrap();
    let (lines, problem) = hooks.install_or_remove_in(&dir, "status", false, true);
    assert_eq!((problem, lines.len()), (None, 1), "{lines:?}");
    assert!(lines[0].starts_with("no extension in "), "{lines:?}");
    assert_eq!(hooks.is_installed_in(&dir).0, Hooked::No);
    // The mark with another text after it, as an older Cursio left it.
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "// cursio-extension: 0\nexport const CursioPlugin = async () => ({});\n").unwrap();
    assert_eq!(hooks.is_installed_in(&dir).0, Hooked::Old);
    let (lines, problem) = hooks.install_or_remove_in(&dir, "status", false, true);
    assert_eq!((problem, lines.len()), (None, 1), "{lines:?}");
    assert!(lines[0].starts_with("an older Cursio's extension is in ") && lines[0].ends_with("`cursio hooks install opencode` brings it up to date"), "{lines:?}");
    // The install replaces it, and says so.
    let (lines, problem) = hooks.install_or_remove_in(&dir, "install", false, true);
    assert_eq!(problem, None, "{lines:?}");
    assert!(lines[0].starts_with("replaced an older Cursio's extension in "), "{lines:?}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), Which::OpenCode.source());
    assert_eq!(hooks.is_installed_in(&dir).0, Hooked::Yes);
    // What stands is said as it is, and a second install says that the file is there.
    let (lines, _) = hooks.install_or_remove_in(&dir, "status", false, true);
    assert!(lines[0].starts_with("installed in "), "{lines:?}");
    let (lines, _) = hooks.install_or_remove_in(&dir, "install", false, true);
    assert!(lines[0].ends_with("already has Cursio's extension"), "{lines:?}");
}

#[test]
fn the_form_of_plugin_that_an_opencode_reads_is_told_by_the_major_number_of_its_version() {
    // The 1 line of versions reads a function (and, from 1.4, a default object with a `server`), and the file is the second as well as the
    // first; from 2.0.0 on the line reads a default object with an `id` and a `setup`, which the file carries too.
    for version in ["0.15.31", "1.2.20", "1.19.5", "1.99.99-beta.1"] {
        assert_eq!(plugin_form_of(Some(version)), PluginForm::Function, "{version}");
    }
    for version in ["2.0.0", "2.2.7", "v2.2.7", "2.0.0-dev.3+abc", "10.0.0"] {
        assert_eq!(plugin_form_of(Some(version)), PluginForm::Object, "{version}");
    }
    // What is not read as a version is taken for the 1 line, which is what the file has always been put in for: a person whose OpenCode cannot
    // be asked is told nothing that is not known of it.
    for not_one in [None, Some(""), Some("latest"), Some("opencode"), Some("2.x"), Some("two"), Some("99999999999999999999.0.0")] {
        assert_eq!(plugin_form_of(not_one), PluginForm::Function, "{not_one:?}");
    }
}

#[test]
fn the_line_of_an_opencode_is_told_by_one_function_and_the_form_of_plugin_is_read_from_it() {
    // The 2 line begins at 2.0.0, in every spelling that a program says its version in; the 1 line is all that is under it.
    for version in ["2.0.0", "2.4.4", "v2.4.4", "2.0.0-dev.3+abc", "10.0.0"] {
        assert_eq!(Line::of(Some(version)), Line::Two, "{version}");
        assert!(Line::of(Some(version)).is_two(), "{version}");
    }
    for version in ["0.15.31", "1.2.20", "1.19.6", "1.99.99-beta.1"] {
        assert_eq!(Line::of(Some(version)), Line::One, "{version}");
        assert!(!Line::of(Some(version)).is_two(), "{version}");
    }
    // What does not read as a version is the 1 line: nothing is said of an OpenCode that was not seen to be of the 2 line.
    for not_read in [None, Some(""), Some("latest"), Some("opencode"), Some("2.x"), Some("two"), Some("99999999999999999999.0.0"), Some("opencode build 9")] {
        assert_eq!(Line::of(not_read), Line::One, "{not_read:?}");
    }
    // What a real program prints for `--version` is a whole line with its name in front of the number: OpenCode 2.4.4 and 2.4.5 print `opencode v2.4.5`, as a pane of 2026-12-05 showed.
    // It is what the window keeps for the program and asks the line of (`Line::here`), and while it was taken for no version at all a start of the 2 line was given `--model`, which its
    // screen refuses ("did not open in Terminal").
    for line in ["opencode v2.4.5", "opencode v2.4.4", "opencode 2.0.0", "OpenCode 2.4.5 (abc123)", "v2.4.5\n"] {
        assert_eq!(Line::of(Some(line)), Line::Two, "{line:?}");
    }
    for line in ["opencode v1.19.6", "opencode 1.2.20", "1.19.6"] {
        assert_eq!(Line::of(Some(line)), Line::One, "{line:?}");
    }
    // The form of plugin is a reading of the line and of nothing else, so the two never disagree.
    for version in [None, Some("1.19.6"), Some("2.4.4"), Some("v2.0.0"), Some("latest")] {
        let two = Line::of(version).is_two();
        assert_eq!(plugin_form_of(version) == PluginForm::Object, two, "{version:?}");
    }
}

#[test]
fn the_note_is_put_after_what_was_said_for_an_opencode_of_the_2_line_and_for_no_other() {
    let said = || (vec!["put Cursio's extension in ~/plugins/cursio.js (a new file)".to_string()], None::<String>);
    let (lines, problem) = with_the_two_line_note(said(), Some("2.2.7"));
    assert_eq!(problem, None);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0], said().0[0]);
    // The note says which OpenCode it is about, that the plugin is put in as a folder there (mended to this fact: it used to say that the one file is read
    // there too, before the 2 line had a folder of its own), and what that line does not tell. It never says that the plugin is not read: it is, and a person
    // told otherwise would go looking for a fault that is not there.
    for words in ["OpenCode 2.2.7", "is of the 2 line", "put in as a folder", "does not hear the words of the prompt"] {
        assert!(lines[1].contains(words), "{words}: {}", lines[1]);
    }
    assert!(!lines[1].contains("stays dark") && !lines[1].contains("not heard"), "{}", lines[1]);
    // One of the 1 line, one that could not be asked and one that said nothing of itself are told nothing.
    for version in [Some("1.19.5"), Some("1.2.20"), None, Some("latest")] {
        assert_eq!(with_the_two_line_note(said(), version), said(), "{version:?}");
    }
}

#[test]
fn a_version_that_the_program_does_not_say_in_time_is_asked_once_more_and_no_more() {
    // A loaded computer: the first ask gives up, the second is answered.
    let mut asked = 0;
    let version = asked_up_to_twice(|| {
        asked += 1;
        (asked == 2).then(|| "2.4.4".to_string())
    });
    assert_eq!((version, asked), (Some("2.4.4".to_string()), 2));
    // One that answers at once is asked once; one that never does is asked twice, and is then none.
    let mut asked = 0;
    let version = asked_up_to_twice(|| {
        asked += 1;
        Some("2.4.4".to_string())
    });
    assert_eq!((version, asked), (Some("2.4.4".to_string()), 1));
    let mut asked = 0;
    let version = asked_up_to_twice(|| {
        asked += 1;
        None
    });
    assert_eq!((version, asked), (None, 2));
}

#[test]
fn a_version_that_could_not_be_read_is_told_where_the_program_is_here_and_for_no_other_case() {
    let said = || (vec!["put Cursio's extension in ~/plugins/cursio.js (a new file)".to_string()], None::<String>);
    // Here and not read: the note follows what was said, and says which form it is, which one the 2 line reads, and what to do.
    let (lines, problem) = with_the_unread_note(said(), None, true);
    assert_eq!(problem, None);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0], said().0[0]);
    for words in ["could not be read", "the one file that OpenCode 1 reads", "the folder that OpenCode 2 reads", "`cursio hooks install opencode` again"] {
        assert!(lines[1].contains(words), "{words}: {}", lines[1]);
    }
    // A version that was read, of either line, and a program that is not here are told nothing of it; and what went wrong is kept as it was.
    for (version, here) in [(Some("2.4.4"), true), (Some("1.19.5"), true), (None, false), (Some("2.4.4"), false)] {
        assert_eq!(with_the_unread_note(said(), version, here), said(), "{version:?} {here}");
    }
    let wrong = (Vec::new(), Some("~/plugins/cursio.js is somebody else's file, not Cursio's".to_string()));
    assert_eq!(with_the_unread_note(wrong.clone(), None, true).1, wrong.1);
}

#[test]
fn only_the_commands_that_put_the_file_in_or_say_how_it_stands_are_told_with_the_form() {
    let fine = (vec!["installed in ~/plugins/cursio.js".to_string()], None::<String>);
    let wrong = (Vec::new(), Some("~/plugins/cursio.js is somebody else's file, not Cursio's".to_string()));
    assert!(tells_the_form("install", &fine) && tells_the_form("status", &fine));
    // Taking the file out has nothing to do with its form, and a command that went wrong has words of its own.
    assert!(!tells_the_form("uninstall", &fine));
    assert!(!tells_the_form("install", &wrong) && !tells_the_form("status", &wrong));
}

#[test]
fn no_program_is_started_for_the_version_when_a_test_runs() {
    assert_eq!(opencode_version_asked(), None);
}

#[test]
fn opencode_2_tells_the_same_news_under_the_names_and_events_of_its_own_context() {
    let Some(seen) = seen("twoLineRun") else { return };
    // The hooks that OpenCode 2 has, and no other: a prompt, and the two halves of a tool call.
    assert_eq!(seen["hooks"], json!(["execute.after", "execute.before", "prompt"]));
    // The events it is told of: a turn ends with `session.execution.succeeded` on that line, not with OpenCode 1's `session.idle`.
    assert_eq!(
        seen["events"],
        json!([
            "session.created",
            "session.text.ended",
            "session.execution.succeeded",
            "session.execution.failed",
            "session.execution.interrupted",
            "permission.asked",
            "permission.replied"
        ])
    );
    // What came to the terminal, in the same words as the 1 line's: a subagent's start, a permission, the prompt, the tool call of the agent and
    // of its subagent, the turn's stop with what the agent answered last, a failed turn told as a failure, and the subagent's end.
    assert_eq!(
        seen["said"],
        json!([
            report("subagent_start", "c1", json!({"name": "explore", "query": "look at the parser"})),
            report("permission_request", "s1", json!({"summary": "Wants to run bash: git push", "tool_name": "bash"})),
            report("permission_replied", "s1", json!({})),
            report("prompt_submit", "s1", json!({"query": "fix the bug please"})),
            report("question_asked", "s1", json!({"tool_name": "question"})),
            report("tool_complete", "s1", json!({"tool_name": "bash"})),
            report("subagent_step", "c1", json!({"tool_name": "grep"})),
            report("stop", "s1", json!({"query": "fix the bug please", "response": "Fixed it."})),
            report("stop_failure", "s1", json!({"response": "rate limit reached", "error_type": "error"})),
            report("subagent_stop", "c1", json!({"response": "Found three callers."})),
        ])
    );
    // Its registrations are given back, so that they go when the plugin does.
    assert_eq!(seen["cleanup"], "function");
}

#[test]
fn the_oldest_opencode_reads_the_named_copy_and_pays_one_error_for_the_default() {
    // OpenCode before 1.4 takes every export for a plugin function. The named copy runs; the default object is the one export it cannot use, and
    // what that costs is one notice for the file, which the test pins so that the price is known and does not grow.
    let Some(seen) = seen("oldest") else { return };
    assert_eq!(seen["ran"], json!(["CursioPlugin"]));
    assert_eq!(seen["threw"], "Plugin export is not a function");
}

/// The runner, run by node with the path of the plugin as its one argument; it ends on one line of JSON that holds what each scenario saw.
const RUNNER: &str = r#"import fs from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { pathToFileURL } from "node:url";

// What the plugin says goes to one of two places by the system it runs on: standard output on Windows, which has no /dev/tty, and /dev/tty on
// the others. Both are taken here, and the platform is said to be what each scenario needs, so that nothing reaches the terminal of whoever runs this.
const PREFIX = "\x1b]777;notify;warp://cli-agent;";
const platform = (name) => Object.defineProperty(process, "platform", { value: name });
platform("win32");

const heard = [];
const toTty = [];
const realWrite = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk) => {
  heard.push(String(chunk));
  return true;
};
const realWriteFile = fs.writeFileSync;
fs.writeFileSync = (path, data, ...rest) => {
  if (path !== "/dev/tty") return realWriteFile(path, data, ...rest);
  toTty.push(String(data));
};
// The plugin takes `writeFileSync` by name from the module, which is told of the change here, before the plugin is loaded.
syncBuiltinESMExports();

// What was said since the last time, each as the report it carries; a chunk that is not framed as an escape sequence of Warp's is kept whole.
const reportOf = (chunk) => (chunk.startsWith(PREFIX) && chunk.endsWith("\x07") ? JSON.parse(chunk.slice(PREFIX.length, -1)) : { unframed: chunk });
const taken = () => heard.splice(0).map(reportOf);
const takenFromTty = () => toTty.splice(0).map(reportOf);

const loaded = await import(pathToFileURL(process.argv[2]).href);
// What OpenCode 1.4 and later call: the default object's `server`. The named copy is the same function.
const plugin = loaded.default.server;

// A host as OpenCode gives it: a directory and a client whose session.get and session.messages answer from what the scenario says.
const host = (sessions = {}, answers = {}) => ({
  directory: "/work/proj",
  client: {
    session: {
      get: async ({ path }) => {
        if (!(path.id in sessions)) throw new Error("no session " + path.id);
        return { data: sessions[path.id] };
      },
      messages: async ({ path }) => ({ data: answers[path.id] ?? [] }),
    },
  },
});
// What OpenCode 2 hands `setup`: no client at all, only the location and the domains.
const host2x = () => ({
  location: { directory: "/work/proj" },
  session: { hook: async () => ({ dispose: async () => {} }) },
  tool: { hook: async () => ({ dispose: async () => {} }) },
  event: { subscribe: () => (async function* () {})() },
});
const inside = (...args) => {
  process.env.WARP_CLI_AGENT_PROTOCOL_VERSION = "1";
  return plugin(host(...args));
};
const event = (hooks, type, properties) => hooks.event({ event: { type, properties } });
const text = (words, more = {}) => ({ type: "text", text: words, ...more });

const out = { exports: Object.keys(loaded).sort(), defaultKind: typeof loaded.default };

// Outside a pane of Cursio the plugin has no hooks and says nothing.
delete process.env.WARP_CLI_AGENT_PROTOCOL_VERSION;
{
  const hooks = await plugin(host());
  out.outside = { hooks: Object.keys(hooks), said: taken() };
  const cleanup = await loaded.default.setup(host2x());
  out.outsideTwo = { cleanup: typeof cleanup, said: taken() };
}

// What OpenCode 2 does with the file. Its loader decodes the module with `Schema.Struct({ default: Union([{id, effect: fn}, {id, setup:
// fn}]) })` (packages/core/src/plugin/module.ts:80-97), and Effect's struct decode reads the named fields of an object and refuses anything
// else. The check below is that decode, spelled out: it was run against the real schema (effect 4.1.0, the version OpenCode 2.2.7 pins) and
// the two agree on every shape the file can have.
{
  const isRecord = (value) => typeof value === "object" && value !== null && !Array.isArray(value);
  const decode = (mod) => {
    const value = mod.default;
    if (!isRecord(value)) return { ok: false, why: "the default is not an object" };
    if (typeof value.id !== "string") return { ok: false, why: "no id" };
    const effect = typeof value.effect === "function";
    const setup = typeof value.setup === "function";
    if (!effect && !setup) return { ok: false, why: "no effect and no setup" };
    return { ok: true, id: value.id, kind: effect ? "effect" : "setup" };
  };
  out.twoLine = decode(loaded);
}

// What OpenCode 1.18 to 1.19.5 does with the file: `readV1Plugin` (packages/opencode/src/plugin/shared.ts:272-305) takes a default object that
// has `id` or `server`, and `applyPlugin` (src/plugin/index.ts:115-123) calls its `server` with the 1 line's host. That path is the one a person
// on the 1 line takes, so it is the one the runner says here.
{
  const isRecord = (value) => typeof value === "object" && value !== null && !Array.isArray(value);
  const value = loaded.default;
  const taken1 = isRecord(value) && ("id" in value || "server" in value || "tui" in value);
  const invalid = taken1 && "server" in value && typeof value.server !== "function";
  if (taken1 && !invalid) {
    process.env.WARP_CLI_AGENT_PROTOCOL_VERSION = "1";
    const hooks = await value.server(host());
    out.oneLine = { path: "default", hooks: Object.keys(hooks).sort() };
    delete process.env.WARP_CLI_AGENT_PROTOCOL_VERSION;
  } else {
    out.oneLine = { path: "legacy", hooks: [] };
  }
}

// One turn of the user's own session, from the prompt to the stop.
{
  const answers = {
    s1: [
      { info: { role: "user" }, parts: [text("fix the bug")] },
      { info: { role: "assistant" }, parts: [text("Fixed "), { type: "tool", text: "not said" }, text("it.")] },
    ],
  };
  const hooks = await inside({}, answers);
  const said = { hooks: Object.keys(hooks) };
  await hooks["chat.message"]({ sessionID: "s1" }, { parts: [text("fix  the bug\nplease")] });
  said.prompt = taken();
  await hooks["chat.message"]({ sessionID: "s1" }, { parts: [text("added by the agent", { synthetic: true })] });
  said.synthetic = taken();
  await hooks["chat.message"]({ sessionID: "s1" }, { parts: [] });
  said.empty = taken();
  await hooks["tool.execute.after"]({ tool: "bash", sessionID: "s1" });
  said.tool = taken();
  await hooks["tool.execute.before"]({ tool: "bash", sessionID: "s1" });
  said.before_a_tool = taken();
  await hooks["tool.execute.before"]({ tool: "question", sessionID: "s1" });
  said.before_the_question_tool = taken();
  await event(hooks, "message.updated", { sessionID: "s1" });
  said.other_event = taken();
  await event(hooks, "session.idle", { sessionID: "s1" });
  said.idle = taken();
  out.turn = said;
}

// What it does to the objects that OpenCode hands a hook to be changed: nothing. Its saved pages show no hook that takes words for the system
// prompt of a session, so the plugin carries none, and it puts nothing into the user's own message or into the arguments of a tool either.
{
  const hooks = await inside({}, {});
  const message = { parts: [text("fix the bug")] };
  const tool = { args: { command: "git status" } };
  const system = { system: ["You are opencode."] };
  const before = JSON.stringify([message, tool, system]);
  await hooks["chat.message"]({ sessionID: "s1" }, message);
  await hooks["tool.execute.before"]({ tool: "bash", sessionID: "s1" }, tool);
  await hooks["tool.execute.after"]({ tool: "bash", sessionID: "s1" }, system);
  await event(hooks, "session.idle", { sessionID: "s1" });
  taken();
  out.untouched = { hooks: Object.keys(hooks).sort(), before, after: JSON.stringify([message, tool, system]) };
}

// What the agent asks of the user, under the names of the events of each version.
{
  const hooks = await inside();
  const said = {};
  await event(hooks, "permission.asked", { sessionID: "s1", permission: "bash", metadata: { command: "git push" } });
  said.asked = taken();
  await event(hooks, "permission.updated", { sessionID: "s1", type: "edit", metadata: { filePath: "src/a.rs" } });
  said.updated = taken();
  await event(hooks, "permission.asked", { sessionID: "s1", permission: "read", patterns: ["src/*", "docs/*"] });
  said.patterns = taken();
  await event(hooks, "permission.asked", { sessionID: "s1" });
  said.bare = taken();
  await event(hooks, "permission.replied", { sessionID: "s1", response: "once" });
  said.allowed = taken();
  await event(hooks, "permission.replied", { sessionID: "s1", reply: "reject" });
  said.rejected = taken();
  await event(hooks, "question.asked", { sessionID: "s1" });
  said.question = taken();
  await event(hooks, "question.replied", { sessionID: "s1" });
  said.answered = taken();
  await event(hooks, "question.rejected", { sessionID: "s1" });
  said.dismissed = taken();
  out.asks = said;
}

// A turn that fails is told once; the idle after it is no stop, and the user's own Escape is no failure.
{
  const answers = { s1: [{ info: { role: "assistant" }, parts: [text("Done.")] }] };
  const hooks = await inside({}, answers);
  const said = {};
  await hooks["chat.message"]({ sessionID: "s1" }, { parts: [text("go")] });
  taken();
  await event(hooks, "session.error", { sessionID: "s1", error: { name: "APIError", data: { message: "rate limit reached" } } });
  said.failed = taken();
  await event(hooks, "session.idle", { sessionID: "s1" });
  said.idle_after_failure = taken();
  await event(hooks, "session.idle", { sessionID: "s1" });
  said.idle_again = taken();
  await event(hooks, "session.error", { sessionID: "s1", error: { name: "MessageAbortedError" } });
  said.escape = taken();
  await event(hooks, "session.idle", { sessionID: "s1" });
  said.idle_after_escape = taken();
  await event(hooks, "session.error", { sessionID: "s1", error: { name: "APIError", message: "x" } });
  taken();
  await hooks["chat.message"]({ sessionID: "s1" }, { parts: [text("again")] });
  taken();
  await event(hooks, "session.idle", { sessionID: "s1" });
  said.idle_after_a_new_prompt = taken();
  await event(hooks, "session.error", {});
  said.error_of_no_session = taken();
  out.failure = said;
}

// A host that never answers what the agent said last: the turn is done all the same, after the plugin's own wait.
{
  const hooks = await inside();
  await event(hooks, "session.idle", { sessionID: "s9" });
  out.no_answer = taken();
  const slow = await plugin({ directory: "/work/proj", client: { session: { messages: () => new Promise(() => {}) } } });
  const began = Date.now();
  await event(slow, "session.idle", { sessionID: "s9" });
  out.slow = { said: taken(), waited_ms: Date.now() - began };
}

// A subagent is a session with a parent: told by its own session, and never as the agent.
{
  const sessions = {
    c2: { id: "c2", parentID: "s1", title: "read the tests (@general subagent)" },
    s1: { id: "s1", title: "the user's own" },
  };
  const answers = { c1: [{ info: { role: "assistant" }, parts: [text("Found three callers.")] }] };
  const hooks = await inside(sessions, answers);
  const said = {};
  await event(hooks, "session.created", { info: { id: "c1", parentID: "s1", title: "look at the parser (@explore subagent)" } });
  said.created = taken();
  await event(hooks, "session.created", { info: { id: "c1", parentID: "s1", title: "look at the parser (@explore subagent)" } });
  said.created_again = taken();
  await event(hooks, "session.created", { info: { id: "s5", title: "a session of the user's own" } });
  said.created_with_no_parent = taken();
  await hooks["tool.execute.after"]({ tool: "grep", sessionID: "c1" });
  said.step = taken();
  await event(hooks, "session.idle", { sessionID: "c1" });
  said.idle = taken();
  // One that is first heard of in a tool, and found by asking the client.
  await hooks["tool.execute.after"]({ tool: "read", sessionID: "c2" });
  said.found_by_a_tool = taken();
  await event(hooks, "session.error", { sessionID: "c2", error: { name: "MessageAbortedError" } });
  said.stopped = taken();
  await event(hooks, "session.created", { info: { id: "c3", parentID: "s1", title: "no kind of its own" } });
  said.untitled_kind = taken();
  await event(hooks, "session.error", { sessionID: "c3", error: { name: "APIError", data: { message: "the model is gone" } } });
  said.failed = taken();
  // A prompt in a session that the client does not know is the user's own.
  await hooks["chat.message"]({ sessionID: "c4" }, { parts: [text("count the files")] });
  said.prompt_of_a_session_that_is_unknown = taken();
  out.subagents = said;
}

// A client that cannot say whose a session is: it is taken for the user's own.
{
  const hooks = await inside({}, {});
  await hooks["tool.execute.after"]({ tool: "bash", sessionID: "lost" });
  out.unknown_session = taken();
}

// Where it speaks: on Windows through standard output and never to /dev/tty, on the others to /dev/tty and never through standard output.
{
  const hooks = await inside({}, {});
  const said = {};
  platform("win32");
  await hooks["tool.execute.after"]({ tool: "bash", sessionID: "s1" });
  said.windows = { stdout: taken(), tty: takenFromTty() };
  platform("darwin");
  await hooks["tool.execute.after"]({ tool: "bash", sessionID: "s1" });
  said.elsewhere = { stdout: taken(), tty: takenFromTty() };
  platform("win32");
  out.ways = said;
}

// OpenCode 2's half of the file: `setup(context)` with the hooks and the events of that line's context, and the same words to the terminal.
{
  const hooks = [];
  const events = [];
  const callbacks = {};
  const told = async () => {};
  const context = (names) => ({
    hook: async (name, callback) => (names.push(name), (callbacks[name] = callback), { dispose: told }),
  });
  const ctx = {
    location: { directory: "/work/proj" },
    session: context(hooks),
    tool: context(hooks),
    event: {
      subscribe: (options) => {
        events.push(...(options?.types ?? []));
        return (async function* () {
          yield { type: "session.created", data: { sessionID: "c1", parentID: "s1", title: "look at the parser (@explore subagent)" } };
          yield { type: "permission.asked", data: { sessionID: "s1", action: "bash", resources: ["git push"], metadata: {} } };
          yield { type: "permission.replied", data: { sessionID: "s1", reply: "once" } };
          await callbacks["prompt"]?.({ sessionID: "s1", messageID: "m1", prompt: { text: "fix  the bug\nplease" }, delivery: {} });
          await callbacks["prompt"]?.({ sessionID: "s1", messageID: "m2", prompt: { text: "" }, delivery: {} });
          await callbacks["execute.before"]?.({ tool: "question", sessionID: "s1", agent: "build", messageID: "m1", id: "c1", input: {} });
          await callbacks["execute.after"]?.({ tool: "bash", sessionID: "s1", agent: "build", messageID: "m1", id: "c1", input: {}, status: "completed", result: {} });
          await callbacks["execute.after"]?.({ tool: "grep", sessionID: "c1", agent: "explore", messageID: "m1", id: "c2", input: {}, status: "completed", result: {} });
          yield { type: "session.text.ended", data: { sessionID: "s1", assistantMessageID: "m1", ordinal: 0, text: "Fixed " } };
          yield { type: "session.text.ended", data: { sessionID: "s1", assistantMessageID: "m1", ordinal: 1, text: "Fixed it." } };
          yield { type: "session.execution.succeeded", data: { sessionID: "s1" } };
          yield { type: "session.execution.failed", data: { sessionID: "s1", error: { type: "APIError", message: "rate limit reached" } } };
          // The user's own Escape: nothing is told of it.
          yield { type: "session.execution.interrupted", data: { sessionID: "s1", reason: "user" } };
          // A subagent's turn, which is that session's end.
          yield { type: "session.text.ended", data: { sessionID: "c1", assistantMessageID: "m2", ordinal: 0, text: "Found three callers." } };
          yield { type: "session.execution.succeeded", data: { sessionID: "c1" } };
        })();
      },
    },
  };
  process.env.WARP_CLI_AGENT_PROTOCOL_VERSION = "1";
  const cleanup = await loaded.default.setup(ctx);
  // The subscription drains a while after setup returns; the words it says come to the same place as the 1 line's.
  for (let turn = 0; turn < 50 && heard.length === 0; turn++) await new Promise((next) => setTimeout(next, 5));
  await new Promise((next) => setTimeout(next, 60));
  const said = taken();
  if (typeof cleanup === "function") await cleanup();
  out.twoLineRun = { hooks: hooks.sort(), events, said, cleanup: typeof cleanup };
  delete process.env.WARP_CLI_AGENT_PROTOCOL_VERSION;
}

// An OpenCode older than 1.4, which reads every export of a plugin as a plugin function, as it reads them (v1.2.20's loop). The named copy
// is a function and runs; the default object is not one, so that loop throws on it once, and what the throw costs is one plugin error.
{
  const seen = [];
  const threw = await Promise.resolve()
    .then(async () => {
      for (const [, value] of Object.entries(loaded)) {
        if (typeof value !== "function") throw new TypeError("Plugin export is not a function");
        await value(host());
        seen.push("CursioPlugin");
      }
    })
    .catch((error) => error.message);
  out.oldest = { ran: seen, threw };
}

// Nothing was said that no scenario took.
out.left_over = { stdout: taken(), tty: takenFromTty() };

process.stdout.write = realWrite;
console.log(JSON.stringify(out));
"#;

