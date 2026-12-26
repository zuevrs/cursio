use super::{Chat, Task};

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
fn subject<'a>(chat: &'a Chat, tasks: &'a [Task], fallback: &str) -> &'a str {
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
    let mut seen = std::collections::HashSet::new();
    let mut rows = Vec::new();
    let mut counts = std::collections::HashMap::new();
    for (index, chat) in chats.iter().enumerate() {
        if chat.here || chat.binding.is_empty() || !seen.insert(&chat.binding) {
            continue;
        }
        let title = subject(chat, tasks, fallback);
        let title = if title.is_empty() { fallback } else { title };
        *counts.entry(title).or_insert(0usize) += 1;
        rows.push((index, title));
    }
    rows.iter().enumerate().map(|(position, &(index, title))| {
        let repeated = counts[title] > 1;
        let label = if repeated { format!("{} · {title}", position + 1) } else { title.to_owned() };
        (index, label)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_space::{Go, Stand};

    fn chat(key: &str, here: bool) -> Chat {
        Chat {
            binding: key.into(), title: String::new(), agent: String::new(), project: String::new(),
            at: None, here, retired: false,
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
