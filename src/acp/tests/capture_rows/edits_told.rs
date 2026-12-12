//! What the Thread says of a file that an agent wrote or changed, from what the agent really sent (`../captures/`): the lines of the change, live and in a session that is loaded again.
//! The calls that a recording holds say what a row must show; these hold the lines themselves, for the agents whose rows were found to say none.

use super::*;

/// The Thread of a recording, run live.
fn live(name: &str, vendor: VendorId) -> Rig {
    let mut rig = Rig::new(vendor, None);
    rig.run(&steps_of(&read(name)));
    rig
}

/// The Thread of a recording, told again as a session that is loaded.
fn loaded(name: &str, vendor: VendorId) -> Rig {
    let steps = steps_of(&read(name));
    let mut rig = Rig::new(vendor, Some(main_session(&steps)));
    rig.run(&as_history(&steps));
    rig
}

/// What a row says of the change it made: the files it names, the lines it put in and the lines it took out, each in its order.
fn change_of(rig: &Rig, id: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let rows = rows_of(&rig.log);
    let row = row_for(&rows, id).unwrap_or_else(|| panic!("the recording has no row {id}"));
    let (mut files, mut put, mut took) = (Vec::new(), Vec::new(), Vec::new());
    for detail in &row.details {
        match detail {
            chat::Detail::File(path) => files.push(path.clone()),
            chat::Detail::Added(line) => put.push(line.clone()),
            chat::Detail::Removed(line) => took.push(line.clone()),
            _ => {}
        }
    }
    (files, put, took)
}

fn strings(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| line.to_string()).collect()
}

#[test]
fn a_file_that_dsh_wrote_whole_is_told_by_the_text_it_was_handed_and_an_edit_by_its_two_texts() {
    for rig in [live("dsh-0.0.1-edit", VendorId::Dsh), loaded("dsh-0.0.1-edit", VendorId::Dsh)] {
        // The write is `{file_path, content}` and its result is one line of words: the change is what it was handed.
        let (files, put, took) = change_of(&rig, "T1");
        assert_eq!(files, ["/tmp/work/a.txt"]);
        assert_eq!((put, took), (strings(&["one", "two", "three"]), Vec::new()));
        // The edit is `{file_path, old_string, new_string}`: the lines that differ, with the lines that stand beside them.
        let (files, put, took) = change_of(&rig, "T2");
        assert_eq!(files, ["/tmp/work/a.txt"]);
        assert_eq!((put, took), (strings(&["TWO"]), strings(&["two"])));
        // A file that holds a patch is a file like another: its lines are the lines of the file, and the call is not read as the change that the text describes.
        let (files, put, took) = change_of(&rig, "T3");
        assert_eq!(files, ["/tmp/work/a.patch"]);
        assert_eq!(put.first().map(String::as_str), Some("--- a/a.txt"), "{put:?}");
        assert!(took.is_empty(), "{took:?}");
        // A command is no change that the Thread reads: what it changed is for the Changes panel to say.
        let (files, ..) = change_of(&rig, "T4");
        assert!(files.is_empty(), "{files:?}");
    }
}

#[test]
fn the_second_dsh_recording_tells_its_write_and_its_edit_the_same_way() {
    for rig in [live("dsh-0.0.1-edit-d461", VendorId::Dsh), loaded("dsh-0.0.1-edit-d461", VendorId::Dsh)] {
        let (files, put, took) = change_of(&rig, "T1");
        assert_eq!((files, put, took), (strings(&["/tmp/work/notes.txt"]), strings(&["ok"]), Vec::new()));
        let (files, put, took) = change_of(&rig, "T2");
        assert_eq!((files, put, took), (strings(&["/tmp/work/notes.txt"]), strings(&["done"]), strings(&["ok"])));
    }
}

#[test]
fn the_files_that_hermes_wrote_show_the_change_that_it_asked_to_make_though_it_names_them_in_two_ways() {
    // Hermes Agent 1.0.0 asks to make each change in a call of its own (`Approve edit: /tmp/work/big.txt`, T5 and T7) whose diff holds the whole file as it was and as it becomes, and then makes it in a call
    // that names the file by a short path (`write_file: big.txt`, T4, and `patch: big.txt`, T6). The change that was asked about is the one that the call that made it shows.
    let rig = live("hermes-1.0.0-edit", VendorId::Hermes);
    let (files, put, took) = change_of(&rig, "T4");
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(files[0].ends_with("big.txt"), "{files:?}");
    assert_eq!((put, took), (strings(&["CHANGED"]), strings(&["line 17"])), "the write changed the line 17 of a file of 300");
    let (files, put, took) = change_of(&rig, "T6");
    assert!(files.len() == 1 && files[0].ends_with("big.txt"), "{files:?}");
    assert_eq!((put, took), (strings(&["CHANGED"]), strings(&["line 250"])), "the patch changed the line 250, and not again the line that the write had changed");
}

#[test]
fn codex_that_hands_a_patch_to_the_shell_has_its_files_told_as_the_dedicated_tool_tells_them() {
    // Codex 2.13.0 has two ways to change a file. Its own tool sends a call of the kind `edit` whose diff block holds the patch as git wrote it (`codex-2026-12-11-edit` and `-2e74`, read below); asked
    // to make two changes in one call to the shell it sends a call of the kind `execute` whose command holds both patches in here documents (`-45c9`), with nothing else that says which file changed:
    // the row is told by the patches that the command holds, the lines that they put in and take out, where the call was made.
    for rig in [live("codex-2026-12-11-edit-45c9", VendorId::Codex), loaded("codex-2026-12-11-edit-45c9", VendorId::Codex)] {
        let (files, put, took) = change_of(&rig, "T1");
        assert_eq!(files, ["notes.txt", "notes.txt"], "one file for each patch");
        assert_eq!((put, took), (strings(&["ok", "done"]), strings(&["ok"])));
    }
}

#[test]
fn codex_that_moves_or_deletes_a_file_with_its_own_tool_has_the_lines_of_the_change_in_the_call() {
    for rig in [live("codex-2026-12-11-edit", VendorId::Codex), loaded("codex-2026-12-11-edit", VendorId::Codex)] {
        let (files, put, took) = change_of(&rig, "T1");
        assert_eq!((files, put, took), (strings(&["/tmp/work/a.txt"]), strings(&["one", "two", "three"]), Vec::new()), "a file that was added");
        // A file that was moved to another name and changed in the same call is told under its new name, with the line that changed.
        let (files, put, took) = change_of(&rig, "T2");
        assert_eq!((files, put, took), (strings(&["/tmp/work/b.txt"]), strings(&["TWO"]), strings(&["two"])), "a file that was moved and changed");
    }
    for rig in [live("codex-2026-12-11-edit-2e74", VendorId::Codex), loaded("codex-2026-12-11-edit-2e74", VendorId::Codex)] {
        let (files, put, took) = change_of(&rig, "T2");
        assert_eq!((files, put, took), (strings(&["/tmp/work/old.txt"]), Vec::new(), strings(&["alpha", "beta", "gamma"])), "a file that was deleted is told by the lines that were taken out");
    }
}

/// The home of a Hermes Agent that has made no database: where a loaded session of it has nothing to read the text of a write from.
fn hermes_home_without_a_database() -> (std::path::PathBuf, String) {
    let folder = crate::testkit::scratch::fresh("hermes-home-no-database");
    let home = folder.to_string_lossy().to_string();
    (folder, home)
}

#[test]
fn a_session_of_hermes_that_is_loaded_has_no_question_to_take_the_change_from() {
    // What the agent says of the call when its session is told again is words (`✅ write_file completed`): the question that held the change is not told, so the row has the file and no lines, unless the
    // agent's own database keeps the text (the next test): in a home with no database it does not.
    let (_folder, home) = hermes_home_without_a_database();
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[("HERMES_HOME", home.as_str())]);
    let rig = loaded("hermes-1.0.0-edit", VendorId::Hermes);
    for id in ["T4", "T6"] {
        let (_, put, took) = change_of(&rig, id);
        assert!(put.is_empty() && took.is_empty(), "{id}: {put:?} {took:?}");
    }
}

#[test]
fn a_session_of_hermes_that_is_loaded_shows_the_lines_of_a_write_that_its_database_keeps() {
    use crate::sessions::opencode_fixture::{can_run, sqlite};
    if !can_run("a_session_of_hermes_that_is_loaded_shows_the_lines_of_a_write_that_its_database_keeps") {
        return;
    }
    // Hermes Agent keeps the arguments of every call of a session in `state.db` (the model's message lists its calls as `{id, function: {name, arguments}}`), and the recording's session is `S1` and its write `T4`.
    let (folder, home) = hermes_home_without_a_database();
    let calls = serde_json::json!([
        {"id": "T4", "type": "function", "function": {"name": "write_file", "arguments": serde_json::json!({"path": "big.txt", "content": "alpha\nbeta\ngamma"}).to_string()}},
        {"id": "T6", "type": "function", "function": {"name": "patch", "arguments": serde_json::json!({"path": "big.txt", "old_string": "alpha", "new_string": "ALPHA"}).to_string()}},
    ]);
    let sql = format!(
        "create table messages (id integer primary key autoincrement, session_id text not null, role text not null, content text, tool_call_id text, tool_calls text, tool_name text, timestamp real not null);\n\
         insert into messages (session_id, role, content, tool_calls, timestamp) values ('S1', 'assistant', '', '{}', 1.5);\n",
        calls.to_string().replace('\'', "''")
    );
    assert!(sqlite(&folder.join("state.db"), &sql).is_some(), "sqlite3 made the database");
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[("HERMES_HOME", home.as_str())]);
    let rig = loaded("hermes-1.0.0-edit", VendorId::Hermes);
    let (files, put, took) = change_of(&rig, "T4");
    assert_eq!((put, took), (strings(&["alpha", "beta", "gamma"]), Vec::new()), "the write shows the text that the database keeps for it, every line as a line put in ({files:?})");
    assert!(files.len() == 1 && files[0].ends_with("big.txt"), "{files:?}");
    // Mended to the new fact (the patch of a loaded Hermes session, `vendors/hermes_written`): this said that the patch's row stays as the agent told it. The database keeps a patch's arguments (`path`,
    // `old_string`, `new_string`) in the same list as a write's, and the row says the change as the live window did: the line that was taken out and the line that was put in.
    let (files, put, took) = change_of(&rig, "T6");
    assert_eq!((put, took), (strings(&["ALPHA"]), strings(&["alpha"])), "the patch shows the line that came out and the one that went in ({files:?})");
    assert!(files.len() == 1 && files[0].ends_with("big.txt"), "{files:?}");
}
