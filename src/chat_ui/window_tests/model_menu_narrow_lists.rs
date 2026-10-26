//! The list that opens beside a row of the model's first menu, in a pane that has no room for it beside the menu (`fix84_menu_narrow`: the backlog's
//! `b49`, the list covers the very row that opened it, and `b40`, a list that has no room beside the menu is pushed in over it). The menu is 264 points
//! wide, or 296 with the block of the levels, and its lists are 180 to 340: a pane under some 540 points (700 for the list of thirty models) has room for
//! neither at the right of the menu nor at its left. These open each list of a menu that has a row of each kind, at the widths of a pane from 300 to 690, with
//! the Thread empty (the field in the middle of the pane) and with a turn in it (the field at the foot), and read the boxes: the lit row's, the list's and the
//! menu's. The pane of these tests is the window, so the window's edge is the pane's, and the margin that a list is kept from it is `model_menu::EDGE`.

use super::effort_card::without_motion;
use super::*;
use crate::chat_options::fixtures;
use serde_json::json;

type Rect = (f32, f32, f32, f32);

/// How near the pane's edge a list is kept (`model_menu::EDGE`), and how far a list that stands beside its row reaches over the row's top, so that its first
/// line is level with it (`model_menu::REACH`, the list's own padding).
const EDGE: f32 = 4.0;
const REACH: f32 = 4.0;
/// The widths of a pane that the task of the backlog's `b49` names.
const WIDTHS: [f32; 7] = [300.0, 360.0, 410.0, 480.0, 500.0, 560.0, 690.0];

/// An agent that says it has a choice of the window, of its model, of its mode and of how much it thinks (four levels: the block under the rows).
fn every_row() -> Vec<chat::Setting> {
    fixtures::learned(&json!({
        "sessionId": "narrow-s1",
        "configOptions": [
            {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "default", "options": [
                {"value": "default", "name": "Default"}, {"value": "plan", "name": "Plan"}, {"value": "auto", "name": "Auto"}
            ]},
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "opus", "options": [
                {"value": "opus", "name": "Opus 4.5"}, {"value": "sonnet", "name": "Sonnet 4.5"}, {"value": "haiku", "name": "Haiku 4.5"}
            ]},
            {"id": "context", "name": "Context", "category": "other", "type": "select", "currentValue": "200k", "options": [
                {"value": "200k", "name": "200K"}, {"value": "1m", "name": "1M"}
            ]},
            {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "medium", "options": [
                {"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"}, {"value": "high", "name": "High"}, {"value": "max", "name": "Max"}
            ]},
        ]
    }))
}

/// Seven levels are too many for a track: the agent keeps its row of `Effort` and the list that the row opens, as tall as a list of levels gets.
fn seven_levels() -> Vec<chat::Setting> {
    let levels = ["off", "minimal", "low", "medium", "high", "xhigh", "max"];
    let choices = levels
        .iter()
        .map(|level| chat::Choose { value: (*level).into(), name: level.to_uppercase()[..1].to_string() + &level[1..], note: String::new(), group: String::new() })
        .collect();
    let effort = chat::Setting { id: "effort".into(), name: "Effort".into(), category: "thought_level".into(), current: "medium".into(), choices, note: String::new() };
    vec![models_of(&[("", "a", "Alpha", ""), ("", "b", "Beta", ""), ("", "c", "Gamma", "")], "a"), effort]
}

/// A gateway's thirty models in seven groups: the list of the row Model has a field to search it with, is as wide as a list gets (340) and as tall (360).
fn gateway() -> Vec<chat::Setting> {
    vec![thirty_models(), levels_of("medium")]
}

/// One list to open: what to call it, who the agent is, what it says of its settings, and the row of the first menu that opens it.
struct Case {
    what: &'static str,
    who: &'static str,
    items: Vec<chat::Setting>,
    row: &'static str,
    /// How wide the list is at least (`model_menu::least_width`): what the menu asks the window for.
    least: f32,
}

fn cases() -> Vec<Case> {
    vec![
        Case { what: "Context", who: "Claude", items: every_row(), row: "context", least: 180.0 },
        Case { what: "Model (3)", who: "Claude", items: every_row(), row: "model", least: 260.0 },
        Case { what: "Mode", who: "Claude", items: every_row(), row: "mode", least: 260.0 },
        Case { what: "Effort (7 levels)", who: "Claude", items: seven_levels(), row: "effort", least: 180.0 },
        Case { what: "Model (30)", who: "omp", items: gateway(), row: "model", least: 340.0 },
    ]
}

/// A turn of a conversation: with it the Thread is no longer empty and its field stands at the foot of the pane.
fn a_turn() -> Vec<Event> {
    vec![
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done, nothing was left over.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// What one list drew: the first menu, the lit row and the list.
#[derive(Clone, Copy, Debug)]
struct Seen {
    menu: Rect,
    row: Rect,
    list: Rect,
}

/// The first menu of `case` in a pane `width` wide and `height` high, its row pressed, and what is drawn. None where the agent has no such row.
fn open_list(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, case: &Case, (width, height): (f32, f32)) -> Option<Seen> {
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(height)));
            window.bounds_changed(cx);
            terminal.update(cx, |terminal, cx| {
                let hello = Event::Hello { who: case.who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
                terminal.hears(&[hello, Event::Settings { items: case.items.clone() }], cx);
            });
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
            window.click(("setting", chip_of(&case.items, "model")), cx);
            window.render_frame(cx);
            let first = drawn_again(window, cx);
            let row = format!("chat-model-row-{}", case.row);
            if !first.contains_key(&row) {
                return first;
            }
            click_on(window, cx, &row);
            drawn_again(window, cx)
        })
        .unwrap();
    let (menu, row, list) = (boxes.get("chat-model-menu")?, boxes.get(&format!("chat-model-row-{}", case.row))?, boxes.get("chat-model-side")?);
    Some(Seen { menu: *menu, row: *row, list: *list })
}

/// How much two boxes have in common in width and in height (they lie over one another when both are above half a point).
fn overlap(a: Rect, b: Rect) -> (f32, f32) {
    shared(a, b)
}

/// Whether the list stands at one side of the menu, entirely: at its right or at its left.
fn is_beside(seen: &Seen) -> bool {
    seen.list.0 >= seen.menu.0 + seen.menu.2 - 0.5 || seen.list.0 + seen.list.2 <= seen.menu.0 + 0.5
}

/// What the window has room for beside the menu at this width, as the rule asks it (the list at its least width, with the 2 points that stand between it
/// and the menu, and `EDGE` from the window's edge): at the right, at the left, or at neither.
fn room_beside(seen: &Seen, least: f32, width: f32) -> (bool, bool) {
    let list = least + 2.0;
    (seen.menu.0 + seen.menu.2 + list + EDGE <= width, seen.menu.0 - list >= EDGE)
}

/// Where the rule puts the list of a lit row: beside the menu where the window has room, else under the row, else over it, else under it all the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stand {
    Beside,
    Below,
    Above,
    Neither,
}

/// Which of the places `seen` is in the pane's `height` the rule has for the list: what the room asks, not where the list was drawn.
fn stand_for(case: &Case, seen: &Seen, (width, height): (f32, f32)) -> Stand {
    let (room_right, room_left) = room_beside(seen, case.least, width);
    if room_right || room_left {
        Stand::Beside
    } else if seen.row.1 + seen.row.3 + seen.list.3 <= height - EDGE + 0.5 {
        Stand::Below
    } else if seen.row.1 - seen.list.3 >= EDGE - 0.5 {
        Stand::Above
    } else {
        Stand::Neither
    }
}

/// What is wrong with how `seen` stands in a pane `width` wide and `height` high, as lines for a table; none where nothing is.
fn faults(case: &Case, seen: &Seen, (width, height): (f32, f32)) -> Vec<String> {
    let mut faults = Vec::new();
    let (menu, row, list) = (seen.menu, seen.row, seen.list);
    // The list never covers the row that opened it, the very thing a person looks at to see which row he pressed.
    let (across, down) = overlap(list, row);
    if across > 0.5 && down > 0.5 {
        faults.push(format!("the list covers the row that opened it ({across:.0} wide, {down:.0} high)"));
    }
    // The menu is inside the pane, and the list is: from `EDGE` of the pane's edges where it is no wider than the pane leaves room for, and at the left edge where
    // it is wider (a list of 340 points in a pane of 300 cannot be inside it).
    if menu.0 < -0.5 || menu.0 + menu.2 > width + 0.5 {
        faults.push(format!("the menu is not inside the pane: {menu:?}"));
    }
    if list.2 + 2.0 * EDGE <= width {
        if list.0 < EDGE - 0.5 || list.0 + list.2 > width - EDGE + 0.5 {
            faults.push(format!("the list is not inside the pane, EDGE from its sides: {list:?}"));
        }
    } else if list.0 > EDGE + 0.5 {
        faults.push(format!("a list wider than the pane has its left edge at the pane's: {list:?}"));
    }
    match stand_for(case, seen, (width, height)) {
        Stand::Beside => {
            // Where there is room beside the menu the list is where it always was: at the right (or at the left where only there is room), level with its row.
            if !is_beside(seen) {
                faults.push(format!("there is room beside the menu and the list is not beside it: {list:?} {menu:?}"));
            }
            if (list.1 - (row.1 - REACH)).abs() > 2.0 && list.1 + list.3 < height - EDGE - 1.0 {
                faults.push(format!("the list beside the menu is not level with its row: {list:?} {row:?}"));
            }
            if list.1 < EDGE - 0.5 || list.1 + list.3 > height - EDGE + 0.5 {
                faults.push(format!("the list beside the menu is not inside the pane from the top and the foot: {list:?}"));
            }
        }
        place => {
            // No room beside it: BELOW the lit row, its top at the row's bottom edge, where the pane has room below; else ABOVE it, its bottom at the row's top
            // edge; else under it all the same, with the foot of the list cut off, and never over the row.
            match place {
                Stand::Below if (list.1 - (row.1 + row.3)).abs() > 1.0 => {
                    faults.push(format!("no room beside, room below: the list's top is not the row's bottom edge: {list:?} {row:?}"));
                }
                Stand::Above if (list.1 + list.3 - row.1).abs() > 1.0 => {
                    faults.push(format!("no room beside nor below, room above: the list's bottom is not the row's top edge: {list:?} {row:?}"));
                }
                Stand::Neither if list.1 < row.1 + row.3 - 1.0 => {
                    faults.push(format!("no room anywhere: the list rises over the row: {list:?} {row:?}"));
                }
                _ => {}
            }
            if place != Stand::Neither && (list.1 < EDGE - 0.5 || list.1 + list.3 > height - EDGE + 0.5) {
                faults.push(format!("the list is not inside the pane from the top and the foot, where it has room at one side of its row: {list:?}"));
            }
            // Sideways it begins at the menu's left edge, which a pointer that leaves the row is over, and is pushed in from the pane's edges (to the left
            // one where it is wider than the pane).
            let begins = menu.0.max(EDGE);
            let wanted = if begins + list.2 <= width - EDGE { begins } else { (width - EDGE - list.2).max(EDGE) };
            if (list.0 - wanted).abs() > 1.0 {
                faults.push(format!("the list does not begin at the menu's left edge (or pushed in from the pane's): at {} for {wanted}: {list:?} {menu:?}", list.0));
            }
        }
    }
    faults
}

/// Every list of every case at every width of the backlog, at these heights of a pane: a table of what is wrong, one line each, which of the places of `Stand`
/// were met, and the numbers of all of the lists on the error output (`--nocapture`).
fn table(cx: &mut TestAppContext, said: Vec<Event>, heights: &[f32]) -> (Vec<String>, Vec<Stand>) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let (mut wrong, mut met) = (Vec::new(), Vec::new());
    let mut opened = 0;
    without_motion(cx, |cx| {
        for case in cases() {
            for &height in heights {
                for width in WIDTHS {
                    let Some(seen) = open_list(cx, handle, &terminal, &view, &case, (width, height)) else { continue };
                    opened += 1;
                    eprintln!("{:<18} {width:>4} x {height:<4} menu {:?} row {:?} list {:?}", case.what, seen.menu, seen.row, seen.list);
                    let stand = stand_for(&case, &seen, (width, height));
                    if !met.contains(&stand) {
                        met.push(stand);
                    }
                    for fault in faults(&case, &seen, (width, height)) {
                        wrong.push(format!("{} in {width} x {height}: {fault}", case.what));
                    }
                }
            }
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    assert!(opened >= 4 * WIDTHS.len() * heights.len(), "most lists opened ({opened}): the rows are named as the menu names them");
    (wrong, met)
}

#[gpui_kit::test]
fn in_a_pane_from_300_to_690_no_list_covers_its_row_in_an_empty_thread_and_each_stands_inside_the_pane(cx: &mut TestAppContext) {
    let (wrong, met) = table(cx, vec![], &[760.0]);
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
    // The field is in the middle of the pane, so there is room under every row; a run that met no list beside the menu or none under its row says nothing.
    assert!(met.contains(&Stand::Beside) && met.contains(&Stand::Below), "a list was beside the menu and a list was under its row: {met:?}");
}

// With a turn in it the field is at the foot and the menu is over the chip, so the lists of the lower rows have little room under them: in a pane of 760 (the
// window's least of 804 less its bar) a list of the levels or of thirty models cannot go under its row and goes over it; 560 is a pane that is too short for the
// tallest list at either side of a row, which only a window that is made smaller by hand than the app's own least has.
#[gpui_kit::test]
fn in_a_pane_from_300_to_690_no_list_covers_its_row_in_a_thread_with_a_turn_in_it_and_each_stands_inside_the_pane(cx: &mut TestAppContext) {
    let (wrong, met) = table(cx, a_turn(), &[760.0, 560.0]);
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
    for stand in [Stand::Beside, Stand::Below, Stand::Above, Stand::Neither] {
        assert!(met.contains(&stand), "a list was in the place {stand:?}, so that the rule for it is read: {met:?}");
    }
}
