//! The lines that a card leaves out between its first lines and its last (`filed_output::Place`): they are read from their file a page at a time, by their numbers, and put into the card where
//! they belong. What is read is bounded, a file that is not what the event named gives nothing, and a result that comes after the card has changed is let go of.

use super::filed_output::{MIDDLE_MOST, MIDDLE_PAGE, Place, WINDOW, file_away, folder, read_lines_in, whole_in};
use super::*;
use crate::testkit::scratch::Scratch;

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

/// The rows of the lines `from..to` of what `rows_of` makes.
fn rows_between(from: usize, to: usize) -> Vec<Detail> {
    (from..to).map(|at| out(format!("line {at}"))).collect()
}

const NAME: &str = "5a17000000000101.out";

/// A file of `count` lines in the scratch folder, the rows that a card sets of it, and the place of the row that says how many it leaves out.
fn card_of(scratch: &Scratch, count: usize) -> (Vec<Detail>, Place) {
    std::fs::create_dir_all(scratch.path()).unwrap();
    std::fs::write(scratch.path().join(NAME), text_of(count)).unwrap();
    let whole = whole_in(scratch.path(), NAME, count).expect("the file is read");
    let place = Place::of(0, NAME, count, &whole).expect("the card leaves lines out");
    (whole, place)
}

// ---- the read of lines by their numbers ----------------------------------------------------------------------------------------

#[test]
fn the_lines_that_a_card_leaves_out_are_read_by_their_numbers_and_line_1001_of_3000_is_one_of_them() {
    let scratch = Scratch::new("filed-middle-read");
    std::fs::create_dir_all(scratch.path()).unwrap();
    std::fs::write(scratch.path().join(NAME), text_of(3000)).unwrap();
    // The card leaves out lines 501 to 1501, which are the numbers 500 to 1500 from 0: the last that it leaves out is the one before the 1,499 that it sets at its end.
    let read = read_lines_in(scratch.path(), NAME, 500, 1001, Some(1499)).expect("the file holds them");
    assert_eq!(read.len(), 1001);
    assert_eq!(read, rows_between(500, 1501));
    assert_eq!(read[500], out("line 1000"), "line 1001 of 3,000 is the middle one");
    // Pages that follow each other leave no line out and read none twice.
    let first = read_lines_in(scratch.path(), NAME, 500, 400, None).expect("a page");
    let second = read_lines_in(scratch.path(), NAME, 900, 601, Some(1499)).expect("the page after it");
    assert_eq!([first, second].concat(), read);
}

#[test]
fn lines_that_the_file_does_not_hold_are_not_read_and_a_file_that_is_not_there_gives_nothing() {
    let scratch = Scratch::new("filed-middle-short");
    std::fs::create_dir_all(scratch.path()).unwrap();
    assert_eq!(read_lines_in(scratch.path(), NAME, 0, 3, None), None, "no file at the name");
    std::fs::write(scratch.path().join(NAME), text_of(32)).unwrap();
    assert_eq!(read_lines_in(scratch.path(), NAME, 500, 10, None), None, "a file of 32 lines has no line 501");
    assert_eq!(read_lines_in(scratch.path(), NAME, 30, 5, None), None, "a page that goes past the end is not a page of it");
    assert_eq!(read_lines_in(scratch.path(), NAME, 30, 2, None), Some(rows_between(30, 32)), "one that ends with the last line is");
    assert_eq!(read_lines_in(scratch.path(), NAME, 0, 0, None), None, "nothing is asked of it");
    assert_eq!(read_lines_in(scratch.path(), "../not-a-name", 0, 1, None), None, "a name that was not made here is not opened");
    std::fs::remove_file(scratch.path().join(NAME)).unwrap();
    std::fs::create_dir(scratch.path().join(NAME)).unwrap();
    assert_eq!(read_lines_in(scratch.path(), NAME, 0, 1, None), None, "a folder is no file");
}

#[test]
fn a_line_that_stops_inside_itself_is_no_line_and_a_break_of_two_bytes_is_one_break() {
    let scratch = Scratch::new("filed-middle-breaks");
    std::fs::create_dir_all(scratch.path()).unwrap();
    std::fs::write(scratch.path().join(NAME), "a\nb\nc").unwrap();
    assert_eq!(read_lines_in(scratch.path(), NAME, 0, 2, None), Some(vec![out("a"), out("b")]));
    assert_eq!(read_lines_in(scratch.path(), NAME, 1, 2, None), None, "the last line has no break: it may be cut");
    std::fs::write(scratch.path().join(NAME), "a\r\nb\r\n\nc\n").unwrap();
    assert_eq!(read_lines_in(scratch.path(), NAME, 0, 4, None), Some(vec![out("a"), out("b"), out(""), out("c")]), "a carriage return before a break is part of it, an empty line is a line");
}

#[test]
fn the_last_page_of_the_gap_is_read_only_where_the_rest_of_the_file_is_the_lines_that_follow_it() {
    let scratch = Scratch::new("filed-middle-after");
    std::fs::create_dir_all(scratch.path()).unwrap();
    let file = scratch.path().join(NAME);
    std::fs::write(&file, text_of(3000)).unwrap();
    let last = |after: usize| read_lines_in(scratch.path(), NAME, 500, 1001, Some(after));
    assert!(last(1499).is_some(), "as many lines follow as the card sets");
    assert_eq!(last(1498), None, "one line more than the card sets");
    assert_eq!(last(1500), None, "one line less");
    std::fs::write(&file, text_of(3001)).unwrap();
    assert_eq!(last(1499), None, "a file that has grown has lines that the card does not set");
    let cut = text_of(3000);
    std::fs::write(&file, &cut[..cut.len() - 3]).unwrap();
    assert_eq!(last(1499), None, "a file that is cut inside its last line");
    // A page that is not the last is no look at the end of the file.
    assert_eq!(read_lines_in(scratch.path(), NAME, 500, 400, None), Some(rows_between(500, 900)));
}

#[test]
fn a_line_that_no_file_made_here_has_is_not_read_and_a_page_stops_at_the_bytes_that_one_read_keeps() {
    let scratch = Scratch::new("filed-middle-bounds");
    std::fs::create_dir_all(scratch.path()).unwrap();
    let file = scratch.path().join(NAME);
    // A line that does not end in 64 KiB.
    std::fs::write(&file, format!("a\n{}\nc\n", "x".repeat(70 * 1024))).unwrap();
    assert_eq!(read_lines_in(scratch.path(), NAME, 0, 1, None), Some(vec![out("a")]));
    assert_eq!(read_lines_in(scratch.path(), NAME, 1, 1, None), None);
    assert_eq!(read_lines_in(scratch.path(), NAME, 0, 3, None), None, "and a page that holds it is not read");
    // Lines of 4,000 bytes, as the lines of pictures may be: 1,500 of them are more than a read keeps, so the page is shorter than was asked and is the first lines of it.
    let line = "y".repeat(4000);
    std::fs::write(&file, format!("{line}\n").repeat(1500)).unwrap();
    let page = read_lines_in(scratch.path(), NAME, 0, 1500, None).expect("a page");
    assert!(page.len() < 1500 && page.len() >= 1000, "{} lines", page.len());
    assert!(page.iter().all(|row| *row == out(line.clone())));
}

// ---- where the lines go -----------------------------------------------------------------------------------------------------

#[test]
fn what_one_press_reads_is_the_rest_where_that_is_short_and_a_page_where_it_is_not_and_none_once_a_card_is_given_the_most() {
    let scratch = Scratch::new("filed-middle-page");
    let page = |count: usize| card_of(&scratch, count).1.page();
    assert_eq!(page(3000), 1001, "the middle of three thousand lines is one press");
    assert_eq!(page(2001), 2);
    assert_eq!(page(MIDDLE_PAGE + MIDDLE_PAGE / 2 + WINDOW - 1), MIDDLE_PAGE + MIDDLE_PAGE / 2, "a rest of a page and a half is read whole");
    assert_eq!(page(MIDDLE_PAGE + MIDDLE_PAGE / 2 + WINDOW), MIDDLE_PAGE, "a longer rest is read by the page");
    // A long output is given pages till the card has `MIDDLE_MOST` of its middle, and then no more.
    let (mut whole, mut place) = card_of(&scratch, 10_000);
    let mut pages = 0;
    while let Some(ask) = place.ask() {
        let read = ask.read_in(scratch.path());
        assert!(place.spread(&ask, &mut whole, read));
        pages += 1;
        assert!(pages < 10, "it ends");
    }
    assert_eq!(pages, 2);
    assert_eq!(place.given(), MIDDLE_MOST);
    assert_eq!(place.page(), 0);
    assert!(!place.lost(), "a card that has all it can hold is not a card whose file is lost");
    assert_eq!(whole.len(), WINDOW + MIDDLE_MOST, "a card never sets more than twice what it was opened to");
}

#[test]
fn a_press_puts_the_lines_where_they_belong_and_the_rows_of_the_card_are_the_lines_of_the_file_in_their_order() {
    let scratch = Scratch::new("filed-middle-order");
    let (mut whole, mut place) = card_of(&scratch, 3000);
    assert_eq!(whole.len(), WINDOW);
    assert!(!whole.contains(&out("line 1000")));
    let ask = place.ask().expect("there is a gap to read");
    let read = ask.read_in(scratch.path());
    assert!(place.spread(&ask, &mut whole, read));
    // The card holds every line of the output, in its order, and says no line is left out.
    assert_eq!(whole, rows_of(3000));
    assert_eq!(whole[1000], out("line 1000"));
    assert_eq!(count_lines(&whole), (3000, 0));
    assert_eq!(place.ask(), None);
    assert_eq!(place.given(), 1001);
}

#[test]
fn a_long_output_is_given_its_middle_a_page_at_a_time_with_the_rest_still_counted_and_in_its_place() {
    let scratch = Scratch::new("filed-middle-pages");
    let (mut whole, mut place) = card_of(&scratch, 10_000);
    // The first 500 lines, the gap of 8,001 and the last 1,499.
    assert_eq!(whole[500], Detail::Left(8001));
    let ask = place.ask().expect("a page");
    let read = ask.read_in(scratch.path());
    assert!(place.spread(&ask, &mut whole, read));
    assert_eq!(whole.len(), WINDOW + MIDDLE_PAGE);
    assert_eq!(&whole[..1500], &rows_of(1500)[..], "the lines come after the first ones and before the gap");
    assert_eq!(whole[1500], Detail::Left(7001), "and what is left is still counted");
    assert_eq!(whole[1501], out("line 8501"), "the last lines have not moved");
    assert_eq!(whole.last(), Some(&out("line 9999")));
    assert_eq!(count_lines(&whole), (2999, 7001), "the lines that are set and the lines that are not");
}

#[test]
fn a_read_that_comes_after_the_card_has_changed_is_let_go_of() {
    let scratch = Scratch::new("filed-middle-stale");
    let (whole, place) = card_of(&scratch, 10_000);
    let ask = place.ask().expect("a page");
    let read = ask.read_in(scratch.path());
    // The same press answered twice: the second answer finds the place where the first left it.
    let (mut one, mut place_one) = (whole.clone(), place.clone());
    assert!(place_one.spread(&ask, &mut one, read.clone()));
    let held = one.clone();
    assert!(!place_one.spread(&ask, &mut one, read.clone()));
    assert_eq!(one, held);
    // A card whose row of the gap is not what was asked about: it says another count, or it is not there.
    let (mut other, mut place_other) = (whole.clone(), place.clone());
    other[500] = Detail::Left(7);
    assert!(!place_other.spread(&ask, &mut other, read.clone()));
    assert_eq!(other[500], Detail::Left(7));
    other.truncate(100);
    assert!(!place_other.spread(&ask, &mut other, read));
    assert_eq!(place_other, place, "and the place is as it was");
}

#[test]
fn a_read_that_gives_nothing_or_more_than_was_asked_loses_the_file_and_leaves_the_card_as_it_was() {
    let scratch = Scratch::new("filed-middle-lost");
    let (whole, place) = card_of(&scratch, 10_000);
    let ask = place.ask().expect("a page");
    for (what, read) in [("nothing", None), ("no line", Some(Vec::new())), ("more lines than were asked", Some(rows_of(MIDDLE_PAGE + 1)))] {
        let (mut card, mut lost) = (whole.clone(), place.clone());
        assert!(lost.spread(&ask, &mut card, read), "{what}: the place is marked");
        assert!(lost.lost(), "{what}");
        assert_eq!((lost.page(), lost.ask(), lost.given()), (0, None, 0), "{what}");
        assert_eq!(card, whole, "{what}: what the card had stays");
    }
}

// ---- what a Thread does with them ---------------------------------------------------------------------------------------------

/// A call that printed `total` lines, as a Thread is told of it: how it ended, the part that fits one event, and the file that holds them all.
fn told_call(log: &mut ChatLog, total: usize, tag: &str) -> String {
    let lines: Vec<Detail> = (0..total).map(|at| out(format!("line {at} {tag}"))).collect();
    log.apply(Event::ToolBegan { id: "c1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    log.apply(Event::ToolEnded { id: "c1".into(), title: "cargo test".into(), ok: true, details: vec![lines[0].clone(), Detail::Left(total - 2), lines[total - 1].clone()], stopped: false });
    let mut told: Vec<Detail> = lines[..60].to_vec();
    told.push(Detail::Left(total - 240));
    told.extend_from_slice(&lines[total - 180..]);
    log.apply(Event::Output { id: "c1".into(), lines: told });
    let (name, held) = file_away(&lines).expect("it is filed");
    log.apply(Event::Filed { id: "c1".into(), name: name.clone(), lines: held });
    name
}

fn whole_of_call(log: &ChatLog) -> Vec<Detail> {
    let Some(Item::Tool(tool)) = log.items.first() else { panic!("{:?}", log.items) };
    tool.whole.clone()
}

#[test]
fn a_thread_gives_the_middle_of_a_call_to_its_card_and_the_card_then_says_that_it_holds_all_of_it() {
    let mut log = ChatLog::default();
    let name = told_call(&mut log, 3000, "whole");
    assert_eq!(count_lines(&whole_of_call(&log)), (1999, 1001));
    let ask = log.middle_ask("c1").expect("the card has a way to the lines that it leaves out");
    let read = ask.read();
    assert!(log.middle_given("c1", &ask, read));
    let whole = whole_of_call(&log);
    assert_eq!(count_lines(&whole), (3000, 0));
    assert_eq!(whole[1000], out("line 1000 whole"), "line 1001 of 3,000");
    assert_eq!(log.middle_ask("c1"), None, "and there is none left to read");
    // The event is told again, as it is to a window that is opened later, and the lines that the card has are not let go of for it.
    log.apply(Event::Filed { id: "c1".into(), name, lines: 3000 });
    assert_eq!(whole_of_call(&log), whole);
    assert_eq!(log.middle_ask("c1"), None);
}

#[test]
fn a_call_that_fits_its_card_has_no_way_to_more_and_a_call_that_is_told_again_or_ends_again_has_none_until_it_is_filed_again() {
    let mut log = ChatLog::default();
    log.apply(Event::ToolBegan { id: "c1".into(), title: "ls".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    log.apply(Event::ToolEnded { id: "c1".into(), title: "ls".into(), ok: true, details: rows_of(1500), stopped: false });
    let lines = rows_of(1500);
    let (name, held) = file_away(&lines).expect("it is filed");
    log.apply(Event::Filed { id: "c1".into(), name, lines: held });
    assert_eq!(log.middle_ask("c1"), None, "all 1,500 lines are rows of the card");
    let mut log = ChatLog::default();
    let name = told_call(&mut log, 3000, "again");
    assert!(log.middle_ask("c1").is_some());
    log.apply(Event::Output { id: "c1".into(), lines: rows_of(5) });
    assert_eq!(log.middle_ask("c1"), None, "what the card holds is what was told, and not what the file gave");
    log.apply(Event::Filed { id: "c1".into(), name: name.clone(), lines: 3000 });
    assert!(log.middle_ask("c1").is_some());
    log.apply(Event::ToolEnded { id: "c1".into(), title: "cargo test".into(), ok: true, details: rows_of(3), stopped: false });
    assert_eq!(log.middle_ask("c1"), None);
    log.apply(Event::Filed { id: "c1".into(), name, lines: 3000 });
    log.apply(Event::Reset);
    assert_eq!(log.middle_ask("c1"), None);
}

#[test]
fn a_file_that_has_gone_when_the_lines_are_asked_for_leaves_the_card_as_it_was_and_the_way_to_them_is_not_offered_again() {
    let mut log = ChatLog::default();
    let name = told_call(&mut log, 3000, "gone");
    let before = whole_of_call(&log);
    let ask = log.middle_ask("c1").expect("a way");
    std::fs::remove_file(folder().join(&name)).unwrap();
    let read = ask.read();
    assert_eq!(read, None);
    assert!(log.middle_given("c1", &ask, read), "the card is changed, for it says that the lines are lost");
    assert_eq!(whole_of_call(&log), before);
    assert_eq!(log.middle_ask("c1"), None);
    assert!(log.filed.get("c1").is_some_and(Place::lost));
}

#[test]
fn a_thread_keeps_the_way_to_the_lines_of_its_latest_calls_and_lets_the_oldest_go() {
    let scratch = Scratch::new("filed-middle-latest");
    let (whole, _) = card_of(&scratch, 3000);
    let place_at = |item: usize| Place::of(item, NAME, 3000, &whole).expect("the card leaves lines out");
    let mut log = ChatLog::default();
    // The calls are the items 10, 11 and so on: the most that a log keeps are held, and the call that comes next takes the place of the oldest.
    let most = MOST_FILED_CALLS;
    for item in 10..10 + most {
        log.keep_place(format!("c{item}"), Some(place_at(item)));
    }
    assert_eq!(log.filed.len(), most);
    log.keep_place("later".into(), Some(place_at(10 + most)));
    assert_eq!(log.filed.len(), most);
    assert!(log.filed.contains_key("later") && !log.filed.contains_key("c10") && log.filed.contains_key("c11"));
    // A call older than all that are kept has none, and a call that is kept is told again in its own place.
    log.keep_place("earlier".into(), Some(place_at(3)));
    assert!(!log.filed.contains_key("earlier") && log.filed.len() == most);
    log.keep_place("c12".into(), Some(place_at(12)));
    assert!(log.filed.contains_key("c12") && log.filed.len() == most);
    // And a call that has no place any more loses it.
    log.keep_place("c12".into(), None);
    assert!(!log.filed.contains_key("c12") && log.filed.len() == most - 1);
}

#[test]
fn a_press_that_is_answered_twice_puts_its_lines_in_once() {
    let mut log = ChatLog::default();
    told_call(&mut log, 10_000, "twice");
    let first = log.middle_ask("c1").expect("a way");
    let second = log.middle_ask("c1").expect("the same way, pressed again before it was read");
    assert_eq!(first, second);
    let (read_first, read_second) = (first.read(), second.read());
    assert!(log.middle_given("c1", &first, read_first));
    let held = whole_of_call(&log);
    assert!(!log.middle_given("c1", &second, read_second));
    assert_eq!(whole_of_call(&log), held);
    // The next press is asked of the place as it is now.
    let next = log.middle_ask("c1").expect("the page after it");
    assert_ne!(next, first);
    let read = next.read();
    assert!(log.middle_given("c1", &next, read));
    assert_eq!(whole_of_call(&log).len(), WINDOW + MIDDLE_MOST);
}
