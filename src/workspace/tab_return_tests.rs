//! A click on the tab of a Thread that the person had left, made as the mouse makes it: the button goes down, a frame is drawn, the work that came of it is done, and the button comes up
//! on the tab. The window is being updated while it brings the tab to the front and tells each Thread where it stands (`focus_current`), so what a Thread does at that moment may not read the
//! window back: the window is leased. A Thread that has not begun asks the window for the room of its field (`isolation_busy`), and it did so when the click came back to it. Each Thread here
//! is a stand-in told what an agent would say: nothing is started and nothing is asked of the system.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click_at, spots, window};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::ChatView;
use crate::config::{TabsHide, TabsLayout};
use crate::dictation::{Bar, Stage};
use crate::testkit::steps::{press_at, release_at, settle, wait, with};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// A Thread that has not begun, one that has had a message and an answer, a second that has not begun, and one at work: a tab each, in this order.
const BLANK: PaneId = 9701;
const TALKED: PaneId = 9702;
const OTHER_BLANK: PaneId = 9703;
const WORKING: PaneId = 9704;
const PANES: [PaneId; 4] = [BLANK, TALKED, OTHER_BLANK, WORKING];

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the program of a pane tells, as the pump of the pane does: the events, and the one `notify` that ends a batch of them.
fn tell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

fn said(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A window with a tab for each of `PANES`, in the strip or in the list as `layout` says, the first in front and drawn once.
fn scene(cx: &mut TestAppContext, layout: TabsLayout) -> Scene {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = layout;
        ws.config.tabs_hide = TabsHide::Never;
        for pane in PANES {
            tab_of(&mut ws, &[pane], &format!("thread {pane}"), window, cx);
        }
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    for pane in PANES {
        let hello = Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("tab-return-{pane}")) };
        tell(cx, &workspace, pane, &[Event::Reset, hello]);
    }
    tell(cx, &workspace, TALKED, &[said("hello"), Event::Said { text: "Hello.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    tell(cx, &workspace, WORKING, &[said("go"), Event::Started, Event::Working { doing: Some("thinking".into()), secs: 0 }]);
    cx.update(|cx| {
        for pane in PANES {
            assert!(workspace.read(cx).panes[&pane].chat.is_some(), "the stand-in pane {pane} shows a Thread");
        }
    });
    settle(cx, handle);
    (guard, handle, workspace)
}

fn chat_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Entity<ChatView> {
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread"))
}

fn in_front(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.read(cx).is_in_front())
}

fn beats(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.read(cx).keeps_the_beat())
}

fn draft_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.read(cx).draft(cx))
}

fn active(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    cx.update(|cx| workspace.read(cx).active)
}

/// Whether the keyboard is in the field of the Thread of `pane`.
fn has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    with(cx, handle, workspace, |ws, window, cx| ws.panes[&pane].holds_keyboard(window, cx))
}

/// The button goes down on the control of this name and comes up on it, with a frame drawn and the work that came of each event done between them, as the mouse does it.
fn click_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) {
    let mut at = None;
    for _ in 0..6 {
        spots(cx, handle, prefix);
        at = crate::probe::centre(name);
        if at.is_some() {
            break;
        }
    }
    let at = at.unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", spots(cx, handle, prefix).keys().collect::<Vec<_>>()));
    press_at(cx, handle, at);
    cx.run_until_parked();
    release_at(cx, handle, at);
    cx.run_until_parked();
}

/// A click on each tab of `order` in turn, as the mouse makes it: the tab is in front after each, its Thread stands in front and the one that was left stands behind.
fn go_round(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, prefix: &str, order: &[usize]) {
    for &ix in order {
        let was = active(cx, workspace);
        click_tab(cx, handle, prefix, &format!("{prefix}{ix}"));
        assert_eq!(active(cx, workspace), ix, "the click on {prefix}{ix} brought its tab to the front");
        assert!(in_front(cx, workspace, PANES[ix]), "the Thread of tab {ix} stands in front after the click on it");
        if was != ix {
            assert!(!in_front(cx, workspace, PANES[was]), "the Thread of tab {was}, which was left, stands behind");
        }
    }
}

/// Every way round the four tabs that comes back to a tab that was left: to each Thread, the one that has not begun first.
const ROUND: [usize; 14] = [1, 0, 2, 0, 3, 2, 0, 1, 3, 1, 0, 2, 3, 0];

#[gpui_kit::test]
fn a_click_back_to_a_thread_that_has_not_begun_brings_it_to_the_front_along_the_strip(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, TabsLayout::Horizontal);
    let first = chat_of(cx, &workspace, BLANK).entity_id();
    go_round(cx, handle, &workspace, "tab-", &ROUND);
    assert_eq!(chat_of(cx, &workspace, BLANK).entity_id(), first, "it is the Thread that stood there, not another that was made in its place");
}

#[gpui_kit::test]
fn a_click_back_to_a_thread_that_has_not_begun_brings_it_to_the_front_in_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, TabsLayout::Vertical);
    let first = chat_of(cx, &workspace, BLANK).entity_id();
    go_round(cx, handle, &workspace, "side-tab-", &ROUND);
    assert_eq!(chat_of(cx, &workspace, BLANK).entity_id(), first, "it is the Thread that stood there, not another that was made in its place");
}

/// A click whose two events come with no frame between them and no work done after the first: the way a hand that is quick, or a script, makes it.
fn quick_round(cx: &mut TestAppContext, layout: TabsLayout, prefix: &str) {
    let (_guard, handle, workspace) = scene(cx, layout);
    for ix in ROUND {
        spots(cx, handle, prefix);
        let (x, y) = crate::probe::centre(&format!("{prefix}{ix}")).unwrap_or_else(|| panic!("{prefix}{ix} is not drawn"));
        click_at(cx, handle, x, y);
        assert_eq!(active(cx, &workspace), ix, "the click on {prefix}{ix} brought its tab to the front");
    }
}

#[gpui_kit::test]
fn quick_clicks_one_after_another_land_on_their_tabs_along_the_strip(cx: &mut TestAppContext) {
    quick_round(cx, TabsLayout::Horizontal, "tab-");
}

#[gpui_kit::test]
fn quick_clicks_one_after_another_land_on_their_tabs_in_the_list(cx: &mut TestAppContext) {
    quick_round(cx, TabsLayout::Vertical, "side-tab-");
}

#[gpui_kit::test]
fn what_was_typed_in_a_thread_and_the_keyboard_in_its_field_are_there_when_its_tab_is_clicked_back_to(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, TabsLayout::Horizontal);
    // The keyboard is in the field of the Thread in front, and the person has typed a line there.
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.focus_current(window, cx);
        let chat = ws.panes[&BLANK].chat.clone().expect("the Thread of the first pane");
        chat.update(cx, |chat, cx| chat.type_text("a line that was not sent", window, cx));
    });
    settle(cx, handle);
    assert!(has_the_keyboard(cx, handle, &workspace, BLANK), "the keyboard is in the field before the tab is left");
    let first = chat_of(cx, &workspace, BLANK).entity_id();

    go_round(cx, handle, &workspace, "tab-", &[1, 0]);
    assert_eq!(draft_of(cx, &workspace, BLANK), "a line that was not sent", "the line is where it was left");
    assert!(has_the_keyboard(cx, handle, &workspace, BLANK), "the keyboard is in the field again");
    assert_eq!(chat_of(cx, &workspace, BLANK).entity_id(), first);

    // The same where the field had let go of the keyboard when the tab was left.
    with(cx, handle, &workspace, |_, window, cx| window.blur(cx));
    go_round(cx, handle, &workspace, "tab-", &[2, 3, 0]);
    assert_eq!(draft_of(cx, &workspace, BLANK), "a line that was not sent", "the line is where it was left");
    assert!(has_the_keyboard(cx, handle, &workspace, BLANK), "the keyboard is in the field again");
}

#[gpui_kit::test]
fn the_keys_that_step_through_the_tabs_come_back_to_a_thread_that_has_not_begun(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, TabsLayout::Horizontal);
    for (command, expected) in [
        (Command::NextTab, 1),
        (Command::PreviousTab, 0),
        (Command::NextTab, 1),
        (Command::NextTab, 2),
        (Command::PreviousTab, 1),
        (Command::PreviousTab, 0),
        (Command::PreviousTab, 3),
        (Command::NextTab, 0),
    ] {
        with(cx, handle, &workspace, |ws, window, cx| ws.run_command(command, window, cx));
        settle(cx, handle);
        assert_eq!(active(cx, &workspace), expected, "the key stepped to tab {expected}");
        assert!(in_front(cx, &workspace, PANES[expected]), "the Thread of tab {expected} stands in front");
    }
}

#[gpui_kit::test]
fn a_talk_that_is_dictated_while_the_tabs_change_leaves_every_click_whole(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, TabsLayout::Horizontal);
    let listening = Bar { stage: Stage::Listening, words: "buy milk and".into(), levels: vec![0.4; 12] };
    let processing = Bar { stage: Stage::Processing, words: "buy milk and eggs".into(), levels: Vec::new() };
    // The talk is heard while the tab is left and come back to, then is awaited, then is cancelled, each time with a click away and a click back.
    for bar in [Some(listening), Some(processing), None] {
        with(cx, handle, &workspace, |ws, _, cx| ws.dictation_bar_at(bar, None, cx));
        go_round(cx, handle, &workspace, "tab-", &[1, 0, 2, 0]);
    }
}

#[gpui_kit::test]
fn a_click_on_a_tab_while_the_menu_of_a_pane_is_open_puts_the_menu_away_and_the_next_click_comes_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, TabsLayout::Horizontal);
    for ix in [1, 0, 2, 0] {
        with(cx, handle, &workspace, |ws, window, cx| {
            let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
            let pane = ws.tabs[ws.active].focused;
            ws.open_head_menu(pane, at, window, cx);
            assert!(ws.pane_menu.is_some(), "the menu of the pane is open");
        });
        settle(cx, handle);
        click_tab(cx, handle, "tab-", &format!("tab-{ix}"));
        // A press outside the menu may only put it away, as it does for any menu; the click after it is the one that changes the tab.
        if active(cx, &workspace) != ix {
            click_tab(cx, handle, "tab-", &format!("tab-{ix}"));
        }
        assert_eq!(active(cx, &workspace), ix, "tab {ix} is in front");
        assert!(cx.update(|cx| workspace.read(cx).pane_menu.is_none()), "the menu is away");
        assert!(in_front(cx, &workspace, PANES[ix]), "the Thread of tab {ix} stands in front");
    }
}

#[gpui_kit::test]
fn a_thread_at_work_counts_its_seconds_again_the_moment_its_tab_is_clicked_back_to(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, TabsLayout::Horizontal);
    assert!(beats(cx, &workspace, WORKING), "a turn at work is counted from the moment it is heard");
    go_round(cx, handle, &workspace, "tab-", &[3, 0]);
    // The Thread is behind the tab in front: its beat ends at the next second, and keeps none.
    wait(cx, Duration::from_secs(3));
    assert!(!beats(cx, &workspace, WORKING), "a Thread behind the tab in front keeps no beat");
    go_round(cx, handle, &workspace, "tab-", &[3]);
    assert!(beats(cx, &workspace, WORKING), "it counts again as soon as its tab is in front, with no second gone by");
    assert!(!beats(cx, &workspace, BLANK), "a Thread that has nothing to count keeps no beat");
}
