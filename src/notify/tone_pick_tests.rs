//! The tone of each state and the Play button (b3507). A state plays the tone that the window said it has (`set_tones`), the one that it always had until then; a press on Play (`preview`) plays one
//! tone at once, whatever the cells of the grid, the gaps of the tones and a Focus say, and is no tone that a state asked for. A fake player stands where the sound service would be.

use super::*;
use crate::config::grid::{STATES, State};
use crate::config::{SoundTone, SoundVolume};
use std::cell::RefCell;

fn note(pane: u32, kind: Kind) -> Note {
    Note { machine: None, pane, kind, title: "Claude Code".to_string(), body: "it needs you".to_string(), anchor: None }
}

thread_local! {
    /// The tones that the seam was asked to play in this test (each test has a thread of its own), with the volume of each.
    static HEARD: RefCell<Vec<(SoundTone, SoundVolume)>> = const { RefCell::new(Vec::new()) };
}

fn hear(tone: SoundTone, volume: SoundVolume) {
    HEARD.with(|heard| heard.borrow_mut().push((tone, volume)));
}

fn heard() -> Vec<(SoundTone, SoundVolume)> {
    HEARD.with(|heard| heard.borrow().clone())
}

fn notifier() -> Notifier {
    let mut notifier = Notifier::new(true);
    notifier.tone_seam = hear;
    notifier
}

/// The kind of banner that a state is told as.
fn kind_of(state: State) -> Kind {
    match state {
        State::Working => Kind::Working,
        State::Needs => Kind::Waiting,
        State::Error => Kind::Failed,
        State::Done => Kind::Finished,
    }
}

/// The gaps of the tones are over, so that the next ask is a tone of its own.
fn gaps_over(notifier: &mut Notifier) {
    notifier.last_tone = Some(Instant::now().checked_sub(TONE_GAP + Duration::from_millis(100)).expect("the machine has been up for a minute"));
    notifier.recent.clear();
}

#[test]
fn each_state_plays_the_tone_picked_for_it_and_the_one_it_always_had_until_one_is_picked() {
    let mut notifier = notifier();
    for (state, always) in STATES.into_iter().zip([SoundTone::Tick, SoundTone::Rise, SoundTone::Fall, SoundTone::Bell]) {
        gaps_over(&mut notifier);
        assert!(notifier.tone(state, &note(1, kind_of(state))));
        assert_eq!(heard().last().map(|(tone, _)| *tone), Some(always), "{state:?} has the tone it always had");
    }
    notifier.set_tones([SoundTone::Knock, SoundTone::Trill, SoundTone::Drop, SoundTone::Chime]);
    for (state, picked) in STATES.into_iter().zip([SoundTone::Knock, SoundTone::Trill, SoundTone::Drop, SoundTone::Chime]) {
        gaps_over(&mut notifier);
        assert!(notifier.tone(state, &note(1, kind_of(state))));
        assert_eq!(heard().last().map(|(tone, _)| *tone), Some(picked), "{state:?} plays the tone that was picked for it");
    }
    assert_eq!(heard().len(), 8, "one tone for each ask");
    assert_eq!(notifier.tones(), (8, Some(State::Done)), "the record is of the states that asked");
    assert_eq!(notifier.played(), (Some(SoundTone::Chime), 0), "and says which tone went to the player last, and that no button was pressed");
}

#[test]
fn a_press_on_play_plays_that_tone_whatever_the_gaps_and_a_focus_say_and_is_no_tone_of_a_state() {
    fn focus_is_on() -> bool {
        true
    }
    let mut notifier = notifier();
    notifier.focus_seam = focus_is_on;
    assert!(!notifier.tone(State::Needs, &note(1, Kind::Waiting)), "a Focus is on: the tone of a state is kept quiet");
    assert!(heard().is_empty());
    notifier.preview(SoundTone::Chime);
    notifier.preview(SoundTone::Chime);
    assert_eq!(heard(), [(SoundTone::Chime, SoundVolume::Normal), (SoundTone::Chime, SoundVolume::Normal)], "the person asked for it: a Focus and a press a moment before do not hold it back");
    assert_eq!(notifier.played(), (Some(SoundTone::Chime), 2));
    assert_eq!((notifier.tones(), notifier.muted()), ((0, None), 1), "it is no tone that a state asked for, and the Focus kept only the one that was");
    notifier.set_volume(SoundVolume::Loud);
    notifier.preview(SoundTone::Knock);
    assert_eq!(heard().last(), Some(&(SoundTone::Knock, SoundVolume::Loud)), "it has the volume that is set, which is what the tones of the states have");
    // A press takes no place in the gaps: the first tone of a state after it is not held back by it.
    notifier.set_focus_mute(false);
    assert!(notifier.tone(State::Needs, &note(1, Kind::Waiting)));
    assert_eq!(heard().last(), Some(&(SoundTone::Rise, SoundVolume::Loud)));
}

#[test]
fn a_script_that_tells_nobody_keeps_the_record_of_a_press_and_plays_nothing() {
    let mut script = Notifier::new(false);
    assert!(std::ptr::fn_addr_eq(script.tone_seam, noop_tone as fn(SoundTone, SoundVolume)), "the empty seam");
    script.preview(SoundTone::Drop);
    assert_eq!(script.played(), (Some(SoundTone::Drop), 1), "the record is kept");
}
