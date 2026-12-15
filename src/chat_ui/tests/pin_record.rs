//! The record of what stands over the Thread coming and going (`chat_ui/pin_flips.rs`): what the watch tells of the frames, which number it blames, what a blink writes, and that the file never
//! holds more than the newest `KEPT` lines. No window here; `ChatView::watch_pin` is what asks the watch in a window.

use crate::chat_ui::pin_flips::{Blink, Cause, Element, KEPT, Numbers, WITHIN, Watch, cause_of, keep_in};
use crate::testkit::scratch::Scratch;

fn numbers() -> Numbers {
    Numbers { below: 812.5, viewport: 618.0, content: 4200.0, width: 860.0, high: 58.0, hand: false }
}

fn blink(ms: u64) -> Blink {
    Blink { ms, element: Element::Card, gone: 2, cause: Cause::Rule, below: 812.5, viewport: 618.0, content: 4200.0, width: 860.0, high: 58.0 }
}

#[test]
fn a_thing_that_is_on_show_gone_and_on_show_again_within_four_frames_is_one_blink_and_nothing_else_is() {
    let watch = Watch::default();
    let now = numbers();
    let (on, off) = (Some(0), None);
    assert_eq!(watch.frame(off, now), None, "a thing that was never there has not blinked");
    assert_eq!(watch.frame(off, now), None);
    assert_eq!(watch.frame(on, now), None, "it came for the first time: that is no blink");
    assert_eq!(watch.frame(on, now), None);
    assert_eq!(watch.frame(off, now), None);
    assert_eq!(watch.frame(off, now), None);
    assert_eq!(watch.frame(on, now), Some((2, Cause::Rule)), "gone for two frames and back, with nothing moved round it: the rule alone did it");
    assert_eq!(watch.frame(on, now), None);
    for _ in 0..WITHIN + 1 {
        assert_eq!(watch.frame(off, now), None);
    }
    assert_eq!(watch.frame(on, now), None, "gone for more than {WITHIN} frames it was put away, and is not a blink when it is back");
    assert_eq!(watch.frame(off, now), None);
    assert_eq!(watch.frame(on, now), Some((1, Cause::Rule)), "gone for ONE frame is the shortest blink");
    for _ in 0..WITHIN {
        assert_eq!(watch.frame(off, now), None);
    }
    assert_eq!(watch.frame(on, now), Some((WITHIN, Cause::Rule)), "and four frames is the longest");
}

#[test]
fn the_card_of_another_message_that_takes_the_place_of_the_one_that_went_is_a_hand_over_and_no_blink() {
    let watch = Watch::default();
    let now = numbers();
    assert_eq!(watch.frame(Some(3), now), None);
    assert_eq!(watch.frame(None, now), None, "the card of the message 3 is pushed out of the list by the next message");
    assert_eq!(watch.frame(Some(7), now), None, "and the card of the message 7 stands where it stood: the list was scrolled past a message");
    assert_eq!(watch.frame(None, now), None);
    assert_eq!(watch.frame(Some(7), now), Some((1, Cause::Rule)), "the same card that went and came back is the blink");
}

#[test]
fn the_number_that_moved_is_the_cause_and_the_width_comes_before_the_rest() {
    let before = numbers();
    let table = [
        (Numbers { width: 861.0, viewport: 500.0, hand: true, ..before }, Cause::Width, "the Thread was another width: the side panel's glide"),
        (Numbers { viewport: 590.0, content: 5000.0, hand: true, ..before }, Cause::Viewport, "the box of the list was another height"),
        (Numbers { content: 4260.0, below: 700.0, hand: true, ..before }, Cause::Content, "the rows were another height: a row was measured or a fold opened"),
        (Numbers { hand: true, below: 700.0, ..before }, Cause::Hand, "a hand of the reader was on the list"),
        (Numbers { below: 700.0, ..before }, Cause::Scroll, "the list moved with no hand: a glide or a jump of the window's own"),
        (Numbers { below: 812.2, high: 70.0, ..before }, Cause::Rule, "nothing moved by more than half a point: it came and went by the rule alone"),
    ];
    for (now, want, why) in table {
        assert_eq!(cause_of(before, now), want, "{why}");
    }
}

#[test]
fn a_blink_makes_one_line_of_numbers_and_words_and_the_file_never_holds_more_than_the_newest_200() {
    let home = Scratch::new("pin_flips");
    let file = home.join("pin-flips.jsonl");
    keep_in(&file, &blink(7)).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().count(), 1, "a blink makes a line");
    assert_eq!(
        text,
        "{\"ms\":7,\"element\":\"card\",\"gone\":2,\"cause\":\"rule\",\"below\":812.5,\"viewport\":618.0,\"content\":4200.0,\"width\":860.0,\"high\":58.0}\n",
        "the nine fields, in this order"
    );
    assert_eq!(serde_json::from_str::<Blink>(text.trim()).unwrap(), blink(7), "and the line reads back as it was written");
    assert!(!text.contains('/'), "no path in a line: {text}");
    for ms in 8..(KEPT as u64 + 50) {
        keep_in(&file, &Blink { element: Element::End, ..blink(ms) }).unwrap();
    }
    let kept: Vec<Blink> = std::fs::read_to_string(&file).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(kept.len(), KEPT, "the file holds the newest {KEPT} and no more");
    assert_eq!(kept.first().unwrap().ms, 50, "the oldest fifty are gone");
    assert_eq!(kept.last().unwrap().ms, KEPT as u64 + 49, "and the newest is the last line");
}
