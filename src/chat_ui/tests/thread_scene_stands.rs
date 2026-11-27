//! Where a background stands in a Thread (A1145: a scene that left with the first message was seen on the start screen only): the picture or the scene of the list stays behind a conversation under
//! a stronger veil, the field of letters keeps its rule of the empty room, and a state or a sheet over the pane takes every one of them away. The words stay as legible as the look lint asks.

use crate::chat_ui::backdrops::{self, CALM_SECONDS, CONVERSATION_SHARE, Calm, Draw, LIST, Room, Stands, bearable, calm_of, calmed};
use crate::plugin_scenes::SceneData;
use crate::theme::{FAINT_LEAST, Theme, contrast, over, schemes};
use gpui_kit::Hsla;
use std::sync::Arc;
use std::time::{Duration, Instant};

const EMPTY: Room = Room { empty: true, open: false, sheet: false };
const STARTING: Room = Room { empty: true, open: true, sheet: false };
const TALKING: Room = Room { empty: false, open: true, sheet: false };
const COVERED: Room = Room { empty: false, open: false, sheet: false };

fn scene_draw() -> Draw {
    Draw::Scene(Arc::new(SceneData::sample("forest", "dawn", "Forest dawn")))
}

#[test]
fn every_entry_of_the_list_says_where_it_stands() {
    let stands: Vec<(&str, Stands)> = LIST.iter().map(|entry| (&*entry.key, entry.draw.stands())).collect();
    assert_eq!(
        stands,
        [
            ("glyphs", Stands::EmptyRoom),
            ("off", Stands::EmptyRoom),
            ("aurora", Stands::BehindThread),
            ("dots", Stands::BehindThread),
            ("dusk", Stands::BehindThread)
        ],
        "the letters and the plain ground are the empty room's; the pictures drawn by code stand behind the Thread"
    );
    assert_eq!(scene_draw().stands(), Stands::BehindThread, "a plugin's scene stands behind the Thread");
}

#[test]
fn the_field_of_letters_and_the_plain_ground_are_the_empty_rooms_and_the_first_message_takes_them() {
    for stands in [Stands::EmptyRoom] {
        assert_eq!(calm_of(stands, EMPTY), Some(0.0), "the empty room has it, as the picture was fitted");
        assert_eq!(calm_of(stands, STARTING), Some(0.0), "and so has the start of a Thread whose agent is on its way");
        assert_eq!(calm_of(stands, TALKING), None, "a Thread with a conversation has none: the first message dissolves it");
        assert_eq!(calm_of(stands, COVERED), None, "and neither has a Thread that a state covers");
    }
}

#[test]
fn a_picture_or_a_scene_stays_behind_a_conversation_and_is_calm_there() {
    assert_eq!(calm_of(Stands::BehindThread, EMPTY), Some(0.0), "the empty room has it whole");
    assert_eq!(calm_of(Stands::BehindThread, STARTING), Some(0.0), "and so does the start");
    assert_eq!(calm_of(Stands::BehindThread, TALKING), Some(1.0), "a conversation has it at its calmest: the first message does not dissolve it");
    assert_eq!(calm_of(Stands::BehindThread, COVERED), None, "a state that covers the Thread (a session that loads, a program that could not start) takes it away as it takes the room's");
}

#[test]
fn a_sheet_over_the_pane_takes_every_background_away_whatever_the_thread_is() {
    for stands in [Stands::EmptyRoom, Stands::BehindThread] {
        for room in [EMPTY, STARTING, TALKING, COVERED] {
            assert_eq!(calm_of(stands, Room { sheet: true, ..room }), None, "{stands:?} {room:?}: the sheet covers the room");
        }
    }
}

#[test]
fn a_conversation_leaves_part_of_the_picture_and_never_more_than_the_empty_room_does() {
    assert_eq!(calmed(0.0), 1.0, "the empty room shows the picture as it was fitted");
    assert!((calmed(1.0) - CONVERSATION_SHARE).abs() < 1e-6, "a conversation leaves {CONVERSATION_SHARE} of it");
    assert!(CONVERSATION_SHARE > 0.0 && CONVERSATION_SHARE < 1.0, "some of it, and less than all");
    let steps: Vec<f32> = (0..=10).map(|step| calmed(step as f32 / 10.0)).collect();
    assert!(steps.windows(2).all(|pair| pair[1] <= pair[0]), "the calmer, the less: {steps:?}");
    assert_eq!((calmed(-1.0), calmed(2.0)), (1.0, CONVERSATION_SHARE), "a calm that is out of its range is held to it");
}

/// What a word reads over `under`, as the web counts contrast, the word being laid on it first where it lets some through.
fn reads(word: Hsla, under: Hsla) -> f32 {
    contrast(over(word, under), under)
}

#[test]
fn the_words_read_behind_a_conversation_at_least_as_well_as_in_the_empty_room_in_every_scheme() {
    // The strongest ink a picture may lay at its worst place, the share `bearable` leaves of it, and then what a conversation leaves of that share: the dim and the faint words read at least what the
    // look lint asks (or what they read on the bare pane where that is less) in the empty room, and no less behind a conversation.
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let ground = crate::chat_ui::pane(theme);
        for ink in [Hsla { a: 0.9, ..theme.text }, Hsla { a: 0.6, ..theme.accent }, Hsla { a: 1.0, h: 0.1, s: 0.8, l: 0.5 }] {
            let places = [vec![ink]];
            let share = bearable(&theme, &places);
            for calm in [0.0, 1.0] {
                let under = over(Hsla { a: ink.a * share * calmed(calm), ..ink }, ground);
                for (what, word) in [("text", theme.text), ("dim", theme.text_dim), ("faint", theme.text_faint)] {
                    let least = reads(word, ground).min(FAINT_LEAST);
                    assert!(reads(word, under) + 0.01 >= least, "{}: the {what} words read {:.2} at calm {calm}, least {least:.2}", scheme.name, reads(word, under));
                }
            }
        }
    }
}

fn started() -> Instant {
    Instant::now()
}

fn after(from: Instant, seconds: f32) -> Instant {
    from + Duration::from_secs_f32(seconds)
}

#[test]
fn a_thread_that_is_first_drawn_has_the_calm_it_asks_for_at_once() {
    let now = started();
    for asked in [0.0, 1.0] {
        let mut calm = Calm::default();
        assert_eq!(calm.step(Some(asked), now, false), asked, "a Thread that opens with a conversation in it has the conversation's strength from its first frame");
        assert!(calm.is_at(now), "and nothing is on its way");
    }
}

#[test]
fn the_calm_comes_over_half_a_second_by_the_clock_from_the_frame_that_sees_the_first_message() {
    let begin = started();
    let mut calm = Calm::default();
    assert_eq!(calm.step(Some(0.0), begin, false), 0.0, "the empty room");
    // A minute goes by with no frame (the room rests after twenty seconds), and the first message wakes it: the ramp begins at THAT frame, not a minute ago.
    let message = after(begin, 60.0);
    assert_eq!(calm.step(Some(1.0), message, false), 0.0, "the frame that sees the message is still the empty room's");
    assert!(!calm.is_at(message), "and the calm is on its way");
    let half = calm.step(Some(1.0), after(message, CALM_SECONDS / 2.0), false);
    assert!((half - 0.5).abs() < 0.01, "half of the half second is half: {half}");
    let early = calm.step(Some(1.0), after(message, CALM_SECONDS * 0.1), false);
    let late = calm.step(Some(1.0), after(message, CALM_SECONDS * 0.9), false);
    assert!(early < 0.1 && late > 0.9, "a curve with no slope at either end: {early} then {late}");
    assert_eq!(calm.step(Some(1.0), after(message, CALM_SECONDS), false), 1.0, "whole when the half second is over");
    assert!(calm.is_at(after(message, CALM_SECONDS)), "and nothing is on its way then");
    assert_eq!(calm.step(Some(1.0), after(message, 30.0), false), 1.0, "and it stays");
}

#[test]
fn a_calm_that_is_asked_again_does_not_start_over_and_one_that_goes_out_keeps_what_it_had() {
    let begin = started();
    let mut calm = Calm::default();
    calm.step(Some(0.0), begin, false);
    calm.step(Some(1.0), begin, false);
    let a_third = after(begin, CALM_SECONDS / 3.0);
    let first = calm.step(Some(1.0), a_third, false);
    let again = calm.step(Some(1.0), a_third, false);
    assert_eq!(first, again, "asking for what it is already going to does not begin the ramp again");
    // The Thread is emptied half way (a new conversation): the way back begins from where it is.
    let here = calm.step(Some(0.0), a_third, false);
    assert!((here - first).abs() < 1e-6, "the way back begins where the calm is: {here} and {first}");
    assert!(calm.step(Some(0.0), after(a_third, CALM_SECONDS), false) == 0.0, "and it comes to the empty room's strength");
    // A background that is on its way out (nothing asked for) keeps the calm it has.
    let mut going = Calm::default();
    going.step(Some(1.0), begin, false);
    assert_eq!(going.step(None, after(begin, 5.0), false), 1.0, "a dissolving background keeps its calm while it goes");
}

#[test]
fn where_the_window_may_not_move_the_calm_is_the_asked_one_at_once() {
    let begin = started();
    let mut calm = Calm::default();
    calm.step(Some(0.0), begin, true);
    assert_eq!(calm.step(Some(1.0), begin, true), 1.0, "a still picture is whole at once: there is no ramp in a window that asked for less motion");
    assert!(calm.is_at(begin), "and no frame is asked for");
    assert_eq!(calm.step(Some(0.0), begin, true), 0.0, "and the same on the way back");
}

#[test]
fn a_draw_made_from_the_setting_stands_where_its_word_says() {
    let all = backdrops::all();
    assert!(all.iter().all(|entry| matches!(entry.draw.stands(), Stands::EmptyRoom | Stands::BehindThread)), "every entry stands somewhere");
    let pictures = all.iter().filter(|entry| entry.draw.stands() == Stands::BehindThread).count();
    assert_eq!(pictures, 3, "of the five of the window three are pictures that stay (with no plugin's scene on)");
}
