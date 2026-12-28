//! What the system will and will not do with the person's voice, so that a window can say it before anyone speaks: where the recognizer runs, whether it
//! can be reached just now, and which microphone the system would listen to. It asks the system what dictation asks it, and nothing is sent anywhere:
//! recognition is on this Mac where the language has a model for it, and Apple's own (as for dictation) where it has not.
//!
//! On Windows the same is read from what the PC lists (`reading`, which takes a moment and is for a thread of its own): a recognizer on this PC, or the online dictation of Windows and only
//! with the person's yes, or exactly what is missing and what to do about it (`Lack`). Nothing is ever recognized online without that yes, and a language that this PC cannot take is
//! never quietly taken by another way.
//!
//! A Mac answers at once (`mac_says`), so a call is read before it begins there too (`ready_on_a_mac`): a language that is not installed for a person who asked for their voice to stay
//! on this Mac is a lack that the strip says, and not a quiet turn to Apple's servers, which is what dictation does for the words that are typed.

#[cfg(target_os = "macos")]
use crate::speech::Access;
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
    /// By Apple's servers, as the system's own dictation does it for a language that has no model on this Mac. A call goes there only for a person who did not ask for their voice to stay on this Mac.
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
    Parakeet,
    External(crate::config::voice_provider::Cloud),
}

/// What stands between a person and a conversation on this system, in words that say exactly what is missing and what to do, and what the strip can do about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lack {
    pub words: String,
    pub fix: Fix,
    /// Cursio's own settings of the voice mend it too (another language, or staying on this computer): the strip offers the way to them beside the one of `fix`.
    pub own_settings_too: bool,
}

/// What the strip offers for a `Lack`: the way to where it is mended, or the one thing that a button of the strip can do itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(any(windows, test)), expect(dead_code, reason = "a Lack is made where Windows is read (`lack_of`) and where a Mac is (`ready_on_a_mac`): the strip names every way to mend one, and a Mac makes only `Microphone`, `Languages` and `OwnSettings`"))]
pub enum Fix {
    /// No button does it: the words say what to do, and the strip can only be put away.
    Words,
    /// Where the system lets the microphone, or the speech recognition, be allowed: the Privacy settings of Windows, or the pane of System Settings on a Mac that holds the one that is refused.
    Microphone,
    /// The sound settings, where the input device is chosen: Windows', and the Mac's.
    Sound,
    /// The switch of Windows for online speech recognition.
    OnlineSwitch,
    /// The language settings of Windows, where a language is added; on a Mac, the Keyboard settings, where Dictation is switched on and its languages are added.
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
    Lack { words, fix, own_settings_too: false }
}

/// What a person who chose the recognizer on this computer (`voice.recognizer`, `local`) is told when they ask for a call: it does not hear calls yet, and what they chose is not quietly taken by the
/// system's recognizer or by a network. The way out is the choice itself, in Cursio's own settings. It is built on every system, a Mac's included: that choice is the person's wherever the setting is read.
pub fn local_lack() -> Lack {
    let words = tr!("The recognizer on this computer does not hear calls yet, and the system's is not used in its place. To talk here, choose System in Settings, Dictation, Recognizer.");
    Lack { words: words.to_string(), fix: Fix::OwnSettings, own_settings_too: false }
}

/// The reading of a person who chose the recognizer on this computer: `local_lack`, whatever was asked or allowed, and nothing of the system is read for it (its recognizers, its online dictation and
/// the permission of its microphone are for a person who did not choose otherwise).
#[cfg(test)]
pub fn local_reading() -> Reading {
    Arc::new(|_, _, _| Err(local_lack()))
}

/// What stands between a call and the person who chose `recognizer`: the lack of `local_lack` for the one on this computer, which hears no call yet, and nothing for the system's, whose own limits are
/// read where it is used. A conversation asks this before it reads, opens or listens to anything, on every system, so that a choice that was made is never answered by the other recognizer.
#[cfg(test)]
pub fn chosen_lack(recognizer: crate::config::VoiceRecognizer) -> Option<Lack> {
    (recognizer == crate::config::VoiceRecognizer::Local).then(local_lack)
}

impl Limits {
    /// Where the words are recognized when the person asked to stay on this Mac (`Config::on_device`) or did not. A language without a model here goes
    /// to Apple's servers whatever was asked: that is the system's own way, which dictation takes. A call does not take it for a person who asked to stay (`ready_on_a_mac`).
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

/// What this Mac says before a call begins, asked at once (it reads settings of the system, opens nothing and asks nobody): whether Cursio may listen, and what the recognizer of `language` (empty is
/// the system's own) can do. None in a window that is drawn for a test or a scripted run, which touches nothing of the system.
#[cfg(target_os = "macos")]
pub fn mac_says(language: &str) -> Option<(Access, Limits)> {
    if cfg!(feature = "offscreen") {
        return None;
    }
    Some((crate::speech::access(), recognition(language)))
}

/// What a Mac can do for a call in `language` (empty is the system's own) when the person asked for their voice to stay on it, or did not (`on_device`): where it is recognized, or exactly what stands in
/// the way and what mends it, from what the system says (`mac_says`) and nothing else, so that a call is never said to be ready that could not hear. What the person mends first is said first: a leave to
/// listen that was refused, then the language. A leave that was not asked for yet is no lack, for the system asks at the first word.
///
/// A language that has no model on this Mac, for a person who asked for their voice to stay on it, is a lack here, and is not quietly sent to Apple's servers, which dictation does for the words that are
/// typed (`speech::listen`): only a person who turned staying off is sent there, and the explanation of a first call says so (`Place::AppleServers`). Nothing is added, downloaded or allowed for them.
#[cfg(target_os = "macos")]
pub fn ready_on_a_mac(access: &Access, limits: &Limits, language: &str, on_device: bool) -> Result<Ready, Lack> {
    if let Access::Refused(why) = access {
        return Err(Lack { words: why.clone(), fix: Fix::Microphone, own_settings_too: false });
    }
    // The language as a person reads it: as the system names it, else as it was set.
    let named = if limits.language.is_empty() { language.trim() } else { limits.language.as_str() };
    if !limits.known {
        let words = match language.trim() {
            "" => tr!("Speech recognition on this Mac does not know the language of this Mac. Choose a language in Cursio Settings, Dictation, then try again.").to_string(),
            set => tr_f!("Speech recognition on this Mac does not know {language}. Choose another language in Cursio Settings, Dictation, then try again.", language = set),
        };
        return Err(Lack { words, fix: Fix::OwnSettings, own_settings_too: false });
    }
    if !limits.available {
        let words = tr_f!("Speech recognition for {language} is not available just now. Turn on Dictation in System Settings, Keyboard, then try again.", language = named);
        return Err(Lack { words, fix: Fix::Languages, own_settings_too: false });
    }
    if on_device && !limits.on_device {
        let words = tr_f!("{language} is not installed on this Mac, and your voice is set to stay on it. Add the language in System Settings, Keyboard, Dictation, or choose another one in Cursio Settings, Dictation, then try again. Turning off On this Mac there lets Apple's servers hear you instead.", language = named);
        return Err(Lack { words, fix: Fix::Languages, own_settings_too: true });
    }
    Ok(Ready { place: limits.place(on_device), language: limits.language.clone() })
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

    /// What a Mac says before a call begins, from the system's answers alone: nothing here asks the system, opens a microphone or touches a setting.
    #[cfg(target_os = "macos")]
    mod before_a_call_on_a_mac {
        use super::*;

        fn read(access: Access, limits: Limits, language: &str, on_device: bool) -> Result<Ready, Lack> {
            ready_on_a_mac(&access, &limits, language, on_device)
        }

        #[test]
        fn a_language_that_is_not_installed_is_a_lack_for_a_voice_that_is_to_stay_on_this_mac_and_never_ready() {
            let lack = read(Access::Ready, limits(true, true, false), "en_US", true).expect_err("the call cannot start");
            assert_eq!(lack.fix, Fix::Languages, "the system's own language setup is where it is added");
            assert!(lack.own_settings_too, "and Cursio's own settings, where the person can choose another language or let the voice leave this Mac, mend it too");
            assert!(lack.words.contains("en_US") && !lack.words.contains('{'), "the language is named, and every hole of the words is filled: {}", lack.words);
        }

        #[test]
        fn the_same_language_goes_where_the_system_sends_it_for_a_person_who_did_not_ask_to_stay() {
            let ready = read(Access::Ready, limits(true, true, false), "en_US", false).expect("the person's own choice");
            assert_eq!(ready, Ready { place: Place::AppleServers, language: "en_US".into() });
        }

        #[test]
        fn a_language_that_is_installed_stays_on_this_mac_where_that_was_asked() {
            let ready = read(Access::Ready, limits(true, true, true), "en_US", true).expect("ready");
            assert_eq!(ready, Ready { place: Place::OnThisMac, language: "en_US".into() });
        }

        #[test]
        fn a_refused_leave_is_the_systems_own_words_and_not_a_language_lack_whatever_the_language_is() {
            let said = "What the system said of the leave that is off, and where to turn it on";
            let refused = Access::Refused(said.into());
            for limits in [limits(true, true, true), limits(true, true, false), limits(false, false, false)] {
                let lack = read(refused.clone(), limits, "en_US", true).expect_err("the call cannot hear");
                assert_eq!(lack.fix, Fix::Microphone);
                assert!(!lack.own_settings_too);
                assert_eq!(lack.words, said, "what the system said is said, as it said it");
            }
        }

        #[test]
        fn a_leave_that_was_not_asked_for_yet_is_no_lack_for_the_system_asks_at_the_first_word() {
            assert!(read(Access::Undecided, limits(true, true, true), "en_US", true).is_ok());
        }

        #[test]
        fn a_language_that_the_system_does_not_know_is_named_as_it_was_set_and_mended_in_cursios_own_settings() {
            let unknown = Limits { language: String::new(), known: false, available: false, on_device: false, input: None };
            let lack = read(Access::Ready, unknown.clone(), "xx_XX", true).expect_err("no recognizer");
            assert_eq!(lack.fix, Fix::OwnSettings);
            assert!(lack.words.contains("xx_XX"), "the language that was set is named: {}", lack.words);
            let own = read(Access::Ready, unknown, "", false).expect_err("no recognizer");
            assert_eq!(own.fix, Fix::OwnSettings);
            assert!(!own.words.contains("xx_XX") && !own.words.contains('{'), "with none set, none is named, and no hole is left open: {}", own.words);
            assert_ne!(own.words, lack.words);
        }

        #[test]
        fn a_recognizer_that_cannot_take_audio_just_now_is_mended_where_dictation_is_turned_on() {
            let lack = read(Access::Ready, limits(true, false, true), "en_US", true).expect_err("not available");
            assert_eq!(lack.fix, Fix::Languages);
            assert!(!lack.own_settings_too, "Cursio's settings do not turn a recognizer on");
            assert!(lack.words.contains("en_US") && !lack.words.contains('{'), "{}", lack.words);
        }

        #[cfg(feature = "offscreen")]
        #[test]
        fn a_window_that_is_drawn_for_a_test_reads_no_system() {
            assert!(mac_says("en_US").is_none(), "its calls are begun by the hooks of the test, and nothing of the Mac running it is asked");
        }
    }
}
