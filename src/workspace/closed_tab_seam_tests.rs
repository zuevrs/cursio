//! The note of a switch is kept with a closed tab (`build87_thread_first_next`, t5, found in the walk: Reopen Closed Tab on a Thread that went on with
//! another agent). `SavedAgent::seam` keeps it for a window that is opened again; a tab that is closed and brought back goes back to the new agent's
//! session in the same way, and that session holds only the pointer to the brief, so the note goes with the closed tab (`ClosedTab::seam`) and is put
//! above the pointer again: without it the pointer is a long box of words, as a person's own message that reads like it would be. The same goes for the
//! agent's own screen: the pane that takes the Thread's place when the agent goes to its other form is given the note (`Terminal::pending_seam`), and
//! gives it on to the Thread that takes the screen's place when the agent goes back.

use super::first_thread_tests::{Scene, first_terminal, opened};
use super::*;
use crate::chat::{Event as Said, Item};
use crate::config::{AgentConfig, NewTabOpens};
use crate::handoff::{self, Where};
use gpui_kit::TestAppContext;

const SEAM: &str = "Continued with Claude Code \u{b7} Summary";

fn pointer() -> String {
    handoff::first_prompt("Codex", "/work/app", Where::File(Path::new("/data/handoffs/codex-to-claude-code.md")))
}

/// What the new agent's session tells a window from its beginning: its first message is the pointer, then its answer to it.
fn told_by_the_session() -> Vec<Said> {
    vec![
        Said::Reset,
        Said::Hello { who: "Claude Code".to_string(), cwd: String::new(), ready: true, session: Some("sess-9".to_string()) },
        Said::User { text: pointer(), queued: false, files: Vec::new() },
        Said::Said { text: "Carrying on.".to_string(), fresh: true },
    ]
}

/// A window whose first tab is a Thread with Claude Code (a stand-in: nothing is started in a test) that has said what a session says. `switched` is
/// whether it went on from another agent in its pane, which is what puts the note above the pointer.
fn thread(cx: &mut TestAppContext, switched: bool) -> Scene {
    let scene = opened(cx, Some(NewTabOpens::Thread), &[("Claude Code", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE)]);
    cx.update(|cx| {
        scene.2.update(cx, |ws, _| {
            ws.config.agents.push(AgentConfig {
                name: "Claude Code".to_string(),
                command: "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp".to_string(),
            });
        });
    });
    let terminal = first_terminal(&scene.2, cx);
    let told = told_by_the_session();
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told[..2], cx);
            if switched {
                // What the window puts when it goes on in the pane (`replace_chat_in_pane`), before the new agent is told its first message.
                terminal.chat_put(Item::Note { text: SEAM.to_string(), bad: false }, cx);
            }
            terminal.hears(&told[2..], cx);
        });
    });
    scene
}

/// Closes the first tab (a second one is opened first, so that the window keeps a tab) and brings it back; what the closed tab kept and the pane that
/// came back.
fn closed_and_reopened(scene: &Scene, cx: &mut TestAppContext) -> (Option<String>, Entity<Terminal>) {
    let kept = cx
        .update_window(scene.1, |_, window, cx| {
            scene.2.update(cx, |ws, cx| {
                ws.open_tab(None, None, window, cx);
                ws.request_close_tab(0, window, cx);
                let kept = ws.closed.first().expect("the tab was kept").seam.clone();
                ws.reopen_closed_tab(0, window, cx);
                kept
            })
        })
        .expect("the window");
    cx.run_until_parked();
    let back = cx.update(|cx| {
        let ws = scene.2.read(cx);
        // Mended to the new fact (`ClosedTab::at`): the tab comes back where it stood, the first of the two, and not at the end of the row.
        let tab = ws.tabs.first().expect("the tab is back");
        ws.panes[&tab.focused].terminal.clone()
    });
    (kept, back)
}

#[gpui_kit::test]
fn a_closed_tab_of_a_thread_that_went_on_with_another_agent_keeps_the_note_of_its_switch(cx: &mut TestAppContext) {
    let scene = thread(cx, true);
    let (kept, back) = closed_and_reopened(&scene, cx);
    assert_eq!(kept.as_deref(), Some(SEAM), "the closed tab keeps the note");
    let given = cx.update(|cx| carry_on::seam_of_terminal(back.read(cx)));
    assert_eq!(given.as_deref(), Some(SEAM), "and the tab that is brought back is given it, for its session's first message");
}

#[gpui_kit::test]
fn the_reopened_thread_has_the_note_above_the_pointer_when_its_session_is_told(cx: &mut TestAppContext) {
    let scene = thread(cx, true);
    let (_, back) = closed_and_reopened(&scene, cx);
    cx.update(|cx| back.update(cx, |terminal, cx| terminal.hears(&told_by_the_session(), cx)));
    let items = cx.update(|cx| back.read(cx).chat().expect("a Thread").items.clone());
    let at = items.iter().position(|item| matches!(item, Item::User { text, .. } if handoff::carried_from(text).is_some())).expect("the pointer is there");
    assert!(at > 0 && matches!(&items[at - 1], Item::Note { text, bad: false } if text == SEAM), "the divider is above the card, where it was: {items:?}");
}

#[gpui_kit::test]
fn a_closed_tab_of_a_thread_that_never_went_on_keeps_no_note(cx: &mut TestAppContext) {
    let scene = thread(cx, false);
    let (kept, back) = closed_and_reopened(&scene, cx);
    assert_eq!(kept, None, "nothing is invented for a Thread that was never switched");
    let given = cx.update(|cx| carry_on::seam_of_terminal(back.read(cx)));
    assert_eq!(given, None, "and the tab that comes back has none to wait for");
}

#[test]
fn a_record_of_a_closed_tab_that_a_build_before_wrote_has_no_note_and_is_read() {
    let old = r#"{"title":"build","chat":true,"agent":"claude","session":"5f2c"}"#;
    let tab: crate::config::ClosedTab = serde_json::from_str(old).expect("an old record is read");
    assert_eq!(tab.seam, None);
    assert!(!serde_json::to_string(&tab).expect("written").contains("seam"), "and is written as it was: no empty key");
}

/// The pane that a window puts in the place of `pane` when the agent goes to its other form (`switch_form_with`), and the note it was given. A Thread is made
/// at once, with the press, and takes the note into its log (`Terminal::begin_thread_view`), so the note is read where `carry_on` reads it: in the pane until its
/// Thread is there, and in the Thread's log after.
fn switched_form(scene: &Scene, pane: PaneId, cx: &mut TestAppContext) -> (PaneId, Option<String>) {
    cx.update_window(scene.1, |_, window, cx| scene.2.update(cx, |ws, cx| ws.switch_form_with(pane, None, false, window, cx))).expect("the window");
    cx.run_until_parked();
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        let new = ws.tabs[0].focused;
        (new, carry_on::seam_of_terminal(ws.panes[&new].terminal.read(cx)))
    })
}

#[gpui_kit::test]
fn the_switch_to_the_agents_own_screen_hands_the_note_to_the_pane_that_takes_the_place_of_the_thread(cx: &mut TestAppContext) {
    let scene = thread(cx, true);
    let pane = cx.update(|cx| scene.2.read(cx).tabs[0].focused);
    let (new, given) = switched_form(&scene, pane, cx);
    assert_ne!(new, pane, "the agent's own screen is a pane of its own");
    assert_eq!(given.as_deref(), Some(SEAM), "it is given the note, which its Thread had and the agent's session does not hold");
}

#[gpui_kit::test]
fn the_switch_back_to_the_thread_gives_the_note_on_again(cx: &mut TestAppContext) {
    let scene = thread(cx, true);
    let pane = cx.update(|cx| scene.2.read(cx).tabs[0].focused);
    let (screen, _) = switched_form(&scene, pane, cx);
    // What the agent's own screen is: a program called `claude`, at the session that the Thread was in (nothing is started in a test).
    // The screen has drawn: the switch is no longer on its way, so the press that follows is a switch of its own.
    let terminal = cx.update(|cx| {
        scene.2.update(cx, |ws, _| ws.panes.get_mut(&screen).expect("the pane").switching = None);
        scene.2.read(cx).panes[&screen].terminal.clone()
    });
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            terminal.process = Some("claude".to_string());
            terminal.resumes("sess-9".to_string());
        })
    });
    let (thread_again, given) = switched_form(&scene, screen, cx);
    assert_ne!(thread_again, screen, "the Thread is a pane of its own again");
    assert_eq!(given.as_deref(), Some(SEAM), "and it is given the note again, for the first message of its session");
}

#[gpui_kit::test]
fn a_thread_that_never_went_on_hands_no_note_to_the_pane_that_takes_its_place(cx: &mut TestAppContext) {
    let scene = thread(cx, false);
    let pane = cx.update(|cx| scene.2.read(cx).tabs[0].focused);
    let (_, given) = switched_form(&scene, pane, cx);
    assert_eq!(given, None, "nothing is made up");
}

/// Thread, screen, Thread, screen, Thread (`build221`, question 6): the pane that takes each form's place is given the note, and every Thread that is told its session from its
/// beginning has the note above the pointer ONCE, never twice, however many times the pane went to the screen and back. The screen is a program called `claude` at the session
/// and each Thread is told what the session tells (a stand-in: nothing is started in a test).
#[gpui_kit::test]
fn the_note_of_a_switch_is_above_the_pointer_once_in_every_thread_of_four_presses(cx: &mut TestAppContext) {
    let scene = thread(cx, true);
    let mut pane = cx.update(|cx| scene.2.read(cx).tabs[0].focused);
    for press in 1..=4 {
        let (new, given) = switched_form(&scene, pane, cx);
        assert_ne!(new, pane, "press {press}: the pane is replaced");
        assert_eq!(given.as_deref(), Some(SEAM), "press {press}: the pane that takes the place is given the note");
        // The switch is over: the press that follows is a switch of its own.
        let terminal = cx.update(|cx| {
            scene.2.update(cx, |ws, _| ws.panes.get_mut(&new).expect("the pane").switching = None);
            scene.2.read(cx).panes[&new].terminal.clone()
        });
        if press % 2 == 0 {
            cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&told_by_the_session(), cx)));
            let items = cx.update(|cx| terminal.read(cx).chat().expect("a Thread").items.clone());
            let notes = items.iter().filter(|item| matches!(item, Item::Note { text, bad: false } if text == SEAM)).count();
            assert_eq!(notes, 1, "press {press}: the note stands once: {items:?}");
            let at = items.iter().position(|item| matches!(item, Item::User { text, .. } if handoff::carried_from(text).is_some())).expect("the pointer is there");
            assert!(at > 0 && matches!(&items[at - 1], Item::Note { text, bad: false } if text == SEAM), "press {press}: the note is above the pointer: {items:?}");
        } else {
            cx.update(|cx| {
                terminal.update(cx, |terminal, _| {
                    terminal.process = Some("claude".to_string());
                    terminal.resumes("sess-9".to_string());
                })
            });
        }
        pane = new;
    }
}
