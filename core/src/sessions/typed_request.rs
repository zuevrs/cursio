//! The words a person typed, in a message that the desktop app of Codex or its editor extension wrapped in context.
//!
//! Those two put what the model should know (the file that is open, the files that were attached, the tabs of a browser, a comment on
//! a page) in front of the request, and begin the request itself with a heading of its own: `## My request:` or
//! `## My request for Codex:`. A title that took the first line of such a message would be `# Context from my IDE setup:` for every
//! session that was begun there. Codex's own display of a message cuts at the second heading too.

/// The headings that end the context and begin what the person typed.
const REQUEST_HEADINGS: [&str; 2] = ["## My request:", "## My request for Codex:"];

/// What was typed after the last request heading of a message that begins with context, with the white space at its ends taken off.
/// None where the message does not begin with context (a heading of that name in the middle of a person's own text is text), where it
/// has no such heading, and where nothing follows it (a turn of attachments only: the message stays as it was written, so that it still
/// has a title).
///
/// The context begins with a level-one heading (`# Files mentioned by the user:`, `# Context from my IDE setup:`, `# Chrome tabs:`) or
/// with the tag of a comment on a page. The last heading is the one that counts: the selection of an editor can quote an earlier one,
/// and a message of the app that is sent from the editor has both wrappers, one inside the other. The standing instructions of a
/// project (a heading that says `instructions for` a folder) are context that Codex never takes a request out of, and may quote a heading too.
pub(super) fn typed_request(text: &str) -> Option<&str> {
    let first = text.trim_start();
    let instructions = first.lines().next().unwrap_or("").to_lowercase().contains(" instructions for ");
    let begins_with_context = (first.starts_with("# ") && !instructions) || first.starts_with("<page-comment-context");
    if !begins_with_context {
        return None;
    }
    let mut after = None;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        at += line.len();
        if REQUEST_HEADINGS.contains(&line.trim()) {
            after = Some(at);
        }
    }
    let words = text[after?..].trim();
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
mod tests {
    use super::typed_request;
    use crate::sessions::title_of;

    const DESKTOP: &str = "# Files mentioned by the user:\n\n## shot.png: /tmp/shot.png\nImage attachment: true\n\n## My request:\nFix the login retry bug\nshown in the screenshot";
    const EDITOR: &str = "# Context from my IDE setup:\n\n## Active file: src/lib.rs\n\n## Active selection of the file:\n## My request for Codex:\nquoted\n\n## Open tabs:\n- lib.rs: src/lib.rs\n\n## My request for Codex:\nFix the login retry bug";

    #[test]
    fn what_was_typed_is_what_follows_the_last_request_heading_of_a_message_that_begins_with_context() {
        assert_eq!(typed_request(DESKTOP), Some("Fix the login retry bug\nshown in the screenshot"));
        assert_eq!(typed_request(EDITOR), Some("Fix the login retry bug"), "a selection that quotes the heading is not where the request begins");
        assert_eq!(typed_request("\n# Chrome tabs:\n\n- [Docs](https://example.com/docs)\n\n## My request:\nWhy is it slow?\n"), Some("Why is it slow?"));
        assert_eq!(typed_request("<page-comment-context>\nThe header overlaps the logo\n</page-comment-context>\n## My request:\nMove it"), Some("Move it"));
        assert_eq!(typed_request("# Files mentioned by the user:\r\n\r\n## My request:\r\nFix it\r\n"), Some("Fix it"), "a line that ends as a Windows line does");
        let nested = format!("# Context from my IDE setup:\n\n## Active file: a.rs\n\n## My request for Codex:\n{DESKTOP}");
        assert_eq!(typed_request(&nested), Some("Fix the login retry bug\nshown in the screenshot"), "the wrapper of the app inside the wrapper of the editor");
    }

    #[test]
    fn a_message_that_does_not_begin_with_context_or_has_no_words_after_the_heading_is_left_as_it_was() {
        let rows: [(&str, &str); 7] = [
            ("a heading of that name in a person's own words", "Explain this template:\n# Files mentioned by the user:\n\n## My request:\nFix it"),
            ("a line that has more than the heading", "# Files mentioned by the user:\n\n## My request: fix it"),
            ("a heading that is only quoted in a line", "# Notes\n\nthe heading `## My request:` is Codex's"),
            ("no heading at all", "# Fix the login retry bug"),
            ("attachments and no words", "# Files mentioned by the user:\n\n## shot.png: /tmp/shot.png\n\n## My request:\n   \n"),
            ("the standing instructions of a project", "# Instructions for /repo\n\n<INSTRUCTIONS>\nEnd the bodies of pull requests with\n## My request:\nleaked tail\n</INSTRUCTIONS>"),
            ("what the app says of the folder", "<environment_context>\n  <cwd>/repo</cwd>\n## My request:\nleaked tail\n</environment_context>"),
        ];
        for (what, text) in rows {
            assert_eq!(typed_request(text), None, "{what}");
        }
    }

    #[test]
    fn a_session_begun_with_context_is_titled_by_the_request_and_not_by_the_context() {
        assert_eq!(title_of(DESKTOP), Some("Fix the login retry bug".to_string()));
        assert_eq!(title_of(EDITOR), Some("Fix the login retry bug".to_string()));
        assert_eq!(title_of("<page-comment-context>\nThe header overlaps the logo\n</page-comment-context>\n## My request:\nMove it"), Some("Move it".to_string()));
        // A turn of attachments only keeps the first line of what was written, and the text that is not wrapped is titled as it was.
        assert_eq!(title_of("# Files mentioned by the user:\n\n## My request:\n"), Some("# Files mentioned by the user:".to_string()));
        assert_eq!(title_of("Explain this template:\n# Files mentioned by the user:\n\n## My request:\nFix it"), Some("Explain this template:".to_string()));
    }

    #[test]
    fn the_arrow_up_brings_back_what_was_typed_and_not_the_context_before_it() {
        use crate::sessions::prompts::keep_words;
        assert_eq!(keep_words(DESKTOP).as_deref(), Some("Fix the login retry bug\nshown in the screenshot"));
        assert_eq!(keep_words(EDITOR).as_deref(), Some("Fix the login retry bug"));
        assert_eq!(keep_words("Fix the login retry bug").as_deref(), Some("Fix the login retry bug"), "words that are not wrapped come back as they were");
        assert_eq!(keep_words("# Files mentioned by the user:\n\n## My request:\n"), Some("# Files mentioned by the user:\n\n## My request:".to_string()), "a turn of attachments only is as it was");
    }
}
