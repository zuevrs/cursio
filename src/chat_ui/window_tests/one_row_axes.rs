//! The two axes of the one row (his A1037g: the card of the writing line did not stand even by its paddings, and what he meant was the horizontal ones of the ONE ROW, not the stacked card).
//! Read by the boxes the window draws, as they are laid out and not rounded to a point, at four widths: in the one row the `+` and the round button that ends the row (Send, Stop, or the
//! microphone that stands in Send's place) are as far from the card's two edges as each other, and what the strip over the field begins with stands on the row's two axes, the dot of its
//! first chip centred over the `+` and the words of it where the words of the field begin; a chip with no dot has its words on the same axis. The stacked card keeps the 8 points that it
//! had at both sides and the strip over it keeps its places, and so does a one row that has no `+` (a Thread on another computer cannot attach). No agent runs: a helper that goes on as a job
//! of its own, whose chip `Agents 1` always has a dot, and what the agent left running, whose chip has none, are told by hand. (The chip that had the dot before, `Mac is busy`, is out of the strip, his A1085f.)

use super::composer_and_bar::{boxes_drawn, drawn_with};
use super::composer_axis::drawn_in;
use super::field_glide::box_of;
use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use crate::chat::How;
use crate::chat_ui::ChipBack;
use crate::running::{Left, StopState};

type Box4 = (f32, f32, f32, f32);

/// What a pixel of the test window is, in points: a disc that is not whole (26.84) is drawn whole there, so its place is read to within it.
const PIXEL: f32 = 0.6;

/// A box that the last frame named, as it was laid out: `probe::all` prints whole points, and the sides of the card are held to half of one.
fn at(name: &str) -> Option<Box4> {
    crate::probe::drawn_of(name).map(|(x, y, width, height, ..)| (x, y, width, height))
}

/// Says in `faults` that `got` is not `wanted`, to within `by` points.
fn near(faults: &mut Vec<String>, what: String, got: f32, wanted: f32, by: f32) {
    if (got - wanted).abs() > by {
        faults.push(format!("{what}: {got:.2} and not {wanted:.2}"));
    }
}

/// The programs of a turn that ended and left two of them running, as the engine tells it.
fn two_left_running() -> Event {
    let left = |pid: i32, name: &str| Left { pid, name: name.into(), folder: Some("/w".into()), since: 1_700_000_000, tail: Vec::new(), stop: StopState::Running };
    Event::Running { items: vec![left(4101, "npm run dev"), left(4102, "tail -f")] }
}

/// A helper that runs as a job of its own: it goes on after the turn that started it, and its roster with it (`chat::roster_shown`), so the strip has the chip `Agents 1`, whose dot is always there.
fn a_helper_job() -> Subagent {
    Subagent { id: "j-1".into(), agent: "explore".into(), description: "Look at it".into(), task: "Look at it".into(), status: AgentStatus::Running, detached: true, ..Subagent::default() }
}

/// A turn that ended and left nothing running.
fn a_quiet_turn() -> Vec<Event> {
    vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Hello.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The one row at `width` with the strip over it, in the state called `state`: the `+`'s disc and the last disc are as far from the card's two edges as each other (12 points, the
/// `+`'s box being `SIDE` in and the disc filling it), the dot of the strip's first chip is centred over the `+`, and the words of that chip begin where the words of the field do.
fn the_row(window: &mut Window, cx: &mut App, width: f32, state: &str, dotted: bool, faults: &mut Vec<String>) {
    drawn_in(window, cx, width);
    let when = format!("one row, {width} points, {state}");
    let field = box_of("chat-field");
    if (field.3 - field::ONE_ROW).abs() > 0.5 {
        faults.push(format!("{when}: the card is not the one row: {field:?}"));
        return;
    }
    let (Some(plus), Some(last), Some(input)) = (at("chat-attach-circle"), ["chat-send-circle", "chat-stop-circle", "chat-voice-circle"].into_iter().find_map(at), at("chat-input")) else {
        faults.push(format!("{when}: the discs or the words of the row are not drawn: {:?}", names_with(&boxes_drawn(), "chat-")));
        return;
    };
    let (from_left, from_right) = (plus.0 - field.0, field.0 + field.2 - (last.0 + last.2));
    // The `+`'s box is `SIDE` in and its disc is in the middle of the box (the disc fills its 24); the last disc is its mirror.
    let disc_in = field::PLUS_INSET + field::SIDE_CONTROLS + (field::CONTROLS - field::PLUS_CIRCLE) / 2.0;
    near(faults, format!("{when}: the `+`'s disc from the card's left edge"), from_left, disc_in, PIXEL);
    near(faults, format!("{when}: the last disc from the card's right edge"), from_right, disc_in, PIXEL);
    near(faults, format!("{when}: the last disc is as far from the card's right edge as the `+`'s disc is from its left"), from_right, from_left, 0.5);
    let words = input.0 + field::KIT_SIDE;
    let Some(first) = at("chat-foot-first-words") else {
        faults.push(format!("{when}: the strip's first chip is not drawn: {:?}", names_with(&boxes_drawn(), "chat-foot-")));
        return;
    };
    near(faults, format!("{when}: the words of the strip's first chip begin where the words of the field do"), first.0, words, 0.5);
    match (at("chat-foot-first-mark"), dotted) {
        (Some(mark), true) => near(faults, format!("{when}: the middle of the strip's dot over the middle of the `+`'s disc"), mark.0 + mark.2 / 2.0, plus.0 + plus.2 / 2.0, 0.5),
        (None, true) => faults.push(format!("{when}: the strip's first chip has no dot")),
        (Some(mark), false) => faults.push(format!("{when}: a chip with no dot has a mark: {mark:?}")),
        (None, false) => {}
    }
}

/// The stacked card at `width` with the same strip over it: the `+` and the round button that ends the row are `SIDE_CONTROLS` from the card's two edges as they were, and the first
/// chip of the strip stands where it stood: its dot (where it has one) `STRIP_SIDE` and the chip's own room in from the card's edge, its words after the dot.
fn the_stacked_card(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, width: f32, state: &str, dotted: bool, faults: &mut Vec<String>) {
    drawn_in(window, cx, width);
    drawn_with(view, "one\ntwo", window, cx);
    let when = format!("stacked card, {width} points, {state}");
    let field = box_of("chat-field");
    if field.3 <= field::ONE_ROW + 0.5 {
        faults.push(format!("{when}: the card is not stacked: {field:?}"));
        return;
    }
    let (Some(plus), Some(send), Some(first)) = (at("chat-attach"), at("chat-send"), at("chat-foot-first-words")) else {
        faults.push(format!("{when}: the `+`, Send or the strip's first chip is not drawn: {:?}", names_with(&boxes_drawn(), "chat-")));
        return;
    };
    near(faults, format!("{when}: the `+`'s box from the card's left edge"), plus.0 - field.0, field::SIDE_CONTROLS, 0.5);
    near(faults, format!("{when}: Send's box from the card's right edge"), field.0 + field.2 - (send.0 + send.2), field::SIDE_CONTROLS, 0.5);
    let chip_in = crate::chat_ui::foot_chips::STRIP_SIDE + crate::chat_ui::foot_row::SIDE;
    match (at("chat-foot-first-mark"), dotted) {
        (Some(mark), true) => {
            near(faults, format!("{when}: the strip's dot from the card's left edge"), mark.0 - field.0, chip_in, 0.5);
            near(faults, format!("{when}: the strip's words from the card's left edge"), first.0 - field.0, chip_in + crate::chat_ui::foot_row::LEAD, 0.5);
        }
        (None, false) => near(faults, format!("{when}: the strip's words from the card's left edge"), first.0 - field.0, chip_in, 0.5),
        (mark, _) => faults.push(format!("{when}: the strip's first chip has {mark:?} for a dot where it is {}", if dotted { "dotted" } else { "not" })),
    }
    // The field is written empty again for what comes next.
    drawn_with(view, "", window, cx);
}

#[gpui_kit::test]
fn in_the_one_row_the_two_round_buttons_are_as_far_from_the_card_as_each_other_and_the_strip_begins_on_the_axes_of_the_row_and_the_stacked_card_keeps_its_eight(cx: &mut TestAppContext) {
    // The chip of what the agent left running is only there where the tray does not stand, which it does in a window: a test that wants the chip puts it back.
    let _chip = ChipBack::put();
    // Mended to the new fact (his A1085f): the strip's dotted chip was `Mac is busy`, told by the Mac's load, and is out; the dotted chip is now `Agents 1`, from a helper that goes on as a job of its own.
    let mut told = a_quiet_turn();
    told.insert(2, Event::Subagents { items: vec![a_helper_job()] });
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    let mut faults = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        // A helper goes on after the turn: the strip is `Agents 1`, whose chip has a dot.
        for width in [900.0f32, 640.0, 420.0, 300.0] {
            the_row(window, cx, width, "the strip is `Agents 1`", true, &mut faults);
        }
        for width in [900.0f32, 300.0] {
            the_stacked_card(&view, window, cx, width, "the strip is `Agents 1`", true, &mut faults);
        }
        // The helper is over and what the agent left running is the strip, and its chip has no dot: its words stand on the same axis.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Subagents { items: Vec::new() }, two_left_running()], cx));
        view.update(cx, |view, cx| view.sync(cx));
        for width in [900.0f32, 300.0] {
            the_row(window, cx, width, "the strip is `Running 2`", false, &mut faults);
        }
        for width in [900.0f32, 300.0] {
            the_stacked_card(&view, window, cx, width, "the strip is `Running 2`", false, &mut faults);
        }
    })
    .unwrap();
    // A Thread on another computer cannot attach: its row has no `+`, and the strip keeps the places that it had.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Running { items: Vec::new() }, Event::Subagents { items: vec![a_helper_job()] }], cx));
        view.update(cx, |view, cx| {
            view.local = false;
            view.sync(cx);
        });
        drawn_in(window, cx, 900.0);
        let when = "one row without a `+`, 900 points";
        let field = box_of("chat-field");
        if at("chat-attach").is_some() {
            faults.push(format!("{when}: a Thread on another computer has a `+`"));
        }
        match (at("chat-foot-first-mark"), at("chat-foot-first-words")) {
            (Some(mark), Some(words)) => {
                let chip_in = crate::chat_ui::foot_chips::STRIP_SIDE + crate::chat_ui::foot_row::SIDE;
                near(&mut faults, format!("{when}: the strip's dot from the card's left edge"), mark.0 - field.0, chip_in, 0.5);
                near(&mut faults, format!("{when}: the strip's words from the card's left edge"), words.0 - field.0, chip_in + crate::chat_ui::foot_row::LEAD, 0.5);
            }
            other => faults.push(format!("{when}: the strip's first chip is not drawn: {other:?}")),
        }
    })
    .unwrap();
    assert!(faults.is_empty(), "the axes of the one row are not what they are said to be:\n{}", faults.join("\n"));
}

/// The places that `foot_row::lead` gives the first chip of the strip, read as the strip draws them: its dot's middle is `STRIP_SIDE` and the chip's own `SIDE` in from the card's edge, and then what the
/// chip is moved in by; its words stand after the dot and the gap that is given it.
#[test]
fn the_first_chip_is_given_the_places_that_put_its_dot_and_its_words_on_the_two_axes() {
    use crate::chat_ui::foot_chips::{STRIP_SIDE, row_axes};
    use crate::chat_ui::foot_row::{self, Chip, Dot, Kind};
    let axes = row_axes();
    // Mended to the new numbers (the controls are 24, and the `+`'s box is `SIDE` in): the middle of its disc is 12 + 12, and the words begin after the box, the gap of 4 and the kit's 4. It was 26 and 48 with the box of 28.
    assert_eq!((axes.mark, axes.words), (24.0, 44.0), "the middle of the `+`'s disc, and where the words of the field begin");
    let dotted = Chip { kind: Kind::Agents, text: "Agents 1".into(), dot: Some(Dot::Working), lead: false };
    let plain = Chip { kind: Kind::Running, text: "Running 2".into(), dot: None, lead: false };
    let own = STRIP_SIDE + foot_row::SIDE;
    let on = foot_row::lead(Some(&dotted), axes, STRIP_SIDE);
    assert!((own + on.before + foot_row::DOT / 2.0 - axes.mark).abs() < 1e-4, "the middle of the dot is on the `+`'s: {on:?}");
    assert!((own + on.before + foot_row::DOT + on.gap - axes.words).abs() < 1e-4, "its words begin where the field's do: {on:?}");
    assert!((on.extra() - (on.before + on.gap - 8.0)).abs() < 1e-4, "the room that it takes from the strip is what it was moved in by and the gap it gained: {on:?}");
    let on = foot_row::lead(Some(&plain), axes, STRIP_SIDE);
    assert!((own + on.before - axes.words).abs() < 1e-4, "a chip with no dot has its words there: {on:?}");
    assert!((on.extra() - on.before).abs() < 1e-4, "and takes the room that it was moved in by: {on:?}");
    // The pill of the folder keeps its own look, and a strip with no chip has nothing to move.
    let pill = Chip { kind: Kind::Changes, text: "Commit".into(), dot: None, lead: false };
    assert_eq!(foot_row::lead(Some(&pill), axes, STRIP_SIDE), foot_row::Lead::NONE);
    assert_eq!(foot_row::lead(None, axes, STRIP_SIDE), foot_row::Lead::NONE);
}
