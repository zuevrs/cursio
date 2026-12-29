//! Where a Thread of a test keeps the messages that wait in its queue, for a crash (`save_queue`, `restore_queue`): in a folder of its own, as the program
//! keeps them in its state folder and no Thread of another run reads them. Every Thread of these tests is in `/work/project` and has the session `s1`, they
//! run side by side in one process, and the state folder of a test process is one for all of them. A Thread that went back to a session was given the words
//! that another test's Thread had left waiting under that name and sent them before its own: `a_thread_that_goes_back_to_a_session_or_forks_one_is_not_told_again_at_its_first_turn`
//! was told "again" where it had said "carry on", in a run in which the one test came after the other, and in no run of either alone.

use super::*;

/// A Thread at work whose person has said one more thing, which waits behind the turn: what it keeps on the disk for a crash is that thing.
fn with_a_word_waiting(words: &str) -> Talk {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.says(chat::Input::Say { text: "the turn".into(), files: vec![] });
    talk.says(chat::Input::Say { text: words.into(), files: vec![] });
    assert_eq!(talk.engine.queued_words(), [words], "{:?}", talk.sent_methods());
    talk
}

/// A Thread that goes back to the session `session` of an agent that can: the request that goes back is answered, and the queue that was kept for it is read.
fn gone_back_to(session: &str) -> Talk {
    let mut talk = Talk::new(Options { resume: Some(session.into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true, "sessionCapabilities": {"resume": {}}}));
    let begins = talk
        .sent
        .iter()
        .find(|line| line["method"].as_str().is_some_and(|method| method.starts_with("session/") && method != "session/prompt"))
        .expect("a request that goes back to the session")
        .clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": begins["id"], "result": {"sessionId": "s1"}}));
    talk
}

#[test]
fn a_thread_that_goes_back_to_a_session_is_not_given_the_words_that_another_thread_left_waiting_under_the_same_name() {
    let other = with_a_word_waiting("left by another Thread");
    let talk = gone_back_to("old");
    assert!(talk.engine.queued_words().is_empty(), "nothing of this Thread's own waits, and it holds {:?}", talk.engine.queued_words());
    drop(other);
}

#[test]
fn what_a_thread_keeps_for_a_crash_is_kept_in_a_folder_that_no_other_thread_of_a_test_reads() {
    let (first, second) = (with_a_word_waiting("one"), with_a_word_waiting("two"));
    let (here, there) = (first.engine.queue_folder.clone(), second.engine.queue_folder.clone());
    assert!(here.is_some() && there.is_some() && here != there, "two Threads that name the same session keep their queues in one folder: {here:?}, {there:?}");
    // What each kept is its own: one file in the folder of each, and nothing of the other's words in it.
    for (folder, words, not) in [(here, "one", "two"), (there, "two", "one")] {
        let files: Vec<_> = std::fs::read_dir(folder.unwrap().join("queues")).expect("a queue was kept").flatten().collect();
        assert_eq!(files.len(), 1, "a file of the queue that waits with {words:?}");
        let text = std::fs::read_to_string(files[0].path()).unwrap();
        assert!(text.contains(words) && !text.contains(not), "{text}");
    }
}
