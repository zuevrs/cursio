//! The tones on Windows (`build209`, n3). What the grid's Sound column plays there is the tone the Mac plays (`tone::wav`: the bytes of a whole WAV
//! file that Cursio makes itself), handed to the system's sound service from memory (`os_sound::play`, `PlaySoundW`), once for each state and under the
//! rules of the Mac (`Notifier::tone`: a gap for a pane, a gap between tones, the person's own Sound cells asked by the caller). A fake player stands
//! where the service would be: a real sound is for a person's ears, and nothing here makes one.

use super::*;
use crate::config::grid::{STATES, State};
use std::cell::RefCell;

fn note(pane: u32, kind: Kind) -> Note {
    Note { machine: None, pane, kind, title: "Claude Code".to_string(), body: "it needs you".to_string() }
}

thread_local! {
    /// The states whose tone the seam was asked to play in this test (each test has a thread of its own).
    static HEARD: RefCell<Vec<State>> = const { RefCell::new(Vec::new()) };
}

fn hear(state: State) {
    HEARD.with(|heard| heard.borrow_mut().push(state));
}

fn heard() -> Vec<State> {
    HEARD.with(|heard| heard.borrow().clone())
}

#[test]
fn the_tone_that_windows_plays_for_a_state_is_the_one_the_mac_plays_byte_for_byte() {
    for state in STATES {
        let mut played: Vec<&'static [u8]> = Vec::new();
        let took = play_tone_with(state, |wav| {
            played.push(wav);
            true
        });
        assert!(took, "{state:?}: the word of the player is given back");
        assert_eq!(played.len(), 1, "{state:?}: the player was called once");
        assert_eq!(played[0], tone::wav(state).as_slice(), "{state:?}: the tone of the Mac");
        assert!(played[0].starts_with(b"RIFF") && &played[0][8..12] == b"WAVE", "{state:?}: a whole WAV file, as the service reads it");
        assert!(!play_tone_with(state, |_| false), "{state:?}: a service that took nothing says so");
    }
}

#[test]
fn the_bytes_are_kept_for_the_run_because_the_service_reads_them_while_the_sound_plays() {
    for state in STATES {
        let (first, second) = (tone::kept(state), tone::kept(state));
        assert!(std::ptr::eq(first, second), "{state:?}: the same memory each time, not made again for each tone");
    }
    // Four states, four sounds: no state is given another's.
    for (at, state) in STATES.iter().enumerate() {
        for other in &STATES[at + 1..] {
            assert_ne!(tone::kept(*state), tone::kept(*other), "{state:?} and {other:?} sound the same");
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
    assert!(std::ptr::fn_addr_eq(script.tone_seam, noop_tone as fn(State)), "the empty seam");
    assert!(script.tone(State::Done, &note(3, Kind::Finished)));
    assert_eq!(script.tones(), (1, Some(State::Done)), "the record is kept");
    // A build of tests never reaches the sound service, even for the notifier that tells the system (`cfg!(test)` in `Notifier::new`).
    assert!(std::ptr::fn_addr_eq(Notifier::new(true).tone_seam, noop_tone as fn(State)));
}
