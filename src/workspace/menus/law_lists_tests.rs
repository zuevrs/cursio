//! The law of a menu of the library read on lists that are made up (`controls::build_menu`, put where a window puts its menus): a few lines, a screenful and four hundred, each asked for at every
//! edge of the smallest window people use and of a big one. The menu stays inside the window, what is more than the window holds scrolls, and the arrow keys keep the lit line in view whichever way
//! they walk. Boxes are read back and nothing of how it looks (a size, a colour, a word, a gap) is pinned.

use super::law_tests::{HEAD, WINDOWS, drawn_box, edges, open_window, outside_by, put_away, resize};
use crate::workspace::popover_kit::spots;
use crate::workspace::*;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// How many lines the lists have: a few, about a screenful, and more than any window holds.
const LISTS: [usize; 3] = [3, 30, 400];

/// How far a line may stand outside the menu's box and still be in view: the width of a rounding.
const SLACK: f32 = 0.5;

/// A menu of `rows` lines made as the window makes its menus. Every line has a box that the window tells by the name `law-line-N`; every ninth has far more words than a menu is wide.
fn stand_in(window: &mut Window, cx: &mut Context<Workspace>, rows: usize) -> Entity<PopupMenu> {
    crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
        for ix in 0..rows {
            menu = menu.item(crate::controls::menu_item(move |_, _| {
                let words = if ix % 9 == 4 { "A line that goes on, much further than any menu is wide. ".repeat(8) } else { format!("Line {ix}") };
                probe::named(
                    div().w_full().h(px(crate::controls::MENU_ROW)).flex().items_center().child(div().min_w_0().truncate().child(words)),
                    move || format!("law-line-{ix}"),
                )
            }));
        }
        menu
    })
}

/// The menu of the pane's head with `rows` lines, asked for at `at`, as it stands once it has arrived: its box. None where nothing is drawn.
fn open(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, rows: usize, at: (f32, f32)) -> Option<[f32; 4]> {
    put_away(cx, handle, workspace);
    let place = gpui_kit::point(gpui_kit::px(at.0), gpui_kit::px(at.1));
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let popup = stand_in(window, cx, rows);
            ws.show_pane_menu(HEAD, place, "A made-up list".to_string(), popup, window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    drawn_box(cx, handle, "pane-menu")
}

/// Whether the box of a line is in the menu's box, the whole of it from its top to its foot.
fn in_view(line: [f32; 4], menu: [f32; 4]) -> bool {
    line[1] >= menu[1] - SLACK && line[1] + line[3] <= menu[1] + menu[3] + SLACK
}

/// The box of the line `ix` as the window drew it.
fn line_box(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) -> Option<[f32; 4]> {
    let name = format!("law-line-{ix}");
    spots(cx, handle, "law-line-").get(&name).copied()
}

#[gpui_kit::test]
fn a_list_of_three_of_thirty_and_of_four_hundred_lines_stays_in_the_window_and_scrolls_where_it_is_more_than_the_window_holds(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx, 0);
    let mut broken = Vec::new();
    for (width, height) in WINDOWS {
        resize(cx, handle, width, height);
        for rows in LISTS {
            for (edge, x, y) in edges(width, height) {
                let case = format!("{rows} lines, {width} by {height}, asked from the {edge}");
                let Some(menu) = open(cx, handle, &workspace, rows, (x, y)) else {
                    broken.push(format!("{case}: nothing is drawn"));
                    continue;
                };
                let over = outside_by(menu, width, height);
                if over > SLACK {
                    broken.push(format!("{case}: its box {menu:?} is {over:.0} points outside the window"));
                }
                let last = line_box(cx, handle, rows - 1);
                match (rows, last) {
                    (_, None) => broken.push(format!("{case}: the last line is not drawn at all")),
                    // A few lines are shown whole: nothing of them is cut off or scrolled away.
                    (3, Some(last)) if !in_view(last, menu) => broken.push(format!("{case}: the last of three lines is out of the menu: line {last:?}, menu {menu:?}")),
                    // Four hundred lines are more than any window holds: the menu is a few lines tall and not as tall as all of them, so that the rest is reached by scrolling.
                    (400, Some(last)) if in_view(last, menu) => broken.push(format!("{case}: the last of four hundred lines is in view, so the menu was not held to its window: {menu:?}")),
                    (400, Some(_)) if menu[3] < 3.0 * crate::controls::MENU_ROW => broken.push(format!("{case}: a list of four hundred is held to {} points, less than three lines", menu[3])),
                    _ => {}
                }
            }
        }
    }
    put_away(cx, handle, &workspace);
    assert!(broken.is_empty(), "a list stays inside its window and scrolls where it is more than the window holds; these do not:\n{}", broken.join("\n"));
}

#[gpui_kit::test]
fn the_arrow_keys_keep_the_lit_line_of_a_long_list_in_view_up_from_the_first_line_and_down_from_the_last(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx, 0);
    let mut broken = Vec::new();
    for (width, height) in WINDOWS {
        resize(cx, handle, width, height);
        for (edge, x, y) in edges(width, height).into_iter().filter(|(edge, ..)| *edge == "top" || *edge == "bottom") {
            let rows = 400;
            let case = format!("{width} by {height}, asked from the {edge}");
            let Some(menu) = open(cx, handle, &workspace, rows, (x, y)) else {
                broken.push(format!("{case}: nothing is drawn"));
                continue;
            };
            // `up` from the first line goes to the last, `down` from there is the first again, and each `down` after it is the next line: the lit line is always the one in view.
            let mut walk: Vec<(&str, usize)> = vec![("up", rows - 1), ("down", 0)];
            walk.extend((1..=25).map(|step| ("down", step)));
            walk.extend([("up", 24), ("up", 23)]);
            for (key, expect) in walk {
                cx.simulate_keystrokes(handle, key);
                cx.run_until_parked();
                arrived(cx, handle);
                match line_box(cx, handle, expect) {
                    None => broken.push(format!("{case}: after `{key}` the line {expect} is not drawn")),
                    Some(line) if !in_view(line, menu) => broken.push(format!("{case}: after `{key}` the lit line {expect} is out of the menu: line {line:?}, menu {menu:?}")),
                    Some(_) => {}
                }
            }
        }
    }
    put_away(cx, handle, &workspace);
    assert!(broken.is_empty(), "the arrow keys keep the lit line in view; these do not:\n{}", broken.join("\n"));
}

/// A frame is drawn and the clock goes past what arrives, so that a read is of what has settled.
fn arrived(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    crate::workspace::popover_kit::arrived(cx, handle, "pane-menu");
    spots(cx, handle, "law-line-");
}

/// Agents that something can be sent to, made up: `count` of them, each with a name of its own, each in a pane that the window has (a list of agents lets go of one whose pane is gone), as
/// `open_window` makes them.
fn agents(count: usize) -> Vec<Recipient> {
    (0..count)
        .map(|ix| Recipient {
            pane: 1_000 + ix as PaneId,
            name: format!("Agent {ix}"),
            place: Some(format!("tab {ix}")),
            tint: widgets::Tint::from(0x4488cc),
            face: widgets::Face::Initials("AG".to_string()),
            look: rail::Look::Idle,
        })
        .collect()
}

/// One of the two lists that the window lays out itself, with `count` agents in it, asked for at `at`: the list that something is sent to one of, and the list of the agents that were at work last.
fn open_agents(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, recent: bool, count: usize, at: (f32, f32)) {
    put_away(cx, handle, workspace);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            if recent {
                let rows = agents(count).into_iter().map(|who| crate::workspace::recent_agents::Row { who, quiet: 0 }).collect();
                ws.recent = Some(crate::workspace::recent_agents::RecentAgents { rows, at: 0, held: Default::default(), place: at });
                window.focus(&ws.recent_focus, cx);
                cx.notify();
            } else {
                ws.open_pick(Send::Ask("words".to_string()), agents(count), window, cx);
                if let Some(pick) = ws.pick.as_mut() {
                    pick.at = at;
                }
            }
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_lists_of_agents_that_the_window_lays_out_itself_stay_inside_it_and_keep_the_lit_row_in_view(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx, 40);
    let mut broken = Vec::new();
    for (width, height) in WINDOWS {
        resize(cx, handle, width, height);
        for (recent, layer, row, many) in [(false, "pick", "pick-", 40_usize), (true, "recent-agents", "recent-agent-", 40)] {
            for (edge, x, y) in edges(width, height) {
                let case = format!("{layer}, {many} agents, {width} by {height}, asked at the {edge}");
                open_agents(cx, handle, &workspace, recent, many, (x, y));
                let Some(card) = drawn_box(cx, handle, layer) else {
                    broken.push(format!("{case}: nothing is drawn"));
                    continue;
                };
                let over = outside_by(card, width, height);
                if over > SLACK {
                    broken.push(format!("{case}: its box {card:?} is {over:.0} points outside the window"));
                }
                let rows_box = spots(cx, handle, layer).get(&format!("{layer}-rows")).copied();
                let Some(rows_box) = rows_box else {
                    broken.push(format!("{case}: its rows are not drawn as a list of their own"));
                    continue;
                };
                // Home and End and the arrows walk the list: the lit row is the one that is in view, whichever end it is at.
                for (key, lit) in [("end", many - 1), ("home", 0), ("down", 1), ("down", 2), ("end", many - 1), ("up", many - 2)] {
                    cx.simulate_keystrokes(handle, key);
                    cx.run_until_parked();
                    crate::workspace::popover_kit::arrived(cx, handle, layer);
                    let line = spots(cx, handle, row).get(&format!("{row}{lit}")).copied();
                    match line {
                        None => broken.push(format!("{case}: after `{key}` the row {lit} is not drawn")),
                        Some(line) if !in_view(line, rows_box) => broken.push(format!("{case}: after `{key}` the lit row {lit} is out of its list: row {line:?}, list {rows_box:?}")),
                        Some(_) => {}
                    }
                }
            }
        }
    }
    put_away(cx, handle, &workspace);
    assert!(broken.is_empty(), "a list of agents stays inside its window and keeps the lit row in view; these do not:\n{}", broken.join("\n"));
}
