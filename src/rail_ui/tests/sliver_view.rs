//! What the rail is at rest: the sliver against the edge, 8 points of glass and 126 tall, with ONE dot while something waits for the person (an agent that asks, or one that
//! failed and nobody has seen) and no mark for any other agent (`rail::sliver_dot`, `sliver`). Its window is the one `rail::sliver_frame` says, whatever the agents are.

use super::*;
use gpui_kit::test::TestWindowExt as _;

/// A strip at rest over `agents`, on the `side` of the screen, in the window that the sliver has.
fn at_rest(agents: Vec<Agent>, side: Side, cx: &mut gpui_kit::TestAppContext) -> AnyWindowHandle {
    let (sliver, _) = looks(screen(), side, rail::MIDDLE, &agents, None, true);
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents,
        card: None,
        side,
        tucked: true,
        peek: None,
    });
    let at = Rc::new(RefCell::new(sliver));
    cx.update(|cx| {
        gpui_kit::init(cx);
        let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let card = cx.new(|cx| CardView::new(state.clone(), window, cx));
            cx.new(|cx| Pill::new(state.clone(), cx).hosted(at.clone(), card))
        })
        .expect("a window");
        handle
    })
}

/// What the strip draws now, with the window as large as the sliver's: the glass and its dot, and whatever else is named.
fn drawn_at_rest(cx: &mut gpui_kit::TestAppContext, handle: AnyWindowHandle, wanted: &[&str]) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        let (w, h) = rail::sliver_size();
        window.resize(gpui_kit::size(px(w as f32), px(h as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        window.render_frame(cx);
        drawn(window, cx, wanted)
    })
    .unwrap()
}

#[gpui_kit::test]
fn an_agent_that_asks_puts_one_dot_on_the_sliver_and_one_that_failed_does_too(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    for side in [Side::Left, Side::Right] {
        for waits in [Look::Waiting, Look::Error] {
            rail::clear_slot_controls();
            let handle = at_rest(vec![agent(1, Look::Working), agent(2, Look::Idle), agent(3, Look::Done), agent(4, waits)], side, cx);
            let seen = drawn_at_rest(cx, handle, &["rail-sliver", "rail-sliver-dot"]);
            assert!(seen.has("rail-sliver-dot"), "{side:?} {waits:?}: something waits, so there is a dot: {:?}", seen.0.keys().collect::<Vec<_>>());
            let (tab, dot) = (seen.of("rail-sliver"), seen.of("rail-sliver-dot"));
            assert!(is(dot[2], rail::SLIVER_DOT) && is(dot[3], rail::SLIVER_DOT), "{side:?} {waits:?}: the dot is {} points: {dot:?}", rail::SLIVER_DOT);
            assert!(dot[0] >= tab[0] - 0.01 && right(dot) <= right(tab) + 0.01, "{side:?} {waits:?}: the dot is on the glass that is seen: {dot:?} in {tab:?}");
            let (tab_middle, dot_middle) = (tab[1] + tab[3] / 2.0, dot[1] + dot[3] / 2.0);
            assert!((tab_middle - dot_middle).abs() < 0.6, "{side:?} {waits:?}: the dot is in the middle along the glass: {dot:?} in {tab:?}");
            assert!(!seen.has("rail-slot-1") && !seen.has("rail-more"), "{side:?}: the sliver has no mark for any agent: {:?}", seen.0.keys().collect::<Vec<_>>());
        }
    }
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn work_rest_and_a_finish_leave_the_sliver_bare(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    for agents in [vec![agent(1, Look::Working), agent(2, Look::Idle), agent(3, Look::Done)], vec![agent(1, Look::Working)], Vec::new()] {
        let handle = at_rest(agents, Side::Right, cx);
        let seen = drawn_at_rest(cx, handle, &["rail-sliver", "rail-sliver-dot"]);
        assert!(seen.has("rail-sliver"), "the glass is there: {:?}", seen.0.keys().collect::<Vec<_>>());
        assert!(!seen.has("rail-sliver-dot"), "nothing waits for the person, so nothing is on it: {:?}", seen.0.keys().collect::<Vec<_>>());
    }
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_sliver_is_eight_points_of_glass_against_the_edge_whatever_the_agents_are(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    for side in [Side::Left, Side::Right] {
        for n in [0u32, 1, 4, 9] {
            rail::clear_slot_controls();
            let agents: Vec<Agent> = (1..=n).map(|pane| agent(pane, Look::Working)).collect();
            let handle = at_rest(agents, side, cx);
            let seen = drawn_at_rest(cx, handle, &["rail-sliver"]);
            let tab = seen.of("rail-sliver");
            let (w, h) = rail::sliver_size();
            assert!(is(tab[2], rail::SLIVER_WIDTH) && is(tab[3], rail::SLIVER_HEIGHT), "{side:?} {n}: the glass is 8 by 126: {tab:?}");
            assert!(is(tab[1], PAD) && is(bottom(tab), h - PAD), "{side:?} {n}: it has the window's margin above and below: {tab:?}");
            match side {
                Side::Left => assert!(is(tab[0], 0.0), "{side:?} {n}: it is against the left edge: {tab:?}"),
                Side::Right => assert!(is(right(tab), w), "{side:?} {n}: it is against the right edge: {tab:?}"),
            }
        }
    }
    rail::clear_slot_controls();
}
