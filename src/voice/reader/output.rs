//! Where a reading gets its voice, and what a platform's voice has to do to be one.
//!
//! The boundary is a trait that knows no platform, `voice::turns::Speaker` (the Mac's voice, a stand-in that says nothing, a platform's own): text and a number
//! go in, and the order in which the numbers ended comes out. Nothing in a reading (`reading`), in what it keeps (`floor`) or in the Thread that asks for it
//! knows which voice it has, so a platform is added at ONE place, `system`, without a line of the Thread or of the reading changing.
//!
//! # What a voice promises (the contract of an adapter)
//!
//! A reading calls five things of it, always from the thread that draws the window, one after the other:
//!
//! - `prepare` may be called any number of times, before the first piece and never while something is being said. It sets up what the first piece would wait
//!   for (the system's engine, the list of installed voices) and does not speak. It does not wait for the system more than a few milliseconds.
//! - `speak(id, text, language)` BEGINS to say `text` and returns at once: it never waits for the voice to finish, and never says anything of its own. `text`
//!   is plain sentences of at most a few hundred letters, in any script, and is SAID AS IT IS: a text that looks like markup (`<speak>`, `&amp;`) is words, so
//!   an adapter uses the engine's plain-text call and never the one that reads markup. `language` is the tag of the paragraph's language (`ru`, `en-GB`) or empty,
//!   a tie-breaker for text that does not show its own language: the voice follows the text. Where no voice that is INSTALLED speaks the language it fails with
//!   `NoVoice::Language(tag)`, where this computer or build has none at all with `NoVoice::Unavailable`, for any other reason with `NoVoice::Failed(why)`; in each
//!   case nothing is said, nothing is downloaded and nothing is sent anywhere. A `speak` while something else is being said ends that at once, and its end is
//!   reported as `Spoke::Cut` or not at all, never as `Spoke::Finished`.
//! - `stop(id)` silences `id` at once when it is the one being said, and does nothing for any other number. What the system says of it afterwards (a callback
//!   from its own thread that comes late) is never reported by `poll`.
//! - `poll()` gives, oldest first, how each speech ended since it was last asked, and each at most once: `Finished` (said to its end), `Cut` (something other than
//!   `stop` ended it) or `Failed`. The system's callbacks come from threads of its own and only put what happened on a queue that `poll` empties: no callback
//!   runs a line of the program or touches a window.
//! - `busy()` is true while something is being said or an end is waiting to be polled.
//!
//! A voice takes no microphone, makes no network call, writes no file and keeps no text; when it is dropped it falls silent and tells nobody anything.
//! `contract_tests` runs these promises against a voice that can be made to end what it says, so that each platform's adapter is tried by the same test.
//!
//! # Adding a platform
//!
//! Write the adapter as a `Speaker` beside the Mac's (`voice::turns::speak`, which holds the choice of an installed voice for a language as plain functions
//! that run anywhere: `language_of`, `choose`), and return it from `voice::turns::speak::system` for that platform instead of `Mute`: that function is the one place
//! that decides, for the conversation and for a reading alike. A Windows adapter belongs there, behind `#[cfg(windows)]`, and is tried with `contract_tests::holds`
//! on a stand-in of the system's engine before any sound is made.

use crate::voice::turns::{Speaker, system_voice};

/// The voice of this build: the Mac's own where this is a Mac, a stand-in that makes no sound in a window that is drawn for a test or a scripted run, and none
/// where the platform has no adapter yet (a reading then says that it has no voice).
pub(crate) fn system() -> Box<dyn Speaker> {
    system_voice()
}

/// A pack can declare a locale in its sidecar. A saved model with no such
/// metadata still works. Never infer its language from the file name or an
/// unrelated installed narrator. The worker checks this before starting Piper.
#[cfg(any(target_os = "macos", windows, test))]
pub(crate) fn check_pack_language(code: Option<&str>, wanted: Option<&str>) -> Result<(), crate::voice::turns::NoVoice> {
    let Some(code) = code else { return Ok(()) };
    let mut parts = code.split(['-', '_']);
    let model = parts.next().unwrap_or_default();
    if (2..=3).contains(&model.len())
        && model.bytes().all(|c| c.is_ascii_alphabetic())
        && !model.eq_ignore_ascii_case("und")
        && parts.all(|part| (1..=8).contains(&part.len()) && part.bytes().all(|c| c.is_ascii_alphanumeric()))
        && wanted.is_none_or(|tag| tag.split(['-', '_']).next().is_some_and(|primary| primary.eq_ignore_ascii_case(model)))
    {
        return Ok(());
    }
    Err(crate::voice::turns::NoVoice::Failed(
        tr!("Choose a Piper model for this language or select System in Dictation").to_string()
    ))
}

#[cfg(test)]
pub(crate) mod contract_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::reader::fake::Script;

    #[test]
    fn a_declared_pack_language_is_checked_again_on_retry() {
        let wanted = Some("pt-PT");
        for declared in ["es_ES", "und", "", "ptx", "pt\0_BR", "pt,es", "pt_../de", "pt--BR", "pt_XX\0"] {
            assert!(check_pack_language(Some(declared), wanted).is_err());
        }
        assert!(check_pack_language(Some("PT_br"), wanted).is_ok());
        assert!(check_pack_language(Some("pt"), Some("pt-AO")).is_ok());
        assert!(check_pack_language(None, wanted).is_ok());
        assert!(check_pack_language(Some("ja_JP"), None).is_ok());
    }

    #[test]
    fn neutral_text_skips_matching_but_still_requires_valid_declared_metadata() {
        for damaged in ["", "und", "nl_", "4a", "fr/CA", "ar_١"] {
            assert!(check_pack_language(Some(damaged), None).is_err());
        }
        assert!(check_pack_language(Some("sr_Latn_RS"), None).is_ok());
        assert!(check_pack_language(None, None).is_ok());
    }

    #[test]
    fn the_stand_in_of_the_tests_keeps_every_promise_of_a_voice() {
        let script = Script::default();
        let mut voice = script.voice();
        let ended = script.clone();
        contract_tests::holds(&mut voice, &mut || ended.finish());
    }

    #[test]
    fn the_voice_of_a_window_drawn_for_a_test_makes_no_sound_and_is_a_voice() {
        // The system's own voice, as a window of a test is given it, says nothing aloud and has no more to say of itself than a voice does.
        let mut voice = system();
        voice.prepare();
        assert!(!voice.busy());
        assert!(voice.poll().is_empty());
    }
}
