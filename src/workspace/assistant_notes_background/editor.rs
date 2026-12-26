//! Draft changes never overwrite a person's task or silently normalize a file pattern.

pub(super) fn insert_task(current: &str, template: &str) -> String {
    if current.trim().is_empty() {
        template.to_string()
    } else {
        format!("{current} {template}")
    }
}

pub(super) fn can_copy(when: &str, what: &str, brief: &str) -> bool {
    when.trim().is_empty() && what.trim().is_empty() && !brief.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_tasks_preserves_existing_instructions() {
        let custom = "  Review src/δ  ";
        let draft = insert_task(custom, "A");
        assert!(draft.starts_with(custom));
        assert!(insert_task(&draft, "B").starts_with(&draft));
        assert_eq!(insert_task("  ", custom), custom);
    }

    #[test]
    fn copying_requires_an_empty_draft_and_lossless_one_line_content() {
        assert!(can_copy("", "", "inspect"));
        assert!(!can_copy("custom", "", "inspect"));
        assert!(!can_copy("", "draft", "inspect"));
        assert!(!can_copy("", "", "inspect\nagain"));
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum CheckIn<T> {
    Fill,
    Keep,
    Review,
    Existing(T),
}

/// Decide before touching either field. A partial custom schedule belongs to the user too.
pub(super) fn check_in<T>(when: &str, what: &str, cadence: &str, task: &str, existing: Option<T>) -> CheckIn<T> {
    if let Some(id) = existing {
        CheckIn::Existing(id)
    } else if when.is_empty() && what.is_empty() {
        CheckIn::Fill
    } else if when.trim() == cadence && what.trim() == task {
        CheckIn::Review
    } else {
        CheckIn::Keep
    }
}

pub(super) fn same_check_in(when: &str, brief: &str, cadence: &str, tasks: &[&str]) -> bool {
    when.trim() == cadence && tasks.contains(&brief.trim())
}

#[cfg(test)]
mod check_in_tests {
    use super::*;

    #[test]
    fn repeat_returns_to_review_and_never_resets_a_partial_edit() {
        let decide = |when, what| check_in(when, what, "4h", "task", None::<usize>);
        assert_eq!(decide("", ""), CheckIn::Fill);
        assert_eq!(decide("4h", "task"), CheckIn::Review);
        for (when, what) in [("daily", ""), ("", "mine"), ("4h", "edited"), (" ", "")] {
            assert_eq!(decide(when, what), CheckIn::Keep);
        }
        assert_eq!(check_in("", "", "4h", "task", Some(7)), CheckIn::Existing(7));
    }

    #[test]
    fn language_changes_do_not_create_a_second_watch_or_capture_custom_work() {
        let matches = |when, brief| same_check_in(when, brief, "4h", &["first", "second"]);
        assert!(matches("4h", "first"));
        assert!(matches(" 4h ", "second "));
        assert!(!matches("daily", "first"));
        assert!(!matches("4h", "first with edits"));
    }
}
