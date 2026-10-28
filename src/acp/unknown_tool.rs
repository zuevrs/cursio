//! A tool that the agent has not got (build88 h7). An agent that is asked to call a tool it does not have answers with the two words `unknown tool`
//! (dsh does, and it did for `ask_user_question` before Cursio gave it one). A Thread that is gone back to may hold a history that names a tool the
//! agent no longer has, and the model calls it again; the row then ends with those two words, which tell a person nothing of what is wrong. The row
//! is given ONE more line, in its own quiet output (a dim line under the two words, as everything a tool printed): which tool it was, and that the
//! agent does not have it now. Nothing else a tool prints is touched, no call that was answered some other way gets the line, and a call that the
//! agent only replays from the session's past does not either (the engine asks, `window_draws`): it ended so then, and the tool may be there now.

use super::Detail;

/// The most letters of a tool's name that the line says: a name is a word or two, and one that is longer is a stranger's text.
const MOST_NAME: usize = 64;

/// What the line says, when what a tool printed is `unknown tool` and nothing else (a full stop and capital letters do not matter, and the
/// name may come after a colon: `Unknown tool: pane_list`). `called` is the name that the agent called the tool by, for an answer that does not
/// say which. None for any other output, and for a row that has the line already.
pub(super) fn not_a_tool_now(details: &[Detail], called: &str) -> Option<String> {
    let mut lines = details.iter().filter_map(|detail| match detail {
        Detail::Output(text) => Some(text.trim()),
        _ => None,
    });
    let said = lines.next()?.trim_end_matches('.');
    if lines.any(|line| !line.is_empty()) {
        return None;
    }
    let rest = said.get(UNKNOWN.len()..).filter(|_| said.get(..UNKNOWN.len()).is_some_and(|head| head.eq_ignore_ascii_case(UNKNOWN)))?;
    let named = match rest.strip_prefix(':').or_else(|| rest.strip_prefix(' ')) {
        Some(name) => name.trim(),
        None if rest.is_empty() => "",
        None => return None,
    };
    let name = if named.is_empty() || named.contains(char::is_whitespace) { called.trim() } else { named };
    if name.is_empty() || name.chars().any(char::is_control) {
        return None;
    }
    Some(format!("`{}` is not a tool of this agent now", crate::graphemes::head(name, MOST_NAME)))
}

const UNKNOWN: &str = "unknown tool";

#[cfg(test)]
mod tests {
    use super::*;

    fn printed(lines: &[&str]) -> Vec<Detail> {
        lines.iter().map(|line| Detail::Output(line.to_string())).collect()
    }

    #[test]
    fn the_two_words_alone_are_the_tool_that_was_called_not_being_there() {
        for said in ["unknown tool", "Unknown tool", "UNKNOWN TOOL.", "  unknown tool \n"] {
            assert_eq!(not_a_tool_now(&printed(&[said]), "ask_user_question").as_deref(), Some("`ask_user_question` is not a tool of this agent now"), "{said:?}");
        }
    }

    #[test]
    fn a_name_that_the_answer_gives_is_the_one_that_is_said() {
        assert_eq!(not_a_tool_now(&printed(&["Unknown tool: pane_list"]), "other").as_deref(), Some("`pane_list` is not a tool of this agent now"));
        assert_eq!(not_a_tool_now(&printed(&["unknown tool pane_list"]), "other").as_deref(), Some("`pane_list` is not a tool of this agent now"));
        // More words after the colon are not a name: the one the agent called is.
        assert_eq!(not_a_tool_now(&printed(&["unknown tool: no such thing here"]), "pane_list").as_deref(), Some("`pane_list` is not a tool of this agent now"));
    }

    #[test]
    fn anything_else_a_tool_prints_is_left_as_it_is() {
        for lines in [
            &["done"][..],
            &[],
            &[""],
            &["unknown tools are listed with `tools`"],
            &["unknown toolbox"],
            &["unknown tool", "and a second line"],
            &["unknown tool: x", "unknown tool: x"],
            &["the unknown tool"],
            &["error: unknown tool"],
        ] {
            assert_eq!(not_a_tool_now(&printed(lines), "ask_user_question"), None, "{lines:?}");
        }
        // Nothing that is not an output is read as one, and a row that has no name has no line.
        assert_eq!(not_a_tool_now(&[Detail::File("unknown tool".into())], "x"), None);
        assert_eq!(not_a_tool_now(&printed(&["unknown tool"]), "  "), None);
    }

    #[test]
    fn the_name_is_cut_whole_and_never_holds_a_control_sign() {
        let long = format!("{}{}", "n".repeat(63), "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}tail");
        let said = not_a_tool_now(&printed(&["unknown tool"]), &long).expect("a line");
        assert_eq!(said, format!("`{}` is not a tool of this agent now", "n".repeat(63)), "a family of emoji is not cut in its middle");
        assert_eq!(not_a_tool_now(&printed(&["unknown tool"]), "a\u{1b}[2Jb"), None);
    }

    #[test]
    fn a_row_that_has_the_line_is_not_given_it_twice() {
        let mut details = printed(&["unknown tool"]);
        let said = not_a_tool_now(&details, "ask_user_question").expect("a line");
        details.push(Detail::Output(said));
        assert_eq!(not_a_tool_now(&details, "ask_user_question"), None);
    }
}
