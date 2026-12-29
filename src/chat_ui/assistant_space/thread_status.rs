#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ThreadState {
    Offline,
    SignIn,
    Approval,
    Question,
    Paused,
    Budget,
    Working,
    Starting,
    Failed,
    Current,
}

pub(super) fn thread_status(log: Option<&crate::chat::ChatLog>, disconnected: bool) -> ThreadState {
    let Some(log) = log else { return ThreadState::Offline };
    if disconnected || log.over || log.agentless || log.asleep {
        return ThreadState::Offline;
    }
    if super::connections::sign_in_pending(log) {
        return ThreadState::SignIn;
    }
    if let Some(ask) = log.asked().filter(|ask| !ask.shape.later) {
        return match ask.what {
            crate::chat::AskKind::Permission | crate::chat::AskKind::Plan => ThreadState::Approval,
            crate::chat::AskKind::Question => ThreadState::Question,
        };
    }
    if log.working.is_some() {
        return ThreadState::Working;
    }
    if !log.ready || log.waking {
        return ThreadState::Starting;
    }
    // A previous voice or imported failure must not mark a new session as failed.
    let start = log.voices.last().map_or(0, |voice| voice.0).max(log.brief_rows).max(log.history);
    if !log.items.is_filed() && start < log.items.len()
        && *log.items.memo_for("assistant-home-failure", start, |rows| {
            rows[start..].iter().rev().any(|item| matches!(item, crate::chat::Item::User { queued: false, .. })) && log.failed_last()
        })
    {
        return ThreadState::Failed;
    }
    if let Some(goal) = &log.goal {
        if goal.is_budget_limited() {
            return ThreadState::Budget;
        }
        if goal.is_paused() {
            return ThreadState::Paused;
        }
    }
    ThreadState::Current
}
