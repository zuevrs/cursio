//! What can go wrong with a microphone and a recognizer of Windows, as states that a person can act on: each has one wording and says what to do about it. The codes that Windows gives
//! are read in one place (`from_code`, `from_status`), so that the recognizers have nothing to guess at, and what is not known stays a code that is shown as it is and is never worded as
//! something else.

/// Which of the times that a capture is given ran out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slow {
    /// The recognizer did not say that it listens.
    Start,
    /// The recognizer did not give its last words after it was asked to.
    Finish,
    /// The talk was longer than any is allowed to be.
    Whole,
}

/// A failure of the microphone or of the recognizer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Windows' Privacy settings do not let desktop apps use the microphone, or the device refused Cursio when it was asked.
    Denied,
    /// There is no microphone.
    NoDevice,
    /// The microphone was taken away while it was open: unplugged, turned off, or the default input was changed.
    DeviceLost,
    /// Another program has the microphone and does not share it.
    Busy,
    /// Windows says that the microphone is not available and not why.
    Unavailable,
    /// Windows has no recognizer for the language (`ru-RU`).
    NoLanguage(String),
    /// The online speech recognition of Windows is switched off, or its privacy statement was not accepted.
    OnlineOff,
    /// The online recognizer could not be reached.
    Network,
    /// A recognizer that was meant to take free speech (named here) would not: it only follows phrases that it is given.
    NoDictation(String),
    /// The sound was too poor to be recognized.
    Poor,
    /// A time that a capture is given ran out.
    Slow(Slow),
    /// A recognizer failed with a code that has no words of its own: `HRESULT`.
    Engine(i32),
    /// The capture could not be started, and why.
    Start(String),
}

const E_ACCESSDENIED: u32 = 0x8007_0005;
const E_NOTFOUND: u32 = 0x8007_0490;
const PRIVACY_STATEMENT_DECLINED: u32 = 0x8004_5509;
const LANGUAGE_NOT_FOUND: u32 = 0x8004_503A;
const AUDCLNT_E_DEVICE_INVALIDATED: u32 = 0x8889_0004;
const AUDCLNT_E_DEVICE_IN_USE: u32 = 0x8889_000A;
const AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED: u32 = 0x8889_000E;

impl Trouble {
    /// What a code of Windows (an `HRESULT`) says of the recognizer or the microphone, for the language that was asked for. The codes here are the ones that Windows documents for speech
    /// and for its audio endpoints; any other is an `Engine` failure that shows its code.
    pub fn from_code(code: i32, language: &str) -> Trouble {
        match code as u32 {
            E_ACCESSDENIED => Trouble::Denied,
            E_NOTFOUND => Trouble::NoDevice,
            PRIVACY_STATEMENT_DECLINED => Trouble::OnlineOff,
            LANGUAGE_NOT_FOUND => Trouble::NoLanguage(language.to_string()),
            AUDCLNT_E_DEVICE_INVALIDATED => Trouble::DeviceLost,
            AUDCLNT_E_DEVICE_IN_USE | AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED => Trouble::Busy,
            _ => Trouble::Engine(code),
        }
    }

    /// What the status of a recognition by the online recognizer (`SpeechRecognitionResultStatus`) says: none where it is no failure (it succeeded, the person stopped it, or it gave up
    /// on silence, which is the quiet of a talk that had no words).
    pub fn from_status(status: i32, language: &str) -> Option<Trouble> {
        match status {
            0 | 5 | 7 | 8 => None,
            1 => Some(Trouble::NoLanguage(language.to_string())),
            4 => Some(Trouble::Poor),
            9 => Some(Trouble::Network),
            10 => Some(Trouble::Unavailable),
            // The grammar could not be matched to the language or compiled, or the status is not one that is known: the status number is all there is to show.
            other => Some(Trouble::Engine(other)),
        }
    }

    /// The words for the person.
    pub fn say(&self) -> String {
        match self {
            Trouble::Denied => tr!("Windows does not let Cursio use the microphone: turn on Let desktop apps access your microphone in Settings, Privacy & security, Microphone").to_string(),
            Trouble::NoDevice => tr!("There is no microphone to listen to").to_string(),
            Trouble::DeviceLost => tr!("The microphone was unplugged or changed while it was listening").to_string(),
            Trouble::Busy => tr!("The microphone is in use right now").to_string(),
            Trouble::Unavailable => tr!("Windows says the microphone is not available: another program may have it, or it is turned off").to_string(),
            Trouble::NoLanguage(language) => tr_f!("Windows has no speech recognition for `{language}` on this PC", language = language),
            Trouble::OnlineOff => tr!("Windows online speech recognition is off: turn it on in Settings, Privacy & security, Speech").to_string(),
            Trouble::Network => tr!("Windows could not reach its online speech recognition: check the connection").to_string(),
            Trouble::NoDictation(name) => tr_f!("`{name}` does not take free speech: it only follows phrases that it is given", name = name),
            Trouble::Poor => tr!("The sound was too poor to recognize: check the microphone").to_string(),
            Trouble::Slow(Slow::Start) => tr!("The recognizer did not begin to listen in time").to_string(),
            Trouble::Slow(Slow::Finish) => tr!("The recognizer did not give its last words in time").to_string(),
            Trouble::Slow(Slow::Whole) => tr!("The talk went on too long and was stopped").to_string(),
            Trouble::Engine(code) => tr_f!("Windows speech recognition failed ({code})", code = format!("0x{:08X}", *code as u32)),
            Trouble::Start(why) => tr_f!("The microphone would not open: {why}", why = why),
        }
    }
}
