//! The listening strip over a Thread's field follows dictation in the Thread that has the keyboard and in no other (b3286, `Workspace::dictation_bar_at`): the window pushes what the talk
//! looks like, and a Thread that does not have the keyboard is shown nothing, so that a talk that went on while the keyboard moved leaves no strip behind.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::dictation::{Bar, Stage};
use gpui_kit::TestAppContext;

/// What a program that began a conversation would have told: the pane shows a Thread.
pub(super) fn a_conversation(pane: PaneId) -> [crate::chat::Event; 2] {
    [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("dictation-bar-test-{pane}")) },
    ]
}

/// Two tabs, a shell beside a Thread in each; the keyboard is in the Thread of the first.
fn two_threads(cx: &mut TestAppContext, base: PaneId) -> (crate::probe::WindowGuard, Entity<Workspace>, [PaneId; 2]) {
    let threads = [base + 2, base + 4];
    let (guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[base + 1, threads[0]], "one", window, cx);
        tab_of(&mut ws, &[base + 3, threads[1]], "two", window, cx);
        ws
    });
    cx.update(|cx| {
        for thread in threads {
            let terminal = workspace.read(cx).panes[&thread].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(thread), cx));
        }
        workspace.update(cx, |ws, _| {
            ws.active = 0;
            let active = ws.active;
            ws.tabs[active].focused = threads[0];
        });
    });
    cx.run_until_parked();
    (guard, workspace, threads)
}

fn shown_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, thread: PaneId) -> Option<Bar> {
    cx.update(|cx| workspace.read(cx).panes[&thread].chat.as_ref().expect("the Thread").read(cx).dictation().cloned())
}

#[gpui_kit::test]
fn the_strip_is_pushed_to_the_thread_that_has_the_keyboard_and_to_no_other_and_goes_when_the_talk_does(cx: &mut TestAppContext) {
    let (_guard, workspace, [first, second]) = two_threads(cx, 80);
    let bar = Bar { stage: Stage::Listening, words: "fix the login".into(), levels: vec![0.2, 0.7] };
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.dictation_bar_at(Some(bar.clone()), None, cx)));
    assert_eq!(shown_in(cx, &workspace, first), Some(bar.clone()), "the Thread that has the keyboard shows the talk");
    assert_eq!(shown_in(cx, &workspace, second), None, "and the other shows nothing");
    // The keyboard moves to the other Thread while the talk goes on: the next push follows it, and the first is cleared.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            // The second Thread is in the second tab: the keyboard goes there.
            ws.active = 1;
            ws.tabs[1].focused = second;
            ws.dictation_bar_at(Some(bar.clone()), None, cx);
        })
    });
    assert_eq!((shown_in(cx, &workspace, first), shown_in(cx, &workspace, second)), (None, Some(bar)), "the talk is where the keyboard went");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.dictation_bar_at(None, None, cx)));
    assert_eq!((shown_in(cx, &workspace, first), shown_in(cx, &workspace, second)), (None, None), "no talk, no strip");
}
