//! What a helper that waits waits for, and what the Manager's agent may do about it (`research60` I07). A Manager is told, in the `[cursio]` report
//! of a helper's wait, which kind of wait it is and what it may do: ANSWER a plain question (`cursio answer`), REFUSE a permission with one line of
//! why, and never allow one. The note used to say `tell the user` for every wait while the code lets an agent answer a question and refuse an ask
//! (`guard_answer`), so a Manager that followed the note left questions that it could have answered for the person.
//!
//! The owner's rule of 2026-10-24 stays whole and is not here: an agent NEVER allows a helper's permission ask, in code and with no setting
//! (`guard_answer`, `permission_refusal`), and a helper never starts with more power than its Manager (`server_power`). What is here is the
//! words, the reading of the kind from what can be seen of the ask, and the memory that lets ONE line of why follow an agent's own refusal.

use super::*;
use crate::waiting::Kind;

/// The sentence that a Manager's agent is told of a helper that waits, by what the helper waits for. It says what the Manager may do: answer a
/// question, refuse a permission with a reason, and for a permission also that only the user allows it. `None` is a kind that is not known (a
/// wait that shows nothing and says nothing of what it is, a report from a build before this one, or a wake that carries no report): it says
/// all of it, short. The ends of the words are the ones that `acp::transcript::is_subagent_wake_prompt` knows a report by, so that a saved
/// session draws no second bubble for it.
pub(crate) fn wait_clause(pane: u32, who: &str, detail: &str, kind: Option<Kind>) -> String {
    match kind {
        Some(Kind::Question) => format!(
            "pane {pane} ({who}) asks: \"{detail}\". You may answer it: cursio answer {pane} lists its options and cursio answer {pane} NUMBER picks one. If you cannot answer it, tell the user."
        ),
        Some(Kind::Permission | Kind::Plan) => format!(
            "pane {pane} ({who}) needs permission: \"{detail}\". Only the user can allow it, on the Board or in pane {pane}: tell the user. You may refuse it: cursio answer {pane} NUMBER with the number of the option that says no, then one line of why with cursio send {pane} --when idle \"REASON\". Never allow it yourself."
        ),
        Some(Kind::SignIn) => format!("pane {pane} ({who}) needs the user to sign in: \"{detail}\". Tell the user; you cannot sign in for them."),
        None => format!(
            "pane {pane} ({who}) is waiting for the person: \"{detail}\". A plain question you may answer (cursio answer {pane}); a permission only the user can allow, though you may refuse it with a reason; if you cannot tell which it is, tell the user."
        ),
    }
}

impl Pane {
    /// What the helper in a pane that waits waits for, as far as what can be seen of the ask says: a permission when the guard reads the ask as one
    /// (`ask_seen`: one of the offers on its screen or in its Ask lets the agent do what it asked, or the words it said of its wait are a permission's
    /// or a plan's; it is the guard's own reading, so the words told to the Manager and what the guard refuses cannot disagree), told as a plan when
    /// the words say a plan; a sign-in when the words say so; a question when a list of offers shows and none of them lets the agent do what it asked,
    /// or the words begin with `Question` (the Thread's own); and else NOT KNOWN, for a wait that shows nothing and says nothing (the hook of an agent
    /// that only says it needs input, before its list is drawn) is not claimed to be a question. It is advice in words and no more: what an agent may
    /// PRESS is decided by the guard, from the screen as it is when the keys come.
    pub(super) fn wait_kind(inner: &PaneInner) -> Option<Kind> {
        let words = inner
            .status
            .as_ref()
            .filter(|status| status.state == AgentState::Waiting)
            .and_then(|status| status.message.as_deref());
        let by_words = words.map(Kind::of_words);
        if Pane::ask_seen(inner, &HeldInput::Keys { keys: Vec::new() }, None).permission {
            return Some(if by_words == Some(Kind::Plan) { Kind::Plan } else { Kind::Permission });
        }
        if by_words == Some(Kind::SignIn) {
            return Some(Kind::SignIn);
        }
        let listed = inner.ask.is_some() || menu::find(&snapshot::text_marked(&inner.term, 0)).is_some();
        let said = words.is_some_and(|words| words.trim().to_lowercase().starts_with("question"));
        (listed || said).then_some(Kind::Question)
    }
}

/// How long after an agent refused a helper's ask it may follow with the line of why.
pub(super) const REASON_WITHIN: Duration = Duration::from_secs(60);

/// The most letters of the line of why: a reason, not a message.
pub(super) const REASON_MOST: usize = 300;

/// Whether `text` is one line of why: at least two words (a reason is words and not a key: a lone `y` or `1` is what a prompt that the screen does
/// not show would take for an answer), no longer than `REASON_MOST` letters, and no control character in it, which also makes it one line.
pub(super) fn is_a_reason(text: &str) -> bool {
    let text = text.trim();
    text.split_whitespace().nth(1).is_some() && text.chars().count() <= REASON_MOST && !text.chars().any(char::is_control)
}

/// Who refused at which pane, at which of its statuses and when: what lets ONE line of why follow an agent's own refusal of a helper's ask. The
/// refusal is the keys of an answer that says no (`guard_answer` lets them go); the helper's status that says it still waits is only a little
/// behind the screen, and the line that gives the reason is typed to the pane that has just been answered, which `guard_answer` would refuse as it
/// refuses any other typing at a permission ask. It is let through once, for the same agent, for the same status, within `REASON_WITHIN`, and only
/// when no list of offers is on the screen any more: a new ask has a new status and has its list, and is refused as ever.
#[derive(Default)]
pub(super) struct Refusals {
    /// The pane that was refused at, the agent that refused, the serial of the status that was refused, and when.
    open: HashMap<u32, (u32, u64, Instant)>,
}

impl Refusals {
    /// The agent `by` refused at `target`, which had the status of this `serial`.
    pub(super) fn note(&mut self, target: u32, by: u32, serial: u64, now: Instant) {
        self.open.insert(target, (by, serial, now));
    }

    /// The serial of the status that `by` refused at `target`, while a line of why may still follow.
    pub(super) fn open_for(&self, target: u32, by: u32, now: Instant) -> Option<u64> {
        let &(who, serial, at) = self.open.get(&target)?;
        (who == by && now.saturating_duration_since(at) < REASON_WITHIN).then_some(serial)
    }

    /// The line of why was let through, or the pane is gone: nothing follows.
    pub(super) fn used(&mut self, target: u32) {
        self.open.remove(&target);
    }
}
