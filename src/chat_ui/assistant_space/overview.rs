use super::{Chat, Go, Stand, Task};
use gpui_kit::{AnyElement, Div, ParentElement, Styled, div};

/// Hover and keyboard focus mark each action. Only the tabs need a divider.
pub(super) fn rows(items: Vec<AnyElement>) -> Div {
    div().w_full().flex().flex_col().children(items)
}

/// Today is capped before it reaches the page. A decision needs a destination
/// even if every available slot was taken by an outstanding handoff.
pub(super) fn missing_decisions<'a>(notes: &'a [super::Note], items: &[&Task]) -> Option<&'a super::Note> {
    let first = notes.iter().find(|note| note.waits)?;
    (!items.iter().any(|item| item.go == Go::Decisions && item.key == first.key)).then_some(first)
}

/// The header opens the existing Thread, where sign-in, retry and stop
/// already belong to the session. Never replay a turn from the Overview.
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

impl ThreadState {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Offline => tr!("Offline · Open Thread"),
            Self::SignIn => tr!("Continue sign-in in Thread"),
            Self::Approval => tr!("Needs approval"),
            Self::Question => tr!("Needs an answer"),
            Self::Paused => tr!("Paused"),
            Self::Budget => tr!("Goal budget reached"),
            Self::Working => tr!("Working"),
            Self::Starting => tr!("Thread offline or starting"),
            Self::Failed => tr!("Failed · Review in Thread"),
            Self::Current => tr!("Continue"),
        }
    }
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

/// The same Thread button opens the original card. Never echo sign-in challenges or secret fields.
pub(super) fn thread_summary(log: Option<&crate::chat::ChatLog>, disconnected: bool, login: bool, unread: bool) -> (Option<String>, String) {
    let state = thread_status(log, disconnected);
    let state = if login && state != ThreadState::Offline { ThreadState::SignIn } else { state };
    let question = log.and_then(crate::chat::ChatLog::asked)
        .filter(|ask| matches!(state, ThreadState::Approval | ThreadState::Question)
            && !ask.shape.secret && !ask.shape.sign_in)
        .and_then(|ask| super::history::preview(&ask.title));
    let label = if unread && state == ThreadState::Current {
        tr!("Unread").to_string()
    } else if unread {
        format!("{} · {}", state.label(), tr!("Unread"))
    } else {
        state.label().to_string()
    };
    (question, label)
}

/// Today also carries suggested decisions. After those and open questions,
/// retain the Tasks list order so blocked work precedes routine progress.
pub(super) fn priorities<'a>(today: &'a [Task], tasks: &'a [Task], limit: usize) -> Vec<&'a Task> {
    // All suggestions open one review sheet. Keep its newest preview and
    // refill the freed slots from the owner’s task list.
    let review = today.iter().position(|item| item.go == Go::Decisions);
    let feed = today.iter().enumerate().filter_map(|(index, item)| {
        (item.go != Go::Decisions || Some(index) == review).then_some(item)
    });
    // Today may still carry the question that preceded the worker's report.
    // Only the same operation and caller can supersede a pending row.
    let mut finished = std::collections::BTreeMap::new();
    for task in tasks {
        if matches!(task.stand, Stand::Done | Stand::Failed | Stand::Stopped | Stand::Blocked)
            && matches!(&task.go, Go::Task(key) if !key.is_empty() && key == &task.key) {
            let at = finished.entry((&task.key, &task.caller)).or_insert(task.at);
            *at = (*at).max(task.at);
        }
    }
    let stale = |item: &Task| {
        matches!(item.stand, Stand::Working | Stand::NeedsYou(_))
            && matches!(&item.go, Go::Task(key) if key == &item.key)
            && finished.get(&(&item.key, &item.caller)).is_some_and(|at| *at >= item.at)
    };
    let skipped = tasks.iter().filter(|item| stale(item)).count();
    super::starter::highlights(feed.filter(|item| !stale(item)), tasks, |item| item.stand.asks_you(), limit.saturating_add(skipped))
        .into_iter().filter(|item| !stale(item)).take(limit).collect()
}

/// The Tasks filter includes every kind of request, but memory has its own sheet.
pub(super) fn more_requests(tasks: &[Task], items: &[&Task]) -> Option<usize> {
    let count = tasks.iter().filter(|task| task.stand.asks_you()).count();
    let shown = items.iter().filter(|item| item.stand.asks_you() && item.go != Go::Decisions).count();
    (count > shown).then_some(count)
}

/// Keep questions above the conversation list, even after a day boundary.
pub(super) fn needs_attention(items: &[&Task]) -> bool {
    items.first().is_some_and(|item| item.stand.asks_you())
}

/// Use the latest task from this conversation only. A missing caller is not a match.
pub(super) fn subject<'a>(chat: &'a Chat, tasks: &'a [Task], fallback: &str) -> &'a str {
    let title = chat.title.trim();
    if !title.is_empty() && title != fallback {
        return title;
    }
    tasks.iter()
        .filter(|task| !chat.binding.is_empty() && task.caller.as_deref() == Some(chat.binding.as_str()))
        .filter(|task| !task.title.trim().is_empty())
        .max_by_key(|task| task.at)
        .map_or(title, |task| task.title.trim())
}

/// Number ambiguous rows before truncation, using the same position in both list sizes.
pub(super) fn recent(chats: &[Chat], tasks: &[Task], fallback: &str) -> Vec<(usize, String)> {
    let mut seen: std::collections::HashSet<_> = chats.iter().filter(|chat| chat.here).map(|chat| &chat.binding).collect();
    let mut rows = Vec::new();
    let mut counts = std::collections::HashMap::new();
    for (index, chat) in chats.iter().enumerate() {
        if chat.binding.trim().is_empty() || !seen.insert(&chat.binding) {
            continue;
        }
        let title = subject(chat, tasks, fallback);
        let title = if title.is_empty() { fallback } else { title };
        *counts.entry(title).or_insert(0usize) += 1;
        rows.push((index, title));
    }
    // A closed conversation may reopen. Keep active alternatives within the collapsed list first.
    rows.sort_by_key(|&(index, _)| chats[index].retired);
    rows.iter().enumerate().map(|(position, &(index, title))| {
        let repeated = counts[title] > 1;
        let label = if repeated { format!("{} · {title}", position + 1) } else { title.to_owned() };
        (index, label)
    }).collect()
}

/// Journal entries without a surviving trigger still explain a missed run.
/// Keep their recorded outcome, but never invent a destination.
pub(super) fn latest_run(space: &super::Space) -> Option<&super::Happened> {
    space.events.iter().chain(&space.older_activity)
        .filter(|event| matches!(event.go, Go::Background(_))
            || (event.go == Go::Nowhere && event.key.starts_with("run-")))
        .max_by_key(|event| event.at)
}

/// A result can fall outside Today or behind a full queue of questions.
pub(super) fn latest_result<'a>(tasks: &'a [Task], older: &'a [Task]) -> Option<&'a Task> {
    tasks.iter().chain(older)
        .filter(|task| matches!(task.stand, Stand::Done | Stand::Failed | Stand::Stopped | Stand::Blocked))
        .filter(|task| matches!(&task.go, Go::Task(key) if !key.is_empty() && key == &task.key))
        .max_by_key(|task| task.at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(key: &str, here: bool) -> Chat {
        Chat {
            binding: key.into(), title: String::new(), agent: String::new(), project: String::new(),
            at: None, here, retired: false,
        }
    }

    #[test]
    fn a_request_is_local_to_the_thread_and_clears_after_an_answer() {
        use crate::chat::{AskKind, ChatLog, Event, Shape};
        let mut log = ChatLog::default();
        log.ready = true;
        let other = ChatLog::default();
        for (id, what, secret) in [(31, AskKind::Question, false), (42, AskKind::Permission, true), (53, AskKind::Plan, false)] {
            let title = format!("Δ {id}?");
            log.apply(Event::Ask {
                id, what, title: title.clone(), details: vec![], offers: vec![],
                shape: Shape { secret, ..Shape::default() },
            });
            let expected = if what == AskKind::Question { ThreadState::Question } else { ThreadState::Approval };
            assert_eq!(thread_status(Some(&log), false), expected);
            let home = |offline, login, unread| thread_summary(Some(&log), offline, login, unread);
            assert_eq!(home(false, false, true).0, (!secret).then_some(title));
            assert_ne!(home(false, false, false).1, home(false, false, true).1);
            assert_eq!(home(true, false, true).0, None);
            assert_eq!(home(false, true, true).0, None);
            assert_eq!(thread_summary(Some(&other), false, false, false).0, None);
            log.apply(Event::Answered { id, label: None, ok: false });
            assert_eq!(thread_summary(Some(&log), false, false, false).0, None);
        }
    }

    #[test]
    fn reconnecting_clears_the_outage_and_does_not_change_another_home() {
        let mut log = crate::chat::ChatLog::default();
        log.ready = true;
        assert_eq!(thread_status(None, false), ThreadState::Offline);
        for _ in 0..2 {
            assert_eq!(thread_status(Some(&log), true), ThreadState::Offline);
            assert_eq!(thread_status(Some(&log), false), ThreadState::Current);
            log.over = true;
            assert_eq!(thread_status(Some(&log), false), ThreadState::Offline);
            log.over = false;
        }
    }

    #[test]
    fn a_full_queue_still_routes_unseen_decisions_even_with_colliding_keys() {
        let mut notes = [super::super::Note {
            key: "shared".into(), words: String::new(), waits: true, required: false, at: 1,
        }];
        let mut row = Task {
            key: notes[0].key.clone(), title: String::new(), stand: Stand::NeedsYou(crate::assistant_space::Need::Yes),
            executor: String::new(), caller: None, at: 1, go: Go::Task(notes[0].key.clone()),
        };
        assert_eq!(missing_decisions(&notes, &[&row]), Some(&notes[0]));
        row.go = Go::Decisions;
        assert!(missing_decisions(&notes, &[&row]).is_none());
        notes[0].waits = false;
        assert!(missing_decisions(&notes, &[]).is_none());
    }

    #[test]
    fn switching_owners_rebuilds_titles_and_missing_callers_do_not_inherit_context() {
        let task = |key: &str| Task {
            key: key.into(), title: key.into(), stand: Stand::Done, executor: String::new(),
            caller: Some("common".into()), at: 1, go: Go::Task(key.into()),
        };
        let chats = [chat("common", false)];
        let first = [task("a")];
        let second = [task("b")];
        let before = recent(&chats, &first, "");
        assert_ne!(before, recent(&chats, &second, ""));
        assert_eq!(before, recent(&chats, &first, ""));
        assert_eq!(subject(&chat("", true), &first, ""), "");
    }

    #[test]
    fn active_alternatives_precede_closed_entries_and_exclude_the_current_binding() {
        let mut chats = [chat("a", false), chat("a", true), chat("b", false), chat("c", false)];
        chats[2].retired = true;
        assert_eq!(recent(&chats, &[], "").iter().map(|row| row.0).collect::<Vec<_>>(), [3, 2]);
        chats[2].retired = false;
        assert_eq!(recent(&chats[..3], &[], "")[0].0, 2);
    }

    #[test]
    fn waiting_line_collapses_only_for_its_completed_operation() {
        let waiting = Task {
            key: "job".into(), title: String::new(), stand: Stand::NeedsYou(crate::assistant_space::Need::Answer),
            executor: String::new(), caller: Some("thread".into()), at: 2, go: Go::Task("job".into()),
        };
        let mut result = waiting.clone();
        result.stand = Stand::Done;
        result.at = 3;
        let today = [waiting.clone()];
        let tasks = [waiting.clone(), result.clone()];
        assert_eq!(priorities(&today, &tasks, 2), [&result]);
        result.at = 1;
        assert_eq!(priorities(&today, &[result.clone()], 1), [&waiting]);
        result.at = 3;
        result.caller = Some("other".into());
        assert_eq!(priorities(&today, &[result], 1), [&waiting]);
    }

    #[test]
    fn result_tracks_the_operation_even_when_titles_repeat() {
        let done = |key: &str, at| Task {
            key: key.into(), title: String::new(), stand: Stand::Done, executor: String::new(),
            caller: None, at, go: Go::Task(key.into()),
        };
        let mut tasks = [done("a", 1), done("b", 3), done("c", 5), done("d", 7)];
        tasks[2].stand = Stand::Working;
        tasks[3].go = Go::Task("a".into());
        assert_eq!(latest_result(&tasks, &[]), Some(&tasks[1]));
        assert_eq!(latest_result(&tasks[..1], &[]), Some(&tasks[0]));
        assert!(latest_result(&tasks[2..], &[]).is_none());
    }

    #[test]
    fn retries_do_not_relabel_a_previous_report_as_the_current_outcome() {
        let mut task = Task {
            key: "left".into(), title: String::new(), stand: Stand::Failed, executor: String::new(),
            caller: None, at: 8, go: Go::Task("left".into()),
        };
        let mut prior = task.clone();
        prior.key = "right".into();
        prior.go = Go::Task(prior.key.clone());
        prior.at = 4;
        prior.stand = Stand::Done;
        for state in [Stand::Failed, Stand::Working, Stand::Blocked, Stand::Stopped, Stand::Done] {
            task.stand = state;
            let selected = latest_result(std::slice::from_ref(&task), std::slice::from_ref(&prior));
            assert_eq!(selected, Some(if state == Stand::Working { &prior } else { &task }));
        }
    }

    #[test]
    fn missing_metadata_and_repeated_bindings_do_not_hide_distinct_targets() {
        let chats = [chat("a", true), chat("", false), chat("b", false), chat("b", false), chat("c", false)];
        let rows = recent(&chats, &[], "fallback");
        assert_eq!(rows.iter().map(|row| row.0).collect::<Vec<_>>(), [2, 4]);
        assert_ne!(rows[0].1, rows[1].1);
        assert!(recent(&chats[..1], &[], "fallback").is_empty());
        assert!(recent(&[], &[], "fallback").is_empty());
    }

    #[test]
    fn repeated_reviews_leave_room_for_work_and_retry_uses_the_live_owner() {
        let task = |key: &str, go| Task {
            key: key.into(), title: String::new(), stand: Stand::NeedsYou(crate::assistant_space::Need::Yes),
            executor: String::new(), caller: None, at: 1, go,
        };
        let today = [task("a", Go::Decisions), task("b", Go::Decisions)];
        let tasks = [task("a", Go::Task("a".into())), task("b", Go::Task("b".into()))];
        for _ in 0..2 {
            assert_eq!(more_requests(&tasks, &priorities(&today, &tasks, 2)), Some(2));
            assert_eq!(more_requests(&tasks, &priorities(&today, &tasks, 3)), None);
            assert_eq!(priorities(&today, &tasks, 3), [&today[0], &tasks[0], &tasks[1]]);
            assert_eq!(priorities(&[], &tasks[1..], 3), [&tasks[1]]);
            assert_eq!(priorities(&today[1..], &[], 3), [&today[1]]);
        }
    }

    #[test]
    fn overnight_blocker_survives_a_full_feed_and_a_repeated_question() {
        let task = |key: &str, stand| Task {
            key: key.into(), title: String::new(), stand, executor: String::new(),
            caller: None, at: 0, go: Go::Task(key.into()),
        };
        let question = task("q", Stand::NeedsYou(crate::assistant_space::Need::Answer));
        let blocked = task("b", Stand::Blocked);
        let running = task("r", Stand::Working);
        let tasks = [question.clone(), blocked.clone(), running.clone()];
        let today = [question.clone(), running];
        assert!(needs_attention(&priorities(&today, &tasks, 1)));
        assert!(!needs_attention(&priorities(&[], &[], 1)));
        assert_eq!(priorities(&today, &tasks, 2), [&question, &blocked]);
    }

    #[test]
    fn context_is_scoped_to_the_binding_and_respects_a_saved_title() {
        let task = |key: &str, at, title: &str| Task {
            key: key.into(), title: title.into(), stand: Stand::Done, executor: String::new(),
            caller: Some(key.into()), at, go: Go::Task(key.into()),
        };
        let tasks = [task("a", 3, "new"), task("a", 1, "old"), task("b", 9, "other"), task("a", 8, " ")];
        let mut row = chat("a", false);
        assert_eq!(subject(&row, &tasks, ""), tasks[0].title);
        row.title = "saved".into();
        assert_eq!(subject(&row, &tasks, ""), row.title);
    }
}
