//! The window's own notes in a file of the session (`b987`): a window that is opened again is told the session from its beginning, and the lines that the window
//! wrote (`Model set to ...`) are not in it. The file gives them back where they stood, by the count of messages that the replay half uses (`carried_notes`); a file
//! that is old, of another session or that cannot be read gives none, and says why once in the window's log. Every file is in a folder of the test's own.

use super::kept_notes::*;
use super::*;
use crate::testkit::scratch::Scratch;

/// The clock of the tests, in seconds since 1970.
const NOW: u64 = 1_793_900_000;

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 1 }
}

fn hello(session: &str, ready: bool) -> Event {
    Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready, session: ready.then(|| session.to_string()) }
}

fn told(log: &mut ChatLog, events: Vec<Event>) {
    for event in events {
        log.apply(event);
    }
}

fn note(log: &mut ChatLog, text: &str) {
    log.put(Item::Note { text: text.into(), bad: false });
}

/// What the Thread shows, one short line for each row.
fn shape(log: &ChatLog) -> Vec<String> {
    log.items
        .iter()
        .map(|item| match item {
            Item::User { text, queued: false, .. } => format!("you: {text}"),
            Item::Said(text) => format!("agent: {text}"),
            Item::Footer { .. } => "done".to_string(),
            Item::Note { text, bad: false } => format!("note: {text}"),
            other => format!("{other:?}"),
        })
        .collect()
}

/// A Thread of three messages: the line of the model stands before the first one, and the line of how much it thinks between the second turn and the third.
fn three_messages() -> ChatLog {
    let mut log = ChatLog::default();
    told(&mut log, vec![hello("s1", true)]);
    note(&mut log, "Model set to Alpha.");
    told(&mut log, vec![user("one"), said("A1"), done(), user("two"), said("A2"), done()]);
    note(&mut log, "Thinking set to Low.");
    told(&mut log, vec![user("three"), said("A3"), done()]);
    log
}

const WHOLE: [&str; 11] = [
    "note: Model set to Alpha.",
    "you: one",
    "agent: A1",
    "done",
    "you: two",
    "agent: A2",
    "done",
    "note: Thinking set to Low.",
    "you: three",
    "agent: A3",
    "done",
];

fn notes_of_the_thread() -> Vec<(usize, String)> {
    vec![(0, "Model set to Alpha.".to_string()), (2, "Thinking set to Low.".to_string())]
}

/// What the agent tells of the three messages again, with the footers of the turns that its engine has lived (`Engine::window_resend`).
fn told_again() -> Vec<Event> {
    vec![user("one"), said("A1"), done(), user("two"), said("A2"), done(), user("three"), said("A3"), done()]
}

#[test]
fn a_thread_that_is_opened_again_gets_its_notes_back_where_they_stood() {
    let scratch = Scratch::new("kept-notes-round");
    let folder = scratch.create();
    let (session, notes) = three_messages().notes_to_keep().expect("the Thread knows its session");
    assert_eq!((session.as_str(), &notes), ("s1", &notes_of_the_thread()), "the notes with the messages that stood before each");
    save_in(folder, &session, &notes, NOW, MOST_FILES).unwrap();

    // The window was closed. The new one attaches to the program that is still there: it is told `Reset`, the `Hello`, and then the rows, and the file of the
    // session is read when the `Hello` is about to be told (`Terminal::notes_for_hello`).
    let mut fresh = ChatLog::default();
    told(&mut fresh, vec![Event::Reset]);
    assert!(fresh.wait_for_notes("s1", read_in(folder, "s1", NOW).expect("the file of the session")));
    told(&mut fresh, vec![hello("s1", true)]);
    assert_eq!(shape(&fresh), ["note: Model set to Alpha."], "the line that stood before every message comes with the agent");
    told(&mut fresh, told_again());
    assert_eq!(shape(&fresh), WHOLE, "the effort line stands after the second message, where it did");
    assert_eq!(fresh.notes_to_keep(), Some((session, notes)), "and the file says the same of it now");
}

#[test]
fn a_session_that_is_loaded_by_a_new_program_gets_them_back_too_though_its_rows_come_before_the_hello() {
    // The program was started again for the session (`--resume`): the rows are told as the agent says them, which is with no footer, and the `Hello` that says
    // it is up comes after them. The notes wait from the log's first moment (`Across::make_log`) and come to their places as the rows do.
    let mut fresh = ChatLog::default();
    assert!(fresh.wait_for_notes("s1", notes_of_the_thread()));
    assert!(fresh.items.is_empty(), "nothing is put before the program says a word: a preview may still come first");
    told(&mut fresh, vec![hello("s1", false), user("one"), said("A1"), user("two"), said("A2"), user("three"), said("A3"), hello("s1", true)]);
    assert_eq!(
        shape(&fresh),
        ["note: Model set to Alpha.", "you: one", "agent: A1", "you: two", "agent: A2", "note: Thinking set to Low.", "you: three", "agent: A3"]
    );
}

fn preview_of(words: &[&str]) -> Event {
    Event::Preview { rows: words.iter().enumerate().map(|(at, text)| PreviewRow { user: at % 2 == 0, text: text.to_string(), at: None }).collect() }
}

#[test]
fn notes_that_wait_come_to_their_places_in_the_replay_that_is_told_behind_a_preview() {
    // A program that goes back to a session says a preview first, and then the session, which is put together behind the preview and takes its place whole.
    let mut fresh = ChatLog::default();
    assert!(fresh.wait_for_notes("s1", notes_of_the_thread()));
    told(&mut fresh, vec![preview_of(&["one", "A1", "two", "A2", "three", "A3"])]);
    assert!(fresh.previewing(), "nothing was put before it, so it could begin");
    assert_eq!(shape(&fresh), ["you: one", "agent: A1", "you: two", "agent: A2", "you: three", "agent: A3"]);
    assert!(fresh.has_notes_of_its_own(), "the notes that wait are known while the preview stands, as a replay from the beginning would carry them");
    told(&mut fresh, vec![hello("s1", false), user("one"), said("A1"), user("two"), said("A2"), user("three"), said("A3")]);
    assert_eq!(shape(&fresh).len(), 6, "what the agent tells stands behind the preview");
    told(&mut fresh, vec![hello("s1", true)]);
    assert!(!fresh.previewing());
    let without_footers = ["note: Model set to Alpha.", "you: one", "agent: A1", "you: two", "agent: A2", "note: Thinking set to Low.", "you: three", "agent: A3"];
    assert_eq!(shape(&fresh), without_footers, "the lines stand before the messages they stood before, and the `Hello` that followed took none of them away");
    assert_eq!(fresh.notes_to_keep(), Some(("s1".to_string(), notes_of_the_thread())));
}

#[test]
fn notes_that_wait_are_not_lost_to_a_replay_from_the_beginning_or_to_a_preview_that_is_kept() {
    let mut fresh = ChatLog::default();
    assert!(fresh.wait_for_notes("s1", notes_of_the_thread()));
    told(&mut fresh, vec![preview_of(&["one", "A1"]), Event::Reset]);
    assert!(fresh.has_notes_of_its_own(), "a `Reset` that comes while the preview stands carries what waits behind it");
    told(&mut fresh, vec![preview_of(&["one", "A1"]), Event::PreviewKept]);
    assert!(!fresh.previewing());
    assert_eq!(fresh.notes_to_keep(), Some(("s1".to_string(), notes_of_the_thread())), "the agent told nothing of the session: the notes wait on for it");
    let mut late = ChatLog::default();
    told(&mut late, vec![preview_of(&["one", "A1"])]);
    assert!(!late.wait_for_notes("s1", notes_of_the_thread()), "a log that shows rows of the session takes none: they would stand after all of them");
    let mut told_already = ChatLog::default();
    told(&mut told_already, vec![hello("s1", false), user("one"), said("A1")]);
    assert!(!told_already.wait_for_notes("s1", notes_of_the_thread()));
}

/// b998 (1): the rows of a kept preview are the session's own and no program told them, so a note cannot be put among them (`keep_preview`): the note that stood before the first message
/// comes after the one message that the rows hold, at the `Hello`, and the note that stood after the second turn waits for it, as in any replay.
#[test]
fn after_a_kept_preview_the_notes_that_are_due_come_after_its_rows_and_the_rest_wait_for_their_place() {
    let mut fresh = ChatLog::default();
    assert!(fresh.wait_for_notes("s1", notes_of_the_thread()));
    told(&mut fresh, vec![preview_of(&["one", "A1"]), Event::PreviewKept, hello("s1", true)]);
    assert_eq!(shape(&fresh), ["you: one", "agent: A1", "note: Model set to Alpha."], "the first note is due at the `Hello` and stands after the rows, which were not told");
    told(&mut fresh, vec![user("two"), said("A2"), done()]);
    assert_eq!(
        shape(&fresh),
        ["you: one", "agent: A1", "note: Model set to Alpha.", "you: two", "agent: A2", "done", "note: Thinking set to Low."],
        "the other waited for the footer of the second turn, where it stood"
    );
    assert_eq!(fresh.notes_to_keep(), Some(("s1".to_string(), vec![(1, "Model set to Alpha.".to_string()), (2, "Thinking set to Low.".to_string())])), "nothing was lost: the file says both");
}

#[test]
fn notes_that_wait_are_of_the_session_they_were_filed_for() {
    let mut fresh = ChatLog::default();
    assert!(fresh.wait_for_notes("s1", notes_of_the_thread()));
    told(&mut fresh, vec![hello("s2", true), user("one"), said("A1"), done()]);
    assert_eq!(shape(&fresh), ["you: one", "agent: A1", "done"], "the Thread is of another session: what was done to s1 is not said of it");
    assert!(fresh.notes_to_keep().is_some_and(|(_, notes)| notes.is_empty()), "and nothing of it waits any more");
}

#[test]
fn a_log_that_has_notes_of_its_own_takes_none_from_a_file_and_the_counts_never_go_down() {
    let mut own = ChatLog::default();
    told(&mut own, vec![hello("s1", true)]);
    note(&mut own, "Mode set to Plan.");
    assert!(!own.wait_for_notes("s1", notes_of_the_thread()), "the Thread's own line is newer than the file");
    let mut fresh = ChatLog::default();
    assert!(!fresh.wait_for_notes("s1", Vec::new()), "a file with no note is no wait");
    let mut backwards = notes_of_the_thread();
    backwards.reverse();
    assert!(fresh.wait_for_notes("s1", backwards));
    told(&mut fresh, vec![hello("s1", true)]);
    assert_eq!(shape(&fresh), ["note: Model set to Alpha."], "a file written by hand with the later note first still gives the first one first");
}

#[test]
fn a_file_that_is_old_of_another_session_or_that_cannot_be_read_gives_no_note() {
    let scratch = Scratch::new("kept-notes-ignored");
    let folder = scratch.create();
    let notes = notes_of_the_thread();
    assert_eq!(read_in(folder, "s1", NOW), Err(Left::Nothing), "no file is the usual case and says nothing");
    save_in(folder, "s1", &notes, NOW, MOST_FILES).unwrap();
    assert_eq!(read_in(folder, "s1", NOW), Ok(notes.clone()));
    assert_eq!(read_in(folder, "s1", NOW + MOST_AGE_SECS), Ok(notes.clone()), "on the last day that it is read");
    assert_eq!(read_in(folder, "s1", NOW + MOST_AGE_SECS + 1), Err(Left::Why("the notes kept for a Thread are too old and were left out")));

    // The file of one session under the name of another (a copy, or a name that differs in the case of a letter on a disk that does not tell them apart).
    std::fs::copy(folder.join("s1.json"), folder.join("s2.json")).unwrap();
    assert_eq!(read_in(folder, "s2", NOW), Err(Left::Why("the notes kept for a Thread are of another session and were left out")));

    // Another shape of file: an older one is left out, a newer one is left out and left as it is.
    let text = std::fs::read_to_string(folder.join("s1.json")).unwrap();
    std::fs::write(folder.join("s3.json"), text.replace("\"version\":1", "\"version\":0").replace("\"s1\"", "\"s3\"")).unwrap();
    assert_eq!(read_in(folder, "s3", NOW), Err(Left::Why("the notes kept for a Thread are of an older build and were left out")));
    let words_of_a_newer_build = "the notes kept for a Thread are of a newer build and were left out";
    let newer = text.replace("\"version\":1", "\"version\":2").replace("\"s1\"", "\"s4\"");
    std::fs::write(folder.join("s4.json"), &newer).unwrap();
    assert_eq!(read_in(folder, "s4", NOW), Err(Left::Why(words_of_a_newer_build)), "a newer file that this build can still read is not read");
    let of_another_shape = newer.replace("\"s4\"", "\"s6\"").replace("\"notes\":[", "\"notes\":[{\"kind\":\"new\"},");
    std::fs::write(folder.join("s6.json"), &of_another_shape).unwrap();
    assert_eq!(read_in(folder, "s6", NOW), Err(Left::Why(words_of_a_newer_build)), "and one that it cannot read is of a newer build, not a broken one");
    assert_eq!(std::fs::read_to_string(folder.join("s6.json")).unwrap(), of_another_shape, "the file of a newer build is not touched");
    assert!(!folder.join("s6.json.bad").exists());

    // A file that is no file of this kind is put aside, so that the one that is written next does not take it with whatever it held.
    std::fs::write(folder.join("s5.json"), b"{ \"notes\": [").unwrap();
    assert_eq!(read_in(folder, "s5", NOW), Err(Left::Why("the notes kept for a Thread could not be read and were put aside")));
    assert!(!folder.join("s5.json").exists() && folder.join("s5.json.bad").exists());
    // A name that cannot be the name of a file has no file.
    assert_eq!(read_in(folder, "../s1", NOW), Err(Left::Nothing));
    assert_eq!(read_in(folder, "", NOW), Err(Left::Nothing));
}

#[test]
fn a_file_that_is_left_out_says_so_once_in_the_window_log_and_a_missing_one_says_nothing() {
    let held = use_test_dir("kept-notes-log");
    // The window's log of a test process is in its home, which is not made until something is written there.
    std::fs::create_dir_all(crate::window_log::path().parent().unwrap()).unwrap();
    let line = "the notes kept for a Thread are of another session and were left out";
    let said_so = || std::fs::read_to_string(crate::window_log::path()).unwrap_or_default().lines().filter(|logged| logged.ends_with(line)).count();
    let before = said_so();
    save("s1", &notes_of_the_thread()).unwrap();
    assert_eq!(load("s1"), Some(notes_of_the_thread()), "the way the window goes to the file");
    assert_eq!(load("s9"), None, "no file");
    assert_eq!(said_so(), before, "nothing was left out yet");
    let folder = held.path();
    std::fs::copy(folder.join("s1.json"), folder.join("s2.json")).unwrap();
    assert_eq!(load("s2"), None, "the file is of another session");
    assert_eq!(said_so(), before + 1, "one line in the log, in the words of the window's own: no session and no path");
    forget("s1");
    assert_eq!(load("s1"), None, "a Thread that was closed for good has no file");
}

#[test]
fn a_file_is_kept_whole_by_the_session_cut_by_its_caps_and_taken_away_when_no_note_is_left() {
    let scratch = Scratch::new("kept-notes-caps");
    let folder = scratch.create();
    // The last note was taken back: the file goes, and a Thread that never had one makes none.
    save_in(folder, "s1", &[], NOW, MOST_FILES).unwrap();
    assert!(!folder.join("s1.json").exists());
    save_in(folder, "s1", &notes_of_the_thread(), NOW, MOST_FILES).unwrap();
    assert!(folder.join("s1.json").exists());
    save_in(folder, "s1", &[], NOW, MOST_FILES).unwrap();
    assert!(!folder.join("s1.json").exists());
    // More notes than a file holds keep the newest, with the count of messages that each had; a line that is no quiet line of the window's is left out.
    let many: Vec<(usize, String)> = (0..MOST_NOTES + 5).map(|at| (at, format!("Model set to {at}."))).chain([(0, "x".repeat(2_000))]).collect();
    save_in(folder, "s2", &many, NOW, MOST_FILES).unwrap();
    let back = read_in(folder, "s2", NOW).unwrap();
    assert_eq!(back.len(), MOST_NOTES);
    assert_eq!(back.first(), Some(&(5, "Model set to 5.".to_string())), "the oldest five went, and the long one was never kept");
    assert_eq!(back.last(), Some(&(MOST_NOTES + 4, format!("Model set to {}.", MOST_NOTES + 4))));
    // A name that cannot be a file's name is no file and no error.
    assert!(save_in(folder, "a/b", &notes_of_the_thread(), NOW, MOST_FILES).is_ok());
    assert!(!folder.join("a").exists());
}

#[test]
fn the_folder_keeps_the_newest_files_by_their_time() {
    let scratch = Scratch::new("kept-notes-prune");
    let folder = scratch.create();
    for (name, secs_ago) in [("oldest", 300), ("older", 200), ("old", 100)] {
        save_in(folder, name, &notes_of_the_thread(), NOW, 10).unwrap();
        let aged = std::time::SystemTime::now() - std::time::Duration::from_secs(secs_ago);
        std::fs::File::options().write(true).open(folder.join(format!("{name}.json"))).unwrap().set_modified(aged).unwrap();
    }
    save_in(folder, "latest", &notes_of_the_thread(), NOW, 2).unwrap();
    let mut left: Vec<String> = std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    assert_eq!(left, ["latest.json", "old.json"], "two files: the new one and the newest of the others");
    save_in(folder, "latest", &notes_of_the_thread(), NOW, 1).unwrap();
    assert!(folder.join("old.json").exists(), "a file that is written again is no new file: the folder is not looked through for it");
}
