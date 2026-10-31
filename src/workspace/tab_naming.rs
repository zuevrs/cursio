//! Who gave a tab its name, for the one place where it matters: a program that names its own pane (`cursio name`, which an agent runs
//! when the person turned on `agents_name_tabs`) must never take the place of a name that somebody else wrote.
//!
//! A tab's name is the person's by design (`Tab::name`: the strip's Rename tab, a Task's name, the Sessions card). The server's word
//! for a pane (`News::Named`) was written into it unconditionally, so `cursio name 3 build` from an agent replaced what a person had
//! typed. The window does not keep who typed a name; it keeps what the server last said of each pane (`PaneEntry::own_name`), and a tab
//! that shows exactly that is named by the program, any other name is somebody's own. The one name this cannot tell apart is a
//! person's that is word for word what the program had said before: it is read as the program's, and the program may name it again.

/// The name a tab has after the server said that its only pane is now called `news` (`None` for a name taken away).
///
/// `current` is what the tab shows now, and `by_program` what the server last said of the pane before this (the pane's `own_name`).
/// A tab with no name takes the program's. A tab that shows the program's last word follows the program, so an agent that names the
/// work and names it again when the task changes is heard each time, and a name that was taken away takes it from the tab. A tab
/// that shows anything else keeps it: a person typed it (or a Task was made with it), and no program is let to write over it, nor to
/// take it away.
pub(super) fn after_program_named(current: Option<&str>, by_program: Option<&str>, news: Option<&str>) -> Option<String> {
    match crate::tabs::non_empty(current) {
        // `by_program` is kept trimmed (`PaneEntry::own_name`), so the tab's name is read the same way before it is compared.
        Some(shown) if by_program != Some(shown) => current.map(str::to_string),
        _ => news.map(str::to_string),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_with_no_name_takes_what_the_program_says_and_goes_without_when_it_is_taken_away() {
        assert_eq!(after_program_named(None, None, Some("fix-login")), Some("fix-login".to_string()));
        assert_eq!(after_program_named(None, Some("fix-login"), None), None);
    }

    #[test]
    fn a_tab_that_shows_the_programs_own_last_word_follows_the_program() {
        assert_eq!(after_program_named(Some("fix-login"), Some("fix-login"), Some("fix-login-form")), Some("fix-login-form".to_string()));
        assert_eq!(after_program_named(Some("fix-login"), Some("fix-login"), None), None, "a name taken away is taken from the tab too");
    }

    #[test]
    fn a_name_that_is_not_the_programs_is_kept_whatever_the_program_says_and_a_name_taken_away_does_not_take_it() {
        // Typed in the strip, or a Task's name, before the program said anything of the pane.
        assert_eq!(after_program_named(Some("my own"), None, Some("fix-login")), Some("my own".to_string()));
        // Typed over what the program had said.
        assert_eq!(after_program_named(Some("my own"), Some("fix-login"), Some("fix-login-form")), Some("my own".to_string()));
        assert_eq!(after_program_named(Some("my own"), Some("fix-login"), None), Some("my own".to_string()));
    }

    #[test]
    fn a_blank_name_is_no_name_and_the_programs_last_word_is_read_trimmed() {
        assert_eq!(after_program_named(Some("  "), None, Some("fix-login")), Some("fix-login".to_string()));
        assert_eq!(after_program_named(Some(" fix-login "), Some("fix-login"), Some("fix-login-form")), Some("fix-login-form".to_string()));
    }

    #[test]
    fn names_with_a_family_flag_accents_and_right_to_left_letters_are_kept_whole() {
        for typed in ["\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} caf\u{e9}", "\u{1f1f7}\u{1f1fa} flag", "\u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{5e2}\u{5d5}\u{5dc}\u{5dd}", "e\u{301} accent"] {
            assert_eq!(after_program_named(Some(typed), Some("fix-login"), Some("other")).as_deref(), Some(typed));
            assert_eq!(after_program_named(Some(typed), Some(typed), Some("other")), Some("other".to_string()), "the program's own word is replaced, whatever it holds");
        }
    }
}
