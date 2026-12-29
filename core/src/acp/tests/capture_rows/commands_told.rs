//! What the Thread says of a command that an agent ran, from what the agent really sent (`../captures/`): the lines it printed and the code it ended with, live and in a session that is loaded again.
//! An agent may write words of its own round the output for its model; they are not what the command printed.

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

/// What a row says of a command: the lines it printed, each as it is told, and the code it ended with where it is not zero.
fn told_of(rig: &Rig, id: &str) -> (Vec<String>, Option<i32>) {
    let rows = rows_of(&rig.log);
    let row = row_for(&rows, id).unwrap_or_else(|| panic!("the recording has no row {id}"));
    let mut lines = Vec::new();
    let mut code = None;
    for detail in &row.details {
        match detail {
            chat::Detail::Output(line) => lines.push(line.clone()),
            chat::Detail::Exit(exit) => code = Some(*exit),
            _ => {}
        }
    }
    (lines, code)
}

#[test]
fn a_command_of_antigravity_says_what_it_printed_and_how_it_ended_and_none_of_the_header_it_writes_for_its_model() {
    for rig in [live("antigravity-1.5.14-run-and-read-files", VendorId::Antigravity), loaded("antigravity-1.5.14-run-and-read-files", VendorId::Antigravity)] {
        // `pwd && echo OK`.
        assert_eq!(told_of(&rig, "T5"), (vec!["/tmp/work".to_string(), "OK".to_string()], None));
        // `ls` of a folder with a file missing: it printed four lines and ended with 1, and the call is `completed` all the same.
        let (lines, code) = told_of(&rig, "T2");
        assert_eq!(lines.first().map(String::as_str), Some("total 0"), "{lines:?}");
        assert_eq!(lines.last().map(String::as_str), Some("---"), "{lines:?}");
        assert_eq!(code, Some(1));
        // No row of the recording holds a word of the header.
        for id in ["T2", "T3", "T4", "T5"] {
            let (lines, _) = told_of(&rig, id);
            let header = ["Created At", "Completed At", "Command exited", "Command output"];
            assert!(lines.iter().all(|line| header.iter().all(|word| !line.contains(word))), "{id}: {lines:?}");
        }
    }
}

#[test]
fn a_command_of_devin_that_printed_nothing_says_so_and_none_of_the_words_it_tells_its_model() {
    // `sleep 25`, put in the background and read after it ended: `Exited with code 0 and no output` and `Exit code: 0` are Devin's.
    assert_eq!(told_of(&live("devin-3000.14-background-sleep-and-read-shell", VendorId::Devin), "T1"), (Vec::new(), None));
    // What a command printed is said as it was, live and in a session that is loaded again.
    for rig in [live("devin-2026-12-11-history", VendorId::Devin), loaded("devin-2026-12-11-history", VendorId::Devin)] {
        assert_eq!(told_of(&rig, "T1"), (vec!["done".to_string()], None));
    }
}

#[test]
fn a_command_of_hermes_says_what_it_printed_and_how_it_ended_and_none_of_the_bullets_it_writes_for_its_model() {
    let failed = "hermes-0.23.2-failed-commands";
    for rig in [live(failed, VendorId::Hermes), loaded(failed, VendorId::Hermes)] {
        // A pipe that found nothing: no line, and the code 1 that the agent's bullet said.
        assert_eq!(told_of(&rig, "T1"), (Vec::new(), Some(1)));
        // A program that is not there: what the shell said and 127; the hint under the code is for the model.
        assert_eq!(told_of(&rig, "T2"), (vec!["/bin/bash: line 6: cursio: command not found".to_string()], Some(127)));
        assert_eq!(told_of(&rig, "T3"), (vec!["/Applications/Cursio.app".to_string()], None));
        // The command that was stopped: the words that stand in the place of its output, and the code of the signal.
        assert_eq!(told_of(&rig, "T4"), (vec!["[Command interrupted]".to_string()], Some(130)));
    }
    let listed = told_of(&live("hermes-0.23.2-search-run-read-write", VendorId::Hermes), "T3");
    assert_eq!((listed.0.first().map(String::as_str), listed.0.last().map(String::as_str), listed.0.len(), listed.1), (Some("total 8"), Some("/tmp/work/hello.txt"), 6, None));
    let written = told_of(&live("hermes-1.0.0-edit", VendorId::Hermes), "T1");
    assert_eq!(written, (vec!["created, lines: 300".to_string(), "     300 big.txt".to_string()], None));
    assert_eq!(told_of(&live("hermes-1.0.0-history", VendorId::Hermes), "T2"), (vec!["done".to_string()], None));
    assert_eq!(told_of(&live("hermes-0.23.2-sleep-second-prompt", VendorId::Hermes), "T1"), (Vec::new(), None));
    // A command in the background: the words that say it began, and neither its id nor the hint that the tool gives its model.
    assert_eq!(told_of(&live("hermes-0.23.2-background-command-cancel", VendorId::Hermes), "T1"), (vec!["Background process started".to_string()], None));
    // The tool that runs a program says its code and `Output:` before what the program printed.
    assert_eq!(told_of(&live("hermes-0.23.2-execute-code-and-read", VendorId::Hermes), "T1"), (vec!["cwd: /tmp/work".to_string(), "hello.txt".to_string()], None));
}

#[test]
fn no_command_row_of_a_hermes_recording_holds_a_bullet_of_its_terminal_result() {
    for name in [
        "hermes-0.23.2-background-command-cancel",
        "hermes-0.23.2-execute-code-and-read",
        "hermes-0.23.2-failed-commands",
        "hermes-0.23.2-search-run-read-write",
        "hermes-0.23.2-sleep-second-prompt",
        "hermes-0.23.2-tool-search",
        "hermes-1.0.0-edit",
        "hermes-1.0.0-history",
    ] {
        let rig = live(name, VendorId::Hermes);
        for row in rows_of(&rig.log).into_iter().filter(|row| row.kind == "execute") {
            for detail in &row.details {
                if let chat::Detail::Output(line) = detail {
                    let bullet = ["- **output:**", "- **exit_code:**", "- **approval:**", "- **hint:**", "- **session_id:**", "- **pid:**"].iter().any(|mark| line.starts_with(mark));
                    assert!(line != "terminal result" && line != "Output:" && !line.starts_with("Exit code: ") && !bullet, "{name} {}: {line:?}", row.id);
                }
            }
        }
    }
}

/// The Thread of a recording, run live, with each frame that the agent said given to `change` first: one frame of a real command, ended the way another command would end.
fn live_changed(name: &str, vendor: VendorId, change: impl Fn(&mut Value)) -> Rig {
    let mut steps = steps_of(&read(name));
    for step in &mut steps {
        if let Step::Agent(line) = step {
            change(line);
        }
    }
    let mut rig = Rig::new(vendor, None);
    rig.run(&steps);
    rig
}

/// How the row of a call stands.
fn state_of(rig: &Rig, id: &str) -> chat::ToolState {
    let rows = rows_of(&rig.log);
    row_for(&rows, id).unwrap_or_else(|| panic!("the recording has no row {id}")).state
}

#[test]
fn a_command_of_devin_that_came_out_with_a_code_says_it_though_the_update_that_ends_the_call_has_no_word_of_it() {
    // `git status` in a folder that is no repository: the words and the code (`_meta.terminal_exit`) come in updates that are still `in_progress`, and the update that ends the call is
    // `completed` and nothing more.
    let rig = live("devin-2026-12-11-plan", VendorId::Devin);
    assert_eq!(told_of(&rig, "T3"), (vec!["fatal: not a git repository (or any of the parent directories): .git".to_string()], Some(128)));
    assert_eq!(state_of(&rig, "T3"), chat::ToolState::Done);
}

#[test]
fn a_command_that_cursor_agent_ends_as_completed_with_a_code_says_what_the_shell_said_and_the_code() {
    // The program ends every call of its shell tool `completed`, the ones that came out with a code too, and gives what the shell said in `rawOutput`. The recording is of a command that
    // went well; this one ends the way a failed command does.
    let failed = |line: &mut Value| {
        if let Some(update) = line.pointer_mut("/params/update")
            && update["toolCallId"] == "T1"
            && update["status"] == "completed"
        {
            update["rawOutput"] = json!({"exitCode": 2, "stdout": "", "stderr": "sleep: invalid time interval\n"});
        }
    };
    let rig = live_changed("cursor-2026-11-25-long-command", VendorId::Cursor, failed);
    assert_eq!(told_of(&rig, "T1"), (vec!["sleep: invalid time interval".to_string()], Some(2)));
    assert_eq!(state_of(&rig, "T1"), chat::ToolState::Done, "the agent said the call is completed");
    assert_eq!(told_of(&live("cursor-2026-11-25-long-command", VendorId::Cursor), "T1"), (Vec::new(), None));
}

#[test]
fn a_command_of_grok_that_came_out_with_a_code_says_what_it_printed_and_the_code_and_not_the_exit_line_of_its_words_for_the_model() {
    // The recorded `echo done`, ended with what a command that came out with 1 would have where the program puts it: the words in `content`, the code in `rawOutput`, and over the words
    // that it gives its model the line `exit: 1`.
    let failed = |line: &mut Value| {
        if let Some(update) = line.pointer_mut("/params/update")
            && update["toolCallId"] == "T2"
            && update["status"] == "completed"
        {
            update["content"][0]["content"]["text"] = json!("boom\n");
            update["rawOutput"]["exit_code"] = json!(1);
            update["rawOutput"]["output_for_prompt"] = json!("exit: 1\nboom\n");
        }
    };
    let rig = live_changed("grok-2026-12-11-history", VendorId::Grok, failed);
    assert_eq!(told_of(&rig, "T2"), (vec!["boom".to_string()], Some(1)));
    assert_eq!(told_of(&live("grok-2026-12-11-history", VendorId::Grok), "T2"), (vec!["done".to_string()], None));
}
