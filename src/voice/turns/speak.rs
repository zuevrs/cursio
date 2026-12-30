//! Installed voices read aloud on device. Calls on Mac and Windows can use an explicitly
//! enabled loopback service or Piper. A selected local engine owns the whole utterance,
//! including failure. Only disabling it restores the prior voice.
//!
//! Two things are decided by plain functions that run anywhere (`language_of`, `choose`): what language the reply is in, from its own letters first
//! and the person's dictation language as the tiebreak for what the letters cannot tell; and which of the installed voices says it, the best one of that
//! language and never one that is made for fun. The rest is the system's: the delegate of the synthesizer only puts what happened on a queue that the
//! window reads when it asks (`Speaker::poll`), so nothing the system calls back from its own threads runs conversation logic or touches the window.

use super::ids::SpeechId;
use super::stream::sentences;
use super::ports::Speaker;
use super::state::{NoVoice, Spoke};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// How good a voice is, as the system grades what it installs. The order is the order of preference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    /// An older voice of the system (the ones that came before the voices of today).
    Classic,
    /// A voice that comes with the system.
    Compact,
    /// A voice that the person downloaded in the better quality.
    Enhanced,
    Premium,
}

/// A voice that is installed on this Mac.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voice {
    /// The system's own name for it, which it is asked for by.
    pub id: String,
    pub name: String,
    /// The language and place, as a BCP 47 tag (`en-US`, `pt-BR`).
    pub language: String,
    pub grade: Grade,
    /// A voice that never reads a reply: one made for fun (a robot, a whisper, a bell) and one that is a person's own.
    pub skip: bool,
    /// It is the voice that the system itself gives for its language.
    pub preferred: bool,
}

/// What says a reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The text has no letters that show a language (numbers, signs): the system's own voice reads it.
    System,
    /// This installed voice.
    Voice { id: String },
}

/// How fast a reply is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pace {
    Slow,
    /// The system's own pace: nothing is asked of the voice.
    #[default]
    Normal,
    Fast,
}

/// What the person chose for how a reply is read: an installed voice, which reads what is in its own language, and the pace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    /// The system's id of the voice, or nothing where the Mac is left to choose.
    pub voice: String,
    pub pace: Pace,
    /// The chosen voice is used for any text and not only for its own language: for the sample that lets a person hear the voice itself.
    pub anywhere: bool,
}

thread_local! {
    /// What the person chose, which each voice of the window reads when it begins to say a reply: a spoken conversation and the reading of a passage alike. Set by the window when the settings are
    /// read and when they change, and nothing else writes it. A voice is only ever asked to speak from the window's own thread, which is where this stands.
    static PREFS: RefCell<Prefs> = const { RefCell::new(Prefs { voice: String::new(), pace: Pace::Normal, anywhere: false }) };
}

/// The person's choice is now `prefs`.
pub fn set_preferences(prefs: Prefs) {
    PREFS.with(|held| *held.borrow_mut() = prefs);
}

/// What the person chose.
pub fn preferences() -> Prefs {
    PREFS.with(|held| held.borrow().clone())
}

/// The rate that the system's synthesizer is given for a pace, in its own scale (0 to 1, where the system's own pace stands at a half): none for the system's own pace, which is left as it is,
/// so that a person who never chose anything hears what the system gives.
pub fn rate_of(pace: Pace) -> Option<f32> {
    match pace {
        Pace::Slow => Some(0.42),
        Pace::Normal => None,
        Pace::Fast => Some(0.58),
    }
}

/// The voice for a reply: of the language the reply is in, if the Mac has one that is not made for fun.
pub fn choose(text: &str, hint: &str, installed: &[Voice]) -> Result<Choice, NoVoice> {
    choose_for(&Prefs::default(), text, hint, installed)
}

fn missing_selection(prefs: &Prefs) -> NoVoice {
    if prefs.anywhere || prefs.voice.is_empty() {
        NoVoice::Unavailable
    } else {
        NoVoice::Failed(tr!("Voice unavailable. Select System or try again").to_string())
    }
}

/// The voice for a reply, with what the person chose: the installed voice that they named says what is in its own language, and a reply in another language goes to the voice that the Mac
/// would give it. An unavailable selection requires the person to choose again.
pub fn choose_for(prefs: &Prefs, text: &str, hint: &str, installed: &[Voice]) -> Result<Choice, NoVoice> {
    let usable: Vec<&Voice> = installed.iter().filter(|voice| !voice.skip).collect();
    if usable.is_empty() && prefs.voice.is_empty() {
        return Err(NoVoice::Unavailable);
    }
    let chosen = usable.iter().copied().find(|voice| !prefs.voice.is_empty() && voice.id == prefs.voice);
    if !prefs.voice.is_empty() && chosen.is_none() {
        return Err(missing_selection(prefs));
    }
    if let Some(voice) = chosen.filter(|_| prefs.anywhere) {
        return Ok(Choice::Voice { id: voice.id.clone() });
    }
    // The Windows room and the caller must select the same first voice.
    // The output selects the remaining voices as it queues each sentence.
    let Some(wanted) = language_of(sentences(text).next().unwrap_or(text), hint) else {
        return Ok(match chosen {
            Some(voice) => Choice::Voice { id: voice.id.clone() },
            None => Choice::System,
        });
    };
    let (language, place) = split(&wanted);
    if let Some(voice) = chosen.filter(|voice| split(&voice.language).0 == language) {
        return Ok(Choice::Voice { id: voice.id.clone() });
    }
    let home = home(&language);
    let best = usable
        .into_iter()
        .filter(|voice| split(&voice.language).0 == language)
        .max_by(|a, b| {
            let key = |voice: &Voice| {
                let voices_place = split(&voice.language).1;
                (!place.is_empty() && voices_place == place, voice.grade, voices_place.eq_ignore_ascii_case(home), voice.preferred)
            };
            // Of voices that are the same in all of that, the same one is taken every time.
            key(a).cmp(&key(b)).then_with(|| b.id.cmp(&a.id))
        });
    match best {
        Some(voice) => Ok(Choice::Voice { id: voice.id.clone() }),
        None => Err(NoVoice::Language(wanted)),
    }
}

/// The place whose voice is taken for a language that has voices of several, when the person's own place is not one of them: the one that most of the
/// language's speakers and the system's own default are.
fn home(language: &str) -> &'static str {
    match language {
        "en" => "us",
        "fr" => "fr",
        "es" => "es",
        "pt" => "br",
        "de" => "de",
        "it" => "it",
        "nl" => "nl",
        "zh" => "cn",
        "ar" => "sa",
        _ => "",
    }
}

/// A tag as its language and its place, in lower case and in upper case: `pt_BR` is `("pt", "BR")`, `en` is `("en", "")`.
fn split(tag: &str) -> (String, String) {
    let mut parts = tag.split(['-', '_']);
    let language = parts.next().unwrap_or_default().to_ascii_lowercase();
    let place = parts.find(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic())).unwrap_or_default().to_ascii_uppercase();
    (language, place)
}

/// The scripts that tell a language apart from the letters alone, as far as a voice goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Script {
    Latin,
    Cyrillic,
    Greek,
    Hebrew,
    Arabic,
    Devanagari,
    Thai,
    Hangul,
    Kana,
    Han,
    /// A script that one language writes, by its code.
    One(&'static str),
}

/// The scripts that one language of the voices writes, by the range of their letters.
const ONE_LANGUAGE: [(u32, u32, &str); 14] = [
    (0x530, 0x58F, "hy"),
    (0x980, 0x9FF, "bn"),
    (0xA00, 0xA7F, "pa"),
    (0xA80, 0xAFF, "gu"),
    (0xB80, 0xBFF, "ta"),
    (0xC00, 0xC7F, "te"),
    (0xC80, 0xCFF, "kn"),
    (0xD00, 0xD7F, "ml"),
    (0xD80, 0xDFF, "si"),
    (0xE80, 0xEFF, "lo"),
    (0x1000, 0x109F, "my"),
    (0x10A0, 0x10FF, "ka"),
    (0x1780, 0x17FF, "km"),
    (0x1C90, 0x1CBF, "ka"),
];

fn script_of(ch: char) -> Option<Script> {
    if !ch.is_alphabetic() {
        return None;
    }
    let code = ch as u32;
    if let Some((_, _, language)) = ONE_LANGUAGE.iter().find(|(first, last, _)| (*first..=*last).contains(&code)) {
        return Some(Script::One(language));
    }
    Some(match code {
        0x41..=0x5A | 0x61..=0x7A | 0xC0..=0xD6 | 0xD8..=0xF6 | 0xF8..=0x24F | 0x1E00..=0x1EFF => Script::Latin,
        0x370..=0x3FF | 0x1F00..=0x1FFF => Script::Greek,
        0x400..=0x52F => Script::Cyrillic,
        0x590..=0x5FF => Script::Hebrew,
        0x600..=0x6FF | 0x750..=0x77F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => Script::Arabic,
        0x900..=0x97F => Script::Devanagari,
        0xE00..=0xE7F => Script::Thai,
        0x1100..=0x11FF | 0xAC00..=0xD7AF => Script::Hangul,
        0x3040..=0x30FF => Script::Kana,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF => Script::Han,
        _ => return None,
    })
}

/// The primary language of a tag.
fn primary(tag: &str) -> String {
    split(tag).0
}

/// The language that a reply is in, as a tag a voice is asked for, or none where its letters say nothing (a line of numbers); `und` where they are of a
/// script that is not known here, which no voice speaks. It is read from the letters: a script that one language or a few use tells it, and a Latin text
/// is told from the little words of the languages that use it. What the letters cannot tell goes to `hint`, the person's own language (`ru-RU`), when it
/// is a language of the same script; and a Latin text that nothing tells is taken to be English, as most of what an agent says is.
pub fn language_of(text: &str, hint: &str) -> Option<String> {
    // Identifiers and file names are spoken as part of the surrounding
    // sentence. They should not outvote the words that introduce them.
    let prose = text.split('`').step_by(2).flat_map(str::split_whitespace).filter(|word| {
        let token = word.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '/' | '_' | '\\'));
        !token.contains(['/', '\\', '_', '.', ':', '=']) && !token.starts_with("--")
            && !token.as_bytes().windows(2).any(|s| s[0].is_ascii_lowercase() && s[1].is_ascii_uppercase())
    }).collect::<Vec<_>>().join(" ");
    let text = if prose.chars().any(char::is_alphabetic) { &prose } else { text };
    let mut count: Vec<(Script, usize)> = Vec::new();
    let mut unknown = false;
    for ch in text.chars().filter(|ch| ch.is_alphabetic()) {
        match script_of(ch) {
            Some(script) => match count.iter_mut().find(|(known, _)| *known == script) {
                Some((_, letters)) => *letters += 1,
                None => count.push((script, 1)),
            },
            None => unknown = true,
        }
    }
    let at = |script: Script| count.iter().find(|(known, _)| *known == script).map_or(0, |(_, letters)| *letters);
    let Some(&(script, _)) = count.iter().max_by_key(|(_, letters)| *letters) else {
        // Letters of a script that none of the above is: no voice is asked for, and the reply is shown.
        return unknown.then(|| "und".to_string());
    };
    let hinted = primary(hint);
    // A language of the script that the hint is one of: the hint, with its place.
    let of_hint = |languages: &[&str]| languages.contains(&hinted.as_str()).then(|| hint.trim().to_string());
    let has = |letters: &[char]| text.chars().any(|ch| letters.contains(&ch));
    Some(match script {
        Script::Latin => return Some(latin(text, hint)),
        Script::Cyrillic => {
            if has(&['ў', 'Ў']) {
                "be".into()
            } else if has(&['ї', 'Ї', 'є', 'Є', 'ґ', 'Ґ']) {
                "uk".into()
            } else {
                of_hint(&["ru", "uk", "be", "bg", "sr", "mk", "kk"]).unwrap_or_else(|| "ru".into())
            }
        }
        Script::One(language) => language.into(),
        Script::Greek => "el".into(),
        Script::Hebrew => "he".into(),
        Script::Arabic => of_hint(&["ar", "fa", "ur"]).unwrap_or_else(|| "ar".into()),
        Script::Devanagari => of_hint(&["hi", "mr", "ne"]).unwrap_or_else(|| "hi".into()),
        Script::Thai => "th".into(),
        Script::Hangul => "ko".into(),
        // Kana is only ever Japanese, and a text that has some in it is Japanese whatever else is in it.
        Script::Kana => "ja".into(),
        Script::Han if at(Script::Kana) > 0 => "ja".into(),
        Script::Han => of_hint(&["zh", "ja", "yue"]).unwrap_or_else(|| "zh".into()),
    })
}

/// The little words of a language and the letters that no other of these has, which is how a Latin text is told apart.
struct Words {
    language: &'static str,
    little: fn(&str) -> bool,
    letters: &'static [char],
}

const LATIN: [Words; 8] = [
    Words {
        language: "en",
        little: |word| {
            matches!(
                word,
                "the" | "and" | "is" | "are" | "of" | "to" | "in" | "that" | "it" | "for" | "with" | "this" | "was" | "you" | "not" |
                "have" | "be" | "on" | "from" | "but"
            )
        },
        letters: &[],
    },
    Words {
        language: "de",
        little: |word| {
            matches!(
                word,
                "der" | "die" | "das" | "und" | "ist" | "nicht" | "ein" | "eine" | "zu" | "mit" | "den" | "auf" | "ich" | "sie" | "dem" |
                "von" | "auch" | "wird" | "sich"
            )
        },
        letters: &['ß', 'ä', 'ö', 'ü'],
    },
    Words {
        language: "fr",
        little: |word| {
            matches!(
                word,
                "le" | "les" | "des" | "est" | "une" | "que" | "pas" | "pour" | "dans" | "avec" | "sur" | "qui" | "vous" | "nous" | "je" |
                "du" | "au" | "cette" | "sont" | "mais"
            )
        },
        letters: &['œ', 'ê', 'û', 'î'],
    },
    Words {
        language: "es",
        little: |word| {
            matches!(
                word,
                "los" | "las" | "del" | "una" | "por" | "con" | "para" | "pero" | "como" | "más" | "está" | "son" | "muy" | "fue" | "hay" |
                "esto" | "este" | "el"
            )
        },
        letters: &['ñ', '¿', '¡'],
    },
    Words {
        language: "it",
        little: |word| {
            matches!(
                word,
                "il" | "di" | "che" | "non" | "per" | "sono" | "della" | "con" | "gli" | "più" | "anche" | "questo" | "come" | "ma" |
                "nel" | "nella" | "dei" | "è"
            )
        },
        letters: &[],
    },
    Words {
        language: "pt",
        little: |word| {
            matches!(
                word,
                "os" | "não" | "uma" | "para" | "com" | "são" | "mais" | "como" | "mas" | "você" | "foi" | "ser" | "tem" | "isso" | "ao" |
                "dos" | "das" | "pelo" | "é"
            )
        },
        letters: &['ã', 'õ'],
    },
    Words {
        language: "nl",
        little: |word| {
            matches!(
                word,
                "de" | "het" | "een" | "van" | "is" | "dat" | "niet" | "op" | "te" | "ik" | "voor" | "met" | "zijn" | "ook" | "maar" |
                "aan" | "dit" | "er"
            )
        },
        letters: &[],
    },
    Words {
        language: "pl",
        little: |word| {
            matches!(
                word,
                "nie" | "jest" | "się" | "na" | "to" | "że" | "jak" | "ale" | "do" | "po" | "czy" | "tak" | "już" | "tylko"
            )
        },
        letters: &['ą', 'ć', 'ę', 'ł', 'ń', 'ś', 'ź', 'ż'],
    },
];

/// The language of a text in Latin letters, as a tag.
fn latin(text: &str, hint: &str) -> String {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphabetic()).filter(|word| !word.is_empty()).collect();
    let score = |of: &Words| {
        let little = words.iter().filter(|word| (of.little)(word)).count();
        let marks = lower.chars().filter(|ch| of.letters.contains(ch)).count();
        little + 2 * marks
    };
    let mut scored: Vec<(usize, &'static str)> = LATIN.iter().map(|of| (score(of), of.language)).collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    let (top, second) = (scored[0], scored[1]);
    let hinted = primary(hint);
    let latin_hint = LATIN.iter().any(|of| of.language == hinted) || matches!(hinted.as_str(), "tr" | "sv" | "da" | "nb" | "fi" | "cs" | "ro" | "hu" | "id" | "ca");
    // Evidence enough: a few little words that the next language has fewer of.
    if top.0 >= 2 && top.0 > second.0 + second.0 / 2 {
        // The person's own place goes with their own language: `en-GB` for someone who dictates in it.
        return if hinted == top.1 { hint.trim().to_string() } else { top.1.to_string() };
    }
    if latin_hint { hint.trim().to_string() } else { "en".to_string() }
}

fn locked<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing here panics while it holds a lock, and a queue that a thread that did panic left is still a queue.
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a system voice tells, kept apart from the thread that tells it: the system says how an utterance ended from whatever thread it likes, which puts
/// it here, and the window takes what is here when it asks (`Speaker::poll`). An utterance is known by the address that the system gave it, which is not
/// another's for as long as the system has it to tell about, so a late word about one that was stopped is told from the one that is being said.
#[derive(Default)]
struct Relay {
    live: Mutex<Option<(usize, SpeechId)>>,
    #[cfg(target_os = "macos")]
    first: Mutex<Option<usize>>,
    ended: Mutex<VecDeque<(SpeechId, Spoke)>>,
    /// What began to sound and was not yet taken, with the moment that the system said so (the Mac's synthesizer tells it).
    #[cfg(target_os = "macos")]
    began: Mutex<VecDeque<(SpeechId, std::time::Instant)>>,
}

impl Relay {
    /// The utterance at `key` is being said for `id`.
    fn begin(&self, key: usize, id: SpeechId) {
        *locked(&self.live) = Some((key, id));
        #[cfg(target_os = "macos")]
        { *locked(&self.first) = None; }
    }

    /// What is being said is let go of: what is told of it from now on is nothing.
    fn forget(&self) {
        let mut live = locked(&self.live);
        *live = None;
        locked(&self.ended).clear();
        #[cfg(target_os = "macos")]
        locked(&self.began).clear();
    }

    /// The system says that the utterance at `key` began to sound, at `at`. One that is not the live one (it was let go of, or is an old one) is nothing.
    #[cfg(target_os = "macos")]
    fn sounding(&self, key: usize, at: std::time::Instant) {
        if let Some((live, id)) = *locked(&self.live)
            && locked(&self.first).unwrap_or(live) == key
        {
            locked(&self.began).push_back((id, at));
        }
    }

    /// What began to sound since it was last taken, oldest first.
    #[cfg(target_os = "macos")]
    fn started(&self) -> Vec<(SpeechId, std::time::Instant)> {
        locked(&self.began).drain(..).collect()
    }

    fn is_live(&self, id: SpeechId) -> bool {
        locked(&self.live).is_some_and(|(_, live)| live == id)
    }

    fn is_quiet(&self) -> bool {
        locked(&self.live).is_none()
    }

    /// The system says that the utterance at `key` is over. One that is not the live one (it was let go of, or is an old one) is nothing.
    fn end(&self, key: usize, how: Spoke) {
        let mut live = locked(&self.live);
        if let Some((at, id)) = *live
            && at == key
        {
            *live = None;
            locked(&self.ended).push_back((id, how));
        }
    }

    /// What ended since it was last taken, oldest first.
    fn take(&self) -> Vec<(SpeechId, Spoke)> {
        locked(&self.ended).drain(..).collect()
    }

    /// Something is being said, or has ended and is not yet taken.
    fn busy(&self) -> bool {
        !self.is_quiet() || !locked(&self.ended).is_empty()
    }
}

/// The voice of this build: the Mac's own where this is a Mac, the one that Windows has where this is Windows, and none elsewhere.
pub fn system() -> Box<dyn Speaker> {
    // A window that is drawn for a test or a scripted run says nothing aloud.
    if cfg!(feature = "offscreen") {
        return Box::new(super::ports::Quiet::new(std::time::Duration::from_millis(330)));
    }
    #[cfg(target_os = "macos")]
    {
        piper::queued(Box::new(mac::MacVoice::new()))
    }
    #[cfg(windows)]
    {
        piper::queued(Box::new(service::pc::Pc::new(Box::new(windows::WindowsVoice::system()))))
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Box::new(super::ports::Mute)
    }
}

/// The voices of Windows (SAPI). All of it but the calls of the system is built for the tests of every platform, so that it is tried on a Mac as well.
#[cfg(any(windows, test))]
mod windows;
#[cfg(any(windows, target_os = "macos", test))]
mod destination;
#[cfg(any(target_os = "macos", windows))]
mod piper;
#[cfg(target_os = "macos")]
pub(crate) use piper::{piper_model, piper_program, sample_rate};
#[cfg(any(target_os = "macos", windows))]
mod service;
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use windows::WindowsStandIn;

/// The voices that this computer has installed and may read a reply with (the ones made for fun and a person's own are left out), grouped by language and best first within one (SAPI's on Windows,
/// which takes a moment to list: ask from a thread that is not the window's). None where this build has no synthesizer. A window that is drawn for a test or a scripted run is given a few stand-ins, so that what Settings does with a list does not depend on what the computer has.
pub fn listed() -> Vec<Voice> {
    let mut voices = if cfg!(feature = "offscreen") {
        stand_ins()
    } else {
        #[cfg(target_os = "macos")]
        {
            mac::installed()
        }
        #[cfg(windows)]
        {
            windows::WindowsVoice::installed()
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            Vec::new()
        }
    };
    voices.retain(|voice| !voice.skip);
    voices.sort_by(|a, b| a.language.cmp(&b.language).then(b.grade.cmp(&a.grade)).then_with(|| a.name.cmp(&b.name)));
    voices
}

/// The voices of a window that says nothing aloud, a name, a language and a grade on a line (`stand_in_voices.tsv`).
fn stand_ins() -> Vec<Voice> {
    include_str!("stand_in_voices.tsv")
        .lines()
        .filter_map(|line| {
            let mut cells = line.split('\t');
            let (name, language, grade) = (cells.next()?, cells.next()?, cells.next()?);
            let grade = match grade {
                "enhanced" => Grade::Enhanced,
                _ => Grade::Compact,
            };
            Some(Voice { id: format!("stand-in.{}", name.to_lowercase()), name: name.to_string(), language: language.to_string(), grade, skip: false, preferred: true })
        })
        .collect()
}

#[cfg(any(target_os = "macos", test))]
mod inventory {
    use super::{Voice, locked};
    use std::sync::{Arc, Mutex};
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Warm the catalog off the window thread. A cold first reply can still
    /// enumerate synchronously if the worker has not published a list yet.
    #[derive(Default)]
    pub(super) struct Voices {
        held: Mutex<Option<Vec<Voice>>>,
        listing: AtomicBool,
    }

    impl Voices {
        /// A menu snapshot or a previous call may still have a listing in flight.
        /// Give it no way to publish into the next call.
        pub(super) fn prepare(self: &mut Arc<Self>, load: fn() -> Vec<Voice>) {
            *self = Arc::default();
            self.refresh(load);
        }

        pub(super) fn preview(installed: &[Voice]) -> Arc<Self> {
            Arc::new(Self { held: Mutex::new(Some(installed.to_vec())), ..Default::default() })
        }

        pub(super) fn refresh(self: &Arc<Self>, load: fn() -> Vec<Voice>) {
            if self.listing.swap(true, Ordering::AcqRel) {
                return;
            }
            let this = self.clone();
            let began = std::thread::Builder::new().name("voices".into()).spawn(move || {
                let list = load();
                *locked(&this.held) = Some(list);
                this.listing.store(false, Ordering::Release);
            });
            if began.is_err() {
                self.listing.store(false, Ordering::Release);
            }
        }

        pub(super) fn get(&self, load: fn() -> Vec<Voice>) -> Vec<Voice> {
            if let Some(list) = locked(&self.held).clone() {
                return list;
            }
            let list = load();
            *locked(&self.held) = Some(list.clone());
            list
        }
    }

    #[cfg(test)]
    #[test]
    fn a_late_inventory_cannot_restore_a_removed_selection() {
        use super::{Grade, Prefs, Voice, choose_for};
        fn installed() -> Vec<Voice> {
            vec![Voice {
                id: "remaining".into(), name: "Available".into(), language: "en-AU".into(),
                grade: Grade::Enhanced, skip: false, preferred: false,
            }]
        }
        let removed = Voice { id: "removed".into(), ..installed().remove(0) };
        let prefs = Prefs { voice: removed.id.clone(), ..Default::default() };
        let mut current = Voices::preview(std::slice::from_ref(&removed));
        let previous = current.clone();
        current.prepare(installed);
        *locked(&previous.held) = Some(vec![removed]);
        let resolve = |voices: &Voices| choose_for(&prefs, "84", "", &voices.get(installed));
        assert!(resolve(&previous).is_ok());
        assert!(matches!(resolve(&current), Err(super::NoVoice::Failed(_))));
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::{NSObjectProtocol as _, ProtocolObject};
    use objc2::{AllocAnyThread as _, DefinedClass as _, define_class, msg_send, sel};
    use objc2_avf_audio::{
        AVSpeechBoundary, AVSpeechSynthesisVoice, AVSpeechSynthesisVoiceQuality, AVSpeechSynthesisVoiceTraits, AVSpeechSynthesizer,
        AVSpeechSynthesizerDelegate, AVSpeechUtterance,
    };
    use objc2_foundation::{NSObject, NSObjectProtocol, NSString};
    use std::cell::OnceCell;
    use std::sync::Arc;
    use super::inventory::Voices;

    /// Whether the voice of this name is one that the system makes for fun: for a system that does not say so itself (it does from macOS 14).
    fn for_fun(name: &str) -> bool {
        matches!(
            name,
            "Albert" | "Bad News" | "Bahh" | "Bells" | "Boing" | "Bubbles" | "Cellos" | "Deranged" | "Good News" | "Hysterical" |
            "Jester" | "Organ" | "Pipe Organ" | "Princess" | "Superstar" | "Trinoids" | "Whisper" | "Wobble" | "Zarvox"
        )
    }

    /// What the ids of the system's older voices begin with.
    const CLASSIC: &str = "com.apple.speech.synthesis.voice.";

    struct Ivars {
        relay: Arc<Relay>,
    }

    define_class!(
        // SAFETY: `NSObject` has no subclassing requirements and `Chorus` does not implement `Drop`.
        #[unsafe(super(NSObject))]
        #[name = "CursioVoiceChorus"]
        #[ivars = Ivars]
        struct Chorus;

        unsafe impl NSObjectProtocol for Chorus {}

        unsafe impl AVSpeechSynthesizerDelegate for Chorus {
            #[unsafe(method(speechSynthesizer:didStartSpeechUtterance:))]
            fn started(&self, _synthesizer: &AVSpeechSynthesizer, utterance: &AVSpeechUtterance) {
                self.ivars().relay.sounding(std::ptr::from_ref(utterance) as usize, std::time::Instant::now());
            }

            #[unsafe(method(speechSynthesizer:didFinishSpeechUtterance:))]
            fn finished(&self, _synthesizer: &AVSpeechSynthesizer, utterance: &AVSpeechUtterance) {
                self.ivars().relay.end(std::ptr::from_ref(utterance) as usize, Spoke::Finished);
            }

            #[unsafe(method(speechSynthesizer:didCancelSpeechUtterance:))]
            fn cancelled(&self, _synthesizer: &AVSpeechSynthesizer, utterance: &AVSpeechUtterance) {
                self.ivars().relay.end(std::ptr::from_ref(utterance) as usize, Spoke::Cut);
            }
        }
    );

    /// The voices that this Mac has installed, as it names them. The system takes a tenth of a second to list them, so this is not asked on the window's
    /// own thread where it can be helped (`Voices`).
    pub(super) fn installed() -> Vec<Voice> {
        autoreleasepool(|_| {
            // SAFETY: class methods that list what the system has, and reads of the properties of what they give; nothing is kept past the call.
            unsafe {
                let all = AVSpeechSynthesisVoice::speechVoices();
                let mut voices = Vec::new();
                for at in 0..all.count() {
                    let voice = all.objectAtIndex(at);
                    let id = voice.identifier().to_string();
                    let name = voice.name().to_string();
                    let traits =
                        if voice.respondsToSelector(sel!(voiceTraits)) { voice.voiceTraits() } else { AVSpeechSynthesisVoiceTraits::None };
                    let skip = traits.contains(AVSpeechSynthesisVoiceTraits::IsNoveltyVoice)
                        || traits.contains(AVSpeechSynthesisVoiceTraits::IsPersonalVoice)
                        || for_fun(&name);
                    let quality = voice.quality();
                    let grade = if id.starts_with(CLASSIC) {
                        Grade::Classic
                    } else if quality == AVSpeechSynthesisVoiceQuality::Premium {
                        Grade::Premium
                    } else if quality == AVSpeechSynthesisVoiceQuality::Enhanced {
                        Grade::Enhanced
                    } else {
                        Grade::Compact
                    };
                    voices.push(Voice { id, name, language: voice.language().to_string(), grade, skip, preferred: false });
                }
                // The voice that the system itself gives for a tag is the one that it would speak that tag with.
                let mut given: Vec<(String, Option<String>)> = Vec::new();
                for voice in &mut voices {
                    let preferred = match given.iter().find(|(tag, _)| *tag == voice.language) {
                        Some((_, preferred)) => preferred.clone(),
                        None => {
                            let found = AVSpeechSynthesisVoice::voiceWithLanguage(Some(&NSString::from_str(&voice.language)))
                                .map(|found| found.identifier().to_string());
                            given.push((voice.language.clone(), found.clone()));
                            found
                        }
                    };
                    voice.preferred = preferred.as_deref() == Some(voice.id.as_str());
                }
                voices
            }
        })
    }

    /// The system's synthesizer and the delegate that tells how it went.
    struct Parts {
        synth: Retained<AVSpeechSynthesizer>,
        /// The synthesizer holds its delegate weakly: it is kept here, for as long as the synthesizer is.
        _delegate: Retained<Chorus>,
    }

    /// The Mac's voices, saying one reply at a time. Nothing of the system is made until the first thing is asked of it.
    pub struct MacVoice {
        destination: Option<destination::Destination>,
        parts: OnceCell<Parts>,
        relay: Arc<Relay>,
        voices: Arc<Voices>,
        /// What is being said, kept for as long as it is the live one.
        utterances: Vec<Retained<AVSpeechUtterance>>,
        local: Option<super::piper::Source>,
        reading: Option<super::piper::Reply>,
        service: Option<super::service::Source>,
        synthesis: Option<super::service::Reply>,
    }

    impl MacVoice {
        pub fn new() -> MacVoice {
            MacVoice { destination: None, parts: OnceCell::new(), relay: Arc::new(Relay::default()), voices: Arc::new(Voices::default()), utterances: Vec::new(), local: None, reading: None, service: None, synthesis: None }
        }

        fn parts(&self) -> &Parts {
            self.parts.get_or_init(|| {
                let this = Chorus::alloc().set_ivars(Ivars { relay: self.relay.clone() });
                // SAFETY: `NSObject`'s `init` is its designated initializer.
                let delegate: Retained<Chorus> = unsafe { msg_send![super(this), init] };
                // SAFETY: a plain initializer of the system's class; the delegate is set once and taken off again when the voice goes.
                let synth = unsafe {
                    let synth = AVSpeechSynthesizer::new();
                    synth.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
                    synth
                };
                Parts { synth, _delegate: delegate }
            })
        }

        /// Stops what is said, at once, and forgets it: what the system says of it after this is nothing.
        fn cut(&mut self) {
            self.destination = None;
            self.synthesis = None;
            self.reading = None;
            self.relay.forget();
            if !std::mem::take(&mut self.utterances).is_empty()
                && let Some(parts) = self.parts.get()
            {
                // SAFETY: the synthesizer is live, and stopping is what it is asked to do.
                unsafe { parts.synth.stopSpeakingAtBoundary(AVSpeechBoundary::Immediate) };
            }
        }
    }

    impl Speaker for MacVoice {
        fn local_service(&self) -> bool {
            self.service.is_some()
        }

        fn call_voice(&mut self, config: &crate::config::VoiceConfig) {
            let service = super::service::Source::selected(config);
            let next = if service.is_some() || config.piper_disabled { None } else { super::piper::Source::from_paths(&config.piper_binary, &crate::speech::providers::packs::selected(&config.piper_model)) };
            if self.local != next || self.service != service {
                self.service = service;
                self.cut();
                self.local = next;
                // A call can prepare before its new provider is applied.
                // Discard the system inventory while a local engine owns speech.
                if self.local.is_some() || self.service.is_some() {
                    self.voices = Arc::default();
                }
            }
        }

        fn prepare(&mut self) {
            self.cut();
            if self.local.is_none() && self.service.is_none() {
                self.parts();
                self.voices.prepare(installed);
            }
        }

        fn prepare_preview(&mut self, installed: &[Voice]) {
            self.cut();
            self.voices = Voices::preview(installed);
        }

        fn speak(&mut self, id: SpeechId, text: &str, language: &str) -> Result<(), NoVoice> {
            let prefs = preferences();
            self.cut();
            if let Some(service) = self.service.clone() {
                // Settings and the call gear mark their preview sentences separately.
                if prefs.anywhere { return Err(NoVoice::Unavailable); }
                self.synthesis = Some(service.start(id, text, prefs.pace)?);
                return Ok(());
            }
            if let Some(local) = self.local.clone() {
                self.reading = Some(local.start_for(id, text, prefs.pace, language)?);
                return Ok(());
            }
            let destination = destination::Destination::capture();
            let voices = self.voices.get(installed);
            self.voices.refresh(installed);
            let utterances = sentences(text).map(|sentence| {
                let choice = choose_for(&prefs, sentence, language, &voices)?;
                // SAFETY: the utterance is made and set on this thread; the voice is looked up by an id that the system gave a moment ago.
                let utterance = unsafe {
                    let utterance = AVSpeechUtterance::speechUtteranceWithString(&NSString::from_str(sentence));
                    if let Some(rate) = rate_of(prefs.pace) {
                        utterance.setRate(rate);
                    }
                    if let Choice::Voice { id: voice } = &choice {
                        match AVSpeechSynthesisVoice::voiceWithIdentifier(&NSString::from_str(voice)) {
                            Some(voice) => utterance.setVoice(Some(&voice)),
                            // Listed and not there to be had: a voice that was not downloaded, or was taken away since.
                            None => return Err(missing_selection(&prefs)),
                        }
                    }
                    utterance
                };
                Ok(utterance)
            }).collect::<Result<Vec<_>, NoVoice>>()?;
            let first = utterances.first().ok_or(NoVoice::Unavailable)?;
            let last = utterances.last().ok_or(NoVoice::Unavailable)?;
            self.parts();
            if destination.changed() {
                return Err(NoVoice::Unavailable);
            }
            self.destination = Some(destination);
            self.relay.begin(Retained::as_ptr(last) as usize, id);
            *locked(&self.relay.first) = Some(Retained::as_ptr(first) as usize);
            for utterance in &utterances {
                // SAFETY: the same private synthesizer queues and purges the whole reply.
                unsafe { self.parts().synth.speakUtterance(utterance) };
            }
            self.utterances = utterances;
            Ok(())
        }

        fn stop_with_progress(&mut self, id: SpeechId) -> Option<(u64, u32)> {
            let progress = if let Some(reply) = self.reading.as_mut().filter(|r| r.id == id) {
                reply.stop_with_progress()
            } else {
                self.synthesis.as_mut().filter(|r| r.id == id).and_then(|r| r.stop_with_progress())
            };
            self.stop(id);
            progress
        }

        fn stop(&mut self, id: SpeechId) {
            if self.relay.is_live(id) || self.reading.as_ref().is_some_and(|r| r.id == id)
                || self.synthesis.as_ref().is_some_and(|r| r.id == id)
            {
                self.cut();
            }
        }

        fn poll(&mut self) -> Vec<(SpeechId, Spoke)> {
            let mut ended = self.relay.take();
            if let Some(utterance) = self.utterances.last()
                && self.destination.as_ref().is_some_and(destination::Destination::changed)
            {
                self.relay.end(Retained::as_ptr(utterance) as usize, Spoke::Cut);
                ended.extend(self.relay.take());
                self.cut();
            }
            if let Some(reply) = &mut self.reading && let Some(how) = reply.poll() {
                ended.push((reply.id, how));
                self.reading = None;
            }
            if let Some(reply) = &mut self.synthesis && let Some(how) = reply.poll() {
                ended.push((reply.id, how));
                self.synthesis = None;
            }
            if !ended.is_empty() && self.relay.is_quiet() {
                self.utterances.clear();
                self.destination = None;
            }
            ended
        }

        fn began(&mut self) -> Vec<(SpeechId, std::time::Instant)> {
            let mut began = self.relay.started();
            if let Some(reply) = &mut self.reading && let Some(at) = reply.began.take() {
                began.push((reply.id, at));
            }
            if let Some(reply) = &mut self.synthesis && let Some(at) = reply.began.take() {
                began.push((reply.id, at));
            }
            began
        }

        fn busy(&self) -> bool {
            self.synthesis.is_some() || self.reading.is_some() || self.relay.busy()
        }

        fn audible(&self) -> bool {
            self.synthesis.is_some() || self.reading.is_some()
        }
    }

    impl Drop for MacVoice {
        fn drop(&mut self) {
            // Nothing is said, and nobody is told, once the voice is gone.
            self.cut();
            if let Some(parts) = self.parts.get() {
                // SAFETY: the synthesizer is live, and its delegate is taken off before the delegate goes.
                unsafe { parts.synth.setDelegate(None) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(id: &str, language: &str, grade: Grade) -> Voice {
        Voice { id: id.into(), name: id.into(), language: language.into(), grade, skip: false, preferred: false }
    }

    #[test]
    fn sentence_languages_ignore_identifiers_code_and_paths() {
        let text = "Исправь `veryLongThing.run(). foo.bar` в /src/long/very_long_filename.rs. Open the window! Готово.";
        let languages = sentences(text).map(|s| language_of(s, "ru").unwrap()).collect::<Vec<_>>();
        assert_eq!(languages, ["ru", "en", "ru"]);
    }

    #[test]
    fn a_reply_in_english_is_told_from_its_little_words() {
        assert_eq!(language_of("The tests passed and the build is green.", "").as_deref(), Some("en"));
        assert_eq!(language_of("The tests passed and the build is green.", "de-DE").as_deref(), Some("en"), "what the reply says beats what the person speaks");
    }

    #[test]
    fn replies_in_the_other_latin_languages_are_told_too() {
        assert_eq!(language_of("Die Tests sind durchgelaufen und der Build ist grün.", "").as_deref(), Some("de"));
        assert_eq!(language_of("Les tests sont passés et la compilation est terminée.", "").as_deref(), Some("fr"));
        assert_eq!(language_of("Las pruebas pasaron y el compilador está listo para los cambios.", "").as_deref(), Some("es"));
        assert_eq!(language_of("I test sono passati e la build è verde, come previsto.", "").as_deref(), Some("it"));
        assert_eq!(language_of("Os testes não falharam e a compilação foi feita com sucesso.", "").as_deref(), Some("pt"));
    }

    #[test]
    fn a_script_tells_the_language_where_one_language_uses_it() {
        assert_eq!(language_of("Тесты прошли, сборка зелёная.", "").as_deref(), Some("ru"));
        assert_eq!(language_of("Тести пройшли, і збірка зелена. Ґанок і їжак.", "").as_deref(), Some("uk"));
        assert_eq!(language_of("Η δοκιμή πέρασε.", "").as_deref(), Some("el"));
        assert_eq!(language_of("הבדיקות עברו.", "").as_deref(), Some("he"));
        assert_eq!(language_of("テストは成功しました。", "").as_deref(), Some("ja"));
        assert_eq!(language_of("测试通过了。", "").as_deref(), Some("zh"));
        assert_eq!(language_of("테스트가 통과했습니다.", "").as_deref(), Some("ko"));
        assert_eq!(language_of("การทดสอบผ่านแล้ว", "").as_deref(), Some("th"));
    }

    #[test]
    fn the_persons_own_language_settles_what_the_script_leaves_open() {
        assert_eq!(language_of("Тести пройшли.", "uk-UA").as_deref(), Some("uk-UA"));
        assert_eq!(language_of("Тесты прошли.", "uk-UA").as_deref(), Some("uk-UA"), "Cyrillic that shows no letter of its own goes to the person's language of that script");
        assert_eq!(language_of("測試通過了。", "zh-TW").as_deref(), Some("zh-TW"));
        assert_eq!(language_of("Тесты прошли.", "de-DE").as_deref(), Some("ru"), "a language of another script is no tiebreak");
    }

    #[test]
    fn what_the_letters_cannot_tell_goes_to_the_hint_and_then_to_english() {
        assert_eq!(language_of("Fertig.", "de-DE").as_deref(), Some("de-DE"));
        assert_eq!(language_of("Done.", "").as_deref(), Some("en"));
        assert_eq!(language_of("Done.", "ru-RU").as_deref(), Some("en"), "a Latin text is not read in a voice of another script");
        assert_eq!(language_of("  42 + 17 = 59  ", "ru-RU"), None, "numbers and signs show no language");
        assert_eq!(language_of("", ""), None);
    }

    #[test]
    fn a_person_who_dictates_in_british_english_has_it_read_that_way() {
        assert_eq!(language_of("The tests passed and the build is green.", "en-GB").as_deref(), Some("en-GB"));
    }

    fn said(n: u32) -> SpeechId {
        SpeechId::new(super::super::Call(1), n)
    }

    #[test]
    fn an_utterance_that_ends_is_told_once() {
        let relay = Relay::default();
        relay.begin(10, said(1));
        assert!(relay.busy());
        relay.end(10, Spoke::Finished);
        relay.end(10, Spoke::Finished);
        assert_eq!(relay.take(), vec![(said(1), Spoke::Finished)]);
        assert!(relay.take().is_empty());
        assert!(!relay.busy());
    }

    #[test]
    fn what_is_told_of_one_that_was_let_go_of_is_nothing() {
        let relay = Relay::default();
        relay.begin(10, said(1));
        relay.forget();
        relay.end(10, Spoke::Cut);
        assert!(relay.take().is_empty());
        assert!(!relay.busy());
    }

    #[test]
    fn a_late_word_about_the_old_utterance_does_not_end_the_new_one() {
        let relay = Relay::default();
        relay.begin(10, said(1));
        relay.forget();
        relay.begin(20, said(2));
        relay.end(10, Spoke::Cut);
        assert!(relay.is_live(said(2)), "the second is still being said");
        assert!(relay.take().is_empty());
        relay.end(20, Spoke::Finished);
        assert_eq!(relay.take(), vec![(said(2), Spoke::Finished)]);
    }

    #[test]
    fn replacement_revokes_a_completion_that_arrived_before_stop() {
        let relay = Relay::default();
        let id = said(1);
        relay.begin(17, id);
        relay.end(17, Spoke::Finished);
        relay.forget();
        relay.begin(29, id);
        relay.end(17, Spoke::Cut);
        assert!(relay.take().is_empty() && relay.is_live(id));
        relay.end(29, Spoke::Finished);
        assert_eq!(relay.take(), [(id, Spoke::Finished)]);
    }

    #[test]
    fn what_ended_stays_busy_until_it_is_taken_and_comes_oldest_first() {
        let relay = Relay::default();
        relay.begin(10, said(1));
        relay.end(10, Spoke::Finished);
        assert!(relay.busy(), "an ending that nobody has read is still to be read");
        relay.begin(20, said(2));
        relay.end(20, Spoke::Cut);
        assert_eq!(relay.take(), vec![(said(1), Spoke::Finished), (said(2), Spoke::Cut)]);
        assert!(!relay.busy());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_sound_that_began_is_told_once_with_its_own_moment_and_only_for_the_utterance_that_is_live() {
        let relay = Relay::default();
        let at = std::time::Instant::now();
        relay.begin(10, said(1));
        relay.sounding(99, at);
        assert!(relay.started().is_empty(), "an utterance that is not the live one began nothing");
        relay.sounding(10, at);
        assert_eq!(relay.started(), vec![(said(1), at)]);
        assert!(relay.started().is_empty(), "what began is told once");
        relay.sounding(10, at);
        relay.forget();
        assert!(relay.started().is_empty(), "what is let go of is told of no more");
    }

    #[test]
    fn a_script_that_one_language_writes_tells_it() {
        assert_eq!(language_of("\u{b9a}\u{bc8}\u{b95}\u{b95}", "").as_deref(), Some("ta"));
        assert_eq!(language_of("\u{10d2}\u{10d0}\u{10db}\u{10d0}\u{10e0}\u{10ef}\u{10dd}\u{10d1}\u{10d0}", "ru-RU").as_deref(), Some("ka"));
    }

    #[test]
    fn letters_of_a_script_that_is_not_known_here_name_no_language_and_no_voice_is_asked_for() {
        let tibetan = "\u{f56}\u{f7c}\u{f51}\u{f61}\u{f72}\u{f42}";
        assert_eq!(language_of(tibetan, "").as_deref(), Some("und"));
        assert_eq!(choose(tibetan, "", &[voice("us", "en-US", Grade::Compact)]), Err(NoVoice::Language("und".into())));
        assert_eq!(language_of("The tests passed and it is done \u{f56}", "").as_deref(), Some("en"), "a letter or two of another script changes nothing");
    }

    #[test]
    fn the_best_voice_of_the_language_reads_it() {
        let installed = [voice("a", "en-US", Grade::Compact), voice("b", "en-US", Grade::Premium), voice("c", "en-US", Grade::Enhanced), voice("d", "ru-RU", Grade::Premium)];
        assert_eq!(choose("The tests passed and it is done.", "", &installed), Ok(Choice::Voice { id: "b".into() }));
    }

    #[test]
    fn a_voice_of_the_persons_place_is_taken_before_a_better_one_of_another() {
        let installed = [voice("us", "en-US", Grade::Premium), voice("gb", "en-GB", Grade::Compact)];
        assert_eq!(choose("The tests passed and it is done.", "en-GB", &installed), Ok(Choice::Voice { id: "gb".into() }));
        assert_eq!(choose("The tests passed and it is done.", "", &installed), Ok(Choice::Voice { id: "us".into() }));
    }

    #[test]
    fn with_no_place_of_the_persons_own_the_home_place_of_the_language_is_taken() {
        let mut canada = voice("ca", "fr-CA", Grade::Compact);
        canada.preferred = true;
        let mut france = voice("fr", "fr-FR", Grade::Compact);
        france.preferred = true;
        let installed = [canada, france];
        assert_eq!(choose("Les tests sont passés et la compilation est terminée.", "en-US", &installed), Ok(Choice::Voice { id: "fr".into() }));
    }

    #[test]
    fn the_voice_that_the_system_prefers_wins_among_equals() {
        let mut preferred = voice("z-preferred", "en-US", Grade::Compact);
        preferred.preferred = true;
        let installed = [voice("a-first", "en-US", Grade::Compact), preferred];
        assert_eq!(choose("The tests passed and it is done.", "", &installed), Ok(Choice::Voice { id: "z-preferred".into() }));
    }

    #[test]
    fn among_voices_that_are_the_same_the_same_one_is_taken_every_time() {
        let installed = [voice("b", "en-US", Grade::Compact), voice("a", "en-US", Grade::Compact)];
        let again = [voice("a", "en-US", Grade::Compact), voice("b", "en-US", Grade::Compact)];
        assert_eq!(choose("The tests passed and it is done.", "", &installed), choose("The tests passed and it is done.", "", &again));
    }

    #[test]
    fn a_voice_made_for_fun_never_reads_a_reply() {
        let mut robot = voice("robot", "en-US", Grade::Premium);
        robot.skip = true;
        let installed = [robot.clone(), voice("plain", "en-US", Grade::Compact)];
        assert_eq!(choose("The tests passed and it is done.", "", &installed), Ok(Choice::Voice { id: "plain".into() }));
        assert_eq!(choose("The tests passed and it is done.", "", &[robot]), Err(NoVoice::Unavailable));
    }

    #[test]
    fn a_language_with_no_installed_voice_is_said_and_the_reply_is_shown() {
        let installed = [voice("a", "en-US", Grade::Compact)];
        assert_eq!(choose("Тесты прошли, сборка зелёная.", "", &installed), Err(NoVoice::Language("ru".into())));
        assert_eq!(choose("Тесты прошли.", "ru-RU", &installed), Err(NoVoice::Language("ru-RU".into())));
    }

    #[test]
    fn a_mac_with_no_voice_at_all_says_so() {
        assert_eq!(choose("Hello there and welcome.", "", &[]), Err(NoVoice::Unavailable));
    }

    #[test]
    fn a_text_of_numbers_is_left_to_the_system_voice() {
        let installed = [voice("a", "en-US", Grade::Compact)];
        assert_eq!(choose("12 34 56", "", &installed), Ok(Choice::System));
    }

    #[test]
    fn tags_are_compared_by_language_and_place_whatever_the_dash() {
        assert_eq!(split("pt_BR"), ("pt".to_string(), "BR".to_string()));
        assert_eq!(split("en"), ("en".to_string(), String::new()));
        assert_eq!(split("zh-Hans-CN"), ("zh".to_string(), "CN".to_string()));
        let installed = [voice("br", "pt-BR", Grade::Compact), voice("pt", "pt-PT", Grade::Compact)];
        assert_eq!(choose("Os testes não falharam e a compilação foi feita.", "pt_PT", &installed), Ok(Choice::Voice { id: "pt".into() }));
    }

    #[test]
    fn the_voice_a_person_chose_reads_what_is_in_its_language_and_the_mac_reads_the_rest() {
        let installed = [voice("samantha", "en-US", Grade::Compact), voice("daniel", "en-GB", Grade::Enhanced), voice("milena", "ru-RU", Grade::Compact)];
        let chosen = Prefs { voice: "samantha".into(), ..Prefs::default() };
        let english = "The tests passed and it is done.";
        // Of two English voices the Mac would take the better one: the one that was chosen is taken instead.
        assert_eq!(choose(english, "", &installed), Ok(Choice::Voice { id: "daniel".into() }));
        assert_eq!(choose_for(&chosen, english, "", &installed), Ok(Choice::Voice { id: "samantha".into() }));
        // A reply in Russian is not read in an English voice, and Russian is left to the Mac's choice.
        assert_eq!(choose_for(&chosen, "Тесты прошли, сборка зелёная.", "", &installed), Ok(Choice::Voice { id: "milena".into() }));
        // Numbers keep the selected speaker.
        assert_eq!(choose_for(&chosen, "42 17", "", &installed), Ok(Choice::Voice { id: chosen.voice.clone() }));
    }

    #[test]
    fn a_missing_or_excluded_selection_requires_explicit_reselection() {
        let english = "The tests passed and it is done.";
        let mut fun = voice("whisper", "en-US", Grade::Premium);
        fun.skip = true;
        let installed = [voice("samantha", "en-US", Grade::Compact), fun];
        let gone = Prefs { voice: "removed-since".into(), ..Prefs::default() };
        assert!(matches!(choose_for(&gone, english, "", &installed), Err(NoVoice::Failed(_))));
        let for_fun = Prefs { voice: "whisper".into(), ..Prefs::default() };
        assert!(matches!(choose_for(&for_fun, english, "", &installed), Err(NoVoice::Failed(_))));
        assert_eq!(choose_for(&Prefs::default(), english, "", &installed), choose(english, "", &installed), "nothing chosen is the Mac's choice");
    }

    #[test]
    fn a_missing_preview_voice_never_plays_a_substitute() {
        let installed = [voice("other", "en-US", Grade::Compact)];
        let prefs = Prefs { voice: "gone".into(), anywhere: true, ..Prefs::default() };
        assert_eq!(choose_for(&prefs, "Hello", "en", &installed), Err(NoVoice::Unavailable));
    }

    #[test]
    fn a_sample_is_said_in_the_chosen_voice_whatever_its_language() {
        let installed = [voice("samantha", "en-US", Grade::Compact), voice("milena", "ru-RU", Grade::Compact)];
        let heard = Prefs { voice: "milena".into(), anywhere: true, ..Prefs::default() };
        assert_eq!(choose_for(&heard, "This is how replies will sound.", "", &installed), Ok(Choice::Voice { id: "milena".into() }));
        let not_asked = Prefs { voice: "milena".into(), ..Prefs::default() };
        assert_eq!(choose_for(&not_asked, "This is how replies will sound.", "", &installed), Ok(Choice::Voice { id: "samantha".into() }));
    }

    #[test]
    fn the_pace_asks_the_system_for_nothing_where_it_is_its_own_and_for_a_step_either_way_otherwise() {
        assert_eq!(rate_of(Pace::Normal), None, "a person who chose nothing hears what the system gives");
        let (slow, fast) = (rate_of(Pace::Slow).expect("a rate"), rate_of(Pace::Fast).expect("a rate"));
        assert!(0.0 < slow && slow < 0.5 && 0.5 < fast && fast < 1.0, "{slow} {fast}: the system's own pace is a half of its scale");
    }

    #[test]
    fn what_the_person_chose_is_kept_for_the_voices_of_the_process_and_goes_back_to_nothing() {
        let before = preferences();
        set_preferences(Prefs { voice: "x".into(), pace: Pace::Fast, anywhere: false });
        assert_eq!(preferences(), Prefs { voice: "x".into(), pace: Pace::Fast, anywhere: false });
        set_preferences(Prefs::default());
        assert_eq!(preferences(), Prefs::default());
        set_preferences(before);
    }

    #[test]
    fn the_list_of_voices_that_settings_offers_has_none_that_is_made_for_fun_and_is_in_a_stable_order() {
        let listed = listed();
        assert!(listed.iter().all(|voice| !voice.skip));
        let mut again = listed.clone();
        again.sort_by(|a, b| a.language.cmp(&b.language).then(b.grade.cmp(&a.grade)).then_with(|| a.name.cmp(&b.name)));
        assert_eq!(listed, again, "grouped by language, the better voice first");
    }
}
