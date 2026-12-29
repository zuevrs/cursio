//! What a plugin is told when a person picks one of its lines: the words that were chosen for it, and nothing else.
//!
//! The words are ONE of four things, and the line says which in its manifest (`on`): the words selected in a message (an excerpt), the one message whose menu the line was picked from, the draft in the field,
//! or the words selected in the draft. A plugin is never told what stands around them: not the messages before or after, not the thoughts and calls of a turn, not the files that went with a message, not
//! the Thread, its session, its folder or its agent, and not a word of a draft that was not chosen. What a person selected is the excerpt and no more of the message; an excerpt that spans more than a message
//! is not given. A message's words are cut where they are long and the plugin is told that they were (`cut`); a draft that is too long is not given at all, because the words that a plugin makes for it replace the
//! draft and a draft that was cut would lose what was left out.
//!
//! The argument of the plugin's function is made here (`Material::argument`) and is the only thing that is ever given to it: a table of the words, which kind they are, whose they are (a message's), whether they
//! were cut, and for a draft the marks that stand for its chips (`anchors`). It carries no id of a message, no number and no path.

use super::anchors::{Anchor, Masked};
use crate::plugin_message::Role;
use serde_json::{Value as Json, json};

/// The version of the contract of what is given and what is answered. A plugin that was written for another is not asked.
pub const API: u32 = 1;

/// The most bytes of words that a plugin is given, whatever they are of. A message and an excerpt that are longer are cut at a character, and a draft that is longer is not given.
pub const MAX_TEXT: usize = 24 * 1024;

/// What the words were chosen from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Given {
    /// The words that a person selected in a message of `Role`.
    Excerpt(Role),
    /// The one message of `Role` whose menu the line was picked from.
    Message(Role),
    /// All the words of the draft.
    Draft,
    /// The words selected in the draft.
    DraftSelection,
}

impl Given {
    /// The word that the function is told for `on`.
    pub fn on(self) -> &'static str {
        match self {
            Given::Excerpt(_) | Given::DraftSelection => "selection",
            Given::Message(_) => "message",
            Given::Draft => "draft",
        }
    }
}

/// Why words are not given to a plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// There is nothing chosen, or only blanks.
    Blank,
    /// The draft is longer than a plugin is given (`MAX_TEXT`); the person selects a part.
    TooLong,
}

impl Unfit {
    /// What is said of it to a person.
    pub fn words(self) -> String {
        match self {
            Unfit::Blank => tr!("Nothing is chosen to give to the plugin").to_string(),
            Unfit::TooLong => tr_f!("The draft is too long for a plugin ({} KiB at most): select a part of it", MAX_TEXT / 1024),
        }
    }
}

/// The words that are given to a plugin's line, and what they were taken from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Material {
    given: Given,
    text: String,
    cut: bool,
    anchors: Vec<Anchor>,
}

/// The words of a message or an excerpt, cut at a character where they are over `MAX_TEXT` bytes: the words kept, and whether any were left out.
fn cut_to_fit(words: &str) -> (String, bool) {
    let kept = crate::graphemes::head_bytes(words, MAX_TEXT);
    (kept.to_string(), kept.len() < words.len())
}

impl Material {
    /// The words selected in a message of `role`.
    pub fn excerpt(role: Role, words: &str) -> Result<Material, Unfit> {
        Material::of_message_words(Given::Excerpt(role), words)
    }

    /// The one message of `role`, all of its words. A thought or a call of a turn is never one: the Thread gives only what a person sees as the message.
    pub fn message(role: Role, words: &str) -> Result<Material, Unfit> {
        Material::of_message_words(Given::Message(role), words)
    }

    fn of_message_words(given: Given, words: &str) -> Result<Material, Unfit> {
        if words.trim().is_empty() {
            return Err(Unfit::Blank);
        }
        let (text, cut) = cut_to_fit(words);
        Ok(Material { given, text, cut, anchors: Vec::new() })
    }

    /// The draft, or what is selected in it (`whole` says which), with its chips taken out for their marks (`anchors::mask`).
    pub fn draft(masked: Masked, whole: bool) -> Result<Material, Unfit> {
        if masked.anchors.is_empty() && masked.text.trim().is_empty() {
            return Err(Unfit::Blank);
        }
        if masked.text.len() > MAX_TEXT {
            return Err(Unfit::TooLong);
        }
        Ok(Material { given: if whole { Given::Draft } else { Given::DraftSelection }, text: masked.text, cut: false, anchors: masked.anchors })
    }

    #[cfg(any(test, test_support))]
    pub fn given(&self) -> Given {
        self.given
    }

    /// The words as the plugin is given them.
    #[cfg(any(test, test_support))]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether words of the message were left out because they are too many.
    #[cfg(any(test, test_support))]
    pub fn cut(&self) -> bool {
        self.cut
    }

    /// The chips of a draft that stand in the words as marks.
    #[cfg(any(test, test_support))]
    pub fn anchors(&self) -> &[Anchor] {
        &self.anchors
    }

    /// How much was given, for a line of the preview: `1 204 characters`.
    pub fn size_words(&self) -> String {
        tr_n!(self.text.chars().count(), "{n} character", "{n} characters")
    }

    /// What the preview says was given to the plugin: how much, and of what (the size, a dot, and the words that name it).
    pub fn given_words(&self) -> String {
        let of = match self.given {
            Given::Excerpt(_) => tr!("the selected words of a message"),
            Given::Message(_) => tr!("one message"),
            Given::Draft => tr!("your draft"),
            Given::DraftSelection => tr!("the selected words of your draft"),
        };
        tr_f!("{} \u{b7} {}", self.size_words(), of)
    }

    /// The table that the plugin's function is called with. `line` is the id of the line that was picked (`action` for a line of a message, `transform` for a rewrite of the draft). Nothing else of the Thread is in it.
    pub fn argument(&self, line: &str) -> Json {
        match self.given {
            Given::Excerpt(role) | Given::Message(role) => json!({
                "api": API,
                "action": line,
                "on": self.given.on(),
                "role": role.word(),
                "text": self.text,
                "cut": self.cut,
            }),
            Given::Draft | Given::DraftSelection => json!({
                "api": API,
                "transform": line,
                "on": self.given.on(),
                "text": self.text,
                "cut": false,
                "anchors": self.anchors.iter().map(|anchor| json!({ "mark": anchor.mark.to_string(), "kind": anchor.kind(), "label": anchor.chip.label })).collect::<Vec<_>>(),
            }),
        }
    }
}
