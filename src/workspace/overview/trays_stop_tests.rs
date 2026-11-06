//! Stop on the card of an agent at work (`build11_board_stop`, the owner's way A): a red `Stop` beside `Open` in the foot of the open card
//! and in the row of the List, the `Stopping...` that follows a press, the amber line when the agent did not stop, and what happens to a
//! card whose agent did. The windows are of GPUI's test platform with plain panes that say how they stand (no program starts); the clock is
//! pinned (`step_clock_in_test`) and moved by hand, so that nothing here sleeps.

use super::height_tests::window_with_threads;
use super::lanes_tests::press;
use super::names_tests::{Opened, attach_seen_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use crate::workspace::rail_agents::take_interrupted_bytes;
use gpui_kit::TestAppContext;

/// A window `size` big of a workspace that `build` fills with tabs.
fn window_built(
    cx: &mut TestAppContext,
    (width, height): (f32, f32),
    build: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) -> Opened {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                build(&mut ws, window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, view)
}

/// A pane that is seen (nobody rang for it), saying that it is in `state`, to be put in a tab.
fn agent(pane: PaneId, state: AgentState) -> PaneInfo {
    pane_info(pane, "claude", Some(status_of(state, "Working", "run the tests", pane as u64)))
}

/// A window of tabs that are each one Terminal agent that says how it stands: `states` in the order of the tabs, the panes `first` and on,
/// the tabs named `agent N`. The tabs are seen, so that each card is in the lane of its own state.
fn window_of_agents(cx: &mut TestAppContext, size: (f32, f32), first: PaneId, states: &[AgentState]) -> Opened {
    let states = states.to_vec();
    window_built(cx, size, move |ws, window, cx| {
        for (at, state) in states.iter().enumerate() {
            attach_seen_tab(ws, &agent(first + at as PaneId, *state), Some(&format!("agent {at}")), window, cx);
        }
    })
}

/// A second pane, seen, beside the one that the first tab has: the tab is then two panes side by side.
fn split_beside(ws: &mut Workspace, tab: usize, info: &PaneInfo, window: &mut Window, cx: &mut Context<Workspace>) -> PaneId {
    let beside = ws.attach_pane(info, window, cx);
    ws.session.unregister(beside);
    if let Some(pane) = ws.panes.get_mut(&beside) {
        pane.attention = false;
    }
    let root = std::mem::replace(&mut ws.tabs[tab].root, Node::Leaf(beside));
    ws.tabs[tab].root = Node::Split { axis: Axis::Columns, ratio: 0.5, first: Box::new(root), second: Box::new(Node::Leaf(beside)) };
    beside
}

/// A window of one tab with two Terminal agents side by side, panes `first` and `first + 1`, in the `states` given, and a tab of one agent
/// at work after it (pane `first + 2`) that is not to be touched.
fn window_of_a_pair(cx: &mut TestAppContext, first: PaneId, states: [AgentState; 2]) -> Opened {
    window_built(cx, (1440.0, 900.0), move |ws, window, cx| {
        attach_seen_tab(ws, &agent(first, states[0]), Some("pair"), window, cx);
        split_beside(ws, 0, &agent(first + 1, states[1]), window, cx);
        attach_seen_tab(ws, &agent(first + 2, AgentState::Working), Some("alone"), window, cx);
    })
}

/// A window of a Manager's family: its tab has the Manager (pane `first`, in the state given) with a helper that it began beside it (pane
/// `first + 1`, at work), and a second helper that it began has a tab of its own (pane `first + 2`, at work).
fn window_of_a_family(cx: &mut TestAppContext, first: PaneId, manager: AgentState) -> Opened {
    window_built(cx, (1440.0, 900.0), move |ws, window, cx| {
        attach_seen_tab(ws, &agent(first, manager), Some("manager"), window, cx);
        split_beside(ws, 0, &agent(first + 1, AgentState::Working), window, cx);
        attach_seen_tab(ws, &agent(first + 2, AgentState::Working), Some("helper"), window, cx);
        ws.session.set_parent_pane(first + 1, first);
        ws.session.set_parent_pane(first + 2, first);
    })
}

/// What the card of tab `ix` says and offers, as the window works it out: its sentence, whether that is a warning, its buttons, and the one
/// that waits for its agent.
fn card_of(cx: &mut TestAppContext, (_, _, workspace): &Opened, ix: usize) -> (String, bool, Vec<&'static str>, Option<Act>) {
    workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        let face = ws.inbox_face(ix, &laid, &agents, &titles, overview, false, cx);
        (face.glance.said.clone(), face.glance.noted, face.glance.offer.acts().map(Act::label).collect(), face.reading)
    })
}

/// The tab of each lane of the Board, in the order of the lanes (Needs you, Working, Done), as the window lays them.
fn lanes_now(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> [Vec<usize>; LANES] {
    workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let laid = ws.board_layout(&agents, cx);
        lanes_of(&laid.by_state)
    })
}

/// The pointer comes onto the card of the tab at `ix`: it grows, and the buttons of its state are in it, inside the card.
fn point_at(cx: &mut TestAppContext, opened: &Opened, ix: usize) {
    opened.2.update(cx, |ws, cx| {
        let id = ws.tabs[ix].id;
        ws.overview.as_ref().expect("the overview is open").inbox.point(id, true);
        cx.notify();
    });
    // A frame in which the card begins to grow, the time a card takes, and a frame in which it has grown: its buttons are then inside the
    // card, and a click on them lands. The Board's motion reads the wall clock and a test is not told that motion is not wanted (as
    // `lanes_tests::press` says), so this waits for it, and the clock that Stop is counted by stays where the test puts it.
    popover_kit::spots(cx, opened.1, "overview-");
    std::thread::sleep(motion::GROW + Duration::from_millis(40));
    popover_kit::spots(cx, opened.1, "overview-");
}

/// The clock of the motion and the clock of the executor go on together, as time does in the app: the first is what the card's wait is
/// counted by, the second is what wakes the look that reads it. In steps of a quarter of a second, the look's own.
fn go_on(cx: &mut TestAppContext, millis: u64) {
    for _ in 0..millis / 250 {
        widgets::advance_clock(Duration::from_millis(250));
        cx.executor().advance_clock(Duration::from_millis(250));
        cx.run_until_parked();
    }
}

/// The Terminal agent of `pane` says that it is done now, as its hook does when it ends its turn.
fn says_done(cx: &mut TestAppContext, (_, _, workspace): &Opened, pane: PaneId) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.status = Some(status_of(AgentState::Done, "Interrupted by you.", "run the tests", 90));
            cx.emit(crate::terminal::TerminalEvent::Status { was: Some(AgentState::Working) });
            cx.notify();
        })
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_card_at_work_offers_a_stop_beside_open_in_the_board_and_in_the_list_and_no_other_card_offers_one(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // One agent at work, one that asks, one that is done.
    let opened = window_of_agents(cx, (1440.0, 900.0), 600, &[AgentState::Working, AgentState::Waiting, AgentState::Done]);
    open(cx, &opened, ViewMode::Board);
    let lanes = lanes_now(cx, &opened);
    assert_eq!(lanes.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1, 1], "one card in each lane: {lanes:?}");
    assert_eq!(card_of(cx, &opened, 0).2, ["Open", "Stop"], "an agent at work: Open and Stop");
    assert_eq!(card_of(cx, &opened, 1).2, ["Open", "Answer"], "an agent that asks has its question to answer, and nothing to stop");
    assert_eq!(card_of(cx, &opened, 2).2, ["Open"], "an agent that is done has nothing to stop");

    // Drawn: the card the pointer is on is open, and its foot has the two buttons, Stop to the right of Open and on the same line.
    point_at(cx, &opened, 0);
    let board = popover_kit::spots(cx, opened.1, "board-");
    let (open_box, stop_box) = (board["board-open-0"], board["board-stop-0"]);
    assert!(stop_box[0] > open_box[0] + open_box[2], "Stop stands after Open: {open_box:?} {stop_box:?}");
    assert!((stop_box[1] - open_box[1]).abs() < 0.5 && (stop_box[3] - open_box[3]).abs() < 0.5, "on one line, as high as it: {open_box:?} {stop_box:?}");
    assert!(!board.contains_key("board-stop-1") && !board.contains_key("board-stop-2"), "no other card has one: {:?}", board.keys());

    // The same in the List: the row that the pointer is on has the same two buttons, inside the row.
    open(cx, &opened, ViewMode::List);
    point_at(cx, &opened, 0);
    let list = popover_kit::spots(cx, opened.1, "overview-");
    let row = list["overview-card-0"];
    let more = popover_kit::spots(cx, opened.1, "board-");
    let stop = more["board-stop-0"];
    assert!(stop[0] > more["board-open-0"][0], "{more:?}");
    assert!(stop[0] >= row[0] && stop[0] + stop[2] <= row[0] + row[2] && stop[1] >= row[1] && stop[1] + stop[3] <= row[1] + row[3], "{stop:?} in {row:?}");
}

#[gpui_kit::test]
fn pressing_stop_tells_a_terminal_agent_as_the_windows_own_stop_does_and_the_card_waits_for_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let opened = window_of_agents(cx, (1440.0, 900.0), 610, &[AgentState::Working, AgentState::Working]);
    open(cx, &opened, ViewMode::Board);
    point_at(cx, &opened, 0);
    let other = card_of(cx, &opened, 1);
    let _ = take_interrupted_bytes();
    popover_kit::click(cx, opened.1, "board-", "board-stop-0");
    assert_eq!(take_interrupted_bytes(), vec![(610, b"\x1b".to_vec())], "a Terminal agent is sent Esc, as the pane's own Stop sends it, and no other agent is");
    let (said, noted, buttons, reading) = card_of(cx, &opened, 0);
    assert_eq!((said.as_str(), noted), ("Stopping\u{2026}", false), "the card's line says it, in plain words");
    assert_eq!(reading, Some(Act::Stop), "and the button that waits is Stop, dimmed and saying so");
    assert_eq!(buttons, ["Open", "Stop"]);
    assert_eq!(card_of(cx, &opened, 1), other, "the other card is as it was");
    // A second press while the agent is waited for sends nothing: a second Esc is an act of the agent's own.
    popover_kit::click(cx, opened.1, "board-", "board-stop-0");
    assert!(take_interrupted_bytes().is_empty(), "a Stop that waits is not pressed again");
}

#[gpui_kit::test]
fn pressing_stop_on_a_thread_cancels_the_turn_as_the_threads_own_stop_does(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let opened = window_with_threads(cx, (1440.0, 900.0), 640, 0, 1);
    open(cx, &opened, ViewMode::Board);
    assert_eq!(card_of(cx, &opened, 0).2, ["Open", "Stop"], "a Thread that works has one too");
    point_at(cx, &opened, 0);
    let _ = take_interrupted_bytes();
    popover_kit::click(cx, opened.1, "board-", "board-stop-0");
    let sent = take_interrupted_bytes();
    assert_eq!(sent.len(), 1, "one command to the Thread's pane: {sent:?}");
    assert_eq!(sent[0].0, 640);
    let mut decoder = crate::ttyio::Decoder::default();
    let mut keys = decoder.feed(&sent[0].1);
    keys.extend(decoder.quiet());
    assert!(
        keys.iter().any(|key| matches!(key, crate::ttyio::Key::Chat(json) if serde_json::from_str::<crate::chat::Input>(json).ok() == Some(crate::chat::Input::Cancel))),
        "the turn is cancelled and not sent an Esc: {keys:?}"
    );
    assert_eq!(card_of(cx, &opened, 0).0, "Stopping\u{2026}");
}

#[gpui_kit::test]
fn an_agent_that_does_not_stop_is_waited_for_four_seconds_then_the_card_says_so_for_eight_and_stays_in_running(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let opened = window_of_agents(cx, (1440.0, 900.0), 620, &[AgentState::Working]);
    open(cx, &opened, ViewMode::Board);
    point_at(cx, &opened, 0);
    let before = card_of(cx, &opened, 0).0;
    popover_kit::click(cx, opened.1, "board-", "board-stop-0");
    go_on(cx, 3_750);
    assert_eq!(card_of(cx, &opened, 0).0, "Stopping\u{2026}", "3.75 s after the press it is still waited for");
    go_on(cx, 500);
    let (said, noted, buttons, reading) = card_of(cx, &opened, 0);
    assert_eq!((said.as_str(), noted), ("It did not stop. Open it to stop it yourself.", true), "the wait is over: one amber line");
    assert_eq!((reading, buttons), (None, vec!["Open", "Stop"]), "the buttons are live again, and Stop can be pressed once more");
    assert_eq!(lanes_now(cx, &opened)[1], [0], "the card stays in Working");
    go_on(cx, 7_000);
    assert!(card_of(cx, &opened, 0).1, "7.25 s into the line it is still up");
    go_on(cx, 1_000);
    let (said, noted, ..) = card_of(cx, &opened, 0);
    assert!(!noted && said == before, "eight seconds after it was said the line is gone and the card says what it said: {said:?} and not {before:?}");
    // A try again after a miss is a new wait, and the agent is told again.
    let _ = take_interrupted_bytes();
    popover_kit::click(cx, opened.1, "board-", "board-stop-0");
    assert_eq!(take_interrupted_bytes(), vec![(620, b"\x1b".to_vec())]);
    assert_eq!(card_of(cx, &opened, 0).0, "Stopping\u{2026}");
}

#[gpui_kit::test]
fn an_agent_that_stops_ends_the_wait_and_the_card_goes_where_its_state_puts_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let opened = window_of_agents(cx, (1440.0, 900.0), 630, &[AgentState::Working]);
    open(cx, &opened, ViewMode::Board);
    point_at(cx, &opened, 0);
    popover_kit::click(cx, opened.1, "board-", "board-stop-0");
    assert_eq!(card_of(cx, &opened, 0).0, "Stopping\u{2026}", "the press was heard");
    assert_eq!(lanes_now(cx, &opened)[1], [0], "and the card waits in Working");
    go_on(cx, 1_000);
    says_done(cx, &opened, 630);
    go_on(cx, 250);
    let (said, noted, _, reading) = card_of(cx, &opened, 0);
    assert!(said != "Stopping\u{2026}" && !noted && reading.is_none(), "the wait is over: {said:?}");
    assert!(lanes_now(cx, &opened)[1].is_empty(), "the card is no longer in Working");
    // Nothing is left to look at: the look has ended with the last card that waited.
    let quiet = opened.2.read_with(cx, |ws, _| ws.overview.as_ref().map(|overview| overview.board.stops.is_quiet()));
    assert_eq!(quiet, Some(true));
}

#[gpui_kit::test]
fn stop_on_a_card_of_two_agents_at_work_tells_both_and_the_card_waits_until_neither_works(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let opened = window_of_a_pair(cx, 650, [AgentState::Working, AgentState::Working]);
    open(cx, &opened, ViewMode::Board);
    point_at(cx, &opened, 0);
    let _ = take_interrupted_bytes();
    popover_kit::click(cx, opened.1, "board-", "board-stop-0");
    assert_eq!(
        take_interrupted_bytes(),
        vec![(650, b"\x1b".to_vec()), (651, b"\x1b".to_vec())],
        "both panes of the card are told, and the agent of the other tab is not"
    );
    assert_eq!(card_of(cx, &opened, 0).0, "Stopping\u{2026}");
    // One of the two has stopped and the other works on: a card that said it had stopped would be telling half of the truth.
    says_done(cx, &opened, 650);
    go_on(cx, 250);
    assert_eq!(card_of(cx, &opened, 0).0, "Stopping\u{2026}", "one pane still works, so the card still waits");
    assert_eq!(lanes_now(cx, &opened)[1], [0, 1], "and it is still in Working, and not in Needs you for the pane that stopped");
    says_done(cx, &opened, 651);
    go_on(cx, 250);
    let (said, noted, _, reading) = card_of(cx, &opened, 0);
    assert!(said != "Stopping\u{2026}" && !noted && reading.is_none(), "neither works now: {said:?}");
    assert!(!lanes_now(cx, &opened)[1].contains(&0), "the pair has left Working");
}

/// The line `overview hint: ...` of the dump: what the bar says of how many tabs call for the person.
fn hint_of(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> String {
    workspace.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out.lines().find(|line| line.starts_with("overview hint:")).unwrap_or("no hint").to_string()
    })
}

/// Whether the pane `pane` is marked as wanting a look.
fn wants_a_look(cx: &mut TestAppContext, (_, _, workspace): &Opened, pane: PaneId) -> bool {
    workspace.read_with(cx, |ws, _| ws.panes[&pane].attention)
}

#[gpui_kit::test]
fn an_agent_that_stopped_because_of_stop_is_not_news_to_the_person_who_pressed_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // The first agent asks and the second works. The second is sent Stop, behind the person's back as far as the window is concerned (it is
    // in a tab that is not in front), and says that it is done.
    let opened = window_of_agents(cx, (1440.0, 900.0), 670, &[AgentState::Waiting, AgentState::Working]);
    open(cx, &opened, ViewMode::Board);
    assert!(hint_of(cx, &opened).contains("1 tab needs you"), "{}", hint_of(cx, &opened));
    point_at(cx, &opened, 1);
    popover_kit::click(cx, opened.1, "board-", "board-stop-1");
    go_on(cx, 500);
    says_done(cx, &opened, 671);
    go_on(cx, 250);
    assert!(!wants_a_look(cx, &opened, 671), "the agent that obeyed is not marked as wanting a look");
    assert!(hint_of(cx, &opened).contains("1 tab needs you"), "the head still counts the one that asks and not the one that was stopped: {}", hint_of(cx, &opened));
    let lanes = lanes_now(cx, &opened);
    assert!(lanes[0] == [0] && lanes[2] == [1], "it is in Done with what it said, and not in Needs you: {lanes:?}");
    // An agent that finishes on its own is news, as it was: only a Stop that was pressed makes it seen. One window at a time: the lock of
    // the test platform is let go before the next is opened.
    drop(opened);
    let other = window_of_agents(cx, (1440.0, 900.0), 680, &[AgentState::Working, AgentState::Working]);
    open(cx, &other, ViewMode::Board);
    says_done(cx, &other, 680);
    assert!(wants_a_look(cx, &other, 680), "a turn that ended by itself still wants a look");
}

#[gpui_kit::test]
fn a_managers_card_stops_the_manager_and_the_card_of_a_helper_stops_the_helper(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let opened = window_of_a_family(cx, 700, AgentState::Working);
    open(cx, &opened, ViewMode::Board);
    assert_eq!(card_of(cx, &opened, 0).2, ["Open", "Stop"], "the Manager's card at work");
    assert_eq!(card_of(cx, &opened, 1).2, ["Open", "Stop"], "and the card of the helper that has a tab of its own");
    let esc = b"\x1b".to_vec();
    point_at(cx, &opened, 0);
    let _ = take_interrupted_bytes();
    popover_kit::click(cx, opened.1, "board-", "board-stop-0");
    assert_eq!(take_interrupted_bytes(), vec![(700, esc.clone())], "the Manager's card stops the Manager, and not the helper beside it nor the one in its own tab");
    assert_eq!(card_of(cx, &opened, 1).3, None, "the helper's own card does not wait");
    point_at(cx, &opened, 1);
    popover_kit::click(cx, opened.1, "board-", "board-stop-1");
    assert_eq!(take_interrupted_bytes(), vec![(702, esc)], "the helper's card stops that helper and nothing else");
}

#[gpui_kit::test]
fn a_manager_that_is_not_at_work_has_nothing_of_its_own_to_stop_when_only_a_helper_beside_it_works(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let opened = window_of_a_family(cx, 710, AgentState::Done);
    open(cx, &opened, ViewMode::Board);
    assert_eq!(card_of(cx, &opened, 0).2, ["Open"], "the helper beside the Manager is stopped from the Manager's `agent_stop`, and not from this card");
    assert_eq!(card_of(cx, &opened, 1).2, ["Open", "Stop"], "the helper that has a card of its own is stopped from it");
}

#[test]
fn a_button_that_waits_says_its_longer_word_where_there_is_room_and_stop_where_there_is_not() {
    assert_eq!(Act::Stop.said(true, false), "Stopping\u{2026}");
    assert_eq!(Act::Stop.said(true, true), "Stop", "in a row too narrow for the longer word it keeps its own, and never a piece of the other");
    assert_eq!(Act::Stop.said(false, false), "Stop");
    assert_eq!(Act::Stop.said(false, true), "Stop");
    assert_eq!(Act::FixCi.said(true, true), "Reading\u{2026}", "the short word is Stop's alone");
    assert_eq!(Act::Resume.said(false, true), "Open");
    // The room: a row that is wide enough has it at every width beyond, the widest row of the List has it and the narrowest does not.
    let fits: Vec<bool> = (0..=900).map(|width| list::stopping_fits(width as f32)).collect();
    let from = fits.iter().position(|&fits| fits).expect("a wide row has the room");
    assert!(fits[from..].iter().all(|&fits| fits), "no width beyond the first that fits is one that does not");
    assert!(list::stopping_fits(848.0), "the List at its widest says Stopping...");
    assert!(!list::stopping_fits(288.0), "and a row of the narrowest overview (320 points) keeps the word Stop");
}

/// The Stop button of the List's row of tab 0 in a window `width` wide, before it is pressed and after, and the row it is in: the boxes
/// that the window drew, for an agent at work. The window is let go at the end, for the next.
fn stop_in_the_list(cx: &mut TestAppContext, width: f32, first: PaneId) -> ([f32; 4], [f32; 4], [f32; 4]) {
    let opened = window_of_agents(cx, (width, 900.0), first, &[AgentState::Working]);
    open(cx, &opened, ViewMode::List);
    point_at(cx, &opened, 0);
    let before = popover_kit::spots(cx, opened.1, "board-")["board-stop-0"];
    popover_kit::click(cx, opened.1, "board-", "board-stop-0");
    assert_eq!(card_of(cx, &opened, 0).3, Some(Act::Stop), "the press was heard: the button waits");
    let after = popover_kit::spots(cx, opened.1, "board-")["board-stop-0"];
    let row = popover_kit::spots(cx, opened.1, "overview-")["overview-card-0"];
    (before, after, row)
}

#[gpui_kit::test]
fn the_button_of_a_narrow_row_that_waits_keeps_the_word_stop_inside_the_row_and_a_wide_row_says_stopping(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (before, after, _) = stop_in_the_list(cx, 1440.0, 800);
    assert!(after[2] > before[2], "in a wide row the button grows to say Stopping...: {before:?} then {after:?}");
    // The narrowest overview there is: 320 points. The button is dimmed and says the word it had, and is wholly in the row.
    let (before, after, row) = stop_in_the_list(cx, 320.0, 810);
    assert_eq!(after[2], before[2], "in a narrow row the button keeps its width, so its word: {before:?} then {after:?}");
    assert!(after[0] >= row[0] && after[0] + after[2] <= row[0] + row[2], "the button is whole inside the row: {after:?} in {row:?}");
}

#[gpui_kit::test]
fn enter_on_a_card_at_work_still_opens_its_tab_and_does_not_press_stop(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let opened = window_of_agents(cx, (1440.0, 900.0), 695, &[AgentState::Working, AgentState::Working]);
    open(cx, &opened, ViewMode::Board);
    press(cx, &opened, "down");
    let _ = take_interrupted_bytes();
    press(cx, &opened, "enter");
    assert_eq!(opened.2.read_with(cx, |ws, _| ws.active), 1, "Enter opens the tab the keys are on");
    assert!(take_interrupted_bytes().is_empty(), "and nothing was stopped by it");
}
