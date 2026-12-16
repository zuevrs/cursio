//! A file that does not hold what the event said (`filed_output`): a file that is shorter than its event, empty, cut inside its last line, longer than told, or that cannot be opened
//! is never read, and the lines that a card already has are never let go of for it. Every folder is the test's own, but for the tests of what a window does with the event (`Event::Filed`),
//! which read the folder that the window reads.

use super::filed_output::{WINDOW, file_away, file_into, folder, keeps_the_lines, whole_in};
use super::*;
use crate::testkit::scratch::Scratch;
use std::path::Path;

fn out(text: impl Into<String>) -> Detail {
    Detail::Output(text.into())
}

/// `count` lines `line 0`, `line 1` and so on, each with its own break, as `file_into` writes them.
fn text_of(count: usize) -> String {
    (0..count).map(|at| format!("line {at}\n")).collect()
}

/// The same lines as the rows that a card sets.
fn rows_of(count: usize) -> Vec<Detail> {
    (0..count).map(|at| out(format!("line {at}"))).collect()
}

/// A file at `name` in `folder` with `text` in it, whatever `file_into` would have made of it: what a crash, another program or a full disk may leave at the name of a file that was made.
fn plant(folder: &Path, name: &str, text: impl AsRef<[u8]>) {
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(folder.join(name), text).unwrap();
}

const NAME: &str = "5a17000000000001.out";

#[test]
fn a_file_that_holds_what_the_event_said_is_read_with_the_lines_of_its_ends_in_their_places() {
    let scratch = Scratch::new("filed-short-whole");
    plant(scratch.path(), NAME, text_of(3000));
    let whole = whole_in(scratch.path(), NAME, 3000).expect("the file holds the 3,000 lines that were told");
    assert_eq!(whole.len(), WINDOW);
    // The first 500 lines, the count of the 1,001 between them and the last 1,499: lines 501 to 1501 are the ones that the card does not set.
    assert_eq!(&whole[..500], &rows_of(500)[..]);
    assert_eq!(whole[499], out("line 499"));
    assert_eq!(whole[500], Detail::Left(1001));
    assert_eq!(whole[501], out("line 1501"));
    assert_eq!(whole[WINDOW - 1], out("line 2999"));
    assert!(!whole.contains(&out("line 1000")), "line 1001 of 3,000 is in the middle, which a card sets none of");
}

#[test]
fn the_rows_at_the_edge_of_what_fits_a_card_are_the_lines_at_the_edge() {
    let scratch = Scratch::new("filed-short-edges");
    for (count, gap) in [(1999usize, None), (2000, None), (2001, Some(2usize)), (2002, Some(3))] {
        plant(scratch.path(), NAME, text_of(count));
        let whole = whole_in(scratch.path(), NAME, count).expect("it is read");
        match gap {
            // Where the lines fit, every one of them is a row and none is left out.
            None => assert_eq!(whole, rows_of(count), "{count} lines"),
            Some(gap) => {
                assert_eq!(whole.len(), WINDOW, "{count} lines");
                assert_eq!(whole[500], Detail::Left(gap), "{count} lines");
                assert_eq!(whole[499], out("line 499"));
                assert_eq!(whole[501], out(format!("line {}", count - 1499)));
                assert_eq!(whole.last(), Some(&out(format!("line {}", count - 1))));
            }
        }
    }
}

#[test]
fn a_file_of_fewer_lines_than_the_event_said_is_not_read() {
    let scratch = Scratch::new("filed-short-fewer");
    plant(scratch.path(), NAME, text_of(32));
    assert_eq!(whole_in(scratch.path(), NAME, 3000), None, "32 lines are no file of 3,000");
    assert_eq!(whole_in(scratch.path(), NAME, 33), None, "one line more than the file has");
    assert_eq!(whole_in(scratch.path(), NAME, 32), Some(rows_of(32)), "told as it is, it is read");
    // A file that was cut at the end of a line is a file of fewer lines, and its count says so.
    plant(scratch.path(), NAME, text_of(2999));
    assert_eq!(whole_in(scratch.path(), NAME, 3000), None);
}

#[test]
fn a_file_of_more_lines_than_the_event_said_is_not_read() {
    let scratch = Scratch::new("filed-short-more");
    plant(scratch.path(), NAME, text_of(32));
    assert_eq!(whole_in(scratch.path(), NAME, 31), None);
    assert_eq!(whole_in(scratch.path(), NAME, 0), None);
}

#[test]
fn an_empty_file_is_read_only_for_an_event_of_no_lines() {
    let scratch = Scratch::new("filed-short-empty");
    plant(scratch.path(), NAME, "");
    assert_eq!(whole_in(scratch.path(), NAME, 3000), None, "an empty file is no file of 3,000 lines");
    assert_eq!(whole_in(scratch.path(), NAME, 1), None);
    assert_eq!(whole_in(scratch.path(), NAME, 0), Some(Vec::new()), "a call that printed nothing has nothing in its file");
}

#[test]
fn a_file_that_stops_inside_a_line_is_not_read_and_the_breaks_of_a_line_are_one_break() {
    let scratch = Scratch::new("filed-short-breaks");
    plant(scratch.path(), NAME, "a\nb\nc");
    assert_eq!(whole_in(scratch.path(), NAME, 3), None, "the last line has no break: it may be cut");
    assert_eq!(whole_in(scratch.path(), NAME, 2), None, "and two whole lines are not the file either");
    plant(scratch.path(), NAME, "a\r\nb\r\n");
    assert_eq!(whole_in(scratch.path(), NAME, 2), Some(vec![out("a"), out("b")]), "a break of two bytes is one break and the carriage return is no part of the line");
    plant(scratch.path(), NAME, "a\r\nb\r");
    assert_eq!(whole_in(scratch.path(), NAME, 2), None, "a carriage return alone ends nothing");
    plant(scratch.path(), NAME, "a\n\nb\n");
    assert_eq!(whole_in(scratch.path(), NAME, 3), Some(vec![out("a"), out(""), out("b")]), "an empty line is a line, and is counted");
}

#[test]
fn a_file_that_is_not_there_or_cannot_be_opened_is_not_read() {
    let scratch = Scratch::new("filed-short-away");
    let folder = scratch.create();
    assert_eq!(whole_in(folder, NAME, 3), None, "nothing is at the name");
    // A folder at the name is not a file of this kind (opening it works on a Mac and reading it does not).
    std::fs::create_dir(folder.join(NAME)).unwrap();
    assert_eq!(whole_in(folder, NAME, 3), None);
    std::fs::remove_dir(folder.join(NAME)).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        plant(folder, NAME, text_of(3));
        std::fs::set_permissions(folder.join(NAME), std::fs::Permissions::from_mode(0o000)).unwrap();
        // A program that is allowed to read anything (root) is not the one that is being tested.
        if std::fs::File::open(folder.join(NAME)).is_err() {
            assert_eq!(whole_in(folder, NAME, 3), None, "a file that is shut is not read, and what the card has is the card's");
        }
        std::fs::set_permissions(folder.join(NAME), std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(whole_in(folder, NAME, 3), Some(rows_of(3)), "opened again, it is read");
    }
}

#[test]
fn a_file_that_is_too_long_to_be_read_through_is_read_at_its_ends_and_not_where_it_is_cut() {
    let scratch = Scratch::new("filed-short-long");
    let lines: Vec<Detail> = (0..30_000).map(|at| out(format!("line {at} {}", "x".repeat(90)))).collect();
    let (name, told) = file_into(scratch.path(), &lines).expect("it is filed");
    let path = scratch.path().join(&name);
    let length = std::fs::metadata(&path).unwrap().len();
    assert!(length > 2 * 1024 * 1024, "the file is read at its two ends only");
    let whole = whole_in(scratch.path(), &name, told).expect("a whole file is read");
    assert_eq!(whole.len(), WINDOW);
    assert_eq!(whole[0], lines[0]);
    assert_eq!(whole[WINDOW - 1], lines[29_999]);
    // The same file with its last line cut in two is not the file that was filed.
    std::fs::OpenOptions::new().write(true).open(&path).unwrap().set_len(length - 3).unwrap();
    assert_eq!(whole_in(scratch.path(), &name, told), None);
    // Filed again, it is made whole (a file that is not the length of its text is written again), and an event that says fewer lines than the two ends hold is not for it.
    assert_eq!(file_into(scratch.path(), &lines), Some((name.clone(), told)));
    assert_eq!(std::fs::metadata(&path).unwrap().len(), length);
    assert!(whole_in(scratch.path(), &name, told).is_some());
    assert_eq!(whole_in(scratch.path(), &name, 100), None);
}

// ---- what a window keeps -------------------------------------------------------------------------------------------------------

/// A call that printed `total` lines, as a window is told of it: how it ended, and the part that one event holds, which is the first 60 lines, how many are between and the last 180.
fn told_part(log: &mut ChatLog, total: usize) {
    let lines = rows_of(total);
    log.apply(Event::ToolBegan { id: "c1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    log.apply(Event::ToolEnded { id: "c1".into(), title: "cargo test".into(), ok: true, details: vec![lines[0].clone(), Detail::Left(total - 2), lines[total - 1].clone()], stopped: false });
    let mut told: Vec<Detail> = lines[..60].to_vec();
    told.push(Detail::Left(total - 240));
    told.extend_from_slice(&lines[total - 180..]);
    log.apply(Event::Output { id: "c1".into(), lines: told });
}

fn whole_of_call(log: &ChatLog) -> Vec<Detail> {
    let Some(Item::Tool(tool)) = log.items.first() else { panic!("{:?}", log.items) };
    tool.whole.clone()
}

/// What the file of `count` lines of this test's own holds, made as the program makes it, and its name.
fn filed(tag: &str, count: usize) -> String {
    let lines: Vec<Detail> = (0..count).map(|at| out(format!("line {at} {tag}"))).collect();
    file_away(&lines).expect("it is filed").0
}

#[test]
fn a_file_of_32_lines_told_as_3000_leaves_the_part_that_the_card_has() {
    let mut log = ChatLog::default();
    told_part(&mut log, 3000);
    let told = whole_of_call(&log);
    assert_eq!(told.len(), 60 + 1 + 180);
    log.apply(Event::Filed { id: "c1".into(), name: filed("shorter", 32), lines: 3000 });
    assert_eq!(whole_of_call(&log), told, "32 lines do not take the place of the 240 that the card has");
}

#[test]
fn an_empty_file_told_as_3000_leaves_the_part_that_the_card_has() {
    let mut log = ChatLog::default();
    told_part(&mut log, 3000);
    let told = whole_of_call(&log);
    plant(&folder(), "5a17000000000002.out", "");
    log.apply(Event::Filed { id: "c1".into(), name: "5a17000000000002.out".into(), lines: 3000 });
    assert_eq!(whole_of_call(&log), told);
    assert_eq!(count_lines(&whole_of_call(&log)), (240, 2760), "the card says what it holds of what was printed");
}

#[test]
fn a_file_that_is_not_there_or_is_cut_leaves_the_part_that_the_card_has() {
    let mut log = ChatLog::default();
    told_part(&mut log, 3000);
    let told = whole_of_call(&log);
    log.apply(Event::Filed { id: "c1".into(), name: "5a17000000000003.out".into(), lines: 3000 });
    assert_eq!(whole_of_call(&log), told, "no file at the name");
    plant(&folder(), "5a17000000000004.out", "line 0\nline 1\nline 2");
    log.apply(Event::Filed { id: "c1".into(), name: "5a17000000000004.out".into(), lines: 3 });
    assert_eq!(whole_of_call(&log), told, "a file cut inside its last line says nothing that is true");
}

#[test]
fn a_file_that_holds_what_was_told_takes_the_place_of_the_part_and_a_worse_one_that_comes_after_does_not() {
    let mut log = ChatLog::default();
    told_part(&mut log, 3000);
    let lines: Vec<Detail> = (0..3000).map(|at| out(format!("line {at}"))).collect();
    let (name, held) = file_away(&lines).expect("it is filed");
    log.apply(Event::Filed { id: "c1".into(), name, lines: held });
    let whole = whole_of_call(&log);
    assert_eq!(whole.len(), WINDOW);
    assert_eq!(whole[500], Detail::Left(1001));
    // The event is told again, as it is to a window that comes later, and the file that it names then holds less than it says: what was read stays.
    log.apply(Event::Filed { id: "c1".into(), name: filed("cut-later", 32), lines: 3000 });
    assert_eq!(whole_of_call(&log), whole, "what was read stays");
    log.apply(Event::Filed { id: "c1".into(), name: "5a17000000000005.out".into(), lines: 3000 });
    assert_eq!(whole_of_call(&log), whole, "so does it when the file is gone");
}

#[test]
fn a_card_is_given_a_file_only_when_it_sets_no_fewer_lines_than_it_has() {
    let part = |kept: usize, left: usize| {
        let mut rows = rows_of(kept);
        rows.insert(kept / 2, Detail::Left(left));
        rows
    };
    assert!(keeps_the_lines(&part(240, 2760), &part(1999, 1001)));
    assert!(keeps_the_lines(&part(240, 2760), &rows_of(240)), "the same count of lines, and nothing between them");
    assert!(keeps_the_lines(&[], &[]), "nothing to lose");
    assert!(keeps_the_lines(&[], &rows_of(3)));
    assert!(!keeps_the_lines(&part(240, 2760), &rows_of(32)));
    assert!(!keeps_the_lines(&part(240, 2760), &[]));
    assert!(!keeps_the_lines(&part(1999, 1001), &part(240, 2760)), "rows that were read are not taken for the part that was told");
}
