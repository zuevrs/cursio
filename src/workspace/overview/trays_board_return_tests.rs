//! What a press on a card of the Board does to the rail and to the question it was for, over the real shell (the way of the answer is `shell/board_answer.rs`).
//! Two projects have an agent of one name each, and each asks the same thing in the same offers: an answer that was picked for one of them is typed into that
//! one's pane and no other, is not typed into a question that came after it, says on its own card what became of it, and takes nothing from the rail that the
//! person has open. The windows are of GPUI's test platform and the agents are plain panes that say how they stand and whose screens show the dialog, as Claude
//! Code draws it (no program starts).

use super::names_tests::{attach_seen_tab, pane_info, status_of};
use super::*;
use crate::wire::AgentState;
use crate::workspace::rail_agents::{Unsent, take_interrupted_bytes, take_later_bytes};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::time::Duration;

/// What Claude Code draws when it asks leave to run a command: Cursio reads the three offers off the screen (`menu::find`).
const DIALOG: &str = "\r\n Bash command\r\n\r\n   cargo test --release\r\n   Run the unit tests\r\n\r\n Do you want to proceed?\r\n \u{276f} 1. Yes\r\n   2. Yes, and don't ask again for cargo commands\r\n   3. No, and tell Claude what to do differently (esc)\r\n";
/// What it draws when it goes on to ask leave for another command: the same question, and the very same offers.
const NEXT_COMMAND: &str = "\x1b[2J\x1b[H\r\n Bash command\r\n\r\n   rm -rf target\r\n   Clear the build\r\n\r\n Do you want to proceed?\r\n \u{276f} 1. Yes\r\n   2. Yes, and don't ask again for cargo commands\r\n   3. No, and tell Claude what to do differently (esc)\r\n";
/// What it draws when it goes on to ask something else, with other offers.
const MOVED: &str = "\x1b[2J\x1b[H\r\n Edit file\r\n\r\n   src/lib.rs\r\n\r\n Make this edit?\r\n \u{276f} 1. Apply\r\n   2. Skip\r\n";
const OFFERS: [&str; 3] = ["Yes", "Yes, and don't ask again for cargo commands", "No, and tell Claude what to do differently (esc)"];
const MOVED_OFFERS: [&str; 2] = ["Apply", "Skip"];

/// The window of the shell over a workspace that starts nothing, with the Board open on two tabs: the Terminal agents of two panes, one in each, in
/// projects of their own, each asking `DIALOG`.
struct Setup {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<crate::shell::Shell>,
    workspace: Entity<Workspace>,
}

/// What a pane of the project `project` is while its agent waits: it says it waits, with a number that the server gave to what it said.
fn waiting_in(pane: PaneId, project: &str) -> PaneInfo {
    let waiting = status_of(AgentState::Waiting, "Needs approval: Run cargo test", "Run the tests", pane as u64);
    PaneInfo { cwd: Some(format!("/tmp/{project}")), ..pane_info(pane, "claude", Some(waiting)) }
}

/// Writes `text` on the screen of the pane, as the program in it would.
fn draw(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, text: &str) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            let mut term = terminal.term.lock();
            Processor::<StdSyncHandler>::new().advance(&mut *term, text.as_bytes());
        })
    });
}

/// The agent of `pane` says something of itself, as its hooks bring it: a status of its own, with the number that the server gave to it.
fn says(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, message: &str, serial: u64) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.status = Some(status_of(AgentState::Waiting, message, "Run the tests", serial))));
}

/// The shell over this Mac's workspace with the Terminal agents of `panes` in a tab each (named for their projects), and the Board open. `undo` is `[rail]
/// undo`: how long an answer is held.
fn two_projects(cx: &mut TestAppContext, panes: [PaneId; 2], undo: f32) -> Setup {
    let guard = crate::probe::lock_window();
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let mut config = Config::default();
            config.rail.undo = undo;
            cx.new(|cx| crate::shell::Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    let workspace = cx.update(|cx| shell.read(cx).local());
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                // Nothing of the workspace listens to the folder or the server, and the panes are stand-ins: what `quiet_workspace` makes.
                ws._scan = None;
                ws._quiet = None;
                ws._news = None;
                ws.files.watch = None;
                ws.projects.watch = None;
                ws.runs = crate::workspace::schedules::Runs::default();
                let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
                for id in ids {
                    ws.session.unregister(id);
                }
                ws.tabs.clear();
                ws.panes.clear();
                attach_seen_tab(ws, &waiting_in(panes[0], "alpha"), Some("alpha"), window, cx);
                attach_seen_tab(ws, &waiting_in(panes[1], "beta"), Some("beta"), window, cx);
                ws.active = 0;
                ws.open_overview(window, cx);
            })
        })
        .expect("the window is open");
    draw(cx, &workspace, panes[0], DIALOG);
    draw(cx, &workspace, panes[1], DIALOG);
    cx.run_until_parked();
    Setup { _guard: guard, handle, shell, workspace }
}

/// The card's own button for the offer `option` of the dialog in `pane`, on the card of the tab at `tab`, pressed as its click does (`ask_buttons`
/// builds the same `Pressed`): `label` is the words that the card drew it with.
fn press_offer(cx: &mut TestAppContext, setup: &Setup, tab: usize, pane: PaneId, option: usize, label: &str) {
    setup
        .handle
        .update(cx, |_, window, cx| {
            setup.workspace.update(cx, |ws, cx| {
                let pressed = Pressed { option, risk: crate::waiting::Risk::of(label), label: label.to_string(), thread: false, ask: None };
                ws.board_choose(tab, Some(pane), &pressed, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// The press of an offer of `DIALOG`.
fn press(cx: &mut TestAppContext, setup: &Setup, tab: usize, pane: PaneId, option: usize) {
    press_offer(cx, setup, tab, pane, option, OFFERS[option]);
}

/// What the card of the tab at `tab` says under its facts: a note of a button (`Sending ...`, `Not sent: ...`) takes the place of the question.
fn said_on(cx: &mut TestAppContext, setup: &Setup, tab: usize) -> String {
    setup.workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        ws.inbox_face(tab, &laid, &agents, &titles, overview, false, cx).glance.said
    })
}

/// The agent of this computer whose card the person has open on the rail, if any.
fn rail_card(cx: &mut TestAppContext, setup: &Setup) -> Option<crate::rail::Key> {
    setup.shell.read_with(cx, |shell, _| shell.open_card_for_test())
}

/// The person opens the card of the agent in `pane` on the rail, as a press on its tile does it.
fn open_rail_card(cx: &mut TestAppContext, setup: &Setup, pane: PaneId) {
    setup.handle.update(cx, |_, window, cx| setup.shell.update(cx, |shell, cx| shell.show_card_for_test((None, pane), window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// A press on the choice at `at` of the open card of the agent in `pane`, as the card's row says it to the shell.
fn press_on_the_rail(cx: &mut TestAppContext, setup: &Setup, pane: PaneId, at: usize) {
    setup.handle.update(cx, |_, window, cx| setup.shell.update(cx, |shell, cx| shell.rail_answer_for_test((None, pane), at, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Lets `time` pass for the shell's own clock: the hold of an answer is a timer on the executor.
fn wait(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

/// The panes that the keys after the first of an answer (typed a moment apart) went to, in the order they went.
fn later_panes() -> Vec<PaneId> {
    take_later_bytes().into_iter().map(|(pane, _)| pane).collect()
}

/// What a card says while it holds the answer made of this offer.
fn sending(offer: &str) -> String {
    format!("Sending \u{201c}{offer}\u{201d}")
}

#[gpui_kit::test]
fn with_no_hold_a_press_on_one_project_is_typed_in_its_pane_and_leaves_the_rail_card_of_another_open(cx: &mut TestAppContext) {
    let setup = two_projects(cx, [390, 391], 0.0);
    // The person has the card of the agent of the other project open on the rail, and answers the first project's question on the Board.
    open_rail_card(cx, &setup, 391);
    assert_eq!(rail_card(cx, &setup), Some((None, 391)), "the card is open before the press");
    let _ = (take_interrupted_bytes(), take_later_bytes());
    press(cx, &setup, 0, 390, 1);
    assert_eq!(take_interrupted_bytes(), vec![(390, b"\x1b[B".to_vec())], "the keys of the second offer go to the pane of the card that was pressed");
    wait(cx, Duration::from_secs(1));
    assert_eq!(later_panes(), vec![390], "and so do the rest of them, and none goes to the pane of the other project");
    assert_eq!(rail_card(cx, &setup), Some((None, 391)), "the card that the person has open on the rail is still open: a press on the Board is no business of it");
}

#[gpui_kit::test]
fn with_a_hold_a_press_on_one_project_leaves_the_rail_card_of_another_open_when_it_is_typed(cx: &mut TestAppContext) {
    let undo = Config::default().rail.undo;
    let setup = two_projects(cx, [392, 393], undo);
    open_rail_card(cx, &setup, 393);
    let _ = take_interrupted_bytes();
    press(cx, &setup, 0, 392, 1);
    assert_eq!(said_on(cx, &setup, 0), sending(OFFERS[1]), "the card says what is held");
    assert!(take_interrupted_bytes().is_empty(), "and nothing is typed while it is");
    wait(cx, Duration::from_secs_f32(undo + 0.2));
    assert_eq!(take_interrupted_bytes(), vec![(392, b"\x1b[B".to_vec())], "when the hold is over the keys go to its pane");
    assert_eq!(rail_card(cx, &setup), Some((None, 393)), "and the card of the other agent is still open on the rail");
}

#[gpui_kit::test]
fn a_press_that_is_refused_leaves_the_rail_card_of_its_agent_open_to_show_what_it_asks_now(cx: &mut TestAppContext) {
    let undo = Config::default().rail.undo;
    let setup = two_projects(cx, [394, 395], undo);
    open_rail_card(cx, &setup, 394);
    let _ = take_interrupted_bytes();
    press(cx, &setup, 0, 394, 0);
    assert!(said_on(cx, &setup, 0).starts_with("Sending"), "it is held");
    // The agent asks something else while the answer waits: the hold ends on a dialog that is not the one it was picked for.
    draw(cx, &setup.workspace, 394, MOVED);
    wait(cx, Duration::from_secs_f32(undo + 0.2));
    assert!(take_interrupted_bytes().is_empty(), "nothing is typed into the other dialog");
    assert_eq!(said_on(cx, &setup, 0), Unsent::Moved.words(), "and the card of the Board says that it was not sent");
    assert_eq!(rail_card(cx, &setup), Some((None, 394)), "the card on the rail is not put away by an answer that was not given: the person reads there what the agent asks now");
}

#[gpui_kit::test]
fn the_cards_of_two_projects_of_one_agent_are_answered_each_in_its_own_pane_and_noted_each_on_its_own_card(cx: &mut TestAppContext) {
    let undo = Config::default().rail.undo;
    let setup = two_projects(cx, [396, 397], undo);
    let _ = (take_interrupted_bytes(), take_later_bytes());
    press(cx, &setup, 0, 396, 1);
    assert_eq!(said_on(cx, &setup, 0), sending(OFFERS[1]), "the first card says what it holds");
    assert!(!said_on(cx, &setup, 1).starts_with("Sending"), "the card of the other project, whose agent has the same name, says nothing of it");
    // The person goes on to the other project's card within the hold: one answer is held at a time, so the first goes now, to its own pane.
    press(cx, &setup, 1, 397, 2);
    assert_eq!(take_interrupted_bytes(), vec![(396, b"\x1b[B".to_vec())], "the first press is typed in its own pane when the second is pressed, and in no other");
    assert!(!said_on(cx, &setup, 0).starts_with("Sending"), "its card is done with the note");
    assert_eq!(said_on(cx, &setup, 1), sending(OFFERS[2]), "and the second card says what it holds");
    wait(cx, Duration::from_secs_f32(undo + 0.2));
    assert_eq!(take_interrupted_bytes(), vec![(397, b"\x1b[B".to_vec())], "the second is typed in its own pane when its hold is over, and nothing is typed twice");
    assert_eq!(later_panes(), vec![396, 397, 397], "the rest of the keys of each go to the pane of each: one for the first, two for the second");
}

#[gpui_kit::test]
fn a_question_that_changed_while_the_answer_was_held_is_not_answered_even_when_its_offers_are_the_same(cx: &mut TestAppContext) {
    let undo = Config::default().rail.undo;
    let setup = two_projects(cx, [398, 399], undo);
    let _ = take_interrupted_bytes();
    press(cx, &setup, 0, 398, 0);
    assert!(said_on(cx, &setup, 0).starts_with("Sending"), "it is held");
    // The agent goes on to ask leave for another command, in the very same offers, and says so as it does: a new dialog and a new status.
    draw(cx, &setup.workspace, 398, NEXT_COMMAND);
    says(cx, &setup.workspace, 398, "Needs approval: Clear the build", 5000);
    wait(cx, Duration::from_secs_f32(undo + 0.2));
    assert!(take_interrupted_bytes().is_empty(), "nothing is typed into the next question: a yes for one command is not a yes for another");
    assert_eq!(said_on(cx, &setup, 0), Unsent::Moved.words(), "and the card says that its question has changed");
}

#[gpui_kit::test]
fn after_a_press_was_refused_the_press_on_the_new_question_is_typed_once_and_the_first_is_not_given_again(cx: &mut TestAppContext) {
    let undo = Config::default().rail.undo;
    let setup = two_projects(cx, [380, 381], undo);
    let _ = (take_interrupted_bytes(), take_later_bytes());
    press(cx, &setup, 0, 380, 0);
    // The agent went on to another question before the hold was over.
    draw(cx, &setup.workspace, 380, MOVED);
    says(cx, &setup.workspace, 380, "Needs approval: Edit src/lib.rs", 5001);
    wait(cx, Duration::from_secs_f32(undo + 0.2));
    assert!(take_interrupted_bytes().is_empty(), "the answer to the first question is not typed into the second");
    assert_eq!(said_on(cx, &setup, 0), Unsent::Moved.words(), "and the card says so");
    // The person reads the new question on the card and answers it with one of its own offers: that press is the only one that is typed, and only once.
    press_offer(cx, &setup, 0, 380, 1, MOVED_OFFERS[1]);
    assert!(take_interrupted_bytes().is_empty(), "the new answer is held as any is");
    wait(cx, Duration::from_secs_f32(undo + 0.2));
    assert_eq!(take_interrupted_bytes(), vec![(380, b"\x1b[B".to_vec())], "when its hold is over its keys go to the pane: the second offer is one step down");
    wait(cx, Duration::from_secs(10));
    assert!(take_interrupted_bytes().is_empty(), "and nothing of the first press, or of this one, goes again");
    assert_eq!(later_panes(), vec![380], "the Enter that ends the answer goes once");
}

#[gpui_kit::test]
fn a_press_on_the_rails_own_card_is_typed_and_puts_that_card_away_as_it_did(cx: &mut TestAppContext) {
    let setup = two_projects(cx, [372, 373], 0.0);
    open_rail_card(cx, &setup, 372);
    let _ = take_interrupted_bytes();
    press_on_the_rail(cx, &setup, 372, 1);
    assert_eq!(take_interrupted_bytes(), vec![(372, b"\x1b[B".to_vec())], "the keys of the second offer go to the pane of the card that was pressed");
    assert_eq!(rail_card(cx, &setup), None, "an answer from the rail's own card puts that card away: that is what the card is for");
}
