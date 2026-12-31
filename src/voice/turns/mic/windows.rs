//! The microphone of a conversation on Windows: the port of `speech::windows` (`WindowsMic`), with what a conversation asks of it that the port leaves to its caller.
//!
//! - The microphone counts as open for the whole program while a capture is (`speech::hold_microphone`), so that dictation and the trial of Settings, which look before they open one, find it
//!   taken; and a conversation does not open one while one of them holds it.
//! - A permission that is taken away while a capture goes on is told as that (`MicEvent::Access(Err)`), which pauses the conversation with the way to allow it again in view, and not as a failure
//!   of the recognizer, which a person takes for something that another press mends.
//! - The person's yes to hearing online is passed to the port, which keeps it in memory for as long as it lives: it is the person's, given for this run, and written nowhere.
//! - A talk that is asked to stop is passed on to the port at once. The port keeps its microphone open for the tail of the talk before its recognizer is asked for its last words (`Limits::tail`, as the
//!   Mac's does), and for no tail when the talk has stood still: a person lets go of the key a moment before they have done, and a recognizer that is told to finish stops taking the sound at once,
//!   SAPI's and the online one alike. The tail is the port's alone, which has the levels that it is read from, so that a talk is not kept open for it twice.
//!
//! Windows asks nobody for the microphone of a desktop app (its Privacy settings are the answer, and `access` reads them), so a question about it is never asked here.

use super::{CaptureId, MicEvent, Microphone};
use crate::voice::turns::{Processing, Route};
use crate::speech::windows::{Consent, WindowsMic};
#[cfg(windows)]
use crate::speech::listening_for_dictation;
use crate::speech::{Access, Heard, MicHold, hold_microphone};
use std::time::Duration;

pub struct WindowsInput {
    mic: WindowsMic,
    readback: Option<Box<dyn Fn(bool) -> Processing + Send + Sync>>,
    /// The captures that are open, each with its claim on the microphone of the program.
    held: Vec<(CaptureId, MicHold)>,
    /// How many microphones of dictation and of the trial of Settings are open now: the program's own count, which a test swaps for the one that it wants.
    dictating: fn() -> usize,
}

impl WindowsInput {
    /// EndpointFormFactor is hardware metadata. A line output can feed room speakers.
    pub(crate) fn output_route(factor: u32) -> Route {
        match factor {
            1 => Route::Speakers,
            3 => Route::Headphones,
            5 => Route::Headset,
            _ => Route::Unknown,
        }
    }

    fn available(&self) -> Result<(), String> {
        if (self.dictating)() > 0 {
            return Err(tr!("The microphone is in use for dictation or a test of the voice: end it first").to_string());
        }
        Ok(())
    }

    /// The microphone and recognizers of this PC's own Windows.
    #[cfg(windows)]
    pub fn system() -> WindowsInput {
        let (mic, read) = WindowsMic::observed();
        WindowsInput { mic, readback: Some(Box::new(read)), held: Vec::new(), dictating: listening_for_dictation }
    }

    /// The input over a port of a test, in a program where nothing dictates.
    #[cfg(test)]
    pub fn over(mic: WindowsMic) -> WindowsInput {
        WindowsInput { mic, readback: None, held: Vec::new(), dictating: || 0 }
    }

    /// The same, in a program where `count` microphones of dictation are open.
    #[cfg(test)]
    pub fn beside_dictation(mut self, count: fn() -> usize) -> WindowsInput {
        self.dictating = count;
        self
    }

    /// How many captures this input holds the microphone of the program for.
    #[cfg(test)]
    pub fn holds(&self) -> usize {
        self.held.len()
    }

    fn let_go(&mut self, id: CaptureId) {
        self.held.retain(|(held, _)| *held != id);
    }
}

impl Microphone for WindowsInput {
    fn continuous(&mut self, enabled: bool) { self.mic.continuous(enabled); }
    fn mute_input(&mut self, muted: bool) { self.mic.mute_input(muted); }

    fn access(&self) -> Access {
        self.mic.access()
    }

    fn ask(&mut self) {
        self.mic.ask();
    }

    fn open(&mut self, id: CaptureId, language: &str, on_device: bool) -> Result<(), String> {
        self.available()?;
        self.mic.open(id, language, on_device)?;
        self.held.push((id, hold_microphone()));
        Ok(())
    }

    fn language_changed(&mut self, language: &str) {
        self.mic.language_changed(language);
    }

    fn can_watch(&self) -> bool {
        true
    }

    fn processing(&self) -> Processing {
        let watching = self.held.iter().any(|(id, _)| self.mic.is_watching(*id));
        self.readback.as_ref().map_or(Processing::Unknown, |read| read(watching))
    }

    fn watch(&mut self, id: CaptureId) -> Result<(), String> {
        self.available()?;
        self.mic.watch(id)?;
        self.held.push((id, hold_microphone()));
        Ok(())
    }

    fn unwatch(&mut self, id: CaptureId) {
        if self.mic.is_watching(id) {
            self.mic.unwatch(id);
            self.let_go(id);
        }
    }

    fn adopt(&mut self, watch: CaptureId, id: CaptureId, preroll: Duration, language: &str, on_device: bool) -> Result<(), String> {
        let watching = self.mic.is_watching(watch);
        // Recheck before any buffered audio reaches recognition. The last
        // batch of levels may have raced a route or effects change.
        #[cfg(windows)]
        if watching && self.readback.is_some() {
            use crate::voice::turns::{Routes, SystemRoutes};
            if !self.processing().permits_watch(SystemRoutes.route()) {
                self.unwatch(watch);
                return Err(crate::speech::windows::Trouble::DeviceLost.say());
            }
        }
        if let Err(why) = self.mic.adopt(watch, id, preroll, language, on_device) {
            if watching { self.let_go(watch); }
            return Err(why);
        }
        if let Some((held, _)) = self.held.iter_mut().find(|(held, _)| *held == watch) {
            *held = id;
        }
        Ok(())
    }

    fn stop(&mut self, id: CaptureId) {
        // Only a capture that is open has last words to give. The port keeps its microphone for the tail of the talk, and asking again does not move the moment.
        if self.held.iter().any(|(held, _)| *held == id) {
            self.mic.stop(id);
        }
    }

    fn cancel(&mut self, id: CaptureId) {
        self.let_go(id);
        self.mic.cancel(id);
    }

    fn poll(&mut self) -> Vec<MicEvent> {
        let mut events = self.mic.poll();
        for event in &mut events {
            // A microphone that went from under a capture lets go of it as a last word does: the program's claim on the microphone does not outlive a capture that is over.
            if let MicEvent::Lost(id, _) = event {
                let id = *id;
                self.let_go(id);
                continue;
            }
            let MicEvent::Heard(id, heard) = event else { continue };
            if !matches!(heard, Heard::Said(_) | Heard::Failed(_)) {
                continue;
            }
            let id = *id;
            self.let_go(id);
            // A capture that ends because Windows no longer lets the program listen ends as that, and not as a recognizer that failed.
            if matches!(heard, Heard::Failed(_))
                && let Access::Refused(why) = self.mic.access()
            {
                *event = MicEvent::Access(Err(why));
            }
        }
        events
    }

    fn busy(&self) -> bool {
        self.mic.busy()
    }

    fn allow_online(&mut self, yes: bool) {
        self.mic.allow_online(yes.then(|| Consent::to(Consent::current())));
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod interruptions {
    use super::*;
    use crate::speech::local::audio::RATE;
    use crate::speech::windows::tests::fake::{Fake, capture_id, wait_until};
    use crate::voice::turns::onset::{FRAME, Onset, Sight};
    use crate::voice::turns::{Platform, PROVEN, Sound, decide};
    use std::sync::atomic::Ordering;
    use std::time::Instant;

    #[test]
    fn losing_the_live_effect_immediately_closes_the_speaker_path() {
        let mut mic = WindowsInput::over(WindowsMic::with(Fake::english()));
        for state in [Processing::Unknown, Processing::On, Processing::Off, Processing::On, Processing::Unknown] {
            mic.readback = Some(Box::new(move |_| state));
            let sound = Sound { route: Route::Speakers, watch: mic.can_watch(), processing: mic.processing() };
            assert_eq!(decide(Platform::Windows, true, true, &sound, PROVEN).is_ok(), state == Processing::On);
        }
    }

    #[test]
    fn without_live_evidence_only_headphones_and_headsets_allow_speech_over_playback() {
        let mic = WindowsInput::over(WindowsMic::with(Fake::english()));
        // An unopened stream has no effect readback.
        assert_eq!(mic.processing(), Processing::Unknown);
        for factor in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, u32::MAX] {
            let sound = Sound { route: WindowsInput::output_route(factor), watch: mic.can_watch(), processing: mic.processing() };
            assert_eq!(decide(Platform::Windows, true, true, &sound, PROVEN).is_ok(), matches!(factor, 3 | 5));
        }
    }

    #[test]
    fn the_detected_first_syllable_and_live_audio_reach_one_local_stream() {
        let pc = Fake::english();
        let mut mic = WindowsInput::over(WindowsMic::with(pc.clone()));
        let (watch, talk) = (capture_id(), capture_id());
        mic.watch(watch).unwrap();
        wait_until("watch opened", || pc.recording());
        let start = Instant::now();
        let mut onset = Onset::new(Default::default(), start);
        let mut samples = Vec::new();
        let frame = (FRAME.as_millis() * u128::from(RATE) / 1000) as usize;
        for value in [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1200, 3500, 3200] {
            samples.extend(std::iter::repeat_n(value, frame));
        }
        for packet in samples.chunks(160) { pc.feed(packet); }
        let levels: Vec<_> = mic.poll().into_iter().map(|event| match event {
            MicEvent::Heard(id, Heard::Level(level)) if id == watch => level,
            other => panic!("unexpected watch event {other:?}"),
        }).collect();
        let now = start + FRAME * levels.len() as u32;
        let Sight::Person { began } = onset.batch(&levels, now) else { panic!("no onset") };
        assert!(pc.opened().is_empty());
        assert_eq!(mic.holds(), 1);
        let preroll = onset.preroll(began, now);
        mic.adopt(watch, talk, preroll, "en-US", false).unwrap();
        mic.unwatch(watch);
        assert_eq!(mic.holds(), 1);
        pc.feed(&[100, -500]);
        wait_until("local recognition opened", || pc.opened().len() == 1);
        let skip = samples.len() - (preroll.as_millis() * u128::from(RATE) / 1000) as usize;
        let expected: Vec<_> = samples[skip..].iter().copied().chain([100, -500]).flat_map(i16::to_le_bytes).collect();
        let mut got = vec![0; expected.len()];
        assert_eq!(pc.read_pcm(&mut got), expected.len());
        assert_eq!(got, expected);
        assert_eq!(pc.streams.load(Ordering::SeqCst), 1);
        mic.cancel(talk);
        wait_until("both ends released", || !pc.recording() && pc.released() == 1);
        assert_eq!(mic.holds(), 0);
        assert!(!mic.busy());
    }

    #[test]
    fn cancelling_or_retiring_a_watch_discards_its_audio_and_releases_the_input() {
        for cancel in [false, true] {
            let pc = Fake::english();
            let mut mic = WindowsInput::over(WindowsMic::with(pc.clone()));
            let id = capture_id();
            mic.watch(id).unwrap();
            wait_until("watch opened", || pc.recording());
            pc.feed(&[1400; 1600]);
            mic.unwatch(capture_id());
            assert!(mic.busy());
            if cancel { mic.cancel(id); } else { mic.unwatch(id); }
            wait_until("watch closed", || !pc.recording());
            assert!(mic.adopt(id, capture_id(), FRAME, "en-US", true).is_err());
            assert!(mic.poll().is_empty() && pc.opened().is_empty());
            assert_eq!(mic.holds(), 0);
            assert!(!mic.busy());
        }
    }

    #[test]
    fn failed_adoption_and_dropping_the_port_both_release_the_stream() {
        for drop_port in [false, true] {
            let pc = Fake::english();
            let mut mic = WindowsInput::over(WindowsMic::with(pc.clone()));
            let (watch, talk) = (capture_id(), capture_id());
            mic.watch(watch).unwrap();
            wait_until("watch opened", || pc.recording());
            if drop_port {
                drop(mic);
            } else {
                *pc.fail_open.lock().unwrap() = Some(crate::speech::windows::Trouble::Unavailable);
                mic.adopt(watch, talk, FRAME, "en-US", true).unwrap();
                wait_until("adoption failed", || matches!(mic.poll().as_slice(), [MicEvent::Heard(active, Heard::Failed(_))] if *active == talk));
                assert_eq!(mic.holds(), 0);
                assert!(!mic.busy());
            }
            wait_until("stream released", || !pc.recording());
        }
    }

    #[test]
    fn online_only_dictation_never_uses_playback_as_a_command() {
        let pc = Fake::english();
        let mut mic = WindowsInput::over(WindowsMic::with(pc.clone()));
        mic.allow_online(true);
        mic.language_changed("ru-RU");
        let id = capture_id();
        mic.watch(id).unwrap();
        wait_until("watch refused", || matches!(mic.poll().as_slice(), [MicEvent::Heard(active, Heard::Failed(_))] if *active == id));
        assert_eq!(pc.streams.load(Ordering::SeqCst), 0);
        assert!(pc.opened().is_empty());
        assert_eq!(mic.holds(), 0);
    }
}
