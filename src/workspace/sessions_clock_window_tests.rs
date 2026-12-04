//! The clock is back in the strip (`build_horizontal_sessions_door`, his A983b and A983c: «the door is the clock»). With the tabs along the top the older sessions are a card that hangs from
//! the button that opens it (`sessions_door.rs`; they had a panel at the left of the panes until his A1089a), after the one control of the tabs (`bar-hide`, his A1212c) and before the chip of the scope:
//! a press opens the card and a second press puts it away. The vertical layout draws the same button in the head of its list, after the list's hide button (his A1212a: it drew none, the list having the group
//! `Earlier`), a window too narrow for the list is a strip and draws it in the bar, a list that is put away keeps the plus in its capsule (his A914c), and a person who hid the button has its line in the bar's
//! `...` menu. GPUI's test platform; nothing is saved anywhere.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots};
use super::*;
use crate::chrome_buttons::Column;
use crate::config::TabsLayout;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use crate::testkit::steps::{settle_clock as settle};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with two tabs, the tabs laid out as `layout` says, and `tweak` for whatever else a test wants said before the first frame.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, tweak: impl FnOnce(&mut Workspace) + 'static) -> Scene {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                crate::app::bind_keys(cx);
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = layout;
                for n in 0..2 {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                tweak(&mut ws);
                ws
            })
        })
        .expect("a window")
    });
    settle(cx);
    (guard, handle, view)
}

/// Every control that the last frame drew, by name: its left and top edge, its width and its height.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

fn names(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&str> {
    seen.keys().map(String::as_str).collect()
}

/// A press on the control of this name, as the mouse makes it, and the time that what it opens takes.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    click(cx, handle, "", name);
    settle(cx);
}

/// The buttons that the bar's one menu has a line for, as the last frame left them.
fn away(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<&'static str> {
    cx.update(|cx| workspace.read(cx).bar_away.borrow().clone())
}

/// The column that a window this wide has in this frame.
fn column(cx: &mut TestAppContext, workspace: &Entity<Workspace>, width: f32) -> Column {
    cx.update(|cx| workspace.read(cx).door_column(width))
}

/// Whether the Sessions flag is up (the card of the strip), and what the window says of the panel and the sessions.
fn sessions_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).files.sessions.open)
}

fn panels(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).describe_panels())
}

#[gpui_kit::test]
fn with_the_tabs_along_the_top_the_clock_follows_the_one_control_of_the_tabs_and_a_press_opens_the_card_and_a_second_puts_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, |_| {});
    assert_eq!(column(cx, &workspace, 1000.0), Column::Strip);
    let seen = boxes(cx, handle);
    assert!(seen.contains_key("sessions"), "the strip's bar has the clock: {:?}", names(&seen));
    assert!(!sessions_open(cx, &workspace) && !seen.contains_key("sessions-card"), "the sessions are shut and the card is not drawn: {:?}", names(&seen));
    // MENDED to the new fact (`pack_tab_list_one_rule_1202`, his A1212c, rule 8): the clock was the first button after the lights; the first is the one control of the tabs now (`bar-hide`, the button that the
    // head of the list has first), the clock follows it one gap away, and the chip of the scope after the clock, one gap away: nothing else of the bar's row stands to the left of the clock.
    let (control, clock, chip) = (*seen.get("bar-hide").unwrap_or_else(|| panic!("the bar has the one control of the tabs first: {:?}", names(&seen))), seen["sessions"], seen["strip-scope-chip"]);
    assert!((clock[0] - (control[0] + control[2] + crate::design::rhythm::BETWEEN_THINGS)).abs() < 0.5, "the clock is after the control, one gap away: {control:?} {clock:?}");
    assert!(chip[0] >= clock[0] + clock[2], "the chip is after the clock: {clock:?} {chip:?}");
    assert!((chip[0] - (clock[0] + clock[2] + crate::design::rhythm::BETWEEN_THINGS)).abs() < 0.5, "one gap between them: {clock:?} {chip:?}");
    for (name, at) in seen.iter().filter(|(name, at)| !["sessions", "bar-hide"].contains(&name.as_str()) && (at[1] - clock[1]).abs() < 1.0) {
        assert!(at[0] >= clock[0] + clock[2] - 0.5, "{name} is in the bar's row and stands before the clock: {at:?} {clock:?}");
    }

    press(cx, handle, "sessions");
    let seen = boxes(cx, handle);
    assert!(sessions_open(cx, &workspace), "a press opens the Sessions card");
    assert!(seen.contains_key("sessions-card"), "and it is drawn: {:?}", names(&seen));
    assert!(panels(cx, &workspace).contains("sessions") && !panels(cx, &workspace).contains("sessions closed"), "{}", panels(cx, &workspace));
    assert!(seen.contains_key("sessions"), "the clock stays where it was while the card is open: {:?}", names(&seen));
    assert_eq!(seen["sessions"], clock, "and does not move");

    press(cx, handle, "sessions");
    let seen = boxes(cx, handle);
    assert!(!sessions_open(cx, &workspace), "a second press puts it away");
    assert!(!seen.contains_key("sessions-card"), "the card is gone: {:?}", names(&seen));
    assert!(panels(cx, &workspace).contains("sessions closed"), "{}", panels(cx, &workspace));
    assert!(seen.contains_key("sessions"), "and the clock is still there to bring it back: {:?}", names(&seen));
    assert!(!away(cx, &workspace).contains(&"sessions"), "a button that is drawn is no line of the menu: {:?}", away(cx, &workspace));
}

#[gpui_kit::test]
fn a_list_in_the_layout_and_a_list_put_away_draw_no_clock_and_a_window_too_narrow_for_the_list_draws_it_in_the_bar(cx: &mut TestAppContext) {
    // The vertical layout: the head of the list has no clock, and there is no line of the menu for a door that the list holds (MENDED to the new fact, his A1234d, rule 8: the clock that his A1212a put
    // in the head is out of the vertical list again; the list's own rows are the door while it stands). A list that is put away is the window in one row, where the capsule keeps its plus and the way back (his A914c) and the
    // Sessions are a line of the menu. A window under 480 points has no room for the list: its tabs are along the top, whatever the setting says, and the bar draws the clock.
    for (what, width, put_away, column_is, clock) in [
        ("a list in the layout", 1000.0, false, Column::Shown, false),
        ("a list put away", 1000.0, true, Column::Away, false),
        ("a window under 480 points", 410.0, false, Column::Strip, true),
    ] {
        let (_guard, handle, workspace) = open(cx, width, TabsLayout::Vertical, move |ws| ws.sidebar.away = put_away);
        assert_eq!(column(cx, &workspace, width), column_is, "{what}");
        let seen = boxes(cx, handle);
        assert_eq!(seen.contains_key("sessions"), clock, "{what}: the clock is drawn in a strip and in the head of a list that stands: {:?}", names(&seen));
        if put_away {
            assert!(seen.contains_key("new-tab"), "{what}: the capsule keeps its plus where the clock never stood again: {:?}", names(&seen));
        }
        if clock || column_is == Column::Shown {
            assert!(!away(cx, &workspace).contains(&"sessions"), "{what}: no line of the menu for a button that is drawn or a door that the list holds: {:?}", away(cx, &workspace));
        }
    }
}

#[gpui_kit::test]
fn a_person_who_hid_the_clock_has_none_and_its_line_in_the_one_menu_opens_the_card(cx: &mut TestAppContext) {
    let hidden = || Some(vec!["sessions".to_string()]);
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, move |ws| ws.config.bar_buttons_hidden = hidden());
    assert_eq!(column(cx, &workspace, 1000.0), Column::Strip);
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("sessions"), "the person hid it, so the bar has none: {:?}", names(&seen));
    assert!(seen.contains_key("strip-scope-chip"), "the rest of the strip is drawn, and the chip first: {:?}", names(&seen));
    let lines = away(cx, &workspace);
    assert!(lines.contains(&"sessions"), "the one menu has the line: {lines:?}");

    // The line is there to be pressed: the `...` menu draws it, and it opens the card (at the right end, where there is no clock to hang it from).
    press(cx, handle, "bar-more");
    let menu = boxes(cx, handle);
    assert!(menu.contains_key("sessions"), "the menu draws the line: {:?}", names(&menu));
    press(cx, handle, "sessions");
    assert!(sessions_open(cx, &workspace), "the line opens the Sessions card");
    assert!(boxes(cx, handle).contains_key("sessions-card"), "and it is drawn");
    assert!(!boxes(cx, handle).contains_key("sessions"), "while the clock is still the one that the person hid");
}

/// The rule of the menu's line for the Sessions over its four cases (his A1263a): the drawer of a list that is put away drawn or not, the switch `Past sessions` on or off. Only the drawer that is
/// drawn with the past rows in it leaves the line out; the windows that read it are in `one_row_menu_tests`, `sidebar_edge_away_tests` and `sidebar_hide_tests`.
#[test]
fn the_menus_line_for_the_sessions_is_left_out_only_while_the_drawer_is_drawn_with_the_rows_on() {
    for (drawer_drawn, rows_on, stays) in [(false, false, true), (false, true, true), (true, false, true), (true, true, false)] {
        assert_eq!(super::sessions_door::sessions_line_stays(drawer_drawn, rows_on), stays, "the drawer is drawn: {drawer_drawn}, the switch is on: {rows_on}");
    }
}

/// The chip of the scope stands one clock further to the right than it did, so the menu that it opens hangs where the chip is and not under the clock (the anchor of the menu is the chip's
/// left edge, which the bar knows from the room that its first buttons take: the one control of the tabs, `strip_control_room`, and the clock).
#[gpui_kit::test]
fn the_menu_of_the_scopes_chip_hangs_at_the_chip_and_not_under_the_clock(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Horizontal, |_| {});
    let seen = boxes(cx, handle);
    let (clock, chip) = (seen["sessions"], seen["strip-scope-chip"]);
    press(cx, handle, "strip-scope-chip");
    let menu = boxes(cx, handle);
    let row = menu.get("strip-scope-all").copied().unwrap_or_else(|| panic!("the chip's menu is open and draws its first row: {:?}", names(&menu)));
    assert!(
        row[0] >= chip[0] - 0.5 && row[0] < chip[0] + crate::design::rhythm::CONTROL,
        "the menu's rows begin at the chip ({chip:?}), not under the clock ({clock:?}): {row:?}"
    );
}

/// The words and the keys that the button's tooltip says are in the code of the button, which the window's test platform cannot read (a tooltip's words are not a control): `Show Sessions` and
/// `Hide Sessions` as the panel is shut or open, with the keys of the command `focus-sessions`, and the clock's own sign (the panel's sign is the hide button's).
#[test]
fn the_clock_wears_the_history_sign_and_its_tooltip_says_show_and_hide_with_the_keys_of_the_sessions() {
    let source = include_str!("bar.rs");
    let head = "pub(super) fn sessions_toggle";
    let start = source.find(head).expect("the bar has the button that opens the Sessions");
    let body = &source[start..];
    let body = &body[..body.find("\n    }\n").expect("the end of the function")];
    assert!(body.contains("assets::HISTORY") && !body.contains("assets::PANEL_LEFT"), "{body}");
    assert!(body.contains("tr!(\"Show Sessions\")") && body.contains("tr!(\"Hide Sessions\")"), "{body}");
    assert!(body.contains("tip_keys(\"focus-sessions\""), "{body}");
    assert!(body.contains("self.sessions_card_open()"), "it is lit while the card is up: {body}");
}
