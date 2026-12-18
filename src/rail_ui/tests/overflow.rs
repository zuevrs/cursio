//! The overflow of the head (`rail::details`, `rail_ui::details`): shut, the card has no row, no foot and no button for what can be done with it but the one at the end of the head; open, it lists
//! the acts that the agent's state has and the details under them. These tests decide what is on the card and when, what each act sends and that the shortcuts are kept; they read no size and
//! no colour, and the one thing they measure is that nothing in the head moves when the overflow opens or the pointer comes.

use super::card_words::drawn_card;
use super::scene::{Scene, scene, show};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, KeyDownEvent, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

type Heard = Rc<RefCell<Vec<RailEvent>>>;

/// What the shell would hear of the card: every event it emits.
fn listen(cx: &mut TestAppContext, scene: &Scene) -> Heard {
    let heard: Heard = Rc::default();
    cx.update(|cx| {
        let told = heard.clone();
        cx.subscribe(&scene.state, move |_, event: &RailEvent, _| told.borrow_mut().push(event.clone())).detach();
    });
    heard
}

/// A Thread that said something, in the state `look` says.
fn thread(pane: u32, look: Look) -> Agent {
    Agent {
        task: Some("fix the build".into()),
        message: Some("Fixed.".into()),
        how: Some("omp \u{b7} high".into()),
        place: Some("cursio".into()),
        for_secs: 120,
        ..agent(pane, look)
    }
    .with_cost_usd(0.04)
}

/// One key pressed on the card's window, after a frame is drawn, as a hand would.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keystroke: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.dispatch_event(
            gpui_kit::PlatformInput::KeyDown(KeyDownEvent {
                keystroke: crate::testkit::keys::parse(keystroke).expect("a keystroke"),
                is_held: false,
                prefer_character_input: false,
            }),
            cx,
        );
    })
    .unwrap();
}

/// The window is the height that the card counts now (it is taller or shorter once the overflow is open or shut), and what it draws of the names in `wanted` is read.
fn drawn_again(cx: &mut TestAppContext, scene: &Scene, card: &Card, wanted: &[&str]) -> Seen {
    cx.update_window(scene.handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        drawn(window, cx, wanted)
    })
    .unwrap()
}

const ACTS: [&str; 7] = ["rail-card-open-row", "rail-seen", "rail-stop", "rail-card-pin", "rail-card-mute", "rail-sort-mode", "rail-dismiss"];

#[gpui_kit::test]
fn a_shut_overflow_is_the_button_of_the_head_and_the_card_has_nothing_of_it_under(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    for (pane, look) in [(1, Look::Done), (2, Look::Working), (3, Look::Error), (4, Look::Idle), (5, Look::Waiting)] {
        let card = plain_card(thread(pane, look));
        let seen = drawn_card(cx, &card, &["rail-card", "rail-card-more", "rail-card-close", "rail-open"]);
        assert!(seen.has("rail-card-more") && seen.has("rail-card-details"), "{look:?}: the button is the head's, by both its names: {:?}", seen.0.keys().collect::<Vec<_>>());
        for act in ACTS {
            assert!(!seen.has(act), "{look:?}: {act} is behind the overflow, not in a foot: {:?}", seen.0.keys().collect::<Vec<_>>());
        }
        let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
        assert!(!blocks.iter().any(|block| matches!(block, Block::Details(_))), "{look:?}: a shut overflow counts for nothing: {blocks:?}");
    }
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn an_open_overflow_lists_the_acts_of_the_state_and_each_sends_what_it_says(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    // What each look has to do with: a card that is done or has failed can be marked as seen, one that works or waits can be stopped, and one that rests has neither; each has its way to the Thread.
    let cases = [
        (Look::Done, "rail-seen", RailEvent::Clear((None, 1))),
        (Look::Error, "rail-seen", RailEvent::Clear((None, 2))),
        (Look::Working, "rail-stop", RailEvent::Interrupt((None, 3))),
        (Look::Waiting, "rail-stop", RailEvent::Interrupt((None, 4))),
    ];
    for (pane, (look, act, sends)) in (1u32..).zip(cases) {
        let told = thread(pane, look);
        let card = plain_card(told.clone());
        let scene = scene(cx, &told, vec![told.clone()]);
        let heard = listen(cx, &scene);
        rail::toggle_details(&told.key);
        show(cx, &scene, Some(card.clone()));
        let seen = drawn_again(cx, &scene, &card, &ACTS);
        let others: Vec<&str> = ["rail-seen", "rail-stop"].into_iter().filter(|name| *name != act).collect();
        assert!(seen.has(act) && seen.has("rail-card-open-row"), "{look:?}: {:?}", seen.0.keys().collect::<Vec<_>>());
        assert!(others.iter().all(|name| !seen.has(name)), "{look:?} has no {others:?}: {:?}", seen.0.keys().collect::<Vec<_>>());
        cx.update_window(scene.handle, |_, window, cx| click(window, cx, act)).unwrap();
        assert_eq!(heard.borrow().as_slice(), &[sends], "{look:?}: a press on {act}");
        rail::clear_slot_controls();
    }
    // The ways to its Thread and out of the rail are the same for every state.
    let told = thread(5, Look::Idle);
    let card = plain_card(told.clone());
    let scene = scene(cx, &told, vec![told.clone()]);
    let heard = listen(cx, &scene);
    rail::toggle_details(&told.key);
    show(cx, &scene, Some(card.clone()));
    drawn_again(cx, &scene, &card, &ACTS);
    cx.update_window(scene.handle, |_, window, cx| click(window, cx, "rail-card-open-row")).unwrap();
    cx.update_window(scene.handle, |_, window, cx| click(window, cx, "rail-dismiss")).unwrap();
    assert_eq!(heard.borrow().as_slice(), &[RailEvent::Reveal(told.key.clone()), RailEvent::Dismiss]);
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_pin_and_the_mute_are_changed_in_the_overflow_and_stay_on_the_head_while_they_are_on(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let told = thread(1, Look::Done);
    let card = plain_card(told.clone());
    let scene = scene(cx, &told, vec![told.clone()]);
    rail::toggle_details(&told.key);
    show(cx, &scene, Some(card.clone()));
    let seen = drawn_again(cx, &scene, &card, &ACTS);
    assert!(!seen.has("rail-card-pinned") && !seen.has("rail-card-muted"), "nothing is on yet: {:?}", seen.0.keys().collect::<Vec<_>>());
    cx.update_window(scene.handle, |_, window, cx| click(window, cx, "rail-card-pin")).unwrap();
    cx.update_window(scene.handle, |_, window, cx| click(window, cx, "rail-card-mute")).unwrap();
    assert!(told.is_pinned() && told.is_muted(), "the presses were heard");
    let seen = drawn_again(cx, &scene, &card, &["rail-card-pinned", "rail-card-muted"]);
    assert!(seen.has("rail-card-pinned") && seen.has("rail-card-muted"), "what is on is seen without opening anything: {:?}", seen.0.keys().collect::<Vec<_>>());
    cx.update_window(scene.handle, |_, window, cx| click(window, cx, "rail-card-pin")).unwrap();
    assert!(!told.is_pinned(), "and the same row turns it off");
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_keys_of_the_card_work_with_the_overflow_shut(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    // `e` marks what the agent did as seen and `Enter` shows its pane while nothing is written, as they did when the foot had the buttons; `d` is the overflow's own.
    let told = thread(1, Look::Done);
    let card = plain_card(told.clone());
    let scene = scene(cx, &told, vec![told.clone()]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(card));
    press(cx, scene.handle, "e");
    press(cx, scene.handle, "enter");
    assert_eq!(heard.borrow().as_slice(), &[RailEvent::Clear(told.key.clone()), RailEvent::Reveal(told.key.clone())]);
    assert!(!rail::details_open(&told.key));
    press(cx, scene.handle, "d");
    assert!(rail::details_open(&told.key), "`d` opens the overflow of a card that has no model and no cost to tell as well");
    rail::clear_slot_controls();
}

/// What the head draws of the parts that are a person's to find in it: where each stands.
fn head_parts(seen: &Seen) -> Vec<(&'static str, [f32; 4])> {
    ["rail-card-mark", "rail-card-title", "rail-card-facts", "rail-card-state", "rail-card-more", "rail-card-close"].into_iter().filter(|name| seen.has(name)).map(|name| (name, seen.of(name))).collect()
}

fn same_place(then: &[(&'static str, [f32; 4])], now: &[(&'static str, [f32; 4])], why: &str) {
    assert_eq!(then.iter().map(|(name, _)| *name).collect::<Vec<_>>(), now.iter().map(|(name, _)| *name).collect::<Vec<_>>(), "{why}: the same parts are in the head");
    for ((name, was), (_, is_now)) in then.iter().zip(now) {
        assert!((0..4).all(|ix| (was[ix] - is_now[ix]).abs() <= 0.5), "{why}: {name} was at {was:?} and is at {is_now:?}");
    }
}

#[gpui_kit::test]
fn nothing_in_the_head_moves_or_changes_its_size_when_the_pointer_comes_or_the_overflow_opens(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    for (pane, look) in [(1, Look::Done), (2, Look::Working), (3, Look::Waiting), (4, Look::Error)] {
        let told = thread(pane, look);
        let card = plain_card(told.clone());
        let scene = scene(cx, &told, vec![told.clone()]);
        show(cx, &scene, Some(card.clone()));
        let names = ["rail-card", "rail-card-mark", "rail-card-title", "rail-card-facts", "rail-card-state", "rail-card-more", "rail-card-close", "rail-card-head"];
        let rest = head_parts(&drawn_again(cx, &scene, &card, &names));
        assert!(rest.len() >= 5, "{look:?}: the head has its parts: {rest:?}");
        // The pointer on the part that is pressed, then on each button, then away: every move is a frame.
        for over in ["rail-card-head", "rail-card-more", "rail-card-close", "rail-card-title"] {
            cx.update_window(scene.handle, |_, window, cx| {
                let (x, y) = crate::probe::centre(over).unwrap_or_else(|| panic!("{over} was not drawn"));
                window.dispatch_event(
                    gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: Default::default() }),
                    cx,
                );
                window.render_frame(cx);
            })
            .unwrap();
            let on = head_parts(&drawn_again(cx, &scene, &card, &names));
            same_place(&rest, &on, &format!("{look:?}, the pointer on {over}"));
        }
        // The overflow opens: the head is where it was, and what grew is under it.
        rail::toggle_details(&told.key);
        let open_card = plain_card(told.clone());
        show(cx, &scene, Some(open_card.clone()));
        let open = head_parts(&drawn_again(cx, &scene, &open_card, &names));
        same_place(&rest, &open, &format!("{look:?}, the overflow open"));
        rail::clear_slot_controls();
    }
}
