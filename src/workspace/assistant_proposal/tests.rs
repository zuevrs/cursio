use super::suggestion;

#[test]
fn plain_answers_need_no_special_language() {
    for reply in ["Use short labels.", "Группировать примеры по дате.", "Create another chat"] {
        assert_eq!(suggestion(reply).as_deref(), Some(reply));
    }
    for reply in ["", "> Use short labels.", "Use tabs\nMore text", "Save the password", "Use `git status`", "“Create another chat”"] {
        assert!(suggestion(reply).is_none());
    }
}
