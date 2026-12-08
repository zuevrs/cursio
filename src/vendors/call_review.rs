//! An agent's review of one of its own calls, said as a call of its own, and what the Thread draws of it (`VendorAcpQuirks::review_of`).
//!
//! Codex's adapter in its default mode (`Auto review`, the mode `agent`; SEEN on 2.13.0, 2026-12-08) has a judge of its own look at each command before it runs, and says that as a
//! second call beside the command's: `guardian_assessment:ID`, of the kind `think`, titled `Guardian Review`. It begins in progress, with the command it looks at in its `rawInput`, and some
//! seconds later (6 of them, in the real run) it is completed, with the verdict in `rawOutput.review.status`. Nearly every one says `approved`, and an approved one says nothing that the
//! command's own row does not: drawn, it is a row of a thought under EVERY command, which the line of the turn's activity counts as that many thoughts. So the Thread draws no row of a
//! review that approved, and none while the verdict is awaited (the row of the command stands alone for the seconds it takes); every other review is drawn as any call is, with the agent's own
//! words, because a review that did not approve is what the person wants to see.

use serde_json::Value;

/// What a card is told of one call to say whether it is a review: the id of the call and its status as the agent last said them, and what the call was given and gave back (`rawInput`,
/// `rawOutput`) as the engine keeps them.
#[derive(Clone, Copy, Debug)]
pub struct CallReview<'a> {
    /// The `toolCallId`, as the agent said it.
    pub id: &'a str,
    /// The status of the call as it stands (`in_progress`, `completed`, `failed`); empty where the agent said none.
    pub status: &'a str,
    /// What the call was given.
    pub input: Option<&'a Value>,
    /// What the call gave back.
    pub output: Option<&'a Value>,
}

/// What a call is, for a card that knows its agent's reviews (`VendorAcpQuirks::review_of`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Review {
    /// No review of the agent's own making: a call as any other.
    NotOne,
    /// A review that has no verdict yet: no row for now. The row of the review that does not approve is drawn when its verdict comes.
    Awaiting,
    /// A review that approved: no row.
    Approved,
    /// A review of any other verdict, whatever the word, and one that broke: a row as any call has, in the agent's own words.
    NotApproved,
}

impl Review {
    /// Whether the call has no row for now: it is awaited, or it approved.
    pub fn is_quiet(self) -> bool {
        matches!(self, Review::Awaiting | Review::Approved)
    }
}

/// A word of a verdict or of a status as the comparisons below read it: in lower case with no `_`, `-` or space in it, so that `inProgress`, `in_progress` and `In progress` are one word.
pub fn plain_word(word: &str) -> String {
    word.chars().filter(|ch| !matches!(ch, '_' | '-') && !ch.is_whitespace()).flat_map(char::to_lowercase).collect()
}

/// The word under `review.status` in what a call was given or gave back: where Codex's adapter says how its review stands.
pub fn review_status(raw: Option<&Value>) -> Option<String> {
    raw?.get("review")?.get("status")?.as_str().map(plain_word)
}
