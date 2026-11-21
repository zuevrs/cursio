//! The Board stands on a solid ground, has a close of its own, and gives way to what a button of the bar or a key opens (fix418): a Board whose
//! ground let the Thread through, and that nothing said how to put away, read as a window that was stuck, and a panel that opened under it read as a
//! button that did nothing. The header over it stands on that ground too while the Board is open (fix441).

use super::*;
use crate::config::{InterfaceStyle, TabsLayout, TabsSide};
use crate::theme::{Appearance, Theme};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::glass_ground_window_tests::{colour, picture, within_a_level};
use crate::workspace::popover_kit::{self, click_at, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn window_of_two(cx: &mut TestAppContext) -> Opened {
    let opened = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[81], "one", window, cx);
        tab_of(&mut ws, &[82], "two", window, cx);
        ws.active = 0;
        ws.open_overview(window, cx);
        ws
    });
    popover_kit::spots(cx, opened.1, "overview-");
    opened
}

fn is_open(cx: &mut TestAppContext, (_, handle, workspace): &Opened) -> bool {
    handle.update(cx, |_, _, cx| workspace.read(cx).overview.is_some()).expect("the window is open")
}

/// What `doing` does to the workspace with the Board open, and whether the Board is still there after it.
fn after(cx: &mut TestAppContext, opened: &Opened, doing: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) -> bool {
    let (_, handle, workspace) = opened;
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| doing(ws, window, cx))).expect("the window is open");
    is_open(cx, opened)
}

#[test]
fn the_ground_of_the_board_is_solid_in_the_glass_look_and_in_the_classic_one() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let classic = Theme::new(appearance);
        let glass = Theme::new(appearance).glassy();
        assert!(glass.glass && design::fill(&glass, Tone::Ground).a < 1.0, "the premise: the window's own ground lets the desktop through on the glass");
        assert_eq!(board_ground(&classic).a, 1.0, "{appearance:?} classic: nothing of the Thread shows through the trays");
        assert_eq!(board_ground(&glass).a, 1.0, "{appearance:?} glass: nothing of the Thread shows through the trays");
    }
}

/// How wide and how tall the window of the test below is: wide enough for the list of the tabs at the left (it is put away under 480 points).
const WIDE: f32 = 1440.0;
const TALL: f32 = 700.0;

/// A window in this style the way the app opens it (`theme::open_window`: the library's root over it is clear, so a place that only the window's own ground was laid on reads as that ground
/// and nothing under it), with two tabs, the tabs in the list at the left or along the top, and frames drawn at `WIDE` by `TALL` until what eases has settled.
fn dressed_window(cx: &mut TestAppContext, tabs: TabsLayout, style: InterfaceStyle) -> Opened {
    let guard = crate::probe::lock_window();
    let (handle, workspace) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = tabs;
                ws.config.tabs_side = TabsSide::Left;
                tab_of(&mut ws, &[81], "one", window, cx);
                tab_of(&mut ws, &[82], "two", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_interface_style(style, window, cx))).expect("the window is open");
    cx.run_until_parked();
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(WIDE), gpui_kit::px(TALL)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.executor().advance_clock(std::time::Duration::from_millis(600));
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        cx.run_until_parked();
    }
    (guard, handle, workspace)
}

/// The header is the one row of the window that the Board leaves uncovered: the Board lies from the bottom of the bar down. The header paints nothing of its own, so it stands on what the
/// window is laid on, and on the Glass that lets the desktop through: with the Board open the desktop showed through the strip and the bar over a Board that shows none (fix441; his words
/// of 2026-11-16 on the picture of the Board: the header is see-through and what is under it is seen). While the Board is open the header stands on the Board's own solid ground, so the two
/// are one surface; when the Board goes the header is glass again, and Classic, whose ground is solid already, is as it was. Read from what the window painted at one place of the header
/// where nothing but the window's ground is laid: the gutter over the card of a pane with the list at the left (the cards begin 8 points under the window's top), the middle of the
/// bar's row with the tabs along the top.
#[gpui_kit::test]
fn the_header_stands_on_the_boards_solid_ground_while_it_is_open_on_the_glass_and_is_glass_again_when_it_goes(cx: &mut TestAppContext) {
    for tabs in [TabsLayout::Vertical, TabsLayout::Horizontal] {
        for (style, name) in [(InterfaceStyle::Glass, "Glass"), (InterfaceStyle::Classic, "Classic")] {
            // Only where a build can wear the Glass (`theme::glass_supported`); Classic is read on every system.
            if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
                continue;
            }
            let opened = dressed_window(cx, tabs, style);
            let (_, handle, workspace) = &opened;
            let (theme, card, bar_h) = cx.update(|cx| {
                let ws = workspace.read(cx);
                (ws.theme, ws.layout.panes[0].1, ws.bar_height())
            });
            assert_eq!(theme.glass, style == InterfaceStyle::Glass, "{tabs:?} {name}: the window wears the style it was given");
            let y = if tabs == TabsLayout::Vertical { crate::design::GLASS_GUTTER / 2.0 } else { bar_h / 2.0 };
            let x = card.x + card.w / 2.0;
            let window_ground = colour(theme.window_ground());
            assert_eq!(window_ground[3] < 1.0, style == InterfaceStyle::Glass, "{tabs:?} {name}: the premise: the ground of the window lets the desktop through on the Glass and not in Classic");

            let shut = picture(cx, *handle).colour_at(x, y);
            assert!(within_a_level(shut, window_ground), "{tabs:?} {name}: with the Board shut the header at ({x:.0}, {y:.0}) is the window's own ground {window_ground:?}, and it is {shut:?}");

            handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_overview(window, cx))).expect("the window is open");
            let open = picture(cx, *handle).colour_at(x, y);
            assert!(is_open(cx, &opened), "{tabs:?} {name}: the Board is open while its header is read");
            // The Board's own ground on the Glass, at full strength: nothing of what is under the window is seen. Classic is not changed: its ground is solid already.
            let want = if style == InterfaceStyle::Glass { colour(board_ground(&theme)) } else { window_ground };
            assert!(within_a_level(open, want), "{tabs:?} {name}: with the Board open the header at ({x:.0}, {y:.0}) is {open:?} and the Board's ground is {want:?}");
            assert_eq!(open[3], 1.0, "{tabs:?} {name}: the header over the Board lets nothing through");

            handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_overview(window, cx))).expect("the window is open");
            let gone = picture(cx, *handle).colour_at(x, y);
            assert!(!is_open(cx, &opened), "{tabs:?} {name}: the Board is put away");
            assert!(within_a_level(gone, window_ground), "{tabs:?} {name}: with the Board gone the header is the window's own ground again, {window_ground:?}, and it is {gone:?}");
            drop(opened);
        }
    }
}

#[gpui_kit::test]
fn the_close_of_the_board_puts_it_away_and_says_what_the_key_is(cx: &mut TestAppContext) {
    let opened = window_of_two(cx);
    assert!(is_open(cx, &opened));
    let names = popover_kit::drawn(cx, opened.1, "overview-");
    assert!(names.iter().any(|name| name == "overview-close"), "the Board has a close of its own: {names:?}");
    popover_kit::click(cx, opened.1, "overview-", "overview-close");
    assert!(!is_open(cx, &opened), "a press on the x puts the Board away");
}

#[gpui_kit::test]
fn a_press_on_the_empty_ground_between_the_trays_puts_the_board_away_and_a_press_on_a_head_does_not(cx: &mut TestAppContext) {
    let opened = window_of_two(cx);
    let spots = popover_kit::spots(cx, opened.1, "overview-");
    let [x, y, w, h] = spots["overview-head-needs-input"];
    // On the word of a tray's head: a head is not the backdrop.
    click_at(cx, opened.1, x + w / 2.0, y + h / 2.0);
    assert!(is_open(cx, &opened), "a press on a tray's head keeps the Board");
    // The margin at the left of the lanes is the backdrop.
    click_at(cx, opened.1, 6.0, y + 200.0);
    assert!(!is_open(cx, &opened), "a press on the empty ground puts the Board away");
}

#[gpui_kit::test]
fn a_panel_that_a_key_or_a_button_opens_puts_the_board_away_first(cx: &mut TestAppContext) {
    // One window at a time: the guard of a window holds the lock of the whole process, so a second `window_of_two` while the first one is still
    // held waits for ever (the test as it came in with fix418 never ended). Each case drops its window before the next one opens.
    let opened = window_of_two(cx);
    assert!(!after(cx, &opened, |ws, window, cx| ws.toggle_sessions(window, cx)), "Sessions from the bar's button");
    handle_has(cx, &opened, |ws| ws.files.sessions.open, "and the panel is open");
    drop(opened);

    let opened = window_of_two(cx);
    assert!(!after(cx, &opened, |ws, window, cx| ws.run_command(Command::Sessions, window, cx)), "focus-sessions, the key and the palette line");
    handle_has(cx, &opened, |ws| ws.files.sessions.open, "and the panel is open");
    drop(opened);

    let opened = window_of_two(cx);
    assert!(!after(cx, &opened, |ws, window, cx| ws.toggle_files(window, cx)), "Files and changes from the bar's button");
    handle_has(cx, &opened, |ws| ws.files.open, "and the panel is open");
    drop(opened);

    let opened = window_of_two(cx);
    assert!(!after(cx, &opened, |ws, window, cx| ws.run_command(Command::Changes, window, cx)), "focus-changes");
    handle_has(cx, &opened, |ws| ws.files.open, "and the panel is open");
    drop(opened);

    let opened = window_of_two(cx);
    assert!(!after(cx, &opened, |ws, window, cx| ws.open_new_tab(window, cx)), "New tab");
}

fn handle_has(cx: &mut TestAppContext, (_, handle, workspace): &Opened, what: impl FnOnce(&Workspace) -> bool, said: &str) {
    assert!(handle.update(cx, |_, _, cx| what(workspace.read(cx))).expect("the window is open"), "{said}");
}

/// Frames drawn, and time let go by, until what eases has settled (as `dressed_window` does it after it wears a style).
fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.executor().advance_clock(std::time::Duration::from_millis(600));
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        cx.run_until_parked();
    }
}

/// b3088 (4), `04_A853_board_open_on_glass_light.png` of the looks' screens: the Board lies from the bottom of the bar down, and the card of the pane, which begins 8 points under the window's
/// top with the list at the left, was painted in the row that the Board leaves uncovered: its fill (a pale strip on the Board's ground in Light, a faint card in Dark) and the line round it stood in
/// the header beside the toggle and the search, as a part of a pane that the Board had put away. While the Board is open the card of a pane paints nothing of its own (its fill, its line and the lift
/// of Classic), so the header is the one surface that fix441 made it. Read from what the window painted: at the card's top line and in its fill, both inside the row (`bar_height`), in the
/// four looks of the window that has the list at the left, and with the Board shut the same two places ARE the card (the premise, or the test could not see it).
#[gpui_kit::test]
fn the_card_of_a_pane_paints_nothing_in_the_row_that_the_board_leaves_uncovered(cx: &mut TestAppContext) {
    for (appearance, light) in [(Appearance::Dark, "Dark"), (Appearance::Light, "Light")] {
        for (style, name) in [(InterfaceStyle::Glass, "Glass"), (InterfaceStyle::Classic, "Classic")] {
            // Only where a build can wear the Glass (`theme::glass_supported`); Classic is read on every system.
            if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
                continue;
            }
            let opened = dressed_window(cx, TabsLayout::Vertical, style);
            let (_, handle, workspace) = &opened;
            handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_scheme(crate::theme::schemes::default_for(appearance), window, cx))).expect("the window is open");
            settled(cx, *handle);
            let (card, bar_h, ground) = cx.update(|cx| {
                let ws = workspace.read(cx);
                (ws.layout.panes[0].1, ws.bar_height(), colour(ws.header_ground()))
            });
            let x = card.x + card.w / 2.0;
            let places = [("its top line", card.y + 0.5), ("its fill", card.y + 10.0)];
            assert!(places.iter().all(|(_, y)| *y < bar_h), "{light} {name}: the premise: the card's top {} and its fill are in the row of the bar ({bar_h})", card.y);

            let shut = picture(cx, *handle);
            for (what, y) in places {
                let there = shut.colour_at(x, y);
                assert!(!within_a_level(there, ground), "{light} {name}: with the Board shut {what} at ({x:.0}, {y:.1}) is the card, and not the ground {ground:?}: {there:?}");
            }
            handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_overview(window, cx))).expect("the window is open");
            let open = picture(cx, *handle);
            assert!(is_open(cx, &opened), "{light} {name}: the Board is open while the header is read");
            let ground = cx.update(|cx| colour(workspace.read(cx).header_ground()));
            for (what, y) in places {
                let there = open.colour_at(x, y);
                assert!(within_a_level(there, ground), "{light} {name}: with the Board open {what} at ({x:.0}, {y:.1}) is {there:?} and the header's ground is {ground:?}: the card shows in the row the Board leaves uncovered");
            }
            drop(opened);
        }
    }
}
