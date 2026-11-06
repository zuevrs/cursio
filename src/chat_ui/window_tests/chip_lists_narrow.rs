//! The list that a chip of the bar opens by itself, the mode's, an option's (the sandbox) or a switch's, in a Thread under 300 points (b973, the follow-up of
//! build160 item 8 and `model_menu_under_300`). The model's menu, its levels and the lists beside its rows are as wide as the pane's room there
//! (`model_menu::room_of`); these asked for 260 to 352 points wherever they were, so in a Thread of 226 the right of each row was cut off by the pane's edge. They are
//! held to the same room now (`cards::menu_room`), their notes follow the width of the list, their plans count a note at what is left of the room (`newroom::menus`),
//! and from 300 up they are as they were. The pane is the window here, as in `model_menu_under_300`, so its edges are the window's.
//!
//! The agent of these windows has a model with a name of one letter and a Thread that is not on this computer (no button to attach files), so that a chip stands in the
//! bar of a pane this narrow: with the attach button the bar of a pane under 253 keeps every chip but the model's behind the overflow, whose lists are the model menu's
//! rows and are held to the room already.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::{Boxes, click_named};
use super::menus_and_slash::{close_menu, names_with, slash_window};
use super::new_room_menu::setting;
use super::*;
use crate::chat_ui::newroom::MENU_HIGH;
use crate::chat_ui::{MODE_MENU_MAX, OTHER_MENU_MAX};

/// How near the pane's edge a list is kept (`model_menu::EDGE`).
const EDGE: f32 = 4.0;
/// The widths of a Thread under 300: from the narrowest that draws its field (174, a pane of 200) to the last point under 300.
const WIDTHS: [f32; 9] = [174.0, 200.0, 210.0, 226.0, 240.0, 253.0, 270.0, 285.0, 299.0];
/// The widths from 300 up that a list is as it was in.
const AS_IT_WAS: [f32; 2] = [300.0, 340.0];

/// A chip of the bar that opens a list of its own: its name, what the rows of its list are called, the widest its list may be, and the narrowest Thread that has the
/// chip in its bar (the bar of a narrower one keeps it behind the overflow).
struct Chip {
    chip: &'static str,
    rows: &'static str,
    widest: f32,
    reached: f32,
}

const MODE: Chip = Chip { chip: "chat-setting-mode", rows: "chat-setting-mode-", widest: MODE_MENU_MAX, reached: 226.0 };
const SANDBOX: Chip = Chip { chip: "chat-setting-sandbox", rows: "chat-setting-sandbox-", widest: OTHER_MENU_MAX, reached: 253.0 };
const SWITCH: Chip = Chip { chip: "chat-setting-web", rows: "chat-setting-web-", widest: OTHER_MENU_MAX, reached: 253.0 };

/// A note that is longer than the widest list holds on a line, so that the list of the mode and of a switch is as wide as it may be at every width and its note wraps in it.
const LONG: &str = "Does what it is asked to do without stopping to ask about each step on the way, and says what it did at the end of it";

fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// The agent whose bar has the chip of `chip`: a model whose name is one letter (so that its chip leaves room in a bar this narrow) and the mode (Plan is on, a note
/// that is long on one of its values), the sandbox (not at its usual, short notes) or a switch (on, a long note).
fn agent_with(chip: &Chip) -> Vec<Event> {
    let model = setting("model", "Model", "model", "a", &[("a", "A", ""), ("b", "B", "")], "");
    let item = if chip.chip == MODE.chip {
        setting("mode", "Mode", "mode", "plan", &[("default", "Default", "Asks before it edits"), ("auto", "Auto", LONG), ("plan", "Plan", "Drafts a plan first")], "")
    } else if chip.chip == SWITCH.chip {
        setting("web", "Web", "other", "on", &[("on", "On", ""), ("off", "Off", "")], LONG)
    } else {
        // The notes of the option's list are lines that do not wrap (a value's, cut where it is long) or are not as wide as the room (the head's): short ones here, so that
        // what is asked about is the width that the list itself is held to. A line that cannot wrap is a floor under the list's width in a pane this narrow (`cards::value_item`),
        // which this does not mend.
        setting("sandbox", "Box", "other", "ro", &[("ro", "RO", ""), ("ws", "WS", "Writes in the folder"), ("full", "Full", "")], "How far the agent may reach")
    };
    vec![hello(), Event::Settings { items: vec![model, item] }]
}

/// The window drawn at `width` by `height` until it settles.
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

/// What the window draws with the list of `chip` open in a window `width` by `height`: the chip is pressed once it is drawn, as a hand presses it. None where the bar
/// has no such chip (a Thread this narrow keeps it behind the overflow).
fn opened(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32, chip: &str) -> Option<Boxes> {
    let bar = cx.update_window(handle, |_, window, cx| drawn(window, cx, width, height)).unwrap();
    if !bar.contains_key(chip) {
        return None;
    }
    cx.update_window(handle, |_, window, cx| click_named(window, cx, chip)).unwrap();
    cx.run_until_parked();
    Some(cx.update_window(handle, |_, window, cx| drawn(window, cx, width, height)).unwrap())
}

/// Where the rows of the list that begin with `rows` stand: how wide the widest is, the left of the first and the right of the one that reaches furthest, and where
/// the rows stand from the top and to the foot.
struct Rows {
    wide: f32,
    left: f32,
    right: f32,
    top: f32,
    foot: f32,
}

fn rows_of(boxes: &Boxes, rows: &str) -> Rows {
    let names = names_with(boxes, rows);
    assert!(!names.is_empty(), "rows named {rows}* are drawn: {:?}", names_with(boxes, "chat-"));
    let ones: Vec<(f32, f32, f32, f32)> = names.iter().map(|name| boxes[name]).collect();
    Rows {
        wide: ones.iter().map(|one| one.2).fold(f32::MIN, f32::max),
        left: ones.iter().map(|one| one.0).fold(f32::MAX, f32::min),
        right: ones.iter().map(|one| one.0 + one.2).fold(f32::MIN, f32::max),
        top: ones.iter().map(|one| one.1).fold(f32::MAX, f32::min),
        foot: ones.iter().map(|one| one.1 + one.3).fold(f32::MIN, f32::max),
    }
}

/// What the window draws of the list of `chip` (its rows and their parts), for a message that says where a row stands.
fn drawn_of(boxes: &Boxes, chip: &Chip) -> Vec<(String, (f32, f32, f32, f32))> {
    let mut parts: Vec<_> = boxes.iter().filter(|(name, _)| name.starts_with("chat-menu-") || name.starts_with(chip.rows)).map(|(name, one)| (name.clone(), *one)).collect();
    parts.sort_by(|a, b| a.0.cmp(&b.0));
    parts
}

/// The list of `chip` as a window of `width` draws it the first time it is pressed, and the height that the window planned for it: a window of its own for each,
/// because a list that was opened is kept by the library (the width it was made with) until it is dismissed, and a window that is made narrower under it is not the
/// case that is asked about. The chip is not in the bar of a Thread this narrow: None.
fn opened_in_a_window_of(cx: &mut TestAppContext, chip: &Chip, width: f32) -> Option<(Boxes, Option<f32>)> {
    let (_guard, handle, _terminal, view) = slash_window(cx, agent_with(chip));
    // The Thread is not on this computer: no button to attach a file takes room from the chips.
    view.update(cx, |view, _| view.local = false);
    let boxes = opened(cx, handle, width, 1100.0, chip.chip)?;
    let plan = cx.update_window(handle, |_, _, cx| view.read(cx).open_menu()).unwrap().map(|(_, tall)| tall);
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    Some((boxes, plan))
}

#[gpui_kit::test]
fn the_list_of_a_chip_stands_inside_the_panes_room_in_a_thread_under_300_and_is_as_it_was_from_300_up(cx: &mut TestAppContext) {
    for chip in [&MODE, &SANDBOX, &SWITCH] {
        // As it was: as wide as its words make it (a long note wants all of the widest, which keeps some 44 points of it for the padding of its rows and a check), and the
        // same at every width from 300 up.
        let (wide, _) = opened_in_a_window_of(cx, chip, 520.0).unwrap_or_else(|| panic!("{} is in the bar of a Thread of 520", chip.chip));
        let was = rows_of(&wide, chip.rows).wide;
        assert!((200.0..=chip.widest - 20.0).contains(&was), "{}: the list may be {} wide and is as wide as its words at 520: the rows are {was}", chip.chip, chip.widest);
        for width in AS_IT_WAS {
            let (boxes, _) = opened_in_a_window_of(cx, chip, width).unwrap_or_else(|| panic!("{} is in the bar of a Thread of {width}", chip.chip));
            let now = rows_of(&boxes, chip.rows).wide;
            assert!((now - was).abs() <= 0.5, "{} at {width}: the rows are {now} wide, and {was} at 520", chip.chip);
        }
        // Under 300 the rows end inside the pane's room (the pane less an edge at each side), and are never wider than they were.
        let mut stood = Vec::new();
        for width in WIDTHS {
            let Some((boxes, _)) = opened_in_a_window_of(cx, chip, width) else { continue };
            stood.push(width);
            let rows = rows_of(&boxes, chip.rows);
            assert!(rows.left >= EDGE - 0.5, "{} at {width}: the rows begin at {}, outside the pane's room", chip.chip, rows.left);
            assert!(
                rows.right <= width - EDGE + 0.5,
                "{} at {width}: the rows end at {}, and the pane's room ends at {}: {:?}",
                chip.chip,
                rows.right,
                width - EDGE,
                drawn_of(&boxes, chip)
            );
            assert!(rows.wide <= was + 0.5, "{} at {width}: the rows are {} wide and were {was} in a wide Thread", chip.chip, rows.wide);
        }
        for width in WIDTHS.iter().filter(|width| **width >= chip.reached) {
            assert!(stood.contains(width), "{}: the chip is in the bar of a Thread of {width} (from {} up), and its list was opened there: {stood:?}", chip.chip, chip.reached);
        }
    }
}

#[gpui_kit::test]
fn the_plan_of_the_height_of_the_modes_list_counts_the_notes_that_wrap_in_a_thread_under_300(cx: &mut TestAppContext) {
    // The mode's list is its rows and nothing else, so its drawn height is measured by them. The plan of the option's list has a head (a label and a note) that no probe
    // names, and is held to its notes by `new_room_menu` (`a_menu_that_is_as_wide_as_a_narrow_panes_room_counts_its_notes_in_more_lines`). The window's font is wider than
    // the one the plan is made for (every letter is 0.6 of its size), so the plan is compared with the plan and the list with the list, not with each other.
    let chip = &MODE;
    let (wide, plan_wide) = opened_in_a_window_of(cx, chip, 520.0).expect("the mode is in the bar of a Thread of 520");
    let (plan_wide, rows) = (plan_wide.expect("a menu is open"), rows_of(&wide, chip.rows));
    let tall_wide = (rows.foot - rows.top + 10.0).min(MENU_HIGH);
    assert!((plan_wide - tall_wide).abs() <= 0.5, "from 300 up the plan is the list's height: the plan says {plan_wide}, the list is {tall_wide} tall");
    for width in [226.0f32, 253.0, 285.0] {
        let (boxes, plan) = opened_in_a_window_of(cx, chip, width).unwrap_or_else(|| panic!("the mode is in the bar of a Thread of {width}"));
        let (plan, rows) = (plan.expect("a menu is open"), rows_of(&boxes, chip.rows));
        let tall = (rows.foot - rows.top + 10.0).min(MENU_HIGH);
        // The note wraps in the room of a Thread this narrow: the list is taller than it is in a wide one, and the plan counts the lines that it takes there.
        assert!(tall > tall_wide + 1.0, "the mode's list at {width} is {tall} tall, and {tall_wide} in a wide Thread");
        assert!(plan > plan_wide + 1.0, "the plan of the mode's list at {width} says {plan}, and {plan_wide} for a wide Thread: the notes that wrap are counted");
    }
}
