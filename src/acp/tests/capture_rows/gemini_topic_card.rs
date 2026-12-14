//! What the opened card of Gemini CLI's topic call says, from what the agent really sent (`../captures/gemini-2026-12-11-edit`, calls T1 and T6): the note that its adapter writes in Markdown, said as plain lines
//! (`VendorAcpQuirks::result_without_marks`). What is held is which marks are taken out and that no word is lost with them; the lines are the agent's own.

use super::*;
use serde_json::{Value, json};

/// The note that ends the call `id` of a recording, as the agent told it.
fn note_of(name: &str, id: &str) -> String {
    steps_of(&read(name))
        .iter()
        .find_map(|step| match step {
            Step::Agent(line) if line["params"]["update"]["toolCallId"] == id && line["params"]["update"]["sessionUpdate"] == "tool_call_update" => {
                line["params"]["update"]["content"][0]["content"]["text"].as_str().map(str::to_string)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("the recording tells the end of {id} with words"))
}

/// The end of a call with these blocks of content, as Gemini CLI tells it.
fn ended(status: &str, blocks: Value) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": "T1", "status": status, "kind": "think", "content": blocks})
}

/// What the card of Gemini CLI makes of the words that end a call (one block, as the agent tells it), where it makes anything of them.
fn said(words: &str) -> Option<String> {
    let update = ended("completed", json!([{"type": "content", "content": {"type": "text", "text": words}}]));
    VendorId::Gemini.spec().acp_quirks.result_without_marks(&update).map(|made| made["content"][0]["content"]["text"].as_str().expect("the block still has words").to_string())
}

/// The words of a text with every mark and space between them gone: what a mend that takes marks out must not lose.
fn words_of(text: &str) -> Vec<&str> {
    text.split(|ch: char| !ch.is_alphanumeric()).filter(|word| !word.is_empty()).collect()
}

#[test]
fn the_note_of_the_topic_call_is_said_as_plain_lines_and_no_word_of_the_agent_is_lost() {
    for id in ["T1", "T6"] {
        let note = note_of("gemini-2026-12-11-edit", id);
        let plain = said(&note).unwrap_or_else(|| panic!("{id}: the note of a topic is said as lines"));
        let lines: Vec<&str> = plain.lines().collect();
        // The intent is a line that says `Intent:` and what the agent said it was, and the summary is the lines that the agent put under its label.
        let intent = note.lines().find_map(|line| line.strip_prefix("> **Intent:** ")).expect("the note has its intent");
        assert!(lines.contains(&format!("Intent: {intent}").as_str()), "{id}: {plain}");
        let at = lines.iter().position(|line| *line == "Summary:").unwrap_or_else(|| panic!("{id}: the label stands on a line of its own: {plain}"));
        let summary: Vec<&str> = note.lines().skip_while(|line| *line != "**Summary:**").skip(1).take_while(|line| !line.trim().is_empty()).collect();
        assert_eq!(&lines[at + 1..at + 1 + summary.len()], summary.as_slice(), "{id}: {plain}");
        // No mark of the Markdown is left, and the only word that goes with the marks is the name in the tag of the quote.
        for line in &lines {
            assert!(!line.contains("**") && !line.starts_with('#') && !line.starts_with('>') && !line.contains("[!"), "{id}: {line}");
        }
        let mut told = words_of(&note);
        told.retain(|word| *word != "STRATEGY");
        assert_eq!(words_of(&plain), told, "{id}");
    }
}

#[test]
fn the_marks_of_markdown_are_taken_out_of_a_note_and_nothing_else_is() {
    for (note, plain) in [
        // A list keeps its own marks, and the bold words in it lose theirs.
        ("## Topic: **Plan**\n\n**Summary:**\n- first **item**\n* second\n1. third", "Topic: Plan\n\nSummary:\n- first item\n* second\n1. third"),
        // A quote loses its marks, the line that is only the tag of its kind is no words, a quote in a quote loses both, and a quote line with nothing in it is a blank line.
        ("## Topic: **Plan**\n\n> [!NOTE]\n> **Intent:** Go.\n> > deeper\n>\n> last", "Topic: Plan\n\nIntent: Go.\ndeeper\n\nlast"),
        // A `>` that is not the first mark of its line is the agent's; so is a tag that stands in no quote.
        ("## Topic: **Plan**\n> a > b\n[!NOTE]", "Topic: Plan\na > b\n[!NOTE]"),
        // A bold mark that is never closed is text, and so are the words after it; so are a pair with nothing between its marks and a lone `*`.
        ("## Topic: **Plan**\n**Summary: open\nTwo **bold** and **open\n**** and 2 * 3 ** 4", "Topic: Plan\n**Summary: open\nTwo bold and **open\n**** and 2 * 3 ** 4"),
        // Bold and italic together keep the italic marks.
        ("## Topic: **Plan**\n***both***", "Topic: Plan\n*both*"),
        // The marks of a heading go where they are a heading's; a `#` with no space after it, and seven of them, are text.
        ("## Topic: **Plan**\n#tag\n####### seven\n### Low\ntext", "Topic: Plan\n#tag\n####### seven\nLow\ntext"),
        // A run of blank lines is one and none stands at either end.
        ("\n\n## Topic: **Plan**\n\n\n\n**Summary:**\nx\n\n\n", "Topic: Plan\n\nSummary:\nx"),
        // A topic with no bold marks, one mark of a heading, and words that are not English.
        ("# Topic: Plan\n**R\u{e9}sum\u{e9}:** fini", "Topic: Plan\nR\u{e9}sum\u{e9}: fini"),
        // A line break of Windows ends a line as well.
        ("## Topic: **Plan**\r\n\r\n**Summary:**\r\nx", "Topic: Plan\n\nSummary:\nx"),
    ] {
        assert_eq!(said(note).as_deref(), Some(plain), "{note:?}");
    }
}

#[test]
fn a_text_that_is_no_note_of_a_topic_is_left_as_it_came() {
    for note in [
        // No heading, a heading of another words, a mark that is no heading's, the heading after other lines, a quote, an indent, and nothing.
        "Topic: **Plan**",
        "## Plan\n**Summary:**\nx",
        "## Topics: **Plan**",
        "#Topic: **Plan**",
        "**Summary:**\n## Topic: **Plan**",
        "> ## Topic: **Plan**",
        "  ## Topic: **Plan**",
        "",
        "  \n \n",
    ] {
        assert_eq!(said(note), None, "{note:?}");
    }
}

#[test]
fn only_the_end_of_a_call_is_changed_and_the_blocks_that_are_no_note_stay_as_they_were() {
    let note = json!({"type": "content", "content": {"type": "text", "text": "## Topic: **Plan**\n\n**Summary:**\nx"}});
    let other = json!({"type": "content", "content": {"type": "text", "text": "**Summary:** is what this says"}});
    let bare = json!({"type": "text", "text": "## Topic: **Plan**"});
    let card = |status: &str, blocks: Value| VendorId::Gemini.spec().acp_quirks.result_without_marks(&ended(status, blocks));
    // The note is said as lines in its block, the block next to it is left alone, and a note that stands as a bare text block is said too.
    let made = card("completed", json!([note, other])).expect("the note is said as lines");
    assert_eq!(made["content"][0]["content"]["text"], "Topic: Plan\n\nSummary:\nx");
    assert_eq!(made["content"][1], other);
    assert_eq!((made["toolCallId"].as_str(), made["status"].as_str(), made["kind"].as_str()), (Some("T1"), Some("completed"), Some("think")));
    assert_eq!(card("completed", json!([bare])).expect("a bare block")["content"][0]["text"], "Topic: Plan");
    // A call that is not over, one that failed, and one that says no note are left as they came.
    assert_eq!(card("in_progress", json!([note])), None);
    assert_eq!(card("failed", json!([note])), None);
    assert_eq!(card("completed", json!([other])), None);
    assert_eq!(card("completed", json!([])), None);
}

#[test]
fn the_opened_card_of_the_topic_call_holds_the_plain_lines_and_not_the_marks() {
    let mut rig = Rig::new(VendorId::Gemini, None);
    rig.run(&steps_of(&read("gemini-2026-12-11-edit")));
    let rows = rows_of(&rig.log);
    for id in ["T1", "T6"] {
        let row = row_for(&rows, id).unwrap_or_else(|| panic!("the recording has no row {id}"));
        let lines: Vec<&str> = row.details.iter().filter_map(|detail| if let chat::Detail::Output(line) = detail { Some(line.as_str()) } else { None }).collect();
        assert!(lines.contains(&"Summary:"), "{id}: {lines:?}");
        assert!(lines.iter().any(|line| line.starts_with("Intent: ")), "{id}: {lines:?}");
        for line in &lines {
            assert!(!line.contains("**") && !line.starts_with('#') && !line.starts_with('>') && !line.contains("[!"), "{id}: {line}");
        }
    }
}
