//! The starters under the field of an empty Thread in a pane that is low (`chat_states::starters`). They hang from the foot of the field's block and take no room
//! of their own, so in a pane with less room under the field than they need they ran past its foot, where nothing scrolls and a chip that is cut cannot be pressed.
//! Now they are not drawn there, and the field, the row over it and the pane stay as they were; where the pane has the room they are as they always were.
//! The window of these tests is the Thread alone (no head over it), so the "pane" is the window and its foot is the window's.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::menus_and_slash::slash_window;
use super::*;

/// The three starters, in the order they are drawn.
const CHIPS: [&str; 3] = ["chat-state-starter-explain", "chat-state-starter-review", "chat-state-starter-tests"];

/// The widths that the room is walked at: a phone's, a middle pane's (the chips wrap in two lines) and a wide one's (one line).
const WIDTHS: [f32; 3] = [320.0, 520.0, 900.0];
/// The heights, from a pane that has hardly the field to one that has all the room there is.
const HEIGHTS: [f32; 14] = [150.0, 180.0, 210.0, 240.0, 270.0, 300.0, 330.0, 360.0, 390.0, 420.0, 450.0, 500.0, 600.0, 700.0];

fn drawn(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// The empty Thread of an agent that is up in `/w` and has said `said`, drawn at every width and height of the walk: the boxes of what is named in it.
fn walk(cx: &mut TestAppContext, said: Vec<Event>) -> Vec<(f32, f32, Boxes)> {
    let mut events = vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    events.extend(said);
    let (_guard, handle, _terminal, _view) = slash_window(cx, events);
    cx.update_window(handle, |_, window, cx| {
        let mut seen = Vec::new();
        for width in WIDTHS {
            for height in HEIGHTS {
                seen.push((width, height, drawn(window, cx, width, height)));
            }
        }
        seen
    })
    .unwrap()
}

fn bottom(one: (f32, f32, f32, f32)) -> f32 {
    one.1 + one.3
}

fn standing(boxes: &Boxes) -> usize {
    CHIPS.iter().filter(|name| boxes.contains_key(**name)).count()
}

/// An agent that told its commands has no starters: the same room with nothing under the field, which is where the field would stand with none.
fn told() -> Vec<Event> {
    vec![Event::Commands { items: vec![chat::Command { name: "compact".into(), about: "Free up room".into(), hint: None }] }]
}

#[gpui_kit::test]
fn the_starters_stand_whole_inside_the_pane_or_are_not_drawn_and_the_field_stays_where_it_is(cx: &mut TestAppContext) {
    let with = walk(cx, Vec::new());
    let without = walk(cx, told());
    for ((width, height, boxes), (_, _, bare)) in with.iter().zip(&without) {
        // All three or none: a chip is never left alone with its neighbours gone.
        let stand = standing(boxes);
        assert!(stand == 0 || stand == CHIPS.len(), "{width}x{height}: {stand} of the starters are drawn: {:?}", CHIPS.map(|name| boxes.get(name)));
        // Those that are drawn are inside the pane, with the air under the last (the field keeps the same from the foot).
        for name in CHIPS.iter().filter(|name| boxes.contains_key(**name)) {
            let one = boxes[*name];
            assert!(bottom(one) <= height - 8.0 + 1.5, "{width}x{height}: {name} ends at {} under a foot at {height}: {one:?}", bottom(one));
        }
        // The field, the row and the block are where they are with no starters at all: what hangs takes no room, and what gives way moves nothing.
        for name in ["chat-field", "chat-state-room", "chat-new-folder", "chat-new-agent"] {
            assert_eq!(boxes.get(name), bare.get(name), "{width}x{height}: {name} moved for the starters");
        }
    }
    // A pane with all the room has them, as it always had (the three widths at 600 and 700).
    for (width, height, boxes) in &with {
        if *height >= 600.0 {
            assert_eq!(standing(boxes), CHIPS.len(), "{width}x{height} has the room for the starters: {:?}", names(boxes));
        }
    }
}

/// The names of the Thread's own controls in `boxes`, for a message that says what was drawn.
fn names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-")).collect()
}

#[gpui_kit::test]
fn the_width_the_room_works_out_for_a_chip_is_the_width_it_is_drawn_at(cx: &mut TestAppContext) {
    // The room decides from the widths it works out, so a font or a size that moved the drawn chips away from them would make it count the lines wrongly.
    let events = vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    let (_guard, handle, _terminal, _view) = slash_window(cx, events);
    cx.update_window(handle, |_, window, cx| {
        let seen = drawn(window, cx, 900.0, 700.0);
        for starter in chat_states::STARTERS {
            let name = format!("chat-state-starter-{}", starter.name);
            // The box that a script reads is the button's content, inside the room that the chip keeps at each side of its words.
            let content = seen.get(&name).unwrap_or_else(|| panic!("{name} is drawn in a pane with all the room: {:?}", names(&seen))).2;
            let drawn_wide = content + 2.0 * chat_states::starters::PAD;
            let worked_out = chat_states::starters::chip_width(window, starter.label);
            assert!((drawn_wide - worked_out).abs() <= 1.0, "{name} is drawn {drawn_wide} wide and was worked out as {worked_out}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_pane_that_grows_gets_the_starters_once_and_keeps_them(cx: &mut TestAppContext) {
    let with = walk(cx, Vec::new());
    for width in WIDTHS {
        let flags: Vec<bool> = with.iter().filter(|(w, _, _)| *w == width).map(|(_, _, boxes)| standing(boxes) == CHIPS.len()).collect();
        let first = flags.iter().position(|stand| *stand);
        assert!(first.is_some(), "{width} wide: some of the heights hold the starters: {flags:?}");
        assert!(flags[first.unwrap()..].iter().all(|stand| *stand), "{width} wide: a taller pane took them back: {flags:?}");
        assert!(!flags[0], "{width} wide: the lowest pane has no room for them: {flags:?}");
    }
}
