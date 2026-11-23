//! The family and the size of code at `font.code_family` and `font.code_size`: the diffs and the previewed files of the side read them as the frame is made (`Workspace::code_size`), a Thread that is open is set
//! in the new family and at the new size when the setting moves (`apply_config` tells every Thread, with no restart), and the family of code is the panes' own until a family is named. A window of GPUI's test
//! platform with a stand-in pane and a Thread.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::FontConfig;
use gpui_kit::TestAppContext;

// Numbers that no other test gives a pane.
const SHELL: PaneId = 9651;
const THREAD: PaneId = 9652;

/// Puts the share of the code of a Thread back to what it always was, whether the test ends or fails: it belongs to the thread, and a test may run on the one that the next uses.
struct Back;

impl Drop for Back {
    fn drop(&mut self) {
        crate::code_look::set(100.0);
    }
}

/// What a program that began a conversation would have told: the pane shows a Thread.
fn a_conversation(pane: PaneId) -> [crate::chat::Event; 2] {
    [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("code-font-test-{pane}")) },
    ]
}

fn follow(cx: &mut TestAppContext, workspace: &Entity<Workspace>, font: FontConfig) {
    let config = Config { font, ..Config::default() };
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&config, cx)));
}

fn mono_of_the_thread(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).panes[&THREAD].chat.as_ref().expect("a Thread").read(cx).mono().to_string())
}

#[gpui_kit::test]
fn a_thread_is_set_in_the_family_and_at_the_size_that_the_setting_says_when_it_moves_and_as_it_was_when_it_goes_back(cx: &mut TestAppContext) {
    let _back = Back;
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[SHELL, THREAD], "work", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(THREAD), cx));
    });
    cx.run_until_parked();
    let panes = FontConfig::default();
    assert_eq!(mono_of_the_thread(cx, &workspace), panes.family, "the code of a Thread is set in the family of the panes until a family is named");
    assert_eq!(crate::code_look::share(), 1.0, "and at the size it always had");
    let usual = cx.update(|cx| workspace.read(cx).code_size());

    follow(cx, &workspace, FontConfig { code_family: "Code Stand-in Mono".into(), code_size: 140.0, ..panes.clone() });
    assert_eq!(mono_of_the_thread(cx, &workspace), "Code Stand-in Mono", "an open Thread is set in the family that is named, with no restart");
    assert!((crate::code_look::share() - 1.4).abs() < 1e-4, "and at the share that is asked for: {}", crate::code_look::share());
    let larger = cx.update(|cx| workspace.read(cx).code_size());
    assert!((larger / usual - 1.4).abs() < 1e-4, "the diffs and the previews follow the same share: {usual} and {larger}");

    follow(cx, &workspace, panes.clone());
    assert_eq!(mono_of_the_thread(cx, &workspace), panes.family, "the family of the panes again");
    assert_eq!(crate::code_look::share(), 1.0);
    assert_eq!(cx.update(|cx| workspace.read(cx).code_size()), usual, "the size is back exactly as it was");
}

#[gpui_kit::test]
fn code_follows_the_family_of_the_panes_until_it_has_one_of_its_own(cx: &mut TestAppContext) {
    let _back = Back;
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[SHELL, THREAD], "work", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(THREAD), cx));
    });
    cx.run_until_parked();
    let panes = FontConfig::default();
    follow(cx, &workspace, FontConfig { family: "Panes Stand-in Mono".into(), ..panes.clone() });
    assert_eq!(mono_of_the_thread(cx, &workspace), "Panes Stand-in Mono", "no family of its own: code goes with the panes");
    follow(cx, &workspace, FontConfig { family: "Third Stand-in Mono".into(), code_family: "Own Stand-in Mono".into(), ..panes.clone() });
    assert_eq!(mono_of_the_thread(cx, &workspace), "Own Stand-in Mono", "a family of its own stays where it is when the panes' moves");
    follow(cx, &workspace, FontConfig { family: "Panes Stand-in Mono".into(), code_family: "   ".into(), ..panes });
    assert_eq!(mono_of_the_thread(cx, &workspace), "Panes Stand-in Mono", "spaces are no family: the panes' own again");
}
