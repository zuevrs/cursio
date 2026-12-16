//! A draft that Control-S puts aside in the Thread of one pane stays aside while the keyboard is in the pane beside, where the key is the program's as it always was (a shell takes Control-S
//! for the stop of its output), and it comes back with the key once the keyboard is in the Thread again. The window is GPUI's test platform with a tab of two panes, the app's own keys bound,
//! and the keyboard handed from one pane to the other as the head hands it; what the shell was sent is read from its `Terminal` (`written_bytes`). No agent runs and no keyboard is real.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What an agent says of a session that is ready: a first question and its answer, so that the pane shows a Thread.
fn a_thread(who: &str, pane: PaneId) -> Vec<crate::chat::Event> {
    vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: who.into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("aside-{pane}")) },
        crate::chat::Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        crate::chat::Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The window is drawn twice and the tasks it started are let run: the frame is where the window notes the pane that has the keyboard.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The keyboard is given to the pane by the window's own way in (the head, a key), which notes the pane as it does so.
fn give_the_keyboard_to(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_pane(pane, window, cx))).expect("the window is open");
    frames(cx, handle);
}

/// The tab `id` is brought to the front, as a click on it does.
fn go_to(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: u64) {
    let went = cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.go_to_tab(id, window, cx))).expect("the window is open");
    assert!(went, "the tab is there");
    frames(cx, handle);
}

/// What the pane `id` was asked to send since the window opened.
fn sent_to(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<Vec<u8>> {
    cx.update(|cx| workspace.read(cx).panes[&id].terminal.read(cx).written_bytes())
}

/// A tab of a shell (pane 91) and the Thread of `who` (pane 92), with the keyboard in neither yet, and a tab of a shell of its own (pane 93) behind it.
fn a_shell_and_a_thread(cx: &mut TestAppContext, who: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Entity<crate::chat_ui::ChatView>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91, 92], "aside", window, cx);
        tab_of(&mut ws, &[93], "elsewhere", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1500.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&92].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&a_thread(who, 92), cx));
    });
    frames(cx, handle);
    let chat = cx.update(|cx| workspace.read(cx).panes[&92].chat.clone()).expect("the second pane shows a Thread");
    (guard, handle, workspace, chat)
}

fn draft_of(cx: &mut TestAppContext, chat: &Entity<crate::chat_ui::ChatView>) -> String {
    cx.update(|cx| chat.read(cx).draft(cx))
}

/// One Thread beside one shell, for the Thread of `who`: the draft goes aside, the key in the shell is the shell's, the key in the Thread brings the draft back.
fn the_draft_waits_while_the_keyboard_is_beside(cx: &mut TestAppContext, who: &str) {
    let (_guard, handle, workspace, chat) = a_shell_and_a_thread(cx, who);
    give_the_keyboard_to(cx, handle, &workspace, 92);
    cx.simulate_input(handle, "adraft");
    assert_eq!(draft_of(cx, &chat), "adraft", "{who}: the words went into the field of the Thread that has the keyboard");
    cx.simulate_keystrokes(handle, "ctrl-s");
    assert_eq!(draft_of(cx, &chat), "", "{who}: Control-S put the draft aside");
    assert!(sent_to(cx, &workspace, 91).is_empty(), "{who}: and the shell was sent nothing");

    // The keyboard goes to the shell: the key is the shell's, and the draft is where it was put.
    give_the_keyboard_to(cx, handle, &workspace, 91);
    cx.simulate_keystrokes(handle, "ctrl-s");
    assert_eq!(sent_to(cx, &workspace, 91), [b"\x13".to_vec()], "{who}: Control-S in a shell is the shell's");
    assert_eq!(draft_of(cx, &chat), "", "{who}: the draft stays aside while the keyboard is in the shell");

    // The keyboard is in the Thread again: the key brings the draft back, and the shell heard the key once.
    give_the_keyboard_to(cx, handle, &workspace, 92);
    cx.simulate_keystrokes(handle, "ctrl-s");
    assert_eq!(draft_of(cx, &chat), "adraft", "{who}: back in the Thread, Control-S brings the draft back");
    assert_eq!(sent_to(cx, &workspace, 91).len(), 1, "{who}: the shell heard the key once");

    // The tab of the Thread goes to the back and comes to the front again: what was aside is aside still, and the key in the shell of the other tab is that shell's.
    cx.simulate_keystrokes(handle, "ctrl-s");
    assert_eq!(draft_of(cx, &chat), "", "{who}: the draft is aside once more");
    let tabs: Vec<u64> = cx.update(|cx| workspace.read(cx).tabs.iter().map(|tab| tab.id).collect());
    go_to(cx, handle, &workspace, tabs[1]);
    cx.simulate_keystrokes(handle, "ctrl-s");
    assert_eq!(sent_to(cx, &workspace, 93), [b"\x13".to_vec()], "{who}: Control-S in the shell of the other tab is that shell's");
    assert_eq!(draft_of(cx, &chat), "", "{who}: and the draft is aside while its tab is behind");
    go_to(cx, handle, &workspace, tabs[0]);
    cx.simulate_keystrokes(handle, "ctrl-s");
    assert_eq!(draft_of(cx, &chat), "adraft", "{who}: the tab is in front again, the keyboard is where it was left, and the key brings the draft back");
    assert_eq!(sent_to(cx, &workspace, 91).len(), 1, "{who}: the first shell heard nothing more");
}

#[gpui_kit::test]
fn a_draft_waits_while_the_keyboard_is_in_the_shell_beside_and_control_s_there_is_the_shells_for_every_agent_on_a_mac(cx: &mut TestAppContext) {
    for who in ["Claude Code", "Codex", "omp"] {
        the_draft_waits_while_the_keyboard_is_beside(cx, who);
    }
}

#[gpui_kit::test]
fn a_draft_waits_while_the_keyboard_is_in_the_shell_beside_and_control_s_there_is_the_shells_for_every_agent_on_a_pc(cx: &mut TestAppContext) {
    crate::testkit::pc_keys::as_a_pc(|| {
        for who in ["Claude Code", "Codex", "omp"] {
            the_draft_waits_while_the_keyboard_is_beside(cx, who);
        }
    });
}
