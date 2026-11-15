//! How an agent's own permission ask says No (`VendorSpec::refusal`): the one answer that a plugin may give at a helper's ask (`agents.answer`
//! with `deny`). What a helper asks to be allowed is the user's to allow, and a plugin can be written by an agent in one turn, so a plugin may
//! refuse for the user and may never allow.
//!
//! A plugin cannot say No by typing a number, because what a number means is the agent's: Claude Code 2.1.289 draws four offers and its third is
//! `Yes, and switch to auto mode`, where an older Claude Code and Codex draw three with the No last, so `3` is a Yes at one and a No at the other.
//! The card says what is true of the agent and the helper's screen says where: the card gives the first word of the offer that is the agent's No,
//! the server reads the offers on the helper's screen, takes the one offer that begins with that word and that the answer guard reads as a refusal
//! too (`waiting::offer_refuses`), and presses the keys that `cursio answer` presses for it (`Server::plugin_deny`). Where the card says nothing
//! (`NO_REFUSAL`), where the screen shows no such offer, or where it shows two, nothing is pressed and the plugin is told so in words: a guess at
//! a No for an agent whose menu was never seen could press a Yes.

use super::{by_binary, by_key};
use crate::waiting::offer_refuses;

/// The words that begin an agent's own refusing offer, as its card has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The first word of the offer (`No`, `Deny`, `Reject`), as the agent's screen draws it; the case does not matter.
    words: &'static [&'static str],
}

/// What a card says where nothing is known of how the agent says No: a plugin's No is then refused whole, in words, and nothing is pressed.
pub const NO_REFUSAL: Refusal = Refusal { words: &[] };

impl Refusal {
    pub const fn of(words: &'static [&'static str]) -> Refusal {
        Refusal { words }
    }

    pub const fn words(self) -> &'static [&'static str] {
        self.words
    }

    /// Whether the card knows a word for it.
    pub const fn is_known(self) -> bool {
        !self.words.is_empty()
    }

    /// The place, among `offers`, of the ONE offer that is this agent's No: it begins with one of the card's words (as a whole word: `No` does
    /// not begin `Normal`) and the answer guard reads it as a refusal too, so that a word of a card that is a Yes in disguise is never chosen.
    /// None where the card says nothing, where no offer is, and where two are: a list that has two Nos (`No` and `No, and don't ask again`)
    /// does not say which one a plugin means, and the user is the one to say.
    pub fn pick<S: AsRef<str>>(self, offers: &[S]) -> Option<usize> {
        let mut found = None;
        for (at, offer) in offers.iter().enumerate() {
            let offer = offer.as_ref();
            if self.words.iter().any(|word| begins_with_word(offer, word)) && offer_refuses(offer) {
                if found.is_some() {
                    return None;
                }
                found = Some(at);
            }
        }
        found
    }
}

/// Whether `offer` begins with `word` as a whole word, in either case: `No`, `NO (n)` and `No, and tell Claude what to do differently` begin with
/// `no`; `Normal` and `Nothing` do not, nor does a word that is not at the start.
fn begins_with_word(offer: &str, word: &str) -> bool {
    let offer = offer.trim_start();
    let Some(head) = offer.get(..word.len()) else { return false };
    head.eq_ignore_ascii_case(word) && !offer[word.len()..].chars().next().is_some_and(|ch| ch.is_alphanumeric() || matches!(ch, '\'' | '\u{2019}'))
}

/// How the agent that runs in the Terminal pane whose foreground program is `process`, and whose hooks said it is `agent`, says No. The program
/// is looked up first, as it is what is in front of the terminal now; the agent's own word is for a program that is not its name (`node`, `bun`, a
/// script). A program that has no card says nothing, as does a card that has no word.
pub fn of(process: Option<&str>, agent: Option<&str>) -> Refusal {
    process
        .and_then(|program| program.split_whitespace().next())
        .and_then(by_binary)
        .or_else(|| agent.and_then(by_key))
        .map_or(NO_REFUSAL, |vendor| vendor.spec().refusal())
}
