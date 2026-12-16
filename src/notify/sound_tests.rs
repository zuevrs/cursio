//! The tones on Windows (`build209`, n3). What the grid's Sound column plays there is the tone the Mac plays (`tone::wav`: the bytes of a whole WAV
//! file that Cursio makes itself), handed to the system's sound service from memory (`os_sound::play`, `PlaySoundW`), once for each state and under the
//! rules of the Mac (`Notifier::tone`: a gap for a pane, a gap between tones, the person's own Sound cells asked by the caller). A fake player stands
//! where the service would be: a real sound is for a person's ears, and nothing here makes one.

use super::*;
use crate::config::grid::{STATES, State};
use crate::config::{SoundTone, SoundVolume};
use std::cell::RefCell;

fn note(pane: u32, kind: Kind) -> Note {
    Note { machine: None, pane, kind, title: "Claude Code".to_string(), body: "it needs you".to_string(), anchor: None }
}

thread_local! {
    /// The states whose tone the seam was asked to play in this test (each test has a thread of its own).
    static HEARD: RefCell<Vec<State>> = const { RefCell::new(Vec::new()) };
    /// The volume that each of those tones was asked at.
    static HEARD_AT: RefCell<Vec<SoundVolume>> = const { RefCell::new(Vec::new()) };
}

// The seam is given the sound and not the state since the sound of each state can be picked (b3507). A state that was picked nothing has the sound it always had, and
// these tests pick nothing, so the state is read back from its own sound (`tone_pick_tests` is about the picks).
fn hear(tone: SoundTone, volume: SoundVolume) {
    let state = STATES.into_iter().find(|state| SoundTone::default_of(*state) == tone).expect("the sound of one of the four states");
    HEARD.with(|heard| heard.borrow_mut().push(state));
    HEARD_AT.with(|heard| heard.borrow_mut().push(volume));
}

fn heard() -> Vec<State> {
    HEARD.with(|heard| heard.borrow().clone())
}

fn heard_at() -> Vec<SoundVolume> {
    HEARD_AT.with(|heard| heard.borrow().clone())
}

// Mended for b3507: the player is given a sound, one of eight, and not a state; the sound of each state is picked in Settings.
#[test]
fn the_tone_that_windows_plays_is_the_one_the_mac_plays_byte_for_byte() {
    for tone in SoundTone::ALL {
        let mut played: Vec<&'static [u8]> = Vec::new();
        let took = play_tone_with(tone, SoundVolume::Normal, |wav| {
            played.push(wav);
            true
        });
        assert!(took, "{tone:?}: the word of the player is given back");
        assert_eq!(played.len(), 1, "{tone:?}: the player was called once");
        assert_eq!(played[0], tone::wav(tone, SoundVolume::Normal).as_slice(), "{tone:?}: the tone of the Mac");
        assert!(played[0].starts_with(b"RIFF") && &played[0][8..12] == b"WAVE", "{tone:?}: a whole WAV file, as the service reads it");
        assert!(!play_tone_with(tone, SoundVolume::Normal, |_| false), "{tone:?}: a service that took nothing says so");
    }
}

#[test]
fn the_bytes_are_kept_for_the_run_because_the_service_reads_them_while_the_sound_plays() {
    for each in SoundTone::ALL {
        let (first, second) = (tone::kept(each, SoundVolume::Normal), tone::kept(each, SoundVolume::Normal));
        assert!(std::ptr::eq(first, second), "{each:?}: the same memory each time, not made again for each tone");
    }
    // Eight sounds, eight different ones: no sound is given another's.
    for (at, each) in SoundTone::ALL.iter().enumerate() {
        for other in &SoundTone::ALL[at + 1..] {
            assert_ne!(tone::kept(*each, SoundVolume::Normal), tone::kept(*other, SoundVolume::Normal), "{each:?} and {other:?} sound the same");
        }
    }
}

#[test]
fn a_tone_reaches_the_player_once_for_each_tone_that_is_played_and_under_the_gaps_of_the_mac() {
    let mut notifier = Notifier::new(true);
    notifier.tone_seam = hear;
    assert!(notifier.tone(State::Needs, &note(1, Kind::Waiting)));
    assert_eq!(heard(), [State::Needs], "an ask, played");
    assert!(!notifier.tone(State::Needs, &note(1, Kind::Waiting)), "the same pane again at once");
    assert!(!notifier.tone(State::Error, &note(2, Kind::Failed)), "another pane a moment later joins the first tone, it is no chord");
    assert_eq!(heard(), [State::Needs], "what the notifier did not play did not reach the player");
    // The gaps are over: the pane has had its gap and so has the tone. The same ask is played again, once.
    let ago = |by: Duration| Instant::now().checked_sub(by).expect("the machine has been up for a minute");
    notifier.last_tone = Some(ago(TONE_GAP + Duration::from_millis(100)));
    notifier.recent.clear();
    assert!(notifier.tone(State::Needs, &note(1, Kind::Waiting)));
    assert_eq!(heard(), [State::Needs, State::Needs], "played again once the gaps were over");
}

#[test]
fn a_script_that_tells_nobody_keeps_the_record_and_plays_nothing() {
    // The notifier of a script plays through the empty seam: the system's sound service is never called from a run of the scripts.
    let mut script = Notifier::new(false);
    assert!(std::ptr::fn_addr_eq(script.tone_seam, noop_tone as fn(SoundTone, SoundVolume)), "the empty seam");
    assert!(script.tone(State::Done, &note(3, Kind::Finished)));
    assert_eq!(script.tones(), (1, Some(State::Done)), "the record is kept");
    // A build of tests never reaches the sound service, even for the notifier that tells the system (`cfg!(test)` in `Notifier::new`).
    assert!(std::ptr::fn_addr_eq(Notifier::new(true).tone_seam, noop_tone as fn(SoundTone, SoundVolume)));
}

#[test]
fn the_player_is_given_the_volume_that_was_set_and_the_normal_one_when_none_was() {
    let mut notifier = Notifier::new(true);
    notifier.tone_seam = hear;
    assert!(notifier.tone(State::Done, &note(1, Kind::Finished)));
    assert_eq!(heard_at(), [SoundVolume::Normal], "the volume the tones always had, until one is set");
    // The gaps are over each time, so that each ask is a tone of its own.
    let over = |notifier: &mut Notifier| {
        notifier.last_tone = Some(Instant::now().checked_sub(TONE_GAP + Duration::from_millis(100)).expect("the machine has been up for a minute"));
        notifier.recent.clear();
    };
    over(&mut notifier);
    notifier.set_volume(SoundVolume::Loud);
    assert!(notifier.tone(State::Done, &note(1, Kind::Finished)));
    over(&mut notifier);
    notifier.set_volume(SoundVolume::Quiet);
    assert!(notifier.tone(State::Error, &note(2, Kind::Failed)));
    assert_eq!(heard_at(), [SoundVolume::Normal, SoundVolume::Loud, SoundVolume::Quiet], "each tone is played at the volume that stood when it was asked for");
    assert_eq!(heard(), [State::Done, State::Done, State::Error]);
}

#[test]
fn windows_keeps_one_tone_for_each_sound_and_volume_and_plays_the_one_that_was_asked_for() {
    for each in SoundTone::ALL {
        let mut played: Vec<&'static [u8]> = Vec::new();
        for volume in SoundVolume::ALL {
            assert!(play_tone_with(each, volume, |wav| {
                played.push(wav);
                true
            }));
            assert_eq!(played.last().copied(), Some(tone::wav(each, volume).as_slice()), "{each:?} at {volume:?}: the tone that tone.rs makes at that volume");
            assert!(std::ptr::eq(tone::kept(each, volume), tone::kept(each, volume)), "{each:?} at {volume:?}: the same memory each time");
        }
        assert_ne!(played[0], played[1], "{each:?}: quiet is not normal");
        assert_ne!(played[1], played[2], "{each:?}: loud is not normal");
    }
}
