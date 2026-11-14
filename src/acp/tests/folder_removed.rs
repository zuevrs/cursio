//! A Thread whose folder was removed from outside while it ran (b443; T3 Code #18359: a thread whose worktree was deleted recovers on the
//! next message). The agent keeps running in a folder that is not there, and the next thing that it runs says `spawn /bin/zsh ENOENT`,
//! which names the shell and not the folder. The Thread says that the folder is gone and what to do, the message is not sent to an agent
//! that has nowhere to work and is given back to the field, and a turn that fails for that reason is not worded as the agent worded it.
//! What a folder that was never there does at the start is `folder_gone.rs`. A stand-in agent, never a real one.

use super::*;
use std::path::Path;

/// A Thread that is up and idle in a folder that is there.
fn thread_in(dir: &Path) -> Talk {
    let mut talk = Talk::new(Options { cwd: dir.to_path_buf(), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

fn notes_in(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad } => Some((text.clone(), *bad)),
            _ => None,
        })
        .collect()
}

/// How each turn that ended says it ended.
fn dones(told: &[chat::Event]) -> Vec<(chat::How, String)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect()
}

/// What the agent says when the shell that it runs a command in cannot start, as Node says it: with the name of the shell.
fn the_shell_that_could_not_start() -> Value {
    json!({"code": -32603, "message": "Internal error", "data": {"details": "spawn /bin/zsh ENOENT"}})
}

#[test]
fn a_message_to_a_thread_whose_folder_was_removed_is_not_sent_and_the_thread_says_what_happened_and_what_to_do() {
    let dir = crate::testkit::scratch::fresh("thread-folder-removed");
    let mut talk = thread_in(&dir);
    std::fs::remove_dir_all(&dir).unwrap();
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    let told = talk.heard();
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent to an agent that has no folder to work in: {:?}", talk.sent_methods());
    let notes = notes_in(&told);
    // The folder as the Thread shows it (`tidy_home_in`, which `tidy_home.rs` tests): under the home it is `~/rest`. The scratch folder of a test is under the home where the
    // temporary folder is (on Windows, in `AppData\Local\Temp`) and is not where it is not (a Mac's `/var/folders`), so it is told as it is shown and not as it is spelled.
    let spelled = dir.to_string_lossy().into_owned();
    let shown = match crate::os_paths::home_var().and_then(|home| home.into_string().ok()) {
        Some(home) => crate::acp::engine::tidy_home_in(&spelled, &home),
        None => spelled,
    };
    // The first line is what is and what to do, and a narrow pane sets the first sentence and keeps the rest behind `Details`
    // (`window_tests/thread_calm.rs` has this very text in its table of the notes).
    let said = format!(
        "The folder of this Thread is gone. Start a new Thread in the project to go on.\n{shown} is not there any more. Your message was not sent: it is back in the field."
    );
    assert_eq!(notes, [(said, true)], "the Thread says that the folder is gone, which, and what to do");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::User { .. } | chat::Event::Started)), "it is not shown as sent: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts == &["go on".to_string()])), "the words are given back to the field: {told:?}");
    assert!(talk.plain().contains("gone") && !talk.plain().contains("\\n"), "{}", talk.plain());
    // It is said again to the next message, and the agent is still asked nothing.
    talk.says(chat::Input::Say { text: "again".into(), files: vec![] });
    assert!(prompts_sent(&talk).is_empty());
    assert_eq!(notes_in(&talk.heard()).len(), 1);
}

#[test]
fn a_message_that_waited_behind_a_turn_while_the_folder_was_removed_is_given_back_and_not_sent() {
    let dir = crate::testkit::scratch::fresh("thread-folder-removed-queue");
    let mut talk = thread_in(&dir);
    talk.says(chat::Input::Say { text: "first".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    talk.heard();
    assert_eq!(prompts_sent(&talk), ["first"]);
    std::fs::remove_dir_all(&dir).unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert_eq!(prompts_sent(&talk), ["first"], "the message that waited is not sent into a folder that is gone");
    assert!(told.iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts == &["second".to_string()])), "{told:?}");
    assert!(notes_in(&told).iter().any(|(text, bad)| *bad && text.contains("gone")), "{told:?}");
}

#[test]
fn a_turn_that_fails_because_the_folder_was_removed_under_it_says_the_folder_and_not_the_shell_of_the_agent() {
    let dir = crate::testkit::scratch::fresh("thread-folder-removed-turn");
    let mut talk = thread_in(&dir);
    talk.says(chat::Input::Say { text: "run the tests".into(), files: vec![] });
    talk.heard();
    std::fs::remove_dir_all(&dir).unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "error": the_shell_that_could_not_start()}));
    let told = talk.heard();
    let done = dones(&told);
    assert_eq!(done.len(), 1, "{told:?}");
    assert_eq!(done[0].0, chat::How::Failed);
    assert!(!done[0].1.contains("ENOENT") && !done[0].1.contains("zsh"), "the agent's words about its shell are not the cause: {:?}", done[0].1);
    assert!(done[0].1.contains("folder") && done[0].1.contains("gone"), "{:?}", done[0].1);
    assert!(!talk.plain().contains("ENOENT"), "{}", talk.plain());
}

#[test]
fn the_same_failure_in_a_folder_that_is_there_is_worded_as_the_agent_worded_it() {
    let dir = crate::testkit::scratch::fresh("thread-folder-there");
    let mut talk = thread_in(&dir);
    talk.says(chat::Input::Say { text: "run the tests".into(), files: vec![] });
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "error": the_shell_that_could_not_start()}));
    let done = dones(&talk.heard());
    assert_eq!(done, [(chat::How::Failed, "it failed: Internal error (spawn /bin/zsh ENOENT)".to_string())]);
    // And a message is sent as it always was.
    talk.says(chat::Input::Say { text: "again".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), ["run the tests", "again"]);
}

#[test]
fn a_thread_in_a_folder_that_was_never_there_is_not_taken_for_one_that_was_removed() {
    // The engine of a test, and one that is begun in a folder that is not there, are told by the start (`folder_gone.rs`): a message goes.
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), ["go on"]);
}

#[test]
fn a_message_to_a_thread_that_was_let_go_of_in_a_folder_that_is_gone_does_not_bring_the_agent_back_and_one_in_a_folder_that_is_back_does() {
    let dir = crate::testkit::scratch::fresh("thread-folder-removed-asleep");
    // The card of Claude Code says that it comes back from its session, so that its program may be let go of.
    let mut talk = Talk::new(Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], cwd: dir.clone(), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "hi".into(), files: vec![] });
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "the program was let go of");
    talk.heard();
    std::fs::remove_dir_all(&dir).unwrap();
    talk.says(chat::Input::Say { text: "again".into(), files: vec![] });
    assert!(talk.wakes.is_empty(), "the program is not begun again in a folder that is not there: {:?}", talk.wakes);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts == &["again".to_string()])), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::User { .. } | chat::Event::Asleep { on: false })), "{told:?}");
    // The folder is looked at each time: it is not a Thread that is lost for good. With the folder back, the message wakes it as it always did.
    std::fs::create_dir_all(&dir).unwrap();
    talk.says(chat::Input::Say { text: "again".into(), files: vec![] });
    assert_eq!(talk.wakes, ["s1"], "the program is begun again for its session");
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "again")));
}
