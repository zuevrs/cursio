//! An answer pressed on a card of the Board (or on the rail) for an agent of a computer whose link dropped goes over ssh as one command, and how it ends is for the press that it was and for the question
//! that it answered, however late the news comes (`Shell::hold_answer`, `send_held_far`, `sent_far`). The window is GPUI's test platform over a closed session and the far computer is a folder of the
//! test (`far_computer_tests`): the press is made as the Board makes it, the transport runs for real against the folder (a connection that falls, and a command that is not pressed), the computer is heard from by hand
//! as a poll would bring it, and what the far side saw is read from its files. No clock runs, so nothing is polled by itself; no network and no agent. The card of the Board that says how a press ended
//! (`Workspace::board_told`) has no window for a computer that is not open here, so it is the queue and the far side that are read: whether the answer is kept to be sent again, whether anything is sent
//! of itself when the computer is back, and what was pressed there.

use super::super::rail_reply_trip_tests::fresh;
use super::far_computer_tests::Peer;
use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::AgentState;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const LS: &str = "Permission: Run ls";
const BUILD: &str = "Permission: Run rm -rf build";
const CARGO: &str = "Permission: Run cargo test";

/// The window, with the far computer `box` in its settings and watched without a window of its own. An answer held for no time is sent at once, and goes over the stand-in ssh of the folder.
struct Room {
    _guard: crate::probe::WindowGuard,
    /// The guard that keeps the stand-in ssh in the place of the real one on this thread.
    _ssh: Box<dyn std::any::Any>,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
    peer: Peer,
}

impl Drop for Room {
    /// The window was said to be away for this test only.
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

fn room(cx: &mut TestAppContext, name: &str) -> Room {
    fresh();
    let peer = Peer::new(name);
    let ssh: Box<dyn std::any::Any> = Box::new(crate::testkit::remote::program_in_test(peer.ssh()));
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    crate::notify::pretend_active(Some(false));
    let mut config = Config::default();
    config.rail.undo = 0.0;
    config.machines = vec![peer.machine()];
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Room { _guard: guard, _ssh: ssh, handle, shell, peer }
}

/// The agent in `pane` of the far computer.
fn far(pane: u32) -> rail::Key {
    (Some("box".to_string()), pane)
}

/// What the far computer says its agents ask, as a poll of it brings it: each pane waits for leave to run something.
fn rows(asks: &[(u32, &str)]) -> Vec<farwatch::Row> {
    asks.iter()
        .map(|(pane, said)| farwatch::Row {
            pane: *pane,
            name: None,
            program: "claude".into(),
            folder: Some("/srv/app".into()),
            exited: false,
            state: Some(AgentState::Waiting),
            message: Some(said.to_string()),
            task: None,
            activity: None,
            agent: Some("Claude Code".into()),
            subagents: Vec::new(),
        })
        .collect()
}

/// What the cards of those agents offer, as the shell has read it there: `Yes` and `No`, whatever is asked.
fn offers(shell: &mut Shell, asks: &[(u32, &str)]) {
    for (pane, said) in asks {
        let menu = farwatch::menu_of(&format!("{said}\n1. Yes\n2. No\n"));
        shell.far.menus.insert(far(*pane), FarMenu { said: said.to_string(), menu });
    }
}

/// The far computer is first heard of: its watch has what it said and is not to be asked again before an hour is out (no clock runs in these tests), and the queue knows what is asked.
fn begin(cx: &mut TestAppContext, room: &Room, asks: &[(u32, &str)]) {
    room.shell.update(cx, |shell, _| {
        let now = Instant::now();
        let mut watch = Watch::new("box", now);
        let _ = watch.answered(Ok(rows(asks)), now);
        watch.due = Some(now + Duration::from_secs(3600));
        shell.far.watches.push(watch);
        offers(shell, asks);
    });
    room.handle.update(cx, |_, window, cx| room.shell.update(cx, |shell, cx| shell.sync_asks(window, cx))).expect("the window is open");
}

/// The far computer is heard from again, as a poll of it brings it. The tasks that are out (an answer on its way) are not run by this.
fn hears(cx: &mut TestAppContext, room: &Room, asks: &[(u32, &str)]) {
    room.handle
        .update(cx, |_, window, cx| {
            room.shell.update(cx, |shell, cx| {
                offers(shell, asks);
                shell.heard("box", Ok(rows(asks)), window, cx);
            })
        })
        .expect("the window is open");
}

/// The first offer, `Yes`, of what the agent in `pane` asks is pressed: on a card of the Board (`from_board`), or on the card of the rail. It is held for no time and so sent at once, on a task that the next
/// `run_until_parked` runs.
fn press(cx: &mut TestAppContext, room: &Room, pane: u32, from_board: bool) {
    let key = far(pane);
    room.handle
        .update(cx, |_, window, cx| {
            room.shell.update(cx, |shell, cx| shell.hold_answer(&key, 0, "Yes".to_string(), "Claude Code".to_string(), from_board, window, cx))
        })
        .expect("the window is open");
}

/// The answer that is kept for the agent in `pane`, to be sent when the computer is back.
fn kept_for(cx: &mut TestAppContext, room: &Room, pane: u32) -> Option<String> {
    room.shell.read_with(cx, |shell, _| shell.asks.kept_of(&far(pane)).map(|kept| kept.label.clone()))
}

/// What the queue says the agent in `pane` asks.
fn title_of(cx: &mut TestAppContext, room: &Room, pane: u32) -> Option<String> {
    room.shell.read_with(cx, |shell, _| shell.asks.of_pane(&far(pane)).map(|waiting| waiting.title.clone()))
}

fn ask_of(cx: &mut TestAppContext, room: &Room, pane: u32) -> Option<waiting::Id> {
    room.shell.read_with(cx, |shell, _| shell.asks.of_pane(&far(pane)).map(|waiting| waiting.id.clone()))
}

/// Whether an answer to the agent in `pane` is on its way and not yet known to have got there.
fn on_its_way(cx: &mut TestAppContext, room: &Room, pane: u32) -> bool {
    room.shell.read_with(cx, |shell, _| shell.asks.on_its_way(&far(pane)).is_some())
}

#[gpui_kit::test]
fn a_press_on_the_board_that_dies_on_the_way_is_never_sent_again_and_its_late_news_is_for_the_question_it_was_for(cx: &mut TestAppContext) {
    let room = room(cx, "far-board-scenario");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.screen(8, "Run cargo test?", &["Yes", "No"]);
    begin(cx, &room, &[(7, LS), (8, CARGO)]);
    let first = ask_of(cx, &room, 7).expect("the agent in pane 7 asks");
    let other = ask_of(cx, &room, 8).expect("and so does the one in pane 8");

    // The transport is inert: the press goes out and the connection falls before the command is there.
    room.peer.mode("drop");
    press(cx, &room, 7, true);
    assert!(on_its_way(cx, &room, 7), "the answer is on its way, and the ask is out of the queue meanwhile");

    // The agent goes on to a question that offers the very same things, and the computer is heard from before the news of the press comes: what is asked now has no card yet to be answered
    // with the old answer's twin.
    room.peer.screen(7, "Run rm -rf build?", &["Yes", "No"]);
    hears(cx, &room, &[(7, BUILD), (8, CARGO)]);
    assert_eq!(title_of(cx, &room, 7), None, "the next question of the pane is not listed while an answer to the one before is on its way");

    // The delayed failure is delivered.
    cx.run_until_parked();
    assert_eq!((room.peer.calls(), room.peer.presses()), (1, Vec::<String>::new()), "one connection was made, and nothing was pressed over it");
    assert_eq!(kept_for(cx, &room, 7), None, "a press of the Board is never kept to be sent when the computer is back");
    assert_eq!(title_of(cx, &room, 7).as_deref(), Some(BUILD), "the ask is back, and it says what the agent asks now");
    assert_eq!(ask_of(cx, &room, 7), Some(first), "it is the same ask, named as it was");
    assert_eq!(ask_of(cx, &room, 8), Some(other), "the card of the other agent was not touched");
    assert!(!on_its_way(cx, &room, 7) && !on_its_way(cx, &room, 8));

    // The computer is back, and is said to be so more than once: nothing goes of itself.
    room.peer.mode("ok");
    hears(cx, &room, &[(7, BUILD), (8, CARGO)]);
    cx.run_until_parked();
    hears(cx, &room, &[(7, BUILD), (8, CARGO)]);
    cx.run_until_parked();
    assert_eq!((room.peer.calls(), room.peer.presses()), (1, Vec::<String>::new()), "the old answer is not replayed by the computer coming back");

    // The person presses again, on what they see: one command, one press, on the question that is there.
    press(cx, &room, 7, true);
    cx.run_until_parked();
    assert_eq!(room.peer.calls(), 2);
    assert_eq!(room.peer.presses(), ["7|Yes|1|Run rm -rf build?"], "pressed once, on the question that was there when it was pressed");
    assert!(!on_its_way(cx, &room, 7), "it got there, and is held as an answer that got there is");
    assert!(title_of(cx, &room, 8).is_some(), "the other agent was never answered");

    // Pressed once more on the same card, it finds nothing asked there and is refused by the far side: nothing is pressed twice.
    press(cx, &room, 7, true);
    cx.run_until_parked();
    assert_eq!(room.peer.presses().len(), 1);
}

#[gpui_kit::test]
fn the_news_of_an_earlier_press_on_the_board_is_not_taken_for_a_later_press_of_the_rail_and_only_what_was_kept_is_sent_once(cx: &mut TestAppContext) {
    let room = room(cx, "far-board-overlap");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.screen(8, "Run cargo test?", &["Yes", "No"]);
    begin(cx, &room, &[(7, LS), (8, CARGO)]);

    // A press of the Board, and before its news a press of the rail for another agent: the shell has one place for "a card of the Board picked it", and the later press takes it.
    room.peer.mode("drop");
    press(cx, &room, 7, true);
    press(cx, &room, 8, false);
    // Both fall on the way, in whichever order they are run.
    cx.run_until_parked();
    assert_eq!((room.peer.calls(), room.peer.presses()), (2, Vec::<String>::new()));
    assert_eq!(kept_for(cx, &room, 7), None, "the press of the Board is not kept, whatever was picked after it");
    assert_eq!(kept_for(cx, &room, 8).as_deref(), Some("Yes"), "the press of the rail is kept, and the card says it will be sent again");
    assert!(title_of(cx, &room, 7).is_some() && title_of(cx, &room, 8).is_some(), "both asks are back");

    // The computer is back: what was kept goes, once, and the press of the Board does not.
    room.peer.mode("ok");
    hears(cx, &room, &[(7, LS), (8, CARGO)]);
    cx.run_until_parked();
    hears(cx, &room, &[(7, LS), (8, CARGO)]);
    cx.run_until_parked();
    assert_eq!(room.peer.calls(), 3);
    assert_eq!(room.peer.presses(), ["8|Yes|1|Run cargo test?"], "one press, of the answer that was kept, and none for pane 7");
    assert_eq!(kept_for(cx, &room, 8), None);
    assert!(!on_its_way(cx, &room, 8), "what went again ended as the answer of its own ask");
    assert!(title_of(cx, &room, 7).is_some(), "the agent in pane 7 still asks, for its press was not sent");
}

#[gpui_kit::test]
fn a_second_press_for_an_agent_whose_answer_is_still_on_its_way_sends_nothing(cx: &mut TestAppContext) {
    let room = room(cx, "far-board-twice");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    begin(cx, &room, &[(7, LS)]);

    // Pressed, and pressed again before the first came back: the second has no ask to be refused by (the first took it), and is refused for the answer that is on its way.
    press(cx, &room, 7, true);
    press(cx, &room, 7, true);
    let refused = room.shell.read_with(cx, |shell, _| shell.asks_refused.is_some());
    assert!(refused, "the second press was told that the agent was answered");
    cx.run_until_parked();
    assert_eq!(room.peer.calls(), 1, "one command for two presses");
    assert_eq!(room.peer.presses(), ["7|Yes|1|Run ls?"]);
    assert!(!on_its_way(cx, &room, 7), "and the pane is free once the answer has got there");
}

#[gpui_kit::test]
fn a_press_on_the_board_held_up_on_the_way_is_not_the_answer_to_the_question_that_the_agent_asks_when_it_arrives(cx: &mut TestAppContext) {
    let room = room(cx, "far-board-held-up");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    begin(cx, &room, &[(7, LS)]);

    // The connection holds the press on the way. Meanwhile the question is answered at the keyboard there, and the agent asks the very same question again, with the very same offers: it has
    // said more since (the far side moves its count on while the command is held, `Peer::later`).
    room.peer.mode("moves_on");
    room.peer.later(7, "Run ls?", &["Yes", "No"], 3);
    press(cx, &room, 7, true);
    cx.run_until_parked();
    assert_eq!(room.peer.asked(), ["answer --label Yes --said 0 7 1"], "the press of the Board went with what the agent had said when it was picked, which is nothing here");
    assert_eq!(room.peer.presses(), Vec::<String>::new(), "and it was not pressed on the question that is asked when it arrived");
    assert_eq!(kept_for(cx, &room, 7), None, "it is not kept to be sent when the computer is back");
    assert!(title_of(cx, &room, 7).is_some() && !on_its_way(cx, &room, 7), "the ask is back, for the person to answer on what they see");

    // The computer is back, and heard again: nothing goes of itself.
    hears(cx, &room, &[(7, LS)]);
    cx.run_until_parked();
    assert_eq!(room.peer.calls(), 1);

    // The press of the rail's card is held to the label alone, as it was, and is made on what is asked there.
    press(cx, &room, 7, false);
    cx.run_until_parked();
    assert_eq!(room.peer.presses(), ["7|Yes|1|Run ls?"]);
}

#[gpui_kit::test]
fn a_press_on_the_board_whose_word_back_was_lost_is_not_said_to_be_unsent_nor_sent_again(cx: &mut TestAppContext) {
    let room = room(cx, "far-board-lost-word");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    begin(cx, &room, &[(7, LS)]);

    // The command is run there, and the connection falls before the word of it comes back.
    room.peer.mode("lose_reply");
    press(cx, &room, 7, true);
    cx.run_until_parked();
    assert_eq!((room.peer.calls(), room.peer.presses()), (1, vec!["7|Yes|1|Run ls?".to_string()]), "it was pressed once, over the connection that fell");
    assert_eq!(kept_for(cx, &room, 7), None, "a press of the Board is never kept, whatever was lost");
    let note = room.shell.read_with(cx, |shell, _| shell.rail_pending.is_some());
    assert!(!note, "the rail says nothing of an answer that may have got there: the card of the Board says what is known");

    // The computer is back and its agent has gone on: nothing is sent of itself, and the answer that may have got there is not pressed again.
    room.peer.mode("ok");
    hears(cx, &room, &[]);
    cx.run_until_parked();
    hears(cx, &room, &[]);
    cx.run_until_parked();
    assert_eq!((room.peer.calls(), room.peer.presses().len()), (1, 1));
}
