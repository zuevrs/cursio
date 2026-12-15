//! The helpers that a Manager began and that are over (`build62_family_remembered`): which rows a card has and what each says, the button that
//! brings one back and the cause that stands in its place, how high the block is and which card of a lane carries it, and the words a
//! refusal leaves on a row. The windows are of GPUI's test platform with plain panes (no program starts, no server is asked).

use super::super::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

/// What the server tells of a helper that is over: it ended `ago` seconds before it told.
fn gone(id: u64, name: &str, how: End, ago: u64) -> Closed {
    Closed {
        id,
        name: name.to_string(),
        agent: Some("Claude Code".to_string()),
        how,
        at: 1_000,
        told_at: 1_000 + ago,
        said: Some("tests pass".to_string()),
        folder: Some("/work/app/wt".to_string()),
        way: Some(format!("claude --resume sess-{id}\r")),
        no_way: None,
    }
}

/// The same with no way back, for this reason.
fn lost(id: u64, name: &str, how: End, ago: u64, why: NoWay) -> Closed {
    Closed { way: None, no_way: Some(why), ..gone(id, name, how, ago) }
}

/// The row of a helper, as the block says it when nothing was pressed.
fn plain(closed: &Closed) -> Row {
    row_of(1, closed, None, false)
}

#[test]
fn how_a_helper_ended_is_said_in_one_set_of_words_and_a_helper_with_no_way_back_says_why_in_four() {
    assert_eq!([End::Done, End::Failed, End::Closed, End::Lost].map(outcome), ["Done", "Failed", "Closed", "Lost when Cursio restarted"]);
    let why = [NoWay::Agent, NoWay::Session, NoWay::Resume];
    assert_eq!(why.map(cause), ["Not a known agent", "Never said its session", "Agent cannot be resumed"]);
    for one in why {
        assert_eq!(cause(one).split_whitespace().count(), 4, "{one:?}: the cause is four words: {}", cause(one));
    }
    assert_eq!(more_words(1), "and 1 more");
    assert_eq!(more_words(12), "and 12 more");
}

#[test]
fn a_row_says_the_name_the_agent_how_it_ended_and_how_long_ago() {
    let said = |name: &str, agent: Option<&str>, how, ago| {
        let mut closed = gone(1, name, how, ago);
        closed.agent = agent.map(str::to_string);
        let row = plain(&closed);
        (row.title, row.words)
    };
    let pair = |title: &str, words: &str| (title.to_string(), words.to_string());
    assert_eq!(said("builder", Some("Claude Code"), End::Done, 300), pair("builder", "Claude Code \u{b7} Done 5m ago"));
    assert_eq!(said("builder", Some("Codex"), End::Failed, 5), pair("builder", "Codex \u{b7} Failed just now"));
    assert_eq!(said("builder", Some("Codex"), End::Closed, 90_000), pair("builder", "Codex \u{b7} Closed yesterday"));
    assert_eq!(said("builder", Some("Codex"), End::Lost, 7_300), pair("builder", "Codex \u{b7} Lost when Cursio restarted 2h ago"));
    assert_eq!(said("builder", None, End::Done, 300), pair("builder", "Done 5m ago"), "no agent to name: only how it ended");
    // A helper that had no name is told by its agent, once; with neither it is a Helper.
    assert_eq!(said("", Some("Codex"), End::Done, 300), pair("Codex", "Done 5m ago"));
    assert_eq!(said("  ", None, End::Done, 300), pair("Worker", "Done 5m ago"));
    // A name that was typed with spaces round it is the name.
    assert_eq!(said(" builder ", Some("Codex"), End::Done, 300).0, "builder");
}

#[test]
fn a_row_has_a_way_back_or_the_words_that_say_why_it_has_none() {
    let mut closed = gone(1, "a", End::Done, 300);
    assert_eq!(plain(&closed).way, Ok(()));
    closed.way = None;
    closed.no_way = Some(NoWay::Session);
    assert_eq!(plain(&closed).way, Err("Never said its session"));
    closed.no_way = Some(NoWay::Agent);
    assert_eq!(plain(&closed).way, Err("Not a known agent"));
    // A server that said neither a line nor a reason says the cause that is true of any agent it does not know how to resume.
    closed.no_way = None;
    assert_eq!(plain(&closed).way, Err("Agent cannot be resumed"));
    // What is pressed and what was refused ride on the row, whatever the way.
    let row = row_of(31, &closed, Some("Not brought back: x".to_string()), true);
    assert_eq!((row.manager, row.id, row.waiting), (31, 1, true));
    assert_eq!(row.note.as_deref(), Some("Not brought back: x"));
}

#[test]
fn a_block_keeps_the_newest_six_in_the_order_given_and_counts_the_rest_and_there_is_none_for_none() {
    let rows = |count: u64| (0..count).map(|n| plain(&gone(n, &format!("h{n}"), End::Done, 60 * (n + 1)))).collect::<Vec<_>>();
    assert_eq!(Block::of(0, rows(0)), None);
    let block = Block::of(3, rows(1)).expect("one row is a block");
    assert_eq!((block.head, block.rows.len(), block.more), (3, 1, 0));
    let block = Block::of(0, rows(6)).expect("six");
    assert_eq!((block.rows.len(), block.more), (6, 0), "six are drawn whole and no line says more");
    let block = Block::of(0, rows(8)).expect("eight");
    assert_eq!((block.rows.len(), block.more), (6, 2));
    assert_eq!(block.rows.iter().map(|row| row.title.as_str()).collect::<Vec<_>>(), ["h0", "h1", "h2", "h3", "h4", "h5"], "the first six of the order given");
    let block = Block::of(0, rows(50)).expect("fifty, the most that the server tells");
    assert_eq!((block.rows.len(), block.more), (6, 44));
}

#[test]
fn an_agent_that_is_the_manager_in_two_panes_of_a_tab_gives_each_helper_one_row_and_the_newest_end_comes_first() {
    // The same session in two panes is told the same helpers twice (the second a second apart: the clocks of two lists are not one).
    let twice = vec![
        (1, vec![gone(7, "writer", End::Done, 300), gone(6, "tester", End::Failed, 4_000)]),
        (2, vec![gone(6, "tester", End::Failed, 4_001), gone(7, "writer", End::Done, 299)]),
    ];
    let rows = newest_first(twice);
    assert_eq!(rows.iter().map(|(pane, closed)| (*pane, closed.id)).collect::<Vec<_>>(), [(1, 7), (1, 6)], "one row for each, by the pane that came first");
    // Two Managers of the tab with helpers of their own: all of them, the one that ended the least time ago first.
    let own = vec![(1, vec![gone(7, "writer", End::Done, 300)]), (2, vec![gone(9, "other", End::Done, 100)])];
    assert_eq!(newest_first(own).iter().map(|(pane, closed)| (*pane, closed.id)).collect::<Vec<_>>(), [(2, 9), (1, 7)]);
    assert!(newest_first(Vec::new()).is_empty());
    assert!(newest_first(vec![(1, Vec::new())]).is_empty());
}

#[test]
fn what_a_block_says_for_a_script_is_a_line_for_each_part() {
    let mut rows: Vec<Row> = (0..8).map(|n| plain(&gone(n, &format!("h{n}"), End::Done, 60 * (n + 1)))).collect();
    rows[1] = plain(&lost(1, "h1", End::Lost, 120, NoWay::Session));
    rows[2] = row_of(1, &gone(2, "h2", End::Failed, 180), Some("Not brought back: 6 agents already; Settings, Agents".to_string()), false);
    rows[3] = row_of(1, &gone(3, "h3", End::Closed, 240), None, true);
    let block = Block::of(0, rows).expect("a block");
    assert_eq!(
        block.describe(),
        [
            "closed: 6 shown, 2 more",
            "closed 0: h0 | Claude Code \u{b7} Done 1m ago | Bring back",
            "closed 1: h1 | Claude Code \u{b7} Lost when Cursio restarted 2m ago | Never said its session",
            "closed 2: h2 | Claude Code \u{b7} Failed 3m ago | Bring back | Not brought back: 6 agents already; Settings, Agents",
            "closed 3: h3 | Claude Code \u{b7} Closed 4m ago | Bringing back\u{2026}",
            "closed 4: h4 | Claude Code \u{b7} Done 5m ago | Bring back",
            "closed 5: h5 | Claude Code \u{b7} Done 6m ago | Bring back",
            "closed more: and 2 more",
        ]
    );
}

#[test]
fn a_block_is_as_high_as_its_parts_say_and_a_row_with_a_cause_or_a_refusal_is_higher() {
    let whole = plain(&gone(1, "a", End::Done, 60));
    let no_way = plain(&lost(2, "b", End::Done, 60, NoWay::Agent));
    let refused = row_of(1, &gone(3, "c", End::Done, 60), Some("Not brought back: 6 agents already; Settings, Agents".to_string()), false);
    assert_eq!(row_h(&whole), NAME_H + WORDS_H);
    assert_eq!(row_h(&no_way), NAME_H + 2.0 * WORDS_H, "the cause is a line of its own where the button would be");
    assert_eq!(row_h(&refused), NAME_H + 3.0 * WORDS_H, "a refusal has up to two lines under the row");
    const { assert!(NAME_H >= 28.0, "the line of a row is as high as the button that stands in it") };
    let one = Block::of(0, vec![whole.clone()]).expect("one");
    assert_eq!(one.height(), OVER + LABEL_H + LABEL_GAP + row_h(&whole));
    let two = Block::of(0, vec![whole.clone(), no_way.clone()]).expect("two");
    assert_eq!(two.height(), one.height() + anatomy::ROW_GAP + row_h(&no_way), "a row more is its height and the gap between rows");
    let many = Block::of(0, (0..8).map(|_| whole.clone()).collect()).expect("eight");
    let rows = 6.0 * row_h(&whole) + 5.0 * anatomy::ROW_GAP;
    assert_eq!(many.height(), OVER + LABEL_H + LABEL_GAP + rows + anatomy::ROW_GAP + MORE_H, "six rows and the line that says how many more");
}

#[test]
fn the_last_card_of_a_family_carries_its_block_and_a_card_with_no_family_carries_its_own() {
    // Tabs 0 (a head) with 1 and 2 under it, and 3 alone.
    let laid = Laid { under: vec![None, Some(0), Some(0), None], kids: vec![vec![1, 2], vec![], vec![], vec![]], ..Laid::default() };
    assert_eq!([0, 1, 2, 3].map(|ix| carried_by(ix, &laid)), [None, None, Some(0), Some(3)]);
    assert_eq!(carried_by(9, &laid), None, "a tab that is not there carries nothing");
}

#[test]
fn the_end_of_a_family_is_found_from_any_card_of_it() {
    let laid = Laid { under: vec![None, Some(0), Some(0), None], kids: vec![vec![1, 2], vec![], vec![], vec![]], ..Laid::default() };
    assert_eq!([0, 1, 2, 3].map(|ix| family_end(ix, &laid)), [Some((0, 2)), Some((0, 2)), Some((0, 2)), Some((3, 3))], "its head and the card that carries its block");
    assert_eq!(family_end(9, &laid), None);
}

#[test]
fn a_press_by_name_takes_the_newest_row_that_a_press_of_its_button_would_be_answered_by_and_says_which() {
    let rows = vec![
        plain(&lost(5, "tester", End::Lost, 60, NoWay::Session)),
        row_of(31, &gone(6, "builder", End::Done, 120), None, true),
        row_of(31, &gone(7, "writer", End::Done, 300), None, false),
        plain(&gone(8, "checker", End::Done, 4_000)),
    ];
    let block = Block::of(0, rows).expect("a block");
    let (manager, id, said) = block.to_bring_back().expect("a row can be asked for");
    assert_eq!((manager, id), (31, 7), "not the first: that one has no way back, and the next waits for the server already");
    assert_eq!(said, format!("{} \u{b7} {}", block.rows[2].title, block.rows[2].words), "and the words that tell it apart from the others");
    let only = |rows: Vec<Row>| Block::of(0, rows).and_then(|block| block.to_bring_back());
    assert_eq!(only(vec![plain(&lost(1, "a", End::Done, 60, NoWay::Agent))]), None, "a row with no way back has no button");
    assert_eq!(only(vec![row_of(1, &gone(2, "b", End::Done, 60), None, true)]), None, "a row that waits is not asked twice");
}

#[test]
fn a_press_waits_ten_seconds_for_the_server_and_a_refusal_stays_on_its_row_for_a_minute() {
    let mut backs = Backs::default();
    let t0 = Instant::now();
    let after = |secs: u64| t0 + Duration::from_secs(secs);
    assert!(!backs.waiting(1, 7, t0));
    assert_eq!(backs.note(1, 7, t0), None);
    backs.ask(1, 7, t0);
    assert!(backs.waiting(1, 7, after(9)));
    assert!(!backs.waiting(1, 7, t0 + BACK_WAIT), "the button is itself again when the server did not answer");
    assert!(!backs.waiting(1, 8, t0) && !backs.waiting(2, 7, t0), "another row, another Manager: not waiting");
    backs.refuse(1, 7, "Not brought back: no folder".to_string(), after(1));
    assert!(!backs.waiting(1, 7, after(1)), "a refusal ends the wait");
    assert_eq!(backs.note(1, 7, after(2)), Some("Not brought back: no folder"));
    assert_eq!(backs.note(1, 7, after(1) + REFUSED_FOR), None, "the words are news for a minute");
    assert_eq!(backs.note(1, 8, after(2)), None);
    // A new press takes the old words away and waits again.
    backs.ask(1, 7, after(5));
    assert_eq!(backs.note(1, 7, after(6)), None);
    assert!(backs.waiting(1, 7, after(6)));
    // The newest words of a row are the ones that are said.
    backs.refuse(1, 7, "Not brought back: first".to_string(), after(7));
    backs.refuse(1, 7, "Not brought back: second".to_string(), after(8));
    assert_eq!(backs.note(1, 7, after(9)), Some("Not brought back: second"));
}

// ---- the Board -----------------------------------------------------------------------------------------------------------

/// A Manager (pane 1, card 0) that leads, with a helper at work under it (pane 2, card 1) when `alive` says so, and the helpers that the
/// server says are over.
fn family(cx: &mut TestAppContext, alive: bool, over: Vec<Closed>) -> Opened {
    popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let manager = pane_info(1, "claude", Some(status_of(AgentState::Working, "Leading", "Lead the release", 1)));
        attach_tab(&mut ws, &manager, Some("lead"), window, cx);
        ws.session.set_manager(1, true);
        if alive {
            let helper = pane_info(2, "claude", Some(status_of(AgentState::Working, "On it", "Do the part", 2)));
            attach_tab(&mut ws, &helper, Some("builder"), window, cx);
            ws.session.set_parent_pane(2, 1);
        }
        ws.session.set_closed_for_test(1, over);
        ws.active = 0;
        ws
    })
}

/// What `describe` says of the overview as it stands now (the overview must be open).
fn dump(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> String {
    workspace.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    })
}

/// The lines about the helpers that are over under card `ix` of a dump, as they were said.
fn closed_lines(dump: &str, ix: usize) -> Vec<String> {
    let at = dump.lines().position(|line| line.contains(&format!("card {ix}:"))).unwrap_or_else(|| panic!("no card {ix} in:\n{dump}"));
    dump.lines().skip(at + 1).take_while(|line| line.starts_with("      ")).map(str::trim).filter(|line| line.starts_with("closed")).map(str::to_string).collect()
}

#[gpui_kit::test]
fn the_helpers_that_are_over_stand_under_the_last_card_of_their_managers_family_and_a_family_with_none_says_nothing(cx: &mut TestAppContext) {
    let opened = family(cx, true, vec![gone(7, "writer", End::Done, 300), gone(6, "tester", End::Failed, 4_000)]);
    open(cx, &opened);
    let said = dump(cx, &opened);
    assert!(closed_lines(&said, 0).is_empty(), "the Manager's card is not the last of its family:\n{said}");
    assert_eq!(
        closed_lines(&said, 1),
        [
            "closed: 2 shown, 0 more",
            "closed 0: writer | Claude Code \u{b7} Done 5m ago | Bring back",
            "closed 1: tester | Claude Code \u{b7} Failed 1h ago | Bring back",
        ],
        "the last card of the family, the newest end first:\n{said}"
    );
    // A Manager that began nothing that is alive carries its own block. One window at a time: the window lock is kept for as long as the
    // first one is, and a second window would wait for it for ever (and every other window test with it).
    drop(opened);
    let alone = family(cx, false, vec![gone(7, "writer", End::Done, 300)]);
    open(cx, &alone);
    let said = dump(cx, &alone);
    assert_eq!(closed_lines(&said, 0).len(), 2, "{said}");
    // None to tell: none said, whoever the card is.
    alone.2.update(cx, |ws, _| ws.session.set_closed_for_test(1, Vec::new()));
    let said = dump(cx, &alone);
    assert!(closed_lines(&said, 0).is_empty(), "{said}");
}

#[gpui_kit::test]
fn the_row_of_the_palette_for_a_helper_that_is_over_is_the_same_from_every_card_of_its_family(cx: &mut TestAppContext) {
    let opened = family(cx, true, vec![gone(7, "writer", End::Done, 300)]);
    open(cx, &opened);
    // The block hangs under the helper's card, the last of the family, and the keys of the Board may be on the Manager's card above it: both are asked for the one helper.
    for cursor in [0, 1] {
        opened.2.update(cx, |ws, _| {
            if let Some(overview) = ws.overview.as_mut() {
                overview.cursor = cursor;
            }
        });
        let doors = opened.2.read_with(cx, |ws, cx| ws.board_doors(cx)).expect("the card is on the Board");
        assert!(doors.helper().is_some_and(|said| said.starts_with("writer")), "card {cursor}: {:?}", doors.helper());
    }
}

#[gpui_kit::test]
fn a_manager_shows_its_own_helpers_that_are_over_and_never_another_managers(cx: &mut TestAppContext) {
    let opened = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (id, name) in [(1, "lead"), (2, "other")] {
            let info = pane_info(id, "claude", Some(status_of(AgentState::Working, "Leading", "Lead", id as u64)));
            attach_tab(&mut ws, &info, Some(name), window, cx);
            ws.session.set_manager(id, true);
        }
        ws.session.set_closed_for_test(1, vec![gone(7, "writer", End::Done, 300)]);
        ws.active = 0;
        ws
    });
    open(cx, &opened);
    let said = dump(cx, &opened);
    assert_eq!(closed_lines(&said, 0).len(), 2, "the Manager that began it:\n{said}");
    assert!(closed_lines(&said, 1).is_empty(), "the other Manager has none of it:\n{said}");
}

#[gpui_kit::test]
fn the_block_is_drawn_under_its_card_with_a_button_for_each_row_that_has_a_way_back_and_none_for_the_one_that_has_not(cx: &mut TestAppContext) {
    let over = vec![gone(7, "writer", End::Done, 300), lost(6, "tester", End::Lost, 4_000, NoWay::Session)];
    let opened = family(cx, false, over);
    open(cx, &opened);
    let cards = popover_kit::spots(cx, opened.1, "overview-card-");
    let at = popover_kit::spots(cx, opened.1, "board-");
    let card = cards["overview-card-0"];
    let block = at["board-closed-0"];
    assert!(block[1] >= card[1] + card[3] - 0.5, "the block begins where the card ends: card {card:?}, block {block:?}");
    assert!((block[2] - card[2]).abs() < 0.5, "as wide as the card it is under: card {card:?}, block {block:?}");
    let rows = [at["board-closed-0-0"], at["board-closed-0-1"]];
    assert!(rows[0][1] >= block[1] && rows[0][1] + rows[0][3] <= rows[1][1] && rows[1][1] + rows[1][3] <= block[1] + block[3] + 0.5, "{rows:?} in {block:?}");
    assert!((rows[0][3] - (NAME_H + WORDS_H)).abs() < 0.5 && (rows[1][3] - (NAME_H + 2.0 * WORDS_H)).abs() < 0.5, "{rows:?}");
    let expected = OVER + LABEL_H + LABEL_GAP + (NAME_H + WORDS_H) + anatomy::ROW_GAP + (NAME_H + 2.0 * WORDS_H);
    assert!((block[3] - expected).abs() < 0.5, "the block is as high as the model says: {block:?} against {expected}");
    let button = at.get("board-bring-back-0-0").unwrap_or_else(|| panic!("the row that has a way back has the button: {:?}", at.keys().collect::<Vec<_>>()));
    assert!(button[1] >= rows[0][1] - 0.5 && button[1] + button[3] <= rows[0][1] + rows[0][3] + 0.5, "the button stands in its row: {button:?} in {:?}", rows[0]);
    assert!(button[0] + button[2] <= rows[0][0] + rows[0][2] + 0.5, "and inside its width");
    assert!(!at.contains_key("board-bring-back-0-1"), "the row with no way back has no button: {:?}", at.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_press_that_cannot_be_sent_says_so_on_its_row_and_the_servers_refusal_is_said_there_in_its_words_and_the_block_goes_when_the_helper_is_back(cx: &mut TestAppContext) {
    let opened = family(cx, false, vec![gone(7, "writer", End::Done, 300)]);
    open(cx, &opened);
    // The window of this test has no server to ask: the press says so on its row, and the button is itself again.
    popover_kit::click(cx, opened.1, "board-", "board-bring-back-0-0");
    let said = dump(cx, &opened);
    assert_eq!(
        closed_lines(&said, 0)[1],
        "closed 0: writer | Claude Code \u{b7} Done 5m ago | Bring back | Not brought back: the server is not reached, try again",
        "{said}"
    );
    // What the server refuses with is said as the Manager's own card says it: the cap and where to change it.
    opened.2.update(cx, |ws, cx| {
        ws.board_bring_back_refused(1, 7, "refused: pane 1 already started 6 agents; raise `orchestration.max_children`", cx);
    });
    let said = dump(cx, &opened);
    assert_eq!(
        closed_lines(&said, 0)[1],
        "closed 0: writer | Claude Code \u{b7} Done 5m ago | Bring back | Not brought back: 6 agents already; Settings, Agents",
        "{said}"
    );
    // A word of the server that is no cap is said as it said it.
    opened.2.update(cx, |ws, cx| ws.board_bring_back_refused(1, 7, "no such folder: /work/app/wt", cx));
    let said = dump(cx, &opened);
    assert!(closed_lines(&said, 0)[1].ends_with("| Not brought back: no such folder: /work/app/wt"), "{said}");
    // The helper is back: the server tells no row of it any more, and the block is gone with its words.
    opened.2.update(cx, |ws, _| ws.session.set_closed_for_test(1, Vec::new()));
    let said = dump(cx, &opened);
    assert!(closed_lines(&said, 0).is_empty(), "{said}");
}

#[gpui_kit::test]
fn a_row_with_no_way_back_is_not_pressed_and_a_row_that_is_waiting_is_not_asked_twice(cx: &mut TestAppContext) {
    let opened = family(cx, false, vec![lost(6, "tester", End::Lost, 4_000, NoWay::Agent), gone(7, "writer", End::Done, 300)]);
    open(cx, &opened);
    opened.2.update(cx, |ws, cx| {
        ws.board_bring_back(1, 6, cx);
        ws.board_bring_back(1, 99, cx);
    });
    let said = dump(cx, &opened);
    assert!(closed_lines(&said, 0).iter().all(|line| !line.contains("Not brought back") && !line.contains("Bringing back")), "{said}");
    // A press that waits for the server is dimmed and says so, and a second press of it changes nothing.
    opened.2.update(cx, |ws, cx| {
        if let Some(overview) = ws.overview.as_mut() {
            overview.board.backs.ask(1, 7, Instant::now());
        }
        ws.board_bring_back(1, 7, cx);
    });
    let said = dump(cx, &opened);
    assert!(closed_lines(&said, 0).iter().any(|line| line.starts_with("closed 0: writer") && line.ends_with("| Bringing back\u{2026}")), "{said}");
    assert!(closed_lines(&said, 0).iter().all(|line| !line.contains("Not brought back")), "the wait is not an error:\n{said}");
}

#[test]
fn a_row_whose_press_waits_for_a_place_has_a_line_more_that_says_how_many_starts_are_before_it_and_a_row_that_does_not_has_none() {
    let closed = gone(7, "writer", End::Done, 300);
    let queued = Row { queue: Some(3), waiting: true, ..plain(&closed) };
    assert!(row_h(&queued) > row_h(&plain(&closed)), "the line that says it waits is room of its own, not taken from another line");
    let block = Block::of(0, vec![queued]).expect("a block");
    assert!(block.describe()[1].ends_with(&format!(" | {}", waiting_words(3))), "{:?}", block.describe());
    let none = Block::of(0, vec![plain(&closed)]).expect("a block");
    assert!(none.describe()[1..].iter().all(|line| !line.contains(&waiting_words(0))), "a row that waits for no place says nothing of one: {:?}", none.describe());
    // The count is said where there is one: none before it has no number, and the number is the one that the server gave.
    assert!(waiting_words(3).contains('3') && waiting_words(12).contains("12"));
    assert!(waiting_words(0).chars().all(|letter| !letter.is_ascii_digit()), "{}", waiting_words(0));
    assert_ne!(waiting_words(1), waiting_words(2));
}

#[gpui_kit::test]
fn a_press_that_the_server_holds_for_a_place_says_so_on_its_row_is_not_asked_twice_and_the_line_goes_when_the_helper_is_made(cx: &mut TestAppContext) {
    let opened = family(cx, false, vec![gone(7, "writer", End::Done, 300), gone(6, "tester", End::Failed, 4_000)]);
    open(cx, &opened);
    let before = closed_lines(&dump(cx, &opened), 0);
    // The server holds the press of the first row for a place, with two starts of the Manager before it: that row says so and is dimmed as a press that waits for an answer is, and the other row says nothing.
    opened.2.update(cx, |ws, _| ws.session.set_back_news_for_test(1, 7, crate::wire::StartNews::Waits { ahead: 2, working: 6 }));
    let said = dump(cx, &opened);
    let waiting = closed_lines(&said, 0);
    assert!(waiting[1].ends_with(&format!(" | {}", waiting_words(2))), "{said}");
    assert!(waiting[1].contains(&Act::BringBack.said(true).to_string()), "{said}");
    assert_eq!(waiting[2], before[2], "the row of the other helper is as it was:\n{said}");
    // A second press of it changes nothing: it is not asked again, and no refusal is made of it (this window has no server to ask, which a press that was sent would say on the row).
    opened.2.update(cx, |ws, cx| ws.board_bring_back(1, 7, cx));
    assert_eq!(closed_lines(&dump(cx, &opened), 0), waiting);
    // The place came and the helper was made: the line goes with the wait.
    opened.2.update(cx, |ws, _| ws.session.set_back_news_for_test(1, 7, crate::wire::StartNews::Made { pane: 40 }));
    assert_eq!(closed_lines(&dump(cx, &opened), 0), before);
}

/// The heights of every card of every lane at rest, and what the lane that holds the card of tab 0 says of where it lies.
fn lane_numbers(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> (f32, f32) {
    workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let laid = ws.board_layout(&agents, cx);
        let lanes = lanes_of(&laid.by_col);
        let heights: f32 = ws.lane_heights(&lanes, &laid, &agents, 300.0, cx).iter().flatten().sum();
        let (_, _, _, content) = ws.lane_place(0, &lanes, &laid, &agents, 1320.0, cx).expect("card 0 is in a lane");
        (heights, content)
    })
}

#[gpui_kit::test]
fn the_card_that_carries_a_block_is_that_much_higher_at_rest_and_its_lane_that_much_longer(cx: &mut TestAppContext) {
    let opened = family(cx, false, Vec::new());
    open(cx, &opened);
    let (bare_cards, bare_lane) = lane_numbers(cx, &opened);
    opened.2.update(cx, |ws, _| ws.session.set_closed_for_test(1, vec![gone(7, "writer", End::Done, 300), gone(6, "tester", End::Failed, 4_000)]));
    let block = opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let laid = ws.board_layout(&agents, cx);
        ws.closed_block(0, &laid).expect("the card carries a block").height()
    });
    assert!(block > 0.0);
    let (cards, lane) = lane_numbers(cx, &opened);
    assert!((cards - bare_cards - block).abs() < 0.01, "the cards of the lanes are {} higher, the block is {block}", cards - bare_cards);
    assert!((lane - bare_lane - block).abs() < 0.01, "the lane is {} longer, the block is {block}", lane - bare_lane);
}
