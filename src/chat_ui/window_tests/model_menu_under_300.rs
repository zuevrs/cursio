//! The first menu of the model, its block of the levels and the lists beside it in a pane under 300 points (`build160_thread_narrow_rest`, item 8; the study
//! `research34`). The menu was 264 points wide, or 296 with the block of the levels, its lists 180 to 340 and the list of agents 280, so in a pane under some 300
//! points the right of what they show was cut off: the value of a row, the end of the track of the levels, the words of a list. Under 300 each is as wide as the
//! pane's room (the pane less `model_menu::EDGE` at each side), and from 300 up they are as they were (`model_menu_narrow_lists` has those widths). The pane is
//! the window here, as in the first two tests of that file, so its edges are the window's.

use super::effort_card::without_motion;
use super::model_menu_narrow_lists::{Case, Pane, cases, every_row, list_boxes, open_list};
use super::*;
use crate::chat_ui::agent_list::AgentList;
use std::rc::Rc;

/// How near the pane's edge the menu and its lists are kept (`model_menu::EDGE`).
const EDGE: f32 = 4.0;
/// The widths of a Thread under 300, from the narrowest that draws its field (174, a pane of 200) to the last point under 300.
const WIDTHS: [f32; 6] = [174.0, 190.0, 200.0, 226.0, 253.0, 299.0];

/// The first menu of an agent that has every row (and the block of four levels), opened in a window `width` points wide, and what is drawn.
fn first_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, width: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(700.0)));
        window.bounds_changed(cx);
        let items = every_row();
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
            terminal.hears(&[hello, Event::Settings { items: items.clone() }], cx);
        });
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.click(("setting", chip_of(&items, "model")), cx);
        window.render_frame(cx);
        drawn_again(window, cx)
    })
    .unwrap()
}

fn box_of(boxes: &Boxes, name: &str, width: f32) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{width}: `{name}` is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-model") || name.starts_with("chat-effort")).collect::<Vec<_>>()))
}

#[gpui_kit::test]
fn the_first_menu_and_its_levels_stand_inside_a_pane_under_300(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    without_motion(cx, |cx| {
        for width in WIDTHS {
            let boxes = first_menu(cx, handle, &terminal, &view, width);
            let (menu, card, track) = (box_of(&boxes, "chat-model-menu", width), box_of(&boxes, "chat-effort-card", width), box_of(&boxes, "chat-effort-track", width));
            assert!(menu.0 >= EDGE - 0.5 && menu.0 + menu.2 <= width - EDGE + 0.5, "{width}: the menu stands inside the pane, an edge from its sides: {menu:?}");
            assert!(card.0 >= menu.0 - 0.5 && card.0 + card.2 <= menu.0 + menu.2 + 0.5, "{width}: the block of the levels stands inside the menu: {card:?} {menu:?}");
            assert!(track.0 >= card.0 - 0.5 && track.0 + track.2 <= card.0 + card.2 + 0.5, "{width}: the track stands inside the block: {track:?} {card:?}");
            // The value of a row is cut by the row, not by the pane: its right edge is the row's.
            let row = box_of(&boxes, "chat-model-row-model", width);
            assert!(row.0 + row.2 <= menu.0 + menu.2 + 0.5, "{width}: a row ends inside the menu: {row:?} {menu:?}");
        }
        // From 300 on the menu is as wide as the block of the levels makes it (296), where the pane has the room.
        let wide = first_menu(cx, handle, &terminal, &view, 520.0);
        let menu = box_of(&wide, "chat-model-menu", 520.0);
        assert!((menu.2 - 296.0).abs() <= 0.5, "a pane of 520 has the menu as it was: {menu:?}");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}

#[gpui_kit::test]
fn a_list_beside_a_row_stands_inside_a_pane_under_300(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // The window says that the Thread can be switched to another agent, so the first menu has the row `Agent` and a list of its own.
    view.update(cx, |view, _| view.set_agents_source(Rc::new(|_: &gpui_kit::App| Some(AgentList { current: "Claude".into(), ..AgentList::default() }))));
    let mut lists = cases();
    lists.push(Case { what: "Agent", who: "Claude", items: every_row(), row: "agent", least: 280.0 });
    let mut opened = 0;
    without_motion(cx, |cx| {
        for case in &lists {
            for width in WIDTHS {
                let pane = Pane { left: 0.0, width, right: 0.0, height: 700.0 };
                // A case that the agent has no row for opens nothing (as in `model_menu_narrow_lists`): what opens is counted below.
                let Some(seen) = open_list(cx, handle, &terminal, &view, case, pane) else { continue };
                opened += 1;
                let (menu, list) = (seen.menu, seen.list);
                assert!(menu.0 >= EDGE - 0.5 && menu.0 + menu.2 <= width - EDGE + 0.5, "{} at {width}: the menu stands inside the pane: {menu:?}", case.what);
                assert!(list.0 >= EDGE - 0.5 && list.0 + list.2 <= width - EDGE + 0.5, "{} at {width}: the list stands inside the pane, an edge from its sides: {list:?}", case.what);
            }
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    assert!(opened >= 4 * WIDTHS.len(), "most lists opened ({opened}): the rows are named as the menu names them");
}

#[gpui_kit::test]
fn a_long_name_is_cut_by_its_row_and_not_by_the_edge_of_a_list_in_a_pane_under_300(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let case = cases().into_iter().find(|case| case.what == "Model (long names)").expect("the case of the long names");
    without_motion(cx, |cx| {
        for width in WIDTHS {
            let boxes = list_boxes(cx, handle, &terminal, &view, &case, Pane { left: 0.0, width, right: 0.0, height: 700.0 });
            let list = box_of(&boxes, "chat-model-side", width);
            for value in ["long-a", "long-b", "long-c"] {
                let (row, title) = (box_of(&boxes, &format!("chat-setting-model-{value}"), width), box_of(&boxes, &format!("chat-menu-model-{value}-title"), width));
                assert!(row.0 >= list.0 - 0.5 && row.0 + row.2 <= list.0 + list.2 + 0.5, "{width}: the row of {value} stands inside its list: {row:?} {list:?}");
                // The name was cut for a list of 340 points, so in a list of the pane's room it ran on to the list's edge and was cut there with no ellipsis.
                assert!(title.0 + title.2 <= row.0 + row.2 + 0.5, "{width}: the name of {value} ends inside its row, with its ellipsis: {title:?} {row:?}");
            }
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}
