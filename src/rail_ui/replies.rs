//! The replies that people have begun in the cards of the rail and not sent (`rail::draft`), kept for the whole program. A card's window is made when a card opens and let go of
//! when it shuts, and the field in it is the window's, so what was typed is not kept there: a card that is shut for a moment, handed over to another agent's, or drawn again for an
//! answer that was refreshed takes nothing with it. One store, on the thread of the windows, as the rail's slot controls are.

use crate::menu::Kind as MenuKind;
use crate::rail::draft::{Drafts, Reply, Target, Turn};
use crate::rail::{self, Agent, Card};
use std::cell::RefCell;

thread_local! {
    static STORE: RefCell<Drafts> = RefCell::new(Drafts::default());
}

/// Runs `ask` over the replies. It is never asked from inside itself.
pub(crate) fn with<R>(ask: impl FnOnce(&mut Drafts) -> R) -> R {
    STORE.with(|store| ask(&mut *store.borrow_mut()))
}

/// Who a reply that is written in the card of `agent` is for: its computer, its pane and, once it has told one, its Thread. The name it goes by is none of it, so two agents called
/// alike are two (`Target::of`). None for a card that has no field to write in.
pub(crate) fn target_of(agent: &Agent) -> Option<Target> {
    Target::of(agent, rail::thread_of(&agent.key).as_deref())
}

/// Whether the field of this card is for a person's own answer to a question (omp's `Other (type your own)`, and the choices of a Thread that takes words
/// as well), and not for a reply.
pub(crate) fn is_own_answer(card: &Card) -> bool {
    card.menu.as_ref().is_some_and(|menu| matches!(menu.kind, MenuKind::Text | MenuKind::OfferedOrWords))
}

/// Whose reply the field of `card` holds: the agent's, or nobody's while the field is for an own answer, or there is no field (an answer is held, or an approval waits). An own answer is
/// never kept as a reply, and a reply is never shown as the answer to a question.
pub(crate) fn field_target(card: &Card) -> Option<Target> {
    if is_own_answer(card) || !super::card_can_reply(card) { None } else { target_of(&card.agent) }
}

/// The card turns from the reply it showed (`from`: whose, and what the field held) to whatever it shows now (`to`): what the field is to hold after it.
pub(crate) fn turn(from: Option<(&Target, Reply)>, to: Option<&Target>) -> Turn {
    with(|drafts| drafts.turn(from, to))
}

/// What the field of the card of `target` holds now.
pub(crate) fn keep(target: &Target, reply: Reply) {
    with(|drafts| drafts.keep(target, reply));
}

/// Words that were sent from the card of `agent` and did not get there are its reply again: kept for it, with what was written since after them, so that its field has them whenever its
/// card shows one. A card that goes on to another agent's, or says in place of its field what became of the send, is no place to put them back into.
pub(crate) fn give_back(agent: &Agent, text: &str) {
    let Some(target) = target_of(agent) else {
        return;
    };
    let words = match with(|drafts| drafts.recall(&target)) {
        Some(kept) if !kept.text().trim().is_empty() => format!("{text} {}", kept.text().trim()),
        _ => text.to_string(),
    };
    keep(&target, Reply::new(words, text.len()));
}

/// The agents on the rail now, as the roster tells it. What was kept for an agent that is not among them waits, up to a few, for it to come back.
pub(crate) fn sweep(agents: &[Agent]) {
    let live: Vec<Target> = agents.iter().filter_map(target_of).collect();
    with(|drafts| drafts.sweep(&live));
}

/// The reply that is kept for the card of `agent`, if one was begun: what a test asks for.
#[cfg(test)]
pub(crate) fn kept_for(agent: &Agent) -> Option<Reply> {
    let target = target_of(agent)?;
    with(|drafts| drafts.recall(&target))
}

/// Forgets everything, for a test that goes on to another window over the same thread.
#[cfg(test)]
pub(crate) fn forget_all() {
    STORE.with(|store| *store.borrow_mut() = Drafts::default());
}
