//! The tile has ONE dot and the card says an agent's helpers ONCE (his A991g, design A). The tile of an agent that had helpers showed a big dot and up to three small
//! dots, one for each pane it began; its card said it three times (a line `Started 1 subagent`, a block `Agents · 1 done` with a row for each helper, and a line
//! `2 panes`). The helpers it told of (subagents) and the panes it began stand in the card as ONE folded row (`3 helpers done`) that opens ONE list of rows of one
//! look, each with its state word and the arrow that opens it. The scene is what the agent's hooks say of OpenCode that asked a helper about the weather.

use super::*;
use crate::activity::{Doing, Tally};
use crate::wire::Subagent;

fn helper(name: &str, done: bool) -> Subagent {
    Subagent { id: name.into(), name: name.into(), task: None, activity: None, done }
}

/// The agents `kids` panes begun by the one agent (pane 1: OpenCode, done, with the subagent `general`, done, that it told of), and its card. The turn
/// started one subagent and the agent said what the helper answered.
fn scene(kids: &[Look]) -> (Vec<Agent>, Card) {
    rail::clear_slot_controls();
    let mut agents = vec![agent(1, Look::Done)];
    agents[0].name = "OpenCode".to_string();
    agents[0].task = Some("ask a helper what the weather is".to_string());
    agents[0].subagents = vec![helper("general", true)];
    for (at, look) in kids.iter().enumerate() {
        let pane = 2 + at as u32;
        let mut kid = agent(pane, *look);
        kid.seat = Some(format!("Pane {pane}"));
        agents.push(kid);
        rail::set_parent(&(None, pane), Some((None, 1)));
    }
    rail::set_family(&agents);
    rail::set_last_reply(&(None, 1), Some("The helper says it is nine degrees and cloudy".to_string()));
    rail::set_doing(&(None, 1), Some((Doing { tally: Tally::of_kinds(&["subagent"]), ..Doing::default() }, 0)));
    let card = plain_card(agents[0].clone());
    (agents, card)
}

/// A card window for `card`, with what it sends heard.
fn open_card(cx: &mut gpui_kit::TestAppContext, agents: &[Agent], card: &Card) -> (AnyWindowHandle, Rc<RefCell<Vec<RailEvent>>>) {
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents: agents.to_vec(),
        card: Some(card.clone()),
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let events: Rc<RefCell<Vec<RailEvent>>> = Rc::new(RefCell::new(Vec::new()));
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &RailEvent, _| events.borrow_mut().push(event.clone())).detach();
        let (card, _) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx)))
            .expect("a window");
        card
    });
    (handle, events)
}

/// The card drawn at the height it counts, with the body checked to be as tall as its blocks say, and what was drawn of `wanted`.
fn draw(cx: &mut gpui_kit::TestAppContext, handle: AnyWindowHandle, card: &Card, wanted: &[&str]) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let mut all = vec!["rail-card-body"];
        all.extend_from_slice(wanted);
        let seen = drawn(window, cx, &all);
        let blocks = rail::blocks_of(card, rail::limits_told(&card.agent));
        assert!(is(seen.of("rail-card-body")[3], rail::body_height(&blocks, card)), "counted as drawn: {:?}", seen.of("rail-card-body"));
        seen
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_tile_of_an_agent_with_helpers_has_its_one_dot_and_no_small_ones(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    let _turn = one_at_a_time();
    // The scene: one subagent and two panes, all done.
    let (agents, _) = scene(&[Look::Done, Look::Done]);
    let heads = rail::heads(&agents);
    assert_eq!(heads.len(), 1, "the two panes stand under the agent and have no slot of their own");
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents: agents.clone(),
        card: None,
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let pill = cx.update(|cx| {
        gpui_kit::init(cx);
        let (pill, _) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|cx| Pill::new(state.clone(), cx))).expect("a window");
        pill
    });
    // The frame of the tile is what it is for one agent: the one slot of the pill, and no more room taken by what stands under it.
    assert_eq!(rail::rail_size(1), (62.0, 72.0));
    cx.update_window(pill, |_, window, cx| {
        let (w, h) = rail::rail_size(heads.len());
        window.resize(gpui_kit::size(px(w as f32), px(h as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        window.render_frame(cx);
        let seen = drawn(window, cx, &["rail-slot-1"]);
        assert!(!seen.has("rail-slot-2"), "{:?}", seen.0.keys().collect::<Vec<_>>());
        assert!(is(seen.of("rail-slot-1")[3], DOT), "the slot is the tile and its square: {:?}", seen.of("rail-slot-1"));
        // The small dots lay along the rim of the tile and were named `rail-slot-0-dot-N`: there is none, for the pane or for the helper.
        let small: Vec<&String> = seen.0.keys().filter(|name| name.contains("-dot-")).collect();
        assert!(small.is_empty(), "no small dot on the tile: {small:?}");
    })
    .unwrap();
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_card_says_its_helpers_once_in_one_folded_row_and_a_press_lists_all_of_them(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let (agents, card) = scene(&[Look::Done, Look::Done]);
    let (handle, events) = open_card(cx, &agents, &card);
    // What the card says: what it was asked, what it answered and the one row. No line `Started 1 subagent` (the turn started one) and no block `Agents · 1 done`.
    assert_eq!(rail::blocks_of(&card, false).iter().map(rail::Block::name).collect::<Vec<_>>(), ["task", "said", "kids"]);
    let kin = rail::kin_of(&card.agent);
    assert_eq!(rail::kids_words(&kin), "3 helpers done");

    let seen = draw(cx, handle, &card, &["rail-kids-toggle", "rail-kids-toggle-words", "rail-kids-toggle-chevron"]);
    assert!(is(seen.of("rail-kids-toggle")[3], rail::ACTIVITY), "{:?}", seen.of("rail-kids-toggle"));
    for gone in ["rail-card-activity", "rail-card-activity-words", "rail-helper-1", "rail-helper-open-1", "rail-kid-1"] {
        assert!(!seen.has(gone), "{gone} is not on the card: {:?}", seen.0.keys().collect::<Vec<_>>());
    }
    let folded = seen.of("rail-card-body")[3];

    // A press on the row opens ONE list of the three: the subagent first, then the two panes, each a row of the one height under the row.
    events.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| click(window, cx, "rail-kids-toggle")).unwrap();
    assert!(rail::is_expanded(&(None, 1)));
    assert!(events.borrow().iter().any(|event| matches!(event, RailEvent::Step(0))), "the card is taller: {:?}", events.borrow());
    let rows: Vec<String> = (1..=3).flat_map(|n| ["", "-word", "-open"].map(|part| format!("rail-kid{part}-{n}"))).collect();
    let seen = draw(cx, handle, &card, &rows.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(!seen.has("rail-kid-4"), "three rows for three: {:?}", seen.0.keys().collect::<Vec<_>>());
    assert!(seen.of("rail-card-body")[3] > folded, "the open list makes the card taller");
    let line = seen.of("rail-kids-toggle");
    assert!(is(seen.of("rail-kid-1")[1] - line[1], rail::ACTIVITY), "the list hangs from the row: {line:?} {:?}", seen.of("rail-kid-1"));
    for n in 1..=3 {
        let (row, word, open) = (seen.of(&format!("rail-kid-{n}")), seen.of(&format!("rail-kid-word-{n}")), seen.of(&format!("rail-kid-open-{n}")));
        assert!(is(row[3], rail::KID_ROW), "row {n} is as tall as the card counts it: {row:?}");
        if n > 1 {
            assert!(is(row[1] - seen.of(&format!("rail-kid-{}", n - 1))[1], rail::KID_ROW), "row {n} stands under the row above it");
        }
        // Each keeps its state word and the arrow that opens it: the word inside the row and before the arrow, the arrow at the right end of the row on its middle.
        assert!(word[0] >= row[0] && right(word) <= open[0] + 0.5, "row {n}: the word is before the arrow: {word:?} {open:?}");
        assert!(open[0] >= row[0] && is(right(row) - right(open), 0.0), "row {n}: the arrow is at the right end: {open:?} in {row:?}");
        assert!(is(open[1] + open[3] / 2.0 - (row[1] + row[3] / 2.0), 0.0), "row {n}: and on its middle: {open:?} in {row:?}");
        assert!(word[1] >= row[1] && bottom(word) <= bottom(row) + 0.5, "row {n}: {word:?} in {row:?}");
    }
    // And the words of the three rows are the states' own.
    assert_eq!(kin.iter().map(rail::Kin::word).collect::<Vec<_>>(), ["Done", "Done", "Done"]);

    // The arrow of the subagent's row shows the pane of its manager, where its helpers are told of; the arrow of a pane's row shows that pane; and neither is a
    // press on the row.
    for (name, key) in [("rail-kid-open-1", (None, 1)), ("rail-kid-open-2", (None, 2)), ("rail-kid-open-3", (None, 3))] {
        events.borrow_mut().clear();
        cx.update_window(handle, |_, window, cx| click(window, cx, name)).unwrap();
        assert!(events.borrow().iter().any(|event| matches!(event, RailEvent::Reveal(shown) if *shown == key)), "{name}: {:?}", events.borrow());
        assert!(!events.borrow().iter().any(|event| matches!(event, RailEvent::Pick(_))), "{name} is no press on its row: {:?}", events.borrow());
    }
    // A press on the row of a pane opens that pane's card, as it did; a subagent has no card of its own to open.
    events.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| click(window, cx, "rail-kid-2")).unwrap();
    assert!(events.borrow().iter().any(|event| matches!(event, RailEvent::Pick(key) if *key == (None, 2))), "{:?}", events.borrow());
    events.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| click(window, cx, "rail-kid-1")).unwrap();
    assert!(!events.borrow().iter().any(|event| matches!(event, RailEvent::Pick(_) | RailEvent::Reveal(_))), "{:?}", events.borrow());

    // A press on the row again folds the list.
    cx.update_window(handle, |_, window, cx| click(window, cx, "rail-kids-toggle")).unwrap();
    assert!(!rail::is_expanded(&(None, 1)));
    let seen = draw(cx, handle, &card, &["rail-kids-toggle"]);
    assert!(!seen.has("rail-kid-1") && is(seen.of("rail-card-body")[3], f64::from(folded)), "folded again: {:?}", seen.of("rail-card-body"));
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_list_shows_the_first_five_and_a_row_that_says_how_many_are_left(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    // The subagent and six panes, of which one asks and one is at work: seven, and the list has room for five.
    let (agents, card) = scene(&[Look::Done, Look::Done, Look::Waiting, Look::Done, Look::Working, Look::Done]);
    let (handle, _events) = open_card(cx, &agents, &card);
    assert_eq!(rail::kids_words(&rail::kin_of(&card.agent)), "7 helpers \u{b7} 1 needs you");
    // Open it by the press a person makes.
    draw(cx, handle, &card, &["rail-kids-toggle"]);
    cx.update_window(handle, |_, window, cx| click(window, cx, "rail-kids-toggle")).unwrap();
    let seen = draw(cx, handle, &card, &["rail-kid-1", "rail-kid-5", "rail-kids-more"]);
    assert!(!seen.has("rail-kid-6"), "five rows: {:?}", seen.0.keys().collect::<Vec<_>>());
    // The row that counts the others is as tall as a row of the list, under the last of them.
    let (last, more) = (seen.of("rail-kid-5"), seen.of("rail-kids-more"));
    assert!(is(more[3], rail::KID_ROW) && is(more[1] - last[1], rail::KID_ROW), "{last:?} {more:?}");
    // The one that asks is among the five, and so is the one at work; the subagent that is done and began first is too, as the rows keep the order they began in.
    let kin = rail::kin_of(&card.agent);
    let (listed, left) = rail::kin_listed(&kin);
    let titles: Vec<&str> = listed.iter().map(|one| one.title()).collect();
    assert_eq!(left, 2);
    assert!(titles.contains(&"Pane 4") && titles.contains(&"Pane 6") && titles[0] == "general", "{titles:?}");
    rail::clear_slot_controls();
}
