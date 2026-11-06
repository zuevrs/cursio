//! The Board's three lanes (build6_board_lanes): which lane a card is in (the one its tray puts it in, with the cards to look over first in
//! the lane of what is done), the words of a lane with no card, how far a lane scrolls to a card, and, in windows of GPUI's test platform,
//! that each lane scrolls by itself under its head while the others keep their cards, and that the keys go across the three lanes and bring
//! the card they come to into sight.

use super::names_tests::{Opened, attach_seen_tab, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::activity::Stand::{Done, NeedsYou, Running, Unread};
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

fn tab(column: Column, stand: crate::activity::Stand) -> Placed {
    Placed { column, plain: column, stand, head: None, shell: false }
}

#[test]
fn a_card_to_look_over_is_in_the_lane_of_what_is_done_ahead_of_the_rest_and_no_card_changes_its_lane() {
    // Five tabs: one that asks, one at work, one to look over (it finished and its folder has changes), one that is done, and one that
    // ended while nobody looked (it stays with what wants a look, as it always did).
    let tabs = [
        tab(Column::NeedsInput, NeedsYou),
        tab(Column::Working, Running),
        tab(Column::ReviewReady, Done),
        tab(Column::IdleDone, Done),
        tab(Column::NeedsInput, Unread),
    ];
    let laid = lay_out(&tabs);
    assert_eq!(laid.by_col, [vec![0, 4], vec![1], vec![2], vec![3]], "the layout is what it was: which tray a card is in does not change");
    assert_eq!(lanes_of(&laid.by_col), [vec![0, 4], vec![1], vec![2, 3]], "three lanes: Review is no lane, its card is the first of Done");
    assert_eq!([lane_count(&laid, 0), lane_count(&laid, 1), lane_count(&laid, 2)], [(2, 2), (1, 1), (2, 2)], "the pills count the cards of the lane");
    assert_eq!([0, 1, 2].map(lane_column), [Column::NeedsInput, Column::Working, Column::IdleDone], "a lane has the name, the head and the words of its tray");
    // the List in wide rows (build6_board_decide): the layout's data by state keeps its four slots, review among them (the order of the keys of
    // the List is made from it); the List draws them in the three lanes (`lanes_of(&laid.by_state)`), the review row first in Done.
    assert_eq!(laid.by_state[2], vec![2], "the layout by state still has its Review slot");
    assert_eq!(lanes_of(&laid.by_state), [vec![0, 4], vec![1], vec![2, 3]], "and the List draws it in the lane of Done, as the Board does");
}

#[test]
fn a_lane_that_holds_nothing_says_so_in_one_line_and_is_as_high_as_that_line() {
    // MENDED to the new fact (build157, item 8): the lane is Working, and its empty line says that no agent is.
    assert_eq!([0, 1, 2].map(|lane| empty_line(lane_column(lane))), ["Nothing needs you", "No agent is working", "Nothing is done yet"]);
    assert_eq!(lane_content_h(&[]), CARD_GAP_Y + EMPTY_LINE_H + TRAY_PAD);
    assert_eq!(lane_content_h(&[REST_H]), CARD_GAP_Y + REST_H + TRAY_PAD);
    assert_eq!(lane_content_h(&[REST_H, KID_REST_H]), CARD_GAP_Y + REST_H + CARD_GAP_Y + KID_REST_H + TRAY_PAD);
}

#[test]
fn a_lane_goes_to_the_card_the_keys_are_on_with_the_air_of_a_gap_and_what_was_in_sight_stays() {
    let (well, content) = (300.0, 1000.0);
    let air = CARD_GAP_Y;
    assert_eq!(seen_in_lane(0.0, 100.0, 212.0, well, content), 0.0, "a card that is in sight with its air stays where it is");
    assert_eq!(seen_in_lane(0.0, 400.0, 512.0, well, content), 512.0 + air - well, "one below the well comes in at its foot, with air under it");
    assert_eq!(seen_in_lane(500.0, 100.0, 212.0, well, content), 100.0 - air, "one above comes in at its top, with air over it");
    assert_eq!(seen_in_lane(0.0, 100.0, 500.0, well, content), 100.0 - air, "a card higher than the well has its top shown");
    assert_eq!(seen_in_lane(0.0, 980.0, 1100.0, well, content), content - well, "and the lane stops at its end");
    assert_eq!(seen_in_lane(0.0, 5.0, 117.0, well, content), 0.0, "and at its beginning");
    // A lane that holds all its cards has nowhere to go.
    assert_eq!(seen_in_lane(0.0, 100.0, 212.0, 300.0, 250.0), 0.0);
}

#[test]
fn the_keys_go_across_the_three_lanes_by_the_same_row_and_up_and_down_inside_one() {
    // The first lane holds tabs 0 and 4, the second none, the third tabs 2 and 3.
    let lanes = [vec![0, 4], Vec::new(), vec![2, 3]];
    assert_eq!(step_board(&lanes, 0, Way::Right), 2, "right skips the empty lane");
    assert_eq!(step_board(&lanes, 4, Way::Right), 3, "at the same row");
    assert_eq!(step_board(&lanes, 2, Way::Left), 0, "left skips it too");
    assert_eq!(step_board(&lanes, 3, Way::Right), 4, "and goes round from the last lane to the first");
    assert_eq!(step_board(&lanes, 0, Way::Down), 4);
    assert_eq!(step_board(&lanes, 4, Way::Down), 0, "down goes round inside its lane");
    assert_eq!(step_board(&lanes, 0, Way::Up), 4);
    // A lane that is shorter than the row that is gone from gives its last card.
    let lanes = [vec![0, 1, 2], vec![3], vec![4]];
    assert_eq!(step_board(&lanes, 2, Way::Right), 3);
    assert_eq!(step_board(&lanes, 3, Way::Right), 4);
    assert_eq!(step_board(&lanes, 4, Way::Right), 0, "round to the first lane, row 0");
}

/// What a window of the Board has in it: an agent for each of these, in this order, as a tab named `agent N`: one that asks, one at work
/// (and seen: a pane that arrives with a status is taken for one that rang, and that is told with what wants a look), one that finished
/// while nobody looked (it is told with what wants a look), and one that finished and was seen (it is in the last lane).
#[derive(Clone, Copy, Debug)]
enum Agent {
    Asks,
    Works,
    Unseen,
    Done,
}

fn window_with(cx: &mut TestAppContext, (width, height): (f32, f32), agents: &[Agent]) -> Opened {
    let agents = agents.to_vec();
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
                for (n, agent) in agents.iter().enumerate() {
                    let id = n as u32 + 1;
                    let name = format!("agent {id}");
                    let (state, words, seen) = match agent {
                        Agent::Asks => (AgentState::Waiting, "Needs approval: Run cargo test", false),
                        Agent::Works => (AgentState::Working, "Working", true),
                        Agent::Unseen => (AgentState::Done, "Done", false),
                        Agent::Done => (AgentState::Done, "Done", true),
                    };
                    let info = pane_info(id, "claude", Some(status_of(state, words, &format!("Task {id}"), id as u64)));
                    if seen {
                        attach_seen_tab(&mut ws, &info, Some(&name), window, cx);
                    } else {
                        attach_tab(&mut ws, &info, Some(&name), window, cx);
                    }
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, view)
}

/// What the overview's controls are named and where each is drawn: left and top edge, width and height.
pub(super) fn boxes(cx: &mut TestAppContext, (_, handle, _): &Opened) -> std::collections::BTreeMap<String, [f32; 4]> {
    popover_kit::spots(cx, *handle, "overview-")
}

/// The lane `lane` taken `down` points from its top, as the wheel over it would.
pub(super) fn scroll_lane(cx: &mut TestAppContext, (_, handle, workspace): &Opened, lane: usize, down: f32) {
    handle
        .update(cx, |_, _, cx| {
            workspace.update(cx, |ws, cx| {
                let overview = ws.overview.as_ref().expect("the overview is open");
                overview.inbox.lanes[lane].set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-down)));
                cx.notify();
            })
        })
        .expect("the window is open");
}

/// How far the lane `lane` is taken from its top, in points.
pub(super) fn lane_scrolled(cx: &mut TestAppContext, (_, handle, workspace): &Opened, lane: usize) -> f32 {
    handle
        .update(cx, |_, _, cx| workspace.read(cx).overview.as_ref().map_or(0.0, |overview| -f32::from(overview.inbox.lanes[lane].offset().y)))
        .expect("the window is open")
}

/// How far the page of the overview is taken from its top, in points.
fn page_scrolled(cx: &mut TestAppContext, (_, handle, workspace): &Opened) -> f32 {
    handle.update(cx, |_, _, cx| workspace.read(cx).overview.as_ref().map_or(0.0, |overview| -f32::from(overview.scroll.offset().y))).expect("the window is open")
}

/// A key of the overview, as the keyboard says it. The card the keys come to opens in the time that a card takes (the motion of the Board
/// reads the wall clock, and a test is not told that motion is not wanted), so this waits that long before it says the key is pressed:
/// what is measured next is how things end up.
pub(super) fn press(cx: &mut TestAppContext, (_, handle, workspace): &Opened, key: &str) {
    let event = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse(key).expect("a key"), is_held: false, prefer_character_input: false };
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.overview_key(&event, window, cx))).expect("the window is open");
    std::thread::sleep(motion::GROW + std::time::Duration::from_millis(40));
}

/// What `describe` says of the overview.
pub(super) fn described(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> String {
    workspace.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    })
}

pub(super) fn inside(card: [f32; 4], well: [f32; 4]) -> bool {
    card[1] >= well[1] - 0.5 && card[1] + card[3] <= well[1] + well[3] + 0.5 && card[0] >= well[0] - 0.5 && card[0] + card[2] <= well[0] + well[2] + 0.5
}

#[gpui_kit::test]
fn each_lane_scrolls_by_itself_while_the_others_keep_their_cards_and_the_heads_stay(cx: &mut TestAppContext) {
    // One agent asks, one works, and twelve are done: the last lane is longer than the window, the other two are short.
    let mut agents = vec![Agent::Asks, Agent::Works];
    agents.extend(std::iter::repeat_n(Agent::Done, 12));
    let opened = window_with(cx, (1440.0, 900.0), &agents);
    open(cx, &opened, ViewMode::Board);
    let at_rest = boxes(cx, &opened);
    let wells = [0, 1, 2].map(|lane| at_rest[lane_column(lane).probe_name()]);
    let (first, last) = (wells[0], wells[2]);
    assert!(last[3] > 300.0 && (last[1] + last[3]) < 900.0, "the lane of what is done is a well that ends inside the window: {last:?}");
    assert!(first[3] < 200.0 && wells[1][3] < 200.0, "a lane with one card is as high as its card and no higher: {first:?} {:?}", wells[1]);
    assert_eq!(page_scrolled(cx, &opened), 0.0, "the page does not scroll up and down: the lanes do");
    let done_card = "overview-card-2";
    let asking_card = "overview-card-0";
    assert!(at_rest.contains_key(done_card), "the first card of the last lane is drawn: {:?}", at_rest.keys());

    scroll_lane(cx, &opened, 2, 300.0);
    let scrolled = boxes(cx, &opened);
    let (before, after) = (at_rest[done_card], scrolled[done_card]);
    assert!((before[1] - after[1] - 300.0).abs() < 1.5, "the card of the last lane went up by what that lane was scrolled: {before:?} then {after:?}");
    for name in [asking_card.to_string(), "overview-card-1".to_string()] {
        assert_eq!(at_rest[&name], scrolled[&name], "{name} is in a lane that was not scrolled: it stays");
    }
    for lane in 0..LANES {
        for name in [lane_column(lane).head_name(), lane_column(lane).probe_name()] {
            assert_eq!(at_rest[name], scrolled[name], "{name} stays: only the cards of one lane went by");
        }
    }
    assert_eq!(lane_scrolled(cx, &opened, 0), 0.0);
    assert_eq!(lane_scrolled(cx, &opened, 1), 0.0);
    assert!((lane_scrolled(cx, &opened, 2) - 300.0).abs() < 0.5);
    assert_eq!(page_scrolled(cx, &opened), 0.0);
}

#[gpui_kit::test]
fn in_a_window_an_empty_lane_is_a_line_high_and_the_overview_describes_the_words_of_each_lane(cx: &mut TestAppContext) {
    let opened = window_with(cx, (1440.0, 900.0), &[Agent::Asks, Agent::Asks]);
    open(cx, &opened, ViewMode::Board);
    let at_rest = boxes(cx, &opened);
    let empty = CARD_GAP_Y + EMPTY_LINE_H + TRAY_PAD;
    for lane in [1, 2] {
        let well = at_rest[lane_column(lane).probe_name()];
        assert!((well[3] - empty).abs() < 0.5, "{}: an empty lane is {} high, the line and its air are {empty}", lane_column(lane).label(), well[3]);
    }
    let words = described(cx, &opened);
    // MENDED to the new fact (build157, item 8): the lane is Working, its empty line says that no agent is, and the pins that follow say the lane too.
    assert!(words.contains("overview lane words: Working: No agent is working | Done: Nothing is done yet"), "{words}");
    assert!(words.contains("overview heads: Needs you 2 | Working 0 | Done 0"), "three heads, and the count of each: {words}");
    assert!(words.lines().any(|line| line.starts_with("overview trays: Needs you [0, 1] | Working [] | Done []")), "three lanes: {words}");
}

#[gpui_kit::test]
fn an_agent_that_finished_while_nobody_looked_stays_in_the_first_lane_and_one_that_was_seen_is_in_the_last(cx: &mut TestAppContext) {
    // Which lane a card is in does not change with the lanes: what ended unseen still wants a look (it is told with what asks), and it
    // is in Done once it was seen.
    let opened = window_with(cx, (1440.0, 900.0), &[Agent::Unseen, Agent::Done, Agent::Works, Agent::Asks]);
    open(cx, &opened, ViewMode::Board);
    let words = described(cx, &opened);
    // MENDED to the new fact (build157, item 8): the lane is Working, here and in the pin of the heads below.
    assert!(words.lines().any(|line| line == "overview trays: Needs you [3, 0] | Working [2] | Done [1]"), "{words}");
    assert!(words.contains("overview heads: Needs you 2 | Working 1 | Done 1"), "{words}");
}

#[gpui_kit::test]
fn a_window_of_900_has_three_lanes_that_fill_it_and_one_of_1440_has_them_wider(cx: &mut TestAppContext) {
    for (width, lane_w) in [(900.0, (900.0 - 2.0 * PANEL_PAD - 2.0 * TRAY_GAP) / 3.0), (1440.0, (1440.0 - 2.0 * PANEL_PAD - 2.0 * TRAY_GAP) / 3.0)] {
        let opened = window_with(cx, (width, 700.0), &[Agent::Asks, Agent::Works, Agent::Done]);
        open(cx, &opened, ViewMode::Board);
        let at_rest = boxes(cx, &opened);
        for lane in 0..LANES {
            let well = at_rest[lane_column(lane).probe_name()];
            assert!((well[2] - lane_w).abs() < 0.5 && well[2] >= TRAY_MIN, "{width}: lane {lane} is {} wide, not {lane_w}", well[2]);
            assert!((well[0] - (PANEL_PAD + lane as f32 * (lane_w + TRAY_GAP))).abs() < 0.5, "{width}: lane {lane} begins at {}", well[0]);
        }
        assert!(!at_rest.contains_key("overview-col-review-ready") && !at_rest.contains_key("overview-head-review-ready"), "Review is no lane");
        assert_eq!(most_sideways(width), 0.0, "{width}: nowhere to go sideways");
    }
}

#[gpui_kit::test]
fn the_keys_go_across_the_lanes_and_the_card_they_come_to_is_in_sight_in_its_lane(cx: &mut TestAppContext) {
    // Nine agents ask (a lane longer than the window), two work, and two are done and seen.
    let mut agents = vec![Agent::Asks; 9];
    agents.extend([Agent::Works, Agent::Works, Agent::Done, Agent::Done]);
    let opened = window_with(cx, (1440.0, 700.0), &agents);
    open(cx, &opened, ViewMode::Board);
    let at_rest = boxes(cx, &opened);
    let (needs, running, done) = (lane_column(0).probe_name(), lane_column(1).probe_name(), lane_column(2).probe_name());
    assert!(at_rest[needs][3] > at_rest[running][3] + 100.0, "the first lane holds more than the window: {:?}", at_rest[needs]);
    // Down through the first lane to its last card: the lane brings each into sight, and the others stay.
    for _ in 0..8 {
        press(cx, &opened, "down");
    }
    let there = boxes(cx, &opened);
    assert!(inside(there["overview-card-8"], there[needs]), "the ninth card of the first lane is in its well: {:?} in {:?}", there["overview-card-8"], there[needs]);
    let there_scrolled = lane_scrolled(cx, &opened, 0);
    assert!(there_scrolled > 100.0, "the first lane went down to it");
    assert_eq!((lane_scrolled(cx, &opened, 1), lane_scrolled(cx, &opened, 2)), (0.0, 0.0), "and no other lane moved");
    assert_eq!(page_scrolled(cx, &opened), 0.0);
    // Right: to the second lane at the row it is on, or its last card (it has two): tab 10.
    press(cx, &opened, "right");
    let across = boxes(cx, &opened);
    assert!(inside(across["overview-card-10"], across[running]), "the card the keys came to is in the second lane's well: {:?} in {:?}", across["overview-card-10"], across[running]);
    // Right again: to the third lane, its last card (tab 12).
    press(cx, &opened, "right");
    let third = boxes(cx, &opened);
    assert!(inside(third["overview-card-12"], third[done]), "{:?} in {:?}", third["overview-card-12"], third[done]);
    // And right once more goes round to the first lane at the row it is on (row 1, tab 1): the lane comes back up to it, from where it was
    // scrolled to its end.
    press(cx, &opened, "right");
    let round = boxes(cx, &opened);
    assert!(inside(round["overview-card-1"], round[needs]), "{:?} in {:?}", round["overview-card-1"], round[needs]);
    assert!(lane_scrolled(cx, &opened, 0) < there_scrolled, "the first lane came back up");
    // Up to the first card: the lane is at its top.
    press(cx, &opened, "up");
    let back = boxes(cx, &opened);
    assert!(inside(back["overview-card-0"], back[needs]), "the first card is in sight: {:?} in {:?}", back["overview-card-0"], back[needs]);
    assert!(lane_scrolled(cx, &opened, 0) < 1.0, "the first lane is at its top again");
}

#[gpui_kit::test]
fn the_cards_of_a_lane_are_one_below_the_other_with_a_gap_and_no_card_overlaps_the_next(cx: &mut TestAppContext) {
    let opened = window_with(cx, (1440.0, 900.0), &[Agent::Works, Agent::Works, Agent::Works, Agent::Works]);
    open(cx, &opened, ViewMode::Board);
    let at_rest = boxes(cx, &opened);
    let well = at_rest[lane_column(1).probe_name()];
    let cards: Vec<[f32; 4]> = (0..4).map(|ix| at_rest[&format!("overview-card-{ix}")]).collect();
    for pair in cards.windows(2) {
        assert!((pair[1][1] - (pair[0][1] + pair[0][3]) - CARD_GAP_Y).abs() < 0.5, "a gap of {CARD_GAP_Y} between cards: {pair:?}");
    }
    assert!((cards[0][1] - well[1] - CARD_GAP_Y).abs() < 0.5, "the first card begins a gap under the head: {:?} in {well:?}", cards[0]);
    assert!(cards.iter().all(|card| (card[3] - REST_H).abs() < 0.5), "a card at rest is {REST_H} high: {cards:?}");
}
