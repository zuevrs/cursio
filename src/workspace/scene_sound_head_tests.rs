//! The speaker in the head as arithmetic, with no window: a head that has none is the head it was, and a head that has no room for it gives it up before anything else of the head that is its own to give.

use super::menus::{LineDo, MenuLine, pictured};
use super::pane_view::{ChipFit, HeaderChips, HeaderMenuDo, header_fit};
use crate::assets;

/// A head with a name, the form, the zoom and the sign of Find, with the speaker of a scene or without.
fn head(sound: bool) -> HeaderChips {
    HeaderChips { heading_chars: 12, form: true, zoomable: true, find: true, sound, ..Default::default() }
}

#[test]
fn a_head_without_a_scene_that_has_a_sound_has_no_speaker_at_any_width() {
    for width in (60..1700).step_by(7) {
        assert_eq!(header_fit(width as f32, head(false)).sound, ChipFit::Hidden, "width {width}");
    }
    assert_eq!(header_fit(900.0, head(true)).sound, ChipFit::Full, "a head with room shows it");
}

#[test]
fn a_head_that_has_no_room_for_the_speaker_gives_it_up_first_and_is_then_the_head_that_never_had_it() {
    let widths = || (60..1700).rev();
    let sound_goes = widths().find(|width| header_fit(*width as f32, head(true)).sound == ChipFit::Hidden).expect("the speaker is given up at some width");
    let find_goes = widths().find(|width| header_fit(*width as f32, head(true)).find == ChipFit::Hidden).expect("the sign of Find is given up at some width");
    assert!(sound_goes > find_goes, "the speaker goes at {sound_goes}, the sign of Find at {find_goes}");
    let between = header_fit((sound_goes - 1) as f32, head(true));
    assert_eq!((between.sound, between.find), (ChipFit::Hidden, ChipFit::Full), "at the first width that lacks the room the sign of Find is still there");
    // Wherever the speaker is not drawn, nothing else of the head is different from the head that has no speaker: no name was cut and no chip was given up for it.
    for width in widths() {
        let with = header_fit(width as f32, head(true));
        if with.sound == ChipFit::Hidden {
            assert_eq!(with, header_fit(width as f32, head(false)), "width {width}");
        }
    }
}

#[test]
fn the_three_lines_of_the_sound_of_a_scene_each_have_a_picture_of_their_own() {
    let line = |key: &str, what: HeaderMenuDo| pictured(MenuLine::new("words", key, "", LineDo::Head(what))).icon;
    let pictures = [
        line("scene-sound", HeaderMenuDo::SceneSound),
        line("scene-sound-volume", HeaderMenuDo::SceneVolume),
        line("scene-sound-ambience", HeaderMenuDo::SceneAmbience),
    ];
    assert_eq!(pictures, [Some(assets::VOLUME_HIGH), Some(assets::VOLUME_UP), Some(assets::AUDIO_LINES)]);
    assert!(pictures[0] != pictures[1] && pictures[1] != pictures[2] && pictures[0] != pictures[2], "two lines with one picture would be read as one act");
}
