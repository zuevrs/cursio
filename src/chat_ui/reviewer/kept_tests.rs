//! The cards of the reviews in a file of the session (item 4 of `build235_review_with_another_agent`): a window that is opened again gives them back, each under the turn it was
//! under, and a file that is old, of another session, of another build or that cannot be read gives none and says why once in the window's log. Every file is in a folder of the
//! test's own.

use super::kept::*;
use super::verdicts::{MOST_ANSWER_CHARS, MOST_CARDS, State, TurnKey, Verdict};
use crate::testkit::scratch::Scratch;

/// The clock of the tests, in seconds since 1970.
const NOW: u64 = 1_793_900_000;

fn card(agent: &str, n: u32, state: State) -> Verdict {
    Verdict { id: 0, turn: TurnKey { n, fp: 0xfeed_0000 + u64::from(n) }, agent: agent.into(), who: agent.to_uppercase(), state }
}

fn cards() -> Vec<Verdict> {
    vec![card("codex", 1, State::Said("It drops a check.\n\nAnd a second thing.".into())), card("pi", 2, State::Failed("pi has no way that only reads".into()))]
}

#[test]
fn the_cards_of_a_thread_come_back_each_under_its_turn_and_a_card_that_was_reading_does_not() {
    let scratch = Scratch::new("kept-verdicts-round");
    let folder = scratch.create();
    let mut held = cards();
    held.push(card("gemini", 3, State::Reading));
    save_in(folder, "s1", &held, NOW, MOST_FILES).unwrap();
    let back = read_in(folder, "s1", NOW).expect("the file of the session");
    assert_eq!(back, cards(), "the same cards, in the same order, each with its turn; the one that was reading is not among them");
    assert_eq!(back[0].turn, TurnKey { n: 1, fp: 0xfeed_0001 });
    // The number of a card is of one window: the file does not hold it.
    let text = std::fs::read_to_string(folder.join("s1.json")).unwrap();
    assert!(!text.contains("\"id\""), "{text}");
}

#[test]
fn a_file_that_is_old_of_another_session_or_that_cannot_be_read_gives_no_card() {
    let scratch = Scratch::new("kept-verdicts-ignored");
    let folder = scratch.create();
    assert_eq!(read_in(folder, "s1", NOW), Err(Left::Nothing), "no file is the usual case and says nothing");
    save_in(folder, "s1", &cards(), NOW, MOST_FILES).unwrap();
    assert_eq!(read_in(folder, "s1", NOW + MOST_AGE_SECS), Ok(cards()), "on the last day that it is read");
    assert_eq!(read_in(folder, "s1", NOW + MOST_AGE_SECS + 1), Err(Left::Why("the cards of the reviews kept for a Thread are too old and were left out")));

    // The file of one session under the name of another.
    std::fs::copy(folder.join("s1.json"), folder.join("s2.json")).unwrap();
    assert_eq!(read_in(folder, "s2", NOW), Err(Left::Why("the cards of the reviews kept for a Thread are of another session and were left out")));

    // An older build's file is left out; a newer one is left out and left as it is, also where it has a shape that this build cannot read.
    let text = std::fs::read_to_string(folder.join("s1.json")).unwrap();
    std::fs::write(folder.join("s3.json"), text.replace("\"version\":1", "\"version\":0").replace("\"s1\"", "\"s3\"")).unwrap();
    assert_eq!(read_in(folder, "s3", NOW), Err(Left::Why("the cards of the reviews kept for a Thread are of an older build and were left out")));
    let newer_words = "the cards of the reviews kept for a Thread are of a newer build and were left out";
    let of_another_shape = text.replace("\"version\":1", "\"version\":2").replace("\"s1\"", "\"s4\"").replace("\"cards\":[", "\"cards\":[{\"kind\":\"new\"},");
    std::fs::write(folder.join("s4.json"), &of_another_shape).unwrap();
    assert_eq!(read_in(folder, "s4", NOW), Err(Left::Why(newer_words)));
    assert_eq!(std::fs::read_to_string(folder.join("s4.json")).unwrap(), of_another_shape, "the file of a newer build is not touched");

    // A file that is no file of this kind is put aside, so that the one that is written next does not take it with whatever it held.
    std::fs::write(folder.join("s5.json"), b"{ \"cards\": [").unwrap();
    assert_eq!(read_in(folder, "s5", NOW), Err(Left::Why("the cards of the reviews kept for a Thread could not be read and were put aside")));
    assert!(!folder.join("s5.json").exists() && folder.join("s5.json.bad").exists());
    // A name that cannot be the name of a file has no file.
    assert_eq!(read_in(folder, "../s1", NOW), Err(Left::Nothing));
    assert_eq!(read_in(folder, "", NOW), Err(Left::Nothing));
}

#[test]
fn a_file_that_a_hand_made_holds_more_than_a_card_does_is_cut_to_what_a_card_holds() {
    let scratch = Scratch::new("kept-verdicts-hostile");
    let folder = scratch.create();
    let long = "x".repeat(MOST_ANSWER_CHARS + 1_000);
    let many: Vec<Verdict> = (0..MOST_CARDS as u32 + 7).map(|at| card("codex", at + 1, State::Said(format!("answer {at}")))).collect();
    save_in(folder, "s1", &[many, vec![card("codex", 99, State::Said(long)), card("codex", 98, State::Failed("y".repeat(5_000)))]].concat(), NOW, MOST_FILES).unwrap();
    let back = read_in(folder, "s1", NOW).unwrap();
    // `save_in` itself keeps the newest `MOST_CARDS`, and a card that holds more than any this code made is not read at all.
    assert!(back.len() <= MOST_CARDS, "{}", back.len());
    assert!(back.iter().all(|card| card.turn.n != 99 && card.turn.n != 98), "the too long answer and the too long reason were left out");
}

#[test]
fn the_window_goes_to_the_file_by_save_and_load_and_a_file_that_is_left_out_says_so_once_in_its_log() {
    let held = use_test_dir("kept-verdicts-log");
    std::fs::create_dir_all(crate::window_log::path().parent().unwrap()).unwrap();
    let line = "the cards of the reviews kept for a Thread are of another session and were left out";
    let said_so = || std::fs::read_to_string(crate::window_log::path()).unwrap_or_default().lines().filter(|logged| logged.ends_with(line)).count();
    let before = said_so();
    save("s1", &cards()).unwrap();
    assert_eq!(load("s1"), cards(), "the way the window goes to the file");
    assert_eq!(load("s9"), Vec::<Verdict>::new(), "no file");
    assert_eq!(said_so(), before, "nothing was left out yet");
    std::fs::copy(held.path().join("s1.json"), held.path().join("s2.json")).unwrap();
    assert_eq!(load("s2"), Vec::<Verdict>::new(), "the file is of another session");
    assert_eq!(said_so(), before + 1, "one line in the log, in the window's own words: no session and no path");
    // The last card put away takes the file away; a Thread that never had one makes none.
    save("s1", &[]).unwrap();
    assert!(!held.path().join("s1.json").exists());
    save("s7", &[]).unwrap();
    assert!(!held.path().join("s7.json").exists());
    save("s1", &cards()).unwrap();
    forget("s1");
    assert_eq!(load("s1"), Vec::<Verdict>::new(), "a Thread that was closed for good has no file");
}

#[test]
fn a_test_that_gave_no_folder_has_no_file_and_writes_nothing_to_the_real_one() {
    // No guard here: `save` is a no-op and `load` finds nothing, so the tests of a process never read the files of each other or of the person.
    assert!(save("s1", &cards()).is_ok());
    assert_eq!(load("s1"), Vec::<Verdict>::new());
}

#[test]
fn the_folder_keeps_the_newest_files_by_their_time() {
    let scratch = Scratch::new("kept-verdicts-prune");
    let folder = scratch.create();
    for (name, secs_ago) in [("oldest", 300), ("older", 200), ("old", 100)] {
        save_in(folder, name, &cards(), NOW, 10).unwrap();
        let aged = std::time::SystemTime::now() - std::time::Duration::from_secs(secs_ago);
        std::fs::File::options().write(true).open(folder.join(format!("{name}.json"))).unwrap().set_modified(aged).unwrap();
    }
    save_in(folder, "latest", &cards(), NOW, 2).unwrap();
    let mut left: Vec<String> = std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    assert_eq!(left, ["latest.json", "old.json"], "two files: the new one and the newest of the others");
}
