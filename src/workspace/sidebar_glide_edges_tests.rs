//! The tab list's ground leaves WITH its rows, and comes back with them (his A1163g, 2026-11-29 12:07: «еще заметил анимацию скрытия сайдбара. он сам исчезает быстрее (его фон) чем табы в нем»).
//!
//! The list in the layout paints no fill of its own: its ground is the window's, and the card of the first pane covers that ground from its left edge on, so the ground that the list has is
//! what lies at the left of that card. The card glides on the list's curve (`sidebar::sway_offset`, `widgets::list_way`). The rows used to move on another one: the column was kept whole over
//! the panes and its rows faded on the curve turned the other way round and slid by twelve points, so for most of the time a row stood over the card, or the ground that the rows were
//! drawn on had gone already. The rule that a person can check by eye is one sentence: while the list goes away, and while it comes back, its ground and its rows are one thing on one
//! curve, so at no moment is a row drawn outside the ground, and the ground is never gone while a row still shows.
//!
//! This reads the two edges and nothing else: the right edge of the ground (the left edge of the first card, which `pane-head-N` is one point inside of) and the right edge of every row that
//! can be seen (`side-tab-N`, the short ones and one whose title does not fit), in a frame at each of seven moments of `widgets::MOTION`, going and coming, in the Glass and in the Classic look,
//! dark and light. No size, time or colour is pinned: only that the rows end at or before the ground does (the rounding of a probe apart), and that no row is seen where the ground has gone.
//! The drawer of a list that hides is read the same way: it was not at fault, for the box that is its ground is the box that holds its rows.

use super::door_tests::tab_of;
use super::sidebar_hide_tests::{GUTTER, draw, edit, motion, open_glass, pass, settle, up};
use super::*;
use crate::config::{InterfaceStyle, TabsHide, TabsSide};
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The pane of the first tab: its card is the one that lies on the ground at the list's right edge.
const FIRST: PaneId = 100;

/// How many tabs the list has: two with short titles (`open_glass` makes them) and one whose title is longer than its row.
const TABS: u32 = 3;
const LONG_TITLE: &str = "a tab whose title goes on and on past the end of its row, as the title of a long task does";

/// The seven moments of a move that are read, as shares of `widgets::MOTION`: the frame of the door itself, the steep part of the curve, the middle, and the end, where the ground is all but gone.
const MOMENTS: [f32; 7] = [0.0, 0.05, 0.12, 0.25, 0.45, 0.7, 0.93];

/// How far past the ground a row may reach before it is outside it, in points: the rounding of a probe and no more.
const SLACK: f32 = 0.5;

/// How clear a row has to be to be seen at all.
const SEEN: f32 = 0.05;

/// The four looks that the list is read in.
const LOOKS: [(InterfaceStyle, Appearance); 4] = [
    (InterfaceStyle::Glass, Appearance::Dark),
    (InterfaceStyle::Glass, Appearance::Light),
    (InterfaceStyle::Classic, Appearance::Dark),
    (InterfaceStyle::Classic, Appearance::Light),
];

/// What a frame drew of the list: where the ground that the list has ends, and how far to the right the rows that can be seen reach.
#[derive(Clone, Copy, Debug)]
struct Edges {
    /// Milliseconds after the frame of the door.
    ms: u64,
    /// The right edge of the list's ground; none where nothing is drawn that covers the ground from a place on.
    ground: Option<f32>,
    /// The right edge of the right-most row that can be seen; none where no row can be.
    rows: Option<f32>,
}

/// Where the ground that the list has ends in the layout: the card of the first pane begins one point before its head.
fn card_edge() -> Option<f32> {
    crate::probe::drawn_of(&format!("pane-head-{FIRST}")).map(|(x, ..)| x - 1.0)
}

/// Where the drawer's ground ends: its box, which is what holds the rows and, in the Classic, what is filled.
fn drawer_edge_drawn() -> Option<f32> {
    crate::probe::drawn_of("tabs-drawer").map(|(x, _, w, ..)| x + w)
}

/// How far to the right the rows that can be seen reach.
fn rows_edge() -> Option<f32> {
    (0..TABS)
        .filter_map(|ix| crate::probe::drawn_of(&format!("side-tab-{ix}")))
        .filter(|&(_, _, w, _, opacity, ..)| w > 0.0 && opacity > SEEN)
        .map(|(x, _, w, ..)| x + w)
        .reduce(f32::max)
}

/// One move of the list: the person's door (its frame is drawn, no time has passed), then the clock goes to each of the `MOMENTS` and a frame is drawn there, and what the frame drew of the two edges is read.
fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, door: impl FnOnce(&mut TestAppContext), ground: fn() -> Option<f32>) -> Vec<Edges> {
    door(cx);
    cx.run_until_parked();
    draw(cx, handle);
    let whole = crate::widgets::MOTION.as_millis() as f32;
    let mut gone = 0u64;
    let mut read = Vec::new();
    for share in MOMENTS {
        let ms = (whole * share).round() as u64;
        if ms > gone {
            pass(cx, handle, ms - gone);
            gone = ms;
        }
        read.push(Edges { ms, ground: ground(), rows: rows_edge() });
    }
    read
}

/// What is wrong with one move, a line for each moment that is: `rest` is where the ground ends when the list is not drawn (the gutter of the panes, or nothing for the drawer).
fn broken(what: &str, run: &[Edges], rest: f32) -> Vec<String> {
    let mut found = Vec::new();
    for at in run {
        let Some(rows) = at.rows else { continue };
        match at.ground {
            Some(ground) if rows > ground + SLACK => {
                found.push(format!("{what}, {} ms: the rows reach {rows:.1} and the ground ends at {ground:.1}: {:.1} points of rows are outside it", at.ms, rows - ground));
            }
            None if rows > 1.0 => found.push(format!("{what}, {} ms: the rows reach {rows:.1} and nothing is drawn for them to lie on", at.ms)),
            Some(ground) if ground <= rest + 1.0 && rows > 1.0 => {
                found.push(format!("{what}, {} ms: the ground is gone (it ends at {ground:.1}, where the panes rest) and the rows still reach {rows:.1}", at.ms));
            }
            _ => {}
        }
    }
    found
}

/// The window in this interface style and this look, still.
fn wear(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, style: InterfaceStyle, look: Appearance) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.set_interface_style(style, window, cx);
            ws.set_scheme(crate::theme::schemes::default_for(look), window, cx);
        })
    })
    .expect("the window is open");
    settle(cx);
    draw(cx, handle);
}

/// A third tab whose title is longer than its row.
fn add_the_long_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            tab_of(ws, &[100 + TABS - 1], LONG_TITLE, window, cx);
            // The first tab stays the one in front: its card is the one that is read.
            ws.active = 0;
            cx.notify();
        })
    })
    .expect("the window is open");
    settle(cx);
    draw(cx, handle);
}

/// A move that a test reads has to have been seen: the rows are there in at least one frame of it, and the ground in every one that the list is part of.
fn was_seen(what: &str, run: &[Edges], drawn_in_every_frame: bool) {
    assert!(run.iter().any(|at| at.rows.is_some()), "{what}: no row can be seen in any of the {} frames, so there is nothing to read: {run:?}", run.len());
    if drawn_in_every_frame {
        assert!(run.iter().all(|at| at.ground.is_some()), "{what}: the card of the first pane is drawn in every frame: {run:?}");
    }
}

/// The list put away by hand goes, and brought back comes, with its rows at or inside its ground at every moment, in every look.
#[gpui_kit::test]
fn the_rows_of_the_list_are_never_outside_its_ground_going_or_coming_and_the_ground_is_not_gone_while_a_row_shows(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_glass(cx, TabsSide::Left, TabsHide::Never);
    add_the_long_tab(cx, handle, &workspace);
    assert!(motion(cx, true), "motion is on");
    let mut found = Vec::new();
    for (style, look) in LOOKS {
        if matches!(style, InterfaceStyle::Glass) && !crate::theme::glass_supported() {
            continue;
        }
        wear(cx, handle, &workspace, style, look);
        let at = format!("{style:?} {look:?}");
        let going = glide(cx, handle, |cx| edit(cx, &workspace, |ws, cx| ws.put_the_list_away(cx)), card_edge);
        was_seen(&format!("{at}, going"), &going, true);
        assert!(going[0].rows.is_some(), "{at}: the rows are seen in the frame of the door that puts the list away: {going:?}");
        found.extend(broken(&format!("{at}, going"), &going, GUTTER));
        settle(cx);
        draw(cx, handle);
        assert!(rows_edge().is_none(), "{at}: no row is seen when the list has gone");
        let coming = glide(cx, handle, |cx| assert!(edit(cx, &workspace, |ws, cx| ws.bring_back_the_list(cx)), "the list was away"), card_edge);
        was_seen(&format!("{at}, coming"), &coming, true);
        found.extend(broken(&format!("{at}, coming"), &coming, GUTTER));
        settle(cx);
        draw(cx, handle);
        assert!(rows_edge().is_some(), "{at}: the rows are seen when the list is back");
    }
    assert!(found.is_empty(), "rows are outside the ground that the list has, or the ground is gone while they show:\n{}", found.join("\n"));
}

/// The drawer of a list that hides has the same ground and rows: the box that is its ground holds its rows, so none is outside it at any moment, in every look, going and coming.
#[gpui_kit::test]
fn the_rows_of_the_drawer_are_never_outside_its_box_coming_or_going(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_glass(cx, TabsSide::Left, TabsHide::Auto);
    add_the_long_tab(cx, handle, &workspace);
    assert!(motion(cx, true), "motion is on");
    let mut found = Vec::new();
    for (style, look) in LOOKS {
        if matches!(style, InterfaceStyle::Glass) && !crate::theme::glass_supported() {
            continue;
        }
        wear(cx, handle, &workspace, style, look);
        let at = format!("{style:?} {look:?}");
        let coming = glide(cx, handle, |cx| edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx)), drawer_edge_drawn);
        was_seen(&format!("{at}, the drawer coming"), &coming, false);
        found.extend(broken(&format!("{at}, the drawer coming"), &coming, 0.0));
        settle(cx);
        draw(cx, handle);
        assert!(up(cx, &workspace), "{at}: the drawer is up");
        let going = glide(cx, handle, |cx| edit(cx, &workspace, |ws, cx| ws.put_the_drawer_away(cx)), drawer_edge_drawn);
        was_seen(&format!("{at}, the drawer going"), &going, false);
        found.extend(broken(&format!("{at}, the drawer going"), &going, 0.0));
        settle(cx);
        draw(cx, handle);
    }
    assert!(found.is_empty(), "rows are outside the drawer's box:\n{}", found.join("\n"));
}
