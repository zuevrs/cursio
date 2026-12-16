//! The messages that wait for their turn are kept for a SESSION, as one list for a folder and a session (`Engine::queue_keys`: no Thread, pane, computer or agent is in the key), so that
//! what a person said while the agent was busy is there again when a Thread goes back to the session after a crash or a closed tab, and is shown waiting and sent by no one (`restore_queue`).
//! Two Threads of one session therefore have ONE list between them. These tests give the Threads of one session one folder, as two programs have it (`Talk::new` gives every Thread a folder
//! of its own, so that the Threads of different tests, which all say `s1` in `/work/project`, do not read one another's), and tell what that comes to: a Thread that goes back is given
//! the list that was changed last, with the files of each message beside its words; reading it takes nothing from it, so the order in which Threads go back changes nothing; a Thread that is
//! closed leaves the list as it was; and a list that the person emptied (a Stop, a message taken back) is not kept, so that it is not given again.

use super::*;
use crate::scrollsave::read_queue_in;
use crate::testkit::scratch::Scratch;

/// What a message that waits is: its words and the files that went along with it.
type Waiting = Vec<(String, Vec<String>)>;

fn waiting(messages: &[(&str, &[&str])]) -> Waiting {
    messages.iter().map(|(words, files)| (words.to_string(), files.iter().map(|file| file.to_string()).collect())).collect()
}

fn said(words: &str, files: &[&str]) -> chat::Input {
    chat::Input::Say { text: words.into(), files: files.iter().map(|file| file.to_string()).collect() }
}

/// A Thread at work on the session `s1` that keeps what waits in the folder `state`, with `messages` said behind its turn.
fn at_work(state: &Scratch, messages: &[(&str, &[&str])]) -> Talk {
    let mut talk = Talk::new(chatty());
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    talk.up();
    talk.says(said("the turn", &[]));
    for (words, files) in messages {
        talk.says(said(words, files));
    }
    talk
}

/// A Thread that goes back to the session `s1`, of an agent that can, with the folder `state` for what waits: the request that goes back is answered, and the list that was kept is read.
fn goes_back(state: &Scratch) -> Talk {
    let mut talk = Talk::new(Options { resume: Some("s1".into()), ..chatty() });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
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

/// What the Thread told its window waits, in the order of the strip, with the files of each.
fn told_waiting(talk: &Talk) -> Waiting {
    talk.chat
        .iter()
        .filter_map(|event| match event {
            chat::Event::User { text, queued: true, files } => Some((text.clone(), files.clone())),
            _ => None,
        })
        .collect()
}

/// What is kept in the folder `state` for the session of `talk`.
fn kept(state: &Scratch, talk: &Talk) -> Waiting {
    read_queue_in(state.path(), &talk.engine.queue_keys()).into_iter().map(|line| (line.text, line.files)).collect()
}

#[test]
fn a_thread_that_goes_back_to_a_session_is_given_what_waited_in_it_with_the_files_of_each_and_sends_none_of_it() {
    let state = Scratch::new("queue-one-thread");
    let messages: &[(&str, &[&str])] = &[("look at this", &["/work/project/shot.png"]), ("", &["/work/project/only.png"]), ("then this", &[])];
    let before = at_work(&state, messages);
    assert_eq!(before.engine.queued_words(), ["look at this", "", "then this"], "{:?}", before.sent_methods());
    drop(before);
    let after = goes_back(&state);
    assert_eq!(told_waiting(&after), waiting(messages), "each message comes back with its own files, in the order they were said");
    assert_eq!(after.engine.queued_words(), ["look at this", "", "then this"]);
    assert!(prompts_sent(&after).is_empty(), "nothing is sent on the person's behalf: {:?}", after.sent_methods());
}

#[test]
fn two_threads_that_go_back_to_one_session_are_given_the_same_messages_and_the_first_takes_none_from_the_second() {
    let state = Scratch::new("queue-two-go-back");
    let messages: &[(&str, &[&str])] = &[("one", &["/work/project/one.png"]), ("two", &[])];
    drop(at_work(&state, messages));
    let first = goes_back(&state);
    assert_eq!(kept(&state, &first), waiting(messages), "going back reads what is kept and does not change it");
    let second = goes_back(&state);
    assert_eq!(told_waiting(&first), waiting(messages));
    assert_eq!(told_waiting(&second), waiting(messages), "the Thread that goes back second has the same, whichever of the two it is");
    assert!(prompts_sent(&first).is_empty() && prompts_sent(&second).is_empty(), "{:?} {:?}", first.sent_methods(), second.sent_methods());
    let third = goes_back(&state);
    assert_eq!(told_waiting(&third), waiting(messages), "and so has one that goes back after both");
}

#[test]
fn the_session_has_one_list_and_a_thread_that_goes_back_is_given_the_one_that_was_changed_last() {
    let state = Scratch::new("queue-one-list");
    let older = at_work(&state, &[("older one", &["/work/project/older.png"])]);
    let newer_messages: &[(&str, &[&str])] = &[("newer one", &[]), ("newer two", &["/work/project/newer.png"])];
    let newer = at_work(&state, newer_messages);
    // Two Threads in one session share the file, and the newer wrote it last: the folder and the session are all that is in the key.
    assert_eq!(kept(&state, &older), waiting(newer_messages));
    // The older tab is closed. That changes nothing that is kept, and the Thread that stays has the list that it wrote.
    drop(older);
    assert_eq!(kept(&state, &newer), waiting(newer_messages));
    // A Thread that goes back to the session is given that list, and the message of the older Thread is not in it.
    let back = goes_back(&state);
    assert_eq!(told_waiting(&back), waiting(newer_messages));
    assert!(back.engine.queued_words().iter().all(|words| words != "older one"), "{:?}", back.engine.queued_words());
}

#[test]
fn what_the_person_emptied_is_not_kept_to_be_given_again() {
    let state = Scratch::new("queue-emptied");
    let messages: &[(&str, &[&str])] = &[("a", &["/work/project/a.png"]), ("b", &[])];
    // A Stop gives the messages that waited back to the field, and keeps none of them.
    let mut stopped = at_work(&state, messages);
    stopped.says(chat::Input::Cancel);
    assert!(kept(&state, &stopped).is_empty(), "{:?}", kept(&state, &stopped));
    assert!(goes_back(&state).engine.queued_words().is_empty(), "a Thread that goes back to the session is given nothing");
    // A message that is taken back leaves the others where they are, and itself is not given again.
    drop(at_work(&state, messages));
    let mut back = goes_back(&state);
    assert_eq!(told_waiting(&back), waiting(messages));
    back.says(chat::Input::Unqueue { at: 0, text: "a".into() });
    assert_eq!(kept(&state, &back), waiting(&[("b", &[])]));
    assert_eq!(told_waiting(&goes_back(&state)), waiting(&[("b", &[])]), "the message that was taken back does not come again, with its file");
}
