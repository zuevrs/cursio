use super::{Chat, Go, Stand, Task};

/// Today also carries suggested decisions. After those and open questions,
/// retain the Tasks list order so blocked work precedes routine progress.
pub(super) fn priorities<'a>(today: &'a [Task], tasks: &'a [Task], limit: usize) -> Vec<&'a Task> {
    super::starter::highlights(today, tasks, |item| item.stand.asks_you(), limit)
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

/// A result can fall outside Today or behind a full queue of questions.
pub(super) fn latest_result(tasks: &[Task]) -> Option<&Task> {
    tasks.iter().filter(|task| task.stand == Stand::Done && matches!(&task.go, Go::Task(key) if !key.is_empty() && key == &task.key))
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
    fn result_tracks_the_operation_even_when_titles_repeat() {
        let done = |key: &str, at| Task {
            key: key.into(), title: String::new(), stand: Stand::Done, executor: String::new(),
            caller: None, at, go: Go::Task(key.into()),
        };
        let mut tasks = [done("a", 1), done("b", 3), done("c", 5), done("d", 7)];
        tasks[2].stand = Stand::Working;
        tasks[3].go = Go::Task("a".into());
        assert_eq!(latest_result(&tasks), Some(&tasks[1]));
        assert_eq!(latest_result(&tasks[..1]), Some(&tasks[0]));
        assert!(latest_result(&tasks[2..]).is_none());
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
