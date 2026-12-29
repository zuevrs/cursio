//! A Claude Code session that was compacted has two lines that nobody typed where it was cut: the one that marks the place (`system`, `subtype:
//! compact_boundary`) and the summary that stands in the place of what came before (`user`, `isCompactSummary: true`, in words that begin `This
//! session is being continued from a previous conversation`). Neither is a message of the person: the brief that is handed over and the search of
//! what was said leave both out, and a person who says those words in a message of their own is still heard. The lines here are made to the shape
//! that Claude Code is known to write; no compacted session of a real one was at hand to read the keys from.

use super::*;
use crate::session_index::{self, Who};
use crate::testkit::scratch::Scratch;

const BEGINS: &str = "This session is being continued from a previous conversation";

fn origin() -> Origin {
    Origin { product: "Claude Code".into(), session: Some("abc-123".into()), folder: "/work/proj".into(), branch: Some("main".into()) }
}

/// What a person says in a message of their own about the summary: these words are in the middle of a line that they typed.
fn question() -> String {
    format!("What does \"{BEGINS}\" mean?")
}

fn lines() -> Vec<String> {
    vec![
        r#"{"type":"user","cwd":"/work/proj","message":{"role":"user","content":"Fix the build"}}"#.to_string(),
        r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"On it."}]}}"#.to_string(),
        // The place of the cut.
        r#"{"type":"system","subtype":"compact_boundary","content":"Conversation compacted","isMeta":false,"compactMetadata":{"trigger":"auto","preTokens":167000}}"#
            .to_string(),
        // The summary: with its flag, and in the words that the flag stands for.
        format!(
            r#"{{"type":"user","isCompactSummary":true,"isVisibleInTranscriptOnly":true,"message":{{"role":"user","content":[{{"type":"text","text":"{BEGINS} that ran out of context. The summary below covers the earlier portion."}}]}}}}"#
        ),
        // The same words with no flag, as a Claude Code that did not write one yet wrote them.
        format!(r#"{{"type":"user","message":{{"role":"user","content":"{BEGINS} that ran out of context."}}}}"#),
        // The flag with other words: the flag is enough.
        r#"{"type":"user","isCompactSummary":true,"message":{"role":"user","content":"Earlier: the build was red and the parser was mended."}}"#.to_string(),
        r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"And run the tests"}]}}"#.to_string(),
        r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Build is green."}]}}"#.to_string(),
        format!(r#"{{"type":"user","message":{{"role":"user","content":"What does \"{BEGINS}\" mean?"}}}}"#),
    ]
}

/// The lines saved as the file of a Claude session.
fn saved(name: &str) -> (Scratch, std::path::PathBuf) {
    let root = Scratch::new(name);
    root.create();
    let file = root.join("s.jsonl");
    std::fs::write(&file, lines().join("\n")).unwrap();
    (root, file)
}

#[test]
fn the_summary_of_a_compaction_and_the_line_that_marks_it_are_not_what_the_person_asked() {
    let (_root, file) = saved("handoff-compacted");
    let brief = read_file(Product::Claude, &file, origin(), &[]).unwrap();
    assert_eq!(brief.asked, ["Fix the build".to_string(), "And run the tests".to_string(), question()]);
    assert_eq!(brief.asks, 3);
    assert_eq!(brief.goal, "Fix the build");
    assert_eq!(brief.last, "Build is green.");
}

#[test]
fn the_search_of_what_was_said_has_neither_the_summary_nor_the_line_that_marks_the_cut() {
    let (_root, file) = saved("index-compacted");
    let said = session_index::read_messages(Product::Claude, &file).unwrap();
    let said: Vec<(Who, &str)> = said.iter().map(|said| (said.who, &*said.text)).collect();
    let question = question();
    assert_eq!(
        said,
        [
            (Who::You, "Fix the build"),
            (Who::Agent, "On it."),
            (Who::You, "And run the tests"),
            (Who::Agent, "Build is green."),
            (Who::You, question.as_str()),
        ]
    );
}

#[test]
fn the_words_of_a_summary_are_added_by_a_program_wherever_they_come_from() {
    assert!(is_added(&format!("{BEGINS} that ran out of context.")));
    assert!(is_added(&format!("\n  {BEGINS}")));
    assert!(!is_added(&question()));
    assert!(!is_added("This session is a good one"));
}

#[test]
fn a_line_that_says_it_is_not_said_is_one_of_the_three_flags_and_nothing_else() {
    let flagged = |key: &str, value: bool| serde_json::json!({ "type": "user", key: value });
    for key in ["isSidechain", "isMeta", "isCompactSummary"] {
        assert!(is_unsaid(&flagged(key, true)), "{key}");
        assert!(!is_unsaid(&flagged(key, false)), "{key}");
    }
    assert!(!is_unsaid(&serde_json::json!({ "type": "user" })));
    assert!(!is_unsaid(&serde_json::json!({ "type": "system", "subtype": "compact_boundary" })));
}
