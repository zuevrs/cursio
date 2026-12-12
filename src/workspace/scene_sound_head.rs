//! The speaker in the head of a Thread whose scene has a sound.
//!
//! One icon button of the head's own size, after the sign of Find, turns the sound of the scene on and off; it is drawn only where the Thread wears a scene that has a sound (Koi Pond, Falling Sand) and
//! the build has a speaker to reach. While the sound is off it comes with the head, as the head's other buttons do; while it is on it stays, lit as a button that is picked, where the eye finds it over any picture, so that a Thread
//! that is making a sound always shows the way to end it. Two lines of the pane's menu set how loud it is and whether the steady sound plays or only the short cues, while it is on; a head with no room for the speaker has a third, which does
//! what the button does. What the sound is, and when it plays, is `chat_ui::scene_paint::sound`; the choices are the person's, kept for every Thread (`sound::prefs`).

use super::pane_view::HeaderMenuDo;
use super::*;
use crate::chat_ui::backdrops::{self, SceneSpeaker};
use crate::config::SoundVolume;

/// What the speaker says when it is rested on, and the line of the pane's menu that takes its place where the head has no room.
const TURN_ON: &str = tr_const!("Turn on the sound of this scene");
const TURN_OFF: &str = tr_const!("Turn off the sound of this scene");

/// The word of a volume, as the line of the menu says it.
fn volume_word(volume: SoundVolume) -> &'static str {
    match volume {
        SoundVolume::Quiet => tr!("Quiet"),
        SoundVolume::Normal => tr!("Normal"),
        SoundVolume::Loud => tr!("Loud"),
    }
}

/// The lines of the pane's menu for the sound of the scene: the line that does what the speaker does where the head has no room for it (`room`: the speaker is drawn), and the volume and the
/// ambience while the sound is on. While it is off they have nothing to set and nothing to say why, so they are left out and not greyed.
fn sound_rows(speaker: SceneSpeaker, room: bool) -> Vec<(String, String, HeaderMenuDo, bool)> {
    let mut rows = Vec::new();
    if !room {
        rows.push(((if speaker.on { tr!(TURN_OFF) } else { tr!(TURN_ON) }).to_string(), "scene-sound".to_string(), HeaderMenuDo::SceneSound, true));
    }
    if speaker.on {
        rows.push((tr_f!("Scene volume: {word}", word = volume_word(speaker.volume)), "scene-sound-volume".to_string(), HeaderMenuDo::SceneVolume, true));
        rows.push((tr_f!("Scene ambience: {word}", word = if speaker.ambience { tr!("On") } else { tr!("Off") }), "scene-sound-ambience".to_string(), HeaderMenuDo::SceneAmbience, true));
    }
    rows
}

impl Workspace {
    /// The speaker of the scene that the Thread in a pane wears: none where the pane shows no Thread, the scene has no sound, or the build has no speaker.
    pub(super) fn head_speaker(&self, id: PaneId, cx: &gpui_kit::App) -> Option<SceneSpeaker> {
        let pane = self.panes.get(&id)?;
        if !pane.shows_chat() {
            return None;
        }
        pane.chat.as_ref()?.read(cx).scene_speaker(cx)
    }

    /// The speaker of the head: the picture says what a press does not yet (a speaker with waves when the sound is on, one with a stroke through it when it is off), and the name is the same for both, so a
    /// script finds it where it was.
    pub(super) fn sound_sign(&self, id: PaneId, group: SharedString, menu_open: bool, speaker: SceneSpeaker, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let words = if speaker.on { tr!(TURN_OFF) } else { tr!(TURN_ON) };
        probe::named(
            controls::icon_button(("pane-sound", id), if speaker.on { assets::VOLUME_HIGH } else { assets::VOLUME_OFF }, theme)
                .chrome()
                // On, it stays lit as a button that is picked, so that it reads over any picture and says what the sound is without a hand over the head.
                .selected(speaker.on)
                .when(!speaker.on, |button| button.shown_with(group))
                .when(!menu_open, |button| button.tip(words, None))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.focus_pane(id, window, cx);
                    this.press_scene_sound(cx);
                })),
            move || format!("pane-sound-{id}"),
        )
        .into_any_element()
    }

    /// The lines of the pane's menu for the sound of the scene (`sound_rows`).
    pub(super) fn scene_sound_rows(&self, id: PaneId, room: bool, cx: &gpui_kit::App) -> Vec<(String, String, HeaderMenuDo, bool)> {
        self.head_speaker(id, cx).map(|speaker| sound_rows(speaker, room)).unwrap_or_default()
    }

    /// A press on the speaker, or on its line of the menu.
    pub(super) fn press_scene_sound(&mut self, cx: &mut Context<Self>) {
        backdrops::toggle_scene_sound();
        self.scene_sound_changed(cx);
    }

    /// A press on the line of the volume.
    pub(super) fn press_scene_volume(&mut self, cx: &mut Context<Self>) {
        backdrops::next_scene_volume();
        self.scene_sound_changed(cx);
    }

    /// A press on the line of the ambience.
    pub(super) fn press_scene_ambience(&mut self, cx: &mut Context<Self>) {
        backdrops::toggle_scene_ambience();
        self.scene_sound_changed(cx);
    }

    /// The choice was kept: every head says it, and every Thread is drawn again, so that its scene hears it in the next frame whether or not the scene moves.
    fn scene_sound_changed(&mut self, cx: &mut Context<Self>) {
        for chat in self.panes.values().filter_map(|pane| pane.chat.clone()) {
            chat.update(cx, |_, cx| cx.notify());
        }
        cx.notify();
    }
}

#[cfg(test)]
#[path = "scene_sound_head_tests.rs"]
mod tests;
