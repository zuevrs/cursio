//! An answer pressed on a card of the Board (or on the rail) for an agent of a computer whose link dropped goes over ssh as one command, and how it ends is for the press that it was and for the question
//! that it answered, however late the news comes (`Shell::hold_answer`, `send_held_far`, `sent_far`). The window is GPUI's test platform over a closed session and the far computer is a folder of the
//! test (`far_computer_tests`): the press is made as the Board makes it, the transport runs for real against the folder (a connection that falls, and a command that is not pressed), the computer is heard from by hand
//! as a poll would bring it, and what the far side saw is read from its files. No clock runs of itself, so nothing is polled by itself (the one test that holds an answer moves it, and has the computer
//! heard from by hand without a poll being due); no network and no agent. The card of the Board that says how a press ended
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
    room_held(cx, name, 0.0)
}

/// The same room, with an answer of the rail held for `undo` seconds before it goes (`[rail] undo`): the test ends the hold by moving the clock (`hold_is_over`).
fn room_held(cx: &mut TestAppContext, name: &str, undo: f32) -> Room {
    fresh();
    let peer = Peer::new(name);
    let ssh: Box<dyn std::any::Any> = Box::new(crate::testkit::remote::program_in_test(peer.ssh()));
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    crate::notify::pretend_active(Some(false));
    let mut config = Config::default();
    config.rail.undo = undo;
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
            said: None,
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

/// How many asks the Dock icon is to count now, and how many it was last told of (`Shell::sync_asks`): the two are one number when the icon is current.
fn dock_counts(cx: &mut TestAppContext, room: &Room) -> (usize, usize) {
    room.shell.read_with(cx, |shell, cx| (shell.counted_asks(cx), shell.asks_counted))
}

/// The rail is put in order, as the end of a press on a card of the Board does it: the queue, the Dock number and the cards follow what is known.
fn refresh(cx: &mut TestAppContext, room: &Room) {
    room.handle.update(cx, |_, window, cx| room.shell.update(cx, |shell, cx| shell.refresh_rail(window, cx))).expect("the window is open");
}

/// The card of the agent in `pane` is open on the rail, as a press on its tile does it.
fn show_card(cx: &mut TestAppContext, room: &Room, pane: u32) {
    let key = far(pane);
    room.handle.update(cx, |_, window, cx| room.shell.update(cx, |shell, cx| shell.show_card_for_test(key, window, cx))).expect("the window is open");
}

/// The card that the rail shows now.
fn card_of_rail(cx: &mut TestAppContext, room: &Room) -> Option<rail::Card> {
    room.shell.read_with(cx, |shell, cx| shell.rail.state.read(cx).card.clone())
}

/// The first choice of the open card of the agent in `pane` is pressed, as its key or its row says it to the shell.
fn press_on_card(cx: &mut TestAppContext, room: &Room, pane: u32) {
    let key = far(pane);
    room.handle.update(cx, |_, window, cx| room.shell.update(cx, |shell, cx| shell.rail_answer_for_test(key, 0, window, cx))).expect("the window is open");
}

/// The agents go on to what `asks` says, and the computer is heard from as a poll would bring it, with no poll due before the test is over: the queue has the new words under the names of the asks it had.
fn moves_on(cx: &mut TestAppContext, room: &Room, asks: &[(u32, &str)]) {
    room.shell.update(cx, |shell, _| {
        let now = Instant::now();
        let watch = shell.far.watches.iter_mut().find(|watch| watch.name == "box").expect("the computer is watched");
        let _ = watch.answered(Ok(rows(asks)), now);
        watch.due = Some(now + Duration::from_secs(3600));
        offers(shell, asks);
    });
    refresh(cx, room);
}

/// The hold of an answer of the rail is over, and what is due after it is done.
fn hold_is_over(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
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

#[gpui_kit::test]
fn a_refusal_that_comes_after_a_second_question_replaced_the_first_leaves_one_ask_a_true_count_and_one_answer_for_the_next_press(cx: &mut TestAppContext) {
    let room = room(cx, "far-board-refused-late");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.screen(8, "Run cargo test?", &["Yes", "No"]);
    begin(cx, &room, &[(7, LS), (8, CARGO)]);
    let first = ask_of(cx, &room, 7).expect("the agent in pane 7 asks");
    assert_eq!(dock_counts(cx, &room), (2, 2), "both agents ask, and the Dock icon was told so");

    // The press of the Board is held up on the way, and the agent goes on to a second question that offers the very same things; the shell hears of it before the news of the press.
    room.peer.mode("moves_on");
    room.peer.later(7, "Run rm -rf build?", &["Yes", "No"], 3);
    press(cx, &room, 7, true);
    refresh(cx, &room);
    assert_eq!(dock_counts(cx, &room), (1, 1), "an ask that is answered is no call on the person while its answer is on its way");
    hears(cx, &room, &[(7, BUILD), (8, CARGO)]);
    assert_eq!(title_of(cx, &room, 7), None, "the second question is not listed while the answer to the first is on its way");
    assert_eq!(dock_counts(cx, &room), (1, 1));

    // The computer refuses the press, late: the first question is not asked any more, and the ask that comes back is the one that is asked now, once.
    cx.run_until_parked();
    assert_eq!(room.peer.asked(), ["answer --label Yes --said 0 7 1"], "one command, held to what the agent had said when the press was made");
    assert_eq!(room.peer.presses(), Vec::<String>::new(), "and it was not pressed on the second question");
    assert_eq!(kept_for(cx, &room, 7), None, "a press of the Board is not kept to be sent again");
    assert_eq!(title_of(cx, &room, 7).as_deref(), Some(BUILD), "the pane asks what it asks now");
    assert_eq!(room.shell.read_with(cx, |shell, _| shell.asks.count()), 2, "one ask for each pane: the first question has no card beside the second");
    assert!(!on_its_way(cx, &room, 7));
    assert_eq!(dock_counts(cx, &room), (2, 2), "the number on the Dock icon follows the queue back");

    // A notification of the first question, pressed late, asks nothing of the window: no button of a banner answers an ask of a computer that is not open.
    let name = format!("cursio:{}", first.as_str());
    let answers = room.shell.read_with(cx, |shell, _| shell.notifier.respond(&name, Some(crate::notify::Action::Allow.id())).is_some());
    assert!(!answers, "a press on the old banner's button is not an answer to anything");

    // The person looks at the card, and it shows the question that is asked now. They press its first choice, as with the key `1`: one command, one press, on that question.
    show_card(cx, &room, 7);
    let shown = card_of_rail(cx, &room).and_then(|card| card.agent.message);
    assert_eq!(shown.as_deref(), Some(BUILD), "the card is of the second question");
    press_on_card(cx, &room, 7);
    cx.run_until_parked();
    assert_eq!(room.peer.calls(), 2, "the refused press was not sent again; this is the one that was pressed now");
    assert_eq!(room.peer.presses(), ["7|Yes|1|Run rm -rf build?"], "pressed once, on the question that was there when it was pressed");
    assert!(!on_its_way(cx, &room, 7), "it got there");
    assert_eq!(dock_counts(cx, &room), (1, 1), "the answered ask is out of the count, and the other agent still asks");

    // The computer is heard from again: nothing is sent of itself, and the other agent was never answered.
    hears(cx, &room, &[(7, BUILD), (8, CARGO)]);
    cx.run_until_parked();
    assert_eq!((room.peer.calls(), room.peer.presses().len()), (2, 1), "one press for the two presses of the person: the first was refused");
    assert!(title_of(cx, &room, 8).is_some());
}

#[gpui_kit::test]
fn a_press_of_the_board_goes_with_how_often_the_agent_had_spoken_when_its_computer_was_last_asked(cx: &mut TestAppContext) {
    let room = room(cx, "far-board-counted");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.screen(8, "Run cargo test?", &["Yes", "No"]);
    begin(cx, &room, &[(7, LS), (8, CARGO)]);

    // The computer said that the agent in pane 7 had spoken 41 times and the one in pane 8 five times. There, the first has not spoken since, and the second has: its question may be another.
    room.shell.update(cx, |shell, _| {
        let watch = shell.far.watches.iter_mut().find(|watch| watch.name == "box").expect("the computer is watched");
        for row in &mut watch.rows {
            row.said = Some(if row.pane == 7 { 41 } else { 5 });
        }
    });
    room.peer.said(7, 41);
    room.peer.said(8, 6);

    press(cx, &room, 7, true);
    cx.run_until_parked();
    assert_eq!(room.peer.asked(), ["answer --label Yes --said 41 7 1"], "the press goes with the count that the card was drawn from, not with nothing");
    assert_eq!(room.peer.presses(), ["7|Yes|1|Run ls?"], "and it is pressed, for the agent has said nothing since");

    press(cx, &room, 8, true);
    cx.run_until_parked();
    assert_eq!(room.peer.asked().len(), 2);
    assert_eq!(room.peer.presses().len(), 1, "an agent that has spoken since the card was drawn is not pressed for");
    assert_eq!(kept_for(cx, &room, 8), None, "and nothing is kept to be sent again");
    assert_eq!(title_of(cx, &room, 8).as_deref(), Some(CARGO), "what it asks is asked still");
}

#[gpui_kit::test]
fn a_press_of_the_rail_that_is_held_while_the_agent_goes_on_to_a_second_question_is_not_sent_to_it(cx: &mut TestAppContext) {
    let room = room_held(cx, "far-rail-held", 2.0);
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    begin(cx, &room, &[(7, LS)]);
    let first = ask_of(cx, &room, 7).expect("the agent in pane 7 asks");

    // The first choice is pressed on the card and held for its two seconds: nothing is sent yet.
    press(cx, &room, 7, false);
    assert_eq!(room.peer.calls(), 0, "an answer that is held has not gone");

    // Within the hold the agent goes on to a question that offers the very same things. The queue has it under the name of the ask that the press was for.
    room.peer.screen(7, "Run rm -rf build?", &["Yes", "No"]);
    moves_on(cx, &room, &[(7, BUILD)]);
    assert_eq!(ask_of(cx, &room, 7), Some(first), "it is the same ask, named as it was");
    assert_eq!(title_of(cx, &room, 7).as_deref(), Some(BUILD), "and it says what the agent asks now");

    // The hold is over: the press was for the question before, and nothing goes to this one, nor is anything kept to go later.
    hold_is_over(cx);
    assert_eq!((room.peer.calls(), room.peer.presses()), (0, Vec::<String>::new()), "no connection was made for a press that was for another question");
    assert_eq!(kept_for(cx, &room, 7), None);
    assert!(!on_its_way(cx, &room, 7), "the question that is asked now was not taken");
    assert_eq!(title_of(cx, &room, 7).as_deref(), Some(BUILD), "it is still asked");
    let says = room.shell.read_with(cx, |shell, _| {
        shell.rail_pending.as_ref().is_some_and(|held| matches!(&held.stage, rail::Stage::Failed(why) if why == "it asks something else now"))
    });
    assert!(says, "the card says that it asks something else now");

    // The person presses again, on the question that the card shows now: one command, one press, on that question.
    press(cx, &room, 7, false);
    hold_is_over(cx);
    assert_eq!(room.peer.calls(), 1);
    assert_eq!(room.peer.presses(), ["7|Yes|1|Run rm -rf build?"], "pressed once, on the question that was there when it was pressed");
    assert!(!on_its_way(cx, &room, 7), "it got there");

    // The computer is heard from again: nothing is sent of itself.
    moves_on(cx, &room, &[(7, BUILD)]);
    hold_is_over(cx);
    assert_eq!((room.peer.calls(), room.peer.presses().len()), (1, 1), "one press for the two presses of the person: the first was not sent");
}
