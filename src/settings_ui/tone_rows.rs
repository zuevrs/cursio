//! The tone of each event (`notifications.working_tone` and the three like it; Rex Beta lets a person choose a sound for each of its states from a list, with a Play button): at the end of the line
//! of the event in the events card, a list of the eight tones (`config::SoundTone`) and a button that plays the one that is chosen. The Sound column of the card says WHETHER an event is toned and
//! this says WITH WHAT.
//!
//! The button plays one short tone and nothing else: no banner, no dot, no count. It plays only where the tone would be heard (the Sound switch of the event is on and no Focus holds the tones,
//! `notify_events::sound_mute`), at the volume of the page, and never over a tone that still sounds (`notify_events::Hold`). Where it would not be heard it plays nothing and the line of the event
//! says why. The keys are one for the window and not keys that a project may say, so the tone is faded in `This project` as the cells beside it are.

use super::notify_events::{Press, Why};
use super::*;
use crate::config::SoundTone;
use crate::config::grid::{State, Way};
use std::time::Instant;

/// What a tone is called in the list.
fn label(tone: SoundTone) -> &'static str {
    match tone {
        SoundTone::Tick => tr!("Tick"),
        SoundTone::Rise => tr!("Rise"),
        SoundTone::Fall => tr!("Fall"),
        SoundTone::Bell => tr!("Bell"),
        SoundTone::Chime => tr!("Chime"),
        SoundTone::Drop => tr!("Drop"),
        SoundTone::Knock => tr!("Knock"),
        SoundTone::Trill => tr!("Trill"),
    }
}

/// The ids that a script clicks for a state: the list (`select-ID`, its rows `ID-WORD`) and the pick that a word of the list is.
fn list_of(state: State) -> (&'static str, fn(SoundTone) -> Pick) {
    match state {
        State::Working => ("sound-working", Pick::WorkingTone as fn(SoundTone) -> Pick),
        State::Needs => ("sound-needs", Pick::NeedsTone as fn(SoundTone) -> Pick),
        State::Error => ("sound-error", Pick::ErrorTone as fn(SoundTone) -> Pick),
        State::Done => ("sound-done", Pick::DoneTone as fn(SoundTone) -> Pick),
    }
}

impl SettingsView {
    /// The tone of one event as it stands at the end of its line: the list of the eight tones, with the one that the file has chosen, and the button that plays it. A word taken from the list is a
    /// pick that writes that state's key; the button plays what stands in the list when it is pressed (`play_pressed`). `mute` is what keeps the tone quiet now, and the button says it when it is rested on.
    pub(super) fn tone_block(&self, at: usize, state: State, mute: Option<Why>, cx: &mut Context<Self>) -> Div {
        let (id, pick) = list_of(state);
        let options = SoundTone::ALL.map(|tone| (label(tone), tone));
        let list = self.segments(id, &options, self.config.notifications.tone_of(state), pick, cx);
        // The button is a stop of the Tab key, with the one ring of the app, so that a hand that stays on the keyboard plays a tone as a pointer does (Enter and Space press it).
        let theme = self.theme;
        let name = format!("play-sound-{}", state.word());
        let stop = self.stop(&name, cx);
        let ring = self.ringed(&stop);
        let play = named(
            controls::icon_button(("play-sound", at), assets::PLAY, theme)
                .on(Tone::Card)
                .tip(mute.map_or(tr!("Play this sound"), Why::words), None)
                .track_focus(&stop.tab_stop(true))
                .when(ring, move |button| button.shadow(controls::focus_ring(&theme)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.play_pressed(state, cx))),
            move || name.clone(),
        );
        div().flex_none().flex().items_center().gap(px(controls::SM)).child(list).child(play)
    }

    /// A press on the button of an event: one tone, and only where nothing keeps it quiet. The tone is the one that stands in the list now; the window plays it at the volume of the page
    /// (`SettingsEvent::PlayTone`). Where the tone would not be heard, nothing is played and the line of the event says why until the reason is gone; a press while the last tone of the page
    /// still sounds is let go of.
    fn play_pressed(&mut self, state: State, cx: &mut Context<Self>) {
        // A Focus may have begun since the page looked: the Mac is asked again, and it answers without a question to the person.
        self.events.focus = self.permissions_system.focus();
        let masters = self.masters();
        let told = &self.config.notifications;
        let on = told.cell(state, Way::Sound, self.config.dock_badge_counts());
        let tone = told.tone_of(state);
        match self.events.hold.press(Instant::now(), notify_events::sound_mute(on, masters)) {
            Press::Plays => {
                self.events.told = None;
                cx.emit(SettingsEvent::PlayTone(tone));
            }
            Press::Muted(_) => self.events.told = Some(state),
            Press::Sounding => {}
        }
        cx.notify();
    }
}
