//! The sound of each state (`notifications.working_tone` and the three like it; b3507; Rex Beta lets a person choose a sound for each of its states from a list, with a Play button): in the fold
//! `Sounds` of the Notifications page, four rows, one for each state, each a list of the eight tones (`config::SoundTone`) and a button that plays the one that is chosen. The grid's Sound column
//! says WHETHER a state is toned and these rows say WITH WHAT. The button plays whatever the switches say, in a Focus too (a person who asks to hear a tone hears it), at the volume of the page.
//! The keys are one for the window and not keys that a project may say, so the rows are dimmed in `This project` as the rows of such a setting are.

use super::*;
use crate::config::SoundTone;
use crate::config::grid::{STATES, State};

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

/// The title of the row of a state: it says what the row is without the heading over it, since a search lists a row by its title alone.
pub(super) fn title(state: State) -> &'static str {
    match state {
        State::Working => tr!("Working sound"),
        State::Needs => tr!("Needs you sound"),
        State::Error => tr!("Error sound"),
        State::Done => tr!("Done sound"),
    }
}

/// The words that find the row of a state besides its title: the sounds, what a person would call the thing, and the state in other words.
pub(super) fn words(state: State) -> &'static str {
    match state {
        State::Working => "sound tone play listen hear tick rise fall bell chime drop knock trill notifications working busy begins starts",
        State::Needs => "sound tone play listen hear tick rise fall bell chime drop knock trill notifications needs you asks asking waiting blocked permission question",
        State::Error => "sound tone play listen hear tick rise fall bell chime drop knock trill notifications error failed failure stopped",
        State::Done => "sound tone play listen hear tick rise fall bell chime drop knock trill notifications done finished complete ready",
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

/// What the search is given of the card: a row for each state, as the page has them.
pub(super) fn searchable() -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
    STATES.into_iter().map(|state| (title(state), String::new(), words(state), None)).collect()
}

impl SettingsView {
    /// The four rows, one for each state, which the fold `Sounds` of the Notifications page holds.
    pub(super) fn tone_rows(&self, cx: &mut Context<Self>) -> Vec<Item> {
        STATES.into_iter().enumerate().map(|(at, state)| self.tone_row(at, state, cx)).collect()
    }

    /// The row of one state: the list of the eight tones, with the one that the file has chosen, and the button that plays it. A word taken from the list is a pick that writes that state's key;
    /// the button asks the window to play (`SettingsEvent::PlayTone`) the tone that stands in the list when it is pressed.
    fn tone_row(&self, at: usize, state: State, cx: &mut Context<Self>) -> Item {
        let (id, pick) = list_of(state);
        let options = SoundTone::ALL.map(|tone| (label(tone), tone));
        let list = self.segments(id, &options, self.config.notifications.tone_of(state), pick, cx);
        let play = named(
            controls::icon_button(("play-sound", at), assets::PLAY, self.theme)
                .on(Tone::Card)
                .tip(tr!("Play this sound"), None)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let tone = this.config.notifications.tone_of(state);
                    cx.emit(SettingsEvent::PlayTone(tone));
                })),
            move || format!("play-sound-{}", state.word()),
        );
        self.row(title(state), "", words(state), div().flex().items_center().gap(px(controls::SM)).child(list).child(play))
    }
}
