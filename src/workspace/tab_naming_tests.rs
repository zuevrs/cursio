//! A program that names its own pane (`cursio name`, which an agent runs when `agents_name_tabs` is on) never takes the place of a name that
//! a person typed in the strip (`build105`, t1, the check that came before the switch). GPUI's test window; the person's side goes through
//! the real keys (Shift-Cmd-R, the typing, Return), the program's side is what the server says (`News::Named`).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab that has no name of its own (pane 1), in front, drawn once. The key map is the app's own.
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "shell", window, cx);
        ws.tabs[0].name = None;
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).panes[&1].view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// What the server says when a program names pane 1 (`cursio name 1 NAME`), or takes its name away.
fn program_names(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, name: Option<&str>) {
    let name = name.map(str::to_string);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.on_news(News::Named { pane: 1, name }, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// What the server last said of pane 1, which the window keeps for the pane whatever its tab is called.
fn pane_word(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| view.read(cx).panes[&1].own_name.clone())
}

/// What the strip says for the tab.
fn shown(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).tab_label(0, cx).0)
}

/// The person renames the tab in front through the keys: Shift-Cmd-R, what is typed over the name that is selected, Return. `typed` of nothing
/// is Return over an empty field, which gives the tab its automatic name back.
fn person_renames(cx: &mut TestAppContext, handle: AnyWindowHandle, typed: &str) {
    cx.simulate_keystrokes(handle, "cmd-shift-r");
    settle(cx, handle);
    if typed.is_empty() {
        cx.simulate_keystrokes(handle, "backspace");
    } else {
        cx.simulate_input(handle, typed);
    }
    cx.simulate_keystrokes(handle, "enter");
    settle(cx, handle);
}

#[gpui_kit::test]
fn a_program_names_the_tab_and_names_it_again_when_the_work_changes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    program_names(cx, handle, &view, Some("fix-login"));
    assert_eq!(shown(cx, &view), "fix-login");
    program_names(cx, handle, &view, Some("fix-login-form"));
    assert_eq!(shown(cx, &view), "fix-login-form", "a name that a program gave is the program's to change");
    program_names(cx, handle, &view, None);
    assert_ne!(shown(cx, &view), "fix-login-form", "and to take away: the tab goes back to what runs in it");
}

#[gpui_kit::test]
fn a_name_that_a_person_typed_is_not_replaced_by_a_program_and_the_pane_still_takes_the_programs_word(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    program_names(cx, handle, &view, Some("fix-login"));
    person_renames(cx, handle, "my own name");
    assert_eq!(shown(cx, &view), "my own name", "the person's typing is the name");

    program_names(cx, handle, &view, Some("fix-login-form"));
    assert_eq!(shown(cx, &view), "my own name", "`cursio name` does not take the place of a name that a person typed");
    assert_eq!(pane_word(cx, &view), Some("fix-login-form".to_string()), "the pane has the program's word");

    program_names(cx, handle, &view, None);
    assert_eq!(shown(cx, &view), "my own name", "nor does a name that is taken away take theirs");
}

#[gpui_kit::test]
fn a_person_who_clears_the_name_gives_the_tab_back_to_the_program(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    person_renames(cx, handle, "my own name");
    program_names(cx, handle, &view, Some("fix-login"));
    assert_eq!(shown(cx, &view), "my own name");

    person_renames(cx, handle, "");
    assert_ne!(shown(cx, &view), "my own name", "an empty name is the automatic one again");
    program_names(cx, handle, &view, Some("fix-login-form"));
    assert_eq!(shown(cx, &view), "fix-login-form", "once the person let go of the name, the program may name the tab");
}

#[gpui_kit::test]
fn a_person_name_with_a_family_a_flag_accents_and_right_to_left_letters_is_kept_whole(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    // Typed through the keys, so what the field made of it is what must stay (the keys of a test window carry the letters one by one).
    let typed = "\u{1f468}\u{1f469}\u{1f467} caf\u{e9} \u{1f1f7}\u{1f1fa} \u{5e9}\u{5dc}\u{5d5}\u{5dd}";
    program_names(cx, handle, &view, Some("fix-login"));
    person_renames(cx, handle, typed);
    let kept = shown(cx, &view);
    assert_eq!(kept, typed, "the strip shows what was typed");
    program_names(cx, handle, &view, Some("fix-login-form"));
    assert_eq!(shown(cx, &view), kept, "the name is kept whole: no letter of it is cut, joined or lost");
    assert_eq!(pane_word(cx, &view), Some("fix-login-form".to_string()));
}
