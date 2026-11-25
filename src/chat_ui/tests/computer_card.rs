//! The model of the card of the windows that the agent looks at (`chat_ui::computer_card`, his A1105): which picture is of which window, what stands in front, how many and for how long. Pure:
//! the card is given the time, so no test waits for it. `window_tests/computer_card.rs` is what the Thread draws of it.

use crate::acp::Detail;
use crate::chat::{ChatLog, Event, How};
use crate::chat_tools::{SCREENSHOT, SCREENSHOT_FULL};
use crate::chat_ui::computer_card::{Card, FRAME_LIFE, MOST_FRAMES, Of, of_call};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const SHOT: &str = "mcp__cursio__screen_screenshot";

fn of(key: &str, caption: &str) -> Of {
    Of { key: key.into(), caption: caption.into() }
}

fn file(name: &str) -> PathBuf {
    PathBuf::from(format!("/tmp/shots/{name}.png"))
}

/// The keys of the frames of a card, the one in front first.
fn keys(card: &Card) -> Vec<&str> {
    card.frames().iter().map(|frame| frame.of.key.as_str()).collect()
}

/// The pictures of the frames of a card, by the name of their file, the one in front first.
fn pictures(card: &Card) -> Vec<String> {
    card.frames().iter().map(|frame| frame.picture.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()).collect()
}

#[test]
fn a_picture_that_a_call_brought_is_a_frame_under_the_words_of_its_window() {
    let (mut card, now) = (Card::default(), Instant::now());
    assert!(card.frames().is_empty(), "a card that was given no picture has no frame");
    assert!(card.feed("c1", of("w:12", "Window 12"), file("a"), now), "a picture changes the card");
    assert_eq!(card.frames().len(), 1);
    assert_eq!(card.frames()[0].of, of("w:12", "Window 12"));
    assert_eq!(card.frames()[0].picture, file("a"));
}

#[test]
fn a_new_picture_of_a_window_takes_the_place_of_its_frame_and_goes_to_the_front() {
    let (mut card, now) = (Card::default(), Instant::now());
    card.feed("c1", of("w:1", "Window 1"), file("a1"), now);
    card.feed("c2", of("w:2", "Window 2"), file("b1"), now);
    assert_eq!(keys(&card), ["w:2", "w:1"], "the window looked at last stands in front");
    assert!(card.feed("c3", of("w:1", "Window 1"), file("a2"), now), "a new picture changes the card");
    assert_eq!(keys(&card), ["w:1", "w:2"], "the first window is in front again, and has one frame and not two");
    assert_eq!(pictures(&card), ["a2", "b1"], "its frame holds the new picture, and the picture that it had is gone");
}

#[test]
fn the_frames_stand_in_the_order_the_windows_were_looked_at_last_the_newest_in_front() {
    let (mut card, now) = (Card::default(), Instant::now());
    for (call, key) in [("c1", "w:1"), ("c2", "w:2"), ("c3", "w:3")] {
        card.feed(call, of(key, key), file(call), now);
    }
    assert_eq!(keys(&card), ["w:3", "w:2", "w:1"]);
    card.feed("c4", of("w:2", "w:2"), file("c4"), now);
    assert_eq!(keys(&card), ["w:2", "w:3", "w:1"], "a window that is looked at again comes to the front and the others keep their order");
}

#[test]
fn the_card_holds_four_windows_and_a_fifth_takes_the_place_of_the_one_looked_at_longest_ago() {
    assert_eq!(MOST_FRAMES, 4, "four windows at most");
    let (mut card, now) = (Card::default(), Instant::now());
    for number in 1..=5 {
        card.feed(&format!("c{number}"), of(&format!("w:{number}"), "a window"), file(&format!("p{number}")), now);
    }
    assert_eq!(keys(&card), ["w:5", "w:4", "w:3", "w:2"], "the first window went, and the other four stand newest first");
    card.feed("c6", of("w:3", "a window"), file("p6"), now);
    assert_eq!(keys(&card), ["w:3", "w:5", "w:4", "w:2"], "a window that the card holds does not push another out when it is looked at again");
}

#[test]
fn a_frame_goes_when_its_window_has_had_no_new_picture_for_thirty_seconds_and_a_new_picture_keeps_it() {
    assert_eq!(FRAME_LIFE, Duration::from_secs(30), "half a minute");
    let (mut card, start) = (Card::default(), Instant::now());
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    card.feed("c1", of("w:1", "Window 1"), file("a1"), at(0));
    card.feed("c2", of("w:2", "Window 2"), file("b1"), at(20));
    // The first window gets a new picture at 25 seconds: its half minute begins again there.
    card.feed("c3", of("w:1", "Window 1"), file("a2"), at(25));
    assert!(!card.expire(at(30)), "nothing is older than half a minute at 30 seconds");
    assert_eq!(keys(&card), ["w:1", "w:2"]);
    assert!(card.expire(at(51)), "the second window was last looked at 31 seconds before");
    assert_eq!(keys(&card), ["w:1"], "the first window was looked at 26 seconds before and stays");
    assert!(!card.expire(at(55)), "and it is not older than half a minute at 55 seconds");
    assert!(card.expire(at(56)), "it is older at 56");
    assert!(card.frames().is_empty(), "a card with no frame left is no card");
}

#[test]
fn the_end_of_a_turn_clears_the_card() {
    let (mut card, now) = (Card::default(), Instant::now());
    card.feed("c1", of("w:1", "Window 1"), file("a"), now);
    card.feed("c2", of("w:2", "Window 2"), file("b"), now);
    assert!(card.end_turn(), "there was a card");
    assert!(card.frames().is_empty(), "nothing of the turn is kept");
    assert!(!card.end_turn(), "and a second end has nothing to clear");
    assert!(card.feed("c9", of("w:1", "Window 1"), file("c"), now), "the next turn's first picture is a frame again");
    assert_eq!(keys(&card), ["w:1"]);
}

#[test]
fn closing_the_card_hides_it_until_the_next_picture_and_then_it_holds_that_picture_alone() {
    let (mut card, now) = (Card::default(), Instant::now());
    card.feed("c1", of("w:1", "Window 1"), file("a"), now);
    card.feed("c2", of("w:2", "Window 2"), file("b"), now);
    assert!(card.dismiss(), "there was a card to close");
    assert!(card.frames().is_empty(), "closed: no frame");
    assert!(!card.dismiss(), "and nothing to close twice");
    // The log is read again and tells the pictures that it told before: they are not new, and the card stays closed.
    assert!(!card.feed("c1", of("w:1", "Window 1"), file("a"), now));
    assert!(!card.feed("c2", of("w:2", "Window 2"), file("b"), now));
    assert!(card.frames().is_empty(), "the pictures that were closed away do not bring the card back");
    // A new picture does, and what was closed does not come with it.
    assert!(card.feed("c3", of("w:2", "Window 2"), file("b2"), now), "a new picture changes the card");
    assert_eq!(keys(&card), ["w:2"]);
    assert_eq!(pictures(&card), ["b2"]);
}

#[test]
fn a_picture_that_was_taken_in_before_changes_nothing_and_moves_no_frame() {
    let (mut card, now) = (Card::default(), Instant::now());
    card.feed("c1", of("w:1", "Window 1"), file("a"), now);
    card.feed("c2", of("w:2", "Window 2"), file("b"), now);
    assert!(!card.feed("c1", of("w:1", "Window 1"), file("a"), now), "the log tells the first call again: it is not a new picture");
    assert_eq!(keys(&card), ["w:2", "w:1"], "and the window of that call does not come to the front");
}

#[test]
fn a_call_that_names_a_window_by_its_number_is_that_window_whatever_else_it_names() {
    let first = of_call(SHOT, Some("window: 12"));
    assert_eq!(first.caption, "Window 12", "the number is all that the call says of the window");
    assert_eq!(first, of_call("Tool: cursio/screen_screenshot", Some("window: 12, zoom: 2")), "one window, whichever words an agent has for the tool and whatever else the call gives");
    assert_ne!(first.key, of_call(SHOT, Some("window: 13")).key, "another number is another window");
    assert_eq!(first, of_call(SHOT, Some("app: Safari, window: 12")), "a number wins over an app: the tools of the screen take the window and leave the app");
}

#[test]
fn a_window_that_the_call_gives_by_a_word_is_told_by_that_word() {
    let notes = of_call(SHOT, Some("window: Notes"));
    assert_eq!(notes.caption, "Notes");
    assert_ne!(notes.key, of_call(SHOT, Some("window: Mail")).key);
}

#[test]
fn a_call_that_names_an_app_is_the_front_window_of_that_app_told_by_its_name_alone() {
    let safari = of_call(SHOT, Some("app: Safari"));
    assert_eq!(safari.caption, "Safari", "no title is told: the call never says one");
    assert_eq!(safari.key, of_call(SHOT, Some("app: safari")).key, "an app is the same app in any case");
    assert_ne!(safari.key, of_call(SHOT, Some("app: Mail")).key);
    assert_ne!(safari.key, of_call(SHOT, Some("window: 12")).key, "and an app is not a window that has a number");
}

#[test]
fn a_call_that_names_no_window_is_one_frame_for_the_whole_call_under_the_note_of_its_row() {
    let full = of_call(SHOT, None);
    assert_eq!(full.caption, tr!(SCREENSHOT_FULL), "the row says `(full)` of a picture of what the call did not name");
    assert_eq!(full, of_call(SHOT, Some("")), "an empty line of what it was given names nothing");
    assert_eq!(full, of_call(SHOT, Some("x: 40, y: 60")), "a place is no window");
    assert_ne!(full.key, of_call("mcp__cursio__screen_zoom", None).key, "another call is another frame");
    assert_ne!(full.key, of_call(SHOT, Some("window: 12")).key);
    let region = of_call(SHOT, Some("zoom: 2"));
    assert_eq!(region.caption, tr!(SCREENSHOT), "a zoom or a region is named, and the row says so without `(full)`");
    assert_eq!(region.key, full.key, "but it is still the one call with no window");
}

// ---- what the card takes in of the conversation (`Card::take`) ----

/// A real picture in a folder of this test's own: `take` reads only a file that is there.
fn shot(name: &str) -> PathBuf {
    let path = crate::testkit::scratch::dir("computer-card-take").join(format!("{name}.png"));
    std::fs::write(&path, crate::region::placeholder()).unwrap();
    path
}

/// The line that the engine writes into the card of a call for a picture it kept (`![image](file:///...)`).
fn line_of(path: &Path) -> Detail {
    Detail::Output(format!("![image]({})", crate::testkit::file_address(path)))
}

fn user(words: &str) -> Event {
    Event::User { text: words.into(), queued: false, files: Vec::new() }
}

fn began(id: &str, title: &str, args: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: "other".into(), parent: None, agent: None, args: Some(args.into()) }
}

fn ended(id: &str, title: &str, details: Vec<Detail>) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 1 }
}

/// The conversation as the window keeps it, told these events.
fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

#[test]
fn a_finished_call_of_computer_use_with_a_picture_is_taken_in_once() {
    let (now, mut card) = (Instant::now(), Card::default());
    let log = told(vec![user("go"), Event::Started, began("a", SHOT, "window: 12"), ended("a", SHOT, vec![Detail::Output("window 12".into()), line_of(&shot("take-once"))])]);
    assert!(card.take(&log, now), "the picture is news to the card");
    assert_eq!(keys(&card), ["w:12"]);
    assert_eq!(pictures(&card), ["take-once"]);
    assert!(!card.take(&log, now), "the same rows told again change nothing");
    assert_eq!(keys(&card), ["w:12"]);
}

#[test]
fn a_call_at_work_is_taken_in_when_it_ends_and_a_call_that_brought_no_picture_or_is_no_computer_use_is_none() {
    let (now, mut card) = (Instant::now(), Card::default());
    let mut log = told(vec![user("go"), Event::Started, began("a", SHOT, "window: 12")]);
    assert!(!card.take(&log, now), "a call at work has brought nothing yet");
    log.apply(ended("a", SHOT, vec![line_of(&shot("take-ends"))]));
    assert!(card.take(&log, now));
    assert_eq!(keys(&card), ["w:12"]);
    // A click that printed words only brought no picture, and a call of another tool that printed the line of a picture is no computer use: the row does not show it as the screen's.
    log.apply(began("b", "mcp__cursio__screen_click", "x: 5, y: 6, window: 13"));
    log.apply(ended("b", "mcp__cursio__screen_click", vec![Detail::Output("clicked in window 13".into())]));
    log.apply(began("c", "mcp__cursio__pane_list", "limit: 3"));
    log.apply(ended("c", "mcp__cursio__pane_list", vec![line_of(&shot("take-other"))]));
    assert!(!card.take(&log, now));
    assert_eq!(keys(&card), ["w:12"]);
}

#[test]
fn a_call_that_ends_after_a_later_one_is_still_taken_in_and_none_twice() {
    let (now, mut card) = (Instant::now(), Card::default());
    let mut log = told(vec![user("go"), Event::Started, began("a", SHOT, "window: 12"), began("b", SHOT, "window: 13")]);
    log.apply(ended("b", SHOT, vec![line_of(&shot("take-late-b"))]));
    assert!(card.take(&log, now), "the later call that is over is taken in while the earlier one still works");
    assert_eq!(keys(&card), ["w:13"]);
    log.apply(ended("a", SHOT, vec![line_of(&shot("take-late-a"))]));
    assert!(card.take(&log, now));
    assert_eq!(keys(&card), ["w:12", "w:13"], "the one that ended last is in front, and the first is not taken in again");
    assert!(!card.take(&log, now));
}

#[test]
fn nothing_is_taken_in_while_no_turn_is_at_work_and_a_turn_that_begins_starts_with_no_frame() {
    let (now, mut card) = (Instant::now(), Card::default());
    let mut log = told(vec![user("go"), Event::Started, began("a", SHOT, "window: 12"), ended("a", SHOT, vec![line_of(&shot("take-turn-a"))])]);
    assert!(card.take(&log, now));
    assert_eq!(keys(&card), ["w:12"]);
    // The turn ends: the card goes with it, and the rows that stand are of a turn that is over.
    log.apply(done());
    assert!(card.take(&log, now), "the card had a frame, so it changed");
    assert!(card.frames().is_empty());
    assert!(!card.take(&log, now), "nothing at work, nothing taken");
    // The next turn begins, and its first call is the card's only frame.
    log.apply(user("again"));
    log.apply(Event::Started);
    log.apply(began("b", SHOT, "app: Notes"));
    log.apply(ended("b", SHOT, vec![line_of(&shot("take-turn-b"))]));
    assert!(card.take(&log, now));
    assert_eq!(keys(&card), ["a:notes"], "what the turn before looked at is not in it");
}

#[test]
fn rows_told_before_the_turn_began_are_no_picture_of_it_and_a_program_that_ended_has_no_card() {
    let (now, mut card) = (Instant::now(), Card::default());
    // A conversation that was told again from a session: its calls are of turns that are over, and nothing is at work.
    let mut log = told(vec![user("go"), began("a", SHOT, "window: 12"), ended("a", SHOT, vec![line_of(&shot("take-old-a"))]), done()]);
    assert!(!card.take(&log, now));
    log.apply(user("more"));
    log.apply(Event::Started);
    assert!(!card.take(&log, now), "a turn that begins reads from where the rows stand, and the call before it is no part of it");
    assert!(card.frames().is_empty());
    log.apply(began("b", SHOT, "window: 14"));
    log.apply(ended("b", SHOT, vec![line_of(&shot("take-old-b"))]));
    assert!(card.take(&log, now));
    assert_eq!(keys(&card), ["w:14"]);
    log.apply(Event::Over);
    assert!(card.take(&log, now), "the program ended: the card goes");
    assert!(card.frames().is_empty());
}

#[test]
fn a_frame_that_the_turn_has_not_renewed_goes_when_the_rows_are_read_after_half_a_minute() {
    let (now, mut card) = (Instant::now(), Card::default());
    let mut log = told(vec![user("go"), Event::Started, began("a", SHOT, "window: 12"), ended("a", SHOT, vec![line_of(&shot("take-life"))])]);
    assert!(card.take(&log, now));
    log.apply(Event::Working { doing: None, secs: 1 });
    assert!(!card.take(&log, now + FRAME_LIFE), "at the half minute it is still there");
    assert!(card.take(&log, now + FRAME_LIFE + Duration::from_secs(1)), "after it, it is gone");
    assert!(card.frames().is_empty());
}

#[test]
fn the_window_draws_only_the_frames_within_their_half_minute_and_asks_to_be_drawn_when_the_first_is_due() {
    let (now, mut card) = (Instant::now(), Card::default());
    assert_eq!(card.next_to_go(now), None, "a card with no frame has nothing due");
    card.feed("c1", of("w:1", "Window 1"), file("due-a"), now);
    card.feed("c2", of("w:2", "Window 2"), file("due-b"), now + Duration::from_secs(20));
    let shown = |at: Instant| card.shown(at).map(|frame| frame.of.key.as_str()).collect::<Vec<_>>();
    assert_eq!(shown(now + FRAME_LIFE), ["w:2", "w:1"], "at the half minute the first is still drawn");
    assert_eq!(shown(now + FRAME_LIFE + Duration::from_secs(1)), ["w:2"], "a second later it is not drawn, though nothing has read the conversation since");
    assert_eq!(keys(&card), ["w:2", "w:1"], "the model lets it go when the rows are next read");
    assert_eq!(card.next_to_go(now + Duration::from_secs(5)), Some(now + FRAME_LIFE), "the first to go is the one that has stood longest");
    assert_eq!(card.next_to_go(now + FRAME_LIFE + Duration::from_secs(1)), Some(now + Duration::from_secs(20) + FRAME_LIFE), "and after it the next");
    assert_eq!(card.next_to_go(now + Duration::from_secs(51)), None, "with none left nothing is due");
}
