//! The sum at the right end of the head of the bar over a Thread's field (`build11_family_cost`), in a real window of GPUI's test context: what the head
//! says when every agent of the family tells its cost, when some do not, when none does and when the Thread started no one; that the sum stays whole
//! where the words of the head are cut; that it reads in Dark and Light and on the ground of every scheme; and that pointing at it says who told what.
//! The rules of the sum itself are `family/cost_tests.rs`. No agent runs: the window is told the bar by hand, as the workspace tells it.

use super::composer_and_bar::frames_of;
use super::*;
use crate::chat_ui::code_blocks::{READABLE, contrast, dim, field_ground, over};
use crate::family::{self, Bar, Kin};
use crate::rail::Look;
use std::rc::Rc;

/// What a Manager (pane 3, the Thread of the window) and the three panes it started (4, 5, 6) each said they cost, in dollars: none is an agent that
/// says nothing.
fn cost_of(said: [Option<f64>; 4]) -> family::Cost {
    let names = ["lead", "builder", "reviewer", "fixer"];
    let relations = [(3, None), (4, Some(3)), (5, Some(3)), (6, Some(3))];
    family::cost_under(&[3], &relations, |pane| {
        let at = (pane - 3) as usize;
        Some((names[at].to_string(), said[at].map(|amount| crate::chat::Cost { amount, currency: "USD".into() })))
    })
}

/// The bar of the three panes that the Thread started, with this cost: the head says how they stand, and the sum is at its right end.
fn bar_with(cost: family::Cost) -> Bar {
    let kin = |pane: u32, name: &str, look: Look| Kin { pane, name: name.into(), look, said: None, offers: None, how: None, mark: None, held: None };
    Bar::new(vec![kin(4, "builder", Look::Working), kin(5, "reviewer", Look::Done), kin(6, "fixer", Look::Done)], None).with_cost(cost)
}

/// The window is told this bar, as the workspace tells it at every drawing.
fn tell(view: &Entity<ChatView>, bar: Bar, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.set_family_source(Rc::new(move |_| bar.clone()));
        cx.notify();
    });
}

fn size_to(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

/// Where the sum has to stand: the last thing before the chevron, which is 12 points and its gap before the padding at the right of the head.
fn right_end_of(pill: (f32, f32, f32, f32)) -> f32 {
    pill.0 + pill.2 - S3 - 12.0 - S2
}

#[gpui_kit::test]
fn when_every_agent_tells_the_head_says_the_sum_at_its_right_end_and_before_the_chevron(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, bar_with(cost_of([Some(0.45), Some(0.31), Some(0.12), Some(0.32)])), cx);
        let said = view.read(cx).family_describe(cx);
        assert!(said.iter().any(|line| line == "family bar cost: $1.20"), "the dump says the sum: {said:?}");
        let tip = said.iter().find(|line| line.starts_with("family bar cost tip: ")).expect("the dump says what the tip says");
        assert_eq!(
            tip,
            "family bar cost tip: Of the agents open now | lead $0.45 \u{b7} builder $0.31 \u{b7} reviewer $0.12 \u{b7} fixer $0.32",
            "the tip begins with what the sum is of, then who told what in the order they started"
        );
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        let (pill, words, cost) = (boxes["chat-family-pill"], boxes["chat-family-words"], boxes["chat-family-cost"]);
        assert!((cost.0 + cost.2 - right_end_of(pill)).abs() <= 1.5, "the sum is the last thing before the chevron: {cost:?} in {pill:?}");
        assert!(words.0 + words.2 <= cost.0, "the words of the head end before the sum begins: {words:?} then {cost:?}");
        assert!(cost.2 > 30.0 && cost.3 < 20.0, "a line of small words, not a block: {cost:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn when_some_do_not_tell_the_head_says_at_least_and_the_tip_says_not_told_for_each_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        // The Manager and the builder tell; the reviewer is a Codex and the fixer a Terminal: they send tokens or nothing, and no cost.
        tell(&view, bar_with(cost_of([Some(0.45), Some(0.09), None, None])), cx);
        let said = view.read(cx).family_describe(cx);
        assert!(said.iter().any(|line| line == "family bar cost: at least $0.54"), "{said:?}");
        let tip = said.iter().find(|line| line.starts_with("family bar cost tip: ")).expect("a tip");
        assert!(tip.ends_with("reviewer not told \u{b7} fixer not told"), "the two that said nothing are named, and are not priced: {tip}");
        assert!(frames_with_card(window, cx, &view, "chat-foot-chip-agents").contains_key("chat-family-cost"), "the sum is drawn");
    })
    .unwrap();
}

#[gpui_kit::test]
fn when_none_tells_nothing_is_drawn_and_the_sum_goes_when_the_family_stops_telling(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, bar_with(cost_of([Some(0.45), Some(0.09), None, None])), cx);
        assert!(frames_with_card(window, cx, &view, "chat-foot-chip-agents").contains_key("chat-family-cost"), "the sum is drawn while two of the family tell");
        // The two that told are closed: the pane of the family that is left says nothing, and there is no sum to say, not even $0.00.
        tell(&view, bar_with(cost_of([None, None, None, None])), cx);
        let said = view.read(cx).family_describe(cx);
        assert!(said.iter().all(|line| !line.starts_with("family bar cost")), "no line of a sum where none tells: {said:?}");
        let boxes = frames_of(window, cx);
        assert!(!boxes.contains_key("chat-family-cost"), "no sum is drawn, and the box of the last one is not left where it was");
        assert!(boxes.contains_key("chat-family-pill"), "the head is still there, with its words and its chevron");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_started_no_one_has_no_bar_and_no_sum_and_a_refusal_alone_has_none_either(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, Bar::default(), cx);
        assert!(view.read(cx).family_describe(cx).is_empty(), "no helpers: no bar, no line");
        assert!(!frames_of(window, cx).contains_key("chat-family-cost"));
        // A start that the caps refused is the head, with no one started: it says the refusal and nothing of money, whatever the cost holds.
        let refused = Bar::new(Vec::new(), Some("one agent at most".into())).with_cost(cost_of([Some(0.45), Some(0.31), None, None]));
        tell(&view, refused, cx);
        let said = view.read(cx).family_describe(cx);
        assert!(said.iter().all(|line| !line.starts_with("family bar cost")), "{said:?}");
        // The refusal is not lost with the bar that said it: it is the chip `Agents` alone (build125), and its card has the head that says it.
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        assert!(!boxes.contains_key("chat-family-cost"), "no sum with the refusal");
        assert!(boxes.contains_key("chat-family-pill"), "the head says the refusal: {:?}", names_with(&boxes, "chat-family"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn in_a_narrow_pane_the_words_of_the_head_are_cut_and_the_sum_stays_whole_at_the_right(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(&view, bar_with(cost_of([Some(0.45), Some(0.09), None, None])), cx);
        size_to(window, cx, 900.0);
        let wide = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        // A chat pane of about 230 points, which is what a window of 560 leaves it beside the docks.
        size_to(window, cx, 230.0);
        let narrow = frames_of(window, cx);
        let (pill, words, cost) = (narrow["chat-family-pill"], narrow["chat-family-words"], narrow["chat-family-cost"]);
        assert!(words.2 + 20.0 < wide["chat-family-words"].2, "the words are cut: {} wide at 900, {} at 230", wide["chat-family-words"].2, words.2);
        assert!((cost.2 - wide["chat-family-cost"].2).abs() <= 0.5, "the sum is as wide as it was: {} then {}", wide["chat-family-cost"].2, cost.2);
        assert!((cost.0 + cost.2 - right_end_of(pill)).abs() <= 1.5, "and it is still the last thing before the chevron: {cost:?} in {pill:?}");
        assert!(words.0 + words.2 <= cost.0 + 0.5, "the words end where the sum begins and never run under it: {words:?} then {cost:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_sum_is_drawn_in_dark_and_in_light(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    for appearance in [Appearance::Dark, Appearance::Light] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
            size_to(window, cx, 900.0);
            tell(&view, bar_with(cost_of([Some(0.45), Some(0.31), Some(0.12), Some(0.32)])), cx);
            let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
            assert!(boxes.contains_key("chat-family-cost"), "{appearance:?}: the sum is drawn");
            let said = view.read(cx).family_describe(cx);
            assert!(said.iter().any(|line| line == "family bar cost: $1.20"), "{appearance:?}: {said:?}");
        })
        .unwrap();
    }
}

#[test]
fn the_sum_is_set_in_a_grey_that_can_be_read_on_the_head_of_the_bar_in_every_scheme_also_when_the_head_is_pointed_at() {
    let mut misses = Vec::new();
    let mut themes: Vec<(String, Theme)> = crate::theme::schemes::all().iter().map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme))).collect();
    themes.extend([("Dark".to_string(), Theme::new(Appearance::Dark)), ("Light".to_string(), Theme::new(Appearance::Light))]);
    for (name, theme) in themes {
        let ground = field_ground(theme);
        // The head is washed while the pointer is on it (it opens and shuts the list): the sum is read on that ground as well.
        let washed = over(theme.pill_hover, ground);
        for (what, ground) in [("at rest", ground), ("pointed at", washed)] {
            let ratio = contrast(dim(theme), ground);
            if ratio < READABLE {
                misses.push(format!("{name} {what}: {ratio:.2} to 1"));
            }
        }
    }
    assert!(misses.is_empty(), "the sum is small words and needs {READABLE} to 1 where the head is: {misses:?}");
}

#[gpui_kit::test]
fn pointing_at_the_sum_opens_a_tip_and_a_family_with_no_sum_has_nothing_to_point_at(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, bar_with(cost_of([Some(0.45), Some(0.31), None, None])), cx);
        // The sum is in the card of the chip `Agents` (build125): it is opened, and the pointer rests on the sum in it.
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
    })
    .unwrap();
    let tip_after_rest = |cx: &mut TestAppContext| {
        let cost = cx.update_window(handle, |_, window, cx| frames_of(window, cx)["chat-family-cost"]).unwrap();
        let (x, y) = (cost.0 + cost.2 / 2.0, cost.1 + cost.3 / 2.0);
        let rest = std::time::Duration::from_millis(1500);
        cx.update_window(handle, |_, window, cx| {
            let position = gpui_kit::point(px(x), px(y));
            window.dispatch_event(
                gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
                cx,
            );
            window.render_frame(cx);
        })
        .unwrap();
        cx.executor().advance_clock(rest);
        crate::widgets::advance_clock(rest);
        cx.run_until_parked();
        let card = cx.update_window(handle, |_, window, cx| frames_of(window, cx).get("tooltip").copied()).unwrap();
        cx.update_window(handle, |_, window, cx| {
            let away = gpui_kit::point(px(1.0), px(1.0));
            window.dispatch_event(
                gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: away, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
                cx,
            );
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        (card, cost)
    };
    let (card, cost) = tip_after_rest(cx);
    let card = card.expect("a tip comes up when the pointer rests on the sum");
    assert!(card.3 > 30.0, "a title and a line of who told what: {card:?} for the sum at {cost:?}");
}
