//! The agents that keep their session as a file of lines (omp and pi, Claude Code, Codex): what the lines say that a person changed on the agent's screen
//! (`vendors::session_picks_read::found_in_lines`). The lines here are made as the agents write them (the shapes are those of `src/sessions/` and of the
//! agents' own transcripts), with the times that they carry; `SINCE` is when the screen began.

use super::session_picks::{Found, Pick, Record};
use super::session_picks_read::found_in_lines;

/// When the screen began, as the line of a transcript names a time.
const SINCE: &str = "2026-11-09T11:00:00.000Z";

fn since() -> u64 {
    u64::try_from(crate::limits::rfc3339(SINCE).expect("a time")).expect("after 1970")
}

fn found(record: Record, rows: &[&str]) -> Found {
    found_in_lines(record, rows.join("\n").as_bytes(), true, since())
}

fn is(word: &str) -> Option<Pick> {
    Some(Pick::Is(word.to_string()))
}

fn ran(word: &str) -> Option<Pick> {
    Some(Pick::Ran(word.to_string()))
}

// ---- omp and pi ---------------------------------------------------------------------------------------------------------------------

#[test]
fn pi_says_the_model_by_its_provider_and_its_id_and_the_newest_change_after_the_screen_began_wins() {
    let rows = [
        // The Thread's own, before the screen began: not what the screen did.
        r#"{"type":"model_change","id":"a1","parentId":null,"timestamp":"2026-11-09T10:00:00.000Z","provider":"anthropic","modelId":"claude-sonnet-4-5"}"#,
        r#"{"type":"thinking_level_change","id":"a2","parentId":"a1","timestamp":"2026-11-09T10:00:01.000Z","thinkingLevel":"low"}"#,
        // On the screen: the model changed twice and the level once.
        r#"{"type":"model_change","id":"b1","parentId":"a2","timestamp":"2026-11-09T11:05:00.000Z","provider":"openai","modelId":"gpt-5.2"}"#,
        r#"{"type":"model_change","id":"b2","parentId":"b1","timestamp":"2026-11-09T11:06:00.000Z","provider":"anthropic","modelId":"claude-opus-4-5"}"#,
        r#"{"type":"thinking_level_change","id":"b3","parentId":"b2","timestamp":"2026-11-09T11:06:01.000Z","thinkingLevel":"high"}"#,
    ];
    assert_eq!(found(Record::PiLines, &rows), Found { model: is("anthropic/claude-opus-4-5"), effort: is("high"), mode: None, ..Found::default() });
}

#[test]
fn omp_says_the_model_in_one_word_and_the_level_it_was_configured_at_and_not_the_model_of_another_role() {
    let rows = [
        r#"{"type":"model_change","id":"c1","timestamp":"2026-11-09T11:02:00.000Z","model":"anthropic/claude-opus-4-5","role":"default"}"#,
        // omp keeps a model for planning and one for small things: a change of those is no pick of the Thread.
        r#"{"type":"model_change","id":"c2","timestamp":"2026-11-09T11:03:00.000Z","model":"openai/gpt-5-mini","role":"smol"}"#,
        r#"{"type":"thinking_level_change","id":"c3","timestamp":"2026-11-09T11:04:00.000Z","thinkingLevel":"high","configured":"auto"}"#,
    ];
    assert_eq!(found(Record::PiLines, &rows), Found { model: is("anthropic/claude-opus-4-5"), effort: is("auto"), mode: None, ..Found::default() }, "the level is the one that the person configured, as the chip says it");
}

#[test]
fn a_level_with_no_word_and_a_line_before_the_screen_find_nothing() {
    let rows = [
        r#"{"type":"thinking_level_change","id":"d1","timestamp":"2026-11-09T11:02:00.000Z","thinkingLevel":null}"#,
        r#"{"type":"model_change","id":"d2","timestamp":"2026-11-09T10:59:59.000Z","model":"openai/gpt-5.2","role":"default"}"#,
        // A line with no time that can be read cannot be put before or after anything.
        r#"{"type":"model_change","id":"d3","model":"openai/gpt-5.2"}"#,
        r#"{"type":"model_change","id":"d4","timestamp":"yesterday","model":"openai/gpt-5.2"}"#,
    ];
    assert_eq!(found(Record::PiLines, &rows), Found::default());
}

// ---- Claude Code --------------------------------------------------------------------------------------------------------------------

const SLASH: &str = r#"<command-name>/model</command-name>\n            <command-message>model</command-message>\n            <command-args>opus</command-args>"#;

#[test]
fn claude_says_what_a_slash_command_set_and_the_model_and_the_mode_that_a_turn_ran_with() {
    let typed_model = format!(r#"{{"type":"user","timestamp":"2026-11-09T11:03:00.000Z","message":{{"role":"user","content":"{SLASH}"}}}}"#);
    let rows = [
        // A turn of the Thread, before the screen began.
        r#"{"type":"assistant","timestamp":"2026-11-09T10:30:00.000Z","message":{"role":"assistant","model":"claude-sonnet-4-5-20260101","content":[{"type":"text","text":"hi"}]}}"#,
        typed_model.as_str(),
        r#"{"type":"user","timestamp":"2026-11-09T11:03:30.000Z","message":{"role":"user","content":"<command-name>/effort</command-name>\n<command-args>HIGH</command-args>"}}"#,
        // A prompt after it, in plan mode, and the answer by the model that the agent ran.
        r#"{"type":"user","timestamp":"2026-11-09T11:04:00.000Z","permissionMode":"plan","message":{"role":"user","content":"what is here"}}"#,
        r#"{"type":"assistant","timestamp":"2026-11-09T11:04:05.000Z","message":{"role":"assistant","model":"claude-opus-4-5-20260101","content":[{"type":"text","text":"files"}]}}"#,
    ];
    // The reply's model is what the adapter ran with (`Ran`): the window lets it change a held pick only where it names another choice, and the typed `/model` is what the person set.
    let got = found(Record::ClaudeLines, &rows);
    assert_eq!((got.effort, got.mode), (is("high"), ran("plan")));
    assert_eq!(got.model, ran("claude-opus-4-5-20260101"), "the last thing that says a model is the reply that ran on it");
}

#[test]
fn a_typed_model_with_no_reply_after_it_is_the_pick_of_the_person() {
    let typed_model = format!(r#"{{"type":"user","timestamp":"2026-11-09T11:03:00.000Z","message":{{"role":"user","content":"{SLASH}"}}}}"#);
    assert_eq!(found(Record::ClaudeLines, &[typed_model.as_str()]).model, is("opus"));
}

#[test]
fn what_a_helper_ran_and_what_a_program_added_and_a_model_that_is_no_model_are_not_the_persons() {
    let rows = [
        r#"{"type":"assistant","isSidechain":true,"timestamp":"2026-11-09T11:03:00.000Z","message":{"role":"assistant","model":"claude-haiku-4-5","content":[]}}"#,
        r#"{"type":"assistant","timestamp":"2026-11-09T11:03:01.000Z","message":{"role":"assistant","model":"<synthetic>","content":[]}}"#,
        r#"{"type":"user","isMeta":true,"timestamp":"2026-11-09T11:03:02.000Z","permissionMode":"plan","message":{"role":"user","content":"<command-name>/model</command-name><command-args>haiku</command-args>"}}"#,
        // A `/model` that opened the picker has no word, and what the person chose in it is not in the row.
        r#"{"type":"user","timestamp":"2026-11-09T11:03:03.000Z","message":{"role":"user","content":"<command-name>/model</command-name>\n<command-args></command-args>"}}"#,
        // A command that is none of the two.
        r#"{"type":"user","timestamp":"2026-11-09T11:03:04.000Z","message":{"role":"user","content":"<command-name>/clear</command-name>\n<command-args>now</command-args>"}}"#,
    ];
    assert_eq!(found(Record::ClaudeLines, &rows), Found::default());
}

// ---- Codex --------------------------------------------------------------------------------------------------------------------------

#[test]
fn codex_says_what_a_turn_ran_with_and_what_a_change_took_effect_as() {
    let rows = [
        r#"{"timestamp":"2026-11-09T10:00:00.000Z","type":"turn_context","payload":{"cwd":"/work","model":"gpt-5.1","effort":"low","summary":"auto"}}"#,
        // A `/model` on the screen takes effect at once, with no turn.
        r#"{"timestamp":"2026-11-09T11:02:00.000Z","type":"event_msg","payload":{"type":"thread_settings_applied","thread_settings":{"model":"gpt-5.2-codex","reasoning_effort":"medium"}}}"#,
        // Then a turn: the model and the level that it ran with.
        r#"{"timestamp":"2026-11-09T11:05:00.000Z","type":"turn_context","payload":{"cwd":"/work","model":"gpt-5.2-codex","effort":"high","summary":"auto"}}"#,
        r#"{"timestamp":"2026-11-09T11:05:01.000Z","type":"event_msg","payload":{"type":"agent_message","message":"done"}}"#,
    ];
    assert_eq!(found(Record::CodexLines, &rows), Found { model: is("gpt-5.2-codex"), effort: is("high"), mode: None, ..Found::default() });
}

#[test]
fn a_codex_change_that_names_no_level_leaves_the_level_where_the_last_line_that_named_one_put_it() {
    let rows = [
        r#"{"timestamp":"2026-11-09T11:02:00.000Z","type":"turn_context","payload":{"model":"gpt-5.2-codex","effort":"high"}}"#,
        r#"{"timestamp":"2026-11-09T11:03:00.000Z","type":"event_msg","payload":{"type":"thread_settings_applied","thread_settings":{"model":"gpt-5.1"}}}"#,
    ];
    assert_eq!(found(Record::CodexLines, &rows), Found { model: is("gpt-5.1"), effort: is("high"), mode: None, ..Found::default() });
}

// ---- how the end of a file is read -------------------------------------------------------------------------------------------------

#[test]
fn the_first_line_of_a_tail_that_is_cut_is_let_go_of_and_a_whole_one_is_read() {
    let row = r#"{"type":"model_change","id":"e1","timestamp":"2026-11-09T11:02:00.000Z","model":"openai/gpt-5.2","role":"default"}"#;
    let tail = format!("{row}\n{}", row.replace("gpt-5.2", "gpt-5.3"));
    assert_eq!(found_in_lines(Record::PiLines, tail.as_bytes(), false, since()).model, is("openai/gpt-5.3"), "the first line of a tail is half a line, perhaps");
    assert_eq!(found_in_lines(Record::PiLines, tail.as_bytes(), true, since()).model, is("openai/gpt-5.3"), "and with a whole start, the newer line still wins");
    assert_eq!(found_in_lines(Record::PiLines, row.as_bytes(), false, since()), Found::default());
    assert_eq!(found_in_lines(Record::PiLines, row.as_bytes(), true, since()).model, is("openai/gpt-5.2"));
}

#[test]
fn a_line_that_is_not_json_and_a_line_that_is_too_long_are_let_go_of() {
    let long = format!(r#"{{"type":"model_change","timestamp":"2026-11-09T11:02:00.000Z","model":"x/{}"}}"#, "y".repeat(5 << 20));
    let rows = ["not json at all model_change", long.as_str(), r#"{"type":"model_change","timestamp":"2026-11-09T11:03:00.000Z","model":"openai/gpt-5.2"}"#];
    assert_eq!(found(Record::PiLines, &rows).model, is("openai/gpt-5.2"));
}
