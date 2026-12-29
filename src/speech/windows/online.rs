//! The online dictation of Windows (`Windows.Media.SpeechRecognition`, the dictation topic): free speech that Windows sends to Microsoft's service to be turned into text, as its own dictation does.
//! It is opened only for `Way::Online`, which `facts::decide` allows only with the person's informed yes and never for a person who asked to stay on this PC; nothing here chooses it, falls
//! back to it, or asks again.
//!
//! The session is the continuous one, so that the words come as they are said: a hypothesis as it grows, and a result for each phrase that is final. Windows calls the handlers from its own
//! threads; they only put what they were told in a queue, which `poll` empties on the thread of the capture.

use super::facts::Online;
use super::meter::Meter;
use super::provider::{Event, Gauge, Recognizer, Stamped, look, pcm::Pcm};
use super::settings;
use super::tag::Tag;
use super::trouble::{Slow, Trouble};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::Globalization::Language;
use windows::Media::SpeechRecognition::{
    ISpeechRecognitionConstraint, SpeechContinuousRecognitionCompletedEventArgs, SpeechContinuousRecognitionResultGeneratedEventArgs, SpeechContinuousRecognitionSession,
    SpeechRecognitionHypothesisGeneratedEventArgs, SpeechRecognitionResultStatus, SpeechRecognitionScenario, SpeechRecognitionTopicConstraint, SpeechRecognizer,
};
use windows::core::{HSTRING, Interface};

/// How long Windows is given to compile the dictation topic, and then to start the session: the thread of the capture waits no longer than this for either.
const OPEN_LIMIT: Duration = Duration::from_secs(6);
const ROUTE_CHECK: Duration = Duration::from_millis(100);

/// How often the status of an operation that Windows has not finished is looked at.
const LOOK: Duration = Duration::from_millis(10);

/// What Windows lists for its online dictation: the languages that it has a topic for, and whether the person has switched online speech recognition on. Nothing is sent to ask.
pub fn facts() -> Online {
    let languages = SpeechRecognizer::SupportedTopicLanguages()
        .ok()
        .map(|list| {
            let size = list.Size().unwrap_or(0);
            (0..size).filter_map(|at| list.GetAt(at).ok()).filter_map(|language| language.LanguageTag().ok()).filter_map(|tag| Tag::parse(&tag.to_string())).collect()
        })
        .unwrap_or_default();
    Online { languages, switched_on: settings::online_speech_accepted() }
}

/// The language that Windows is set to recognize.
pub fn system_language() -> Option<Tag> {
    let language = SpeechRecognizer::SystemSpeechLanguage().ok()?;
    Tag::parse(&language.LanguageTag().ok()?.to_string())
}

/// Waits for an operation of Windows that is not done yet, no longer than `within`, by looking at its status (`AsyncStatus`: 0 started, 1 completed) and never blocking on it.
/// AsyncStatus::Error (3) is terminal too. GetResults carries the HRESULT, including permission refusal.
fn ready_for_results(status: impl Fn() -> Option<i32>, within: Duration) -> bool {
    let until = Instant::now() + within;
    loop {
        match status() {
            Some(1 | 3) => return true,
            Some(0) if Instant::now() < until => std::thread::sleep(LOOK),
            _ => return false,
        }
    }
}

/// An online session that is open, or is being opened: what is held of it is let go of when the value is dropped, whichever way it ends.
pub struct Listening {
    endpoint: crate::speech::mic_priority::WindowsEndpoint,
    checked: Instant,
    capture: u64,
    told: Sender<Event>,
    events: Receiver<Event>,
    recognizer: SpeechRecognizer,
    session: Option<SpeechContinuousRecognitionSession>,
    hypothesis: Option<i64>,
    result: Option<i64>,
    finished: Option<i64>,
    meter: Option<Meter>,
    finishing: bool,
    closed: bool,
    _lease: crate::speech::mic_priority::AudioLease<'static>,
}

/// Opens the dictation of Windows in `language`, for the capture `capture`.
pub fn open(capture: u64, language: &Tag, pending: &Pcm) -> Result<Listening, Trouble> {
    let lease = crate::speech::mic_priority::AUDIO.claim(Duration::from_secs(2)).ok_or(Trouble::Busy)?;
    if pending.closed() { return Err(Trouble::Unavailable) }
    let endpoint = pending.endpoint.clone().ok_or(Trouble::NoDevice)?;
    if !endpoint.online {
        return Err(Trouble::Start(tr!("Online speech needs the selected microphone as the default for all audio roles").into()))
    }
    let name = language.to_string();
    let fail = |error: windows::core::Error| Trouble::from_code(error.code().0, &name);
    let chosen = Language::CreateLanguage(&HSTRING::from(name.as_str())).map_err(fail)?;
    let recognizer = SpeechRecognizer::Create(&chosen).map_err(fail)?;
    let (told, events) = channel();
    let mut listening =
        Listening { endpoint, checked: Instant::now(), _lease: lease, capture, told, events, recognizer, session: None, hypothesis: None, result: None, finished: None, meter: None, finishing: false, closed: false };
    // A failure from here on drops `listening`, which closes the recognizer and takes the handlers off.
    listening.begin(&name, pending)?;
    Ok(listening)
}

impl Listening {
    fn begin(&mut self, name: &str, pending: &Pcm) -> Result<(), Trouble> {
        let fail = |error: windows::core::Error| Trouble::from_code(error.code().0, name);
        let topic = SpeechRecognitionTopicConstraint::Create(SpeechRecognitionScenario::Dictation, &HSTRING::from("dictation")).map_err(fail)?;
        let constraint: ISpeechRecognitionConstraint = topic.cast().map_err(fail)?;
        self.recognizer.Constraints().map_err(fail)?.Append(&constraint).map_err(fail)?;
        let compiling = self.recognizer.CompileConstraintsAsync().map_err(fail)?;
        if !ready_for_results(|| compiling.Status().ok().map(|status| status.0), OPEN_LIMIT) {
            return Err(Trouble::Slow(Slow::Start));
        }
        let compiled = compiling.GetResults().map_err(fail)?.Status().map_err(fail)?;
        if compiled != SpeechRecognitionResultStatus::Success {
            return Err(Trouble::from_status(compiled.0, name).unwrap_or(Trouble::Engine(compiled.0)));
        }
        let session = self.recognizer.ContinuousRecognitionSession().map_err(fail)?;

        let tell = self.told.clone();
        let hypothesis = TypedEventHandler::<SpeechRecognizer, SpeechRecognitionHypothesisGeneratedEventArgs>::new(move |_, args| {
            if let Some(text) = args.as_ref().and_then(|args| args.Hypothesis().ok()).and_then(|hypothesis| hypothesis.Text().ok()) {
                let _ = tell.send(Event::Hypothesis(text.to_string()));
            }
            Ok(())
        });
        self.hypothesis = Some(self.recognizer.HypothesisGenerated(&hypothesis).map_err(fail)?);

        let (tell, language) = (self.told.clone(), name.to_string());
        let result = TypedEventHandler::<SpeechContinuousRecognitionSession, SpeechContinuousRecognitionResultGeneratedEventArgs>::new(move |_, args| {
            let Some(result) = args.as_ref().and_then(|args| args.Result().ok()) else {
                return Ok(());
            };
            let status = result.Status().map(|status| status.0).unwrap_or(-1);
            if status == SpeechRecognitionResultStatus::Success.0 {
                if let Ok(text) = result.Text() {
                    let at = result.PhraseStartTime().ok().and_then(|start| u64::try_from(start.UniversalTime).ok());
                    let _ = tell.send(Event::Phrase { text: text.to_string(), at });
                }
            } else if let Some(trouble) = Trouble::from_status(status, &language) {
                let _ = tell.send(Event::Trouble(trouble));
            }
            Ok(())
        });
        self.result = Some(session.ResultGenerated(&result).map_err(fail)?);

        let (tell, language) = (self.told.clone(), name.to_string());
        let done = TypedEventHandler::<SpeechContinuousRecognitionSession, SpeechContinuousRecognitionCompletedEventArgs>::new(move |_, args| {
            let event = match args.as_ref().map(|args| args.Status()) {
                Some(Ok(status)) => Trouble::from_status(status.0, &language).map_or(Event::Ended, Event::Trouble),
                Some(Err(error)) => Event::Trouble(Trouble::from_code(error.code().0, &language)),
                None => Event::Trouble(Trouble::Unavailable),
            };
            let _ = tell.send(event);
            Ok(())
        });
        self.finished = Some(session.Completed(&done).map_err(fail)?);

        self.session = Some(session.clone());
        if pending.closed() || !self.endpoint.online_ready() { return Err(Trouble::DeviceLost) }
        let starting = session.StartAsync().map_err(fail)?;
        if !ready_for_results(|| starting.Status().ok().map(|status| status.0), OPEN_LIMIT) {
            return Err(Trouble::Slow(Slow::Start));
        }
        starting.GetResults().map_err(fail)?;
        if pending.closed() || !self.endpoint.online_ready() { return Err(Trouble::DeviceLost) }
        self.meter = Meter::open();
        let _ = self.told.send(Event::Listening);
        Ok(())
    }

    /// Stops the session, takes the handlers off and closes the recognizer. Errors are no matter here: what is being closed is closed either way.
    fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Some(session) = &self.session {
            let _ = session.CancelAsync();
            if let Some(token) = self.result.take() {
                let _ = session.RemoveResultGenerated(token);
            }
            if let Some(token) = self.finished.take() {
                let _ = session.RemoveCompleted(token);
            }
        }
        if let Some(token) = self.hypothesis.take() {
            let _ = self.recognizer.RemoveHypothesisGenerated(token);
        }
        let _ = self.recognizer.Close();
    }
}

impl Recognizer for Listening {
    fn poll(&mut self, out: &mut Vec<Stamped>) {
        if self.closed {
            return;
        }
        if Instant::now() >= self.checked + ROUTE_CHECK {
            if !self.endpoint.online_ready() {
                self.close();
                out.push(Stamped { capture: self.capture, event: Event::Trouble(Trouble::DeviceLost) });
                return;
            }
            self.checked = Instant::now();
        }
        while let Ok(event) = self.events.try_recv() {
            out.push(Stamped { capture: self.capture, event });
        }
        // What the session said is told first. The meter then says the level, or that the endpoint is gone, which the session may never say.
        if let Some(event) = look(&mut self.meter) {
            out.push(Stamped { capture: self.capture, event });
        }
    }

    fn finish(&mut self) {
        if self.closed || self.finishing {
            return;
        }
        self.finishing = true;
        // The session says when it is done (`Completed`); what it still has to say comes before that. Where it will not even stop, that is told at once.
        if let Some(Err(error)) = self.session.as_ref().map(|session| session.StopAsync()) {
            let _ = self.told.send(Event::Trouble(Trouble::from_code(error.code().0, "")));
        }
    }

    fn abort(&mut self) {
        self.close();
    }

    /// The session is cancelled and the handlers come off here, and the recognizer is closed when this value is dropped at the end of the call. What is kept is the meter that it already held (it
    /// takes no sound and opens no stream), and none is opened.
    fn into_watch(mut self: Box<Self>) -> Option<Box<dyn Gauge>> {
        self.close();
        self.meter.take().map(|meter| Box::new(meter) as Box<dyn Gauge>)
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_operations_have_results_even_at_the_deadline() {
        for status in [1, 3] {
            assert!(ready_for_results(|| Some(status), Duration::ZERO));
        }
        for status in [Some(0), Some(2), None] {
            assert!(!ready_for_results(|| status, Duration::ZERO));
        }
    }
}
