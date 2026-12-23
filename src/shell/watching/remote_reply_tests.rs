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
    rows_said(asks, None)
}

/// The same, with how many times each of the agents had spoken when the computer was asked (`farwatch::Row::said`): none for a Cursio there from before it was told. Such a computer does not say that it carries
/// input out once for an intent (`farwatch::Row::once`), as one of before this did not.
fn rows_said(asks: &[(u32, &str)], spoke: Option<u64>) -> Vec<farwatch::Row> {
    rows_with(asks, spoke, false)
}

/// The same, for a computer that says whether it carries input out once for an intent (`farwatch::Row::once`): a Cursio of this build says it.
fn rows_with(asks: &[(u32, &str)], spoke: Option<u64>, once: bool) -> Vec<farwatch::Row> {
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
            said: spoke,
            once,
        })
        .collect()
}

/// What the cards of those agents offer, as the shell has read it there: `Yes` and `No`, whatever is asked. They are read at how often the computer had last said that the agent had spoken.
fn offers(shell: &mut Shell, asks: &[(u32, &str)]) {
    for (pane, said) in asks {
        let menu = farwatch::menu_of(&format!("{said}\n1. Yes\n2. No\n"));
        let count = shell
            .far
            .watches
            .iter()
            .find(|watch| watch.name == "box")
            .and_then(|watch| watch.rows.iter().find(|row| row.pane == *pane))
            .and_then(|row| row.said);
        shell.far.menus.insert(far(*pane), FarMenu { said: said.to_string(), count, menu });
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

/// The same as `moves_on`, with how many times the agents had spoken by then (`farwatch::Row::said`). The offers of the cards stay as they were read: a poll does not read them again.
fn moves_on_said(cx: &mut TestAppContext, room: &Room, asks: &[(u32, &str)], spoke: u64) {
    room.shell.update(cx, |shell, _| {
        let now = Instant::now();
        let watch = shell.far.watches.iter_mut().find(|watch| watch.name == "box").expect("the computer is watched");
        let _ = watch.answered(Ok(rows_said(asks, Some(spoke))), now);
        watch.due = Some(now + Duration::from_secs(3600));
    });
    refresh(cx, room);
}

/// The computer is heard from again, as `hears` does it, with how many times the agents had spoken by then. The offers of the cards stay as they were read.
fn hears_said(cx: &mut TestAppContext, room: &Room, asks: &[(u32, &str)], spoke: u64) {
    hears_status(cx, room, asks, spoke, false);
}

// A poll updates the count and capabilities without changing a free-text question into a choice.
fn hears_status(cx: &mut TestAppContext, room: &Room, asks: &[(u32, &str)], spoke: u64, once: bool) {
    room.handle
        .update(cx, |_, window, cx| {
            room.shell.update(cx, |shell, cx| {
                shell.heard("box", Ok(rows_with(asks, Some(spoke), once)), window, cx);
            })
        })
        .expect("the window is open");
}

/// The computer is heard from again as `hears` does it (the offers of the cards are read at the count that it had said), with how many times the agents had spoken by then, and says that it carries input out once
/// for an intent: a Cursio of this build.
fn hears_once(cx: &mut TestAppContext, room: &Room, asks: &[(u32, &str)], spoke: u64) {
    room.handle
        .update(cx, |_, window, cx| {
            room.shell.update(cx, |shell, cx| {
                offers(shell, asks);
                shell.heard("box", Ok(rows_with(asks, Some(spoke), true)), window, cx);
            })
        })
        .expect("the window is open");
}

/// The computer says that the agent in `pane` has spoken `times` times, as `said_so_far` does it, and that it carries input out once for an intent (`farwatch::Row::once`): what a press or a reply for this
/// agent goes with an intent for.
fn says_once(cx: &mut TestAppContext, room: &Room, pane: u32, times: u64) {
    said_so_far(cx, room, pane, times);
    room.shell.update(cx, |shell, _| {
        let watch = shell.far.watches.iter_mut().find(|watch| watch.name == "box").expect("the computer is watched");
        for row in watch.rows.iter_mut().filter(|row| row.pane == pane) {
            row.once = true;
        }
    });
}

/// The computer says that the agent in `pane` has spoken `times` times, and the offers of its card are read at that count (`FarMenu::count`): what the person presses on is what was asked
/// when the agent had said so much.
fn said_so_far(cx: &mut TestAppContext, room: &Room, pane: u32, times: u64) {
    room.shell.update(cx, |shell, _| {
        let watch = shell.far.watches.iter_mut().find(|watch| watch.name == "box").expect("the computer is watched");
        for row in watch.rows.iter_mut().filter(|row| row.pane == pane) {
            row.said = Some(times);
        }
        if let Some(read) = shell.far.menus.get_mut(&far(pane)) {
            read.count = Some(times);
        }
    });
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
    // Mended to the NEW fact: a press of the rail whose word back was lost is kept only where it was sent with an intent (before, every one was), and a computer is sent one when it says the count and that it
    // carries input out once. The agent in pane 8 is of such a computer, and says that it has spoken 5 times.
    says_once(cx, &room, 8, 5);
    room.peer.said(8, 5);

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
    hears_once(cx, &room, &[(7, LS), (8, CARGO)], 5);
    cx.run_until_parked();
    hears_once(cx, &room, &[(7, LS), (8, CARGO)], 5);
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

#[gpui_kit::test]
fn a_press_of_the_rail_held_while_the_agent_asks_the_same_words_again_is_not_sent_to_the_new_question(cx: &mut TestAppContext) {
    let room = room_held(cx, "far-rail-same-words", 2.0);
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.said(7, 41);
    begin(cx, &room, &[(7, LS)]);
    said_so_far(cx, &room, 7, 41);
    let first = ask_of(cx, &room, 7).expect("the agent in pane 7 asks");

    // The first choice is pressed on the card, whose offers were read when the agent had spoken 41 times, and it is held for its two seconds: nothing is sent yet.
    press(cx, &room, 7, false);
    assert_eq!(room.peer.calls(), 0, "an answer that is held has not gone");

    // Within the hold the agent goes on to a question in the very same words with the very same offers (a permission for one command is worded as the permission for the next), and a poll
    // brings it. The queue has it under the name of the ask that the press was for, and its words are the words that the press was picked for: what the agent has said since is what tells it.
    room.peer.said(7, 42);
    moves_on_said(cx, &room, &[(7, LS)], 42);
    assert_eq!(ask_of(cx, &room, 7), Some(first), "it is the same ask, named as it was");
    assert_eq!(title_of(cx, &room, 7).as_deref(), Some(LS), "in the same words");

    // The hold is over: the press was for the question before, and nothing goes to this one, nor is anything kept to go later.
    hold_is_over(cx);
    assert_eq!((room.peer.calls(), room.peer.presses()), (0, Vec::<String>::new()), "no connection was made for a press that was for another question");
    assert_eq!(kept_for(cx, &room, 7), None);
    assert!(!on_its_way(cx, &room, 7), "the question that is asked now was not taken");
    assert_eq!(title_of(cx, &room, 7).as_deref(), Some(LS), "it is still asked");
    let says = room.shell.read_with(cx, |shell, _| shell.rail_pending.as_ref().is_some_and(|held| matches!(&held.stage, rail::Stage::Failed(_))));
    assert!(says, "the card says that the press did not go");

    // The card reads what is asked again (the last test below has the open card do it) and the person presses once more on it: one command, held to the count that it was read at, and one press.
    said_so_far(cx, &room, 7, 42);
    press(cx, &room, 7, false);
    hold_is_over(cx);
    assert_eq!(room.peer.asked(), ["answer --label Yes --said 42 7 1"], "the press goes with how many times the agent had spoken when its offers were read");
    assert_eq!(room.peer.presses(), ["7|Yes|1|Run ls?"], "pressed once, on the question that was there when it was pressed");
    assert!(!on_its_way(cx, &room, 7), "it got there");
}

#[gpui_kit::test]
fn a_press_of_the_rail_goes_with_how_often_the_agent_had_spoken_when_its_offers_were_read(cx: &mut TestAppContext) {
    let room = room(cx, "far-rail-counted");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.screen(8, "Run cargo test?", &["Yes", "No"]);
    begin(cx, &room, &[(7, LS), (8, CARGO)]);

    // The offers of the two cards were read when the agent in pane 7 had spoken 41 times and the one in pane 8 five times. There, the first has not spoken since, and the second has, and asks
    // again in the very same words: no poll has said so yet.
    said_so_far(cx, &room, 7, 41);
    said_so_far(cx, &room, 8, 5);
    room.peer.said(7, 41);
    room.peer.said(8, 6);

    press(cx, &room, 7, false);
    cx.run_until_parked();
    assert_eq!(room.peer.asked(), ["answer --label Yes --said 41 7 1"], "a press of the rail goes with the count that its card was read at, as a press of the Board does");
    assert_eq!(room.peer.presses(), ["7|Yes|1|Run ls?"], "and it is pressed, for the agent has said nothing since");

    press(cx, &room, 8, false);
    cx.run_until_parked();
    assert_eq!(room.peer.asked().len(), 2, "the second press went over as well, with its count");
    assert_eq!(room.peer.presses().len(), 1, "an agent that has spoken since its offers were read is not pressed for, however its question is worded");
    assert_eq!(kept_for(cx, &room, 8), None, "and nothing is kept to be sent again");
    assert_eq!(title_of(cx, &room, 8).as_deref(), Some(CARGO), "what it asks is asked still");
    assert!(!on_its_way(cx, &room, 8));
    let says = room.shell.read_with(cx, |shell, _| shell.rail_pending.as_ref().is_some_and(|held| matches!(&held.stage, rail::Stage::Failed(_))));
    assert!(says, "the card says that the press did not go");
}

#[gpui_kit::test]
fn a_press_of_the_rail_for_a_computer_that_does_not_say_how_often_the_agent_spoke_goes_with_the_label_alone(cx: &mut TestAppContext) {
    let room = room(cx, "far-rail-old");
    // A Cursio there from before the count was told: its poll has none, and it refuses the word `--said`.
    room.peer.is_old();
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    begin(cx, &room, &[(7, LS)]);

    press(cx, &room, 7, false);
    cx.run_until_parked();
    assert_eq!(room.peer.asked(), ["answer --label Yes 7 1"], "no count was told, so none is sent");
    assert_eq!(room.peer.presses(), ["7|Yes|1|Run ls?"], "and the press is made, held to the label as it was");
    assert!(!on_its_way(cx, &room, 7));
}

#[gpui_kit::test]
fn an_answer_kept_for_a_computer_that_did_not_answer_is_let_go_of_when_the_agent_has_spoken_since(cx: &mut TestAppContext) {
    let room = room(cx, "far-rail-kept-moved");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.said(7, 41);
    begin(cx, &room, &[(7, LS)]);
    // Mended to the NEW fact: only a press that was sent with an intent is kept, and a computer is sent one when it says the count and that it carries input out once.
    says_once(cx, &room, 7, 41);

    // The press of the rail's card is lost on the way and kept, to go when the computer is back.
    room.peer.mode("drop");
    press(cx, &room, 7, false);
    cx.run_until_parked();
    assert_eq!((room.peer.calls(), room.peer.presses()), (1, Vec::<String>::new()));
    assert_eq!(kept_for(cx, &room, 7).as_deref(), Some("Yes"), "the answer is kept, and the card says that it will be sent again");

    // The computer is back. Meanwhile the agent was answered at its own keyboard and went on to ask the very same words again, and the poll says that it has spoken since.
    room.peer.mode("ok");
    room.peer.said(7, 42);
    hears_once(cx, &room, &[(7, LS)], 42);
    cx.run_until_parked();
    assert_eq!((room.peer.calls(), room.peer.presses()), (1, Vec::<String>::new()), "nothing was sent of itself: the answer was for what the agent asked before");
    assert_eq!(kept_for(cx, &room, 7), None, "and it is not kept to be sent later");
    assert!(title_of(cx, &room, 7).is_some() && !on_its_way(cx, &room, 7), "the question is asked as it was, for the person to answer on what the card shows");

    // Heard again, nothing goes either.
    hears_once(cx, &room, &[(7, LS)], 42);
    cx.run_until_parked();
    assert_eq!((room.peer.calls(), room.peer.presses()), (1, Vec::<String>::new()));
}

#[gpui_kit::test]
fn an_answer_kept_for_a_computer_that_did_not_answer_goes_with_its_count_when_the_agent_has_said_nothing_since(cx: &mut TestAppContext) {
    let room = room(cx, "far-rail-kept-same");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.said(7, 41);
    begin(cx, &room, &[(7, LS)]);
    // Mended to the NEW fact: only a press that was sent with an intent is kept, and a computer is sent one when it says the count and that it carries input out once.
    says_once(cx, &room, 7, 41);

    room.peer.mode("drop");
    press(cx, &room, 7, false);
    cx.run_until_parked();
    assert_eq!(kept_for(cx, &room, 7).as_deref(), Some("Yes"), "the answer is kept for the ask");

    // The computer is back and the agent has said nothing since: the answer goes, once, with the count that it was picked at and the intent that it had.
    room.peer.mode("ok");
    hears_once(cx, &room, &[(7, LS)], 41);
    cx.run_until_parked();
    hears_once(cx, &room, &[(7, LS)], 41);
    cx.run_until_parked();
    assert_eq!(room.peer.asked(), ["answer --label Yes --said 41 --intent 1 7 1"], "one command, which carried the count that the answer was picked at and its intent");
    assert_eq!(room.peer.presses(), ["7|Yes|1|Run ls?"], "and one press");
    assert_eq!(kept_for(cx, &room, 7), None);
    assert!(!on_its_way(cx, &room, 7), "what went again ended as the answer of its own ask");
}

#[gpui_kit::test]
fn the_offers_of_a_card_are_read_again_when_the_agent_asks_the_same_words_again_and_a_press_is_held_to_what_they_were_read_at(cx: &mut TestAppContext) {
    let room = room(cx, "far-rail-read-again");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.said(7, 41);
    begin(cx, &room, &[(7, LS)]);
    said_so_far(cx, &room, 7, 41);

    // The card is open, and what it shows was read when the agent had spoken 41 times: nothing is read again while that is so.
    show_card(cx, &room, 7);
    cx.run_until_parked();
    assert_eq!(room.peer.asked(), Vec::<String>::new(), "the card has its offers, and reads nothing");
    assert!(card_of_rail(cx, &room).is_some_and(|card| card.menu.is_some()), "and shows them");

    // The agent goes on to a question in the very same words and a poll says so. What the card shows was read for the question before: it shows none of it meanwhile, and reads what is asked now.
    room.peer.said(7, 42);
    moves_on_said(cx, &room, &[(7, LS)], 42);
    assert!(card_of_rail(cx, &room).is_some_and(|card| card.menu.is_none()), "the offers that were read for the question before are not shown for this one");
    cx.run_until_parked();
    assert_eq!(room.peer.asked(), ["answer 7"], "the computer was asked what the pane asks, once");
    assert!(card_of_rail(cx, &room).is_some_and(|card| card.menu.is_some()), "and the card shows what it said");

    // A press on it goes with the count that it was read at: one command, and one press.
    press_on_card(cx, &room, 7);
    cx.run_until_parked();
    assert_eq!(room.peer.asked(), ["answer 7", "answer --label Yes --said 42 7 1"]);
    assert_eq!(room.peer.presses(), ["7|Yes|1|Run ls?"]);
}

#[gpui_kit::test]
fn the_card_of_an_agent_of_a_computer_that_is_not_open_has_how_often_it_had_spoken_when_its_computer_was_last_asked(cx: &mut TestAppContext) {
    let room = room(cx, "far-card-count");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    begin(cx, &room, &[(7, LS)]);
    said_so_far(cx, &room, 7, 41);
    let first = ask_of(cx, &room, 7).expect("the agent in pane 7 asks");

    // What the card says of the agent is how often it had spoken when its computer was last asked: it is what words that are begun on the card are held to.
    show_card(cx, &room, 7);
    assert_eq!(card_of_rail(cx, &room).map(|card| card.stack.said), Some(Some(41)));

    // The agent was answered at its keyboard and asks the very same words before its computer is looked at again. The queue has it under the name that it had, and the card has the count that its computer
    // says now, so that words that were begun on it for the question before are told from this one (`rail_ui::Asked`).
    moves_on_said(cx, &room, &[(7, LS)], 42);
    assert_eq!(ask_of(cx, &room, 7), Some(first), "it is the same ask, named as it was");
    assert_eq!(card_of_rail(cx, &room).map(|card| card.stack.said), Some(Some(42)));
}

#[gpui_kit::test]
fn the_card_of_an_agent_of_a_computer_that_does_not_say_how_often_it_spoke_has_no_count_to_hold_words_to(cx: &mut TestAppContext) {
    let room = room(cx, "far-card-old");
    // A Cursio there from before the count was told: its poll has none.
    room.peer.is_old();
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    begin(cx, &room, &[(7, LS)]);
    show_card(cx, &room, 7);
    assert_eq!(card_of_rail(cx, &room).map(|card| card.stack.said), Some(None), "no count was told, so the card has none, and words on it are held as they always were");
}

// ---- words typed on the card of an agent that asks in words (`Shell::reply_far`) --------------------------------------------------------------------------------------------------------------------

const NAME: &str = "Question: Which name should I use?";

/// As `begin`, for agents that ask in words: the computer said that each of them had spoken `spoke` times, and what their cards read there is a question with no choices (where `read` says that
/// they were read at all), so that words typed on the card are the answer to it (`Typed::Answer`).
fn begin_words(cx: &mut TestAppContext, room: &Room, asks: &[(u32, &str)], spoke: u64, read: bool) {
    room.shell.update(cx, |shell, _| {
        let now = Instant::now();
        let mut watch = Watch::new("box", now);
        let _ = watch.answered(Ok(rows_said(asks, Some(spoke))), now);
        watch.due = Some(now + Duration::from_secs(3600));
        shell.far.watches.push(watch);
        if read {
            for (pane, said) in asks {
                shell.far.menus.insert(far(*pane), FarMenu { said: said.to_string(), count: Some(spoke), menu: None });
            }
        }
    });
    room.handle.update(cx, |_, window, cx| room.shell.update(cx, |shell, cx| shell.sync_asks(window, cx))).expect("the window is open");
}

/// The words are typed on the card of the agent in `pane` and sent, as the card's field says them to the shell.
fn reply(cx: &mut TestAppContext, room: &Room, pane: u32, words: &str) {
    let key = far(pane);
    room.handle.update(cx, |_, window, cx| room.shell.update(cx, |shell, cx| shell.rail_reply_for_test(key, words, window, cx))).expect("the window is open");
}

/// What the computer was asked to type, one line for each `send` that reached it (what it was asked to read of the cards is not in it).
fn sends(room: &Room) -> Vec<String> {
    room.peer.asked().into_iter().filter(|line| line.starts_with("send")).collect()
}

/// The words that the person has back as the reply of the agent in `pane`, after they were not sent (`words_back`): none where no card is open and the agent is not on the rail.
fn words_kept_for(cx: &mut TestAppContext, room: &Room, pane: u32) -> Option<String> {
    let key = far(pane);
    let agent = room.shell.read_with(cx, |shell, cx| shell.rail.state.read(cx).agents.iter().find(|agent| agent.key == key).cloned())?;
    crate::rail_ui::replies::kept_for(&agent).map(|reply| reply.text().to_string())
}

#[gpui_kit::test]
fn words_that_answer_a_question_are_not_typed_when_the_agent_has_gone_on_while_they_were_on_the_way(cx: &mut TestAppContext) {
    let room = room(cx, "far-words-held-up");
    room.peer.said(7, 41);
    begin_words(cx, &room, &[(7, NAME)], 41, true);

    // The connection holds the command on the way. Meanwhile the question is answered at the keyboard there and the agent asks it again in the very same words: it has said more since.
    room.peer.mode("moves_on");
    room.peer.later(7, NAME, &[], 42);
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!(
        sends(&room),
        ["send --force --said 41 -- 7 use the second"],
        "the words went as the answer to the question that was read, held to how often the agent had spoken then, and forced only with that"
    );
    assert_eq!(room.peer.typed(), Vec::<String>::new(), "and they were not typed on the question that is asked when they arrived");
    assert!(words_kept_for(cx, &room, 7).is_some_and(|words| words.contains("use the second")), "the person has them back, to send when they have seen what is asked now");
    assert_eq!(kept_for(cx, &room, 7), None, "and no answer is kept to be sent when the computer is back");
    let says = room.shell.read_with(cx, |shell, _| {
        shell.rail_pending.as_ref().is_some_and(|held| matches!(&held.stage, rail::Stage::Failed(why) if why == "it asks something else now"))
    });
    assert!(says, "the card says that it asks something else now");
}

#[gpui_kit::test]
fn words_that_were_sent_and_of_which_no_word_came_back_are_not_typed_again_once_the_agent_has_gone_on(cx: &mut TestAppContext) {
    let room = room(cx, "far-words-lost-word");
    room.peer.said(7, 41);
    begin_words(cx, &room, &[(7, NAME)], 41, true);

    // The command is run there, and the connection falls before the word of it comes back.
    room.peer.mode("lose_reply");
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!((sends(&room).len(), room.peer.typed()), (1, vec!["7|use the second".to_string()]), "typed once, over the connection that fell");
    assert!(words_kept_for(cx, &room, 7).is_some_and(|words| words.contains("use the second")), "the person has the words back, for no word came back to say that they got there");
    assert_eq!(kept_for(cx, &room, 7), None, "and nothing is kept to be sent when the computer is back");

    // The words were taken: the agent goes on, asks again in the very same words, and the computer is heard from again.
    room.peer.mode("ok");
    room.peer.said(7, 42);
    hears_said(cx, &room, &[(7, NAME)], 42);
    cx.run_until_parked();
    assert_eq!(sends(&room).len(), 1, "nothing is sent of itself when the computer is back");

    // The person sends the words again, as the card offered them: they are for the question that they were sent to, and are not typed in answer to this one, nor sent a second time.
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!((sends(&room).len(), room.peer.typed().len()), (1, 1), "no second command was made, and nothing was typed a second time");

    // They are sent again once the person has seen what is asked now (the card is read at what the agent has said by then): that is an answer to this question, held to it.
    said_so_far(cx, &room, 7, 42);
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!(sends(&room).last().map(String::as_str), Some("send --force --said 42 -- 7 use the second"));
    assert_eq!(room.peer.typed().len(), 2, "typed for the question that is asked now");
}

#[gpui_kit::test]
fn words_that_never_got_there_are_typed_once_when_they_are_sent_again_while_the_agent_still_asks(cx: &mut TestAppContext) {
    let room = room(cx, "far-words-dropped");
    room.peer.said(7, 41);
    begin_words(cx, &room, &[(7, NAME)], 41, true);

    // The connection falls before the command is there: nothing was typed, and the words are the person's again.
    room.peer.mode("drop");
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!((room.peer.calls(), sends(&room).len(), room.peer.typed()), (1, 0, Vec::<String>::new()), "the door fell before the command was there");

    // The computer is back, and the agent has said nothing since: the same words, sent again, are typed, once, held to the count that the first were sent at.
    room.peer.mode("ok");
    hears_said(cx, &room, &[(7, NAME)], 41);
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!(room.peer.typed(), ["7|use the second"], "typed once, for the question that is still asked");
    assert_eq!(sends(&room).last().map(String::as_str), Some("send --force --said 41 -- 7 use the second"));

    // Heard again: nothing goes of itself.
    hears_said(cx, &room, &[(7, NAME)], 41);
    cx.run_until_parked();
    assert_eq!(room.peer.typed().len(), 1);
}

#[gpui_kit::test]
fn words_for_a_card_that_was_read_before_the_poll_moved_are_not_sent_at_all(cx: &mut TestAppContext) {
    let room = room(cx, "far-words-moved");
    room.peer.said(7, 42);
    begin_words(cx, &room, &[(7, NAME)], 41, true);

    // The card was read when the agent had spoken 41 times; a poll says 42, in the very same words: what was written for the question before is not sent to this one, and the computer is not asked.
    moves_on_said(cx, &room, &[(7, NAME)], 42);
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!((sends(&room), room.peer.typed()), (Vec::<String>::new(), Vec::<String>::new()), "no command to type was made, and nothing was typed");
    assert!(words_kept_for(cx, &room, 7).is_some_and(|words| words.contains("use the second")), "the person has the words back");
}

#[gpui_kit::test]
fn a_reply_bound_to_a_count_stays_on_the_card_when_the_next_poll_has_no_count(cx: &mut TestAppContext) {
    let room = room(cx, "far-words-count-lost");
    room.peer.said(7, 41);
    begin_words(cx, &room, &[(7, NAME)], 41, true);
    // The card is still open, but the computer answering under that name no longer identifies the question.
    room.shell.update(cx, |shell, _| {
        let watch = shell.far.watches.iter_mut().find(|watch| watch.name == "box").expect("the computer is watched");
        watch.rows.iter_mut().find(|row| row.pane == 7).expect("the same pane").said = None;
    });
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert!(sends(&room).is_empty());
    assert!(room.peer.typed().is_empty());
    assert!(words_kept_for(cx, &room, 7).is_some_and(|words| words.contains("use the second")));
}

#[gpui_kit::test]
fn words_for_a_computer_that_does_not_say_how_often_the_agent_spoke_go_plain_and_are_never_forced(cx: &mut TestAppContext) {
    let room = room(cx, "far-words-unbound");
    room.peer.screen(7, NAME, &[]);
    // A Cursio there from before the count was told: its poll has none, and what the card read has none.
    room.shell.update(cx, |shell, _| {
        let now = Instant::now();
        let mut watch = Watch::new("box", now);
        let _ = watch.answered(Ok(rows(&[(7, NAME)])), now);
        watch.due = Some(now + Duration::from_secs(3600));
        shell.far.watches.push(watch);
    });
    room.handle.update(cx, |_, window, cx| room.shell.update(cx, |shell, cx| shell.sync_asks(window, cx))).expect("the window is open");

    // The words answer what is asked, and nothing says which question that is: they are not forced past the refusal that comes where the agent waits for its person, so nothing is typed.
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!(sends(&room), ["send -- 7 use the second"], "no count, no force");
    assert_eq!(room.peer.typed(), Vec::<String>::new(), "and the far side refused it, where the agent waits");
    assert!(words_kept_for(cx, &room, 7).is_some_and(|words| words.contains("use the second")), "the person has the words back");
}

// ---- a press or a reply that goes with an intent (`cursio answer --intent`, `cursio send --intent`): sent again after a lost word back, and never made twice for one -------------------------------------------

#[gpui_kit::test]
fn a_press_of_the_rail_whose_word_back_was_lost_is_sent_again_with_the_intent_it_had_and_is_pressed_once(cx: &mut TestAppContext) {
    let room = room(cx, "far-once-press-lost");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.said(7, 41);
    begin(cx, &room, &[(7, LS)]);
    says_once(cx, &room, 7, 41);

    // The press is made there and the connection falls after it: no word comes back, so it is kept, to be sent when the computer answers.
    room.peer.mode("lose_reply");
    press(cx, &room, 7, false);
    cx.run_until_parked();
    assert_eq!(room.peer.presses(), ["7|Yes|1|Run ls?"], "it was pressed there");
    assert_eq!(room.peer.intents(), ["7|1|41"], "for the intent that it went with, at the count that it was picked at");
    assert_eq!(kept_for(cx, &room, 7).as_deref(), Some("Yes"), "and no word came back, so it is kept");

    // The computer answers again. The agent shows the same question still and has said nothing since: what was kept goes again with the intent that it had, and the computer does not press a second time.
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.mode("ok");
    hears_once(cx, &room, &[(7, LS)], 41);
    cx.run_until_parked();
    let command = "answer --label Yes --said 41 --intent 1 7 1";
    assert_eq!(room.peer.asked(), [command, command], "the same command with the same intent, the second time");
    assert_eq!(room.peer.presses().len(), 1, "and pressed once");
    assert_eq!(kept_for(cx, &room, 7), None);
    assert!(!on_its_way(cx, &room, 7), "what went again ended as the answer of its own ask");
}

#[gpui_kit::test]
fn the_intent_of_a_press_is_read_from_the_row_of_the_agent_that_is_pressed_for_and_each_press_has_one_of_its_own(cx: &mut TestAppContext) {
    let room = room(cx, "far-once-press-own");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.screen(8, "Run cargo test?", &["Yes", "No"]);
    room.peer.said(7, 41);
    room.peer.said(8, 41);
    begin(cx, &room, &[(7, LS), (8, CARGO)]);
    // The agent in pane 7 is of a Cursio that carries input out once; the one in pane 8 says its count and no more, as a build from before the intent did. What each press goes with is read from its own row.
    says_once(cx, &room, 7, 41);
    said_so_far(cx, &room, 8, 41);

    press(cx, &room, 7, false);
    cx.run_until_parked();
    press(cx, &room, 8, false);
    cx.run_until_parked();
    assert_eq!(
        room.peer.asked(),
        ["answer --label Yes --said 41 --intent 1 7 1", "answer --label Yes --said 41 8 1"],
        "the first press has an intent and the second none, though both are held to their count"
    );
    assert_eq!(room.peer.intents(), ["7|1|41"], "one press was made for an intent");
    assert_eq!(room.peer.presses().len(), 2, "and both were pressed");
}

#[gpui_kit::test]
fn a_press_of_the_rail_for_a_computer_that_does_not_carry_input_out_once_is_not_kept_when_no_word_came_back_and_is_never_sent_again_of_itself(cx: &mut TestAppContext) {
    let room = room(cx, "far-once-press-old");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.said(7, 41);
    begin(cx, &room, &[(7, LS)]);
    // A Cursio that says the count and not that it carries input out once, as one from before the intent did.
    said_so_far(cx, &room, 7, 41);

    // The press is made there and the connection falls after it: no word comes back, and nothing there could tell a second send of it from a new press.
    room.peer.mode("lose_reply");
    press(cx, &room, 7, false);
    cx.run_until_parked();
    assert_eq!(room.peer.asked(), ["answer --label Yes --said 41 7 1"], "it went held to the count and with no intent, which that computer would not know");
    assert_eq!(room.peer.presses().len(), 1, "and it was pressed there");
    assert_eq!(kept_for(cx, &room, 7), None, "it is not kept to be sent again");
    assert!(title_of(cx, &room, 7).is_some() && !on_its_way(cx, &room, 7), "the ask is asked as it was, for the person to answer on what the card shows");
    let line = room.shell.read_with(cx, |shell, _| shell.voice.describe());
    assert!(line.is_some_and(|words| words.contains("may have got there")), "the person is told what is known: no word came back, and it may have got there");
    assert!(room.shell.read_with(cx, |shell, _| shell.rail_pending.is_none()), "and the card has no note that says it was not sent");

    // The computer answers again, with the agent at the same count: nothing is sent of itself.
    room.peer.mode("ok");
    hears_said(cx, &room, &[(7, LS)], 41);
    cx.run_until_parked();
    hears_said(cx, &room, &[(7, LS)], 41);
    cx.run_until_parked();
    assert_eq!((room.peer.calls(), room.peer.asked().len(), room.peer.presses().len()), (1, 1, 1), "no second command was made, and nothing was pressed again");
}

#[gpui_kit::test]
fn a_press_that_was_kept_is_not_made_to_the_agent_of_another_server_that_asks_the_same_words_at_the_same_count(cx: &mut TestAppContext) {
    // Two servers number their panes from 1 and count what their agents say from 1 as well, so the same pane can have said as many things and ask in the same words: what tells them apart is the number
    // of the server in the count (`control::said_token`).
    let (first, second) = ((7_u64 << 32) | 41, (9_u64 << 32) | 41);
    let room = room(cx, "far-once-other-server");
    room.peer.screen(7, "Run ls?", &["Yes", "No"]);
    room.peer.said(7, first);
    begin(cx, &room, &[(7, LS)]);
    says_once(cx, &room, 7, first);

    room.peer.mode("drop");
    press(cx, &room, 7, false);
    cx.run_until_parked();
    assert_eq!(kept_for(cx, &room, 7).as_deref(), Some("Yes"), "the connection fell before the command was there, and the press is kept");

    // What answers when the computer is back is another server, with the same pane at the same serial and the same words.
    room.peer.mode("ok");
    room.peer.said(7, second);
    hears_once(cx, &room, &[(7, LS)], second);
    cx.run_until_parked();
    assert_eq!((room.peer.calls(), room.peer.presses(), room.peer.intents()), (1, Vec::<String>::new(), Vec::<String>::new()), "nothing was sent to it");
    assert_eq!(kept_for(cx, &room, 7), None, "and the press is not kept for it");
    assert!(title_of(cx, &room, 7).is_some() && !on_its_way(cx, &room, 7), "its question is asked as it was, for the person to answer on what the card shows");
}

#[gpui_kit::test]
fn a_lost_reply_is_not_replayed_to_a_replacement_server_and_the_refreshed_card_can_answer(cx: &mut TestAppContext) {
    let room = room(cx, "far-words-server-return");
    let (first, next) = ((7_u64 << 32) | 41, (9_u64 << 32) | 41);
    room.peer.said(7, first);
    begin_words(cx, &room, &[(7, NAME)], first, true);
    says_once(cx, &room, 7, first);
    room.peer.mode("lose_reply");
    reply(cx, &room, 7, "old reply");
    cx.run_until_parked();
    assert_eq!(room.peer.typed(), ["7|old reply"]);
    assert!(words_kept_for(cx, &room, 7).is_some_and(|text| text.contains("old reply")));

    // A poll really fails before the same computer name brings back a different server. The pane,
    // message and low half of the count are identical. Only the server part of the token changed.
    room.handle
        .update(cx, |_, window, cx| {
            room.shell.update(cx, |shell, cx| shell.heard("box", Err("Connection refused".into()), window, cx));
        })
        .expect("the window is open");
    room.peer.mode("ok");
    room.peer.screen(7, NAME, &[]);
    room.peer.said(7, next);
    hears_status(cx, &room, &[(7, NAME)], next, true);
    cx.run_until_parked();
    assert_eq!(sends(&room).len(), 1, "reconnecting must not send a reply");

    // Read through the card, without assigning the new token to the menu in the test.
    show_card(cx, &room, 7);
    cx.run_until_parked();
    assert_eq!(room.shell.read_with(cx, |shell, _| shell.far_menu_count(&far(7))), Some(next));
    reply(cx, &room, 7, "old reply");
    cx.run_until_parked();
    assert_eq!(sends(&room).len(), 1, "the uncertain reply still belongs to the first server");
    assert_eq!(room.peer.typed(), ["7|old reply"]);
    assert!(words_kept_for(cx, &room, 7).is_some_and(|text| text.contains("old reply")));

    reply(cx, &room, 7, "new reply");
    cx.run_until_parked();
    assert_eq!(room.peer.typed(), ["7|old reply", "7|new reply"]);
    assert_eq!(room.peer.intents(), [format!("7|1|{first}"), format!("7|2|{next}")]);
}

#[gpui_kit::test]
fn words_whose_word_back_was_lost_are_typed_once_when_they_are_sent_again_with_the_intent_they_had(cx: &mut TestAppContext) {
    let room = room(cx, "far-once-words-lost");
    room.peer.said(7, 41);
    begin_words(cx, &room, &[(7, NAME)], 41, true);
    says_once(cx, &room, 7, 41);

    // The command is run there, and the connection falls before the word of it comes back.
    room.peer.mode("lose_reply");
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!(sends(&room), ["send --force --said 41 --intent 1 -- 7 use the second"], "the words went held to the count, with an intent");
    assert_eq!(room.peer.typed(), ["7|use the second"], "and they were typed there, once");
    assert!(room.shell.read_with(cx, |shell, _| shell.rail_pending.as_ref().is_some_and(|held| matches!(&held.stage, rail::Stage::Unconfirmed(_)))),
        "the command ran even though its acknowledgment was lost");
    assert!(words_kept_for(cx, &room, 7).is_some_and(|words| words.contains("use the second")), "the person has them back, for no word came back to say that they got there");

    // The person sends them again, as the card offered them, while the agent still asks: the same command goes, with the same intent, and the computer does not type them a second time.
    room.peer.mode("ok");
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!(sends(&room).len(), 2, "the command was made again");
    assert_eq!(sends(&room)[1], sends(&room)[0], "with the same count and the same intent");
    assert_eq!(room.peer.typed().len(), 1, "and the words were typed once");
    assert_eq!(room.peer.intents(), ["7|1|41"]);
}

#[gpui_kit::test]
fn the_same_words_that_are_sent_again_after_the_first_got_there_are_another_reply_and_are_typed_again(cx: &mut TestAppContext) {
    let room = room(cx, "far-once-words-twice");
    room.peer.said(7, 41);
    begin_words(cx, &room, &[(7, NAME)], 41, true);
    says_once(cx, &room, 7, 41);

    // The first got there, and its word came back. The person means the same words a second time, for the same count: it is a reply of its own, with an intent of its own, and it is typed.
    reply(cx, &room, 7, "yes");
    cx.run_until_parked();
    reply(cx, &room, 7, "yes");
    cx.run_until_parked();
    assert_eq!(
        sends(&room),
        ["send --force --said 41 --intent 1 -- 7 yes", "send --force --said 41 --intent 2 -- 7 yes"],
        "two replies, two intents, the same words and the same count"
    );
    assert_eq!(room.peer.typed(), ["7|yes", "7|yes"], "both were typed");
    assert_eq!(room.peer.intents(), ["7|1|41", "7|2|41"]);
}

#[gpui_kit::test]
fn words_for_a_computer_that_does_not_carry_input_out_once_go_with_the_count_and_no_intent_and_are_never_sent_again_of_itself(cx: &mut TestAppContext) {
    let room = room(cx, "far-once-words-old");
    room.peer.said(7, 41);
    // The computer says the count, and not that it carries input out once.
    begin_words(cx, &room, &[(7, NAME)], 41, true);

    room.peer.mode("lose_reply");
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!(sends(&room), ["send --force --said 41 -- 7 use the second"], "held to the count, with no intent: that computer would not know the word");
    assert_eq!(room.peer.typed().len(), 1, "typed once, over the connection that fell");
    assert!(words_kept_for(cx, &room, 7).is_some_and(|words| words.contains("use the second")), "the person has the words back, and sends them again if they mean to");

    // The computer answers again: nothing is sent of itself, for nothing there can tell a second send of the words from a new reply.
    room.peer.mode("ok");
    hears_said(cx, &room, &[(7, NAME)], 41);
    cx.run_until_parked();
    assert_eq!((sends(&room).len(), room.peer.intents()), (1, Vec::<String>::new()));
}

#[gpui_kit::test]
fn words_with_an_intent_for_a_question_that_the_agent_has_gone_on_from_are_not_typed_and_a_reply_to_the_next_has_an_intent_of_its_own(cx: &mut TestAppContext) {
    let room = room(cx, "far-once-words-late");
    room.peer.said(7, 41);
    begin_words(cx, &room, &[(7, NAME)], 41, true);
    says_once(cx, &room, 7, 41);

    room.peer.mode("lose_reply");
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!(room.peer.typed().len(), 1, "typed once, over the connection that fell");

    // The words were taken: the agent goes on, asks again in the very same words, and the computer is heard from again.
    room.peer.mode("ok");
    room.peer.said(7, 42);
    hears_status(cx, &room, &[(7, NAME)], 42, true);
    cx.run_until_parked();
    assert_eq!(sends(&room).len(), 1, "nothing is sent of itself when the computer is back");

    // The person sends the words again as the card offered them: they were for the question before, and are not typed in answer to this one, nor sent a second time.
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!((sends(&room).len(), room.peer.typed().len()), (1, 1), "no second command was made, and nothing was typed a second time");

    // Once the person has seen what is asked now (the card is read at what the agent has said by then) the words are a reply to this question: an intent of its own, and typed.
    said_so_far(cx, &room, 7, 42);
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!(sends(&room).last().map(String::as_str), Some("send --force --said 42 --intent 2 -- 7 use the second"));
    assert_eq!(room.peer.typed().len(), 2, "typed for the question that is asked now");
    assert_eq!(room.peer.intents(), ["7|1|41", "7|2|42"]);
}

#[gpui_kit::test]
fn the_counts_of_a_computer_that_tells_them_bare_are_another_number_after_it_was_lost_and_reached_again_and_words_for_the_one_before_are_not_typed(cx: &mut TestAppContext) {
    let room = room(cx, "far-bare-reconnect");
    room.peer.said(7, 41);
    // A Cursio that tells the count bare, and does not say that it carries input out once.
    begin_words(cx, &room, &[(7, NAME)], 41, true);

    room.peer.mode("lose_reply");
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!(sends(&room), ["send --force --said 41 -- 7 use the second"], "the words went at the count as the computer said it");
    assert!(words_kept_for(cx, &room, 7).is_some(), "and the person has them back");

    // The computer cannot be reached for a poll, and then it can: a server that was started again, or another computer under the same name, has the same pane at the same count and asks in the same words.
    room.peer.mode("ok");
    room.shell.update(cx, |shell, _| {
        let now = Instant::now();
        let watch = shell.far.watches.iter_mut().find(|watch| watch.name == "box").expect("the computer is watched");
        let _ = watch.answered(Err("Connection refused".to_string()), now);
        let _ = watch.answered(Ok(rows_said(&[(7, NAME)], Some(41))), now);
        watch.due = Some(now + Duration::from_secs(3600));
    });
    let now = room.shell.read_with(cx, |shell, _| shell.far.watches.iter().find(|watch| watch.name == "box").and_then(|watch| watch.rows.first()).and_then(|row| row.said));
    assert!(now.is_some() && now != Some(41), "the count that the pane has now is not the one that the words were written for: {now:?}");

    // The words that were sent before are not typed to what answers now: the person has them back with the reason.
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!((sends(&room).len(), room.peer.typed().len()), (1, 1), "no command was made");
    assert!(words_kept_for(cx, &room, 7).is_some_and(|words| words.contains("use the second")), "the person has the words back");

    // The card reads what is asked now, at the count that the computer says: a reply written for it goes, and Cursio there is given the count as it said it, and not the number that was made of it here.
    room.shell.update(cx, |shell, _| {
        if let Some(read) = shell.far.menus.get_mut(&far(7)) {
            read.count = now;
        }
    });
    reply(cx, &room, 7, "use the second");
    cx.run_until_parked();
    assert_eq!(sends(&room).last().map(String::as_str), Some("send --force --said 41 -- 7 use the second"));
    assert_eq!(room.peer.typed().len(), 2);
}

#[gpui_kit::test]
fn what_a_computer_says_of_its_agents_is_read_from_its_own_rows_and_the_loss_of_one_computer_changes_the_counts_of_no_other(cx: &mut TestAppContext) {
    let room = room(cx, "far-two-computers");
    // Two computers with an agent in pane 7 that has spoken 41 times and asks in the same words: one carries input out once, and the other does not.
    room.shell.update(cx, |shell, _| {
        let now = Instant::now();
        for (name, once) in [("box", true), ("mini", false)] {
            let mut watch = Watch::new(name, now);
            let _ = watch.answered(Ok(rows_with(&[(7, LS)], Some(41), once)), now);
            watch.due = Some(now + Duration::from_secs(3600));
            shell.far.watches.push(watch);
        }
    });
    let key = |name: &str, pane: u32| (Some(name.to_string()), pane);
    let once = room.shell.read_with(cx, |shell, _| {
        [shell.far_once(&key("box", 7)), shell.far_once(&key("mini", 7)), shell.far_once(&key("box", 8)), shell.far_once(&(None, 7))]
    });
    assert_eq!(once, [true, false, false, false], "what a computer says of an agent is read from that computer's row of that pane, and from no other");

    // One of them is lost and reached again: its bare counts are another number, and the other keeps what it said.
    room.shell.update(cx, |shell, _| {
        let now = Instant::now();
        let mini = shell.far.watches.iter_mut().find(|watch| watch.name == "mini").expect("the computer is watched");
        let _ = mini.answered(Err("Connection refused".to_string()), now);
        let _ = mini.answered(Ok(rows_with(&[(7, LS)], Some(41), false)), now);
    });
    let counts = room.shell.read_with(cx, |shell, _| {
        ["box", "mini"].map(|name| shell.far.watches.iter().find(|watch| watch.name == name).and_then(|watch| watch.rows.first()).and_then(|row| row.said))
    });
    assert_eq!(counts[0], Some(41), "the computer that was never lost keeps its count");
    assert!(counts[1].is_some() && counts[1] != Some(41), "the one that was lost has another number for what it says now: {:?}", counts[1]);
    assert_eq!(counts[1].map(farwatch::told), Some(41), "and is given back what it said");
}
