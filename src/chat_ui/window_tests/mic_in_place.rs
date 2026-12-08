//! With nothing written the round button in Send's place is the microphone (the owner's A959, design66 `P2_A`; Cursor's field does it): the fill of a lit Send, the microphone in the
//! colour of the ground and no arrow, and the bare microphone that stood beside Send is not drawn, so that the model's chip stands further right by its room. With words written the arrow
//! Send comes back where the microphone stood and the bare microphone stands beside it, as it always did. Where dictation is off in the settings the muted arrow stays.

use super::composer_axis::{drawn_in, his_thread};
use super::menus_and_slash::slash_window;
use super::mentions_and_drafts::click_on;
use super::message_time::settle;
use super::*;

type Box4 = (f32, f32, f32, f32);

fn at(boxes: &std::collections::BTreeMap<String, Box4>, name: &str) -> Box4 {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(boxes, "chat-")))
}

/// The solid fills of the quads that lie wholly inside `at`, as the window paints them.
fn solid_fills_in(window: &Window, at: Box4) -> Vec<gpui_kit::Hsla> {
    let scale = window.scale_factor();
    let points = |value: gpui_kit::ScaledPixels| f64::from(value) as f32 / scale;
    window
        .painted_quads()
        .iter()
        .filter_map(|quad| {
            let (left, top) = (points(quad.bounds.origin.x), points(quad.bounds.origin.y));
            let (width, height) = (points(quad.bounds.size.width), points(quad.bounds.size.height));
            let inside = left >= at.0 - 0.5 && top >= at.1 - 0.5 && left + width <= at.0 + at.2 + 0.5 && top + height <= at.1 + at.3 + 0.5;
            quad.background.as_solid().filter(|fill| inside && fill.a > 0.001)
        })
        .collect()
}

/// Whether two colours are the same to a few millionths: a fill that is worked out in two places differs in the last digits of a float.
fn same_colour(a: gpui_kit::Hsla, b: gpui_kit::Hsla) -> bool {
    [(a.h, b.h), (a.s, b.s), (a.l, b.l), (a.a, b.a)].iter().all(|(x, y)| (x - y).abs() < 1e-5)
}

/// Dictation is off in the settings for as long as this is held, whether the test ends well or not (the flag is the thread's own, and a thread may run another test after this one).
struct DictationOff;

impl DictationOff {
    fn held() -> Self {
        render::dictation_off_in_test(true);
        DictationOff
    }
}

impl Drop for DictationOff {
    fn drop(&mut self) {
        render::dictation_off_in_test(false);
    }
}

/// The field has these words in it, and its flag of being empty is set as its change would set it (`set_value` makes no change that the view hears).
fn write(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, words: &str) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
        view.empty = words.trim().is_empty();
    });
}

#[gpui_kit::test]
fn with_nothing_written_the_round_button_in_sends_place_is_the_microphone_and_the_model_moves_right_by_the_room_of_the_bare_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    let (mic, model) = cx
        .update_window(handle, |_, window, cx| {
            let rest = drawn_in(window, cx, 900.0);
            let (mic, model) = (at(&rest, "chat-voice"), at(&rest, "chat-model-picker"));
            assert!(!rest.contains_key("chat-send"), "no arrow while nothing is written: {:?}", names_with(&rest, "chat-"));
            assert!((mic.2 - cards::SEND).abs() <= 0.5 && (mic.3 - cards::SEND).abs() <= 0.5, "the one round button of {}: {mic:?}", cards::SEND);
            // The fill is a lit Send's, and nothing else is filled in its box (no second round button under it).
            let theme = view.read(cx).theme;
            let lit = cards::send_colours(theme, true, false);
            assert_eq!(solid_fills_in(window, mic), vec![lit.fill], "the microphone is on the fill of a lit Send");
            assert_eq!(lit.text, pane(theme), "and it is written in the colour of the ground");
            (mic, model)
        })
        .unwrap();

    // Words written: the arrow stands where the microphone stood, and the bare microphone stands before it, 4 off. (The change reaches the Thread when the update that made it is over.)
    cx.update_window(handle, |_, window, cx| write(window, cx, &view, "fix the build")).unwrap();
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        let typed = drawn_in(window, cx, 900.0);
        let (send, bare, moved) = (at(&typed, "chat-send"), at(&typed, "chat-voice"), at(&typed, "chat-model-picker"));
        assert_eq!(send, mic, "the arrow comes back where the microphone stood");
        assert!((bare.2 - slots::HEIGHT).abs() <= 0.5 && (bare.3 - slots::HEIGHT).abs() <= 0.5, "the bare microphone is the round button of the bar: {bare:?}");
        assert!((send.0 - (bare.0 + bare.2) - slots::GAP).abs() <= 0.5, "it stands {} before the arrow: {bare:?} {send:?}", slots::GAP);
        let room = (model.0 - moved.0).abs();
        assert!((room - (slots::HEIGHT + slots::GAP)).abs() <= 1.0, "the model's chip is further right by the room of the bare microphone and the space after it, {}: {room}", slots::HEIGHT + slots::GAP);
        assert!(model.0 > moved.0, "further right with nothing written: {model:?} {moved:?}");
    })
    .unwrap();

    // The words taken out again: the microphone is back in Send's place.
    cx.update_window(handle, |_, window, cx| write(window, cx, &view, "")).unwrap();
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        let again = drawn_in(window, cx, 900.0);
        assert!(!again.contains_key("chat-send") && at(&again, "chat-voice") == mic, "{:?}", names_with(&again, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_the_microphone_in_sends_place_asks_for_dictation(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = slash_window(cx, his_thread());
    let (sender, mut asked) = futures::channel::mpsc::unbounded::<crate::summon::Command>();
    crate::summon::install(sender);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        click_on(window, cx, "chat-voice");
    })
    .unwrap();
    assert_eq!(asked.try_recv().ok(), Some(crate::summon::Command::Dictate), "the press is a tap of dictation, as the bare microphone's is");
}

#[gpui_kit::test]
fn where_dictation_is_off_in_the_settings_the_muted_arrow_stays(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    let _off = DictationOff::held();
    cx.update_window(handle, |_, window, cx| {
        let rest = drawn_in(window, cx, 900.0);
        let theme = view.read(cx).theme;
        let send = at(&rest, "chat-send");
        assert!((send.2 - cards::SEND).abs() <= 0.5 && (send.3 - cards::SEND).abs() <= 0.5, "the muted arrow is the round button of {}: {send:?}", cards::SEND);
        // Not `assert_eq!` on the colour: the muted fill is worked out again where it is painted, and the two differ in the seventh decimal of the lightness (0.17201376 and 0.17201373).
        let fills = solid_fills_in(window, send);
        let muted = cards::send_colours(theme, false, false).fill;
        assert!(fills.len() == 1 && same_colour(fills[0], muted), "and it is the muted fill: {fills:?} against {muted:?}");
    })
    .unwrap();
}
