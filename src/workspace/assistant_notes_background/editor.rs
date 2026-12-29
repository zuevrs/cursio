//! Draft changes never overwrite a person's task or silently normalize a file pattern.

/// A default is shown only in the preset picker. A cleared custom field must remain empty.
pub(super) fn schedule<'a>(value: &'a str, preset: Option<&'a str>) -> &'a str {
    let value = value.trim();
    if value.is_empty() { preset.unwrap_or_default() } else { value }
}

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
    fn only_a_new_preset_can_supply_an_implicit_cadence() {
        assert_eq!(schedule("", Some("every 4h")), "every 4h");
        assert!(schedule("  ", None).is_empty());
        assert_eq!(schedule(" weekdays 11:30 ", Some("every 4h")), "weekdays 11:30");
    }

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


/// The two shortcuts can replace each other's untouched preview. As soon as a
/// person edits either field the normal draft protection takes precedence.
pub(super) fn choose_preset<T, const N: usize>(
    when: &str,
    what: &str,
    cadence: &str,
    task: &str,
    existing: Option<T>,
    presets: [(&str, [&str; 2]); N],
) -> CheckIn<T> {
    let choice = check_in(when, what, cadence, task, existing);
    if matches!(choice, CheckIn::Keep) && presets.iter().any(|(time, texts)| when == *time && texts.contains(&what)) {
        CheckIn::Fill
    } else {
        choice
    }
}

#[cfg(test)]
mod preset_tests {
    use super::*;

    #[test]
    fn only_a_complete_unedited_preset_can_be_switched() {
        let choose = |when, what, saved| choose_preset(when, what, "files", "inspect", saved,
            [("4h", ["summary", "translated"]), ("files", ["inspect", "translated inspection"])]);
        assert_eq!(choose("4h", "translated", None), CheckIn::Fill);
        assert_eq!(choose("4h", "summary", Some(3)), CheckIn::Existing(3));
        assert_eq!(choose("files", "inspect", None), CheckIn::Review);
        assert_eq!(choose("daily", "summary", None), CheckIn::Keep);
        assert_eq!(choose("4h", "summary ", None), CheckIn::Keep);
        assert_eq!(choose("4h", "custom", None), CheckIn::Keep);
    }
}
