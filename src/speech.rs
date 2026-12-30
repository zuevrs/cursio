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

/// What the recognizer says when nothing was said, when its connection broke while it listened, and when Siri and Dictation are switched off on this Mac. They are the words of `Trouble`,
/// and what `Heard::Failed` carries for these three; any other failure is told in the system's own words.
const NO_SPEECH: &str = tr_const!("Heard nothing");
pub const INTERRUPTED: &str = tr_const!("Speech recognition was interrupted: try again");
pub const DICTATION_OFF: &str = tr_const!("Dictation is off: turn it on in System Settings, Keyboard");

/// What an open microphone says when the system took its stream away (the input was pulled out, or the default one was changed, and the engine stopped): the words of `Ear::lost`. It is a fact of
/// the device, and not a failure of the recognizer, so it has no `Trouble` of its own.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const MIC_GONE: &str = tr_const!("The microphone was unplugged or changed while it was listening");

/// What a failure of the recognizer, once it listens, comes to: the three that a window treats each in its own way, and the rest.
///
/// macOS names a failure by a domain and a code together, and one code means another thing in another domain, so the pair is read as one and never the code alone. The window is told the
/// failure in words (`Heard::Failed`), and `told` finds the kind again from the words that `words` made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// No speech was detected (`kAFAssistantErrorDomain` 1110): nobody said anything, which is no fault of the Mac.
    NoSpeech,
    /// The recognizer lost its service while it listened (`kAFAssistantErrorDomain` 1107): another press is all that it asks for.
    Interrupted,
    /// Siri and Dictation are switched off on this Mac (`kLSRErrorDomain` 201). The switch is in System Settings, Keyboard: what Cursio was allowed (the microphone, speech recognition) does not
    /// reach it, and nothing here turns it on.
    DictationOff,
    /// Any other, which is told in the system's own words.
    Other,
}

/// The domains of the failures that `Trouble` knows: the assistant's, which hears and answers, and the language recognizer's, which says whether Siri and Dictation are on.
const ASSISTANT: &str = "kAFAssistantErrorDomain";
const LANGUAGE: &str = "kLSRErrorDomain";

impl Trouble {
    /// What a failure of this domain and this code comes to.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn of(domain: &str, code: i64) -> Trouble {
        match (domain, code) {
            (ASSISTANT, 1110) => Trouble::NoSpeech,
            (ASSISTANT, 1107) => Trouble::Interrupted,
            (LANGUAGE, 201) => Trouble::DictationOff,
            _ => Trouble::Other,
        }
    }

    /// The words that say it, or none for the kind that the system says itself.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn words(self) -> Option<String> {
        let key = match self {
            Trouble::NoSpeech => NO_SPEECH,
            Trouble::Interrupted => INTERRUPTED,
            Trouble::DictationOff => DICTATION_OFF,
            Trouble::Other => return None,
        };
        Some(tr!(key).to_string())
    }

    /// The kind of a failure that was told in words (what `Heard::Failed` carries): the one whose words these are, or `Other`.
    pub fn told(why: &str) -> Trouble {
        [Trouble::NoSpeech, Trouble::Interrupted, Trouble::DictationOff]
            .into_iter()
            .find(|kind| kind.words().as_deref() == Some(why))
            .unwrap_or(Trouble::Other)
    }
}

pub struct Settings {
    /// A language such as `ru-RU`; empty is the system's. The recognizer of macOS reads it, and so does the test of Settings on Windows (`windows::Trial`).
    #[cfg(any(target_os = "macos", windows, test))]
    pub language: String,
    #[cfg(any(target_os = "macos", windows, test))]
    pub on_device: bool,
    /// Where the sound of this talk is also put, when the person asked for the sound of a failed dictation to be kept (`dictation::keep`): a copy of what the microphone gives, in memory, and
    /// nothing else of it. Only dictation sets it; a conversation and the test of Settings leave it empty and keep nothing.
    pub keep: Option<crate::dictation::keep::Tap>,
}

/// An open microphone, and the recognizer fed from it.
pub trait Ear {
    /// A closed local segment can account for quiet already captured. None
    /// means this recognizer has no sample clock.
    fn sample_clock(&self) -> Option<std::sync::Arc<local::ear::SampleClock>> { None }
    #[cfg(target_os = "macos")]
    fn audio_tap(&self, _tap: crate::voice::turns::realtime::Tap) {}
    /// What this running input reports. Closed inputs and recognizers that own their microphone cannot say.
    fn voice_processing(&self) -> Option<bool> {
        None
    }
    /// Closes the microphone and has the recognizer give its last words.
    fn stop(&self);
    /// Closes the microphone and drops what was heard.
    fn cancel(&self);
    /// Whether the microphone went away from under this ear while it was open (the input was pulled out, or the default one was changed, and the system stopped the stream), and the words that say
    /// so. Asked once a beat, for as long as the ear listens: an ear that cannot tell, or whose microphone is where it was, says nothing. It never opens anything again: what the person does
    /// about it is theirs.
    fn lost(&self) -> Option<String> {
        None
    }
}

/// A microphone that is open for its level alone, with no recognizer behind it: what a conversation holds open while a reply is said, to hear a person begin to speak over it
/// (`Microphone::watch`). Its levels come as `Heard::Level` on the channel that it was opened with, and nothing else does: it recognizes nothing and sends nothing. What it hears is held in
/// memory for the last moments only, for the talk that may begin in it (`adopt`), and never written anywhere. Closing it with `cancel`, or dropping it, lets go of the microphone.
pub trait Eye: Ear {
    /// Becomes the ear of a talk, on the very microphone that is open: the recognizer is begun for `settings` and given the sound of the last `preroll` that was held, and what comes after
    /// it comes from the same microphone, with its levels and its words on `sink`. A second microphone is never opened. Where it cannot, why in words, and nothing is left open.
    fn adopt(self: Box<Self>, preroll: std::time::Duration, settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String>;
}

/// How a microphone is opened for its level alone (`watch`), for a port that has a way.
pub type Watch = fn(Sink) -> Result<Box<dyn Eye>, String>;

/// Whether the system lets Cursio listen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access {
    Ready,
    /// The user has not been asked yet.
    Undecided,
    /// It cannot be had, and what to do about it.
    Refused(String),
}

/// The microphone and the speech recognition of Windows for a spoken conversation: a port of its own (`WindowsMic`) beside the Mac's, which the conversation takes in where this is Windows
/// (`voice::turns::WindowsInput`). Its surface is wider than what the window takes of it (the parts that only its tests and the settings read), so the build says so for the rest.
#[cfg(any(windows, test))]
#[cfg_attr(not(test), expect(dead_code, unused_imports, reason = "the conversation takes in what the window asks of this port: the rest is read by its tests and by Settings"))]
pub mod windows;

/// The recognizer that runs on this computer, an option that is offered only where a result shows it is worth having (`local.rs`).
pub mod local;
pub mod mic_priority;
pub(crate) mod providers;

/// The last stretch of what a watch heard, held in memory for the talk that may begin in it.
#[cfg(any(target_os = "macos", test))]
mod preroll;

/// A talk that goes on over the recognizer that ended by itself, with the sound that no request has said in full held in memory for the next one.
#[cfg(any(target_os = "macos", test))]
mod restart;

/// The two phrases that the voice of this Mac says into memory for `cursio --voice phrases`, and how a run of them is read. The run itself is `system::proof`.
#[cfg(any(target_os = "macos", test))]
mod phrases;

/// What a talk tells, as the conversation takes it: the words so far, the last of them, or why there are none. The one place where the talk's words become what is heard.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn heard_of(told: restart::Told) -> Heard {
    match told {
        restart::Told::Words(words) => Heard::Words(words),
        restart::Told::Said(words) => Heard::Said(words),
        restart::Told::Failed(why) => Heard::Failed(why),
    }
}

/// Two phrases made in memory and a recognizer that is a script of its own, to try that talk with and to put through the conversation, where no microphone and no recognizer of this computer is asked.
#[cfg(test)]
pub(crate) mod synthetic;

/// What dictation would do on this Mac, for `cursio --voice`: asks the system
/// nothing it would show a dialog for.
pub fn report(language: &str) -> String {
    system::report(language)
}

/// What the recognizer of this Mac makes of two phrases that its own voice says into memory (`cursio --voice phrases`): it says what it finds to the terminal as it goes, and the exit status is 0 where both
/// phrases came out whole in every run, 1 where some words did not, and 2 where it did not run (the last thing said is why). It asks nobody, opens no microphone and plays nothing, and runs only where
/// dictation could, on the recognizer of this Mac alone.
pub fn prove(language: &str) -> i32 {
    system::prove(language)
}

/// How macOS stands towards one of the two things that dictation needs, as it says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Grant {
    /// Allowed.
    Given,
    /// Not asked yet.
    NotAsked,
    /// Refused when it was asked, or switched off in System Settings.
    Refused,
    /// A profile or Screen Time of this Mac keeps the person from changing it.
    Restricted,
}

/// What macOS says of the microphone and of the speech recognition, each by itself, and whether this program is one that macOS lets ask at all (an app with a bundle, `Cursio.app`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    pub microphone: Grant,
    pub speech: Grant,
    pub can_ask: bool,
}

impl Standing {
    /// Both given, and a program that may ask.
    pub const GIVEN: Standing = Standing { microphone: Grant::Given, speech: Grant::Given, can_ask: true };
}

/// The two, each by itself: a read of the system's settings, which asks nobody and opens nothing. `access` is what the two say together, with its reason in words.
pub fn standing() -> Standing {
    if let Some(state) = pretend_access() {
        // A stand-in says one thing for both; a refusal that names the speech recognition is the recognition's, and any other is the microphone's.
        return match state.strip_prefix("refused:") {
            Some(why) if why.trim().to_lowercase().starts_with("speech") => Standing { speech: Grant::Refused, ..Standing::GIVEN },
            Some(_) => Standing { microphone: Grant::Refused, ..Standing::GIVEN },
            None if state == "undecided" && !ASKED.load(std::sync::atomic::Ordering::SeqCst) => {
                Standing { microphone: Grant::NotAsked, speech: Grant::NotAsked, can_ask: true }
            }
            // The two that no refusal says: a profile of the Mac that keeps the microphone off, and a program that is not an app.
            None if state == "restricted" => Standing { microphone: Grant::Restricted, ..Standing::GIVEN },
            None if state == "unbundled" => Standing { can_ask: false, ..Standing::GIVEN },
            None => Standing::GIVEN,
        };
    }
    // A window that is drawn for a test asks the system nothing.
    if pretend().is_some() || cfg!(feature = "offscreen") {
        return Standing::GIVEN;
    }
    system::standing()
}

/// Where the words of a test of the voice would be recognized.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Path {
    /// The recognizer of this Mac hears them, and nothing leaves the computer.
    OnThisMac,
    /// Apple's servers hear them. `local_wanted` says that the voice was asked to stay on this Mac and this Mac has no model of the language, so that it goes to the servers all the same
    /// (which is what `listen` does).
    Servers { local_wanted: bool },
    /// A recognizer that Windows lists for the language hears them on this PC, and nothing leaves it. Only a build for Windows (and its tests) has the way: nothing else makes it.
    #[cfg(any(windows, test))]
    OnThisPc,
    /// The online dictation of Windows hears them, which is Microsoft's service: the voice goes there. Only where the person said yes to it and did not ask to stay on this PC.
    #[cfg(any(windows, test))]
    Microsoft,
    /// Nothing can hear them, and why.
    Unavailable(String),
}

/// Where the words of `language` are recognized when `listen` is given `on_device` as it is: a read of what the system knows, with no microphone opened and nobody asked.
pub fn path(language: &str, on_device: bool) -> Path {
    // A stand-in for a voice says its words as if they were heard, and nothing goes anywhere.
    if pretend().is_some() {
        return Path::OnThisMac;
    }
    // A window that is drawn for a test has no recognizer to ask.
    if cfg!(feature = "offscreen") {
        return Path::Unavailable(tr!("There is no microphone in a test window").to_string());
    }
    system::path(language, on_device)
}

/// The name of the input a new recording would use, without opening it.
pub fn input_name() -> Option<String> {
    if pretend().is_some() || cfg!(feature = "offscreen") {
        return None;
    }
    system::input_name()
}

/// What the tests say instead of the microphone.
fn pretend() -> Option<String> {
    std::env::var("CURSIO_VOICE_SAY").ok()
}

/// What the tests say of the system's leave, with `CURSIO_VOICE_ACCESS`:
/// `undecided` until it is asked, `refused:` and why, `restricted` or `unbundled` (for the page that tells how each of the two stands), or anything else for yes.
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

/// The failure that a script says every talk is to end in, where it says one.
fn made_to_fail() -> Option<String> {
    std::env::var("CURSIO_VOICE_FAIL").ok()
}

/// Opens the microphone.
pub fn listen(settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
    listen_with(settings, sink, false)
}

/// Only used for a hands-free call that asked for interruptions. Dictation uses the plain input.
#[cfg(target_os = "macos")]
pub fn listen_for_interruptions(settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
    listen_with(settings, sink, true)
}

fn listen_with(settings: &Settings, sink: Sink, processing: bool) -> Result<Box<dyn Ear>, String> {
    if let Some(why) = made_to_fail() {
        return Err(why);
    }
    if let Some(words) = pretend() {
        return Ok(Counted::on(&OPEN, Box::new(Pretending::start_keeping(&words, sink, settings.keep.clone()))));
    }
    // A window that is drawn for a test has no microphone to open.
    if cfg!(feature = "offscreen") {
        return Err(tr!("There is no microphone in a test window").to_string());
    }
    system::listen(settings, sink, processing).map(|ear| Counted::on(&OPEN, Box::new(ear)))
}

/// Whether a talk in `language` can begin with the recognizer on this computer (`[voice] recognizer = "local"`), as `access` says it for the system's: the reason in words where it cannot, and `Undecided`
/// while the person has not been asked for the microphone. The system's speech recognition is not used for it, so it is neither looked at nor asked for, and the system's recognizer is never put in
/// its place (`local::live`).
pub fn local_access(language: &str) -> Access {
    let standing = standing();
    let language = local::catalogue::asked_language(language, || crate::host::system_languages().into_iter().next());
    let access = local::live::access(&local::live::Here::real(), &language, standing.microphone);
    // The recognizer is ready, and a program that is not an app cannot ask for the microphone or use it.
    if matches!(access, Access::Ready | Access::Undecided) && !standing.can_ask {
        return Access::Refused(system::not_bundled());
    }
    access
}

/// Asks for the microphone alone, which is all that the recognizer on this computer needs of the system. The answer comes as [`Heard::Access`].
pub fn ask_microphone(sink: Sink) {
    if pretend().is_some() || pretend_access().is_some() || cfg!(feature = "offscreen") {
        ASKED.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = sink.unbounded_send(Heard::Access(Ok(())));
        return;
    }
    system::ask_only_the_microphone(sink);
}

/// The language of a talk, as `listen` is given it.
#[cfg(any(target_os = "macos", windows, test))]
fn language_of(settings: &Settings) -> &str {
    &settings.language
}

#[cfg(not(any(target_os = "macos", windows, test)))]
fn language_of(_: &Settings) -> &str {
    ""
}

pub(crate) fn call_session() -> Result<local::session::Session, String> {
    if let Some(why) = made_to_fail() { return Err(why) }
    if cfg!(feature = "offscreen") { return Err(tr!("There is no microphone in a test window").to_string()) }
    let host = local::live::app_host()?;
    #[cfg(target_os = "macos")]
    return local::session::Session::open(host, system::open_call);
    #[cfg(windows)]
    return local::session::Session::open(host, mic_priority::WindowsEndpoint::open_call);
    #[cfg(not(any(windows, target_os = "macos")))]
    local::session::Session::open(host, |stream| { let _ = stream; Err(system::not_bundled()) })
}

/// Opens the microphone for the recognizer on this computer: the sound goes to the program that runs the model, and the words come as they do from `listen`. Where the program is not staged for this
/// computer, or the microphone will not open, it is why, and the system's recognizer is not used in its place.
pub fn listen_local(settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
    if let Some(why) = made_to_fail() {
        return Err(why);
    }
    // A window that is drawn for a test has no microphone to open, and nothing is started for it.
    if cfg!(feature = "offscreen") {
        return Err(tr!("There is no microphone in a test window").to_string());
    }
    let language = local::catalogue::asked_language(language_of(settings), || crate::host::system_languages().into_iter().next());
    let host = local::live::app_host()?;
    let keep = settings.keep.clone();
    local::live::open(host, &language, sink, move |stream| system::open_microphone(stream, keep)).map(|ear| Counted::on(&OPEN, ear))
}

/// Opens the microphone for its level alone, the way a conversation does while a reply is said, so that a person who speaks over it can be heard begin (`Eye`). Nothing is recognized and nothing
/// is kept but the last moments of what it hears, in memory. It counts as an open microphone for as long as it is held, as a talk does, and it is never opened but when a conversation asks.
#[cfg(target_os = "macos")]
pub fn watch(sink: Sink) -> Result<Box<dyn Eye>, String> {
    // A stand-in for a voice is no microphone, and a window that is drawn for a test has none to open.
    if pretend().is_some() || cfg!(feature = "offscreen") {
        return Err(tr!("There is no microphone in a test window").to_string());
    }
    system::watch(sink).map(|eye| CountedEye::on(&OPEN, Box::new(eye)))
}

/// How many microphones this program holds open. Dictation, a conversation and the test of the settings each hold one while they listen, and a part of the program that is about to open one looks first
/// (`listening`), so that no two listen at once.
static OPEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many microphones a conversation on Windows holds open, which the port of `windows` opens by itself (`hold_microphone`) and which are none of `listen`'s.
#[cfg(any(windows, test))]
static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many microphones are open in this program now, whoever opened them.
pub fn listening() -> usize {
    let open = OPEN.load(std::sync::atomic::Ordering::SeqCst);
    #[cfg(any(windows, test))]
    let open = open + CALLS.load(std::sync::atomic::Ordering::SeqCst);
    open.max(usize::from(mic_priority::AUDIO.busy()))
}

/// How many microphones are open for dictation or for the trial of Settings, which a conversation does not open for itself: where it looks before it opens one, a conversation is not a second thing
/// hearing the person at once.
#[cfg(windows)]
pub fn listening_for_dictation() -> usize {
    OPEN.load(std::sync::atomic::Ordering::SeqCst)
}

/// An open microphone of the test of Settings on Windows, which is not opened by `listen` (typed dictation has no recognizer of Windows), counted as one that is: a conversation looks before it
/// opens its own and finds this one taken.
#[cfg(any(windows, test))]
pub fn counted_open(ear: Box<dyn Ear>) -> Box<dyn Ear> {
    Counted::on(&OPEN, ear)
}

/// A microphone of this program that is open and is not one that `listen` opened: the one of a conversation on Windows, which the port of `windows` opens by itself. It counts in `listening` for as
/// long as it is held, so that the parts of the program that look before they open one (dictation, the trial of Settings) find it taken.
#[cfg(any(windows, test))]
pub struct MicHold(());

#[cfg(any(windows, test))]
impl Drop for MicHold {
    fn drop(&mut self) {
        CALLS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Counts a microphone that was opened beside `listen` until the hold that this returns is dropped.
#[cfg(any(windows, test))]
pub fn hold_microphone() -> MicHold {
    CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    MicHold(())
}

/// Whether a conversation's microphone of this program is open: a test of the hold reads it.
#[cfg(test)]
pub fn held_by_calls() -> usize {
    CALLS.load(std::sync::atomic::Ordering::SeqCst)
}

/// An open microphone that counts itself while it is held. It is let go of when its holder drops it, and a microphone that was told to stop is held until then: its recognizer still has the last
/// words to give.
struct Counted {
    ear: Box<dyn Ear>,
    count: &'static std::sync::atomic::AtomicUsize,
}

impl Counted {
    fn on(count: &'static std::sync::atomic::AtomicUsize, ear: Box<dyn Ear>) -> Box<dyn Ear> {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Box::new(Counted { ear, count })
    }
}

impl Ear for Counted {
    #[cfg(target_os = "macos")]
    fn audio_tap(&self, tap: crate::voice::turns::realtime::Tap) {
        self.ear.audio_tap(tap)
    }
    fn voice_processing(&self) -> Option<bool> {
        self.ear.voice_processing()
    }

    fn stop(&self) {
        self.ear.stop();
    }

    fn cancel(&self) {
        self.ear.cancel();
    }

    fn lost(&self) -> Option<String> {
        self.ear.lost()
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.count.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// One more open microphone for as long as it is held.
#[cfg(target_os = "macos")]
struct Held(&'static std::sync::atomic::AtomicUsize);

#[cfg(target_os = "macos")]
impl Held {
    fn on(count: &'static std::sync::atomic::AtomicUsize) -> Held {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Held(count)
    }
}

#[cfg(target_os = "macos")]
impl Drop for Held {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// A microphone that is open for its level alone, counted while it is held as a talk is, and counted as the talk when it becomes one: the count never goes to nothing in between, so that nothing
/// else that looks before it opens a microphone finds this one free.
#[cfg(target_os = "macos")]
struct CountedEye {
    eye: Box<dyn Eye>,
    held: Held,
}

#[cfg(target_os = "macos")]
impl CountedEye {
    fn on(count: &'static std::sync::atomic::AtomicUsize, eye: Box<dyn Eye>) -> Box<dyn Eye> {
        Box::new(CountedEye { eye, held: Held::on(count) })
    }
}

#[cfg(target_os = "macos")]
impl Ear for CountedEye {
    fn voice_processing(&self) -> Option<bool> {
        self.eye.voice_processing()
    }

    fn stop(&self) {
        self.eye.stop();
    }

    fn cancel(&self) {
        self.eye.cancel();
    }

    fn lost(&self) -> Option<String> {
        self.eye.lost()
    }
}

#[cfg(target_os = "macos")]
impl Eye for CountedEye {
    fn adopt(self: Box<Self>, preroll: std::time::Duration, settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
        let CountedEye { eye, held } = *self;
        let count = held.0;
        // The talk counts itself from here, and this count goes when the call ends: where the microphone could not become a talk, it is the watch's count that was the last.
        let ear = eye.adopt(preroll, settings, sink)?;
        Ok(Counted::on(count, ear))
    }
}

/// How long a stand-in for someone talking waits before each word.
const WORD_EVERY: std::time::Duration = std::time::Duration::from_millis(150);

/// Says a given sentence a word at a time, as someone talking would.
struct Pretending {
    said: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    stopped: std::sync::Arc<std::sync::atomic::AtomicBool>,
    words: std::sync::Arc<Vec<String>>,
    sink: Sink,
    /// Where the sound of each word goes, when the talk is asked to keep it: a short tone, made up, and no voice.
    keep: Option<crate::dictation::keep::Tap>,
}

/// The sound that a stand-in puts in the tap for one word: a tenth of a second of a tone, whose pitch follows the length of the word so that two words are not the same sound.
fn blip(word: &str) -> Vec<f32> {
    let hertz = 300.0 + 20.0 * word.chars().count() as f32;
    (0..1600).map(|n| 0.3 * (2.0 * std::f32::consts::PI * hertz * n as f32 / 16_000.0).sin()).collect()
}

impl Pretending {
    #[cfg(test)]
    fn start(sentence: &str, sink: Sink) -> Pretending {
        Pretending::start_keeping(sentence, sink, None)
    }

    fn start_keeping(sentence: &str, sink: Sink, keep: Option<crate::dictation::keep::Tap>) -> Pretending {
        let mut talk = Pretending::unpaced(sentence, sink);
        talk.keep = keep;
        let thread = Pretending { said: talk.said.clone(), stopped: talk.stopped.clone(), words: talk.words.clone(), sink: talk.sink.clone(), keep: talk.keep.clone() };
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
            keep: None,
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
        if let Some(keep) = &self.keep {
            keep.push(16_000.0, &blip(&self.words[count - 1]));
        }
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

    pub fn listen(_: &Settings, _: Sink, _: bool) -> Result<Listening, String> {
        Err(tr!("Dictation works on macOS only").to_string())
    }

    pub fn ask_only_the_microphone(sink: Sink) {
        let _ = sink.unbounded_send(Heard::Access(Err(tr!("Dictation works on macOS only").to_string())));
    }

    pub fn not_bundled() -> String {
        tr!("Dictation works on macOS only").to_string()
    }

    pub fn open_microphone(_: super::local::stream::Stream, _: Option<crate::dictation::keep::Tap>) -> Result<Box<dyn super::local::live::Mic>, String> {
        Err(tr!("Dictation works on macOS only").to_string())
    }

    pub fn report(_: &str) -> String {
        "Dictation works on macOS only\n".to_string()
    }

    pub fn prove(_: &str) -> i32 {
        eprintln!("Dictation works on macOS only");
        2
    }

    pub fn standing() -> Standing {
        Standing { microphone: Grant::NotAsked, speech: Grant::NotAsked, can_ask: false }
    }

    pub fn path(_: &str, _: bool) -> Path {
        Path::Unavailable(tr!("Dictation works on macOS only").to_string())
    }

    pub fn input_name() -> Option<String> {
        None
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::*;
    use block2::{DynBlock, RcBlock};
    use log::info;
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, NSObjectProtocol as _};
    use objc2::{AllocAnyThread as _, sel};
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
    use objc2_avf_audio::{AVAudioEngine, AVAudioFormat, AVAudioPCMBuffer, AVAudioTime};
    use objc2_foundation::{NSBundle, NSError, NSLocale, NSString};
    use objc2_speech::{
        SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
        SFSpeechRecognitionTaskHint, SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus, SFTranscription,
    };
    use super::mic_priority::MacInput;
    use super::preroll::Preroll;
    use super::restart::{self, Answer};
    use std::cell::{Cell, RefCell};
    use std::ptr::NonNull;
    use std::sync::{Arc, Mutex, PoisonError, Weak};
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    /// `cursio --voice phrases`: the recognizer of this Mac hears two phrases that its own voice makes in memory, through the same talk and the same requests as dictation.
    mod proof;
    pub use proof::prove;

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

    /// Asks for the microphone alone: the recognizer on this computer has no use for the speech recognition of the system, so that is not asked for.
    pub fn ask_only_the_microphone(sink: Sink) {
        if !may_ask() {
            let _ = sink.unbounded_send(Heard::Access(Err(tr!(NOT_BUNDLED).to_string())));
            return;
        }
        ask_microphone(sink);
    }

    pub fn not_bundled() -> String {
        tr!(NOT_BUNDLED).to_string()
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

    /// What went wrong, in words for the user: ours for the failures that `Trouble` knows (told by domain and code together), the system's own for the rest.
    fn describe(error: &NSError) -> String {
        let domain = error.domain().to_string();
        Trouble::of(&domain, error.code() as i64).words().unwrap_or_else(|| error.localizedDescription().to_string())
    }

    /// How loud the sound is, from 0 to 1: the root mean square of the first
    /// channel, on a scale in which ordinary speech is about half.
    fn loudness(buffer: &AVAudioPCMBuffer) -> f32 {
        let mut level = 0.0;
        first_channel(buffer, |_, samples| {
            let mean = samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32;
            level = (mean.sqrt() * 6.0).min(1.0);
        });
        level
    }

    fn tap_sound(keep: &crate::dictation::keep::Tap, buffer: &AVAudioPCMBuffer) {
        first_channel(buffer, |rate, samples| keep.push(rate, samples));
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

    /// The leave of the microphone and of the speech recognition, each by itself.
    pub fn standing() -> Standing {
        let speech = match speech_status() {
            SFSpeechRecognizerAuthorizationStatus::Authorized => Grant::Given,
            SFSpeechRecognizerAuthorizationStatus::Denied => Grant::Refused,
            SFSpeechRecognizerAuthorizationStatus::Restricted => Grant::Restricted,
            _ => Grant::NotAsked,
        };
        let microphone = match microphone_status() {
            AVAuthorizationStatus::Authorized => Grant::Given,
            AVAuthorizationStatus::Denied => Grant::Refused,
            AVAuthorizationStatus::Restricted => Grant::Restricted,
            _ => Grant::NotAsked,
        };
        Standing { microphone, speech, can_ask: may_ask() }
    }

    /// Where the voice goes, which is what `listen` does with the same two: the recognizer of this Mac where the voice is to stay and the language is installed, and Apple's servers
    /// otherwise.
    pub fn path(language: &str, on_device: bool) -> Path {
        let recognizer = match recognizer(language) {
            Ok(recognizer) => recognizer,
            Err(why) => return Path::Unavailable(why),
        };
        // SAFETY: reads of properties.
        let (available, installed) = unsafe { (recognizer.isAvailable(), recognizer.supportsOnDeviceRecognition()) };
        if !available {
            return Path::Unavailable(tr!("Speech recognition is not available just now").to_string());
        }
        match (on_device, installed) {
            (true, true) => Path::OnThisMac,
            (true, false) => Path::Servers { local_wanted: true },
            (false, _) => Path::Servers { local_wanted: false },
        }
    }

    pub fn input_name() -> Option<String> {
        MacInput::current(&crate::config::Config::load().0.voice.mic_priority).map(|input| input.name())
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

    /// Hands the first channel of `buffer`, and the rate that it was made at, to `put`: nothing where there is no sample in it.
    fn first_channel(buffer: &AVAudioPCMBuffer, put: impl FnOnce(f64, &[f32])) {
        // SAFETY: the live PCM buffer provides frameLength frames at its channel stride.
        unsafe {
            let frames = buffer.frameLength() as usize;
            let channels = buffer.floatChannelData();
            let stride = buffer.stride();
            if channels.is_null() || frames == 0 || stride == 0 {
                return;
            }
            let samples = std::slice::from_raw_parts((*channels).as_ptr(), frames * stride);
            let rate = buffer.format().sampleRate();
            if stride == 1 {
                put(rate, samples);
            } else {
                let mono: Vec<_> = samples.iter().step_by(stride).copied().collect();
                put(rate, &mono);
            }
        }
    }

    /// The microphone that feeds the recognizer on this computer: closed when it is told to and when it is let go of.
    struct Open {
        capture: Capture,
        _tap: RcBlock<dyn Fn(NonNull<AVAudioPCMBuffer>, NonNull<AVAudioTime>)>,
        /// The tap, which runs on another thread, is told that the microphone is closed, so that it hands nothing more on.
        closed: Cell<bool>,
        over: Arc<AtomicBool>,
    }

    impl super::local::live::Mic for Open {
        fn processing(&self) -> Option<bool> { processing_of(&self.capture.engine) }

        fn lost(&self) -> Option<String> {
            if self.closed.get() || self.capture.live() {
                return None;
            }
            self.close();
            self.capture.discard_recording();
            Some(tr!(MIC_GONE).to_string())
        }

        fn close(&self) {
            if self.closed.replace(true) {
                return;
            }
            self.over.store(true, Ordering::SeqCst);
            self.capture.close();
        }
    }

    impl Drop for Open {
        fn drop(&mut self) {
            // The microphone is never left open.
            super::local::live::Mic::close(self);
        }
    }

    /// Opens the microphone for the recognizer on this computer: its first channel goes, as it comes, into `stream`, and into `keep` where the person asked for the sound of a talk that fails to be kept.
    pub fn open_microphone(stream: super::local::stream::Stream, keep: Option<crate::dictation::keep::Tap>) -> Result<Box<dyn super::local::live::Mic>, String> {
        open_input(keep, move |rate, block| stream.push(rate, block))
    }

    pub(super) fn open_call(ring: Arc<super::local::session::Ring>) -> Result<Box<dyn super::local::live::Mic>, String> {
        open_input(None, move |rate, block| {
            ring.push(rate, block.iter().copied());
            true
        })
    }

    fn open_input(keep: Option<crate::dictation::keep::Tap>, push: impl Fn(f64, &[f32]) -> bool + 'static)
        -> Result<Box<dyn super::local::live::Mic>, String>
    {
        if !may_ask() {
            return Err(tr!(NOT_BUNDLED).to_string());
        }
        if microphone_status() != AVAuthorizationStatus::Authorized {
            return Err(tr!(MICROPHONE_OFF).to_string());
        }
        let over = Arc::new(AtomicBool::new(true));
        let finished = over.clone();
        let recording = keep.clone();
        let tap = RcBlock::new(move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| {
            if finished.load(Ordering::SeqCst) {
                return;
            }
            // SAFETY: the buffer is live for the call.
            let buffer = unsafe { buffer.as_ref() };
            first_channel(buffer, |rate, samples| {
                if !push(rate, samples) {
                    return;
                }
                if let Some(keep) = &keep {
                    keep.push(rate, samples);
                }
            });
        });
        let capture = start_capture(true, &tap, &over, recording)?;
        Ok(Box::new(Open { capture, _tap: tap, closed: Cell::new(false), over }))
    }

    /// The system's recognizer for one talk, as the talk asks it: it begins requests, hands them sound and has them end. What a request says goes back to the talk by the epoch that it was begun with.
    struct Hearing {
        recognizer: Retained<SFSpeechRecognizer>,
        on_device: bool,
        /// The talk that this recognizer is for. A request that it begins holds no more of the talk than this, so that a talk that is let go of is not kept alive by a request that the system has not
        /// finished with.
        talk: Weak<Talking>,
    }

    /// A talk that the tap of the microphone, the answers of the system and the one who holds the ear all reach (`restart::Shared`).
    type Talking = restart::Shared<Hearing>;

    /// A request that was begun, and what keeps it going. Its epoch is for the traces of what is done to it.
    struct Asked {
        request: Retained<SFSpeechAudioBufferRecognitionRequest>,
        task: Retained<SFSpeechRecognitionTask>,
        _handler: RcBlock<dyn Fn(*mut SFSpeechRecognitionResult, *mut NSError)>,
        epoch: u64,
    }

    /// What the system calls when a request answers: the answer goes back to the talk by the epoch that the request was begun with. `closed` is for the one hearing at the stop, whose every result is
    /// traced by its numbers.
    fn handler_of(talk: Weak<Talking>, epoch: u64, closed: bool) -> RcBlock<dyn Fn(*mut SFSpeechRecognitionResult, *mut NSError)> {
        RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
            // SAFETY: the system hands over objects that are live for the call, or null for the one that is not there.
            let (result, error) = unsafe { (result.as_ref(), error.as_ref()) };
            let Some(answer) = answer_of(epoch, closed, result, error) else { return };
            if let Some(talk) = talk.upgrade() {
                talk.answer(epoch, answer);
            }
        })
    }

    impl restart::Recognizer for Hearing {
        type Sound = Retained<AVAudioPCMBuffer>;
        type Request = Asked;

        /// Begins a request for the settings of the talk. No microphone is touched: what it hears is what is appended to it.
        fn begin(&mut self, epoch: u64) -> Result<Asked, String> {
            // SAFETY: reads a flag.
            if !unsafe { self.recognizer.isAvailable() } {
                return Err(tr!("Speech recognition is not available just now").to_string());
            }

            // SAFETY: the request is configured before it is used, with
            // properties it has; one that older systems lack is asked about first.
            let (request, on_device) = unsafe {
                let request = SFSpeechAudioBufferRecognitionRequest::new();
                request.setShouldReportPartialResults(true);
                request.setTaskHint(SFSpeechRecognitionTaskHint::Dictation);
                let on_device = self.on_device;
                if on_device {
                    request.setRequiresOnDeviceRecognition(true);
                }
                if request.respondsToSelector(sel!(setAddsPunctuation:)) {
                    request.setAddsPunctuation(true);
                }
                (request, on_device)
            };
            info!("voice recognizer: request {epoch} begun with words as it goes, on device {on_device}");

            let handler = handler_of(self.talk.clone(), epoch, false);
            // SAFETY: the request and the block are live; the task holds the block.
            let task = unsafe { self.recognizer.recognitionTaskWithRequest_resultHandler(&request, &handler) };
            Ok(Asked { request, task, _handler: handler, epoch })
        }

        fn append(&mut self, request: &Asked, sound: &Retained<AVAudioPCMBuffer>) {
            // SAFETY: the request takes buffers from any thread, and the sound is a copy that nobody writes to.
            unsafe { request.request.appendAudioPCMBuffer(sound) };
        }

        fn end_audio(&mut self, request: &Asked) {
            info!("voice recognizer: request {} is told that no more sound comes", request.epoch);
            // SAFETY: the request is live.
            unsafe { request.request.endAudio() };
        }

        fn cancel(&mut self, request: &Asked) {
            info!("voice recognizer: request {} is let go of", request.epoch);
            // SAFETY: the task is live.
            unsafe { request.task.cancel() };
        }

        /// The leave to listen is what the system says it is now: a talk that goes on for minutes may have had it taken back.
        fn allowed(&self) -> Result<(), String> {
            match access() {
                Access::Refused(why) => Err(why),
                _ => Ok(()),
            }
        }

        /// A request that hears sound that is already there, to say its last words and nothing else: it is given all of it before its task is made, as a request over a recording is, and it is told that
        /// no more comes. It is not asked for the words as it goes, and it has no hint of the kind of speech and no marks of punctuation asked of it: a request of its own beside the live ones, on purpose,
        /// since the live ones were seen to say none of their words as their last.
        fn begin_closed(&mut self, epoch: u64, sounds: &[Retained<AVAudioPCMBuffer>]) -> Result<Asked, String> {
            // SAFETY: reads a flag.
            if !unsafe { self.recognizer.isAvailable() } {
                return Err(tr!("Speech recognition is not available just now").to_string());
            }
            // SAFETY: the request is configured before it is used, with properties it has.
            let (request, on_device) = unsafe {
                let request = SFSpeechAudioBufferRecognitionRequest::new();
                request.setShouldReportPartialResults(false);
                let on_device = self.on_device;
                if on_device {
                    request.setRequiresOnDeviceRecognition(true);
                }
                (request, on_device)
            };
            for sound in sounds {
                // SAFETY: the request takes buffers from any thread, and the sound is a copy that nobody writes to.
                unsafe { request.appendAudioPCMBuffer(sound) };
            }
            // SAFETY: the request is live.
            unsafe { request.endAudio() };
            // What it was given, by numbers alone: how many pieces, how long they are all together, and the rate and the channels of the first (the tap gives them all alike).
            let total: Duration = sounds.iter().map(|sound| length_of(sound)).sum();
            // SAFETY: reads the format of a buffer that is live for the call.
            let (rate, channels) = sounds.first().map_or((0.0, 0), |sound| unsafe { (sound.format().sampleRate(), sound.format().channelCount()) });
            info!(
                "voice recognizer: request {epoch} begun over {} pieces of sound, {} ms of it, at {rate} Hz in {channels} channels, with no words as it goes, on device {on_device}, no more sound comes",
                sounds.len(),
                total.as_millis()
            );

            let handler = handler_of(self.talk.clone(), epoch, true);
            // SAFETY: the request and the block are live; the task holds the block.
            let task = unsafe { self.recognizer.recognitionTaskWithRequest_resultHandler(&request, &handler) };
            Ok(Asked { request, task, _handler: handler, epoch })
        }

        /// What the system says of a request whose last it has just given, by numbers and kinds alone, as `name=value` pairs: the state of its task (0 starting, 1 running, 2 finishing, 3 cancelling, 4
        /// completed), whether it is finishing or was let go of, and the kind and the code of the error that the task holds, if it holds one. Never the words, nor the system's own account of a failure.
        fn facts(&self, request: &Asked) -> Option<String> {
            // SAFETY: the task is live, and these only read it.
            let (state, finishing, cancelled, error) = unsafe { (request.task.state().0, request.task.isFinishing(), request.task.isCancelled(), request.task.error()) };
            let held = error.map_or_else(|| "none".to_string(), |error| format!("{}:{}", family_of(&error.domain().to_string()), error.code()));
            let pairs = [("state", state.to_string()), ("finishing", finishing.to_string()), ("cancelled", cancelled.to_string()), ("error", held)];
            Some(pairs.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join(" "))
        }
    }

    /// The kind of an error by its domain, for a trace: its code is what says which.
    fn family_of(domain: &str) -> &'static str {
        match domain {
            super::ASSISTANT => "assistant",
            super::LANGUAGE => "language",
            _ => "other",
        }
    }

    /// What the system's answer to a request comes to: its words so far, its words in full and how far into its sound they reach, or its failure and whether that is the recognizer's own end.
    ///
    /// The words that are not the last come with where the system places them in what the request was given, where it times every word of them (`restart::span`): the stretch that is heard again at the
    /// stop is told by that, and not by when the words were shown, which is later than they were said by as long as a recognizer takes to show them. `closed` is for the one hearing at the stop: every
    /// result of it is traced, and so is each last, by numbers alone.
    fn answer_of(epoch: u64, closed: bool, result: Option<&SFSpeechRecognitionResult>, error: Option<&NSError>) -> Option<Answer> {
        if let Some(result) = result {
            // SAFETY: the result is live for the call, and read only.
            let (transcription, last) = unsafe { (result.bestTranscription(), result.isFinal()) };
            // SAFETY: as above.
            let text = unsafe { transcription.formattedString() }.to_string();
            let times = timing_of(&transcription);
            if last || closed {
                let (segments, sure) = facts_of(&transcription);
                let (begins, ends) = times.map_or((0, 0), |(begins, ends)| (begins.as_millis(), ends.as_millis()));
                info!(
                    "voice recognizer: request {epoch} a result, last {last}, {segments} segments, {} characters, sure of them {sure} in a thousand, timed {}, from {begins} to {ends} ms",
                    text.chars().count(),
                    times.is_some()
                );
            }
            return Some(match (last, times) {
                (true, _) => Answer::Final { text, covered: covered_by(&transcription) },
                (false, Some((begins, ends))) if !text.trim().is_empty() => Answer::Timed { text, begins, ends },
                (false, _) => Answer::Words(text),
            });
        }
        let error = error?;
        let domain = error.domain().to_string();
        let family = family_of(&domain);
        info!("voice recognizer: request {epoch} a failure of the {family} kind, code {}", error.code());
        let again = matches!(Trouble::of(&domain, error.code() as i64), Trouble::NoSpeech | Trouble::Interrupted);
        Some(Answer::Failed { why: describe(error), again })
    }

    /// What a trace says of the segments of a transcription: how many there are, and how sure the system is of them on the whole, in thousandths. Never the words.
    fn facts_of(transcription: &SFTranscription) -> (usize, u32) {
        // SAFETY: the segments are live for the call, and read only.
        let sure: Vec<f32> = unsafe { transcription.segments().iter().map(|segment| segment.confidence()).collect() };
        let mean = if sure.is_empty() { 0.0 } else { sure.iter().sum::<f32>() / sure.len() as f32 };
        (sure.len(), (mean.clamp(0.0, 1.0) * 1000.0) as u32)
    }

    /// How far into its sound the words of a transcription reach: where the last of its segments ends, as the system times them from the beginning of what the request was given. None where it timed none.
    fn covered_by(transcription: &SFTranscription) -> Option<Duration> {
        // SAFETY: the segments are live for the call, and read only.
        let words: Vec<(f64, f64)> = unsafe { transcription.segments().iter().map(|segment| (segment.timestamp(), segment.duration())).collect() };
        restart::reach(words)
    }

    /// Where the system places the words of a transcription in the sound that its request was given: the beginning of the first and the end of the last, from the beginning of that sound. None where
    /// it does not time every word of them (a result that is not the last may not).
    fn timing_of(transcription: &SFTranscription) -> Option<(Duration, Duration)> {
        // SAFETY: the segments are live for the call, and read only.
        let words: Vec<(f64, f64)> = unsafe { transcription.segments().iter().map(|segment| (segment.timestamp(), segment.duration())).collect() };
        restart::span(words)
    }

    /// The recognizer for `settings` and the talk that it hears for: its words and failures come on `sink`. No request is begun yet.
    fn talking(settings: &Settings, sink: Sink) -> Result<Arc<Talking>, String> {
        if !may_ask() {
            return Err(tr!(NOT_BUNDLED).to_string());
        }
        let recognizer = recognizer(&settings.language)?;
        // Never downgrade a local call to network recognition, including a restarted request.
        // SAFETY: this reads the capability of the recognizer just created for this language.
        if settings.on_device && !unsafe { recognizer.supportsOnDeviceRecognition() } {
            return Err(tr!("Speech recognition is not available just now").to_string());
        }
        let on_device = settings.on_device;
        Ok(Arc::new_cyclic(|talk| {
            restart::Shared::new(Hearing { recognizer, on_device, talk: talk.clone() }, move |told| {
                let _ = sink.unbounded_send(super::heard_of(told));
            })
        }))
    }

    pub struct Listening {
        audio: Arc<std::sync::OnceLock<crate::voice::turns::realtime::Tap>>,
        capture: Capture,
        /// The talk, which goes on over a new request where the recognizer ends one by itself (`restart`).
        talk: Arc<Talking>,
        _tap: RcBlock<dyn Fn(NonNull<AVAudioPCMBuffer>, NonNull<AVAudioTime>)>,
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
            self.capture.close();
            true
        }
    }

    impl Ear for Listening {
        fn audio_tap(&self, tap: crate::voice::turns::realtime::Tap) {
            let _ = self.audio.set(tap);
        }

        fn voice_processing(&self) -> Option<bool> {
            processing_of(&self.capture.engine)
        }

        fn stop(&self) {
            if self.close() {
                info!("voice microphone: closed for the stop");
                self.talk.stop();
            }
        }

        fn cancel(&self) {
            self.close();
            self.talk.cancel();
        }

        /// An engine that was not closed here and is not running any more was stopped by the system: the input was pulled out or changed, and no sound comes through the tap again. The engine
        /// is never started again from here, and the sound that was held for a restart is let go of.
        fn lost(&self) -> Option<String> {
            if self.closed.get() {
                return None;
            }
            if self.capture.live() {
                return None;
            }
            self.close();
            self.capture.discard_recording();
            self.talk.lost();
            Some(tr!(MIC_GONE).to_string())
        }
    }

    impl Drop for Listening {
        fn drop(&mut self) {
            // The microphone is never left open.
            self.cancel();
        }
    }

    // AVAudioIONode.audioUnit is gated behind an optional binding feature.
    // The node owns this opaque pointer, which never leaves the control thread.
    #[repr(C)]
    struct OpaqueAudioComponentInstance { _private: [u8; 0] }
    // SAFETY: AudioUnit is a pointer to this opaque struct in AudioComponent.h.
    unsafe impl objc2::encode::RefEncode for OpaqueAudioComponentInstance {
        const ENCODING_REF: objc2::encode::Encoding = objc2::encode::Encoding::Pointer(
            &objc2::encode::Encoding::Struct(stringify!(OpaqueAudioComponentInstance), &[]));
    }
    type AudioUnit = *mut OpaqueAudioComponentInstance;
    const CURRENT_DEVICE: u32 = 2000; // kAudioOutputUnitProperty_CurrentDevice
    const GLOBAL_SCOPE: u32 = 0;

    #[link(name = "AudioToolbox", kind = "framework")]
    unsafe extern "C" {
        fn AudioUnitSetProperty(unit: AudioUnit, property: u32, scope: u32, element: u32,
            data: *const u32, size: u32) -> i32;
        fn AudioUnitGetProperty(unit: AudioUnit, property: u32, scope: u32, element: u32,
            data: *mut u32, size: *mut u32) -> i32;
    }

    struct Capture {
        engine: Retained<AVAudioEngine>,
        lease: RefCell<Option<super::mic_priority::AudioLease<'static>>>,
        input: MacInput,
        pinned: bool,
        recording: Option<crate::dictation::keep::Tap>,
    }

    impl Capture {
        fn unit(&self) -> Option<AudioUnit> {
            // SAFETY: the engine retains its input node and underlying AudioUnit.
            let unit: AudioUnit = unsafe { objc2::msg_send![&*self.engine.inputNode(), audioUnit] };
            (!unit.is_null()).then_some(unit)
        }

        fn bind(&self) -> bool {
            if !self.pinned { return self.connected() }
            let Some(unit) = self.unit() else { return false };
            // SAFETY: this stopped engine owns the unit. Only the unit's input
            // changes. The system default is never written.
            self.input.bind(|device| unsafe {
                AudioUnitSetProperty(unit, CURRENT_DEVICE, GLOBAL_SCOPE, 0, &device, size_of::<u32>() as u32) == 0
            }, || self.connected())
        }

        fn connected(&self) -> bool {
            if !self.pinned {
                // Voice processing can present an aggregate unit for the OS default.
                return MacInput::current(&[]).as_ref() == Some(&self.input);
            }
            let Some(unit) = self.unit() else { return false };
            let mut device = 0;
            let mut size = size_of::<u32>() as u32;
            // SAFETY: the property is one AudioDeviceID. Check its size and
            // recheck the UID in case CoreAudio has recycled the numeric handle.
            let status = unsafe { AudioUnitGetProperty(unit, CURRENT_DEVICE, GLOBAL_SCOPE, 0, &mut device, &mut size) };
            let actual = (status == 0 && size as usize == size_of::<u32>()).then_some(device);
            self.input.matches(actual, MacInput::live(self.input.device).as_ref())
        }

        fn live(&self) -> bool {
            // SAFETY: reads the running flag on the owning thread.
            unsafe { self.engine.isRunning() && self.connected() }
        }

        fn close(&self) {
            // SAFETY: the owner closes a successfully installed tap once.
            unsafe {
                self.engine.stop();
                self.engine.inputNode().removeTapOnBus(0);
            }
            self.lease.borrow_mut().take();
        }

        fn discard_recording(&self) {
            if let Some(recording) = &self.recording { drop(recording.take()); }
        }
    }

    type AudioTap = RcBlock<dyn Fn(NonNull<AVAudioPCMBuffer>, NonNull<AVAudioTime>)>;

    fn start_capture(processing: bool, tap: &AudioTap, closed: &AtomicBool,
        recording: Option<crate::dictation::keep::Tap>) -> Result<Capture, String> {
        let lease = super::mic_priority::AUDIO.claim(std::time::Duration::ZERO)
            .ok_or_else(|| tr!("Microphone in use").to_string())?;
        let order = crate::config::Config::load().0.voice.mic_priority;
        let input = MacInput::current(&order).ok_or_else(|| tr!("There is no microphone to listen to").to_string())?;
        let pinned = order.contains(&input.uid);
        let attempt = |processing| {
            // SAFETY: creates a private, stopped engine on the controlling thread.
            let engine = unsafe { AVAudioEngine::new() };
            let capture = Capture { engine, lease: RefCell::default(), input: input.clone(), pinned, recording: recording.clone() };
            // SAFETY: each attempt owns a stopped engine. Processing may replace
            // the unit, so bind afterwards and before negotiating the tap format.
            unsafe {
                let node = capture.engine.inputNode();
                if processing {
                    node.setVoiceProcessingEnabled_error(true)
                        .map_err(|error| tr_f!("The microphone would not open: {why}", why = error.localizedDescription()))?;
                    node.setVoiceProcessingAGCEnabled(false);
                }
                if !capture.bind() { return Err(tr!(MIC_GONE).to_string()) }
                // A switched unit's output format can still carry the previous rate.
                let hardware = node.inputFormatForBus(0);
                let format = if pinned && hardware.sampleRate() > 0.0 && hardware.channelCount() > 0 {
                    hardware
                } else { node.outputFormatForBus(0) };
                if format.sampleRate() <= 0.0 || format.channelCount() == 0 {
                    return Err(tr!("There is no microphone to listen to").to_string());
                }
                let block: *const DynBlock<dyn Fn(NonNull<AVAudioPCMBuffer>, NonNull<AVAudioTime>)> = &**tap;
                node.installTapOnBus_bufferSize_format_block(0, 1024, Some(&format), block.cast_mut());
                capture.engine.prepare();
                capture.engine.startAndReturnError().map_err(|error| {
                    node.removeTapOnBus(0);
                    tr_f!("The microphone would not open: {why}", why = error.localizedDescription())
                })?;
            }
            if !capture.live() {
                capture.close();
                return Err(tr!(MIC_GONE).to_string());
            }
            // Reject callbacks during startup, including from a failed first attempt.
            closed.store(false, Ordering::SeqCst);
            Ok(capture)
        };
        match attempt(processing) {
            Err(_) if processing => {
                info!("voice microphone: retrying the same input without voice processing");
                attempt(false)
            }
            result => result,
        }.map(|capture| {
            capture.lease.replace(Some(lease));
            capture
        })
    }

    fn processing_of(engine: &AVAudioEngine) -> Option<bool> {
        // SAFETY: the capture owns the running engine and reads it on its controlling thread.
        unsafe {
            if !engine.isRunning() { return None }
            let input = engine.inputNode();
            Some(input.isVoiceProcessingEnabled() && engine.outputNode().isVoiceProcessingEnabled()
                && !input.isVoiceProcessingBypassed() && !input.isVoiceProcessingInputMuted())
        }
    }

    pub fn listen(settings: &Settings, sink: Sink, processing: bool) -> Result<Listening, String> {
        if microphone_status() != AVAuthorizationStatus::Authorized {
            return Err(tr!(MICROPHONE_OFF).to_string());
        }
        let talk = talking(settings, sink.clone())?;
        // The first request is begun before the microphone is, so that nothing it hears is given to no one.
        talk.with(|talk| talk.start(Instant::now()))?;

        let levels = sink;
        let fed = talk.clone();
        let kept = settings.keep.clone();
        let audio = Arc::new(std::sync::OnceLock::<crate::voice::turns::realtime::Tap>::new());
        let attached = audio.clone();
        let count = AtomicU32::new(0);
        let dropped = AtomicU32::new(0);
        let over = Arc::new(AtomicBool::new(true));
        let finished = over.clone();
        let tap = RcBlock::new(move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| {
            if finished.load(Ordering::SeqCst) {
                return;
            }
            // SAFETY: the buffer is live for the call.
            let buffer = unsafe { buffer.as_ref() };
            // The talk takes a copy, which it may hold for the request that follows.
            if let Some(tap) = attached.get() {
                first_channel(buffer, |rate, data| tap.push(rate, data));
            }
            if let Some((sound, length)) = copy_of(buffer, processing) {
                fed.sound(sound, length);
            } else if dropped.fetch_add(1, Ordering::Relaxed) == 0 {
                // Said once: sound that cannot be copied is a gap in what the recognizer hears, and there may be many.
                info!("voice microphone: sound that cannot be copied for the recognizer is let go of");
            }
            if let Some(keep) = &kept {
                tap_sound(keep, buffer);
            }
            // A processed tap can deliver 100 ms at a time. Skipping two callbacks would
            // exceed the 250 ms interruption gap and discard every preceding syllable.
            if processing || count.fetch_add(1, Ordering::Relaxed).is_multiple_of(3) {
                let _ = levels.unbounded_send(Heard::Level(loudness(buffer)));
            }
        });
        let capture = start_capture(processing, &tap, &over, settings.keep.clone()).inspect_err(|_| talk.cancel())?;
        Ok(Listening { audio, capture, talk, _tap: tap, closed: Cell::new(false), over })
    }

    /// How much of the last of the sound a watch holds: more than a talk that begins in it asks for (`Onset` asks for two seconds at most).
    const KEPT: std::time::Duration = std::time::Duration::from_millis(2500);

    /// Where the tap of a watch puts the sound that it takes.
    enum Tapped {
        /// The microphone is open for its level alone: the sound is held for a moment, in memory, and the oldest of it is let go of.
        Held(Preroll<Retained<AVAudioPCMBuffer>>),
        /// The watch became a talk: the sound goes to it.
        Fed(Arc<Talking>),
    }

    /// What the tap of a watch reads and what changes when the watch becomes a talk: where the sound goes, and where its level is told.
    struct Taps {
        sound: Tapped,
        levels: Sink,
    }

    /// The open microphone that a watch holds and that the talk it becomes takes over.
    struct Mic {
        capture: Capture,
        tap: RcBlock<dyn Fn(NonNull<AVAudioPCMBuffer>, NonNull<AVAudioTime>)>,
        taps: Arc<Mutex<Taps>>,
        /// Tells the tap, which runs on another thread, to take nothing more.
        over: Arc<AtomicBool>,
    }

    impl Mic {
        /// Closes the microphone: the tap is told to take nothing more, the engine is stopped and the tap is taken off the input.
        fn close(&self) {
            self.over.store(true, Ordering::SeqCst);
            self.capture.close();
        }
    }

    /// A microphone that is open for its level alone (`Eye`): its tap tells how loud it is and holds the last moments of the sound in memory, and no recognizer is behind it.
    pub struct Watching {
        mic: RefCell<Option<Mic>>,
    }

    impl Ear for Watching {
        fn voice_processing(&self) -> Option<bool> {
            processing_of(&self.mic.borrow().as_ref()?.capture.engine)
        }

        fn stop(&self) {
            self.cancel();
        }

        fn cancel(&self) {
            let mic = self.mic.borrow_mut().take();
            if let Some(mic) = mic {
                mic.close();
            }
        }

        /// As a talk's: an engine that was not closed here and is not running any more was stopped by the system. It is never started again from here.
        fn lost(&self) -> Option<String> {
            if self.mic.borrow().as_ref()?.capture.live() {
                return None;
            }
            // Drop the watch and all its preroll before any possible adoption.
            self.cancel();
            Some(tr!(MIC_GONE).to_string())
        }
    }

    impl Drop for Watching {
        fn drop(&mut self) {
            // The microphone is never left open.
            self.cancel();
        }
    }

    impl Eye for Watching {
        fn adopt(self: Box<Self>, preroll: std::time::Duration, settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
            let Some(mic) = self.mic.borrow_mut().take() else {
                return Err(tr!(MIC_GONE).to_string());
            };
            // A microphone that the system took away is not one to begin a talk on.
            if !mic.capture.live() {
                mic.close();
                return Err(tr!(MIC_GONE).to_string());
            }
            // Anchor the onset to adoption. Creating the recognizer can take longer
            // than the requested lookback. The tap keeps a separate bounded startup tail.
            let onset = {
                let mut taps = mic.taps.lock().unwrap_or_else(PoisonError::into_inner);
                match &mut taps.sound {
                    Tapped::Held(held) => held.take(preroll),
                    Tapped::Fed(_) => unreachable!("a watch transfers its microphone once"),
                }
            };
            let talk = match talking(settings, sink.clone()) {
                Ok(talk) => talk,
                Err(why) => {
                    mic.close();
                    return Err(why);
                }
            };
            // The first request is begun before the tap is made to wait, as it always was: the system may take its time over it, and the tap goes on holding what it hears meanwhile.
            if let Err(why) = talk.with(|talk| talk.start(Instant::now())) {
                mic.close();
                return Err(why);
            }
            // Device changes during recognizer startup invalidate this adoption.
            if !mic.capture.live() {
                mic.close();
                talk.cancel();
                return Err(tr!(MIC_GONE).to_string());
            }
            // Queue the handover while the recognizer is busy. The tap may
            // enqueue live frames immediately after the swap, but no native
            // append can block it while we hold its lock.
            talk.with(|_| {
                let mut taps = mic.taps.lock().unwrap_or_else(PoisonError::into_inner);
                if let Tapped::Held(held) = &mut taps.sound {
                    for piece in onset.into_iter().chain(held.take(KEPT)) {
                        let length = length_of(&piece);
                        talk.sound(piece, length);
                    }
                }
                taps.sound = Tapped::Fed(talk.clone());
                taps.levels = sink;
            });
            Ok(Box::new(Listening { audio: Default::default(), capture: mic.capture, talk, _tap: mic.tap, closed: Cell::new(false), over: mic.over }))
        }
    }

    #[test]
    fn processed_input_copies_only_the_microphone_channel_without_losing_frames() {
        // SAFETY: the source and copy are owned here. Each non-interleaved channel has
        // four allocated frames, initialized below before the copy reads them.
        unsafe {
            // The channel-count initializer accepts only mono and stereo. Test the actual
            // nine-channel route using an explicit Core Audio discrete-in-order layout.
            use objc2::{class, msg_send, rc::Allocated, runtime::AnyObject};
            let raw: Allocated<AnyObject> = msg_send![class!(AVAudioChannelLayout), alloc];
            let tag: u32 = (147 << 16) | 9;
            let layout: Retained<AnyObject> = msg_send![raw, initWithLayoutTag: tag];
            let format: Retained<AVAudioFormat> = msg_send![AVAudioFormat::alloc(),
                initStandardFormatWithSampleRate: 48000.0_f64, channelLayout: &*layout];
            assert_eq!(format.channelCount(), 9);
            let input = AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(AVAudioPCMBuffer::alloc(), &format, 4).unwrap();
            input.setFrameLength(4);
            let data = input.floatChannelData();
            assert!(!data.is_null());
            for channel in 0..9 {
                std::slice::from_raw_parts_mut(data.add(channel).read().as_ptr(), 4).fill(channel as f32 + 0.25);
            }
            let (plain, _) = copy_of(&input, false).unwrap();
            assert_eq!(plain.format().channelCount(), 1);
            let (copy, duration) = copy_of(&input, true).unwrap();
            assert_eq!(copy.format().channelCount(), 1);
            assert_eq!(duration, Duration::from_secs_f64(4.0 / 48000.0));
            assert_eq!(copy.frameLength(), 4);
            assert_eq!(loudness(&copy), 1.0);
            let mono = copy.floatChannelData();
            assert!(!mono.is_null());
            assert_eq!(std::slice::from_raw_parts((*mono).as_ptr(), 4), &[0.25; 4]);
        }
    }

    /// How long the sound in a buffer lasts.
    fn length_of(buffer: &AVAudioPCMBuffer) -> Duration {
        // SAFETY: reads the length of a buffer that is live for the call, and the rate of its format.
        let (frames, rate) = unsafe { (buffer.frameLength(), buffer.format().sampleRate()) };
        if rate > 0.0 { Duration::try_from_secs_f64(frames as f64 / rate).unwrap_or(Duration::ZERO) } else { Duration::ZERO }
    }

    /// Discrete inputs lack speaker positions for a mono mix. Read the Core Audio
    /// layout tag through Objective-C since the optional layout bindings are off.
    fn discrete(format: &AVAudioFormat) -> bool {
        // SAFETY: channelLayout returns a nullable AVAudioChannelLayout and
        // layoutTag is an unsigned 32-bit AudioChannelLayoutTag.
        unsafe {
            let layout: Option<Retained<objc2::runtime::AnyObject>> = objc2::msg_send![format, channelLayout];
            layout.is_none_or(|layout| {
                let tag: u32 = objc2::msg_send![&*layout, layoutTag];
                matches!(tag >> 16, 147 | 65535)
            })
        }
    }

    /// The engine owns the tap buffer, so copy the frames before returning.
    fn copy_of(buffer: &AVAudioPCMBuffer, processed: bool) -> Option<(Retained<AVAudioPCMBuffer>, Duration)> {
        // SAFETY: the buffer is live for the call, and `frameLength` samples are valid in each of its channels, which are laid out apart when the format is not interleaved. The output has room for every frame in each copied channel.
        unsafe {
            let frames = buffer.frameLength();
            let format = buffer.format();
            let rate = format.sampleRate();
            let channels = format.channelCount() as usize;
            let from = buffer.floatChannelData();
            let length = Duration::try_from_secs_f64(frames as f64 / rate).ok()?;
            if from.is_null() || length.is_zero() || channels == 0 {
                return None;
            }
            // Voice processing can expose additional channels on a Mac. Feed the recognizer
            // only the microphone channel used by the level meter, never mix the other buses in.
            let mono = channels > 1 && (processed || discrete(&format));
            let format = if mono {
                AVAudioFormat::initStandardFormatWithSampleRate_channels(AVAudioFormat::alloc(), rate, 1)?
            } else {
                format
            };
            let channels = format.channelCount() as usize;
            let copy = AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(AVAudioPCMBuffer::alloc(), &format, frames)?;
            let to = copy.floatChannelData();
            if to.is_null() {
                return None;
            }
            copy.setFrameLength(frames);
            let stride = buffer.stride();
            if stride > 1 && mono {
                for frame in 0..frames as usize {
                    (*to).as_ptr().add(frame).write((*from).as_ptr().add(frame * stride).read());
                }
            } else if stride > 1 {
                std::ptr::copy_nonoverlapping((*from).as_ptr(), (*to).as_ptr(), frames as usize * stride);
            } else {
                for channel in 0..channels {
                    std::ptr::copy_nonoverlapping(from.add(channel).read().as_ptr(), to.add(channel).read().as_ptr(), frames as usize);
                }
            }
            Some((copy, length))
        }
    }

    /// Opens the microphone for its level alone: no recognizer is begun, and what it hears is told as a level and held in memory for the last moments only (`Eye`).
    pub fn watch(sink: Sink) -> Result<Watching, String> {
        if !may_ask() {
            return Err(tr!(NOT_BUNDLED).to_string());
        }
        if microphone_status() != AVAuthorizationStatus::Authorized {
            return Err(tr!(MICROPHONE_OFF).to_string());
        }
        let taps = Arc::new(Mutex::new(Taps { sound: Tapped::Held(Preroll::new(KEPT)), levels: sink }));
        let over = Arc::new(AtomicBool::new(true));
        let (shared, finished) = (taps.clone(), over.clone());
        let tap = RcBlock::new(move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| {
            if finished.load(Ordering::SeqCst) {
                return;
            }
            // SAFETY: the buffer is live for the call.
            let buffer = unsafe { buffer.as_ref() };
            let mut taps = shared.lock().unwrap_or_else(PoisonError::into_inner);
            match &mut taps.sound {
                Tapped::Held(held) => {
                    if let Some((piece, length)) = copy_of(buffer, true) {
                        held.push(piece, length);
                    }
                }
                Tapped::Fed(talk) => {
                    if let Some((sound, length)) = copy_of(buffer, true) {
                        talk.sound(sound, length);
                    }
                }
            }
            let _ = taps.levels.unbounded_send(Heard::Level(loudness(buffer)));
        });
        let capture = start_capture(true, &tap, &over, None)?;
        Ok(Watching { mic: RefCell::new(Some(Mic { capture, tap, taps, over })) })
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
    fn an_open_microphone_counts_itself_until_it_is_dropped_and_a_stop_does_not_let_go_of_it() {
        // A count of its own: other tests open microphones too, and the count of the program moves under them.
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let (sink, _heard) = futures::channel::mpsc::unbounded();
        let ear = Counted::on(&COUNT, Box::new(Pretending::unpaced("one two", sink)));
        assert_eq!(COUNT.load(std::sync::atomic::Ordering::SeqCst), 1);
        ear.stop();
        assert_eq!(COUNT.load(std::sync::atomic::Ordering::SeqCst), 1, "a microphone that was told to stop is held until its holder lets go");
        drop(ear);
        assert_eq!(COUNT.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    /// An ear whose microphone went, as the system says it.
    struct Unplugged;

    impl Ear for Unplugged {
        fn stop(&self) {}
        fn cancel(&self) {}
        fn lost(&self) -> Option<String> {
            Some(tr!(MIC_GONE).to_string())
        }
    }

    #[test]
    fn the_counted_ear_that_listen_hands_out_passes_on_what_its_microphone_did() {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let ear = Counted::on(&COUNT, Box::new(Unplugged));
        assert_eq!(ear.lost().as_deref(), Some("The microphone was unplugged or changed while it was listening"), "every ear of a conversation is a counted one: the loss must get through it");
    }

    #[test]
    fn an_ear_that_cannot_tell_never_says_that_its_microphone_went() {
        let (sink, _heard) = futures::channel::mpsc::unbounded();
        assert_eq!(Pretending::unpaced("one two", sink).lost(), None);
    }

    /// A microphone that is open for its level alone, which says how much of the program's count it saw while it was becoming a talk, and whether it was to be able to.
    #[cfg(target_os = "macos")]
    struct Staring {
        count: &'static std::sync::atomic::AtomicUsize,
        during: std::rc::Rc<std::cell::Cell<usize>>,
        refuse: bool,
    }

    #[cfg(target_os = "macos")]
    impl Ear for Staring {
        fn stop(&self) {}
        fn cancel(&self) {}
        fn lost(&self) -> Option<String> {
            Some(tr!(MIC_GONE).to_string())
        }
    }

    #[cfg(target_os = "macos")]
    impl Eye for Staring {
        fn adopt(self: Box<Self>, _: Duration, _: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
            self.during.set(self.count.load(std::sync::atomic::Ordering::SeqCst));
            if self.refuse {
                return Err("it would not go on".into());
            }
            Ok(Box::new(Unplugged))
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_watch_counts_as_an_open_microphone_and_the_talk_it_becomes_takes_the_count_over_with_no_gap() {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let during = std::rc::Rc::new(std::cell::Cell::new(99));
        let eye = CountedEye::on(&COUNT, Box::new(Staring { count: &COUNT, during: during.clone(), refuse: false }));
        assert_eq!(COUNT.load(std::sync::atomic::Ordering::SeqCst), 1, "a program that looks before it opens a microphone finds this one taken");
        assert_eq!(eye.lost().as_deref(), Some("The microphone was unplugged or changed while it was listening"), "what a watch says of its microphone gets through the count");
        let (sink, _heard) = futures::channel::mpsc::unbounded();
        let settings = Settings { language: "ru-RU".into(), on_device: true, keep: None };
        let talk = eye.adopt(Duration::from_millis(300), &settings, sink).expect("it becomes a talk");
        assert_eq!(during.get(), 1, "while it is becoming a talk it is still the one that is counted");
        assert_eq!(COUNT.load(std::sync::atomic::Ordering::SeqCst), 1, "after it, the talk is: one microphone, as before");
        drop(talk);
        assert_eq!(COUNT.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_watch_that_cannot_become_a_talk_leaves_no_microphone_counted() {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let during = std::rc::Rc::new(std::cell::Cell::new(99));
        let eye = CountedEye::on(&COUNT, Box::new(Staring { count: &COUNT, during: during.clone(), refuse: true }));
        let (sink, _heard) = futures::channel::mpsc::unbounded();
        let settings = Settings { language: String::new(), on_device: false, keep: None };
        assert_eq!(eye.adopt(Duration::from_millis(300), &settings, sink).err().as_deref(), Some("it would not go on"));
        assert_eq!(COUNT.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_watch_that_is_dropped_leaves_no_microphone_counted() {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let during = std::rc::Rc::new(std::cell::Cell::new(99));
        let eye = CountedEye::on(&COUNT, Box::new(Staring { count: &COUNT, during, refuse: false }));
        assert_eq!(COUNT.load(std::sync::atomic::Ordering::SeqCst), 1);
        drop(eye);
        assert_eq!(COUNT.load(std::sync::atomic::Ordering::SeqCst), 0);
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

    /// What a talk tells reaches the conversation as the words so far, the last words, or why there are none, each as itself: the one mapping that the Mac's recognizer and the tests of the talk share.
    #[test]
    fn what_a_talk_tells_is_what_the_conversation_hears() {
        use super::restart::Told;
        assert_eq!(heard_of(Told::Words("one".to_string())), Heard::Words("one".to_string()));
        assert_eq!(heard_of(Told::Said("one two".to_string())), Heard::Said("one two".to_string()));
        assert_eq!(heard_of(Told::Failed("why".to_string())), Heard::Failed("why".to_string()));
    }

    /// 1107 is an interrupted recognizer where the assistant says it and nothing of Dictation, and 201 is Dictation that is off where the language recognizer says it and nothing of a connection:
    /// the same code alone said the wrong thing once, so the pair is what is read.
    #[test]
    fn a_failure_is_known_by_its_domain_and_its_code_together() {
        assert_eq!(Trouble::of("kAFAssistantErrorDomain", 1110), Trouble::NoSpeech);
        assert_eq!(Trouble::of("kAFAssistantErrorDomain", 1107), Trouble::Interrupted);
        assert_eq!(Trouble::of("kLSRErrorDomain", 201), Trouble::DictationOff);
        for (domain, code) in [
            ("kLSRErrorDomain", 1107),
            ("kLSRErrorDomain", 1110),
            ("kAFAssistantErrorDomain", 201),
            ("kLSRErrorDomain", 202),
            ("NSCocoaErrorDomain", 201),
            ("", 1110),
        ] {
            assert_eq!(Trouble::of(domain, code), Trouble::Other, "{domain} {code} is none of the three");
        }
    }

    /// Three things are told in three sentences of Cursio's own, and the rest in the system's: a failure told as another one sends the person to the wrong place.
    #[test]
    fn each_failure_has_words_of_its_own() {
        let words: Vec<String> = [Trouble::NoSpeech, Trouble::Interrupted, Trouble::DictationOff]
            .map(|kind| kind.words().expect("a kind that is told in our words"))
            .into();
        assert!(words.iter().all(|said| !said.trim().is_empty()), "{words:?}");
        assert_eq!(words.iter().collect::<std::collections::HashSet<_>>().len(), 3, "three things, three sentences");
        assert_eq!(Trouble::Other.words(), None, "the rest are told in the system's own words");
    }

    #[test]
    fn a_failure_told_in_words_is_known_again_in_each_language_and_other_words_are_not_any_of_them() {
        for kind in [Trouble::NoSpeech, Trouble::Interrupted, Trouble::DictationOff] {
            assert_eq!(Trouble::told(&kind.words().unwrap()), kind, "{kind:?}");
            let _russian = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
            assert_eq!(Trouble::told(&kind.words().unwrap()), kind, "{kind:?}, in Russian");
        }
        // What the system itself says of the same failures is not what Cursio says of them.
        for system in ["Siri and Dictation are disabled", "The operation couldn\u{2019}t be completed", ""] {
            assert_eq!(Trouble::told(system), Trouble::Other, "{system:?}");
        }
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
