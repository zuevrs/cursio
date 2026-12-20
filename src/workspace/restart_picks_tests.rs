//! A Thread that is started again from an earlier message keeps the options that its person chose (his A1037f, 2026-11-20).
//!
//! Send of the box that edits a message, and the arrow of a turn's card, take the conversation back to before a message. Only omp does that in place; every other agent is started
//! again as a new session, which begins at the agent's own model, effort and mode. A model chosen in the chip of the box (or of the field) went with the old session, so the edited
//! words were answered by the old model and the chip went back to it. The new session is now asked for what the Thread had, the model first, once its agent is up, as a fork is
//! (`fork_carry`), and the words that go with Send wait for that (`Terminal::picks_wait`).
//!
//! No agent runs: the Thread and the new session are stand-ins, each told what its agent would tell it, and what the window would have asked of the new session is read from
//! `fork_carry::asked_in_test`.

use super::fork_carry::asked_in_test;
use super::limit_continue_window_tests::settle;
use super::switch_picks_tests::{asked_for, option, pair};
use super::switch_unwritten_tests::{folder, homes_in, scene, session_of, with};
use super::*;
use crate::chat::{Event, How, Item, Setting};
use crate::sessions::Product;
use gpui_kit::TestAppContext;

/// The pane of the Thread that is started again.
const PANE: PaneId = 771;

const MODELS: [&str; 2] = ["m1", "m2"];
const EFFORTS: [&str; 3] = ["e1", "e2", "e3"];
/// Codex's own words for its access: the step that a new session begins in, and the lowest step. Mended to the new fact: no engine runs here to keep what the agent confirmed of the access, and a Thread that
/// no record says anything of goes into a new session only as the lowest step (`fork_carry::access_to_carry`), so the person's pick is that one and not `plan`, which no row of Codex's card names.
const MODES: [&str; 2] = ["agent", "read-only"];

/// What the person chose in the Thread: the second model, the second effort and the lowest access. The effort is listed first on purpose: the model is asked for first whatever the order.
fn chosen() -> Vec<Setting> {
    vec![option("effort", "thought_level", "e2", &EFFORTS), option("model", "model", "m2", &MODELS), option("mode", "mode", "read-only", &MODES)]
}

/// What a new session has: the agent's own first model, effort and mode.
fn defaults() -> Vec<Setting> {
    vec![option("effort", "thought_level", "e1", &EFFORTS), option("model", "model", "m1", &MODELS), option("mode", "mode", "agent", &MODES)]
}

/// 10 ms go by. The window looks at a new session each 50 ms and tries its first words each 50 ms, so one step never holds two of either: which step something happened in is its order.
fn tick(cx: &mut TestAppContext) {
    let step = Duration::from_millis(10);
    cx.executor().advance_clock(step);
    crate::widgets::advance_clock(step);
    cx.run_until_parked();
}

/// Whether the first words that the window says to the agent of `pane` have not gone yet: `replace_chat_in_pane` holds the flag, and `say_files_when_up` puts it down once they went.
fn words_wait(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).pointer_waits)
}

#[gpui_kit::test]
fn a_thread_started_again_from_a_message_is_asked_for_what_its_person_chose_before_the_edited_words_go(cx: &mut TestAppContext) {
    // The link of a stand-in takes nothing, so the first words that the window says would wait for it until they were given up.
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("restart-picks");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Codex));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Codex, &session, &root);
    // Two messages were answered, and the person chose the options of the Thread meanwhile (the agent says them as they stand).
    let user = |text: &str| Event::User { text: text.into(), queued: false, files: Vec::new() };
    let done = || Event::Done { how: How::Fine, words: "done".into(), secs: 1 };
    let told = [
        Event::Settings { items: chosen() },
        user("first"),
        Event::Started,
        Event::Said { text: "one".into(), fresh: true },
        done(),
        user("second"),
        Event::Started,
        Event::Said { text: "two".into(), fresh: true },
        done(),
    ];
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx)));
    settle(cx, handle);
    // Send of the box that edits the second message: the Thread is cut before it and the new words are said again in a new session.
    let keep = with(cx, handle, &workspace, |ws, _, cx| {
        let log = ws.panes[&PANE].terminal.read(cx).chat().expect("a Thread");
        log.items.iter().rposition(|item| matches!(item, Item::User { .. })).expect("the second message is a row")
    });
    asked_in_test();
    with(cx, handle, &workspace, |ws, window, cx| ws.restart_pane_from(PANE, keep, Some(("second, edited".to_string(), Vec::new())), Vec::new(), window, cx));
    let new_pane = cx.update(|cx| workspace.read(cx).tabs[0].focused);
    assert_ne!(new_pane, PANE, "the Thread goes on in a new session, in a pane of its own");
    assert!(words_wait(cx, &workspace, new_pane), "the edited words wait for the new agent to come up");
    // The new agent comes up at its own options, as a program that starts says it: that the conversation begins, its options, and that it is ready with its session.
    let up = [Event::Reset, Event::Settings { items: defaults() }, Event::Hello { who: Product::Codex.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some("new-session".into()) }];
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&new_pane].terminal.update(cx, |terminal, cx| terminal.hears(&up, cx)));
    let (mut asked, mut asked_in, mut said_in) = (Vec::new(), Vec::new(), None);
    for step in 1..=60 {
        tick(cx);
        for ask in asked_for(new_pane, "restart") {
            asked.push(ask);
            asked_in.push(step);
        }
        if !words_wait(cx, &workspace, new_pane) {
            said_in = Some(step);
            break;
        }
    }
    eprintln!("restart picks: the new session was asked {asked:?} in steps {asked_in:?}, the edited words went in step {said_in:?} (a step is 10 ms)");
    assert_eq!(
        asked,
        [pair("model", "m2"), pair("effort", "e2"), pair("mode", "read-only")],
        "the new session is asked for what the person had chosen, the model first (asked in steps {asked_in:?}, the words went in step {said_in:?})"
    );
    let said_in = said_in.expect("the edited words went");
    assert!(asked_in.iter().all(|step| *step < said_in), "and the words went after the last of them: asked in steps {asked_in:?}, the words in step {said_in}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A Thread whose access is above the lowest step and that nothing here can confirm (no record says that the agent took it: this stand-in has no engine to keep one) is not started again at the first press. The
/// new session would come up in the access of its own agent, whatever the person had narrowed the Thread to (`Workspace::may_go_on_from`): the Thread says so and goes on as it was, with its pane, and the same
/// press again goes on. Nothing is asked of any agent before that.
#[gpui_kit::test]
fn a_thread_whose_access_nothing_confirms_is_told_before_it_is_started_again_and_the_same_press_goes_on(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("restart-picks-told");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Codex));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Codex, &session, &root);
    let user = |text: &str| Event::User { text: text.into(), queued: false, files: Vec::new() };
    let done = || Event::Done { how: How::Fine, words: "done".into(), secs: 1 };
    let told = [
        Event::Settings { items: vec![option("model", "model", "m2", &MODELS), option("mode", "mode", "agent", &MODES)] },
        user("first"),
        Event::Started,
        Event::Said { text: "one".into(), fresh: true },
        done(),
        user("second"),
        Event::Started,
        Event::Said { text: "two".into(), fresh: true },
        done(),
    ];
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx)));
    settle(cx, handle);
    let keep = with(cx, handle, &workspace, |ws, _, cx| {
        let log = ws.panes[&PANE].terminal.read(cx).chat().expect("a Thread");
        log.items.iter().rposition(|item| matches!(item, Item::User { .. })).expect("the second message is a row")
    });
    asked_in_test();
    with(cx, handle, &workspace, |ws, window, cx| ws.restart_pane_from(PANE, keep, Some(("second, edited".to_string(), Vec::new())), Vec::new(), window, cx));
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs[0].focused), PANE, "nothing was made: the Thread is still in the pane that it was in");
    assert!(asked_in_test().is_empty(), "and no agent was asked for anything");
    let note = cx.update(|cx| workspace.read(cx).panes[&PANE].note.as_ref().map(|note| note.text.clone())).expect("the Thread says why nothing was done");
    assert!(note.starts_with("Nothing was done") && note.contains("Codex"), "{note}");
    // The same press again is the person's word to go on.
    with(cx, handle, &workspace, |ws, window, cx| ws.restart_pane_from(PANE, keep, Some(("second, edited".to_string(), Vec::new())), Vec::new(), window, cx));
    let new_pane = cx.update(|cx| workspace.read(cx).tabs[0].focused);
    assert_ne!(new_pane, PANE, "the Thread goes on in a new session, in a pane of its own");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_first_words_said_to_a_new_session_wait_while_its_options_are_still_to_be_asked(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("restart-picks-wait");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Codex));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Codex, &session, &root);
    // The agent is up and can be told. The options that the person chose are still to be asked of it, and the window has its own first words for it, as after a restart.
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.panes[&PANE].terminal.update(cx, |terminal, _| {
            terminal.picks_wait = true;
            terminal.pointer_waits = true;
        });
        ws.say_files_when_up(PANE, "the words".to_string(), Vec::new(), "not said".to_string(), window, cx);
    });
    for _ in 0..30 {
        tick(cx);
    }
    assert!(words_wait(cx, &workspace, PANE), "the words did not go while the options of the Thread are still to be asked, however ready the agent is");
    // The options were asked of it (or given up on): what waited goes.
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.picks_wait = false));
    for _ in 0..30 {
        tick(cx);
    }
    assert!(!words_wait(cx, &workspace, PANE), "and they go once nothing is left to ask");
    let _ = std::fs::remove_dir_all(&dir);
}
