//! What a helper that waits can be answered with, in its row of the Thread's list of helpers (`subagent_list`). The row of a helper whose question waits for the person
//! stands first in the list and says `Needs you`; without this file the person had to find the card of the question in the Thread to answer it. Here the row says the
//! question on its second line and carries the answers: `Deny` and `Allow once` for an approval, and one chip for each choice of a question that a single press answers
//! (`Spec::answers_by_pick`). Whatever asks for more than a press (several picks, words to write, a set of questions, a plan to read) is answered in the Thread's own card, as
//! it was, and the row only says the question.
//!
//! A press does what the same button of the Thread's own card does (`ChatView::ask_act`), so the answer is said in the Thread as one given there is. Only the question that
//! the Thread asks now can be answered: where two helpers ask at once the second row has its words and no buttons until the first is answered, as the card has one question at a
//! time. The model is data in and data out (`read`), so that a test makes a card up and reads what the row would carry.

use super::ask_card::{Act, Spec};
use super::subagent_card as card;
use super::subagent_list::{Entry, Of};
use super::*;

/// How many chips of one question the row carries: a question with more choices is answered in the card that the Thread draws for it.
const MOST_CHIPS: usize = 4;

/// The most that the question is told in the row, and the most of a chip's words.
const QUESTION_MOST: usize = 140;
const CHIP_MOST: usize = 32;

/// One press of the row: what it says, what the card is told when it is pressed, and whether it is the one the card leads with (the yes, or the choice that the agent recommends).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Answer {
    pub(super) label: String,
    pub(super) act: Act,
    pub(super) lead: bool,
}

/// What the row of a waiting helper says and carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HelperAsk {
    /// The question, as the first line of what the card asks, cut at a whole letter.
    pub(super) question: String,
    /// What can be pressed; empty where the card has to be answered in the Thread.
    pub(super) answers: Vec<Answer>,
}

/// The row's reading of what a card asks. An approval has `Deny`, where the agent offers a refusal, and `Allow once`; `Always allow` is left to the card, since a press for good
/// is one that is read before it is given, and so is a plan to accept or a sign-in, which have buttons of their own that are not an approval of a call. A question that is asked
/// alone and has choices to pick one of has a chip for each, up to `MOST_CHIPS`.
pub(super) fn read(ask: &Ask, spec: &Spec) -> HelperAsk {
    let line = spec.question.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    let question = crate::graphemes::head(line, QUESTION_MOST).to_string();
    let answers = if ask.what == AskKind::Permission && spec.permits() {
        spec.permit_acts()
            .into_iter()
            .filter_map(|act| match act {
                Act::Reject => Some(Answer { label: tr!("Deny").to_string(), act, lead: false }),
                Act::Allow => Some(Answer { label: tr!("Allow once").to_string(), act, lead: true }),
                _ => None,
            })
            .collect()
    } else if spec.answers_by_pick() {
        spec.rows
            .iter()
            .enumerate()
            .take(MOST_CHIPS)
            .map(|(at, row)| Answer { label: crate::graphemes::head(row.label.trim(), CHIP_MOST).to_string(), act: Act::Row(at), lead: row.best })
            .collect()
    } else {
        Vec::new()
    };
    HelperAsk { question, answers }
}

impl ChatView {
    /// The question that waits under this helper's row, with what answers it, where the question that the Thread asks now is the helper's own (its card, or a call under it).
    /// None for a row that does not wait, for a helper that only the roster tells of (it has no card to hold a question) and for a question that is another helper's. While an
    /// answer is on its way there is nothing to press and the words stay.
    pub(super) fn helper_ask(&self, entry: &Entry, cx: &App) -> Option<HelperAsk> {
        if !entry.waits() || entry.of != Of::Helper {
            return None;
        }
        let (ask, ix) = self.ask_now(cx)?;
        let log = self.terminal.read(cx).chat()?;
        let at = log.items.iter().position(|item| matches!(item, Item::Tool(tool) if tool.id == entry.key))?;
        if !card::is_under(&log.items, &self.tree, at, ask.call()?) {
            return None;
        }
        let mut told = read(&ask, &self.ask_spec(&ask, ix, cx));
        if self.ask.draft.sent {
            told.answers.clear();
        }
        Some(told)
    }
}
