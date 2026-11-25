//! The words you say, as the system hears them: the microphone, and the
//! recognizer that macOS has for dictation. What it hears is sent to a channel
//! as it comes, from whichever thread the system happens to use.
//!
//! The system asks the user before it lets a program listen, and only a
//! program that has a bundle with a usage description (`Cursio.app`) may ask.
//! A test cannot be answered for, and nobody is asked on a test's behalf:
//! with `CURSIO_VOICE_SAY` in the environment the words are those, one at a
//! time, as if they were heard, and the microphone is never touched.

use futures::channel::mpsc::UnboundedSender;

/// What is heard, or happens, while listening.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// The words so far, which may still change.
    Words(String),
    /// The words, as the recognizer ends.
    Said(String),
    /// It cannot go on, and why.
    Failed(String),
    /// How loud it is, from 0 to 1.
    Level(f32),
    /// The user has answered what the system asked.
    Access(Result<(), String>),
}

pub type Sink = UnboundedSender<Heard>;

pub struct Settings {
    /// A language such as `ru-RU`; empty is the system's. Only the recognizer of macOS reads it.
    #[cfg(target_os = "macos")]
    pub language: String,
    #[cfg(target_os = "macos")]
    pub on_device: bool,
}

/// An open microphone, and the recognizer fed from it.
pub trait Ear {
    /// Closes the microphone and has the recognizer give its last words.
    fn stop(&self);
    /// Closes the microphone and drops what was heard.
    fn cancel(&self);
}

/// Whether the system lets Cursio listen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access {
    Ready,
    /// The user has not been asked yet.
    Undecided,
    /// It cannot be had, and what to do about it.
    Refused(String),
}

/// What dictation would do on this Mac, for `cursio --voice`: asks the system
/// nothing it would show a dialog for.
pub fn report(language: &str) -> String {
    system::report(language)
}

/// What the tests say instead of the microphone.
fn pretend() -> Option<String> {
    std::env::var("CURSIO_VOICE_SAY").ok()
}

/// What the tests say of the system's leave, with `CURSIO_VOICE_ACCESS`:
/// `undecided` until it is asked, `refused:` and why, or anything else for yes.
fn pretend_access() -> Option<String> {
    std::env::var("CURSIO_VOICE_ACCESS").ok()
}

/// A pretended question was asked, and answered with a yes.
static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn access() -> Access {
    use std::sync::atomic::Ordering;
    if let Some(state) = pretend_access() {
        return match state.strip_prefix("refused:") {
            Some(why) => Access::Refused(why.trim().to_string()),
            None if state == "undecided" && !ASKED.load(Ordering::SeqCst) => Access::Undecided,
            None => Access::Ready,
        };
    }
    // A window that is drawn for a test never asks the system anything.
    if pretend().is_some() || cfg!(feature = "offscreen") {
        return Access::Ready;
    }
    system::access()
}

/// Asks the system, which shows its dialogs. The answer comes as
/// [`Heard::Access`].
pub fn ask(sink: Sink) {
    if pretend().is_some() || pretend_access().is_some() || cfg!(feature = "offscreen") {
        ASKED.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = sink.unbounded_send(Heard::Access(Ok(())));
        return;
    }
    system::ask(sink);
}

/// Opens the microphone.
pub fn listen(settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
    if let Ok(why) = std::env::var("CURSIO_VOICE_FAIL") {
        return Err(why);
    }
    if let Some(words) = pretend() {
        return Ok(Box::new(Pretending::start(&words, sink)));
    }
    // A window that is drawn for a test has no microphone to open.
    if cfg!(feature = "offscreen") {
        return Err(tr!("There is no microphone in a test window").to_string());
    }
    system::listen(settings, sink).map(|ear| Box::new(ear) as Box<dyn Ear>)
}

/// How long a stand-in for someone talking waits before each word.
const WORD_EVERY: std::time::Duration = std::time::Duration::from_millis(150);

/// Says a given sentence a word at a time, as someone talking would.
struct Pretending {
    said: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    stopped: std::sync::Arc<std::sync::atomic::AtomicBool>,
    words: std::sync::Arc<Vec<String>>,
    sink: Sink,
}

impl Pretending {
    fn start(sentence: &str, sink: Sink) -> Pretending {
        let talk = Pretending::unpaced(sentence, sink);
        let thread = Pretending { said: talk.said.clone(), stopped: talk.stopped.clone(), words: talk.words.clone(), sink: talk.sink.clone() };
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(WORD_EVERY);
                if !thread.say_next() {
                    return;
                }
            }
        });
        talk
    }

    /// The sentence, with nobody to say it: `say_next` is what the thread does after each wait, and a test of the words calls it
    /// itself, so that no clock decides how many have been said when it looks.
    fn unpaced(sentence: &str, sink: Sink) -> Pretending {
        let words: Vec<String> = sentence.split_whitespace().map(str::to_string).collect();
        Pretending {
            said: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            stopped: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            words: std::sync::Arc::new(words),
            sink,
        }
    }

    /// Says the next word, unless the sentence was stopped or is all said. Whether another is to come.
    fn say_next(&self) -> bool {
        use std::sync::atomic::Ordering;
        if self.stopped.load(Ordering::SeqCst) {
            return false;
        }
        let count = self.said.load(Ordering::SeqCst) + 1;
        if count > self.words.len() {
            return false;
        }
        self.said.store(count, Ordering::SeqCst);
        let _ = self.sink.unbounded_send(Heard::Words(self.words[..count].join(" ")));
        let _ = self.sink.unbounded_send(Heard::Level(0.7));
        count < self.words.len()
    }
}

impl Ear for Pretending {
    fn stop(&self) {
        use std::sync::atomic::Ordering;
        self.stopped.store(true, Ordering::SeqCst);
        let count = self.said.load(Ordering::SeqCst).min(self.words.len());
        let _ = self.sink.unbounded_send(Heard::Said(self.words[..count].join(" ")));
    }

    fn cancel(&self) {
        self.stopped.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

#[cfg(not(target_os = "macos"))]
mod system {
    use super::*;

    pub struct Listening;

    impl Ear for Listening {
        fn stop(&self) {}
        fn cancel(&self) {}
    }

    pub fn access() -> Access {
        Access::Refused(tr!("Dictation works on macOS only").to_string())
    }

    pub fn ask(sink: Sink) {
        let _ = sink.unbounded_send(Heard::Access(Err(tr!("Dictation works on macOS only").to_string())));
    }

    pub fn listen(_: &Settings, _: Sink) -> Result<Listening, String> {
        Err(tr!("Dictation works on macOS only").to_string())
    }

    pub fn report(_: &str) -> String {
        "Dictation works on macOS only\n".to_string()
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::*;
    use block2::{DynBlock, RcBlock};
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, NSObjectProtocol as _};
    use objc2::{AllocAnyThread as _, sel};
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
    use objc2_avf_audio::{AVAudioEngine, AVAudioPCMBuffer, AVAudioTime};
    use objc2_foundation::{NSBundle, NSError, NSLocale, NSString};
    use objc2_speech::{
        SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
        SFSpeechRecognitionTaskHint, SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus,
    };
    use std::cell::Cell;
    use std::ptr::NonNull;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    const SPEECH_KEY: &str = "NSSpeechRecognitionUsageDescription";
    const MICROPHONE_KEY: &str = "NSMicrophoneUsageDescription";

    /// The system does not let a program that did not say why it wants the
    /// microphone ask for it: it ends the program. Only a bundle can say.
    fn may_ask() -> bool {
        let bundle = NSBundle::mainBundle();
        [SPEECH_KEY, MICROPHONE_KEY].iter().all(|key| {
            bundle
                .objectForInfoDictionaryKey(&NSString::from_str(key))
                .is_some()
        })
    }

    const NOT_BUNDLED: &str =
        tr_const!("Dictation needs Cursio.app: macOS lets only an app with a bundle use the microphone");

    fn speech_status() -> SFSpeechRecognizerAuthorizationStatus {
        // SAFETY: a class method that reads a setting.
        unsafe { SFSpeechRecognizer::authorizationStatus() }
    }

    fn microphone_status() -> AVAuthorizationStatus {
        // SAFETY: the constant is the system's, and the call reads a setting.
        unsafe {
            match AVMediaTypeAudio {
                Some(audio) => AVCaptureDevice::authorizationStatusForMediaType(audio),
                None => AVAuthorizationStatus::NotDetermined,
            }
        }
    }

    const SPEECH_OFF: &str =
        tr_const!("Speech Recognition is off for Cursio: turn it on in System Settings, Privacy & Security");
    const MICROPHONE_OFF: &str =
        tr_const!("The microphone is off for Cursio: turn it on in System Settings, Privacy & Security");

    pub fn access() -> Access {
        if !may_ask() {
            return Access::Refused(tr!(NOT_BUNDLED).to_string());
        }
        let speech = speech_status();
        let microphone = microphone_status();
        if speech == SFSpeechRecognizerAuthorizationStatus::Denied
            || speech == SFSpeechRecognizerAuthorizationStatus::Restricted
        {
            return Access::Refused(tr!(SPEECH_OFF).to_string());
        }
        if microphone == AVAuthorizationStatus::Denied || microphone == AVAuthorizationStatus::Restricted {
            return Access::Refused(tr!(MICROPHONE_OFF).to_string());
        }
        if speech == SFSpeechRecognizerAuthorizationStatus::Authorized
            && microphone == AVAuthorizationStatus::Authorized
        {
            Access::Ready
        } else {
            Access::Undecided
        }
    }

    pub fn ask(sink: Sink) {
        if !may_ask() {
            let _ = sink.unbounded_send(Heard::Access(Err(tr!(NOT_BUNDLED).to_string())));
            return;
        }
        if speech_status() == SFSpeechRecognizerAuthorizationStatus::NotDetermined {
            let next = sink.clone();
            let answered = RcBlock::new(move |status: SFSpeechRecognizerAuthorizationStatus| {
                if status == SFSpeechRecognizerAuthorizationStatus::Authorized {
                    ask_microphone(next.clone());
                } else {
                    let _ = next.unbounded_send(Heard::Access(Err(tr!(SPEECH_OFF).to_string())));
                }
            });
            // SAFETY: the usage description was found above; the system keeps
            // the block for as long as it needs it.
            unsafe { SFSpeechRecognizer::requestAuthorization(&answered) };
        } else {
            ask_microphone(sink);
        }
    }

    fn ask_microphone(sink: Sink) {
        match microphone_status() {
            AVAuthorizationStatus::Authorized => {
                let _ = sink.unbounded_send(Heard::Access(Ok(())));
            }
            AVAuthorizationStatus::NotDetermined => {
                let answered = RcBlock::new(move |granted: Bool| {
                    let _ = sink.unbounded_send(Heard::Access(if granted.as_bool() {
                        Ok(())
                    } else {
                        Err(tr!(MICROPHONE_OFF).to_string())
                    }));
                });
                // SAFETY: as above.
                unsafe {
                    if let Some(audio) = AVMediaTypeAudio {
                        AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &answered);
                    }
                }
            }
            _ => {
                let _ = sink.unbounded_send(Heard::Access(Err(tr!(MICROPHONE_OFF).to_string())));
            }
        }
    }

    /// What went wrong, in words for the user.
    fn describe(error: &NSError) -> String {
        let domain = error.domain().to_string();
        match (domain.as_str(), error.code()) {
            // No speech detected.
            ("kAFAssistantErrorDomain", 1110) => tr!("Heard nothing").to_string(),
            // Siri and Dictation are disabled.
            ("kAFAssistantErrorDomain", 1107) => {
                tr!("Dictation is off: turn it on in System Settings, Keyboard").to_string()
            }
            _ => error.localizedDescription().to_string(),
        }
    }

    /// How loud the sound is, from 0 to 1: the root mean square of the first
    /// channel, on a scale in which ordinary speech is about half.
    fn loudness(buffer: &AVAudioPCMBuffer) -> f32 {
        // SAFETY: the buffer is live for the call; the pointers are the
        // buffer's own, and `frameLength` samples are valid in each.
        unsafe {
            let frames = buffer.frameLength() as usize;
            let channels = buffer.floatChannelData();
            if channels.is_null() || frames == 0 {
                return 0.0;
            }
            let samples = std::slice::from_raw_parts((*channels).as_ptr(), frames);
            let mean = samples.iter().map(|sample| sample * sample).sum::<f32>() / frames as f32;
            (mean.sqrt() * 6.0).min(1.0)
        }
    }

    /// The recognizer for a language; for an empty one, the system's own.
    fn recognizer(language: &str) -> Result<Retained<SFSpeechRecognizer>, String> {
        let language = language.trim();
        // SAFETY: plain initialisers of the system's own classes.
        unsafe {
            if language.is_empty() {
                SFSpeechRecognizer::init(SFSpeechRecognizer::alloc())
            } else {
                let locale = NSLocale::initWithLocaleIdentifier(NSLocale::alloc(), &NSString::from_str(language));
                SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale)
            }
        }
        .ok_or_else(|| {
            tr_f!("Speech recognition does not know `{language}` (`cursio --voice` lists the languages it does)", language = language)
        })
    }

    /// The languages the system recognizes, as it names them.
    fn languages() -> Vec<String> {
        // SAFETY: a class method that lists what is known.
        let mut known: Vec<String> = unsafe { SFSpeechRecognizer::supportedLocales() }
            .iter()
            .map(|locale| locale.localeIdentifier().to_string())
            .collect();
        known.sort();
        known
    }

    fn speech_word(status: SFSpeechRecognizerAuthorizationStatus) -> &'static str {
        match status {
            SFSpeechRecognizerAuthorizationStatus::NotDetermined => "not asked yet",
            SFSpeechRecognizerAuthorizationStatus::Denied => "refused",
            SFSpeechRecognizerAuthorizationStatus::Restricted => "restricted",
            SFSpeechRecognizerAuthorizationStatus::Authorized => "allowed",
            _ => "unknown",
        }
    }

    fn microphone_word(status: AVAuthorizationStatus) -> &'static str {
        match status {
            AVAuthorizationStatus::NotDetermined => "not asked yet",
            AVAuthorizationStatus::Denied => "refused",
            AVAuthorizationStatus::Restricted => "restricted",
            AVAuthorizationStatus::Authorized => "allowed",
            _ => "unknown",
        }
    }

    pub fn report(language: &str) -> String {
        use std::fmt::Write as _;
        let mut out = String::new();
        let _ = writeln!(
            out,
            "app bundle with usage descriptions: {}",
            if may_ask() { "yes" } else { "no (dictation works from Cursio.app)" }
        );
        let _ = writeln!(out, "speech recognition: {}", speech_word(speech_status()));
        let _ = writeln!(out, "microphone: {}", microphone_word(microphone_status()));
        match recognizer(language) {
            Ok(recognizer) => {
                // SAFETY: reads of properties.
                let (locale, available, on_device) = unsafe {
                    (
                        recognizer.locale().localeIdentifier().to_string(),
                        recognizer.isAvailable(),
                        recognizer.supportsOnDeviceRecognition(),
                    )
                };
                let _ = writeln!(
                    out,
                    "language: {locale}, {}, {}",
                    if available { "available" } else { "not available just now" },
                    if on_device { "on this Mac" } else { "through Apple's servers" }
                );
            }
            Err(error) => {
                let _ = writeln!(out, "language: {error}");
            }
        }
        let _ = writeln!(out, "languages: {}", languages().join(" "));
        out
    }

    pub struct Listening {
        engine: Retained<AVAudioEngine>,
        request: Retained<SFSpeechAudioBufferRecognitionRequest>,
        task: Retained<SFSpeechRecognitionTask>,
        _recognizer: Retained<SFSpeechRecognizer>,
        _tap: RcBlock<dyn Fn(NonNull<AVAudioPCMBuffer>, NonNull<AVAudioTime>)>,
        _handler: RcBlock<dyn Fn(*mut SFSpeechRecognitionResult, *mut NSError)>,
        /// The microphone is closed. The tap, which runs on another thread,
        /// is told, so that it hands nothing more to a request that has ended
        /// (which the system does not take).
        closed: Cell<bool>,
        over: Arc<AtomicBool>,
    }

    impl Listening {
        fn close(&self) -> bool {
            if self.closed.replace(true) {
                return false;
            }
            self.over.store(true, Ordering::SeqCst);
            // SAFETY: the engine and its input are live; the tap is the one
            // that was installed.
            unsafe {
                self.engine.stop();
                self.engine.inputNode().removeTapOnBus(0);
            }
            true
        }
    }

    impl Ear for Listening {
        fn stop(&self) {
            if self.close() {
                // SAFETY: the request is live.
                unsafe { self.request.endAudio() };
            }
        }

        fn cancel(&self) {
            self.close();
            // SAFETY: the task is live.
            unsafe { self.task.cancel() };
        }
    }

    impl Drop for Listening {
        fn drop(&mut self) {
            // The microphone is never left open.
            self.cancel();
        }
    }

    pub fn listen(settings: &Settings, sink: Sink) -> Result<Listening, String> {
        if !may_ask() {
            return Err(tr!(NOT_BUNDLED).to_string());
        }
        let recognizer = recognizer(&settings.language)?;
        // SAFETY: reads a flag.
        if !unsafe { recognizer.isAvailable() } {
            return Err(tr!("Speech recognition is not available just now").to_string());
        }

        // SAFETY: the request is configured before it is used, with
        // properties it has; one that older systems lack is asked about first.
        let request = unsafe {
            let request = SFSpeechAudioBufferRecognitionRequest::new();
            request.setShouldReportPartialResults(true);
            request.setTaskHint(SFSpeechRecognitionTaskHint::Dictation);
            if settings.on_device && recognizer.supportsOnDeviceRecognition() {
                request.setRequiresOnDeviceRecognition(true);
            }
            if request.respondsToSelector(sel!(setAddsPunctuation:)) {
                request.setAddsPunctuation(true);
            }
            request
        };

        let words = sink.clone();
        let handler = RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
            // SAFETY: the system hands over objects that are live for the
            // call, or null for the one that is not there.
            unsafe {
                if let Some(result) = result.as_ref() {
                    let text = result.bestTranscription().formattedString().to_string();
                    let _ = words.unbounded_send(if result.isFinal() {
                        Heard::Said(text)
                    } else {
                        Heard::Words(text)
                    });
                } else if let Some(error) = error.as_ref() {
                    let _ = words.unbounded_send(Heard::Failed(describe(error)));
                }
            }
        });
        // SAFETY: the request and the block are live; the task holds the block.
        let task = unsafe { recognizer.recognitionTaskWithRequest_resultHandler(&request, &handler) };

        // SAFETY: the engine is made, tapped and started on this thread; the
        // tap runs on the audio thread and does nothing but hand the sound on.
        let engine = unsafe { AVAudioEngine::new() };
        let levels = sink;
        let fed = request.clone();
        let count = AtomicU32::new(0);
        let over = Arc::new(AtomicBool::new(false));
        let finished = over.clone();
        let tap = RcBlock::new(move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| {
            if finished.load(Ordering::SeqCst) {
                return;
            }
            // SAFETY: the buffer is live for the call.
            let buffer = unsafe { buffer.as_ref() };
            // SAFETY: the request takes buffers from any thread.
            unsafe { fed.appendAudioPCMBuffer(buffer) };
            // About fifteen times a second.
            if count.fetch_add(1, Ordering::Relaxed).is_multiple_of(3) {
                let _ = levels.unbounded_send(Heard::Level(loudness(buffer)));
            }
        });
        // SAFETY: as above; the block is kept for as long as the tap is.
        let started = unsafe {
            let input = engine.inputNode();
            let format = input.outputFormatForBus(0);
            if format.sampleRate() <= 0.0 || format.channelCount() == 0 {
                task.cancel();
                return Err(tr!("There is no microphone to listen to").to_string());
            }
            let block: *const DynBlock<dyn Fn(NonNull<AVAudioPCMBuffer>, NonNull<AVAudioTime>)> = &*tap;
            input.installTapOnBus_bufferSize_format_block(0, 1024, Some(&format), block.cast_mut());
            engine.prepare();
            engine.startAndReturnError()
        };
        if let Err(error) = started {
            // SAFETY: undoing what was done.
            unsafe {
                engine.inputNode().removeTapOnBus(0);
                task.cancel();
            }
            return Err(tr_f!("The microphone would not open: {why}", why = error.localizedDescription()));
        }
        Ok(Listening {
            engine,
            request,
            task,
            _recognizer: recognizer,
            _tap: tap,
            _handler: handler,
            closed: Cell::new(false),
            over,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// What the stand-in has told so far.
    fn told(heard: &mut futures::channel::mpsc::UnboundedReceiver<Heard>) -> (Vec<String>, Option<String>) {
        let (mut words, mut said) = (Vec::new(), None);
        while let Ok(news) = heard.try_recv() {
            match news {
                Heard::Words(text) => words.push(text),
                Heard::Said(text) => said = Some(text),
                _ => {}
            }
        }
        (words, said)
    }

    #[test]
    fn a_sentence_is_said_a_word_at_a_time_and_ends_where_it_was_stopped() {
        let (sink, mut heard) = futures::channel::mpsc::unbounded();
        let ear = Pretending::unpaced("one two three", sink);
        // Each step is what the thread does after a wait of `WORD_EVERY`: a word, and whether another is to come.
        assert_eq!((ear.say_next(), ear.say_next(), ear.say_next()), (true, true, false));
        ear.stop();
        let (words, said) = told(&mut heard);
        assert_eq!(words, ["one", "one two", "one two three"]);
        assert_eq!(said.as_deref(), Some("one two three"));
        // Nothing more comes after it was stopped.
        assert!(!ear.say_next());
        assert_eq!(heard.try_recv(), Err(futures::channel::mpsc::TryRecvError::Empty), "the channel is empty, and still open");
    }

    #[test]
    fn stopping_early_gives_the_words_so_far() {
        let (sink, mut heard) = futures::channel::mpsc::unbounded();
        let ear = Pretending::unpaced("alpha beta gamma delta", sink);
        assert!(ear.say_next());
        ear.stop();
        let (words, said) = told(&mut heard);
        assert_eq!(said.as_deref(), Some("alpha"));
        // The next word, which the thread would say after its next wait, is not said.
        assert!(!ear.say_next());
        assert_eq!(told(&mut heard), (Vec::new(), None), "nothing after the stop; before it: {words:?}");
    }

    #[test]
    fn stopping_before_a_word_says_the_empty_sentence_and_a_sentence_of_no_words_has_none_to_say() {
        let (sink, mut heard) = futures::channel::mpsc::unbounded();
        let ear = Pretending::unpaced("alpha beta", sink);
        ear.stop();
        assert_eq!(told(&mut heard), (Vec::new(), Some(String::new())), "stopped before a word: the empty sentence");
        let (sink, mut heard) = futures::channel::mpsc::unbounded();
        let ear = Pretending::unpaced("", sink);
        assert!(!ear.say_next(), "a sentence of no words has none to say");
        assert_eq!(heard.try_recv(), Err(futures::channel::mpsc::TryRecvError::Empty));
    }

    /// The thread itself, with its real waits: it says each word by itself. Nothing is timed: the test waits as long as it takes, up to
    /// ten seconds, for what must come.
    #[test]
    fn the_thread_says_the_words_by_itself_each_after_the_one_before() {
        let (sink, mut heard) = futures::channel::mpsc::unbounded();
        let _ear = Pretending::start("one two", sink);
        let (mut words, until) = (Vec::new(), std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(10)));
        while words.len() < 2 && std::time::Instant::now() < until {
            match heard.try_recv() {
                Ok(Heard::Words(text)) => words.push(text),
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        assert_eq!(words, ["one", "one two"]);
    }

    #[test]
    fn cancelling_says_nothing() {
        let (sink, mut heard) = futures::channel::mpsc::unbounded();
        let ear = Pretending::start("alpha beta", sink);
        ear.cancel();
        std::thread::sleep(Duration::from_millis(400));
        while let Ok(news) = heard.try_recv() {
            assert!(!matches!(news, Heard::Said(_)), "a cancelled sentence is not said");
        }
    }
}
