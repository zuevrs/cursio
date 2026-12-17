//! Corrected words (`[[voice_term]]`): the words that dictation heard and the words a person wants typed in their place, for one project or for
//! all of them. A name the recognizer does not know (`Cursio`) is heard as another one (`курсио`); once the person has set it right by hand,
//! Cursio may keep the pair so that the next phrase is typed right.
//!
//! They live in the settings file, which `config_edit` writes whole through `atomic_file`: the words stay on this computer, go with the rest
//! of the settings and need no store of their own. An entry says
//!
//! - `heard`: the words as the recognizer wrote them. Case, spacing and punctuation do not tell two phrases apart, letters do: a Latin `c`
//!   and a Cyrillic `с` are two letters, and `Cursio` and `курсио` are two phrases.
//! - `text`: what is typed instead, as it is written.
//! - `project`: the folder of the project it is for; left out, every project.
//! - `machine`: the computer that folder is on; left out, this one. The same folder name on two computers is two projects.
//!
//! The reader and the writer hold one rule (`admit`): an entry without words, with a character that cannot be seen, that is too long, that
//! would start a command of a Thread when it is typed, that changes nothing, that names a word that sends a Thread, or that says another thing
//! for the words of an entry that is there already, is not kept. The file is read as forgivingly as the other lists: a bad entry is left out
//! with a line in the log and the others stay.

use super::*;
use crate::{fold, graphemes};

/// How many entries are kept: a list that a person reads through in Settings and that every dictated phrase is held against.
pub const MOST_TERMS: usize = 200;

/// The most words in the phrase that was heard: a name or a short term, never a sentence.
pub const MOST_HEARD_WORDS: usize = 8;

/// The most letters in the phrase that was heard.
pub const MOST_HEARD: usize = 80;

/// The most letters in the words that replace it.
pub const MOST_TEXT: usize = 120;

/// The most bytes in the folder of a project: what the longest path of the systems Cursio runs on allows.
pub const MOST_FOLDER: usize = 1024;

/// The most letters in the name of a computer.
pub const MOST_MACHINE: usize = 80;

/// The marks that a Thread reads at the start of a message as a command (`/`), a shell line (`!`) or a note (`#`): the words that stand in place of
/// what was heard never begin with one, so that no phrase turns into an order by being corrected.
const COMMAND_MARKS: [char; 3] = ['/', '!', '#'];

/// One `[[voice_term]]`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct VoiceTerm {
    /// The words as the recognizer wrote them.
    pub heard: String,
    /// What is typed in their place.
    pub text: String,
    /// The folder of the project it is for; none: every project.
    pub project: Option<String>,
    /// The computer that the folder is on; none: this one. Only an entry of a project has one.
    pub machine: Option<String>,
}

/// One change of the list of corrected words, as a window or an offer asks for it; `config_edit` writes it, held to `admit`.
///
/// Built for tests until the Dictation page of Settings and the offer that follows a correction take it.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TermEdit {
    /// A new entry, as the last of the list. The same words for the same place that are there already are no change; other words for them are a refusal.
    Add(VoiceTerm),
    /// The entry that says `was` (its words and its place, as `admit` tells them apart) says `now`: other words to type, or another place (one project, or all
    /// of them), where it stands, with what is said around it. It is the same refusal as an add, held against the other entries and not against itself.
    Replace { was: VoiceTerm, now: VoiceTerm },
    /// The entry that says this (its words and its place) is taken away; the last one takes the list with it. One that is not there is no change.
    Remove(VoiceTerm),
}

#[cfg(test)]
impl TermEdit {
    /// The change that puts the list back as it was before this one: what was added is taken away, what was taken away is added, what was changed is changed back.
    pub fn undone(&self) -> TermEdit {
        match self {
            TermEdit::Add(term) => TermEdit::Remove(term.clone()),
            TermEdit::Replace { was, now } => TermEdit::Replace { was: now.clone(), now: was.clone() },
            TermEdit::Remove(term) => TermEdit::Add(term.clone()),
        }
    }
}

/// Why an entry is not kept. The window says it in its own words; the log says it through `log_words`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The words heard or the words to type are none, or the words heard hold no letter or digit to find.
    Empty,
    /// A character that is not seen or that cannot be typed as it is written (a line end, a control, a mark that turns a line, a hidden tag).
    Hidden,
    /// More words or letters than an entry holds.
    TooLong,
    /// The words to type begin with a mark that a Thread reads as a command.
    Command,
    /// The words to type are the words heard, as written: the entry would change nothing.
    Same,
    /// The words heard end with a word that sends a Thread: what sends is decided before any words are changed and is not one to change.
    SendWord,
    /// Other words are kept for these words in this place already.
    Conflict,
    /// The list is full.
    Full,
}

impl Refusal {
    /// A line for the log.
    pub fn log_words(self) -> &'static str {
        match self {
            Refusal::Empty => "it has no words to find or no words to type",
            Refusal::Hidden => "it holds a character that cannot be seen or typed as it is",
            Refusal::TooLong => "it is longer than an entry may be",
            Refusal::Command => "the words to type begin with a mark that starts a command",
            Refusal::Same => "the words to type are the words heard",
            Refusal::SendWord => "the words heard end with a word that sends a Thread",
            Refusal::Conflict => "other words are kept for these words in this place",
            Refusal::Full => "the list is full",
        }
    }
}

/// What `admit` says of an entry that may be kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admitted {
    /// A new entry, as it is kept: its words made one line, its blank ends and blank keys gone.
    New(VoiceTerm),
    /// The very same words for the very same place are kept already: nothing is added.
    Held,
}

/// The byte ranges of the words of `text`: each run of letters and digits, where a mark that sits on a letter is a part of it. What lies between
/// the runs (a blank, a hyphen, a comma, an apostrophe, a slash) is no part of a word, so `check-in` and `Check in.` have the same two words.
pub fn spans_of(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut began: Option<usize> = None;
    for (at, cluster) in graphemes::clusters(text) {
        let in_word = cluster.chars().next().is_some_and(char::is_alphanumeric);
        match (in_word, began) {
            (true, None) => began = Some(at),
            (false, Some(from)) => {
                spans.push((from, at));
                began = None;
            }
            _ => {}
        }
    }
    if let Some(from) = began {
        spans.push((from, text.len()));
    }
    spans
}

/// The words of `text` as they are told apart: each of `spans_of` in the one small form of `fold::lower` (so a letter and its mark apart are the
/// letter in one piece, and `Курсио` is `курсио`). No letter is made another: `Cursio` and `Сursio` (whose first letter is Cyrillic) differ.
pub fn words_of(text: &str) -> Vec<String> {
    spans_of(text).into_iter().map(|(from, to)| fold::lower(&text[from..to])).collect()
}

/// Whether two folders are one place. On this computer by the way the system compares paths (`os_fs::same_place`), once `~` is the home folder and a `.` or a
/// `..` is taken out, as the `[projects]` of the file are read (no disk is looked at); on another computer, whose system is not known, by the words of the path as
/// a Unix has them (a slash at the end, or a `.`, is nothing), never by their case.
pub fn same_folder(on_this_computer: bool, a: &str, b: &str) -> bool {
    same_folder_at(crate::procinfo::home().as_deref(), on_this_computer, a, b)
}

/// `same_folder` with the folder that `~` stands for given.
pub(super) fn same_folder_at(home: Option<&std::path::Path>, on_this_computer: bool, a: &str, b: &str) -> bool {
    if on_this_computer {
        let folder = |text: &str| super::project::cleaned(&crate::projects::expand_root(text, home).unwrap_or_else(|| std::path::PathBuf::from(text.trim())));
        crate::os_fs::same_place(&folder(a), &folder(b))
    } else {
        let words = |path: &str| path.split('/').filter(|word| !word.is_empty() && *word != ".").map(str::to_string).collect::<Vec<_>>();
        words(a) == words(b)
    }
}

/// Whether two entries are for one place: both for every project, or both for the folder of one project on one computer. The name of a computer is
/// held as the file holds names (`fold::held`: its words joined by a dash, in the one small form).
pub fn same_place(a: &VoiceTerm, b: &VoiceTerm) -> bool {
    match (&a.project, &b.project) {
        (None, None) => true,
        (Some(one), Some(other)) => {
            let machine = |term: &VoiceTerm| term.machine.as_deref().map(fold::held);
            machine(a) == machine(b) && same_folder(a.machine.is_none(), one, other)
        }
        _ => false,
    }
}

/// Whether two entries are for the same words, in whatever case, spacing and punctuation.
pub fn same_words(a: &VoiceTerm, b: &VoiceTerm) -> bool {
    words_of(&a.heard) == words_of(&b.heard)
}

/// `text` as one line: its blanks of any kind made one space, none at its ends.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `text` holds what nobody sees or what cannot be typed as it is written: a control character that is not a blank, a character that takes no
/// room or turns a line round (but the two joiners that make one letter or one picture of two), or a hidden tag (`graphemes::is_tag`: a sentence that
/// only a model reads).
fn is_hidden(text: &str) -> bool {
    text.chars().any(|ch| (ch.is_control() && !ch.is_whitespace()) || (graphemes::is_unseen(ch) && !graphemes::is_joiner(ch)) || graphemes::is_tag(ch))
}

/// A folder or a computer's name as it is kept: trimmed, none when it is nothing. A line end or a control in it is not a name.
fn named(text: Option<String>) -> Result<Option<String>, Refusal> {
    let Some(text) = text else { return Ok(None) };
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if text.chars().any(|ch| ch.is_control() || graphemes::is_unseen(ch) || graphemes::is_tag(ch)) {
        return Err(Refusal::Hidden);
    }
    Ok(Some(text.to_string()))
}

/// The entry as it is kept, or why it cannot be.
fn normalize(term: VoiceTerm) -> Result<VoiceTerm, Refusal> {
    let heard = one_line(&term.heard);
    let text = one_line(&term.text);
    if heard.is_empty() || text.is_empty() {
        return Err(Refusal::Empty);
    }
    if is_hidden(&heard) || is_hidden(&text) {
        return Err(Refusal::Hidden);
    }
    let project = named(term.project)?;
    // A computer is only the place of a project's folder: without a project it says nothing.
    let machine = if project.is_some() { named(term.machine)? } else { None };
    let too_long = graphemes::clusters(&heard).count() > MOST_HEARD
        || graphemes::clusters(&text).count() > MOST_TEXT
        || project.as_ref().is_some_and(|folder| folder.len() > MOST_FOLDER)
        || machine.as_ref().is_some_and(|name| graphemes::clusters(name).count() > MOST_MACHINE);
    let words = words_of(&heard).len();
    if words == 0 {
        return Err(Refusal::Empty);
    }
    if too_long || words > MOST_HEARD_WORDS {
        return Err(Refusal::TooLong);
    }
    if text.starts_with(COMMAND_MARKS) {
        return Err(Refusal::Command);
    }
    if heard == text {
        return Err(Refusal::Same);
    }
    Ok(VoiceTerm { heard, text, project, machine })
}

/// Whether the phrase ends with one of the words that send a Thread (`voice.send_words`, whole words, in any case): said last, those press Return and
/// are not typed, so a phrase that ends with one could never be heard in a place where it counts, and one that is changed would move what sends. The last
/// words put together are held against the send word put together, as `dictation::without_send_word` holds them (`send it` and `sendit` are one).
fn ends_with_a_send_word(heard: &str, send_words: &[String]) -> bool {
    let heard = words_of(heard);
    send_words.iter().any(|word| {
        let wanted = words_of(word).concat();
        let mut tail = String::new();
        for one in heard.iter().rev() {
            if wanted.is_empty() {
                return false;
            }
            tail.insert_str(0, one);
            if tail == wanted {
                return true;
            }
            if tail.len() > wanted.len() {
                break;
            }
        }
        false
    })
}

/// Whether `term` may be kept next to the entries `held`: it is made one line (`Admitted::New`), or it is there already (`Held`), or it is refused for
/// a reason. What a window adds and what the file is read as are held to this one rule, so that what was saved is read back, and what is written by hand
/// is held to what the window would have kept. To change an entry, hold the new words against the others, not against the one they replace.
pub fn admit(held: &[VoiceTerm], term: VoiceTerm, send_words: &[String]) -> Result<Admitted, Refusal> {
    let term = normalize(term)?;
    if ends_with_a_send_word(&term.heard, send_words) {
        return Err(Refusal::SendWord);
    }
    // The words are held first: they are the cheaper to tell apart, and most entries are not about them.
    if let Some(there) = held.iter().find(|one| same_words(one, &term) && same_place(one, &term)) {
        return if there.text == term.text { Ok(Admitted::Held) } else { Err(Refusal::Conflict) };
    }
    if held.len() >= MOST_TERMS {
        return Err(Refusal::Full);
    }
    Ok(Admitted::New(term))
}

/// Brings what a file said to what is kept: each entry held to `admit` in the order of the file, so that of two entries that disagree the first stays,
/// and one that cannot be kept is told in the log and left out.
pub(super) fn settle(terms: &mut Vec<VoiceTerm>, send_words: &[String]) {
    let mut kept: Vec<VoiceTerm> = Vec::new();
    for term in std::mem::take(terms) {
        match admit(&kept, term, send_words) {
            Ok(Admitted::New(term)) => kept.push(term),
            Ok(Admitted::Held) => {}
            Err(why) => note!("config: a [[voice_term]] is left out: {}", why.log_words()),
        }
    }
    *terms = kept;
}
