//! The summary that Claude Code writes where it compacted a session is a line of the role `user` that the person never typed. The preview leaves it
//! out by its flag (`isCompactSummary`), as it leaves out a helper's lines and a program's notes, and not only by the words that the summary begins
//! with: a summary in other words (a Claude Code that words it again) would show the person a message that they never wrote, in the place of the
//! last words of what they did. The lines have the keys that Claude Code writes (read from a real compacted session, names and types only: the summary's
//! `content` is one string and the line also says `isVisibleInTranscriptOnly`). Stand-in files in a scratch folder only: never the person's own homes,
//! never a real agent.

use super::*;
use crate::testkit::scratch::Scratch;
use serde_json::json;

const ROOT: &str = "/w/app";
const BEGINS: &str = "This session is being continued from a previous conversation";

fn said_by(rows: &[PreviewRow]) -> Vec<String> {
    rows.iter().map(|row| format!("{}: {}", if row.user { "user" } else { "agent" }, row.text)).collect()
}

/// A message that the person typed, as Claude Code writes it.
fn typed(text: &str) -> String {
    json!({"type": "user", "cwd": ROOT, "message": {"role": "user", "content": text}}).to_string()
}

/// What the agent answered.
fn answered(text: &str) -> String {
    json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": text}]}}).to_string()
}

/// The place where the session was cut: no message, and nothing for a preview to say.
fn boundary() -> String {
    json!({"type": "system", "subtype": "compact_boundary", "content": "Conversation compacted", "isMeta": false, "compactMetadata": {"trigger": "auto"}}).to_string()
}

/// The summary that stands in the place of what came before, with its flag, as Claude Code writes it: the text is the one string of `content`.
fn flagged(text: &str) -> String {
    json!({"type": "user", "isVisibleInTranscriptOnly": true, "isCompactSummary": true, "message": {"role": "user", "content": text}}).to_string()
}

/// The same summary with its text in a block, the other way that a line of the role `user` holds words.
fn flagged_in_a_block(text: &str) -> String {
    json!({"type": "user", "isCompactSummary": true, "message": {"role": "user", "content": [{"type": "text", "text": text}]}}).to_string()
}

/// The preview of a session of Claude Code whose file holds `lines`, found by its id in the folder of its project, as the engine finds it.
fn preview(lines: &[String]) -> Vec<String> {
    let scratch = Scratch::new("tail-compact");
    let base = scratch.create().to_path_buf();
    let homes = Homes { claude: base.join("claude"), codex: base.join("codex"), omp: base.join("omp"), pi: base.join("pi") };
    let folder = homes.claude.join("projects").join(claude_folder(Path::new(ROOT)));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("sess-1.jsonl"), format!("{}\n", lines.join("\n"))).unwrap();
    said_by(&preview_in(&homes, Product::Claude, Path::new(ROOT), "sess-1"))
}

#[test]
fn a_summary_that_the_flag_marks_is_no_row_of_the_preview_whatever_its_words_are() {
    let in_other_words = "Earlier: the build was red and the parser was mended.";
    let rows = preview(&[typed("Fix the build"), answered("On it."), boundary(), flagged(in_other_words), typed("And run the tests"), answered("Build is green.")]);
    assert_eq!(rows, ["user: Fix the build", "agent: On it.", "user: And run the tests", "agent: Build is green."], "the summary is not a message of the person");
}

#[test]
fn a_session_that_opens_with_its_summary_has_a_preview_that_begins_at_what_the_person_asked() {
    let rows = preview(&[flagged("The user was fixing the build; the parser is mended."), typed("Now run the tests"), answered("They pass.")]);
    assert_eq!(rows, ["user: Now run the tests", "agent: They pass."]);
}

#[test]
fn a_summary_whose_text_is_in_a_block_is_no_row_either() {
    let rows = preview(&[typed("Fix the build"), answered("On it."), boundary(), flagged_in_a_block("Earlier: the build was red."), typed("And run the tests")]);
    assert_eq!(rows, ["user: Fix the build", "agent: On it.", "user: And run the tests"]);
}

#[test]
fn the_summary_in_the_words_that_claude_code_writes_is_no_row_with_the_flag_or_without_it() {
    let words = format!("{BEGINS} that ran out of context. The summary below covers the earlier portion.");
    let unflagged = json!({"type": "user", "message": {"role": "user", "content": words}}).to_string();
    let rows = preview(&[typed("Fix the build"), answered("On it."), boundary(), flagged(&words), unflagged, typed("And run the tests"), answered("Build is green.")]);
    assert_eq!(rows, ["user: Fix the build", "agent: On it.", "user: And run the tests", "agent: Build is green."]);
}

#[test]
fn words_of_the_person_that_only_mention_the_summary_are_a_row_and_stay() {
    let question = format!("What does \"{BEGINS}\" mean?");
    let rows = preview(&[typed("Fix the build"), answered("On it."), boundary(), flagged("Earlier: the build was red."), typed(&question), answered("It is the summary.")]);
    assert_eq!(rows, ["user: Fix the build".to_string(), "agent: On it.".to_string(), format!("user: {question}"), "agent: It is the summary.".to_string()]);
}
