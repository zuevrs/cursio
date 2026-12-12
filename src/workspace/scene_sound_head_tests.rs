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
fn the_volume_and_the_ambience_are_lines_of_the_menu_only_while_the_sound_is_on() {
    use super::sound_rows;
    use crate::chat_ui::backdrops::SceneSpeaker;
    use crate::config::SoundVolume;
    let speaker = |on: bool| SceneSpeaker { on, volume: SoundVolume::Normal, ambience: true };
    // MENDED to the new fact: the two lines were there while the sound was off, greyed and with no tip to say why; a line that cannot apply is left out.
    let keys = |on: bool, room: bool| -> Vec<String> {
        sound_rows(speaker(on), room)
            .into_iter()
            .map(|(_, key, _, enabled)| {
                assert!(enabled, "{key}: a line that is there can be used");
                key
            })
            .collect()
    };
    assert!(keys(false, true).is_empty(), "a head that draws the speaker has nothing in the menu while the sound is off");
    assert_eq!(keys(false, false), ["scene-sound"], "a head with no room for the speaker has its line and nothing to set");
    assert_eq!(keys(true, true), ["scene-sound-volume", "scene-sound-ambience"]);
    assert_eq!(keys(true, false), ["scene-sound", "scene-sound-volume", "scene-sound-ambience"]);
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
