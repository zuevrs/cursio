//! What the window remembers of the agents that were asked to sign in (his A1273, 2026-12-06: a plain new Thread opened Gemini again and again while Gemini could not sign in. The
//! panes were the whole memory, so a tab that was closed, a pane that was turned into the agent's own screen and a card that a way was chosen on all gave the agent back to the choice).
//!
//! The memory is the window's and not a pane's. An agent goes into it when a Thread of it shows the card that says it is not signed in, and it stays through a way that was chosen on
//! the card (a way chosen is no proof of a sign-in: Gemini's own screen can say that Google refuses the account after the browser said the sign-in succeeded), through a pane that is
//! turned into the agent's own screen and through a tab that is closed. An agent whose own screen was seen to refuse the account (`sign_in_refused`) goes into it too, from the moment the
//! person is back from that screen, whether or not a card is shown yet. It comes out when the agent replies in a Thread after that (`chat::sign_in_signs`), or when a
//! check that was made after the card finds the agent ready (`catalogue::found_ready_since`). `Workspace::signed_out_here` hands the names to `agent_switch::as_asked`, which every
//! choice of a new Thread's agent asks (a new tab, the page's agent, the split of a Thread whose own agent asks), so those cannot part. The person's own pick of the agent, an agent that
//! the settings name and an agent that is all there is are not touched by it: they still start the agent and show its card.

use super::agent_switch::same_agent;
use super::*;
use crate::catalogue;
use crate::chat;
use crate::sessions::Product;

/// What one Thread's log says of the sign-in of its agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Sight {
    /// The agent, as its Thread names it (`ChatLog::who`).
    pub(super) who: String,
    // Only the launch's own report can scope a reply. The project may
    // have rotated since this Thread started.
    account: Option<String>,
    /// How many things the agent has said or done in the Thread: more than at the last look is the agent speaking.
    pub(super) signs: usize,
    /// The newest sign of the agent in the Thread is the card that says it is not signed in, whether a way was chosen on it or not, or the sign-in goes on at the agent's own screen.
    pub(super) asking: bool,
}

/// What a Thread's log says of its agent's sign-in; none where the Thread has not heard its agent's name yet.
pub(super) fn sight_of(log: &chat::ChatLog) -> Option<Sight> {
    let who = log.who.trim();
    if who.is_empty() {
        return None;
    }
    // Asked of the rows once for as long as they stand as they are: a Thread that went to its file answers without being read back (`Rows::memo`, `chat::sign_in_signs`).
    let (signs, card_is_last) = log.items.memo(chat::filed_rows::SIGN_IN, chat::sign_in_signs::of_rows);
    let account = log.account_told().filter(|name| !name.is_empty());
    let asking = card_is_last || log.login;
    // A replay of the preceding session or a truncated profile name is
    // not evidence of recovery. Keep a live refusal visible.
    let known = !log.awaiting_declaration && account.is_none_or(crate::vendors::session_actions::Said::full_account_name);
    if !known && !asking {
        return None;
    }
    let account = account.filter(|_| known).map(str::to_owned);
    Some(Sight { who: who.to_string(), account, signs, asking })
}

/// What a pane's Thread says of its agent's sign-in, with what the agent's own screen said: where the screen refused the account (`sign_in_refused`) and the Thread is not up, the agent is asking
/// still, even before the card is shown again or after a Reset took it. A Thread that is up (`ready`) is not asking whatever a screen of another pane said.
pub(super) fn sight_in(terminal: &crate::terminal::Terminal) -> Option<Sight> {
    let log = terminal.chat()?;
    let sight = sight_of(log)?;
    let refused = !log.ready && terminal.agent_card().is_some_and(|card| crate::sign_in_refused::is_refused(card.id));
    Some(Sight { asking: sight.asking || refused, ..sight })
}

/// Whether two names that Threads tell are the same agent: in any case, by the slug of the name, or as the same program (`Claude` and `Claude Code`).
fn same_name(one: &str, other: &str) -> bool {
    let (one, other) = (one.trim(), other.trim());
    one.eq_ignore_ascii_case(other)
        || crate::catalogue::slug(one) == crate::catalogue::slug(other)
        || matches!((Product::named(one), Product::named(other)), (Some(first), Some(second)) if first == second)
}

/// An agent that asked, by the name its Thread told, and the last time a Thread of it was seen asking.
#[derive(Clone, Debug)]
struct Asked {
    who: String,
    account: Option<String>,
    at: Instant,
}

/// What a pane's Thread had said and done when it was last looked at.
#[derive(Clone, Debug)]
struct Seen {
    who: String,
    account: Option<String>,
    signs: usize,
}

/// The agents that asked to sign in here and have said nothing since, and what each pane's Thread had said and done at its last look (so that only a Thread that goes on after the
/// card takes an agent back, and not an old one that has said much for a long time).
#[derive(Default)]
pub(super) struct Memory {
    asked: Vec<Asked>,
    seen: HashMap<PaneId, Seen>,
}

impl Memory {
    /// Only a pane of an agent that asked to sign in needs a look between changes of status.
    pub(super) fn waiting_in(&self, pane: PaneId) -> bool {
        !self.asked.is_empty() && self.seen.get(&pane).is_some_and(|seen| self.asked.iter().any(|ask| same_name(&ask.who, &seen.who)))
    }

    /// Takes in what the Thread of one pane says now (none: the pane has no Thread, as a shell or the agent's own screen has none). What the Thread asked stays remembered
    /// when the Thread is gone.
    pub(super) fn look(&mut self, pane: PaneId, sight: Option<Sight>, now: Instant) {
        let spoke = self.take_in(pane, sight.as_ref());
        let Some(sight) = sight else { return };
        if sight.asking {
            self.ask(&sight.who, sight.account.as_deref(), now);
        } else if spoke {
            self.clear(&sight.who, sight.account.as_deref());
        }
    }

    /// Takes in every pane at once: first what the agents said, then what they ask, so that the answer does not depend on which pane is looked at first.
    pub(super) fn look_all(&mut self, panes: Vec<(PaneId, Option<Sight>)>, now: Instant) {
        let spoke: Vec<bool> = panes.iter().map(|(pane, sight)| self.take_in(*pane, sight.as_ref())).collect();
        for ((_, sight), spoke) in panes.iter().zip(spoke) {
            if let Some(sight) = sight.as_ref().filter(|sight| spoke && !sight.asking) {
                self.clear(&sight.who, sight.account.as_deref());
            }
        }
        for sight in panes.iter().filter_map(|(_, sight)| sight.as_ref()).filter(|sight| sight.asking) {
            self.ask(&sight.who, sight.account.as_deref(), now);
        }
    }

    /// Lets go of the panes that are not in the window any more; the agents they asked stay remembered.
    pub(super) fn keep_panes(&mut self, open: impl Fn(PaneId) -> bool) {
        self.seen.retain(|pane, _| open(*pane));
    }

    /// The agents that asked to sign in and have not been cleared, by the names their Threads told. `ready_since` says whether a check made after the time (the last time a Thread of
    /// the agent was seen asking) found the agent ready: that check is newer than the card and takes it back.
    pub(super) fn asked(&self, ready_since: impl Fn(&str, Instant) -> bool) -> Vec<String> {
        // The catalogue remembers only the default login. It cannot
        // confirm a managed profile, even with a newer timestamp.
        let mut names: Vec<String> = Vec::new();
        for asked in &self.asked {
            if asked.account.is_none() && ready_since(&asked.who, asked.at) {
                continue;
            }
            if !names.iter().any(|name| same_name(name, &asked.who)) {
                names.push(asked.who.clone());
            }
        }
        names
    }

    /// Notes what a pane's Thread says, and whether its agent said or did more than at the last look of the same Thread. The first look of a pane is its beginning and says no.
    fn take_in(&mut self, pane: PaneId, sight: Option<&Sight>) -> bool {
        let Some(sight) = sight else {
            self.seen.remove(&pane);
            return false;
        };
        let spoke = self.seen.get(&pane).is_some_and(|seen| seen.account == sight.account && same_name(&seen.who, &sight.who) && sight.signs > seen.signs);
        self.seen.insert(pane, Seen { who: sight.who.clone(), account: sight.account.clone(), signs: sight.signs });
        spoke
    }

    fn ask(&mut self, who: &str, account: Option<&str>, now: Instant) {
        match self.asked.iter_mut().find(|asked| asked.account.as_deref() == account && same_name(&asked.who, who)) {
            Some(asked) => asked.at = now,
            None => self.asked.push(Asked { who: who.to_string(), account: account.map(str::to_owned), at: now }),
        }
    }

    fn clear(&mut self, who: &str, account: Option<&str>) {
        self.asked.retain(|asked| asked.account.as_deref() != account || !same_name(&asked.who, who));
    }
}

impl Workspace {
    /// A reply can arrive without a change of state. Notice it once, without looking through the rows
    /// of every agent as it speaks or taking an older sign-in card for a new request.
    pub(super) fn hear_after_sign_in(&self, pane: PaneId, cx: &gpui_kit::App) {
        if !self.sign_ins.borrow().waiting_in(pane) {
            return;
        }
        if let Some(sight) = self.panes.get(&pane).and_then(|held| sight_in(held.terminal.read(cx)))
            && !sight.asking
        {
            self.sign_ins.borrow_mut().look(pane, Some(sight), Instant::now());
        }
    }

    /// Looks at the Thread of one pane for the memory of the agents that asked to sign in: where the pane says something of it (the card, the sign-in at the agent's own screen, the agent
    /// speaking) and just before the pane is let go of or turned into the agent's own screen, whose Thread is gone with it.
    pub(super) fn look_for_sign_in(&self, pane: PaneId, cx: &gpui_kit::App) {
        let sight = self.panes.get(&pane).and_then(|held| sight_in(held.terminal.read(cx)));
        self.sign_ins.borrow_mut().look(pane, sight, Instant::now());
    }

    /// The agents whose Thread in this window asked to sign in, and have said nothing since, by the names their Threads tell (`sign_in_memory.rs`). A new Thread passes them over while
    /// another agent can be started (`agent_for_new_thread`, `as_asked`). Every open pane is looked at first, so what a Thread shows now is in the answer.
    pub(super) fn signed_out_here(&self, entries: &[catalogue::Entry], cx: &gpui_kit::App) -> Vec<String> {
        let sights = self.panes.iter().map(|(id, held)| (*id, sight_in(held.terminal.read(cx)))).collect();
        {
            let mut memory = self.sign_ins.borrow_mut();
            memory.look_all(sights, Instant::now());
            memory.keep_panes(|id| self.panes.contains_key(&id));
        }
        self.signed_out_names(entries)
    }

    /// The agent's own screen in a pane that is let go of printed the refusal of the account (`sign_in_refused`): the agent asked to sign in and did not get it, and the Thread that comes back
    /// has no card yet to say so.
    pub(super) fn refused_at_screen(&self, who: &str) {
        self.sign_ins.borrow_mut().ask(who, None, Instant::now());
    }

    /// The same without looking at the panes, for what is drawn at every frame (the page's lit agent): the panes tell the memory when they change.
    pub(super) fn signed_out_names(&self, entries: &[catalogue::Entry]) -> Vec<String> {
        self.sign_ins.borrow().asked(|who, since| entries.iter().any(|entry| same_agent(entry, who) && catalogue::found_ready_since(entry, since)))
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;

    #[test]
    fn a_reply_and_a_default_check_cannot_confirm_a_different_profile() {
        let now = Instant::now();
        let mut memory = Memory::default();
        let sight = |who: &str, account: &str, signs, asking| {
            Some(Sight { who: who.into(), account: Some(account.into()), signs, asking })
        };
        let agent = "adapter-a";
        memory.look(1, sight(agent, "night", 0, true), now);
        memory.look(1, sight(agent, "day", 1, false), now);
        memory.look(1, sight(agent, "day", 2, false), now);
        memory.look(2, sight("adapter-b", "night", 0, false), now);
        memory.look(2, sight("adapter-b", "night", 1, false), now);
        assert_eq!(memory.asked(|_, _| true), [agent]);
        memory.look(3, sight(agent, "night", 0, false), now);
        memory.look(3, sight(agent, "night", 1, false), now);
        assert!(memory.asked(|_, _| false).is_empty());
    }
}
