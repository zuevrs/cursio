//! The fence of a block of code in a text of Markdown: which line opens one and which line shuts it. The window cuts an answer into blocks by this rule (`chat_ui::code_blocks`), and what
//! is copied (`chat_msgs::plain_of`) and what is exported (`chat::export`) read the same lines, so that the three say the same thing about where a block of code begins and ends. It is
//! in no window-only module so that the headless build, which exports, reads it too.

/// A line that opens a fence: the mark it is made of, how many of it, and what follows it on the line (the words about the language).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Open<'a> {
    pub mark: char,
    pub size: usize,
    pub rest: &'a str,
}

/// The fence that `line` opens: three or more backticks or tildes, with spaces before them (and only spaces: a tab or another kind of blank in front makes it no fence). A fence of backticks has
/// no backtick in what it says of the language, which would be a span of code on a line and not a fence.
pub fn open(line: &str) -> Option<Open<'_>> {
    let line = line.trim_start_matches(' ');
    let mark = line.chars().next().filter(|ch| matches!(ch, '`' | '~'))?;
    // The marks are one byte each.
    let size = line.bytes().take_while(|byte| *byte == mark as u8).count();
    if size < 3 {
        return None;
    }
    let rest = &line[size..];
    if mark == '`' && rest.contains('`') {
        return None;
    }
    Some(Open { mark, size, rest })
}

/// Whether `line` shuts the fence of `size` marks of `mark`: the same mark, at least as many, and nothing after it but blanks (and blanks before it, of any kind).
pub fn closes(line: &str, mark: char, size: usize) -> bool {
    let line = line.trim();
    !line.is_empty() && line.len() >= size && line.chars().all(|ch| ch == mark)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fence_is_three_marks_with_spaces_before_them_and_no_other_blank() {
        assert_eq!(open("```rust"), Some(Open { mark: '`', size: 3, rest: "rust" }));
        assert_eq!(open("       ~~~~ sh"), Some(Open { mark: '~', size: 4, rest: " sh" }), "spaces before it, as many as there are, as the window cuts its blocks");
        assert_eq!(open("``"), None, "two are not a fence");
        assert_eq!(open("```a`b"), None, "a backtick in the words after a fence of backticks makes it a span of code");
        assert_eq!(open("~~~a`b").map(|fence| fence.size), Some(3), "a tilde fence may have a backtick after it");
        assert_eq!(open("\t```"), None, "a tab in front of it");
        assert_eq!(open("\u{a0}```"), None, "a no-break space in front of it");
        assert_eq!(open("\u{3000}~~~"), None, "an ideographic space in front of it");
    }

    #[test]
    fn a_fence_is_shut_by_as_many_marks_of_its_own_kind_and_nothing_else() {
        assert!(closes("```", '`', 3));
        assert!(closes("\t`````  ", '`', 3), "more marks than it was opened with, and blanks of any kind round them");
        assert!(!closes("``", '`', 3), "fewer");
        assert!(!closes("~~~", '`', 3), "the other mark");
        assert!(!closes("``` rust", '`', 3), "words after it");
        assert!(!closes("", '`', 3));
    }
}
