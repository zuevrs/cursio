//! Each helper in the card of an agent has its own Open (`build159_one_agent_row`, item 2). A helper that the agent reported has no pane of its own, so the
//! word shows the pane of its manager, where its helpers are told of, as the card's own Open does. The rows are the one row of an agent's panel (`agent_row`)
//! and as tall as the card's model counts them (`rail::HELPER`), so the window is as tall as what is drawn.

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
    let card = plain_card(lead.clone());
    state.update(cx, |state, cx| {
        state.card = Some(card.clone());
        cx.notify();
    });
    cx.update_window(card_handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(window, cx, &["rail-helper-1", "rail-helper-open-1", "rail-helper-2", "rail-helper-open-2"]);
        // Each helper is a row of the height the card counts, with its own Open at the right end of it, inside it and on its middle.
        for n in [1, 2] {
            let (row, open) = (seen.of(&format!("rail-helper-{n}")), seen.of(&format!("rail-helper-open-{n}")));
            assert!(is(row[3], rail::HELPER), "row {n} is as tall as the card counts it: {row:?}");
            assert!(open[0] >= row[0] && open[0] + open[2] <= row[0] + row[2] + 0.5, "Open {n} is inside its row: {open:?} in {row:?}");
            assert!(is(open[1] + open[3] / 2.0 - (row[1] + row[3] / 2.0), 0.0), "and on its middle: {open:?} in {row:?}");
            assert!(is(row[0] + row[2] - (open[0] + open[2]), 0.0), "and at its right end: {open:?} in {row:?}");
        }
        let (first, second) = (seen.of("rail-helper-1"), seen.of("rail-helper-2"));
        assert!(is(second[1] - first[1], rail::HELPER), "a row stands under a row: {first:?} then {second:?}");
        // What was counted is what was drawn: the body is as tall as its blocks say.
        let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
        assert!(is(seen.of("rail-card-body")[3], rail::body_height(&blocks, &card)), "{:?}", seen.of("rail-card-body"));
        events.borrow_mut().clear();
        click(window, cx, "rail-helper-open-2");
    })
    .unwrap();
    assert!(events.borrow().iter().any(|event| matches!(event, RailEvent::Reveal(key) if *key == (None, 1))), "Open shows the manager's pane: {:?}", events.borrow());
    rail::clear_slot_controls();
}
