//! How OpenCode 1 words what a command printed (1.19.5, the real runs of its shell tool): `(no output)` where the command printed nothing, and, where the tool stopped the command at its time limit, a note for the
//! model after what was printed, between the tags `<shell_metadata>` and `</shell_metadata>`. Neither is output of the command: the first is the agent's word for none, the second a sentence of the agent's own that
//! says WHY the command ended and is the only place that says so, so the row keeps its sentence and leaves the tags out. OpenCode 2 says the output as it is (2.4.5, `echo done` is `done`) and is left alone.

use serde_json::{Value, json};

/// The words that OpenCode 1 says in the place of the output of a command that printed nothing.
const NOTHING: &str = "(no output)";
/// The tags that it puts round the note that the tool stopped the command at its time limit.
const OPEN: &str = "<shell_metadata>";
const CLOSE: &str = "</shell_metadata>";

/// What a command printed where `said` is how OpenCode 1 worded it, as a person reads it: nothing for `(no output)`, and where a note in the tags ends the words, what came before it and the note's sentence after
/// it, with no tags (and with nothing before it where that was `(no output)`). `None` where the words are not of one of these two shapes: the tags are the end of the words, once, and hold a sentence.
fn printed_by(said: &str) -> Option<String> {
    if said.trim() == NOTHING {
        return Some(String::new());
    }
    let at = said.rfind(OPEN)?;
    let note = said[at + OPEN.len()..].trim_end().strip_suffix(CLOSE)?.trim();
    if note.is_empty() || note.contains(OPEN) || note.contains(CLOSE) {
        return None;
    }
    let before = said[..at].trim_end();
    Some(if before.is_empty() || before == NOTHING { note.to_string() } else { format!("{before}\n\n{note}") })
}

fn words_of(block: &Value) -> Option<&str> {
    match block.get("type").and_then(Value::as_str) {
        Some("content") => block.get("content").and_then(|inner| inner.get("text")).and_then(Value::as_str),
        Some("text") => block.get("text").and_then(Value::as_str),
        _ => None,
    }
}

/// The blocks that a command's call shows and the code that it ended with, for the result of OpenCode 1's shell tool (`rawOutput` is `{output, metadata: {output, exit, truncated}}`, the output said twice, `exit`
/// null where the command was stopped), where it has one of the two shapes of `printed_by`. `None` for every other result, which is shown as the agent said it: a result whose `metadata` has no `exit` or says
/// another output than `output`, and `content` that holds other words than the output.
pub(super) fn shown(content: &[Value], raw: &Value) -> Option<(Vec<Value>, Option<i32>)> {
    let said = raw.get("output")?.as_str()?;
    let metadata = raw.get("metadata")?.as_object()?;
    if metadata.get("output").and_then(Value::as_str) != Some(said) || !metadata.contains_key("exit") {
        return None;
    }
    if content.iter().any(|block| words_of(block).is_some_and(|words| words != said)) {
        return None;
    }
    let printed = printed_by(said)?;
    let mut kept: Vec<Value> = content.iter().filter(|block| words_of(block).is_none()).cloned().collect();
    if !printed.trim().is_empty() {
        kept.push(json!({"type": "content", "content": {"type": "text", "text": printed}}));
    }
    let code = metadata.get("exit").and_then(Value::as_i64).and_then(|code| i32::try_from(code).ok());
    Some((kept, code))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of the real 1.19.5 for a command that its tool stopped at the limit (`sleep 241` with a limit of a second), which printed nothing.
    const STOPPED: &str = "(no output)\n\n<shell_metadata>\nshell tool terminated command after exceeding timeout 1000 ms. If this command is expected to take longer and is not waiting for interactive input, retry with a larger timeout value in milliseconds.\n</shell_metadata>";
    const SENTENCE: &str = "shell tool terminated command after exceeding timeout 1000 ms. If this command is expected to take longer and is not waiting for interactive input, retry with a larger timeout value in milliseconds.";

    fn block(words: &str) -> Value {
        json!({"type": "content", "content": {"type": "text", "text": words}})
    }

    /// The result as the program says it: the output in `content` and twice in `rawOutput`, and the code (`null` where the command was stopped).
    fn result(said: &str, code: Value) -> (Vec<Value>, Value) {
        (vec![block(said)], json!({"output": said, "metadata": {"output": said, "exit": code, "truncated": false}}))
    }

    fn shown_of(said: &str, code: Value) -> Option<(Vec<Value>, Option<i32>)> {
        let (content, raw) = result(said, code);
        shown(&content, &raw)
    }

    #[test]
    fn a_command_that_printed_nothing_has_no_output_and_keeps_its_code() {
        // The real run of 1.19.5: `nohup sleep 241 ... & disown` and `sleep 97`, both ended with 0 and the words for none.
        assert_eq!(shown_of("(no output)", json!(0)), Some((Vec::new(), Some(0))));
        assert_eq!(shown_of("(no output)\n", json!(2)), Some((Vec::new(), Some(2))));
    }

    #[test]
    fn a_command_that_the_tool_stopped_says_the_sentence_of_the_note_and_not_the_tags_round_it() {
        // The real words: no output, then the note. The code is null, as the program said it.
        assert_eq!(shown_of(STOPPED, json!(null)), Some((vec![block(SENTENCE)], None)));
        // What the command printed before it was stopped comes first, a blank line apart from the sentence.
        let said = format!("compiling a\ncompiling b\n\n{OPEN}\n{SENTENCE}\n{CLOSE}");
        assert_eq!(shown_of(&said, json!(null)), Some((vec![block(&format!("compiling a\ncompiling b\n\n{SENTENCE}"))], None)));
        // Blanks round the note do not matter.
        let said = format!("{OPEN}\n\n  {SENTENCE}  \n\n{CLOSE}\n");
        assert_eq!(shown_of(&said, json!(null)), Some((vec![block(SENTENCE)], None)));
    }

    #[test]
    fn what_a_command_printed_is_left_alone_even_where_it_looks_like_the_words_of_the_program() {
        for said in [
            "oc-boom\n",
            "(no output) but it did\n",
            "the words are (no output)",
            "",
            " ",
            // A note that is not at the end, not closed, empty, or one that closes twice.
            "<shell_metadata>\nnote\n</shell_metadata>\nand it printed on",
            "<shell_metadata>\nnote",
            "<shell_metadata>\n</shell_metadata>",
            "<shell_metadata>\n   \n</shell_metadata>",
            "<shell_metadata>\none\n</shell_metadata>\ntwo\n</shell_metadata>",
            "</shell_metadata>",
        ] {
            assert_eq!(shown_of(said, json!(0)), None, "{said:?}");
        }
        // The tag among what the command printed is output like any other; the note is the last one.
        let said = format!("{OPEN}\nprinted by the command\n\n{OPEN}\n{SENTENCE}\n{CLOSE}");
        assert_eq!(shown_of(&said, json!(null)), Some((vec![block(&format!("{OPEN}\nprinted by the command\n\n{SENTENCE}"))], None)));
    }

    #[test]
    fn a_result_that_is_not_the_shape_of_the_1_line_is_left_alone() {
        let (content, raw) = result(STOPPED, json!(null));
        assert!(shown(&content, &raw).is_some());
        // No `exit` key (OpenCode 2 has one and no output beside it), another output in the metadata, an output that is not text, no metadata, and words in `content` that are not the output.
        let no_exit = json!({"output": STOPPED, "metadata": {"output": STOPPED, "truncated": false}});
        let another = json!({"output": STOPPED, "metadata": {"output": "(no output)", "exit": null}});
        let not_text = json!({"output": 7, "metadata": {"output": 7, "exit": null}});
        let bare = json!({"output": STOPPED});
        let two = json!({"metadata": {"status": "completed", "truncated": false, "exit": 0}});
        for raw in [no_exit, another, not_text, bare, two, json!("(no output)"), json!(null)] {
            assert_eq!(shown(&content, &raw), None, "{raw}");
        }
        assert_eq!(shown(&[block("something else")], &raw), None);
        assert_eq!(shown(&[block(STOPPED), block("a second block of words")], &raw), None);
    }

    #[test]
    fn the_blocks_that_are_no_words_stay_and_a_code_that_is_no_whole_number_is_none() {
        let (_, raw) = result("(no output)", json!(0));
        let picture = json!({"type": "image", "data": "AAAA", "mimeType": "image/png"});
        assert_eq!(shown(&[picture.clone(), block("(no output)")], &raw), Some((vec![picture], Some(0))));
        for code in [json!(2.5), json!("2"), json!(1e12), json!(true)] {
            assert_eq!(shown_of("(no output)", code.clone()), Some((Vec::new(), None)), "{code}");
        }
    }
}
