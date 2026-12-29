//! The messages that wait for their turn, for the folders that a Windows laptop has: a drive letter, a name with spaces and Cyrillic letters, a case that a person types another way. The list is kept
//! for a folder and a session (`Engine::queue_keys`), and the folder in the key is the one that the Thread was given, as it was spelled. These tests tell what that comes to where the spelling is the
//! only thing that differs: a Thread that goes back to the session in the folder it was said in is given the list whole, with the files of each message as they were written; a Thread whose folder
//! is spelled another way is given nothing, sends nothing and leaves the list where it is, so that a message never goes to a place that it was not said for.
//!
//! The folders below are the text of a Thread's options, and no place of them is made or read: the engine only asks the disk whether each is a folder, and none is. No other drive is named here, because a
//! letter that is not one of this machine's own drives is asked of the disk too, and a drive with no disk in it, or a mapped one that is off, answers late or with a window of the system's; that another drive
//! is another place is held without a disk by `send_policy_tests`. A share (`\\server\share`) is left out altogether, since a program that asks for one reaches over the network.

use super::*;
use crate::scrollsave::read_queue_in;
use crate::testkit::scratch::Scratch;

/// A folder with what a name may have in it: a space, letters of another script and a number sign. A Windows laptop spells it with a drive letter and backslashes. Any other system has the same names in a place of
/// its own, one that is absolute and has nothing in it (the engine walks up from the folder to look for a git folder, and from a folder that is not absolute the walk ends in the folder that the test runs in). What
/// these tests are about is the text of the folder as it was given, which no system reads another way, so they are asked on both.
#[cfg(windows)]
const FOLDER: &str = r"C:\Users\Анна Петрова\проект №1";
#[cfg(not(windows))]
const FOLDER: &str = "/no-such-place/Анна Петрова/проект №1";

/// The separator that a system writes between the names of a folder.
const SEPARATOR: char = std::path::MAIN_SEPARATOR;

/// What a message that waits is: its words and the files that went along with it.
type Waiting = Vec<(String, Vec<String>)>;

fn waiting(messages: &[(&str, &[&str])]) -> Waiting {
    messages.iter().map(|(words, files)| (words.to_string(), files.iter().map(|file| file.to_string()).collect())).collect()
}

fn said(words: &str, files: &[&str]) -> chat::Input {
    chat::Input::Say { text: words.into(), files: files.iter().map(|file| file.to_string()).collect() }
}

/// A Thread at work in `folder`, on the session `s1`, that keeps what waits in the folder `state`, with `messages` said behind its turn.
fn at_work_in(state: &Scratch, folder: &str, messages: &[(&str, &[&str])]) -> Talk {
    let mut talk = Talk::new(Options { cwd: PathBuf::from(folder), ..chatty() });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    talk.up();
    talk.says(said("the turn", &[]));
    for (words, files) in messages {
        talk.says(said(words, files));
    }
    talk
}

/// A Thread that goes back to the session `s1` in `folder`, of an agent that can: the request that goes back is answered, and the list that was kept for that folder is read.
fn goes_back_in(state: &Scratch, folder: &str) -> Talk {
    let mut talk = Talk::new(Options { cwd: PathBuf::from(folder), resume: Some("s1".into()), ..chatty() });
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

/// What is kept in the folder `state` for the folder and the session of `talk`.
fn kept(state: &Scratch, talk: &Talk) -> Waiting {
    read_queue_in(state.path(), &talk.engine.queue_keys()).into_iter().map(|line| (line.text, line.files)).collect()
}

/// The folder `FOLDER` spelled the other ways that another program, or the same one, may say it.
fn other_spellings() -> Vec<(&'static str, String)> {
    // The other separator: `/` for `\` on Windows; elsewhere `\` for the `/` after the first, so that the folder is still absolute.
    let other_separator = if cfg!(windows) { FOLDER.replace('\\', "/") } else { format!("/{}", FOLDER[1..].replace('/', "\\")) };
    let mut spellings = vec![
        ("another case", FOLDER.to_lowercase()),
        ("the other separator", other_separator),
        ("a separator at the end", format!("{FOLDER}{SEPARATOR}")),
        ("another folder in the same parent", FOLDER.replace("проект №1", "проект №2")),
    ];
    if cfg!(windows) {
        // The spelling that Windows gives a path past its usual length: only a Windows reads it as the same place, and no program here treats it so.
        spellings.push(("the verbatim spelling", format!(r"\\?\{FOLDER}")));
    }
    spellings
}

#[test]
fn the_list_of_a_session_goes_back_whole_to_the_folder_it_was_kept_for_with_the_windows_paths_of_its_files() {
    let state = Scratch::new("queue-windows-whole");
    let shot = format!("{FOLDER}{SEPARATOR}снимок экрана 2026-12-17 в 07.30.png");
    let note = format!("{FOLDER}{SEPARATOR}заметки (копия).md");
    let messages: &[(&str, &[&str])] = &[("посмотри на это", &[shot.as_str()]), ("", &[note.as_str()]), ("then this", &[])];
    let before = at_work_in(&state, FOLDER, messages);
    assert_eq!(before.engine.queued_words(), ["посмотри на это", "", "then this"], "{:?}", before.sent_methods());
    assert_eq!(kept(&state, &before), waiting(messages), "the words and the paths are kept as they were written");
    // The local queue now names its agent and profile too. The original folder spelling must still be exact.
    assert!(before.engine.queue_keys().iter().any(|key| key.ends_with(&format!(":{}:{FOLDER}:s1", FOLDER.len()))), "the key is the folder as it was given and the session: {:?}", before.engine.queue_keys());
    drop(before);
    let after = goes_back_in(&state, FOLDER);
    assert_eq!(told_waiting(&after), waiting(messages), "each message comes back with its own files, in the order they were said");
    assert!(prompts_sent(&after).is_empty(), "nothing is sent on the person's behalf: {:?}", after.sent_methods());
}

#[test]
fn a_folder_that_is_spelled_another_way_is_given_nothing_sends_nothing_and_leaves_the_list_where_it_is() {
    let state = Scratch::new("queue-windows-spellings");
    let shot = format!("{FOLDER}{SEPARATOR}снимок.png");
    let messages: &[(&str, &[&str])] = &[("first", &[shot.as_str()]), ("second", &[])];
    drop(at_work_in(&state, FOLDER, messages));
    for (name, other) in other_spellings() {
        let back = goes_back_in(&state, &other);
        assert!(told_waiting(&back).is_empty(), "{name} ({other}): the list was kept for another spelling of the folder, and is not told: {:?}", told_waiting(&back));
        assert!(back.engine.queued_words().is_empty(), "{name}: nothing waits in this Thread");
        assert!(prompts_sent(&back).is_empty(), "{name}: nothing is sent: {:?}", back.sent_methods());
        assert!(kept(&state, &back).is_empty(), "{name}: and nothing is kept under its key either");
    }
    // What each of them did leaves the list of the folder as it was spelled where it was, and that folder is given it, with the files, as before.
    let back = goes_back_in(&state, FOLDER);
    assert_eq!(told_waiting(&back), waiting(messages));
    assert!(prompts_sent(&back).is_empty(), "{:?}", back.sent_methods());
}

#[test]
fn a_thread_of_another_spelling_that_empties_its_own_list_leaves_the_list_of_the_folder_alone() {
    let state = Scratch::new("queue-windows-emptied");
    let messages: &[(&str, &[&str])] = &[("keep me", &[]), ("and me", &[])];
    drop(at_work_in(&state, FOLDER, messages));
    for (name, other) in other_spellings() {
        // A Stop gives what waits back to the field and keeps none of it: the file of this Thread's own key is let go of, and no other.
        let mut stopped = at_work_in(&state, &other, &[("not yours", &[])]);
        stopped.says(chat::Input::Cancel);
        assert!(kept(&state, &stopped).is_empty(), "{name}: its own list is empty");
        let back = goes_back_in(&state, FOLDER);
        assert_eq!(told_waiting(&back), waiting(messages), "{name}: the list of the folder as it was spelled is whole");
    }
}
