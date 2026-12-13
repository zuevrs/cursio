//! The list that opens beside a row of the model's first menu, in a pane that has no room for it beside the menu (`fix84_menu_narrow`: the backlog's
//! `b49`, the list covers the very row that opened it, and `b40`, a list that has no room beside the menu is pushed in over it). The menu is 264 points
//! wide, or 296 with the block of the levels, and its lists are 180 to 340: a pane under some 540 points (700 for the list of thirty models) has room for
//! neither at the right of the menu nor at its left. These open each list of a menu that has a row of each kind, at the widths of a pane from 300 to 690, with
//! the Thread empty (the field in the middle of the pane) and with a turn in it (the field at the foot), and read the boxes: the lit row's, the list's and the
//! menu's. The pane of the first two tests is the window, so the window's edge is the pane's, and the margin that a list is kept from it is
//! `model_menu::EDGE`; the third has the pane that the app has, narrower than its window by a rail and a margin.

use super::effort_card::without_motion;
use super::*;
use crate::testkit::chat_options::fixtures;
use gpui_kit::{Context, IntoElement, Render};
use serde_json::json;

type Rect = (f32, f32, f32, f32);

/// How near the pane's edge a list is kept (`model_menu::EDGE`), and how far a list that stands beside its row reaches over the row's top, so that its first
/// line is level with it (`model_menu::REACH`, the list's own padding).
const EDGE: f32 = 4.0;
const REACH: f32 = 4.0;
/// The widths of a pane that the task of the backlog's `b49` names.
const WIDTHS: [f32; 7] = [300.0, 360.0, 410.0, 480.0, 500.0, 560.0, 690.0];

/// An agent that says it has a choice of the window, of its model, of its mode and of how much it thinks (four levels: the block under the rows).
pub(super) fn every_row() -> Vec<chat::Setting> {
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

/// A gateway of ten models, three of which have names that no row has room for: ninety letters, thirty families of emoji and three lines of Hebrew (b887, b920).
fn long_names() -> Vec<chat::Setting> {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let hebrew = "\u{5de}\u{5d5}\u{5d3}\u{5dc} \u{5e9}\u{5e4}\u{5d4} \u{5d2}\u{5d3}\u{5d5}\u{5dc} \u{5de}\u{5d0}\u{5d5}\u{5d3} ".repeat(3);
    let mut list: Vec<(String, String)> = (1..=7).map(|n| (format!("short{n}"), format!("Model {n}"))).collect();
    list.extend([("long-a".to_string(), "m".repeat(90)), ("long-b".to_string(), family.repeat(30)), ("long-c".to_string(), hebrew)]);
    let rows: Vec<(&str, &str, &str, &str)> = list.iter().map(|(value, name)| ("", value.as_str(), name.as_str(), "")).collect();
    vec![models_of(&rows, "short1"), levels_of("medium")]
}

/// One list to open: what to call it, who the agent is, what it says of its settings, and the row of the first menu that opens it.
pub(super) struct Case {
    pub(super) what: &'static str,
    pub(super) who: &'static str,
    pub(super) items: Vec<chat::Setting>,
    pub(super) row: &'static str,
    /// How wide the list is at least (`model_menu::least_width`): what the menu asks the window for.
    pub(super) least: f32,
}

pub(super) fn cases() -> Vec<Case> {
    vec![
        Case { what: "Context", who: "Claude", items: every_row(), row: "context", least: 180.0 },
        Case { what: "Model (3)", who: "Claude", items: every_row(), row: "model", least: 260.0 },
        // The mode is a row of the first menu again (the owner's A1399), and its list asks the window for `access::MENU_MIN`, the width of the list of an agent that has a plan for it.
        Case { what: "Mode", who: "Claude", items: every_row(), row: "mode", least: 280.0 },
        Case { what: "Effort (7 levels)", who: "Claude", items: seven_levels(), row: "effort", least: 180.0 },
        // MENDED for `build72_omp_windows_2` q1: the gateway is OpenCode's, since omp's Model row opens its window and no list.
        Case { what: "Model (30)", who: "OpenCode", items: gateway(), row: "model", least: 340.0 },
        // Rows with the star's place and names longer than the row (`fix204` t6, b887): the list is as wide as a list gets and stands inside the pane.
        Case { what: "Model (long names)", who: "Claude", items: long_names(), row: "model", least: 340.0 },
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

/// The pane that a list is opened in: how far its left edge is from the window's, how wide and how high it is, and how far its right edge is from the
/// window's. The window is as wide as the three together.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pane {
    pub(super) left: f32,
    pub(super) width: f32,
    pub(super) right: f32,
    pub(super) height: f32,
}

impl Pane {
    fn window(&self) -> f32 {
        self.left + self.width + self.right
    }

    /// Where the pane's sides are in the window.
    fn span(&self) -> (f32, f32) {
        (self.left, self.left + self.width)
    }
}

/// What one list drew: the first menu, the lit row and the list.
#[derive(Clone, Copy, Debug)]
pub(super) struct Seen {
    pub(super) menu: Rect,
    pub(super) row: Rect,
    pub(super) list: Rect,
}

/// A Thread as the pane of the app holds it: with room beside it that is not the pane's (a rail at the left, a panel or the window's margin at the right),
/// and the pane is what is left between them (`effort_card_widths` has the same one).
struct Between {
    chat: Entity<ChatView>,
    left: f32,
    right: f32,
}

impl Render for Between {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().pl(px(self.left)).pr(px(self.right)).child(div().flex_1().min_w_0().child(self.chat.clone()))
    }
}

/// A window with the Thread of Claude's pane between margins of `left` and `right` points.
fn in_a_pane(cx: &mut TestAppContext, (left, right): (f32, f32), said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, first, _terminal, view) = chat_window(cx, true, said);
    let theme = Theme::new(Appearance::Dark);
    let terminal = view.read_with(cx, |view, _| view.terminal.clone());
    // The window of the chat alone only lent its conversation: it is not the window that is looked at.
    cx.update_window(first, |_, window, _| window.remove_window()).unwrap();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(gpui_kit::point(px(0.0), px(0.0)), gpui_kit::size(px(1000.0), px(760.0))))),
        ..Default::default()
    };
    let (handle, chat) = cx.update(|cx| {
        let (handle, app) = gpui_kit::open_window(options, cx, |window, cx| {
            let chat = cx.new(|cx| {
                let mut view = ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx);
                view.draft_task = None;
                view.mentions = Default::default();
                view
            });
            cx.new(|_| Between { chat, left, right })
        })
        .expect("a window");
        let chat = app.read(cx).chat.clone();
        (handle, chat)
    });
    (guard, handle, terminal, chat)
}

/// The first menu of `case` in `pane`, its row pressed, and what is drawn. None where the agent has no such row.
pub(super) fn open_list(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, case: &Case, pane: Pane) -> Option<Seen> {
    let boxes = list_boxes(cx, handle, terminal, view, case, pane);
    let (menu, row, list) = (boxes.get("chat-model-menu")?, boxes.get(&format!("chat-model-row-{}", case.row))?, boxes.get("chat-model-side")?);
    Some(Seen { menu: *menu, row: *row, list: *list })
}

/// Every box that is drawn with the first menu of `case` in `pane` and its row pressed (`open_list` reads three of them).
pub(super) fn list_boxes(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, case: &Case, pane: Pane) -> Boxes {
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(pane.window()), px(pane.height)));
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
        .unwrap()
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
fn room_beside(seen: &Seen, least: f32, window: f32) -> (bool, bool) {
    let list = least + 2.0;
    (seen.menu.0 + seen.menu.2 + list + EDGE <= window, seen.menu.0 - list >= EDGE)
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
fn stand_for(case: &Case, seen: &Seen, pane: Pane) -> Stand {
    let (room_right, room_left) = room_beside(seen, case.least, pane.window());
    if room_right || room_left {
        Stand::Beside
    } else if seen.row.1 + seen.row.3 + seen.list.3 <= pane.height - EDGE + 0.5 {
        Stand::Below
    } else if seen.row.1 - seen.list.3 >= EDGE - 0.5 {
        Stand::Above
    } else {
        Stand::Neither
    }
}

/// What is wrong with how `seen` stands in `pane`, as lines for a table; none where nothing is.
fn faults(case: &Case, seen: &Seen, pane: Pane) -> Vec<String> {
    let mut faults = Vec::new();
    let (menu, row, list) = (seen.menu, seen.row, seen.list);
    let (from, to) = pane.span();
    // The list never covers the row that opened it, the very thing a person looks at to see which row he pressed.
    let (across, down) = overlap(list, row);
    if across > 0.5 && down > 0.5 {
        faults.push(format!("the list covers the row that opened it ({across:.0} wide, {down:.0} high)"));
    }
    // The menu is inside the pane.
    if menu.0 < from - 0.5 || menu.0 + menu.2 > to + 0.5 {
        faults.push(format!("the menu is not inside the pane: {menu:?}"));
    }
    match stand_for(case, seen, pane) {
        Stand::Beside => {
            // Where there is room beside the menu the list is where it always was: at the right (or at the left where only there is room), level with its row,
            // and inside the WINDOW, which is what the library keeps it in (the pane is less than the window where a rail and a margin stand beside it).
            if !is_beside(seen) {
                faults.push(format!("there is room beside the menu and the list is not beside it: {list:?} {menu:?}"));
            }
            if (list.1 - (row.1 - REACH)).abs() > 2.0 && list.1 + list.3 < pane.height - EDGE - 1.0 {
                faults.push(format!("the list beside the menu is not level with its row: {list:?} {row:?}"));
            }
            if list.0 < EDGE - 0.5 || list.0 + list.2 > pane.window() - EDGE + 0.5 {
                faults.push(format!("the list beside the menu is not inside the window: {list:?}"));
            }
            if list.1 < EDGE - 0.5 || list.1 + list.3 > pane.height - EDGE + 0.5 {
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
            if place != Stand::Neither && (list.1 < EDGE - 0.5 || list.1 + list.3 > pane.height - EDGE + 0.5) {
                faults.push(format!("the list is not inside the pane from the top and the foot, where it has room at one side of its row: {list:?}"));
            }
            // Sideways it begins at the menu's left edge, which a pointer that leaves the row is over, and is pushed in from the PANE's edges; a list that is
            // wider than the pane's room (the models' with their field, 340, in a pane of 300) is pushed in from the WINDOW's edges instead, so that none of
            // it is cut off by the window (the mend of the round r98: `chat_options_gui.sh` saw such a list run 18 points past the window's right edge).
            let (from, to) = if list.2 <= to - from - 2.0 * EDGE { (from, to) } else { (0.0, pane.window()) };
            let begins = menu.0.max(from + EDGE);
            let wanted = if begins + list.2 <= to - EDGE { begins } else { (to - EDGE - list.2).max(from + EDGE) };
            if (list.0 - wanted).abs() > 1.0 {
                faults.push(format!("the list does not begin at the menu's left edge (or pushed in from the pane's): at {} for {wanted}: {list:?} {menu:?}", list.0));
            }
        }
    }
    faults
}

/// Every list of every case at every width of the backlog, at these heights of a pane that has these margins (none: the pane is the window): a table of
/// what is wrong, one line each, which of the places of `Stand` were met, and the numbers of all of the lists on the error output (`--nocapture`).
fn table(cx: &mut TestAppContext, said: Vec<Event>, heights: &[f32], margins: (f32, f32)) -> (Vec<String>, Vec<Stand>) {
    let (_guard, handle, terminal, view) = if margins == (0.0, 0.0) { chat_window(cx, true, said) } else { in_a_pane(cx, margins, said) };
    let (mut wrong, mut met) = (Vec::new(), Vec::new());
    let mut opened = 0;
    without_motion(cx, |cx| {
        for case in cases() {
            for &height in heights {
                for width in WIDTHS {
                    let pane = Pane { left: margins.0, width, right: margins.1, height };
                    let Some(seen) = open_list(cx, handle, &terminal, &view, &case, pane) else { continue };
                    opened += 1;
                    eprintln!("{:<18} {width:>4} x {height:<4} menu {:?} row {:?} list {:?}", case.what, seen.menu, seen.row, seen.list);
                    let stand = stand_for(&case, &seen, pane);
                    if !met.contains(&stand) {
                        met.push(stand);
                    }
                    for fault in faults(&case, &seen, pane) {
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
    let (wrong, met) = table(cx, vec![], &[760.0], (0.0, 0.0));
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
    // The field is in the middle of the pane, so there is room under every row; a run that met no list beside the menu or none under its row says nothing.
    assert!(met.contains(&Stand::Beside) && met.contains(&Stand::Below), "a list was beside the menu and a list was under its row: {met:?}");
}

// With a turn in it the field is at the foot and the menu is over the chip, so the lists of the lower rows have little room under them: in a pane of 760 (the
// window's least of 804 less its bar) a list of the levels or of thirty models cannot go under its row and goes over it; 560 is a pane that is too short for the
// tallest list at either side of a row, which only a window that is made smaller by hand than the app's own least has.
// MENDED for `build72_omp_windows_2` q1: the list of thirty models was omp's and in a pane of 560 it was the one that stood where there is no room at either
// side (`Neither`); OpenCode's list, which stands for it now, has 1.5 points to spare above its row there and is `Above`. A pane of 540, made smaller by hand
// as 560 is, is looked at too, where that list has no room at either side.
#[gpui_kit::test]
fn in_a_pane_from_300_to_690_no_list_covers_its_row_in_a_thread_with_a_turn_in_it_and_each_stands_inside_the_pane(cx: &mut TestAppContext) {
    let (wrong, met) = table(cx, a_turn(), &[760.0, 560.0, 540.0], (0.0, 0.0));
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
    // LOOSENED by design57 (the owner's A868 to A874), and said so: the first menu is shorter now (no row `All agents`, no row `Context used`, a strip of 66 points where the block was 120),
    // so no list of this table is left with no room at either side of its row in these heights and `Stand::Neither` is met by none of them. The rule for that place is still held where a list
    // is in it (`faults` above reads every list that is, whichever place it is in); a height that brings one back is not looked for here.
    for stand in [Stand::Beside, Stand::Below, Stand::Above] {
        assert!(met.contains(&stand), "a list was in the place {stand:?}, so that the rule for it is read: {met:?}");
    }
}

// The pane of the app is less than its window by a rail at the left and a margin at the right, and the library keeps a list inside the WINDOW; a list that stands
// over the menu's rows is kept inside the PANE, as the menu is (`inside`), and does not go over the rail (the window is 50 wider than the pane, as the scripts
// that run on a Mac mini have it), unless it is wider than the pane's room: then it is kept inside the window, over the rail, and not cut off at the window's edge.
#[gpui_kit::test]
fn in_a_pane_that_is_narrower_than_its_window_the_list_over_the_menus_rows_stays_inside_the_pane(cx: &mut TestAppContext) {
    let (wrong, met) = table(cx, a_turn(), &[760.0], (24.0, 26.0));
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
    assert!(met.contains(&Stand::Below) && met.contains(&Stand::Above), "a list was under its row and a list was over it: {met:?}");
}
