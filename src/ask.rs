//! Asking an agent about what is on the screen: the text that was selected is
//! put on the line of the agent, for the person to add the question to and
//! send. This is how that text is made ready: nothing in it can act as a
//! command, a block of lines is told from the question that follows it, and
//! a great deal of it is cut down.

/// The most of a selection that is put on a line: a whole build log is more
/// than an agent should be handed as one paste, and more than a person would
/// notice was cut.
pub const LIMIT: usize = 12_000;

/// What a person asks an agent about. The three ways in (the bar over a
/// selection, the menu's row with its keys, the chip of a failed command) all
/// come to one of these, and [`text_for`] is the one place that makes the words
/// that go on the agent's line from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matter<'a> {
    /// What was selected on a screen.
    Selection(&'a str),
    /// A command that failed: what it was, how it ended, where it ran, and what it printed last.
    Failed { command: &'a str, exit_code: i32, folder: Option<&'a str>, output: Option<&'a str> },
}

/// The words that go on the agent's line for `matter`; nothing when there is nothing in it that can be read.
///
/// What was selected goes as [`for_agent`] makes it and nothing is put before it: the person writes the question, and
/// a screen's words are all there is of the screen. A failed command goes as `cmdblocks::format_diagnostic_for_agent`
/// words it. The clipboard has no part in it: whatever is on it stays.
pub fn text_for(matter: Matter<'_>) -> Option<String> {
    match matter {
        Matter::Selection(selected) => for_agent(selected),
        Matter::Failed { command, exit_code, folder, output } => {
            Some(crate::cmdblocks::format_diagnostic_for_agent(command, exit_code, folder, output))
        }
    }
}

/// What is put on the agent's line for this selection; nothing when nothing
/// that can be read was selected.
///
/// A word or a line goes as it is. Lines go as a block, in a fence the agent
/// reads as one thing, with the end of the fence on a line of its own, so that
/// the question is typed after it and not in it.
pub fn for_agent(selected: &str) -> Option<String> {
    let mut lines: Vec<String> = selected
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|line| {
            line.chars()
                .filter(|c| *c == '\t' || !c.is_control())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect();
    // All the blank lines at the head go in one move: taken one by one, each takes the rest of the lines a place forward.
    let blank = lines.iter().take_while(|line| line.trim().is_empty()).count();
    lines.drain(..blank);
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        return None;
    }
    let left_out = cut(&mut lines);
    let mut text = lines.join("\n");
    if left_out > 0 {
        text.push_str(&format!("\n[\u{2026} {left_out} more line{} left out]", if left_out == 1 { "" } else { "s" }));
    }
    if lines.len() == 1 && left_out == 0 {
        return Some(text.trim_start().to_string());
    }
    // A fence longer than any run of backticks inside, so that the text
    // cannot end it.
    let longest = text
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or(0);
    let fence = "`".repeat((longest + 1).max(3));
    Some(format!("{fence}\n{text}\n{fence}\n"))
}

/// Takes lines off the end until what is left is no more than [`LIMIT`]
/// characters; how many were taken. A single line that is more than that is
/// cut where it is.
fn cut(lines: &mut Vec<String>) -> usize {
    let mut total: usize = lines.iter().map(|line| line.chars().count() + 1).sum();
    let mut taken = 0;
    while total > LIMIT && lines.len() > 1 {
        if let Some(line) = lines.pop() {
            total -= line.chars().count() + 1;
            taken += 1;
        }
    }
    if total > LIMIT
        && let Some(line) = lines.first_mut()
    {
        *line = crate::graphemes::head(line.as_str(), LIMIT).to_string() + "\u{2026}";
    }
    taken
}

/// What the person is told when there was nothing to take.
pub const NOTHING_SELECTED: &str = "Nothing is selected: select some text first, then ask.";

/// What the person is told when the pane of the agent does not keep pasted
/// lines in one piece.
pub const NOT_KEPT: &str = "The pane of that agent does not keep pasted text in one piece: the lines would run there as commands.";

/// What the person is told when there is no agent to take it.
pub const NO_AGENT: &str = "There is no agent to ask: start one in a tab, then ask again.";

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod long_selection_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_or_a_line_goes_as_it_is() {
        assert_eq!(for_agent("ENOENT").as_deref(), Some("ENOENT"));
        assert_eq!(for_agent("  error[E0382]: borrow of moved value  \n").as_deref(), Some("error[E0382]: borrow of moved value"));
    }

    #[test]
    fn nothing_that_can_be_read_is_nothing() {
        assert_eq!(for_agent(""), None);
        assert_eq!(for_agent("  \n\t\n   "), None);
        assert_eq!(for_agent("\u{7}\u{0}\u{1b}"), None);
    }

    #[test]
    fn lines_go_as_a_block_that_ends_on_a_line_of_its_own() {
        let text = for_agent("error: could not compile `app`\n  --> src/main.rs:3:5\n").unwrap();
        assert_eq!(text, "```\nerror: could not compile `app`\n  --> src/main.rs:3:5\n```\n");
        assert!(text.ends_with("```\n"), "the question is typed after the fence, on a line of its own");
    }

    #[test]
    fn a_block_with_a_fence_inside_has_a_longer_one() {
        let text = for_agent("a\n```\nb\n```\nc").unwrap();
        assert!(text.starts_with("````\n"), "{text:?}");
        assert!(text.ends_with("\n````\n"), "{text:?}");
    }

    #[test]
    fn blank_lines_at_the_ends_and_the_ends_of_lines_are_dropped() {
        let text = for_agent("\n\none   \n\ntwo\t \n\n").unwrap();
        assert_eq!(text, "```\none\n\ntwo\n```\n");
    }

    #[test]
    fn what_is_not_text_is_left_out_and_cannot_end_a_paste() {
        let text = for_agent("a\u{1b}[201~b\nc\u{0}d").unwrap();
        assert!(!text.contains('\u{1b}') && !text.contains('\u{0}'), "{text:?}");
        assert_eq!(text, "```\na[201~b\ncd\n```\n");
    }

    #[test]
    fn what_is_too_much_is_cut_at_a_line_and_says_so() {
        let many: String = (0..2000).map(|n| format!("line number {n}\n")).collect();
        let text = for_agent(&many).unwrap();
        assert!(text.chars().count() < LIMIT + 200, "{}", text.chars().count());
        assert!(text.contains("line number 0\n"));
        assert!(!text.contains("line number 1999\n"));
        assert!(text.contains(" more lines left out]\n```\n"), "{}", &text[text.len() - 60..]);
    }

    #[test]
    fn one_line_that_is_too_long_is_cut_where_it_is() {
        let long = "x".repeat(LIMIT * 2);
        let text = for_agent(&long).unwrap();
        assert!(text.chars().count() <= LIMIT + 8, "{}", text.chars().count());
        assert!(text.contains('\u{2026}'));
    }

    #[test]
    fn the_words_that_go_on_the_line_are_the_selection_as_it_is_and_the_failed_command_as_its_block_says() {
        let failed = |output| Matter::Failed { command: "cargo test", exit_code: 101, folder: Some("/work/app"), output };
        let cases: [(Matter, Option<&str>); 8] = [
            // A word or a line, a block of lines: as `for_agent` makes them, with nothing before them (no "Fix this terminal error:").
            (Matter::Selection("ENOENT"), Some("ENOENT")),
            (Matter::Selection("error[E0308]: mismatched types\n"), Some("error[E0308]: mismatched types")),
            (Matter::Selection("a\nb\n"), Some("```\na\nb\n```\n")),
            (Matter::Selection("error: boom\n  --> src/main.rs:3:5"), Some("```\nerror: boom\n  --> src/main.rs:3:5\n```\n")),
            // Nothing that can be read is nothing.
            (Matter::Selection("  \n\t\n"), None),
            // A failed command: the words of its block, the folder before the exit code, the output in a fence.
            (
                failed(Some("error: boom\n")),
                Some("Fix this failed terminal command:\n- Command: `cargo test`\n- Folder: `/work/app`\n- Exit code: 101\n\nOutput (last 60 lines / 4 KB):\n```\nerror: boom\n```"),
            ),
            (failed(None), Some("Fix this failed terminal command:\n- Command: `cargo test`\n- Folder: `/work/app`\n- Exit code: 101\n")),
            (
                Matter::Failed { command: "  ", exit_code: 2, folder: None, output: Some("  \n") },
                Some("Fix this failed terminal command:\n- Command: `(unknown)`\n- Exit code: 2\n"),
            ),
        ];
        for (matter, want) in cases {
            assert_eq!(text_for(matter).as_deref(), want, "{matter:?}");
        }
    }

    #[test]
    fn a_selection_is_made_the_same_whatever_door_it_came_through() {
        // The bar over the selection, the row of the menu and its keys all ask for this, and for nothing else.
        for selected in ["ENOENT", "one\ntwo\n", "a\n```\nb\n```\nc", &"x".repeat(LIMIT * 2)] {
            assert_eq!(text_for(Matter::Selection(selected)), for_agent(selected), "{selected:?}");
        }
        let wrapper = text_for(Matter::Selection("error[E0308]: mismatched types")).unwrap();
        assert!(!wrapper.contains("Fix this terminal error"), "{wrapper:?}");
    }
}
