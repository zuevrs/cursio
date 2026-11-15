//! What peeks out of the rail's rest, as the plate draws it (`rail::peek`, `peek_view`): the tile in the column at the edge, the name and how it stands beside it, the
//! whole plate one press from the card, and none of the pill's slots. The plate's window is the one `peek_look` says: 160 points wide with its margin, 150 of them plate.

use super::*;
use gpui_kit::test::TestWindowExt as _;

/// What is on the plate: the agent of this key has finished, and took `took` seconds.
fn finished(key: Key, took: Option<u64>) -> rail::peek::Peek {
    rail::peek::Peek { key, kind: rail::peek::Kind::Done, count: 1, took }
}

/// A strip with `peek` on it, over `agents`, in a window of the plate's size: the model, the window, what the strip said and the strip itself.
struct Strip {
    state: Entity<RailState>,
    handle: AnyWindowHandle,
    events: Rc<RefCell<Vec<RailEvent>>>,
    pill: Entity<Pill>,
}

fn strip_over(agents: Vec<Agent>, peek: Option<rail::peek::Peek>, cx: &mut gpui_kit::TestAppContext) -> Strip {
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents,
        card: None,
        side: Side::Right,
        tucked: true,
        peek,
    });
    let events: Rc<RefCell<Vec<RailEvent>>> = Rc::default();
    let made: Rc<RefCell<Option<Entity<Pill>>>> = Rc::default();
    let at = Rc::new(RefCell::new(peek_look(screen(), Side::Right, rail::MIDDLE)));
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let heard = events.clone();
        cx.subscribe(&state, move |_, event: &RailEvent, _| heard.borrow_mut().push(event.clone())).detach();
        let kept = made.clone();
        let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let card = cx.new(|cx| CardView::new(state.clone(), window, cx));
            let pill = cx.new(|cx| Pill::new(state.clone(), cx).hosted(at.clone(), card));
            *kept.borrow_mut() = Some(pill.clone());
            pill
        })
        .expect("a window");
        handle
    });
    let pill = made.borrow().clone().expect("the strip was made");
    Strip { state, handle, events, pill }
}

/// What the strip draws now, with the window as large as the plate's: the plate, its words, and whatever else is named.
fn drawn_now(cx: &mut gpui_kit::TestAppContext, handle: AnyWindowHandle, wanted: &[&str]) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        let look = peek_look(screen(), Side::Right, rail::MIDDLE);
        window.resize(gpui_kit::size(px(look.frame.w as f32), px(look.frame.h as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        window.render_frame(cx);
        drawn(window, cx, wanted)
    })
    .unwrap()
}

#[test]
fn the_peek_is_the_column_of_one_tile_and_the_room_for_its_words_in_one_window_against_the_edge() {
    for side in [Side::Left, Side::Right] {
        let look = peek_look(screen(), side, rail::MIDDLE);
        let parts = look.parts.expect("a peek is drawn from its parts");
        let one = rail::rail_frame(screen(), rail::rail_size(1), side, rail::MIDDLE);
        assert_eq!((look.frame.w, look.frame.h), (rail::peek::WIDTH + PAD, one.h), "{side:?}: the plate and its margin, one slot tall");
        assert_eq!(look.frame.y, one.y, "{side:?}: level with the pill of one agent, where the rail is along the edge");
        match side {
            Side::Left => assert_eq!(look.frame.x, 0.0, "the plate is against the left edge of the screen"),
            Side::Right => assert_eq!(look.frame.x + look.frame.w, screen().w, "the plate is against the right edge of the screen"),
        }
        assert_eq!((parts.column.w, parts.column.h), (PILL_WIDTH, rail::pill_height(1)), "{side:?}: the column is the pill's, of one slot");
        assert_eq!((parts.card.w, parts.card.h), (rail::peek::WORDS, rail::pill_height(1)), "{side:?}: the words have their room, as tall as the column");
        let touching = match side {
            Side::Left => parts.column.right() == parts.card.x,
            Side::Right => parts.card.right() == parts.column.x,
        };
        assert!(touching, "{side:?}: the room for the words touches the column: {parts:?}");
        let body = parts.body();
        assert_eq!((body.w, body.h), (rail::peek::WIDTH, rail::pill_height(1)), "{side:?}: the plate is 150 points wide");
    }
}

#[gpui_kit::test]
fn a_peek_is_a_plate_with_the_name_and_how_it_stands_beside_the_tile(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let done = Agent { place: Some("cursio".into()), ..agent(1, Look::Done) };
    let strip = strip_over(vec![done], Some(finished((None, 1), Some(252))), cx);
    let seen = drawn_now(cx, strip.handle, &["rail-peek", "rail-peek-first", "rail-peek-second"]);
    let (plate, first, second) = (seen.of("rail-peek"), seen.of("rail-peek-first"), seen.of("rail-peek-second"));
    assert!(is(plate[2], rail::peek::WIDTH) && is(plate[3], rail::pill_height(1)), "the plate is 150 wide and one slot tall: {plate:?}");
    assert!(is(right(plate), rail::peek::WIDTH + PAD), "it stands against the edge, which is the window's: {plate:?}");
    for words in [first, second] {
        assert!(words[0] >= plate[0] && right(words) <= plate[0] + rail::peek::WORDS as f32 + 0.5, "the words are in the room beside the column: {words:?} in {plate:?}");
        assert!(words[1] >= plate[1] && bottom(words) <= bottom(plate) + 0.5, "and inside the plate: {words:?} in {plate:?}");
    }
    assert!(second[1] >= bottom(first) - 0.5, "the line of how it stands is under the name: {first:?} then {second:?}");
    assert!(!seen.has("rail-slot-1") && !seen.has("rail-lit") && !seen.has("rail-more"), "the plate has no slot of the pill: {:?}", seen.0.keys().collect::<Vec<_>>());
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn a_press_on_the_plate_opens_the_card_of_the_agent_that_peeks(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let strip = strip_over(vec![agent(1, Look::Working), agent(2, Look::Done)], Some(finished((None, 2), None)), cx);
    drawn_now(cx, strip.handle, &["rail-peek"]);
    cx.update_window(strip.handle, |_, window, cx| {
        strip.events.borrow_mut().clear();
        click(window, cx, "rail-peek");
    })
    .unwrap();
    assert!(
        strip.events.borrow().iter().any(|event| matches!(event, RailEvent::Pick(key) if *key == (None, 2))),
        "a press on the plate is a press on the tile of the agent that is on it: {:?}",
        strip.events.borrow()
    );
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn a_strip_with_no_peek_draws_none_of_it_and_one_whose_agent_has_gone_is_the_strip(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let strip = strip_over(vec![agent(1, Look::Done)], None, cx);
    let seen = drawn_now(cx, strip.handle, &[]);
    assert!(!seen.has("rail-peek") && !seen.has("rail-peek-first") && !seen.has("rail-peek-second"), "{:?}", seen.0.keys().collect::<Vec<_>>());
    // A peek of an agent that is not on the rail has nobody to say: the strip is what is drawn.
    strip.state.update(cx, |state, cx| {
        state.peek = Some(finished((None, 7), None));
        cx.notify();
    });
    let seen = drawn_now(cx, strip.handle, &[]);
    assert!(!seen.has("rail-peek"), "{:?}", seen.0.keys().collect::<Vec<_>>());
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn a_peek_asks_the_window_for_no_frames_of_its_own(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let strip = strip_over(vec![agent(1, Look::Done)], Some(finished((None, 1), None)), cx);
    drawn_now(cx, strip.handle, &["rail-peek"]);
    cx.run_until_parked();
    // The plate is still: the dot on its tile stays, nothing on it turns, so it is drawn again only when something about it changes.
    let notes = Rc::new(Cell::new(0));
    cx.update(|cx| {
        let counted = notes.clone();
        cx.observe(&strip.pill, move |_, _| counted.set(counted.get() + 1)).detach();
    });
    for _ in 0..25 {
        cx.executor().advance_clock(TICK);
        cx.run_until_parked();
    }
    assert_eq!(notes.get(), 0, "two seconds of a peek on the strip: no frame was asked for");
    rail::clear_slot_controls();
}
