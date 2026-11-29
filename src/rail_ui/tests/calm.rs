//! The card of an agent in the one anatomy of the cards (`design::card`, the calm way of `design11_cards`): its frame is the floating tone
//! with the 14-point corner, the padding and the gap of the anatomy, what the tone casts (the tight shadow of a step, which the window's margin
//! leaves room for: `rail_ui` had a `cast` of its own until `halo_and_line`), and the ring after it; a word of it has nothing round it until it is pointed at and its one main action is a tone; and a row of its foot that has two
//! ways on is at its right with the main one last, as the foot of every card is.

use super::*;
use crate::design::card as anatomy;
use crate::theme::Appearance;
use gpui_kit::{AbsoluteLength, Fill, StyleRefinement};

/// What a part was told, to read it back.
fn told(mut part: gpui_kit::Div) -> StyleRefinement {
    part.style().clone()
}

#[test]
fn the_sections_of_the_card_are_apart_by_the_ladder_and_have_no_spacer_between_them() {
    // MENDED to the new fact (design21_rail_card_calm): the two hairlines (empty boxes of a point, `hairline()`) that stood between the head, the body and the
    // composer are gone, and with them the 17 points (8, 1, 8) that no step of the ladder says.
    // MENDED again (build_rail_card_inside_one_look, his A992a): ONE gap between blocks, `BLOCK`, for the head, the body and the composer and for the things of the body (there
    // was a second, `PART`, 12), the head's line and its facts `HEAD_GAP`, and the gap above the rule and the one under it are that same `BLOCK`: 8 and 4, the ladder's own steps.
    assert_eq!((rail::BLOCK as f32, rail::HEAD_GAP as f32), (design::SM, design::XS));
    assert_eq!((rail::SECTION, rail::RULE_GAP), (rail::BLOCK, rail::BLOCK), "the Schedules card and the rule of the head keep the same one gap");
    assert_eq!(rail::BLOCK as f32, anatomy::GAP, "the room between the parts of a card");
    // The rows of a list are one height, the one of a row of a list in a card (`anatomy::ROW`, which `agent_row::draw` is at the least), and an answer's gap is the list's.
    assert_eq!((rail::KID_ROW as f32, rail::STACK_ROW as f32), (anatomy::ROW, anatomy::ROW));
    assert_eq!(rail::OPTION_GAP as f32, anatomy::ROW_GAP, "the answers of an ask stand a row gap apart");
    assert_eq!(rail::FACTS as f32, anatomy::SUB_LINE, "the line of facts is the second line of a card");
}

#[test]
fn the_bubble_of_a_tip_is_a_tray_of_the_anatomy_with_what_its_tone_casts_and_the_ring_after_it_in_both_looks() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let style = told(tray(&theme));
        // Mended by `halo_and_line`: the `cast` of the rail is gone, and the bubble casts what its tone casts (the tight shadow, seen out to 11 points, inside the margin of 10).
        let mut wanted = design::shadow(&theme, Tone::Floating);
        wanted.push(design::edge_ring(design::edge(&theme, Tone::Floating)));
        assert_eq!(style.box_shadow, Some(wanted), "{appearance:?}: the bubble casts what its tone casts, and the ring is the last of it");
        assert_eq!(style.background, Some(Fill::from(design::fill(&theme, Tone::Floating))), "{appearance:?}");
        let corner = &style.corner_radii;
        let want = Some(AbsoluteLength::from(px(design::Form::Control.corner().points())));
        assert_eq!([corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left], [want; 4], "{appearance:?}: the corner of a tray");
        assert!(style.border_widths.top.is_none() && style.border_widths.left.is_none(), "{appearance:?}: a ring, not a border");
    }
}

#[test]
fn the_row_of_a_run_in_the_automations_card_is_a_tray_one_step_in_from_the_card_in_both_looks() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let style = told(runs::row_ground(&theme));
        assert_eq!(style.background, Some(Fill::from(design::fill(&theme, Tone::Sunken))), "{appearance:?}: the sunken tone");
        let corner = &style.corner_radii;
        let want = Some(AbsoluteLength::from(px(design::Form::Control.corner().points())));
        assert_eq!([corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left], [want; 4], "{appearance:?}: the corner of a tray, not of a card");
        assert!(style.border_widths.top.is_none() && style.border_widths.left.is_none(), "{appearance:?}: no border");
    }
}

#[test]
fn the_card_keeps_the_numbers_of_the_anatomy_in_its_own_constants() {
    // The card's window counts its height with these (`rail.rs`), so they stay the names of the numbers and are held to the anatomy's here.
    assert_eq!((INSET as f32, SECTION as f32), (anatomy::PAD, anatomy::GAP));
}

// Mended to the NEW fact (build275, one plate on the edge): the card is a part of the plate (`rail::plate`, `plate_layer`), and the plate is the floating tone, the
// corner and the ring, and what they cast, so the frame of the card has no surface of its own (it was the surface, and cast what its tone casts).
#[test]
fn the_frame_has_no_surface_of_its_own_for_the_plate_under_it_is_the_one_in_both_looks() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let style = told(frame(&theme));
        assert!(style.box_shadow.is_none(), "{appearance:?}: the plate casts, not the card");
        assert!(style.background.is_none(), "{appearance:?}: the plate is the tone");
        let corner = &style.corner_radii;
        assert!(
            corner.top_left.is_none() && corner.top_right.is_none() && corner.bottom_right.is_none() && corner.bottom_left.is_none(),
            "{appearance:?}: the plate has the corner of a card"
        );
        assert!(style.border_widths.top.is_none() && style.border_widths.left.is_none(), "{appearance:?}: and the ring is the plate's, not a border");
    }
}

#[test]
fn a_word_of_the_card_has_nothing_round_it_at_rest_and_the_main_action_has_the_tone() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let mut word = action("rail-forget", assets::CHECK, "Dismiss", theme);
        assert!(word.style().background.is_none(), "{appearance:?}: a word is found by its words, and nothing is round it until it is pointed at");
        let mut main = main_action("rail-continue", assets::OPEN, "Continue here", theme);
        assert_eq!(main.style().background, Some(Fill::from(design::quiet(&theme).fill)), "{appearance:?}: the main action is a tone");
    }
}

/// A window with the card of `card` drawn in it, and what it drew of the controls that begin with `rail-`.
#[cfg(feature = "offscreen")]
fn drawn_card(cx: &mut gpui_kit::TestAppContext, card: &Card, wanted: &[&str]) -> Seen {
    use gpui_kit::test::TestWindowExt as _;
    let state = cx.new(|_| RailState {
        theme: Theme::new(Appearance::Dark),
        mono: "Menlo".into(),
        agents: vec![card.agent.clone()],
        card: Some(card.clone()),
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let (handle, _view) =
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx)))
                .expect("a window");
        handle
    });
    let height = rail::card_height(card);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(height as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        window.render_frame(cx);
        drawn(window, cx, wanted)
    })
    .unwrap()
}

/// The two words of a foot that has two ways on: the first at its left, and the last at the right edge of the card's padding, a gap away, level.
#[cfg(feature = "offscreen")]
fn is_the_foot_of_two(seen: &Seen, first: &str, main: &str, what: &str) {
    let (surface, first, main) = (seen.of("rail-card"), seen.of(first), seen.of(main));
    assert!(first[0] < main[0], "{what}: the main action is the last of the foot: {first:?} then {main:?}");
    assert!(is(right(main), f64::from(right(surface)) - INSET), "{what}: the foot is at the right: {main:?} in {surface:?}");
    assert!(is(main[0] - right(first), f64::from(anatomy::GAP)), "{what}: a gap apart: {first:?} then {main:?}");
    assert!(is(first[1], f64::from(main[1])) && is(first[3], FOOTER) && is(main[3], FOOTER), "{what}: level, each as tall as a row of the foot");
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_foot_of_an_agent_outside_cursio_is_at_the_right_with_the_one_thing_to_do_last(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let can_go_back = plain_card(Agent {
        outside: Some(rail::Outside { host: "iTerm".into(), cwd: None, resume: Some("claude --resume abc".into()), quiet_secs: None }),
        ..agent(6, Look::Idle)
    });
    let seen = drawn_card(cx, &can_go_back, &["rail-card", "rail-forget", "rail-continue"]);
    is_the_foot_of_two(&seen, "rail-forget", "rail-continue", "outside, with its session known");

    // With no session to go back to there is one word, and it is at the right as well.
    let cannot = plain_card(Agent {
        outside: Some(rail::Outside { host: "iTerm".into(), cwd: None, resume: None, quiet_secs: None }),
        ..agent(7, Look::Idle)
    });
    let seen = drawn_card(cx, &cannot, &["rail-card", "rail-forget"]);
    assert!(!seen.has("rail-continue"));
    assert!(is(right(seen.of("rail-forget")), f64::from(right(seen.of("rail-card"))) - INSET), "{:?}", seen.of("rail-forget"));
    rail::clear_slot_controls();
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_foot_of_a_computer_that_cannot_be_reached_is_at_the_right_with_try_again_last(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let gone = plain_card(Agent {
        how: None,
        gone: Some(rail::Gone { last_seen_secs: Some(90), agents: 2, waiting: 1, why: None, stuck: false }),
        ..agent(rail::UNREACHABLE, Look::Idle)
    });
    let seen = drawn_card(cx, &gone, &["rail-card", "rail-open", "rail-retry"]);
    is_the_foot_of_two(&seen, "rail-open", "rail-retry", "a computer that cannot be reached");
    rail::clear_slot_controls();
}
