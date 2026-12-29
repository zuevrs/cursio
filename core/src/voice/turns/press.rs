//! The one spoken order that the screen's host carries out and the model is never asked about: press a button of the window that the Thread was lent, by its exact name.
//!
//! The words are `Press button <name>` or `Нажми кнопку <name>` with optional conversational leads from the vocabulary: one sentence, short, whose only mark is the one at its end, with no word in the name that joins another order to it,
//! hedges it or counts it, and no negation after the first word of the name. Anything else, a polite lead-in, a second order, a doubt, a question, is no such order and is the Thread's, with its whole
//! conversation, as before. What the order is told by is data (`press_orders.toml`) and never the language of the window.
//!
//! Whether the order is carried out is not decided here: the conversation asks it of the host only for a hands-free talk that was held under one yes of the window from its first sound to its last
//! words (`machine::pressing`), and the host presses nothing under another (`Press::mark`).

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// The most characters of a whole order: a longer phrase is a request, as a short local command is bounded wherever one is carried out without a model.
const MOST_CHARS: usize = 80;
/// The most words in the name of a button that is pressed by voice: a longer name is a sentence.
const MOST_TITLE_WORDS: usize = 5;

/// An order that goes to the host in place of the Thread, with what the host holds it to.
#[derive(Clone, Debug)]
pub struct Press {
    /// The exact name of the button, as the person said it after the words that ask for it.
    pub title: String,
    /// The mark of the yes that the window was lent under, from the first sound of the talk to the look that says it now (`Facts::lent_under`): the host presses nothing under another.
    pub mark: String,
    /// Set by the conversation when the press is given up (a stop, a pause, another Thread, another yes, the end): the host leaves it undone where it can, and what it came to is then told by nobody.
    pub cancelled: Arc<AtomicBool>,
}

// Two orders are the same order only when they share the flag that gives it up.
impl PartialEq for Press {
    fn eq(&self, other: &Press) -> bool {
        self.title == other.title && self.mark == other.mark && Arc::ptr_eq(&self.cancelled, &other.cancelled)
    }
}

impl Eq for Press {}

/// Speech recognition vocabulary is independent of the language of the window. If it cannot be read, nothing is an order of this kind.
#[derive(serde::Deserialize)]
struct Vocabulary {
    begins: Vec<String>,
    joins: HashSet<String>,
    negations: HashSet<String>,
}

static ORDERS: std::sync::LazyLock<Option<Vocabulary>> = std::sync::LazyLock::new(|| toml::from_str(include_str!("../../../../src/voice/turns/press_orders.toml")).ok());

/// A word as it is looked up: lower case, and `ё` as `е`, as a recognizer writes either.
fn plain(word: &str) -> String {
    word.to_lowercase().replace('ё', "е")
}

/// The name of the button that `text` is exactly one order to press, and none for anything else. The name keeps the letters as they were said.
pub fn exact_order(text: &str) -> Option<String> {
    let vocab = ORDERS.as_ref()?;
    let text = text.trim();
    let body = text.strip_suffix(['.', '!']).unwrap_or(text).trim_end();
    if body.is_empty() || body.chars().count() > MOST_CHARS {
        return None;
    }
    let words: Vec<&str> = body.split_whitespace().collect();
    let lead = vocab
        .begins
        .iter()
        .map(|begin| begin.split_whitespace().collect::<Vec<&str>>())
        .find(|lead| words.len() > lead.len() && lead.iter().zip(&words).all(|(want, got)| plain(want) == plain(got)))?;
    checked_title(&words[lead.len()..], vocab)
}

pub fn lookup_order(label: &str) -> Option<String> {
    let vocab = ORDERS.as_ref()?;
    let words: Vec<_> = label.split_whitespace().collect();
    if words.is_empty() || label.chars().count() > MOST_CHARS || vocab.negations.contains(&plain(words[0])) {
        return None;
    }
    checked_title(&words, vocab)
}

fn checked_title(title: &[&str], vocab: &Vocabulary) -> Option<String> {
    // One name of letters and digits: any other mark inside it (a comma, a colon, a question, three dots) says that more is to come or that the sentence is no order.
    let plain_name = |word: &&str| word.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '\'' | '\u{2019}' | '+' | '_'));
    if title.len() > MOST_TITLE_WORDS || !title.iter().all(plain_name) {
        return None;
    }
    let looked_up: Vec<String> = title.iter().map(|word| plain(word)).collect();
    if looked_up.iter().any(|word| vocab.joins.contains(word)) || looked_up.iter().skip(1).any(|word| vocab.negations.contains(word)) {
        return None;
    }
    Some(title.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One order to press a button, in either language, with or without the mark at its end, gives the name as it was said.
    #[test]
    fn one_order_to_press_a_button_gives_its_name_in_english_and_in_russian() {
        for (text, name) in [
            ("Press button Save", "Save"),
            ("press button save.", "save"),
            ("Press button Save As!", "Save As"),
            ("PRESS BUTTON Sign in", "Sign in"),
            ("Press button Don't Save", "Don't Save"),
            ("Нажми кнопку Сохранить", "Сохранить"),
            ("нажми кнопку Всё готово", "Всё готово"),
            ("Нажми  кнопку   Не сохранять.", "Не сохранять"),
            ("  Нажми кнопку Отмена  ", "Отмена"),
            ("Нажми кнопку Ёлка", "Ёлка"),
        ] {
            assert_eq!(exact_order(text).as_deref(), Some(name), "{text:?}");
        }
    }

    /// What is negated, joined to another order, hedged, polite, a question or longer than one short order is no such order: it is the Thread's.
    #[test]
    fn a_negated_compound_uncertain_or_other_phrase_is_no_order_to_press() {
        for text in [
            "А теперь не нажимай кнопку Сохранить",
            "А теперь нажми кнопку",
            "А теперь нажми кнопку Далее и закрой окно",
            "Now press the button Next?",
            "And now press the button Save or Cancel",
            "Do not press button Save",
            "Don't press button Save",
            "Не нажимай кнопку Сохранить",
            "Please press button Save",
            "Пожалуйста нажми кнопку Сохранить",
            "Press button Save and close the window",
            "Press button Save and then Close",
            "Press button Save, then close",
            "Нажми кнопку Сохранить и закрой окно",
            "Нажми кнопку Сохранить потом закрой",
            "Press button Save or Cancel",
            "Press button Save not Cancel",
            "Нажми кнопку Сохранить не отмену",
            "Press button Save maybe",
            "Press button Save please",
            "Press button Save twice",
            "Press button Save again",
            "Press button Save once more",
            "Нажми кнопку Сохранить ещё раз",
            "Нажми кнопку Сохранить сейчас",
            "Press button Save?",
            "Press button Save...",
            "Press button Save. Then close it.",
            "Press button",
            "Нажми кнопку",
            "Press the Save button",
            "Click button Save",
            "Press a button Save",
            "Нажми на кнопку Сохранить",
            "Open the settings",
            "Press button one two three four five six",
            "",
            "   ",
        ] {
            assert_eq!(exact_order(text), None, "{text:?}");
        }
        let long = format!("Press button {}", "x".repeat(MOST_CHARS));
        assert_eq!(exact_order(&long), None, "a long phrase is a request");
    }

    /// The vocabulary that tells the order is read: a build whose file cannot be read would have no order at all, and this says so.
    #[test]
    fn the_vocabulary_of_the_order_is_read() {
        let vocab = ORDERS.as_ref().expect("the vocabulary of the order is a file that parses");
        assert!(vocab.begins.len() >= 2 && !vocab.joins.is_empty() && !vocab.negations.is_empty());
    }

    /// Two orders are the same order only when they give up together.
    #[test]
    fn two_orders_are_one_only_when_they_share_the_flag_that_gives_them_up() {
        let flag = Arc::new(AtomicBool::new(false));
        let one = Press { title: "Save".into(), mark: "mark".into(), cancelled: flag.clone() };
        assert_eq!(one, Press { title: "Save".into(), mark: "mark".into(), cancelled: flag });
        assert_ne!(one, Press { title: "Save".into(), mark: "mark".into(), cancelled: Arc::new(AtomicBool::new(false)) });
    }
}
