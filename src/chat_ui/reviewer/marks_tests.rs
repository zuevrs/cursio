//! What a person did with the findings of a review: put one away, rated it, told the agent to fix it. It stands for the turn and not for the card, a file keeps what is to be kept and gives back
//! nothing that it should not, and nothing here leaves the computer. Every file is in a folder of the test's own.

use super::marks::*;
use super::verdicts::TurnKey;
use crate::testkit::scratch::Scratch;

/// The clock of the tests, in seconds since 1970.
const NOW: u64 = 1_793_900_000;

fn turn(n: u32) -> TurnKey {
    TurnKey { n, fp: 0xfeed_0000 + u64::from(n) }
}

#[test]
fn a_finding_that_is_put_away_stays_away_for_its_turn_and_for_no_other() {
    let mut marks = Marks::default();
    assert!(!marks.is_away(turn(1), 7));
    marks.put_away(turn(1), 7);
    assert!(marks.is_away(turn(1), 7));
    assert!(!marks.is_away(turn(2), 7), "the same words in another turn are another finding");
    assert!(!marks.is_away(turn(1), 8));
}

#[test]
fn a_thumb_up_stays_until_it_is_pressed_again_and_a_thumb_down_puts_the_finding_away() {
    let mut marks = Marks::default();
    marks.rate(turn(1), 7, Rate::Up);
    assert_eq!(marks.of(turn(1), 7).map(|mark| (mark.rate, mark.away)), Some((Some(Rate::Up), false)), "a thumb up does not put it away");
    marks.rate(turn(1), 7, Rate::Up);
    assert_eq!(marks.of(turn(1), 7).and_then(|mark| mark.rate), None, "pressed again, it is taken back");
    marks.rate(turn(1), 7, Rate::Down);
    assert_eq!(marks.of(turn(1), 7).map(|mark| (mark.rate, mark.away)), Some((Some(Rate::Down), true)), "a thumb down puts it away as well");
    marks.rate(turn(1), 7, Rate::Up);
    assert!(marks.is_away(turn(1), 7), "a thumb up after it does not bring it back");
}

#[test]
fn what_a_file_keeps_is_what_was_put_away_or_rated_and_not_what_was_only_told_to_the_agent() {
    let mut marks = Marks::default();
    marks.sent(turn(1), 1);
    marks.put_away(turn(1), 2);
    marks.rate(turn(2), 3, Rate::Up);
    marks.rate(turn(2), 4, Rate::Down);
    let kept = marks.kept();
    assert_eq!(kept.iter().map(|mark| mark.finding).collect::<Vec<_>>(), vec![2, 3, 4], "a finding that was only told to the agent is not kept");
    let scratch = Scratch::new("kept-findings-round");
    let folder = scratch.create();
    save_in(folder, "s1", &kept, NOW).unwrap();
    assert_eq!(read_in(folder, "s1", NOW), kept, "the same marks come back, each for its turn");
    let text = std::fs::read_to_string(folder.join("s1.findings.json")).unwrap();
    assert!(!text.contains("sent"), "{text}");
    save_in(folder, "s1", &[], NOW).unwrap();
    assert!(!folder.join("s1.findings.json").exists(), "no marks, no file");
}

#[test]
fn a_file_that_is_old_of_another_session_or_unreadable_gives_no_marks() {
    let scratch = Scratch::new("kept-findings-ignored");
    let folder = scratch.create();
    let mut marks = Marks::default();
    marks.put_away(turn(1), 5);
    save_in(folder, "s1", &marks.kept(), NOW).unwrap();
    assert_eq!(read_in(folder, "s9", NOW), Vec::<Mark>::new(), "no file is the usual case");
    assert_eq!(read_in(folder, "s1", NOW + MOST_AGE_SECS).len(), 1, "on the last day that it is read");
    assert!(read_in(folder, "s1", NOW + MOST_AGE_SECS + 1).is_empty(), "a day later it is too old");
    // The file of one session under the name of another says whose it is, and is not taken.
    std::fs::copy(folder.join("s1.findings.json"), folder.join("s2.findings.json")).unwrap();
    assert!(read_in(folder, "s2", NOW).is_empty());
    // A file of another build, or that is no file of this kind, gives nothing.
    let text = std::fs::read_to_string(folder.join("s1.findings.json")).unwrap();
    std::fs::write(folder.join("s3.findings.json"), text.replace("\"version\":1", "\"version\":2").replace("\"s1\"", "\"s3\"")).unwrap();
    assert!(read_in(folder, "s3", NOW).is_empty());
    std::fs::write(folder.join("s4.findings.json"), b"{ \"marks\": [").unwrap();
    assert!(read_in(folder, "s4", NOW).is_empty());
    // A name that is no session's is no file.
    assert!(read_in(folder, "../s1", NOW).is_empty());
    assert!(read_in(folder, "", NOW).is_empty());
}

#[test]
fn a_file_that_is_too_big_or_whose_marks_keep_nothing_gives_no_marks() {
    let scratch = Scratch::new("kept-findings-hostile");
    let folder = scratch.create();
    std::fs::write(folder.join("big.findings.json"), vec![b' '; 300 * 1024]).unwrap();
    assert!(read_in(folder, "big", NOW).is_empty());
    let nothing = format!("{{\"version\":1,\"session\":\"s1\",\"at\":{NOW},\"marks\":[{{\"turn\":{{\"n\":1,\"fp\":2}},\"finding\":3}}]}}");
    std::fs::write(folder.join("s1.findings.json"), nothing).unwrap();
    assert!(read_in(folder, "s1", NOW).is_empty(), "a mark that put nothing away and rated nothing is nothing");
}

#[test]
fn the_marks_of_a_file_go_under_the_ones_made_now_and_do_not_replace_them() {
    let mut marks = Marks::default();
    marks.rate(turn(1), 7, Rate::Up);
    let mut filed = Marks::default();
    filed.put_away(turn(1), 7);
    filed.put_away(turn(1), 8);
    assert!(marks.take(filed.kept()));
    assert_eq!(marks.of(turn(1), 7).map(|mark| mark.away), Some(false), "what was done now wins over what the file says");
    assert!(marks.is_away(turn(1), 8));
    assert!(!marks.take(filed.kept()), "taken once, taking again adds nothing");
}

#[test]
fn a_thread_keeps_at_most_so_many_marks_and_the_oldest_go() {
    let mut marks = Marks::default();
    let most = MOST_MARKS as u64;
    for finding in 0..most + 50 {
        marks.put_away(turn(1), finding);
    }
    assert!(!marks.is_away(turn(1), 0), "the first went");
    assert!(marks.is_away(turn(1), most + 49), "the last stands");
    assert_eq!(marks.kept().len(), MOST_MARKS);
}
