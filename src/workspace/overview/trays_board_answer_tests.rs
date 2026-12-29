//! A Terminal agent's decision pressed in its card on the Board (build6_board_decide, S4). The card draws the offers of the dialog that is on
//! the agent's screen; a press sends ONE event to the shell (`WorkspaceEvent::BoardAnswer`), which answers it as it answers the rail's card:
//! held for `[rail] undo` seconds, then typed after the dialog was read again, and refused (nothing typed, the card says so) when it moved.
//! The windows are of GPUI's test platform; the agent is a plain pane that says how it stands and whose screen shows a dialog, as Claude
//! Code draws it (no program starts), and the shell in the last tests is the real one over a workspace that starts nothing.

use super::names_tests::{Opened, attach_seen_tab, open, pane_info, status_of};
use super::*;
use crate::menu::Press;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use crate::workspace::rail_agents::{Unsent, take_interrupted_bytes};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// What Claude Code draws when it asks leave to run a command: Cursio reads the three offers off the screen (`menu::find`).
const DIALOG: &str = "\r\n Bash command\r\n\r\n   cargo test --release\r\n   Run the unit tests\r\n\r\n Do you want to proceed?\r\n \u{276f} 1. Yes\r\n   2. Yes, and don't ask again for cargo commands\r\n   3. No, and tell Claude what to do differently (esc)\r\n";
/// What it draws in place of it after it moved on: another question, with other offers.
const MOVED: &str = "\x1b[2J\x1b[H\r\n Edit file\r\n\r\n   src/lib.rs\r\n\r\n Make this edit?\r\n \u{276f} 1. Apply\r\n   2. Skip\r\n";
const OFFERS: [&str; 3] = ["Yes", "Yes, and don't ask again for cargo commands", "No, and tell Claude what to do differently (esc)"];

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

/// What a pane that is the Terminal form of an agent that waits is: it says it waits (its screen shows `DIALOG` once it is drawn there).
fn waiting_info(pane: PaneId) -> PaneInfo {
    pane_info(pane, "claude", Some(status_of(AgentState::Waiting, "Needs approval: Run cargo test", "Run the tests", pane as u64)))
}

/// What the card of the first tab says under its facts: a note of a button (`Sending ...`, `Not sent: ...`) takes the place of the question.
fn said_by_the_card(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        ws.inbox_face(0, &laid, &agents, &titles, overview, false, cx).glance.said
    })
}

/// The card's own button for the offer `option`, pressed as its click does (`ask_buttons` builds the same `Pressed`).
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, option: usize) {
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let pressed = Pressed { option, risk: crate::waiting::Risk::of(OFFERS[option]), label: OFFERS[option].to_string(), thread: false, ask: None };
                ws.board_choose(0, Some(pane), &pressed, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// A window of the Board with the Terminal agent of `pane` that asks in tab 0 and another agent at work in tab 1 (the one in front, so that
/// a press that went to the tab of the card would be seen to).
fn board_with_a_dialog(cx: &mut TestAppContext, pane: PaneId) -> Opened {
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = super::names_tests::quiet_workspace(window, cx);
        attach_seen_tab(&mut ws, &waiting_info(pane), Some("terminal agent"), window, cx);
        let busy = pane_info(pane + 1, "claude", Some(status_of(AgentState::Working, "Working", "Run the tests", pane as u64 + 1)));
        attach_seen_tab(&mut ws, &busy, Some("busy"), window, cx);
        ws.active = 1;
        ws
    });
    draw(cx, &opened.2, pane, DIALOG);
    open(cx, &opened);
    super::lanes_tests::boxes(cx, &opened);
    opened
}

/// The answers that the workspace said to the shell: the pane, the offer and the words it was drawn with.
type Said = Rc<RefCell<Vec<(PaneId, usize, String)>>>;

/// What the workspace said to the shell: the answers that a card of the Board pressed.
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Said, gpui_kit::Subscription) {
    let said = Rc::new(RefCell::new(Vec::new()));
    let log = said.clone();
    let subscription = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::BoardAnswer { pane, option, label } = event {
                log.borrow_mut().push((*pane, *option, label.clone()));
            }
        })
    });
    (said, subscription)
}

#[gpui_kit::test]
fn the_offers_of_a_terminal_agents_dialog_are_buttons_of_its_card_and_a_press_is_one_event_for_the_shell(cx: &mut TestAppContext) {
    let opened = board_with_a_dialog(cx, 360);
    let (said, _listening) = listen(cx, &opened.2);
    // Answer reveals this question's choices without sending one.
    popover_kit::click(cx, opened.1, "board-answer-", "board-answer-0");
    let drawn = popover_kit::spots(cx, opened.1, "board-choose-");
    assert_eq!(drawn.keys().map(String::as_str).collect::<Vec<_>>(), ["board-choose-0-0", "board-choose-0-1", "board-choose-0-2"], "one button for each offer of the dialog");

    let _ = take_interrupted_bytes();
    popover_kit::click(cx, opened.1, "board-choose-", "board-choose-0-1");
    assert_eq!(&*said.borrow(), &[(360, 1, OFFERS[1].to_string())], "the press says which pane, which offer, and the words the card drew it with");
    assert!(take_interrupted_bytes().is_empty(), "the workspace types nothing itself: the shell holds the answer and types it");
    assert_eq!(opened.2.read_with(cx, |ws, _| ws.active), 1, "the press does not take the person to the tab: it is no Open");
    assert!(opened.2.read_with(cx, |ws, _| ws.overview.is_some()), "and the Board stays");
}

#[gpui_kit::test]
fn the_keys_of_a_three_offer_dialog_are_made_from_the_screen_as_it_is_now_and_a_dialog_that_moved_makes_none(cx: &mut TestAppContext) {
    let opened = board_with_a_dialog(cx, 361);
    let keys = |cx: &mut TestAppContext, option: usize, label: &str| {
        opened.2.read_with(cx, |ws, cx| ws.answer_keys(361, option, Some(label), cx).map(|answer| (answer.keys, answer.stays_open)))
    };
    // The cursor is on the first offer: each offer is that many steps down, and Enter.
    assert_eq!(keys(cx, 0, OFFERS[0]), Ok((vec![Press::Enter], false)));
    assert_eq!(keys(cx, 1, OFFERS[1]), Ok((vec![Press::Down, Press::Enter], false)));
    assert_eq!(keys(cx, 2, OFFERS[2]), Ok((vec![Press::Down, Press::Down, Press::Enter], false)));

    // What is typed is the first of them, then the rest a moment later: the first is what a test sees.
    let _ = take_interrupted_bytes();
    let answer = opened.2.read_with(cx, |ws, cx| ws.answer_keys(361, 1, Some(OFFERS[1]), cx)).expect("the dialog is there");
    opened.2.update(cx, |ws, cx| ws.press_in(361, answer.keys, cx));
    assert_eq!(take_interrupted_bytes(), vec![(361, b"\x1b[B".to_vec())], "the second offer begins with one step down");

    // The agent moves on: the screen shows another question. An answer picked for the old one makes no keys, and the same place of the
    // new list is not the offer that was drawn.
    draw(cx, &opened.2, 361, MOVED);
    assert_eq!(keys(cx, 1, OFFERS[1]), Err(Unsent::Moved), "the second offer of the new dialog is not the one that was drawn");
    assert_eq!(keys(cx, 2, OFFERS[2]), Err(Unsent::Moved), "and there is no third");
    // The dialog is gone altogether: nothing is asked.
    draw(cx, &opened.2, 361, "\x1b[2J\x1b[H\r\n$ ");
    assert_eq!(keys(cx, 0, OFFERS[0]), Err(Unsent::NoDialog));
    assert!(take_interrupted_bytes().is_empty(), "nothing was typed by asking");
}

/// The shell over a workspace that starts nothing, in a window of the test platform, with the Terminal agent of `pane` that asks in the one tab
/// of this Mac's workspace (its screen shows `DIALOG`) and the Board open on it. `undo` is `[rail] undo`: how long an answer is held.
fn shell_with_a_dialog(cx: &mut TestAppContext, pane: PaneId, undo: f32) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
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
                // Nothing of the workspace listens to the folder or the server, and the pane is a stand-in: what `quiet_workspace` makes.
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
                attach_seen_tab(ws, &waiting_info(pane), Some("terminal agent"), window, cx);
                ws.active = 0;
                ws.open_overview(window, cx);
            })
        })
        .expect("the window is open");
    draw(cx, &workspace, pane, DIALOG);
    cx.run_until_parked();
    (guard, handle, workspace)
}

/// Lets `time` pass for the shell's own clock: the hold of an answer is a timer on the executor.
fn wait(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_press_in_the_card_is_held_for_the_rails_undo_seconds_as_the_rails_own_press_is_and_then_typed(cx: &mut TestAppContext) {
    let undo = Config::default().rail.undo;
    assert!(undo > 0.5, "the rail holds an answer by default: {undo}");
    let (_guard, handle, workspace) = shell_with_a_dialog(cx, 362, undo);
    let _ = take_interrupted_bytes();
    press(cx, handle, &workspace, 362, 1);
    assert!(take_interrupted_bytes().is_empty(), "nothing is typed while the answer is held");
    assert_eq!(said_by_the_card(cx, &workspace), format!("Sending \u{201c}{}\u{201d}", OFFERS[1]), "the card says what is held, in the rail's words for it");
    wait(cx, Duration::from_secs_f32(undo * 0.5));
    assert!(take_interrupted_bytes().is_empty(), "and nothing is typed half way through the hold");
    wait(cx, Duration::from_secs_f32(undo * 0.5 + 0.2));
    assert_eq!(take_interrupted_bytes(), vec![(362, b"\x1b[B".to_vec())], "when the hold ends, the keys of the second offer are typed: one step down, then Enter");
    assert!(!said_by_the_card(cx, &workspace).starts_with("Sending"), "and the card no longer says it is sending");
}

#[gpui_kit::test]
fn a_second_press_in_the_same_card_within_the_hold_replaces_the_first_and_only_the_second_is_typed(cx: &mut TestAppContext) {
    let undo = Config::default().rail.undo;
    let (_guard, handle, workspace) = shell_with_a_dialog(cx, 366, undo);
    let _ = take_interrupted_bytes();
    press(cx, handle, &workspace, 366, 0);
    wait(cx, Duration::from_secs_f32(undo * 0.5));
    // The person meant the last offer: the first is taken back, and what the card says is the second.
    press(cx, handle, &workspace, 366, 2);
    assert_eq!(said_by_the_card(cx, &workspace), format!("Sending \u{201c}{}\u{201d}", OFFERS[2]));
    wait(cx, Duration::from_secs_f32(undo * 0.75));
    assert!(take_interrupted_bytes().is_empty(), "the hold of the first press does not end the hold of the second");
    wait(cx, Duration::from_secs_f32(undo * 0.5));
    assert_eq!(take_interrupted_bytes(), vec![(366, b"\x1b[B".to_vec())], "only the keys of the last offer are typed (the first would have been Enter alone)");
}

#[gpui_kit::test]
fn with_no_hold_the_press_is_typed_at_once_as_the_rails_is(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = shell_with_a_dialog(cx, 363, 0.0);
    let _ = take_interrupted_bytes();
    press(cx, handle, &workspace, 363, 2);
    assert_eq!(take_interrupted_bytes(), vec![(363, b"\x1b[B".to_vec())], "`undo = 0`: the first of the keys goes out with the press");
}

#[gpui_kit::test]
fn a_dialog_that_moved_before_the_press_is_refused_with_nothing_held_or_typed_and_the_card_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = shell_with_a_dialog(cx, 364, Config::default().rail.undo);
    // The card was drawn with the three offers; the agent has since asked something else.
    draw(cx, &workspace, 364, MOVED);
    let _ = take_interrupted_bytes();
    press(cx, handle, &workspace, 364, 1);
    assert_eq!(said_by_the_card(cx, &workspace), Unsent::Moved.words(), "the card says why in its own line");
    wait(cx, Duration::from_secs(10));
    assert!(take_interrupted_bytes().is_empty(), "nothing was held, and nothing is typed when the time is over");
}

#[gpui_kit::test]
fn a_dialog_that_moves_while_the_answer_is_held_is_refused_when_it_would_be_typed(cx: &mut TestAppContext) {
    let undo = Config::default().rail.undo;
    let (_guard, handle, workspace) = shell_with_a_dialog(cx, 365, undo);
    let _ = take_interrupted_bytes();
    press(cx, handle, &workspace, 365, 0);
    assert!(said_by_the_card(cx, &workspace).starts_with("Sending"), "it is held");
    // The agent asks another question while the answer waits: the hold ends on a dialog that is not the one it was picked for.
    draw(cx, &workspace, 365, MOVED);
    wait(cx, Duration::from_secs_f32(undo + 0.2));
    assert!(take_interrupted_bytes().is_empty(), "nothing is typed into the other dialog");
    assert_eq!(said_by_the_card(cx, &workspace), Unsent::Moved.words(), "and the card says that it was not sent");
}
