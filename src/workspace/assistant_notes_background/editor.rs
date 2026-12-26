//! Draft changes never overwrite a person's task or silently normalize a file pattern.
pub(super) const FOUR_HOURS: &str = "every 4h";
pub(super) const DAILY: &str = "daily 09:00";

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
