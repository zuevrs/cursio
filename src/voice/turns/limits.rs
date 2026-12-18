//! What the system will and will not do with the person's voice, so that a window can say it before anyone speaks: where the recognizer runs, whether it
//! can be reached just now, and which microphone the system would listen to. It asks the system what dictation asks it, and nothing is sent anywhere:
//! recognition is on this Mac where the language has a model for it, and Apple's own (as for dictation) where it has not.
//!
//! On Windows the same is read from what the PC lists (`reading`, which takes a moment and is for a thread of its own): a recognizer on this PC, or the online dictation of Windows and only
//! with the person's yes, or exactly what is missing and what to do about it (`Lack`). Nothing is ever recognized online without that yes, and a language that this PC cannot take is
//! never quietly taken by another way.

#[cfg(any(windows, test))]
use crate::speech::windows::{Consent, Facts, Missing, Next, Policy, Tag, Way, decide, notice};
use std::sync::Arc;

/// What the system says of recognizing one language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The language as a person names it, in its own letters (`English (United States)`), and as the system's identifier of it (`ru_RU`) where the system has no name for it; empty
    /// where it does not know the one that was asked for.
    pub language: String,
    /// The system has a recognizer for the language.
    pub known: bool,
    /// The recognizer can take audio just now: it may not, with Dictation turned off in the system's settings or where a language needs a connection.
    pub available: bool,
    /// The language has a model that runs on this Mac.
    pub on_device: bool,
    /// The microphone that the system would listen to, by its name; none where the Mac has none.
    pub input: Option<String>,
}

/// Where what the person says is recognized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On this Mac: the sound does not leave it.
    OnThisMac,
    /// By Apple's servers, as the system's own dictation does it for a language that has no model on this Mac, or where it was not asked to stay.
    AppleServers,
    /// It cannot be done now: the language is not one the system recognizes, or its recognizer is not available.
    Nowhere,
    /// On this PC (Windows): a recognizer that Windows lists for it hears them, and the sound does not leave it. Only a build for Windows (and its tests) has the place: nothing else makes it.
    #[cfg(any(windows, test))]
    OnThisPc,
    /// By the online dictation of Windows, which is Microsoft's service: only where the person said yes to it and did not ask to stay on this PC.
    #[cfg(any(windows, test))]
    Microsoft,
    /// What this PC can do is being read, which takes a moment (Windows): nothing is said of where the voice goes until it is.
    Checking,
}

/// What stands between a person and a conversation on this system, in words that say exactly what is missing and what to do, and what the strip can do about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lack {
    pub words: String,
    pub fix: Fix,
}

/// What the strip offers for a `Lack`: the way to where it is mended, or the one thing that a button of the strip can do itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(any(windows, test)), expect(dead_code, reason = "a Lack is made where Windows is read (`lack_of`): the strip names every way to mend one, and a Mac makes only `OwnSettings`, for a recognizer that it has not"))]
pub enum Fix {
    /// No button does it: the words say what to do, and the strip can only be put away.
    Words,
    /// The microphone's Privacy settings of Windows.
    Microphone,
    /// The sound settings of Windows, where the input device is chosen.
    Sound,
    /// The switch of Windows for online speech recognition.
    OnlineSwitch,
    /// The language settings of Windows, where a language is added.
    Languages,
    /// Cursio's own settings of the voice (the language, and staying on this PC).
    OwnSettings,
    /// The person's informed yes to the online dictation of Windows, which the strip asks for in the words of `notice`.
    Consent,
}

/// What a conversation can be held with, as read from the system: where the voice is recognized and the language it is recognized in, as a person reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    pub place: Place,
    pub language: String,
}

/// How the system is read for what a conversation needs of it, off the window's thread (it takes a moment): the language that was asked for (empty: the system's own), whether the person asked to
/// stay on this computer, and whether they said yes to hearing online.
pub type Reading = Arc<dyn Fn(&str, bool, bool) -> Result<Ready, Lack> + Send + Sync>;

/// The reading of this system, where a conversation is read before it begins and the strip says what is missing before anyone speaks: none where the system answers at once (`recognition`),
/// and none in a window that is drawn for a test or a scripted run, which touches nothing of the system.
pub fn reading() -> Option<Reading> {
    #[cfg(windows)]
    if !cfg!(feature = "offscreen") {
        return Some(Arc::new(|language, on_device, online| {
            let mic = crate::speech::windows::WindowsMic::system();
            ready_from(&mic.facts(), language, on_device, online)
        }));
    }
    None
}

/// What a PC with these `facts` can do for `language` (empty: Windows' own) under what the person asked for and allowed: the place, or the exact lack. Nothing is opened or asked.
#[cfg(any(windows, test))]
pub fn ready_from(facts: &Facts, language: &str, on_device: bool, online: bool) -> Result<Ready, Lack> {
    let want = Tag::parse(language);
    let policy = Policy { local_only: on_device, consent: online.then(|| Consent::to(Consent::current())) };
    match decide(facts, want.as_ref(), &policy) {
        Ok(Way::OnThisPc { language, .. }) => Ok(Ready { place: Place::OnThisPc, language: language.to_string() }),
        Ok(Way::Online { language }) => Ok(Ready { place: Place::Microsoft, language: language.to_string() }),
        Err(missing) => Err(lack_of(&missing)),
    }
}

/// What is missing, in words, with the one thing that mends it.
#[cfg(any(windows, test))]
pub fn lack_of(missing: &Missing) -> Lack {
    let why = missing.say();
    // What the person does about it, after what is missing: where Windows' own words for it already say how to mend it, those words are the whole of it.
    let (what_to_do, fix) = match missing.next() {
        Next::AllowMicrophone => (None, Fix::Microphone),
        Next::TurnOnOnlineRecognition => (None, Fix::OnlineSwitch),
        Next::ConnectMicrophone => (Some(tr!("Connect or turn on a microphone, then try again.").to_string()), Fix::Sound),
        Next::AskConsent => (Some(notice()), Fix::Consent),
        Next::IntegrateLocalEngine(language) => match missing {
            Missing::OnThisPc { online_could: true, .. } => (Some(tr!("To use it, turn off On this PC in Settings, Dictation, and allow it here.").to_string()), Fix::OwnSettings),
            _ => (Some(tr_f!("Add {language} to Windows in Settings, Time & language, Language & region, then try again.", language = language)), Fix::Languages),
        },
        Next::ChooseLanguage => (Some(tr!("Choose the language in Settings, Dictation.").to_string()), Fix::OwnSettings),
        Next::TryAgain => (Some(tr!("Try again in a moment.").to_string()), Fix::Words),
    };
    let words = match what_to_do {
        Some(what) => tr_f!("{why}. {what}", why = why, what = what),
        None => why,
    };
    Lack { words, fix }
}

/// What a person who chose the recognizer on this computer (`voice.recognizer`, `local`) is told when they ask for a call: it does not hear calls yet, and what they chose is not quietly taken by the
/// system's recognizer or by a network. The way out is the choice itself, in Cursio's own settings. It is built on every system, a Mac's included: that choice is the person's wherever the setting is read.
pub fn local_lack() -> Lack {
    let words = tr!("The recognizer on this computer does not hear calls yet, and the system's is not used in its place. To talk here, choose System in Settings, Dictation, Recognizer.");
    Lack { words: words.to_string(), fix: Fix::OwnSettings }
}

/// The reading of a person who chose the recognizer on this computer: `local_lack`, whatever was asked or allowed, and nothing of the system is read for it (its recognizers, its online dictation and
/// the permission of its microphone are for a person who did not choose otherwise).
pub fn local_reading() -> Reading {
    Arc::new(|_, _, _| Err(local_lack()))
}

/// What stands between a call and the person who chose `recognizer`: the lack of `local_lack` for the one on this computer, which hears no call yet, and nothing for the system's, whose own limits are
/// read where it is used. A conversation asks this before it reads, opens or listens to anything, on every system, so that a choice that was made is never answered by the other recognizer.
pub fn chosen_lack(recognizer: crate::config::VoiceRecognizer) -> Option<Lack> {
    (recognizer == crate::config::VoiceRecognizer::Local).then(local_lack)
}

impl Limits {
    /// Where the words are recognized when the person asked to stay on this Mac (`Config::on_device`) or did not. A language without a model here goes
    /// to Apple's servers whatever was asked: that is the system's own way, and the window can say so before the first word.
    pub fn place(&self, on_device: bool) -> Place {
        if !self.known || !self.available {
            Place::Nowhere
        } else if on_device && self.on_device {
            Place::OnThisMac
        } else {
            Place::AppleServers
        }
    }
}

/// What the system says of `language` (empty is the system's own). Reads settings of the system and opens nothing, so it asks the person nothing.
#[cfg(target_os = "macos")]
pub fn recognition(language: &str) -> Limits {
    use objc2::AllocAnyThread as _;
    use objc2_av_foundation::{AVCaptureDevice, AVMediaTypeAudio};
    use objc2_foundation::{NSLocale, NSString};
    use objc2_speech::SFSpeechRecognizer;

    let language = language.trim();
    // SAFETY: plain initialisers of the system's own classes, and reads of their properties; nothing is kept.
    unsafe {
        let recognizer = if language.is_empty() {
            SFSpeechRecognizer::init(SFSpeechRecognizer::alloc())
        } else {
            let locale = NSLocale::initWithLocaleIdentifier(NSLocale::alloc(), &NSString::from_str(language));
            SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale)
        };
        let input = AVMediaTypeAudio
            .and_then(|audio| AVCaptureDevice::defaultDeviceWithMediaType(audio))
            .map(|device| device.localizedName().to_string());
        match recognizer {
            Some(recognizer) => {
                let locale = recognizer.locale();
                let identifier = locale.localeIdentifier();
                let name = locale.localizedStringForLocaleIdentifier(&identifier).to_string();
                Limits {
                    language: if name.trim().is_empty() { identifier.to_string() } else { name },
                    known: true,
                    available: recognizer.isAvailable(),
                    on_device: recognizer.supportsOnDeviceRecognition(),
                    input,
                }
            }
            None => Limits { language: String::new(), known: false, available: false, on_device: false, input },
        }
    }
}

/// Only a Mac has a recognizer to ask.
#[cfg(not(target_os = "macos"))]
pub fn recognition(_language: &str) -> Limits {
    Limits { language: String::new(), known: false, available: false, on_device: false, input: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(known: bool, available: bool, on_device: bool) -> Limits {
        Limits { language: "en_US".into(), known, available, on_device, input: Some("Built-in Microphone".into()) }
    }

    #[test]
    fn a_language_with_a_model_here_stays_here_when_asked_to() {
        assert_eq!(limits(true, true, true).place(true), Place::OnThisMac);
    }

    #[test]
    fn a_language_without_a_model_here_goes_to_apple_whatever_was_asked() {
        assert_eq!(limits(true, true, false).place(true), Place::AppleServers);
        assert_eq!(limits(true, true, false).place(false), Place::AppleServers);
    }

    #[test]
    fn not_asking_to_stay_leaves_it_to_the_system() {
        assert_eq!(limits(true, true, true).place(false), Place::AppleServers);
    }

    #[test]
    fn a_recognizer_that_is_not_there_or_not_available_recognizes_nowhere() {
        assert_eq!(limits(false, false, false).place(true), Place::Nowhere);
        assert_eq!(limits(true, false, true).place(true), Place::Nowhere);
    }
}
