//! What the session of a Thread can do, made from what its log was told (`vendors::session_actions`).
//!
//! The log keeps the last `Said` that the program told (`Event::Declared`), which is of the start that is in front, and a window that asks makes the view from it, from the card of the agent
//! and from what the Thread is doing at that moment. Nothing is kept of the view itself: it is made when it is asked for and costs nothing, so that a key, a spoken turn and an assistant never
//! read an answer that was made for a session that has been left.

use super::*;
use crate::vendors::session_actions::{self as actions, Ability, Live, Offers, Pending, Said, SessionActions, Target};
use std::borrow::Cow;

impl ChatLog {
    /// A reply to this window's latest query. Only useful for a local pane and a fresh request on every check.
    /// No answer, a restart or a different conversation cannot confirm a native Thread.
    pub(crate) fn confirmed_codex_thread(&self, request: &str) -> Option<&crate::codex_bridge::ConfirmedThread> {
        let said = self.declared.as_ref()?;
        if self.over || self.login || self.asleep || self.next_run || !self.ready || self.awaiting_declaration || self.agentless
            || !said.spoke || !said.account_watched || said.agent != "codex" || said.route != actions::Route::Acp
        {
            return None;
        }
        let (asked, answer) = said.codex_thread.as_ref()?;
        let owner = answer.as_ref()?;
        (asked == request && self.session.as_deref() == Some(owner.thread_id.as_str())).then_some(owner)
    }

    /// What the agent said of itself in this run: what the program told (`Event::Declared`), or, from a program of an older build that told single facts and no piece, what those facts
    /// come to. That is the card of the agent named in the Thread and the one thing that was told of its answer that a view needs (that it takes the whole message into a turn); the agent
    /// is not taken to have spoken, so where only an answer could say, the view says `Unknown`.
    pub fn said_now(&self) -> Cow<'_, Said> {
        match &self.declared {
            Some(said) => Cow::Borrowed(said),
            None => Cow::Owned(Said {
                agent: crate::vendors::by_name(&self.who).map(|id| id.spec().key.to_string()).unwrap_or_default(),
                whole_in_turn: self.takes_in_turn,
                ..Said::default()
            }),
        }
    }

    /// Whether a Stop of this Thread's agent ends its turn and leaves its helpers at work (`session_actions::stop_effect`): the call that began a helper goes on with it, where the roster says
    /// that it runs apart. The agent is the one that the program of this start is, and not one that its name looks like.
    pub fn stop_leaves_helpers(&self) -> bool {
        actions::stop_effect(&self.said_now()).leaves_helpers
    }

    /// How the agent takes a message into the turn that is at work: as words, and as the whole message with its files (`session_actions::steering_of`). Neither is confirmed for an agent
    /// that refused the request in this run, and for one that said nothing and whose card does not record it.
    pub fn steering(&self) -> (Ability, Ability) {
        actions::steering_of(&self.said_now())
    }

    /// Whether the account in use now (its name: `Said::account_name`; none where the store has none) is no longer the one this run began on, so that the next message begins the agent
    /// again in a new session. False for a program that told nothing of its account.
    pub fn account_moved_by(&self, now: Option<&str>) -> bool {
        self.declared.as_ref().is_some_and(|said| said.account_moved_by(now))
    }

    /// Whether the engine of this run looks at the store of accounts (`Said::account_watched`). Only then can an account move under it, so a view that asks often reads the store for no other Thread.
    pub fn watches_accounts(&self) -> bool {
        self.declared.as_ref().is_some_and(|said| said.account_watched)
    }

    /// The account that the run of this Thread was begun on, as the program told it (`Said::account`: the name of the folder of its profile, empty for the person's own login), for what an agent told of
    /// its limits to be taken as this Thread's only where it is of that account (`limits::shown_on`, `said_on`). None for a program that told nothing of it, which is taken to be on the account in use.
    pub fn account_told(&self) -> Option<&str> {
        self.declared.as_ref().map(|said| said.account.as_str())
    }

    /// What waits for an answer: a permission with what it offers, a question, a plan.
    fn pending(&self) -> Pending {
        let Some(ask) = self.asked() else { return Pending::Nothing };
        match ask.what {
            AskKind::Permission => {
                let ways = &ask.shape.ways;
                if ways.is_empty() {
                    return Pending::Permission(Offers::UNSAID);
                }
                let has = |way: &str| ways.iter().any(|offered| offered == way);
                Pending::Permission(Offers { allow_once: has("allow_once"), allow_always: has("allow_always"), reject: has("reject_once") || has("reject_always") })
            }
            AskKind::Question => Pending::Question,
            AskKind::Plan => Pending::Plan,
        }
    }

    /// What the Thread is doing now, for a view: `line` is whether a line typed now would go to the agent at once, `stopping` whether a stop is on its way and `account_moved` whether the
    /// account in use is no longer the one the run began on (`account_moved_by`). The three are the window's to say, for the log has none of them.
    pub fn live(&self, line: bool, stopping: bool, account_moved: bool) -> Live {
        Live {
            agentless: self.agentless,
            line,
            ready: self.ready,
            over: self.over,
            asleep: self.asleep,
            waking: self.waking,
            working: self.working.is_some(),
            stopping,
            pending: self.pending(),
            account_moved,
        }
    }

    /// Who the view is about: the computer (`host`, empty for this one), the folder the Thread works in, the agent and account of the run, the agent's own name for the session and
    /// which start of it this is (`restarts`: how many times the program of the Thread has been begun again).
    pub fn target(&self, host: &str, restarts: u32) -> Target {
        let said = self.said_now();
        Target {
            host: host.to_string(),
            project: self.cwd.clone(),
            agent: said.agent.clone(),
            account: said.account.clone(),
            session: self.session.clone(),
            generation: Target::generation_of(restarts, self.session.as_deref()),
        }
    }

    /// The view of what the session of this Thread can do, as it is now.
    pub fn session_actions(&self, target: Target, live: Live) -> SessionActions {
        SessionActions::of(target, &self.said_now(), &live)
    }
}
