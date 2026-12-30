//! The two devices of a conversation, as traits, so that a test puts its own in and a build that has no voice puts none.
//!
//! Nothing here blocks: a device is asked to do something and says what happened when it is asked (`poll`), from the thread that drives the
//! conversation. What the system calls back from its own threads waits in a queue until then, so that no callback of a device ever runs
//! conversation logic or touches the window.

use super::barge::{Processing, Route};
use super::ids::{CaptureId, SpeechId};
use super::state::{NoVoice, Spoke};
use crate::speech::{Access, Heard};
use std::time::Duration;

/// What the microphone's side has to tell.
#[derive(Clone, Debug, PartialEq)]
pub enum MicEvent {
    /// What the recognizer of a capture heard or said. A `Heard::Failed` with no words says that it ended without saying why.
    Heard(CaptureId, Heard),
    /// The system's answer to the question that `ask` raised.
    Access(Result<(), String>),
    /// The microphone went away from under a capture that was still listening (the input was pulled out, or the default one was changed), and the words that say so. The capture is let go of
    /// with this, nothing is opened in its place, and it is told once: a recognizer that failed or a room that is quiet is never this.
    Lost(CaptureId, String),
    /// On-device recognition found independent speech during playback. No text leaves the port yet.
    Interruption(CaptureId),
}

/// The microphone and the recognizer that listens to it: the system's own, the one that ordinary dictation uses.
pub trait Microphone {
    /// Device ownership is independent of segment ownership in a hands-free call.
    fn continuous(&mut self, _enabled: bool) {}
    fn local_recognition(&self) -> bool { false }
    fn playback(&mut self) {}
    fn mute_input(&mut self, _muted: bool) {}
    fn sample_clock(&self, _id: CaptureId) -> Option<std::sync::Arc<crate::speech::local::ear::SampleClock>> { None }
    #[cfg(target_os = "macos")]
    fn audio_tap(&self, _id: CaptureId, _tap: super::realtime::Tap) {}
    /// Whether the system lets Cursio listen.
    fn access(&self) -> Access;
    fn language_changed(&mut self, _language: &str) {}
    /// Asks the system, which shows its own question; the answer comes with `poll`.
    fn ask(&mut self);
    /// Opens the microphone for a capture, listening in `language` (empty: the system's), on this Mac where it can be.
    fn open(&mut self, id: CaptureId, language: &str, on_device: bool) -> Result<(), String>;
    /// Ask for echo suppression on the next capture. Only processing() can report whether it is active.
    fn open_processed(&mut self, id: CaptureId, language: &str, on_device: bool) -> Result<(), String> {
        self.open(id, language, on_device)
    }
    /// Closes the microphone and has the recognizer give its last words.
    fn stop(&mut self, id: CaptureId);
    fn stop_question(&mut self, id: CaptureId) { self.stop(id) }
    /// Closes the microphone and drops what was heard. A capture that is not open is no matter.
    fn cancel(&mut self, id: CaptureId);
    /// What happened since it was last asked, oldest first.
    fn poll(&mut self) -> Vec<MicEvent>;
    /// Something is open or asked, and `poll` has to be called while it is.
    fn busy(&self) -> bool;
    /// The person's informed yes to hearing through a service that is not on this computer, or the taking back of it. Only a system that has such a way takes it in (Windows' online
    /// dictation); every other ignores it. Nothing is ever recognized online without it.
    fn allow_online(&mut self, _yes: bool) {}
    /// Whether the microphone can be opened for its level alone, with no recognizer behind it, and handed to the recognizer with what it heard just before when a person is found
    /// in it. A port that was not built for both says no and is never asked for either. The answer is a fact about the port, not about the person's choice (`barge`).
    fn can_watch(&self) -> bool {
        false
    }
    /// What the system does to the sound of the capture that is open, read back from that capture: never what was asked of the system, and `Unknown` when nothing is open.
    fn processing(&self) -> Processing {
        Processing::Unknown
    }
    /// Opens the microphone for its level alone, for `id`: no recognizer is started and nothing it hears is recognized or sent, and what it keeps is the last moments in memory, for `adopt`.
    /// What comes of it is `Heard::Level` for `id` from `poll`, and `Heard::Failed` or `MicEvent::Lost` if it is lost: the conversation takes both the same way. It is only asked for while a
    /// reply is said, after the person asked for it (`barge`), and the system's own sign of an open microphone shows while it is open: it is the microphone, opened, and no meter that reads
    /// a device without a stream. Only a port that says `can_watch` is asked.
    fn watch(&mut self, id: CaptureId) -> Result<(), String> {
        let _ = id;
        Err(String::new())
    }
    /// Local simultaneous listening, or the ordinary level watch on ports without it.
    fn watch_reply(&mut self, id: CaptureId, _language: &str, _reply: &str) -> Result<(), String> {
        self.watch(id)
    }
    /// Closes a watch. One that is not open is no matter.
    fn unwatch(&mut self, id: CaptureId) {
        let _ = id;
    }
    /// Turns the watch into the talk `id`: the recognizer is given the sound from `preroll` before now, and what comes after, from the very microphone that is open, so that the first
    /// words of a person who spoke over the voice are not lost and no second microphone is opened. What is kept of the sound before is held in memory for this alone, is never written
    /// anywhere, and goes with the watch when it is not wanted. The talk listens in `language` (empty: the system's) as `open` would have it. A port that cannot, or whose microphone went,
    /// says why, and the person is told.
    fn adopt(&mut self, watch: CaptureId, id: CaptureId, preroll: Duration, language: &str, on_device: bool) -> Result<(), String> {
        let _ = (watch, id, preroll, language, on_device);
        Err(String::new())
    }
}

/// What hears the person's words before the conversation takes them: the screen control of the Thread, which a person may tell to stop while the agent works a window, or may speak
/// over. The conversation does not depend on it: with none, every word is the conversation's, as ever.
pub trait Overhear {
    /// The microphone was opened for the talk `id`, and the sound that it takes began `ago` before now: a talk that began by speaking over the voice has some from before it was opened. The words of
    /// the talk are never older than this, and what hears them may keep it to tell them from what was done after it. It is told before any word of the talk, and nothing is asked of it.
    fn opened(&mut self, _id: CaptureId, _ago: Duration) {}
    /// A person's sound began in the talk `id`, as the levels of its microphone say, before the recognizer could give a word of it. It is told once for each utterance, and nothing is asked of it. What
    /// hears the words may keep it to tell an utterance that began before a change of the share from one that began after it, which the words alone cannot say when the last of them is the only one.
    fn spoke(&mut self, _id: CaptureId) {}
    /// The words so far of the talk `id`, which may still change. Nothing is taken by them.
    fn partial(&mut self, id: CaptureId, words: &str);
    /// The last words of the talk `id`. True says that they were for something else and that has done with them: the conversation does not take them for a message.
    fn said(&mut self, id: CaptureId, words: &str) -> bool;
}

/// What says where the voice goes. It reads the system's answer and opens nothing, so it can be asked on every beat of a conversation.
pub trait Routes {
    fn route(&mut self) -> Route;
}

/// What says a reply aloud.
pub trait Speaker {
    /// The choice captured for this call can differ from Settings until the next call.
    fn local_service(&self) -> bool { false }
    /// Configure the voice for this conversation.
    #[cfg(any(target_os = "macos", windows))]
    fn call_voice(&mut self, _voice: &crate::config::VoiceConfig) {}
    /// A conversation begins: what the voice has to set up before its first reply is set up now, off the way of that reply.
    fn prepare(&mut self) {}
    /// The menu has already enumerated installed voices off the UI thread.
    fn prepare_preview(&mut self, _installed: &[super::speak::Voice]) {
        self.prepare();
    }
    /// Begins to say `text`. `language` is the person's own language as a tie-breaker for a text that does not show its own; the voice follows the
    /// text. Fails where there is no voice that could say it, and then nothing is said.
    fn speak(&mut self, id: SpeechId, text: &str, language: &str) -> Result<(), NoVoice>;
    /// Prepare one complete delta, without authorizing it to play.
    fn prefetch(&mut self, _id: SpeechId, _text: &str, _language: &str) {}
    fn discard_prefetch(&mut self) {}
    /// Stops what is said, at once. What is not said is no matter.
    fn stop(&mut self, id: SpeechId);
    /// Rendered mono samples and sample rate at interruption. System voices without
    /// a device clock still stop immediately and leave the position unknown.
    fn stop_with_progress(&mut self, id: SpeechId) -> Option<(u64, u32)> {
        self.stop(id);
        None
    }
    /// What ended since it was last asked, oldest first.
    fn poll(&mut self) -> Vec<(SpeechId, Spoke)>;
    /// What began to sound since it was last asked, oldest first, with the moment that the system said so. The sound comes after the ask (a voice is chosen and made first), and the conversation does not
    /// wait for it: it is only counted (`pace`). A voice that cannot tell says nothing.
    fn began(&mut self) -> Vec<(SpeechId, std::time::Instant)> {
        Vec::new()
    }
    fn busy(&self) -> bool;
    /// Whether what this voice says can still be heard: it is saying a text, or has been told to stop and the system has not yet stopped. A system with no echo cancellation has its microphone
    /// held back while this is true (`Turns`), so that the voice is never what the recognizer hears. A voice that stops at once, or says nothing aloud, is never audible.
    fn audible(&self) -> bool {
        false
    }
}

/// The voice of a window that is drawn for a test or a scripted run: nothing is said aloud, and the time that a voice would take is kept, so that the stage of
/// speaking can be looked at, stopped and waited out.
pub struct Quiet {
    per_word: std::time::Duration,
    saying: Option<(SpeechId, std::time::Instant, std::time::Duration)>,
}

impl Quiet {
    pub fn new(per_word: std::time::Duration) -> Quiet {
        Quiet { per_word, saying: None }
    }
}

impl Speaker for Quiet {
    fn speak(&mut self, id: SpeechId, text: &str, _: &str) -> Result<(), NoVoice> {
        let words = u32::try_from(text.split_whitespace().count().max(1)).unwrap_or(u32::MAX);
        self.saying = Some((id, std::time::Instant::now(), self.per_word.saturating_mul(words)));
        Ok(())
    }

    fn stop(&mut self, id: SpeechId) {
        if self.saying.is_some_and(|(live, ..)| live == id) {
            self.saying = None;
        }
    }

    fn poll(&mut self) -> Vec<(SpeechId, Spoke)> {
        match self.saying {
            Some((id, since, long)) if since.elapsed() >= long => {
                self.saying = None;
                vec![(id, Spoke::Finished)]
            }
            _ => Vec::new(),
        }
    }

    fn busy(&self) -> bool {
        self.saying.is_some()
    }
}

/// A speaker for a build, or a Mac, that has none: it says nothing, and says why.
pub struct Mute;

impl Speaker for Mute {
    fn speak(&mut self, _: SpeechId, _: &str, _: &str) -> Result<(), NoVoice> {
        Err(NoVoice::Unavailable)
    }

    fn stop(&mut self, _: SpeechId) {}

    fn poll(&mut self) -> Vec<(SpeechId, Spoke)> {
        Vec::new()
    }

    fn busy(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::ids::Call;
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_quiet_voice_says_nothing_and_ends_what_it_was_given_when_its_time_is_out() {
        let call = Call::next();
        let mut voice = Quiet::new(Duration::ZERO);
        assert!(!voice.busy());
        let id = SpeechId::new(call, 1);
        assert_eq!(voice.speak(id, "The suite is green. Two files changed.", ""), Ok(()));
        assert!(voice.busy(), "it is saying until it was asked what ended");
        assert_eq!(voice.poll(), vec![(id, Spoke::Finished)]);
        assert!(!voice.busy());
        assert!(voice.poll().is_empty(), "what ended is told once");
    }

    #[test]
    fn a_quiet_voice_that_is_stopped_tells_nothing_of_it_and_a_late_stop_of_another_changes_nothing() {
        let call = Call::next();
        let mut voice = Quiet::new(Duration::from_secs(3600));
        let (first, second) = (SpeechId::new(call, 1), SpeechId::new(call, 2));
        assert_eq!(voice.speak(first, "one two three", ""), Ok(()));
        voice.stop(second);
        assert!(voice.busy(), "the stop was for another");
        assert!(voice.poll().is_empty(), "and its time is not out");
        voice.stop(first);
        assert!(!voice.busy());
        assert!(voice.poll().is_empty());
    }
}
