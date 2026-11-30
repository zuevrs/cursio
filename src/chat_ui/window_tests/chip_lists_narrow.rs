//! The list that a chip of the bar opens by itself, the mode's, an option's (the sandbox) or a switch's, in a Thread under 300 points (b973, the follow-up of
//! build160 item 8 and `model_menu_under_300`). The model's menu, its levels and the lists beside its rows are as wide as the pane's room there
//! (`model_menu::room_of`); these asked for 260 to 352 points wherever they were, so in a Thread of 226 the right of each row was cut off by the pane's edge. They are
//! held to the same room now (`cards::menu_room`), their notes follow the width of the list, their plans count a note at what is left of the room (`newroom::menus`),
//! and from 300 up they are as they were, except that the mode's list, which a note on one line makes as wide as 376, is held to the window (`cards::menu_room_in`). The pane is the window
//! here, as in `model_menu_under_300`, so its edges are the window's.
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

// Mended for design39: the chip of the mode wears the picture of its kind (the agent's card names it: Plan is a list), 12 points and the gap after it, so the narrowest Thread
// that keeps the mode's chip in its bar is 240 and not 226; narrower ones keep it behind the overflow, as they do for the sandbox's and a switch's.
const MODE: Chip = Chip { chip: "chat-setting-mode", rows: "chat-setting-mode-", widest: MODE_MENU_MAX, reached: 240.0 };
const SANDBOX: Chip = Chip { chip: "chat-setting-sandbox", rows: "chat-setting-sandbox-", widest: OTHER_MENU_MAX, reached: 253.0 };
const SWITCH: Chip = Chip { chip: "chat-setting-web", rows: "chat-setting-web-", widest: OTHER_MENU_MAX, reached: 253.0 };

/// A note that is longer than the widest list holds on a line, so that the list of the mode and of a switch is as wide as it may be at every width; its note wraps in a switch's and is cut on one line in the mode's.
const LONG: &str = "Does what it is asked to do without stopping to ask about each step on the way, and says what it did at the end of it";

fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// The agent whose bar has the chip of `chip`: a model whose name is one letter (so that its chip leaves room in a bar this narrow) and the mode (Plan is on, a note
/// that is long on one of its values), the sandbox (not at its usual, short notes) or a switch (on, a long note).
fn agent_with(chip: &Chip) -> Vec<Event> {
    let model = setting("model", "Model", "model", "a", &[("a", "A", ""), ("b", "B", "")], "");
    let item = if chip.chip == MODE.chip {
        // None of these values is a level of the table, so the chip opens the agent's own list of its modes, whose notes are cut on one line in a pane this narrow.
        setting("mode", "Mode", "mode", "plan", &[("ask", "Ask", "Asks before it edits"), ("auto", "Auto", LONG), ("plan", "Plan", "Drafts a plan first")], "")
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
    opened_with(cx, chip, agent_with(chip), width)
}

/// `opened_in_a_window_of` for an agent that says `events` instead of what `agent_with` makes.
fn opened_with(cx: &mut TestAppContext, chip: &Chip, events: Vec<Event>, width: f32) -> Option<(Boxes, Option<f32>)> {
    let (_guard, handle, _terminal, view) = slash_window(cx, events);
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
            let rows = rows_of(&boxes, chip.rows);
            if chip.chip == MODE.chip && width < chip.widest + 2.0 * crate::controls::SM {
                // Mended for the one line of a mode's note: a long note makes the list as wide as its widest, which is more than a window of this width leaves, so the list is held to the window
                // (`cards::menu_room_in`: the window here is the pane) and ends inside it; it is never wider than it was.
                assert!(rows.right <= width + 0.5 && rows.wide <= was + 0.5, "{} at {width}: the rows end at {} and are {} wide ({was} at 520)", chip.chip, rows.right, rows.wide);
            } else {
                assert!((rows.wide - was).abs() <= 0.5, "{} at {width}: the rows are {} wide, and {was} at 520", chip.chip, rows.wide);
            }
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
fn the_height_of_the_modes_list_is_the_same_in_a_thread_under_300_because_a_note_is_one_line(cx: &mut TestAppContext) {
    // Mended for the one column of the mode's rows: the note of a mode is ONE line, cut with an ellipsis (`mode_rows::menu_row`), so a narrow Thread cuts it sooner and never makes the
    // list taller, where the note wrapped and the plan counted the lines that it took there. The mode's list is its rows and nothing else, so its drawn height is measured by them, and the
    // plan, which counts one line for a note, is the list's height at every width. (The plan of the option's list has a head that no probe names, and is held to its notes by
    // `new_room_menu`.)
    let chip = &MODE;
    let (wide, plan_wide) = opened_in_a_window_of(cx, chip, 520.0).expect("the mode is in the bar of a Thread of 520");
    let (plan_wide, rows) = (plan_wide.expect("a menu is open"), rows_of(&wide, chip.rows));
    let tall_wide = (rows.foot - rows.top + 10.0).min(MENU_HIGH);
    assert!((plan_wide - tall_wide).abs() <= 0.5, "from 300 up the plan is the list's height: the plan says {plan_wide}, the list is {tall_wide} tall");
    for width in [MODE.reached, 253.0, 285.0] {
        let (boxes, plan) = opened_in_a_window_of(cx, chip, width).unwrap_or_else(|| panic!("the mode is in the bar of a Thread of {width}"));
        let (plan, rows) = (plan.expect("a menu is open"), rows_of(&boxes, chip.rows));
        let tall = (rows.foot - rows.top + 10.0).min(MENU_HIGH);
        assert!((tall - tall_wide).abs() <= 0.5, "the mode's list at {width} is {tall} tall, and {tall_wide} in a wide Thread: a note is one line, cut, and makes no row taller");
        assert!((plan - plan_wide).abs() <= 0.5 && (plan - tall).abs() <= 0.5, "the plan of the mode's list at {width} says {plan}: {plan_wide} for a wide Thread, {tall} drawn");
    }
}

/// What the agent says under a value of the option: ONE line of words (78 letters, which `cards::short` keeps 42 of), with a family of emoji at the place where
/// the list of a Thread of 226 has to cut it (b995).
const VALUE_NOTE: &str = "Writes in the folder \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466} and nowhere else, and asks before it reaches out";
/// What the agent says of the option at the head of its list: one line of ordinary words, longer than the room of a Thread of 226 holds on a line.
const HEAD_NOTE: &str = "How far the agent may reach on this computer, and what it does without asking first";

/// The agent whose option (names of one letter, so that its chip stands in the bar of a Thread of 226) has a long note at the head of its list and under the middle value.
fn long_option() -> Vec<Event> {
    let model = setting("model", "Model", "model", "a", &[("a", "A", ""), ("b", "B", "")], "");
    let sandbox = setting("sandbox", "B", "other", "r", &[("r", "R", ""), ("w", "W", VALUE_NOTE), ("f", "F", "")], HEAD_NOTE);
    vec![hello(), Event::Settings { items: vec![model, sandbox] }]
}

#[gpui_kit::test]
fn a_note_that_is_one_long_line_stays_inside_the_options_list_in_a_thread_of_226(cx: &mut TestAppContext) {
    // b995 (b973's `Seen, not mended`): a value's note is one line that does not wrap, and the head's note is a line of the room's own width at most; each was a floor under
    // the list's width, and a Thread of 226 (a room of 218) drew the right of the row out of the pane.
    let width = 226.0;
    let (boxes, _) = opened_with(cx, &SANDBOX, long_option(), width).expect("the option's chip is in the bar of a Thread of 226");
    let end = width - EDGE;
    let rows = rows_of(&boxes, "chat-setting-sandbox-");
    assert!(rows.right <= end + 0.5, "the rows end at {}, and the pane's room ends at {end}: {:?}", rows.right, drawn_of(&boxes, &SANDBOX));
    let head = boxes.get("chat-menu-sandbox-note").copied().expect("the head's note is drawn");
    assert!(head.0 + head.2 <= end + 0.5, "the head's note ends at {}, and the pane's room ends at {end}: {:?}", head.0 + head.2, drawn_of(&boxes, &SANDBOX));
    // What the value's note says is the start of what the agent said, cut between whole clusters: the family of emoji is all there or not at all, and the ellipsis
    // follows the last whole one.
    let room = crate::chat_ui::model_menu::room_of(Some((0.0, width)));
    let shown = crate::chat_ui::cards::value_note(VALUE_NOTE, room);
    let kept = shown.strip_suffix('\u{2026}').expect("a note this long is cut, with an ellipsis");
    assert!(VALUE_NOTE.starts_with(kept) && crate::graphemes::is_edge(VALUE_NOTE, kept.len()), "the note is cut at a whole cluster: {shown:?}");
    assert!(!kept.contains('\u{200D}') || kept.contains('\u{1F466}'), "no family of emoji is cut in two: {shown:?}");
    assert!(shown.chars().count() < 42, "the note is cut for the room and not at the 42 letters of a wide list: {shown:?}");
}
