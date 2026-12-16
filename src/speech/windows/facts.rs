//! What a PC can do for speech, what the person has allowed, and the one way that follows from the two (`decide`), or the exact thing that is missing.
//!
//! The rules, which nothing in here bends:
//! - Free speech with no network is claimed only for a recognizer that Windows lists as one of its desktop (dictation) recognizers. A recognizer that only follows phrases it is given
//!   (`Takes::Commands`) is never taken for dictation, and the online dictation of Windows is never counted as being on this PC.
//! - Where the person asked to stay on this PC (`Policy::local_only`, the `on_device` setting) nothing is ever sent anywhere: the answer is a recognizer on this PC or `Missing::OnThisPc`.
//! - Where it is not asked, the online dictation of Windows is a way only with the person's informed yes (`Consent`), given before any audio is opened, and never instead of a way that
//!   is on this PC. Nothing falls back from one to the other: the way that is decided here is the one that is opened, and if it cannot be opened, that is told.

use super::tag::Tag;
use super::trouble::Trouble;

/// What a recognizer on this PC takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// Free speech: a desktop recognizer of Windows, the engine of its own dictation, which needs no network.
    Dictation,
    /// Only the phrases that it is given: a grammar or a list of commands. Never to stand for dictation.
    Commands,
}

/// A recognizer that runs on this PC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offline {
    /// The id that SAPI opens it by.
    pub id: String,
    /// Its name, as Windows lists it.
    pub name: String,
    pub languages: Vec<Tag>,
    pub takes: Takes,
}

/// The online dictation of Windows: the recognition of free speech by Microsoft's service, which the voice has to travel to.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Online {
    /// The languages that Windows lists for it. Empty where it lists none, or where it could not be asked.
    pub languages: Vec<Tag>,
    /// The switch of Windows for it (Settings, Privacy & security, Speech, Online speech recognition): `None` where it could not be read, which is no claim either way.
    pub switched_on: Option<bool>,
}

impl Online {
    pub fn lists(&self, language: &Tag) -> bool {
        self.languages.iter().any(|listed| language.closeness(listed) > 0)
    }
}

/// What is known of the microphone before anything is opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mic {
    /// Nothing says no: there is a default input and the Privacy settings do not refuse.
    Ready,
    /// The Privacy settings of Windows do not let desktop apps use the microphone.
    Denied,
    /// Windows has no input device.
    NoDevice,
    /// It could not be read, which is no claim either way: opening it says.
    #[default]
    Unknown,
}

impl Mic {
    pub fn trouble(self) -> Option<Trouble> {
        match self {
            Mic::Denied => Some(Trouble::Denied),
            Mic::NoDevice => Some(Trouble::NoDevice),
            Mic::Ready | Mic::Unknown => None,
        }
    }
}

/// What this PC can do, as read from Windows with no microphone opened and nobody asked.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Facts {
    pub offline: Vec<Offline>,
    pub online: Online,
    pub microphone: Mic,
    /// The language that Windows is set to recognize, where it says: what is listened in when no language is asked for.
    pub system_language: Option<Tag>,
}

impl Facts {
    /// The recognizer on this PC that takes free speech in `language`, the nearest one when more than one does (the language and region before the language alone).
    pub fn dictation_for(&self, language: &Tag) -> Option<&Offline> {
        let mut best: Option<(&Offline, u8)> = None;
        for recognizer in self.offline.iter().filter(|recognizer| recognizer.takes == Takes::Dictation) {
            let near = recognizer.languages.iter().map(|listed| language.closeness(listed)).max().unwrap_or(0);
            if near > 0 && best.is_none_or(|(_, held)| near > held) {
                best = Some((recognizer, near));
            }
        }
        best.map(|(recognizer, _)| recognizer)
    }
}

/// The version of the wording that a yes has to be to (`notice`). It goes up when what the person is told changes, so that a yes to older words is not one.
const NOTICE: u32 = 1;

/// The person's informed yes to hearing through the online dictation of Windows. It is made only from the number of the wording that the person was shown (`notice`), and it counts only for the
/// current one. Cursio keeps nothing of it here: where it is remembered, and for how long, is for whoever asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Consent {
    notice: u32,
}

impl Consent {
    /// A yes to the wording numbered `notice`.
    pub fn to(notice: u32) -> Consent {
        Consent { notice }
    }

    /// The number of the wording that a yes has to be to: what `notice` says now.
    pub fn current() -> u32 {
        NOTICE
    }

    pub fn counts(self) -> bool {
        self.notice == NOTICE
    }
}

/// What the person is shown, in full, before the yes that `Consent::to(Consent::current())` stands for.
pub fn notice() -> String {
    tr!("Windows will send what you say to Microsoft's online speech service to turn it into text, as its own dictation does. Cursio keeps no recording. Allow this?").to_string()
}

/// What the person has asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    /// Recognize on this PC only (the `on_device` setting): nothing is ever sent anywhere.
    pub local_only: bool,
    /// The informed yes to the online dictation of Windows, where it was given.
    pub consent: Option<Consent>,
}

impl Default for Policy {
    /// The strict one: on this PC, and no yes given.
    fn default() -> Self {
        Policy { local_only: true, consent: None }
    }
}

/// The way that the audio is turned into words, once it is decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    /// A recognizer on this PC: the sound does not leave it.
    OnThisPc { recognizer: String, name: String, language: Tag },
    /// The online dictation of Windows: the voice goes to Microsoft's service.
    Online { language: Tag },
}

impl Way {
    /// Whether the voice leaves this PC.
    pub fn leaves_this_pc(&self) -> bool {
        matches!(self, Way::Online { .. })
    }
}

/// What the person or the program can do next about what is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// Turn the microphone on for desktop apps in the Privacy settings of Windows.
    AllowMicrophone,
    /// Plug in or turn on a microphone.
    ConnectMicrophone,
    /// Turn on the online speech recognition of Windows (Privacy settings, Speech).
    TurnOnOnlineRecognition,
    /// Show `notice()`, and on a yes call `WindowsMic::allow_online` with `Consent::to(Consent::current())`.
    AskConsent,
    /// A recognizer for this language that takes free speech and runs on this PC has to be integrated; Windows has none, and nothing is downloaded for it.
    IntegrateLocalEngine(Tag),
    /// The language is not given and Windows does not say its own: one has to be chosen.
    ChooseLanguage,
    /// Nothing the person can change: it may pass.
    TryAgain,
}

/// Why there is no way yet, and exactly which capability is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    /// The microphone: refused by Windows, or there is none.
    Microphone(Trouble),
    /// No language was asked for and Windows does not say its own.
    NoLanguage,
    /// The person asked to stay on this PC, and no recognizer here takes free speech in the language. `online_could`: the online dictation of Windows lists the language, so that
    /// leaving this PC would work, if the person allowed it.
    OnThisPc { language: Tag, online_could: bool },
    /// Neither a recognizer on this PC nor the online dictation of Windows has the language.
    Language { language: Tag },
    /// The online dictation lists the language, and Windows has it switched off.
    OnlineOff { language: Tag },
    /// The online dictation would do, and the person has not said yes to it.
    Consent { language: Tag },
}

impl Missing {
    /// The words for the person.
    pub fn say(&self) -> String {
        match self {
            Missing::Microphone(trouble) => trouble.say(),
            Missing::NoLanguage => tr!("Windows does not say which language to listen in: choose one in the dictation settings").to_string(),
            Missing::OnThisPc { language, online_could: true } => {
                tr_f!("This PC has no recognizer that takes free speech in `{language}` without a network. Windows online dictation has it, but it sends your voice to Microsoft", language = language)
            }
            Missing::OnThisPc { language, online_could: false } => {
                tr_f!("This PC has no recognizer that takes free speech in `{language}` without a network, and Windows online dictation does not have it either", language = language)
            }
            Missing::Language { language } => Trouble::NoLanguage(language.to_string()).say(),
            Missing::OnlineOff { .. } => Trouble::OnlineOff.say(),
            Missing::Consent { language } => tr_f!("Windows would send your voice in `{language}` to Microsoft to turn it into words, and that is not allowed yet", language = language),
        }
    }

    pub fn next(&self) -> Next {
        match self {
            Missing::Microphone(Trouble::Denied) => Next::AllowMicrophone,
            Missing::Microphone(Trouble::NoDevice) => Next::ConnectMicrophone,
            Missing::Microphone(_) => Next::TryAgain,
            Missing::NoLanguage => Next::ChooseLanguage,
            Missing::OnThisPc { language, .. } | Missing::Language { language } => Next::IntegrateLocalEngine(language.clone()),
            Missing::OnlineOff { .. } => Next::TurnOnOnlineRecognition,
            Missing::Consent { .. } => Next::AskConsent,
        }
    }
}

/// The way that follows from what the PC can do and what the person allowed, for `want` (none: Windows' own language), or the first thing that is missing.
pub fn decide(facts: &Facts, want: Option<&Tag>, policy: &Policy) -> Result<Way, Missing> {
    if let Some(trouble) = facts.microphone.trouble() {
        return Err(Missing::Microphone(trouble));
    }
    let Some(language) = want.or(facts.system_language.as_ref()) else {
        return Err(Missing::NoLanguage);
    };
    // On this PC first, whatever else is allowed: the voice stays where it is when it can.
    if let Some(found) = facts.dictation_for(language) {
        return Ok(Way::OnThisPc { recognizer: found.id.clone(), name: found.name.clone(), language: language.clone() });
    }
    let listed = facts.online.lists(language);
    if policy.local_only {
        return Err(Missing::OnThisPc { language: language.clone(), online_could: listed });
    }
    if !listed {
        return Err(Missing::Language { language: language.clone() });
    }
    if facts.online.switched_on == Some(false) {
        return Err(Missing::OnlineOff { language: language.clone() });
    }
    match policy.consent {
        Some(consent) if consent.counts() => Ok(Way::Online { language: language.clone() }),
        _ => Err(Missing::Consent { language: language.clone() }),
    }
}
