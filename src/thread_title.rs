//! What is the name of a Thread and what only looks like one (`fix176_thread_across_agents`, t1 and t2).
//!
//! An agent that names its session does it in more than one way. Claude Code and omp say it in `session_info_update`; Codex asks its model
//! for a small object, `{"title":"Continue Claude Code handoff"}`, and the words of that object were seen in the grey line of the pane's head,
//! where the last line of an answer stands (c58_04, c58_05: the real Codex after a switch of agent). A name is not an answer: this is the one
//! place that says which text is only a name, so that the three places that make a last line (the hook that Codex runs, the end of a turn in
//! the engine, the window that is told the pane's state) ask the same rule.
//!
//! The rule never takes away what a person asked for. A person who asks for a JSON object with a `title` key gets one, and it is the answer:
//! so a text is a name only when it is nothing but the object AND the words that were asked do not speak of a title.

use serde_json::Value;

/// The title that `text` carries when it is NOTHING BUT an object of one key, `title`, whose value is a string: the object alone, with
/// spaces, new lines or a Markdown fence around it (`json`). An object inside a sentence, one with another key, a list of them and a title
/// that is not a string are answers, not names, and have none. The text is looked at as JSON is: a number that is too long, or a string with
/// a stray control character, is not an object at all.
pub fn bare_title(text: &str) -> Option<String> {
    // A text of this size is not a name: the parser is not asked to read a megabyte for it.
    if text.len() > MOST_BYTES {
        return None;
    }
    let body = unfenced(text.trim());
    if !body.starts_with('{') || !body.ends_with('}') {
        return None;
    }
    let Value::Object(object) = serde_json::from_str::<Value>(body).ok()? else {
        return None;
    };
    if object.len() != 1 {
        return None;
    }
    object.get("title")?.as_str().map(str::to_string)
}

/// The most bytes of a text that is looked at to be a name (a title is a line; the object of one is a little more).
const MOST_BYTES: usize = 4096;

/// The text inside one fence of three backticks (with a word after the first three), or the text as it is.
fn unfenced(text: &str) -> &str {
    let Some(rest) = text.strip_prefix("```") else {
        return text;
    };
    let Some(inside) = rest.trim_end().strip_suffix("```") else {
        return text;
    };
    // The word after the first three backticks (`json`) is on the first line, and is not a part of the text. A line that a Windows program ended has its carriage return after the word.
    match inside.split_once('\n') {
        Some((word, body)) if word.trim().chars().all(|ch| ch.is_ascii_alphanumeric()) => body.trim(),
        _ => text,
    }
}

/// Whether the words that were asked are a request for an object with a `title` in it: the word `title` AND a word of the thing asked for (`json`,
/// `object`, `key`, `field`, `property`, a brace). A person who asks for that means to see it, and it is the answer; a person who says `fix the title
/// bar` does not, and the naming of the session that comes after it is only a name. What the person asked is looked at in any case and in any place of
/// a longer word (`subtitle`, `JSON`), because the cost of a wrong yes is a name in the grey line, and the cost of a wrong no is a line of the head that
/// is empty (the Thread has the answer in any case).
pub fn asked_for(asked: &str) -> bool {
    let low = asked.to_ascii_lowercase();
    low.contains("title") && ["json", "object", "key", "field", "property", "{"].iter().any(|word| low.contains(word))
}

/// Whether `said` is the naming of a session and not what the agent said to what was `asked`. It is, when it is nothing but the object and one of
/// three things is so: the words that were asked do not speak of a title; or the title in it is one that the pane has already (`known`: the naming's
/// own turn is told what to say and speaks of a title too, so the words that were asked cannot tell it from an answer); or the title is the
/// naming of a pointer (`of_a_pointer`).
pub fn is_naming(said: &str, asked: &str, known: &[&str]) -> bool {
    let Some(title) = bare_title(said) else {
        return false;
    };
    !asked_for(asked) || known.iter().any(|known| !known.trim().is_empty() && known.trim() == title.trim()) || of_a_pointer(&title)
}

/// Whether a title is what an agent names its session after the pointer message alone: the pointer says `You are continuing work that was started in
/// Claude Code` and points to a handoff file, and Codex (and others) name the session `Continue Claude Code handoff` (c58_04). It is the words of the
/// pointer made into a title, never the Thread's work; a Thread that went on and has no title of its own does not take it (`Terminal::takes_title`).
/// It begins with a word of going on and speaks of a handoff: a title that does only one of them is a title. A title that is only the first letters of
/// the pointer's own message is no title either, and is told by the messages of the Thread (`handoff::is_cut_of_a_pointer`, `Terminal::takes_title`).
pub fn of_a_pointer(title: &str) -> bool {
    let low = title.trim().to_lowercase();
    let going_on = ["continue", "continuing", "resume", "resuming", "pick up", "picking up", "carry on", "carrying on"];
    let handoff = ["handoff", "hand-off", "hand off"];
    going_on.iter().any(|word| low.starts_with(word)) && handoff.iter().any(|word| low.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::hostile;

    #[test]
    fn the_object_alone_is_a_name_with_or_without_the_space_and_the_fence_around_it() {
        for text in [
            r#"{"title":"Continue Claude Code handoff"}"#,
            "  \n{\"title\": \"Continue Claude Code handoff\"}\n\n  ",
            "\t{ \"title\" :\n \"Continue Claude Code handoff\" }",
            "```json\n{\"title\":\"Continue Claude Code handoff\"}\n```",
            "```\n{\"title\":\"Continue Claude Code handoff\"}\n```\n",
        ] {
            assert_eq!(bare_title(text).as_deref(), Some("Continue Claude Code handoff"), "{text:?}");
            assert!(is_naming(text, "Continue from the brief", &[]), "{text:?}");
        }
        assert_eq!(bare_title(r#"{"title":""}"#).as_deref(), Some(""), "a name with no words is still the naming and not an answer");
    }

    #[test]
    fn the_object_in_a_fence_with_windows_line_breaks_is_a_name_as_much_as_one_with_unix_ones() {
        for text in [
            "```json\r\n{\"title\":\"Continue Claude Code handoff\"}\r\n```",
            "```\r\n{\"title\":\"Continue Claude Code handoff\"}\r\n```\r\n",
            "\r\n```json\r\n{ \"title\": \"Continue Claude Code handoff\" }\r\n```\r\n\r\n",
        ] {
            assert_eq!(bare_title(text).as_deref(), Some("Continue Claude Code handoff"), "{text:?}");
            assert!(is_naming(text, "Continue from the brief", &[]), "{text:?}");
        }
    }

    #[test]
    fn what_has_more_than_the_object_or_less_is_an_answer() {
        for text in [
            "",
            "   ",
            "391 \u{2014} PELICAN-5",
            r#"Here is the object you asked for: {"title":"X"}"#,
            r#"{"title":"X"} and that is all"#,
            r#"{"title":"X","body":"Y"}"#,
            r#"{"title":"X"}{"title":"Y"}"#,
            r#"[{"title":"X"}]"#,
            r#"{"title":7}"#,
            r#"{"title":null}"#,
            r#"{"title":{"text":"X"}}"#,
            r#"{"name":"X"}"#,
            r#"{"Title":"X"}"#,
            "{}",
            r#"{"title":"unclosed"#,
            r#"```json {"title":"X"}"#,
            "`{\"title\":\"X\"}`",
        ] {
            assert_eq!(bare_title(text), None, "{text:?}");
            assert!(!is_naming(text, "anything", &[]), "{text:?}");
        }
    }

    #[test]
    fn a_person_who_asked_for_a_title_gets_it_as_the_answer() {
        let object = r#"{"title":"Release notes"}"#;
        assert!(is_naming(object, "Work out 17 times 23", &[]), "nobody asked: it is the naming");
        for asked in [
            "Reply with a JSON object with a title key",
            "give me {\"title\": ...}",
            "Write the Title of the post as JSON",
            "an OBJECT whose only TITLE is the name of the post",
            "put the title in a field",
        ] {
            assert!(asked_for(asked), "{asked:?}");
            assert!(!is_naming(object, asked, &[]), "{asked:?} asked for it: it is the answer");
        }
        for asked in ["", "Fix the title bar", "TITLE it", "a subtitle for the page", "give me a JSON object", "what is the key to the door"] {
            assert!(!asked_for(asked), "{asked:?} is no request for an object with a title");
            assert!(is_naming(object, asked, &[]), "{asked:?}: nothing asked for it, so it is the naming");
        }
    }

    #[test]
    fn a_text_that_is_far_too_long_to_be_a_name_is_never_read_as_one() {
        let long = format!("{{\"title\":\"{}\"}}", "x".repeat(MOST_BYTES));
        assert_eq!(bare_title(&long), None);
        let spaces = format!("{}{{\"title\":\"X\"}}", " ".repeat(10 * MOST_BYTES));
        assert_eq!(bare_title(&spaces), None, "the spaces count: the text was never a line");
    }

    #[test]
    fn no_hostile_text_is_taken_for_a_name_and_none_panics() {
        for (name, text) in hostile::texts() {
            assert_eq!(bare_title(&text), None, "{name}");
            assert!(!is_naming(&text, "", &[]), "{name}");
            // The same text as the title of an object that is the whole of the text, and as the words that were asked.
            let object = serde_json::json!({ "title": text }).to_string();
            if object.len() <= MOST_BYTES {
                assert_eq!(bare_title(&object).as_deref(), Some(text.as_str()), "{name}: the object that holds it");
            }
        }
    }

    #[test]
    fn an_object_with_the_title_the_pane_has_is_the_naming_even_where_the_words_that_were_asked_speak_of_a_title() {
        let object = r#"{"title":"Release notes"}"#;
        assert!(!is_naming(object, "Write the title of the post as JSON", &[]), "nothing is known of it: it is the answer");
        assert!(!is_naming(object, "Write the title of the post as JSON", &["Parser work", ""]), "another title: it is the answer");
        assert!(is_naming(object, "Write the title of the post as JSON", &["Release notes"]), "the pane's own title");
        assert!(is_naming(object, "Write the title of the post as JSON", &[" Release notes "]), "spaces round a known title are not a difference");
        assert!(!is_naming(r#"{"title":""}"#, "Write the title of the post as JSON", &[""]), "no words are no title to know: the empty object is not matched with an empty title");
    }

    #[test]
    fn the_naming_of_a_pointer_is_a_naming_whatever_was_asked_and_a_title_of_work_is_not() {
        for title in [
            "Continue Claude Code handoff",
            "continue claude code handoff",
            "  Continuing Codex hand-off  ",
            "Resume Codex hand off",
            "Pick up the handoff from omp",
            "Carry on from the handoff",
        ] {
            assert!(of_a_pointer(title), "{title:?}");
            let object = serde_json::json!({ "title": title }).to_string();
            assert!(is_naming(&object, "give me a JSON object with a title", &[]), "{title:?}: even where a title was asked for");
        }
        for title in ["", "Refactor the parser", "Fix the handoff bug", "Continue the parser work", "handoff", "Release notes", "Handoff: continue"] {
            assert!(!of_a_pointer(title), "{title:?}");
        }
        for (name, text) in hostile::texts() {
            let _ = of_a_pointer(&text);
            assert!(!is_naming(&text, "title", &[&text]), "{name}: a text that is not the object is never a naming");
        }
    }
}
