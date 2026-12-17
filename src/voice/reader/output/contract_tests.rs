//! The promises of a voice (see the top of `output`), tried against any `Speaker`: the Mac's own is tried with a stand-in of the system's engine, and the
//! adapter of another platform is tried by the same function, so that what a reading relies on is one list that every voice is held to.

use crate::voice::turns::{Call, NoVoice, Speaker, SpeechId, Spoke};

/// Runs the promises against `voice`. `finish` makes the speech that is being said end by itself, as the system would when it came to its end (for a stand-in of
/// the engine: the end it would report).
pub(crate) fn holds(voice: &mut dyn Speaker, finish: &mut dyn FnMut()) {
    let call = Call::next();
    let first = SpeechId::in_reading(call, 1);
    let second = SpeechId::in_reading(call, 2);

    voice.prepare();
    voice.prepare();
    assert!(voice.poll().is_empty(), "preparing says nothing, and nothing ends");
    assert!(!voice.busy(), "nothing is said before it is asked");

    // `speak` begins and returns: it is not over when it returns.
    voice.speak(first, "The first sentence.", "en").expect("a voice for it");
    assert!(voice.busy());
    assert!(voice.poll().is_empty(), "a speech that has just begun has not ended");

    // What is said to its end is told once.
    finish();
    let told = voice.poll();
    assert_eq!(told, [(first, Spoke::Finished)], "an end is told once, as finished");
    assert!(voice.poll().is_empty(), "and not again");
    assert!(!voice.busy());

    // A stop silences at once and what is told of it after that is nothing.
    voice.speak(second, "The second sentence.", "").expect("a voice for it");
    voice.stop(first);
    assert!(voice.busy(), "a stop of a number that is not live is nothing");
    voice.stop(second);
    assert!(!voice.busy(), "a stop of the live one silences it");
    assert!(voice.poll().iter().all(|(_, how)| *how != Spoke::Finished), "a speech that was stopped never finishes");

    // Said again after a stop, and replaced by another: the first is cut, never finished.
    let third = SpeechId::in_reading(call, 3);
    let fourth = SpeechId::in_reading(call, 4);
    voice.speak(third, "A third.", "en").expect("a voice for it");
    voice.speak(fourth, "A fourth.", "en").expect("a voice for it");
    let told = voice.poll();
    assert!(told.iter().all(|(id, how)| *id != third || *how == Spoke::Cut), "a speech that was replaced is cut: {told:?}");
    voice.stop(fourth);
    assert!(!voice.busy());

    // Words that look like markup are words.
    let fifth = SpeechId::in_reading(call, 5);
    let said = voice.speak(fifth, "<speak>&amp; not markup</speak>", "en");
    assert!(matches!(said, Ok(()) | Err(NoVoice::Language(_)) | Err(NoVoice::Unavailable)), "{said:?}");
    voice.stop(fifth);
}
