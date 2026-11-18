//! Each helper in the opened list of an agent's card has its own Open (`build159_one_agent_row`, item 2). A helper that the agent reported has no pane of its own, so the
//! arrow shows the pane of its manager, where its helpers are told of, as the card's own Open does. MENDED to the new fact (his A991g): the helpers are the rows of the one
//! list that the folded row `2 helpers` opens (`rail-kid-N`, `rail-kid-open-N`), they were the block `Agents` (`rail-helper-N`), and they are as tall as the card's model
//! counts them (`rail::KID_ROW`, it was `rail::HELPER`), so the window is as tall as what is drawn.

use super::*;
use crate::wire::Subagent;

fn helper(id: &str, name: &str, task: Option<&str>, activity: Option<&str>, done: bool) -> Subagent {
    Subagent { id: id.into(), name: name.into(), task: task.map(str::to_string), activity: activity.map(str::to_string), done }
}

#[gpui_kit::test]
fn a_helper_row_has_open(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let mut lead = agent(1, Look::Working);
    lead.subagents = vec![
        helper("a0", "Explore", Some("Find where the card is drawn"), None, false),
        helper("a1", "Review", None, Some("Read src/rail.rs"), true),
    ];
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents: vec![lead.clone()],
        card: None,
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let events: Rc<RefCell<Vec<RailEvent>>> = Rc::new(RefCell::new(Vec::new()));
    let card_handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &RailEvent, _| events.borrow_mut().push(event.clone())).detach();
        let (card, _) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx)))
            .expect("a window");
        card
    });
    // The list is opened by a press on the folded row; the card counts it opened.
    assert!(rail::toggle_expanded(&lead.key));
    let card = plain_card(lead.clone());
    state.update(cx, |state, cx| {
        state.card = Some(card.clone());
        cx.notify();
    });
    cx.update_window(card_handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(window, cx, &["rail-kids-toggle", "rail-kid-1", "rail-kid-open-1", "rail-kid-2", "rail-kid-open-2"]);
        // Each helper is a row of the height the card counts, with its own Open at the right end of it, inside it and on its middle.
        for n in [1, 2] {
            let (row, open) = (seen.of(&format!("rail-kid-{n}")), seen.of(&format!("rail-kid-open-{n}")));
            assert!(is(row[3], rail::KID_ROW), "row {n} is as tall as the card counts it: {row:?}");
            assert!(open[0] >= row[0] && open[0] + open[2] <= row[0] + row[2] + 0.5, "Open {n} is inside its row: {open:?} in {row:?}");
            assert!(is(open[1] + open[3] / 2.0 - (row[1] + row[3] / 2.0), 0.0), "and on its middle: {open:?} in {row:?}");
            assert!(is(row[0] + row[2] - (open[0] + open[2]), 0.0), "and at its right end: {open:?} in {row:?}");
        }
        let (first, second) = (seen.of("rail-kid-1"), seen.of("rail-kid-2"));
        assert!(is(second[1] - first[1], rail::KID_ROW), "a row stands under a row: {first:?} then {second:?}");
        // The first stands under the folded row that opened the list, and the old block of helpers is not there.
        assert!(seen.of("rail-kids-toggle")[1] < first[1], "{:?} over {first:?}", seen.of("rail-kids-toggle"));
        assert!(!seen.has("rail-helper-1") && !seen.has("rail-helper-open-1"), "{:?}", seen.0.keys().collect::<Vec<_>>());
        // What was counted is what was drawn: the body is as tall as its blocks say.
        let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
        assert!(is(seen.of("rail-card-body")[3], rail::body_height(&blocks, &card)), "{:?}", seen.of("rail-card-body"));
        events.borrow_mut().clear();
        click(window, cx, "rail-kid-open-2");
    })
    .unwrap();
    assert!(events.borrow().iter().any(|event| matches!(event, RailEvent::Reveal(key) if *key == (None, 1))), "Open shows the manager's pane: {:?}", events.borrow());
    rail::clear_slot_controls();
}
