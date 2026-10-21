//! What a family cost (`build11_family_cost`), as the window has it for the Board and for the bar over a Thread's field: the sum of what the
//! Threads of one Manager's family said their sessions cost, at the right end of the foot of the Manager's card (`| cost $1.20` in the dump
//! of the foot) and in the data of the bar (`Workspace::chat_family`). A helper that tells no cost makes the sum `at least`, one that tells
//! another currency than dollars is one that did not tell, a family that tells none and a Manager that began no one say nothing, two families
//! in a window each have their own, and what a closed pane told is not in the sum. The windows are of GPUI's test platform: a Thread is a
//! pane that was told a conversation, an agent in a Terminal a pane that says how it stands (no program starts).

use super::*;
use crate::chat::{Cost, Event};
use crate::workspace::door_tests::tab_of;
use gpui_kit::test::TestWindowExt as _;
use std::collections::BTreeMap;

/// The window that holds the three lanes of the Board wide, and the one that holds them at their least (`TRAY_MIN`). Both are tall enough
/// for every card of the world below to be drawn, so that the names of all of them are known.
const WIDE: (f32, f32) = (1440.0, 2600.0);
const NARROW: (f32, f32) = (700.0, 2600.0);

/// How one helper of a family stands: a Thread that said what its session cost (an amount and its currency), a Thread that said its tokens
/// and no cost (as Codex does), or an agent in a Terminal, which tells no cost at all.
#[derive(Clone, Copy)]
enum Helper {
    Thread(Option<(f64, &'static str)>),
    InTerminal,
}
use Helper::{InTerminal, Thread};

/// What the program of a Thread tells once it is up and has said what its session cost so far. A Thread keeps what it was told under its
/// session, its pane and its folder for the whole test process: each pane here has its own, so these tests do not read each other's words.
fn told(pane: PaneId, cost: Option<(f64, &str)>) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/family-cost/{pane}"), ready: true, session: Some(format!("family-cost-{pane}")) },
        Event::Usage { used: 14_000, size: 200_000, cost: cost.map(|(amount, currency)| Cost { amount, currency: currency.into() }) },
    ]
}

/// A tab of the Thread `pane`, called `name`, that has said what its session cost.
fn thread_tab(ws: &mut Workspace, pane: PaneId, name: &str, cost: Option<(f64, &str)>, window: &mut Window, cx: &mut Context<Workspace>) {
    tab_of(ws, &[pane], name, window, cx);
    let terminal = ws.panes[&pane].terminal.clone();
    terminal.update(cx, |terminal, cx| terminal.hears(&told(pane, cost), cx));
}

/// A family in the window: the Manager `head` (a Thread that said `said`) and the helpers it began, each a tab of its own. Who began whom is
/// what the server records, as it is for the panes a Manager started.
fn family(ws: &mut Workspace, head: (PaneId, &str, Option<(f64, &str)>), helpers: &[(PaneId, &str, Helper)], window: &mut Window, cx: &mut Context<Workspace>) {
    thread_tab(ws, head.0, head.1, head.2, window, cx);
    ws.session.set_manager(head.0, true);
    for &(pane, name, helper) in helpers {
        match helper {
            Thread(said) => thread_tab(ws, pane, name, said, window, cx),
            InTerminal => {
                let info = pane_info(pane, "claude", Some(status_of(AgentState::Working, "Working", name, 1)));
                attach_tab(ws, &info, Some(name), window, cx);
            }
        }
        ws.session.set_parent_pane(pane, head.0);
    }
}

/// A window `size` big with five families in it, whose Managers are the tabs 0, 4, 8, 10 and 11 (a Manager is a multiple of ten as a pane,
/// and its helpers follow it):
/// - 10, all four tell: 0.45 + 0.31 + 0.12 + 0.32 = $1.20;
/// - 20, a Terminal agent and a Thread that said tokens only do not tell: at least 0.28 + 0.19 = $0.47;
/// - 30, none tells (a Terminal agent is the only helper);
/// - 40, began no one;
/// - 50, one helper tells in euros, which is not told: at least 0.40 + 0.10 = $0.50.
fn world(cx: &mut TestAppContext, size: (f32, f32)) -> Opened {
    let (width, height) = size;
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
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                let usd = |amount| Thread(Some((amount, "USD")));
                family(&mut ws, (10, "release lead", Some((0.45, "USD"))), &[(11, "builder", usd(0.31)), (12, "reviewer", usd(0.12)), (13, "fixer", usd(0.32))], window, cx);
                family(&mut ws, (20, "docs lead", Some((0.28, "USD"))), &[(21, "writer", usd(0.19)), (22, "scout", InTerminal), (23, "counter", Thread(None))], window, cx);
                family(&mut ws, (30, "quiet lead", None), &[(31, "shell hand", InTerminal)], window, cx);
                family(&mut ws, (40, "solo lead", Some((0.52, "USD"))), &[], window, cx);
                family(&mut ws, (50, "money lead", Some((0.40, "USD"))), &[(51, "euro", Thread(Some((0.30, "EUR")))), (52, "dollar", usd(0.10))], window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, view)
}

/// What the overview says of itself, as a script reads it.
fn dump(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> String {
    workspace.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    })
}

/// The line `      foot: ...` of each card of the dump, by the number of the card (the tab's place).
fn foots_of(dump: &str) -> BTreeMap<usize, String> {
    let mut card = None;
    let mut found = BTreeMap::new();
    for line in dump.lines() {
        if let Some(rest) = line.trim_start_matches([' ', '>']).strip_prefix("card ") {
            card = rest.split(':').next().and_then(|number| number.trim().parse::<usize>().ok());
        }
        if let (Some(words), Some(ix)) = (line.trim_start().strip_prefix("foot: "), card) {
            found.insert(ix, words.to_string());
        }
    }
    found
}

/// What the bar over the field of the Thread in `pane` is given: the sum in words, and the tip that says who told what.
fn bar_of(cx: &mut TestAppContext, (_, _, workspace): &Opened, pane: PaneId) -> (Option<String>, Option<(String, String)>) {
    workspace.update(cx, |ws, cx| {
        let bar = ws.chat_family(pane, cx);
        (bar.cost.words(), bar.cost.tip())
    })
}

/// The Board of the window, opened.
fn on_the_board(cx: &mut TestAppContext, size: (f32, f32)) -> Opened {
    let opened = world(cx, size);
    open(cx, &opened, ViewMode::Board);
    opened
}

#[gpui_kit::test]
fn the_card_of_a_manager_and_the_bar_say_one_sum_when_every_agent_of_the_family_tells(cx: &mut TestAppContext) {
    let opened = on_the_board(cx, WIDE);
    let foots = foots_of(&dump(cx, &opened));
    assert!(foots[&0].ends_with(" | cost $1.20"), "the card of a Manager whose three helpers told, after its words: {foots:?}");
    // Each helper's own card says nothing of the sum: it is of the family, and the head's.
    for helper in 1..=3 {
        assert!(!foots[&helper].contains("cost"), "the card of a helper has no sum: {}", foots[&helper]);
    }
    let (words, tip) = bar_of(cx, &opened, 10);
    assert_eq!(words.as_deref(), Some("$1.20"), "the bar over the Manager's field is given the same sum");
    let (title, who) = tip.expect("a sum has a tip");
    assert_eq!(title, "Of the agents open now");
    assert_eq!(who, "release lead $0.45 \u{b7} builder $0.31 \u{b7} reviewer $0.12 \u{b7} fixer $0.32", "who told what, in the order of the panes");
}

#[gpui_kit::test]
fn a_family_in_which_some_do_not_tell_says_at_least_and_the_tip_names_each_that_did_not(cx: &mut TestAppContext) {
    let opened = on_the_board(cx, WIDE);
    let foots = foots_of(&dump(cx, &opened));
    // A Terminal agent and a Thread that said tokens and no cost: the family cost at least what the two others said.
    assert!(foots[&4].ends_with(" | cost at least $0.47"), "{foots:?}");
    let (words, tip) = bar_of(cx, &opened, 20);
    assert_eq!(words.as_deref(), Some("at least $0.47"));
    assert_eq!(tip.expect("a tip").1, "docs lead $0.28 \u{b7} writer $0.19 \u{b7} scout not told \u{b7} counter not told");
    // A helper that tells in euros is one that did not tell: the dollars are never read as a price of euros, nor converted.
    assert!(foots[&11].ends_with(" | cost at least $0.50"), "{foots:?}");
    let (words, tip) = bar_of(cx, &opened, 50);
    assert_eq!(words.as_deref(), Some("at least $0.50"));
    assert_eq!(tip.expect("a tip").1, "money lead $0.40 \u{b7} euro not told \u{b7} dollar $0.10");
}

#[gpui_kit::test]
fn a_family_that_tells_nothing_and_a_manager_that_began_no_one_say_no_sum_and_never_zero_dollars(cx: &mut TestAppContext) {
    let opened = on_the_board(cx, WIDE);
    let foots = foots_of(&dump(cx, &opened));
    for (card, why) in [(8, "no agent of it told"), (9, "a helper of it"), (10, "it began no one, though its own Thread told $0.52")] {
        assert!(!foots[&card].contains("cost"), "card {card} ({why}) says no sum: {}", foots[&card]);
    }
    for pane in [30, 40] {
        let (words, tip) = bar_of(cx, &opened, pane);
        assert_eq!((words, tip), (None, None), "the bar of the Thread in pane {pane} has no sum to say");
    }
    let drawn = popover_kit::spots(cx, opened.1, "board-family-cost");
    assert_eq!(drawn.keys().collect::<Vec<_>>(), ["board-family-cost-0", "board-family-cost-11", "board-family-cost-4"], "a sum is drawn only on the cards of the families that have one: {drawn:?}");
}

#[gpui_kit::test]
fn two_families_in_one_window_each_say_their_own_sum_and_do_not_mix(cx: &mut TestAppContext) {
    let opened = on_the_board(cx, WIDE);
    let foots = foots_of(&dump(cx, &opened));
    let sums: Vec<(usize, &str)> = [0, 4, 11].into_iter().map(|card| (card, foots[&card].rsplit_once(" | cost ").map_or("-", |(_, sum)| sum))).collect();
    assert_eq!(sums, [(0, "$1.20"), (4, "at least $0.47"), (11, "at least $0.50")], "each Manager's card has the sum of its own family");
    let (all, some) = (bar_of(cx, &opened, 10).0, bar_of(cx, &opened, 20).0);
    assert_eq!((all.as_deref(), some.as_deref()), (Some("$1.20"), Some("at least $0.47")), "and so has the bar over each Manager's field");
}

#[gpui_kit::test]
fn closing_a_helper_takes_what_it_told_out_of_the_sum_and_the_last_one_takes_the_sum_away(cx: &mut TestAppContext) {
    let opened = on_the_board(cx, WIDE);
    let close = |cx: &mut TestAppContext, tab: usize| {
        opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.close_tab_at(tab, window, cx))).expect("the window is open");
    };
    // A closed tab may take the overview with it: the Board is opened again when the dump does not have the Manager's card.
    let card_of_manager = |cx: &mut TestAppContext| -> Option<String> {
        let mut said = dump(cx, &opened);
        if !said.contains("card 0:") {
            open(cx, &opened, ViewMode::Board);
            said = dump(cx, &opened);
        }
        let foots = foots_of(&said);
        let foot = foots.get(&0).unwrap_or_else(|| panic!("no foot for the card 0 in:\n{said}"));
        foot.rsplit_once(" | cost ").map(|(_, sum)| sum.to_string())
    };
    assert_eq!(card_of_manager(cx).as_deref(), Some("$1.20"));
    // The reviewer's tab: $0.12 go, $1.08 are left, on the card and in the bar.
    close(cx, 2);
    assert_eq!(card_of_manager(cx).as_deref(), Some("$1.08"));
    assert_eq!(bar_of(cx, &opened, 10).0.as_deref(), Some("$1.08"));
    // The fixer's, which stands in the place of the reviewer's now: $0.32 more.
    close(cx, 2);
    assert_eq!(card_of_manager(cx).as_deref(), Some("$0.76"));
    assert_eq!(bar_of(cx, &opened, 10).0.as_deref(), Some("$0.76"));
    // The last helper: a Manager with one agent in its family has no sum to say, though its own Thread told.
    close(cx, 1);
    assert_eq!(card_of_manager(cx), None);
    assert_eq!(bar_of(cx, &opened, 10), (None, None));
    // The other families did not move.
    assert_eq!(bar_of(cx, &opened, 20).0.as_deref(), Some("at least $0.47"));
}

#[gpui_kit::test]
fn a_helper_whose_program_ended_is_in_the_sum_while_its_pane_is_open(cx: &mut TestAppContext) {
    let opened = on_the_board(cx, WIDE);
    // The fixer's program ended (the rail has no agent for it now), its pane is still open and its Thread still says what it cost.
    opened.2.update(cx, |ws, cx| ws.panes[&13].terminal.clone().update(cx, |terminal, _| terminal.exited = Some(0)));
    assert_eq!(bar_of(cx, &opened, 10).0.as_deref(), Some("$1.20"), "the dollars it spent are spent: they go when its pane is closed");
    let foots = foots_of(&dump(cx, &opened));
    assert!(foots[&0].ends_with(" | cost $1.20"), "{foots:?}");
}

/// Where the sum of each card that has one is drawn, and where its card is: left and top edge, width and height.
fn sums_and_cards(cx: &mut TestAppContext, size: (f32, f32)) -> (BTreeMap<String, [f32; 4]>, BTreeMap<String, [f32; 4]>) {
    let opened = on_the_board(cx, size);
    let sums = popover_kit::spots(cx, opened.1, "board-family-cost");
    let cards = popover_kit::spots(cx, opened.1, "overview-card-");
    (sums, cards)
}

#[gpui_kit::test]
fn the_sum_keeps_its_place_at_the_right_end_of_the_foot_and_is_whole_when_the_lanes_are_at_their_least(cx: &mut TestAppContext) {
    let (wide_sums, wide_cards) = sums_and_cards(cx, WIDE);
    let (narrow_sums, narrow_cards) = sums_and_cards(cx, NARROW);
    assert_eq!(wide_sums.keys().collect::<Vec<_>>(), narrow_sums.keys().collect::<Vec<_>>(), "the same cards have a sum in both windows");
    assert_eq!(wide_sums.len(), 3, "{wide_sums:?}");
    for (name, wide) in &wide_sums {
        let card_of = |cards: &BTreeMap<String, [f32; 4]>| cards[&format!("overview-card-{}", name.trim_start_matches("board-family-cost-"))];
        let (narrow, wide_card, narrow_card) = (narrow_sums[name], card_of(&wide_cards), card_of(&narrow_cards));
        assert!((wide[2] - narrow[2]).abs() < 0.5, "{name}: the sum is {} wide in the wide window and {} in the narrow one: it is not cut", wide[2], narrow[2]);
        for (what, sum, card) in [("wide", *wide, wide_card), ("narrow", narrow, narrow_card)] {
            let room = card[0] + card[2] - (sum[0] + sum[2]);
            assert!(sum[0] >= card[0] && room >= 0.0, "{name} in the {what} window is {sum:?}, outside its card {card:?}");
            assert!(room <= 2.0 * CARD_PAD, "{name} in the {what} window ends {room} points before the card's edge: it is at the right end of the foot ({card:?}, {sum:?})");
        }
    }
    assert!(narrow_cards["overview-card-0"][2] < wide_cards["overview-card-0"][2] - 100.0, "the narrow window's card is much narrower: {narrow_cards:?} against {wide_cards:?}");
}

#[gpui_kit::test]
fn pointing_at_the_sum_on_the_board_opens_the_tip_that_says_who_told_what(cx: &mut TestAppContext) {
    let opened = on_the_board(cx, WIDE);
    let chip = popover_kit::spots(cx, opened.1, "board-family-cost-0")["board-family-cost-0"];
    let point = |cx: &mut TestAppContext, (x, y): (f32, f32)| {
        cx.update_window(opened.1, |_, window, cx| {
            let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
            window.dispatch_event(
                gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
                cx,
            );
            window.render_frame(cx);
        })
        .expect("the window is open");
    };
    point(cx, (chip[0] + chip[2] / 2.0, chip[1] + chip[3] / 2.0));
    let rest = std::time::Duration::from_millis(1500);
    cx.executor().advance_clock(rest);
    crate::widgets::advance_clock(rest);
    cx.run_until_parked();
    let tip = popover_kit::spots(cx, opened.1, "tooltip").get("tooltip").copied();
    point(cx, (1.0, 1.0));
    let tip = tip.expect("a tip comes up when the pointer rests on the sum");
    assert!(tip[3] > 30.0, "a title and a line of who told what: {tip:?} for the sum at {chip:?}");
}
