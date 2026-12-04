//! The list of agents has three ways in, and the one list must stand where each of them opens it, in a pane of 200 to 400 points, now that its rows are one line
//! (`build162_agent_list_plain` item 5, the owner's A610): the name of the agent in the head of a Thread, and the row over the field of an empty Thread, which are
//! here, and the row `Agent` of the model's first menu, which is the Thread's own menu and has its pin in `chat_ui::window_tests::agent_list_way_in`. A way in is pressed
//! as a hand would press it, the list that opens is the pane's menu, and what is read is what is drawn: every agent that is here is a row of ONE line, `Add an agent…`
//! is the last line and whole, the card is inside the window, and the way in itself is where it was before the press. No agent runs: the Thread is a stand-in whose
//! session is closed, and the catalogue is the config's own (`own_catalogue`: Alpha and Beta, whose program is `sh`, and Delta, whose program is nowhere).
//!
//! The window is as narrow as the pane in the first two tests (the window of the app is never under 700 points, and a pane of 200 to 400 is one of several side by side
//! or beside the panels): a menu of the layer that the panes' menus are drawn in is kept inside the WINDOW (`controls::popup_layer`,
//! `snap_to_window_with_margin`), so a card of 280 points has room from a window of about 300 points, which is the narrowest that these two ways in are looked at.
//! The third test is the real case, three Threads side by side in a window of 800 points, each pane of about 200 to 400.

use super::super::agent_door_tests::{begins_a_thread, window_of};
use super::super::agent_switch_tests::own_catalogue;
use super::super::popover_kit::{click, spots};
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const HEAD: PaneId = 85;
const ROOM: PaneId = 88;
/// How high the window is.
const HEIGHT: f32 = 700.0;
/// The widths of a window whose Thread is a pane of about 270 to 400 points (a window has its margins round the pane, and the docks are put away when it is this
/// narrow): from the narrowest that has room for the card of the list (280 points and the 8 that it is kept from the window's edge each side) to the widest of 400.
const WIDTHS: [f32; 4] = [300.0, 330.0, 360.0, 410.0];

/// A window with a Thread of the agent Alpha in each of the panes `ids`, which have said nothing (the room over the field is the new room's), over the config's own
/// catalogue and one more name, the longest the catalogue takes (`catalogue::MOST_NAME`, 40 characters: a longer one is a problem of the config and no agent), which
/// no row of a pane this narrow has room for.
fn threads(cx: &mut TestAppContext, home: &TestHome, ids: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let panes: Vec<(PaneId, &'static str)> = ids.iter().map(|id| (*id, "claude")).collect();
    let (guard, handle, ws) = window_of(cx, home, &panes, false);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            own_catalogue(ws);
            ws.config.own_acp.push(crate::config::AcpAgentConfig { name: "An agent whose name is much too long for".to_string(), command: crate::testkit::PROGRAM_HERE.to_string(), ..Default::default() });
        })
    });
    for id in ids {
        begins_a_thread(&ws, *id, "Alpha", home, cx);
    }
    (guard, handle, ws)
}

/// The window is `width` wide, the panes are laid out again for it (the window does that when its bounds change) and a frame is drawn.
fn at_width(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    let got = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(HEIGHT)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            f32::from(window.viewport_size().width)
        })
        .unwrap();
    cx.run_until_parked();
    assert!((got - width).abs() < 0.5, "the window was asked to be {width} wide and is {got}");
}

/// Where the control of this name is drawn now.
fn box_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> [f32; 4] {
    spots(cx, handle, name).get(name).copied().unwrap_or_else(|| panic!("{name} is drawn"))
}

/// What is wrong with the list that is open, read from what is drawn, whichever way in opened it; none where nothing is. The card is inside the window, every agent
/// that is here is a row of one line of the same height that stands inside the card in the order the window gave, and `Add an agent…` is under them, whole.
fn faults_of_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, id: PaneId, width: f32, way: &str) -> Vec<String> {
    let mut faults: Vec<String> = Vec::new();
    macro_rules! wrong {
        ($($why:tt)*) => {
            faults.push(format!("{way} at {width}: {}", format!($($why)*)))
        };
    }
    let list = cx.update(|cx| ws.read(cx).agent_list_for(id, cx)).expect("the Thread has the list");
    let names: Vec<&str> = list.rows.iter().map(|row| row.name.as_str()).collect();
    if list.rows.len() < 3 {
        wrong!("the list has the agents that are here, Alpha, Beta and the long name: {names:?}");
    }
    let seen = spots(cx, handle, "");
    let shown = || seen.keys().filter(|name| name.starts_with("agent-list") || name.starts_with("chat-agent") || name.starts_with("pane-menu")).collect::<Vec<_>>();
    let Some(card) = seen.get("pane-menu").copied() else {
        wrong!("the list is drawn in the layer of the pane's menu: {:?}", shown());
        return faults;
    };
    if card[0] < -0.5 || card[0] + card[2] > width + 0.5 {
        wrong!("the card stands inside the window from side to side: {card:?}");
    }
    if card[1] < -0.5 || card[1] + card[3] > HEIGHT + 0.5 {
        wrong!("the card stands inside the window from top to foot: {card:?}");
    }
    let mut stood: Vec<[f32; 4]> = Vec::new();
    for row in &list.rows {
        let name = format!("agent-list-{}", crate::probe::slug(&row.name, || "agent".to_string()));
        let Some(one) = seen.get(&name).copied() else {
            wrong!("{name} is a row of the list: {:?}", shown());
            continue;
        };
        if one[0] < card[0] - 0.5 || one[0] + one[2] > card[0] + card[2] + 0.5 {
            wrong!("{name} stands inside the card: {one:?} {card:?}");
        }
        if one[3] > crate::controls::MENU_ROW + 0.5 {
            wrong!("{name} is one line tall, not {}: {one:?}", one[3]);
        }
        stood.push(one);
    }
    if !stood.windows(2).all(|pair| pair[1][1] >= pair[0][1] + pair[0][3] - 0.5 && (pair[1][3] - pair[0][3]).abs() <= 0.5) {
        wrong!("the rows are in order and of one height: {stood:?}");
    }
    match (seen.get("chat-agent-add").copied(), stood.last().copied()) {
        (Some(add), Some(last)) => {
            if add[1] < last[1] + last[3] - 0.5 || (add[3] - last[3]).abs() > 0.5 {
                wrong!("`Add an agent…` is under the last row and one line tall: {add:?} {last:?}");
            }
            if add[0] < card[0] - 0.5 || add[0] + add[2] > card[0] + card[2] + 0.5 || add[1] + add[3] > card[1] + card[3] + 0.5 {
                wrong!("`Add an agent…` is inside the card: {add:?} {card:?}");
            }
        }
        (add, _) => wrong!("`Add an agent…` is the last line (drawn: {}): {:?}", add.is_some(), shown()),
    }
    if seen.keys().any(|name| name.ends_with("-lacks") || name == "chat-agent-more") {
        wrong!("no quiet line under a name, no folded row: {:?}", shown());
    }
    faults
}

/// A list is put away, as a choice or a click beside it puts it.
fn put_away(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.close_pane_menu(window, cx))).unwrap();
    cx.run_until_parked();
}

/// Whether two boxes are the same, to half a point.
fn same(one: [f32; 4], other: [f32; 4]) -> bool {
    one.iter().zip(other).all(|(then, now)| (then - now).abs() <= 0.5)
}

#[gpui_kit::test]
fn the_name_in_the_head_of_a_thread_opens_the_list_of_one_line_rows_in_a_pane_of_200_to_400_and_stays_where_it_was(cx: &mut TestAppContext) {
    let home = TestHome::new("way-head");
    let (_guard, handle, ws) = threads(cx, &home, &[HEAD]);
    let name = format!("pane-head-name-{HEAD}");
    let mut faults = Vec::new();
    for width in WIDTHS {
        at_width(cx, handle, width);
        let at_rest = box_of(cx, handle, &name);
        click(cx, handle, "pane-head-", &name);
        if !cx.update(|cx| ws.read(cx).pane_menu.is_some()) {
            faults.push(format!("the name in the head at {width}: a press on the name of a Thread opens a list"));
            continue;
        }
        faults.extend(faults_of_the_list(cx, handle, &ws, HEAD, width, "the name in the head"));
        let open = box_of(cx, handle, &name);
        if !same(at_rest, open) {
            faults.push(format!("the name in the head at {width}: the name is where it was before the press: {at_rest:?} {open:?}"));
        }
        put_away(cx, handle, &ws);
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

// Mended with build305 (the owner's A910, way C: the row over the field is gone at every width): the chain of where the Thread works stands in the foot line from 0 points, shrinking
// from the right (`branch_chip::CHAIN_FROM`; design57 took it at 420 and the row stood under that), so where the foot line has the chain the room over the field does not say it a
// second time, and the ways to the list from such a Thread are the name in the head (the test above) and the tabs of the model's menu (`chat_ui::window_tests::agent_list_way_in`).
// Where the chain does not stand (a Thread that works in no folder) the row is the room's and the press on the agent in it opens the list as it did.
#[gpui_kit::test]
fn the_row_over_the_field_of_an_empty_thread_is_not_said_twice_where_the_foot_line_has_the_chain_and_opens_the_same_list_where_it_stands(cx: &mut TestAppContext) {
    let home = TestHome::new("way-room");
    let (_guard, handle, ws) = threads(cx, &home, &[ROOM]);
    let mut faults = Vec::new();
    for width in WIDTHS {
        at_width(cx, handle, width);
        let drawn = spots(cx, handle, "chat-");
        if drawn.contains_key("chat-where") {
            for row in ["chat-new-agent", "chat-new-folder", "chat-new-where"] {
                if drawn.contains_key(row) {
                    faults.push(format!("the row over the field at {width}: {row} is drawn while the foot line has the chain"));
                }
            }
            continue;
        }
        let at_rest = box_of(cx, handle, "chat-new-agent");
        click(cx, handle, "chat-new-agent", "chat-new-agent");
        if !cx.update(|cx| ws.read(cx).pane_menu.is_some()) {
            faults.push(format!("the row over the field at {width}: a press on the agent in the row opens a list"));
            continue;
        }
        faults.extend(faults_of_the_list(cx, handle, &ws, ROOM, width, "the row over the field"));
        // A Thread that has said nothing has the row `Terminal` first, as the list from the head has it.
        if !spots(cx, handle, "chat-agent-terminal").contains_key("chat-agent-terminal") {
            faults.push(format!("the row over the field at {width}: an empty Thread's list begins with the row Terminal"));
        }
        let open = box_of(cx, handle, "chat-new-agent");
        if !same(at_rest, open) {
            faults.push(format!("the row over the field at {width}: the agent in the row is where it was before the press: {at_rest:?} {open:?}"));
        }
        put_away(cx, handle, &ws);
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

#[gpui_kit::test]
fn the_name_in_the_head_of_each_of_three_threads_side_by_side_opens_the_list_inside_the_window(cx: &mut TestAppContext) {
    // The window of the app is never under 700 points: a pane of 200 to 400 is one of several side by side. Three Threads in a window of 800 points are panes of
    // about 400, 200 and 200 (the window is split in two and the right half in two), and the list of each opens from the head of its own pane and stays inside the
    // window, in rows of one line, whichever pane it is (the card of the right-hand one is moved in from the edge: `snap_to_window_with_margin`).
    let home = TestHome::new("way-three");
    let ids = [HEAD, 86, 87];
    let (_guard, handle, ws) = threads(cx, &home, &ids);
    at_width(cx, handle, 800.0);
    let names: Vec<[f32; 4]> = ids.iter().map(|id| box_of(cx, handle, &format!("pane-head-name-{id}"))).collect();
    assert!(
        names.windows(2).all(|pair| (190.0..=400.0).contains(&(pair[1][0] - pair[0][0]))) && names[2][0] + crate::chat_ui::agent_list::WIDTH > 800.0,
        "the panes are each of about 200 to 400 points, and the card of the last one does not fit from its head to the edge: the heads are at {names:?}"
    );
    let mut faults = Vec::new();
    for (id, at_rest) in ids.iter().zip(&names) {
        let name = format!("pane-head-name-{id}");
        click(cx, handle, "pane-head-", &name);
        if !cx.update(|cx| ws.read(cx).pane_menu.is_some()) {
            faults.push(format!("pane {id}: a press on the name of a Thread opens a list"));
            continue;
        }
        faults.extend(faults_of_the_list(cx, handle, &ws, *id, 800.0, &format!("the name in the head of pane {id}")));
        let open = box_of(cx, handle, &name);
        if !same(*at_rest, open) {
            faults.push(format!("pane {id}: the name is where it was before the press: {at_rest:?} {open:?}"));
        }
        put_away(cx, handle, &ws);
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}
