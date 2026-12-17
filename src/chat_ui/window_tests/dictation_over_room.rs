//! The listening strip over the field of an EMPTY Thread (`dictation_bar.rs`) and the row that stands over that field (`newroom::room_row`: the folder and where the Thread runs), in a
//! window. Where the field stands in the middle of the pane there is no list over it to give room, so every card over the field hangs from its top edge, out of the flow
//! (`render.rs`), and that is the place where the row stands. The card is the field's own surface, which lets the desktop through on the Glass, so the chips of the row showed through
//! the mark, the chart and the words of the strip. While the strip stands it is the one owner of that place: the row keeps its room, so that the card of the field does not move by a
//! point, and is not drawn, so that nothing of it shows and no press reaches it; when the talk ends, is given up or fails, the row is back where it stood. No microphone is opened:
//! the strip is pushed by hand, as the window pushes it.

use super::edit_and_revert::{Boxes, click_named};
use super::new_room::{drawn, room_window};
use super::*;
use crate::config::{Density, UiScale};
use crate::dictation::{Bar, Stage};
use std::cell::RefCell;
use std::rc::Rc;

/// The controls of the row over the field, as a script knows them.
const ROW: [&str; 2] = ["chat-new-folder", "chat-new-where"];

/// A talk that is longer than the line of the strip holds, which it cuts at its start.
const LONG: &str = "Make the parser keep going after a bad row and then add a test for the case where the file has no header row at all";

/// Every stage that puts the strip over the field: the talk with nothing heard yet and with a long sentence, the wait for the last words, and no way to listen.
fn stages() -> Vec<(&'static str, Bar)> {
    vec![
        ("listening, nothing heard yet", Bar { stage: Stage::Listening, words: String::new(), levels: Vec::new() }),
        ("listening, a long sentence", Bar { stage: Stage::Listening, words: LONG.into(), levels: vec![0.1, 0.8, 0.4, 0.6] }),
        ("processing", Bar { stage: Stage::Processing, words: LONG.into(), levels: Vec::new() }),
        ("unavailable", Bar { stage: Stage::Unavailable, words: "The microphone is off for Cursio".into(), levels: Vec::new() }),
    ]
}

fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_of(boxes)))
}

fn names_of(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-")).collect()
}

fn same(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5 && (a.2 - b.2).abs() < 0.5 && (a.3 - b.3).abs() < 0.5
}

/// What the window does when it hears the talk: it pushes the strip to the Thread that has the keyboard, or takes it away (`Workspace::dictation_bar`).
fn push(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, bar: Option<Bar>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_dictation(bar, cx))).unwrap();
}

/// The interface size is a number of this thread, so a test that changed it puts it back.
fn at_size(cx: &mut TestAppContext, handle: AnyWindowHandle, percent: u32) {
    crate::scale::set(UiScale(percent), Density::Comfortable);
    cx.update_window(handle, |_, window, _| crate::scale::apply(window)).unwrap();
}

/// What the Thread asked of its owner for a press on a chip of the row: `folder` or `place`.
fn watch(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (Rc<RefCell<Vec<&'static str>>>, impl Sized + use<>) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let kept = seen.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::FolderMenu(_) => kept.borrow_mut().push("folder"),
            ChatEvent::PlaceMenu(_) => kept.borrow_mut().push("place"),
            _ => {}
        })
    });
    (seen, listening)
}

/// A press and a let-go at a point of the window (where a chip stood), through its real input path.
fn press_at(window: &mut Window, cx: &mut App, (x, y): (f32, f32)) {
    let position = gpui_kit::point(crate::scale::raw(x), crate::scale::raw(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

#[gpui_kit::test]
fn while_dictation_is_on_the_strip_is_the_one_owner_of_the_place_of_the_row_and_the_card_does_not_move(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = room_window(cx, "/home/someone/projects/icy-rabbit", Vec::new());
    // A wide pane, a middle one and one as narrow as the phone's, where the row wraps; and the largest interface size, which sets the same strip taller and the row with it.
    for (percent, width, height) in [(100, 900.0f32, 700.0f32), (100, 520.0, 600.0), (100, 320.0, 600.0), (UiScale::MOST, 900.0, 900.0), (UiScale::MOST, 320.0, 900.0)] {
        at_size(cx, handle, percent);
        let rest = cx.update_window(handle, |_, window, cx| drawn(window, cx, width, height)).unwrap();
        let there = format!("{percent} per cent, {width}x{height}");
        for name in ROW {
            assert!(rest.contains_key(name), "{there}: the row stands at rest: {:?}", names_of(&rest));
        }
        let field = at(&rest, "chat-field");
        for (stage, bar) in stages() {
            push(cx, handle, &view, Some(bar));
            let on = cx.update_window(handle, |_, window, cx| drawn(window, cx, width, height)).unwrap();
            let strip = at(&on, "chat-dictation");
            // The strip stands over the card, as wide as it.
            assert!(strip.1 + strip.3 <= field.1 + 0.5 && (strip.0 - field.0).abs() <= 0.5 && (strip.2 - field.2).abs() <= 0.5, "{there}: {stage}: over the card: {strip:?} {field:?}");
            // One owner: the row is told to stand aside (it is not painted, so nothing of it shows through the card of the strip, and it takes no press: the other test). Mended to the
            // new fact: the row keeps its room and stays laid out, so its controls are still among the boxes that the frame measured.
            assert!(view.read_with(cx, |view, _| view.dictation_over_the_row()), "{there}: {stage}: the row stands aside while the strip is up");
            // The row kept its room: the card of the field stands where it stood.
            assert!(same(at(&on, "chat-field"), field), "{there}: {stage}: the card did not move: {:?} {field:?}", at(&on, "chat-field"));
        }
        push(cx, handle, &view, None);
        assert!(!view.read_with(cx, |view, _| view.dictation_over_the_row()), "{there}: the row is the owner of its place again once the strip is gone");
    }
    at_size(cx, handle, UiScale::WHOLE);
}

#[gpui_kit::test]
fn the_row_is_back_as_it_was_when_the_talk_ends_in_any_way_and_a_press_where_it_stood_reaches_nothing_while_the_strip_is_up(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = room_window(cx, "/home/someone/projects/icy-rabbit", Vec::new());
    let (asked, _listening) = watch(&view, cx);
    let rest = cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
    let centre = |name: &str| {
        let one = at(&rest, name);
        (one.0 + one.2 / 2.0, one.1 + one.3 / 2.0)
    };
    let (folder, place) = (centre("chat-new-folder"), centre("chat-new-where"));
    for (stage, bar) in stages() {
        // The talk is on: a press on the places where the chips stood is a press on the strip and on nothing under it.
        push(cx, handle, &view, Some(bar));
        cx.update_window(handle, |_, window, cx| {
            drawn(window, cx, 900.0, 700.0);
            press_at(window, cx, folder);
            press_at(window, cx, place);
        })
        .unwrap();
        assert!(asked.borrow().is_empty(), "{stage}: no list of the row was asked for through the strip: {:?}", asked.borrow());
        // The talk ends (the words are in the field, or it was given up, or it could not begin and was closed): all three take the strip away, and the row is as it was, with the folder
        // and the place it had.
        push(cx, handle, &view, None);
        let after = cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
        assert!(!after.contains_key("chat-dictation"), "{stage}: the strip is gone: {:?}", names_of(&after));
        for name in ROW {
            assert!(same(at(&after, name), at(&rest, name)), "{stage}: {name} is back where it stood: {:?} {:?}", at(&after, name), at(&rest, name));
        }
        assert!(same(at(&after, "chat-field"), at(&rest, "chat-field")), "{stage}: and the card did not move");
    }
    // The chips work again: a press on the folder asks for its list.
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-new-folder")).unwrap();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-new-where")).unwrap();
    assert_eq!(*asked.borrow(), ["folder", "place"], "the row answers presses once the strip is gone");
}
