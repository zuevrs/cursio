//! A task may still hold the report from an earlier round. Keep the current
//! action and that evidence separate, even when both share an operation id.
use super::{Go, Space, Stand, Task};
use crate::assistant_space::Need;

pub(in super::super) fn status<'a>(task: &Task, space: &'a Space) -> &'a str {
    match task.stand {
        Stand::NeedsYou(Need::Yes) => tr!("Needs approval"),
        Stand::NeedsYou(Need::Say) => tr!("Verify start or stop"),
        Stand::NeedsYou(Need::Answer) => space.events.iter()
            .find(|event| matches!(&event.go, Go::Task(key) if key == &task.key)
                && event.key.strip_prefix("stood-") == Some(task.key.as_str())
                && event.at == task.at && !event.how.trim().is_empty())
            .map_or(tr!("Needs an answer"), |event| event.how.as_str()),
        _ => task.stand.words(),
    }
}

pub(in super::super) fn preview(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    if crate::elicit::says_secret(line) {
        return None;
    }
    let clean = crate::report::redact(line);
    let line = crate::graphemes::on_one_line(&clean);
    let head = crate::graphemes::head(&line, 160);
    (!head.trim().is_empty()).then(|| head.to_owned())
}

fn recorded(state: Stand) -> bool {
    matches!(state, Stand::Done | Stand::Blocked | Stand::Failed)
}

fn report<'a>(task: &Task, space: &'a Space) -> Option<&'a str> {
    if !matches!(&task.go, Go::Task(key) if !key.is_empty() && key == &task.key) {
        return None;
    }
    space.reports.get(&task.key).map(String::as_str)
}

pub(in super::super) fn dated_status(task: &Task, space: &Space) -> String {
    use std::time::{Duration, UNIX_EPOCH};

    let state = status(task, space);
    if task.at == 0 || UNIX_EPOCH.checked_add(Duration::from_secs(task.at)).is_none() {
        return state.to_string();
    }
    format!("{state} · {}", super::when(task.at))
}

pub(super) fn detail(task: &Task, space: &Space, words: &[String]) -> String {
    let mut parts = vec![dated_status(task, space)];
    if let Some(text) = report(task, space) {
        let current = recorded(task.stand);
        let hit = !words.is_empty() && super::records::contains(words, &[text]);
        if current || hit {
            let line = if hit {
                text.lines().find(|line| super::records::contains(words, &[line])).unwrap_or(text)
            } else {
                text
            };
            if let Some(excerpt) = preview(line) {
                let label = if current { tr!("Result") } else { tr!("Previous result") };
                parts.push(format!("{label} · {excerpt}"));
            }
        }
    }
    if !task.executor.is_empty() {
        parts.push(task.executor.clone());
    }
    parts.join(" · ")
}

pub(in super::super) fn summary(task: &Task, space: &Space) -> String {
    if recorded(task.stand)
        && let Some(text) = report(task, space).and_then(preview)
        && text != task.title {
        return format!("{} · {text}", task.title);
    }
    task.title.clone()
}

/// A collapsed group should lead with the decision that still needs a person.
pub(super) fn lead<'a>(tasks: &[(usize, &'a Task)]) -> Option<&'a Task> {
    tasks.iter().map(|(_, task)| *task).max_by_key(|task| (task.stand.asks_you(), task.at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pending_request_survives_later_progress_until_resolved() {
        let mut waiting = Task {
            key: "west".into(), title: String::new(), executor: String::new(), caller: Some("origin".into()),
            stand: Stand::NeedsYou(Need::Answer), at: 1, go: Go::Task("west".into()),
        };
        let mut newer = waiting.clone();
        newer.at = 12;
        newer.stand = Stand::Done;
        newer.key = "east".into();
        newer.go = Go::Task(newer.key.clone());
        assert_eq!(lead(&[(5, &waiting), (2, &newer)]), Some(&waiting));
        waiting.stand = Stand::Working;
        assert_eq!(lead(&[(2, &newer), (5, &waiting)]), Some(&newer));
        assert!(lead(&[]).is_none());
    }

    #[test]
    fn previews_drop_empty_input_and_direction_overrides() {
        assert!(preview(" \n\t").is_none());
        assert_eq!(preview("  \nλ\u{202e}β\nrest").as_deref(), Some("λβ"));
    }
}
