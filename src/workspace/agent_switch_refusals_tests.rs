//! A choice of agent that cannot go on says why in one plain line, whichever way it is made (`build80_thread_first_seams`, u2): a Thread that is at work and a
//! Manager are refused the same with the alt key held (which asks for a new tab) as without it, and nothing is made, replaced or closed. The three doors of the
//! list (the row over the field, the name in the head, the row `Agent` of the model's menu) all end in `Workspace::pick_agent`, so this is the place where it is
//! pinned; `agent_switch_tests` has the same for a click without the alt key.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::agent_switch_tests::own_catalogue;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::chat::Event as Said;
use gpui_kit::TestAppContext;

const THREAD: PaneId = 83;

fn pick(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>, agent: &'static str, alt: bool) {
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.pick_agent(THREAD, agent, alt, window, cx))).unwrap();
    cx.run_until_parked();
}

fn note_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| ws.read(cx).panes[&THREAD].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

fn forget_note(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    cx.update(|cx| ws.update(cx, |ws, _| ws.panes.get_mut(&THREAD).expect("the pane").note = None));
}

/// What the window has of its panes and tabs: a switch that was refused leaves all of it as it was.
fn shape(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (Vec<PaneId>, usize) {
    cx.update(|cx| {
        let ws = ws.read(cx);
        let mut panes: Vec<PaneId> = ws.panes.keys().copied().collect();
        panes.sort_unstable();
        (panes, ws.tabs.len())
    })
}

#[gpui_kit::test]
fn the_alt_key_does_not_get_a_thread_at_work_or_a_manager_past_the_line_that_refuses_it(cx: &mut TestAppContext) {
    let home = TestHome::new("switch-refusals");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| ws.update(cx, |ws, _| own_catalogue(ws)));
    begins_a_thread(&ws, THREAD, "Alpha", &home, cx);
    // The Thread has said something (so a choice with the alt key would hand the work to a new tab) and is at work on its next turn.
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Said::User { text: "Refactor the parser".to_string(), queued: false, files: Vec::new() },
                    Said::Said { text: "Done.".to_string(), fresh: true },
                    Said::Done { how: crate::chat::How::Fine, words: "Done".to_string(), secs: 3 },
                    Said::User { text: "And the lexer too".to_string(), queued: false, files: Vec::new() },
                    Said::Started,
                    Said::Working { doing: Some("Writing".to_string()), secs: 2 },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();
    let before = shape(cx, &ws);

    // The new fact of build87 (t4, S7): the line says what to do, which is to stop the agent first and then choose another (it said `wait for the turn to
    // end, or stop it first`); where it stands is `agent_switch_note_tests`.
    let at_work = "Alpha is at work. Stop the agent first, then choose another";
    pick(cx, handle, &ws, "beta", false);
    assert_eq!(note_of(cx, &ws), Some((at_work.to_string(), true)), "a click on a row while the agent is at work is refused in this line");
    forget_note(cx, &ws);
    pick(cx, handle, &ws, "beta", true);
    assert_eq!(note_of(cx, &ws), Some((at_work.to_string(), true)), "and so is a click with the alt key: it does not ask for a new tab either");
    assert_eq!(shape(cx, &ws), before, "no pane was made, replaced or closed, and no tab was opened");

    // A Manager is refused in its own line, with the alt key and without it, whether or not it is at work.
    forget_note(cx, &ws);
    cx.update(|cx| ws.update(cx, |ws, _| ws.session.set_manager(THREAD, true)));
    assert!(cx.update(|cx| ws.read(cx).session.is_manager(THREAD)), "the window knows the pane as a Manager");
    for alt in [false, true] {
        forget_note(cx, &ws);
        pick(cx, handle, &ws, "beta", alt);
        let (text, bad) = note_of(cx, &ws).expect("a Manager's Thread says why it is not switched");
        assert_eq!(text, super::agent_switch::MANAGER_LINE, "the line of a Manager (alt: {alt})");
        assert!(bad, "it is a trouble, not a note");
    }
    assert_eq!(shape(cx, &ws), before, "a Manager was not switched, replaced or opened in a new tab");
}

/// The line that says why a choice did not go on stays as long as any trouble of the window does: a sentence of a dozen words is no
/// quick note (`NOTED`, a second, which is for "Copied"), it has to be read before it goes.
#[gpui_kit::test]
fn the_line_that_refuses_a_choice_stays_long_enough_to_be_read(cx: &mut TestAppContext) {
    let home = TestHome::new("switch-refusal-lasts");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| ws.update(cx, |ws, _| own_catalogue(ws)));
    begins_a_thread(&ws, THREAD, "Alpha", &home, cx);
    let wait = |cx: &mut TestAppContext, secs: u64| {
        cx.executor().advance_clock(std::time::Duration::from_secs(secs));
        cx.run_until_parked();
    };

    // An agent that is not here and has no line that installs it.
    pick(cx, handle, &ws, "delta", false);
    let (text, bad) = note_of(cx, &ws).expect("an agent that is not here says so");
    assert!(text.starts_with("Delta is not installed") && bad, "{text}");
    wait(cx, 3);
    assert_eq!(note_of(cx, &ws).map(|(said, _)| said), Some(text), "three seconds later it is still there, for a person who has read half of it");
    wait(cx, 5);
    assert_eq!(note_of(cx, &ws), None, "and it does go, as a trouble goes");

    // A Thread at work.
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[Said::User { text: "Refactor the parser".to_string(), queued: false, files: Vec::new() }, Said::Started, Said::Working { doing: Some("Writing".to_string()), secs: 2 }],
                cx,
            );
        });
    });
    cx.run_until_parked();
    pick(cx, handle, &ws, "beta", false);
    // The words of build87 (t4, S7), as over the first of these.
    let at_work = "Alpha is at work. Stop the agent first, then choose another";
    assert_eq!(note_of(cx, &ws), Some((at_work.to_string(), true)));
    wait(cx, 3);
    assert_eq!(note_of(cx, &ws), Some((at_work.to_string(), true)), "the line that says a Thread is at work is there three seconds later");
    wait(cx, 5);
    assert_eq!(note_of(cx, &ws), None, "and goes");
}
