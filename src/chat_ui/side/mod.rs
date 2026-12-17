//! A SIDE: a question asked BESIDE a Thread, in a copy of its session that only reads (`build48_side_thread`, research14 idea t02; speculative and
//! removable, it lands after the alpha's tag). The agent that answers has the Thread's context, because the side is a fork of the Thread's session
//! (`session/fork`, the same way `Fork` and `Continue in a copy` begin one); nothing it says or does is added to the Thread, and the Thread's
//! engine, log, field and checkpoints are never touched. Closing the card ends the side's program and nothing of it is left anywhere in the Thread; while
//! an answer is on its way, closing only puts the card out of sight, the answer finishes, and `Ask on the side` brings the card back.
//!
//! An agent that answers a side question itself, over the program that holds the Thread (omp's `btw`: `SideWay::answers_itself`, `offer::Way::Own`), has no fork: the
//! doors ask it, and its side is the panel in `btw_panel`, with the same hand (`grips`) and place (`layout`). It sees the reply that is being written, keeps its own
//! topics, and starts no program and copies no file. What follows is about the fork.
//!
//! What keeps a side to reading is not one thing, so that no one thing has to be right:
//! - the CARD of the agent names the one mode in which it changes nothing (`vendors::side`), and an agent with none has no side at all;
//! - the ENGINE (`cursio acp --side ID=VALUE`) asks for that mode first and says nothing to the agent before the agent has taken it, and ends the
//!   side with the reason when it does not (`acp::engine`, `hold_for_side`);
//! - the LINE that starts the side has every power word of the agent's card taken out and `--approve ask --tools none` put in (`line`);
//! - the WINDOW refuses every question the agent asks of the person (`phase::refusal`), which is what holds an agent whose read-only mode still asks.
//!
//! Here: `offer` (whether a Thread may have a side now, and what starts it), `line` (that start line), `phase` (the states a side goes through, as
//! data), `layout` (where the card stands over its pane, as data), `slot` (what a Thread holds of its side and the doors into it), `card` (the card
//! itself), `grips` (the person's hand on it: the head carries the card, the edges size it), `body` (its rows), `add_to_thread` (the button under a finished
//! answer that quotes it into the Thread's field), `earlier` (the newest five questions that were asked and answered, which the Thread keeps for the card that
//! is asked for again) and `words` (what a failed side says: one plain sentence, the agent's own text behind `Details`).

use super::*;

// The button under a finished answer of the side that quotes it into the Thread's field.
mod add_to_thread;
mod body;
mod card;
// The words picked in an answer, offered to the Thread's draft with the question they answer: the bar over a selection, in the card of a side and in the panel of omp's own.
pub(in crate::chat_ui) mod conclusion;
// What Control and C does in the card: the copy of what is selected on a PC, the stop of the answer where nothing is (b4310).
mod copy_key;
// The questions of omp's panel that wait for the answer that is on its way (b4311).
mod held;
// What a Thread remembers of its side's earlier questions, listed in the card that is asked for again (b2432).
mod earlier;
// The Thread's replies that were completed after the side was opened, and the ones that the person picks to go with the next question.
mod fresh;
mod fresh_block;
// The person's hand on the card: its head carries it, its left and bottom edges and the corner size it (`build279_side_card_moves_and_resizes`). The panel of omp's own
// side question (`btw_panel`) has the same hand.
mod grips;
// The card's place over its pane is pure arithmetic, which the tests of the Thread read (`chat_ui/tests/side.rs`).
pub(in crate::chat_ui) mod layout;
mod line;
// The one dim line under a question that says what the side does now (`build245_side_ask_states`), and what the card's field and button say.
mod live;
mod offer;
mod phase;
mod says;
mod slot;
// What a failed side says to a person (`fix174`, t5): a sentence for each failure that is known, the agent's own words one press away.
mod words;
// How tall a card with rows is: its rows' own height up to the room (`fix113` p6), measured by the paint and worked out as data.
pub(in crate::chat_ui) mod fit;

pub(crate) use line::fresh_line;
pub(crate) use offer::{Plan, Thread, Way, Why, folder_missing_words, offer_way};
#[cfg(test)]
pub(crate) use offer::offer;
pub(crate) use phase::{Phase, STARTS_WITHIN, Seen, refusal, step};
#[cfg(test)]
pub(crate) use phase::sentence;
pub(crate) use slot::{Made, Maker, PANE_NAME, SideMemory, Start};
use card::{Again, Closed, Hidden, SideCard};
pub(in crate::chat_ui) use grips::{Hand, Handed, Kept};
pub(in crate::chat_ui) use held::{Arrival, Held, STILL_ANSWERING};
pub(in crate::chat_ui) use slot::Slot;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod names_tests;
// The reason that the key's refusal gives: the card is asked before the fork (b2427).
#[cfg(test)]
mod refusal_tests;
#[cfg(test)]
mod running_tests;
#[cfg(test)]
mod words_tests;
#[cfg(test)]
mod flags_tests;
#[cfg(test)]
mod says_tests;
#[cfg(test)]
mod copy_key_tests;
#[cfg(test)]
mod held_tests;
#[cfg(test)]
mod grips_tests;
// Where the card comes beside the Thread's column in a wide pane, and over its end in a pane without a gutter (b4541).
#[cfg(test)]
mod beside_tests;
// How a side is answered: by a fork, or by the agent itself over its own protocol (b2428).
#[cfg(test)]
mod way_tests;
// An agent that cannot fork its session is asked in a session of its own where its card says so: its line forks nothing, and it needs no session of the Thread's.
#[cfg(test)]
mod seeded_tests;
// The side of a Thread of Cursor Agent that was started above reading: its line keeps none of the words that raise it.
#[cfg(test)]
mod seeded_cursor_tests;
// What the guide says of the side card is what the card does: its button, its chip and its Escape, by the words they wear.
#[cfg(test)]
mod guide_tests;
// Which exchanges of a side's log are kept for the card that is asked for again, and how many (b2432).
#[cfg(test)]
mod earlier_tests;
