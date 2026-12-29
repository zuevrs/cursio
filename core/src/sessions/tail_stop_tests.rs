//! b778: a stop that an agent wrote into its own session file is no message of the person, in the preview as it is in the replay. Where the person
//! stopped Claude Code it keeps `[Request interrupted by user]` (or `... for tool use`) as a line of the role `user`; fix183 (b725) left it out of the
//! replay (`acp::transcript`), but the rows that `cursio acp --resume` tells at once from the file (this reader, shown while the agent comes up and
//! then replaced whole by the replay) still carried it, so a Thread that went back to the session showed the person a message that he never typed
//! for the 0.1 to 3 seconds in between. The same table follows what Codex and omp write when a turn is stopped. Stand-in files in a scratch
//! folder only: never the person's own homes, never a real agent.

use super::*;
use crate::testkit::scratch::Scratch;
use serde_json::json;

const ROOT: &str = "/w/app";
const STOP: &str = "[Request interrupted by user]";
const STOP_FOR_TOOL: &str = "[Request interrupted by user for tool use]";

fn said_by(rows: &[PreviewRow]) -> Vec<String> {
    rows.iter().map(|row| format!("{}: {}", if row.user { "user" } else { "agent" }, row.text)).collect()
}

/// A line of Claude Code's file where the person said `text`, as a list of parts (the shape of the stop that Claude Code writes).
fn claude_parts(text: &str) -> String {
    json!({"type": "user", "cwd": ROOT, "message": {"role": "user", "content": [{"type": "text", "text": text}]}}).to_string()
}

/// The same as a plain string (the shape of a message that a person typed).
fn claude_string(text: &str) -> String {
    json!({"type": "user", "cwd": ROOT, "message": {"role": "user", "content": text}}).to_string()
}

fn claude_said(text: &str) -> String {
    json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": text}]}}).to_string()
}

/// An answer that is only a call of a tool, and what the tool gave back as a line of the role `user` that has no words.
fn claude_tool() -> [String; 2] {
    [
        json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "sleep 90"}}]}}).to_string(),
        json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "", "is_error": true}]}}).to_string(),
    ]
}

/// The preview of a session of Claude Code whose file holds `lines`, found by its id in the folder of its project, as the engine finds it.
fn claude_preview(lines: &[String]) -> Vec<String> {
    let scratch = Scratch::new("tail-stop");
    let base = scratch.create().to_path_buf();
    let homes = Homes { claude: base.join("claude"), codex: base.join("codex"), omp: base.join("omp"), pi: base.join("pi") };
    let folder = homes.claude.join("projects").join(claude_folder(Path::new(ROOT)));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("sess-1.jsonl"), format!("{}\n", lines.join("\n"))).unwrap();
    said_by(&preview_in(&homes, Product::Claude, Path::new(ROOT), "sess-1"))
}

/// The rows of a file that is written as `product` writes its own, for the agents whose file is not found by an id.
fn rows_of(product: Product, lines: &[String]) -> Vec<String> {
    let scratch = Scratch::new("tail-stop-file");
    let path = scratch.create().join("s.jsonl");
    std::fs::write(&path, format!("{}\n", lines.join("\n"))).unwrap();
    said_by(&last_exchanges(product, &path, EXCHANGES))
}

#[test]
fn the_stop_that_claude_wrote_where_the_person_stopped_a_tool_is_no_row_of_the_preview() {
    // The real shape (C68, b778): a prompt, a command that runs long, the Stop, and the line that Claude Code puts into its session for it.
    let [call, gave_back] = claude_tool();
    let rows = claude_preview(&[claude_string("run the long job"), claude_said("Starting it."), call, gave_back, claude_parts(STOP_FOR_TOOL)]);
    assert_eq!(rows, ["user: run the long job", "agent: Starting it."], "the person typed ONE message");
}

#[test]
fn both_words_of_a_stop_are_left_out_wherever_they_stand_and_however_they_are_written() {
    let writes: [fn(&str) -> String; 2] = [claude_parts, claude_string];
    for marker in [STOP, STOP_FOR_TOOL, "  [Request interrupted by user]\n", " \n[Request interrupted by user for tool use]  "] {
        for write in writes {
            // As the FIRST line of the file: the exchange that is left begins at the first message that was typed.
            let first = claude_preview(&[write(marker), claude_string("what does it do?"), claude_said("It parses.")]);
            assert_eq!(first, ["user: what does it do?", "agent: It parses."], "the first line: {marker:?}");
            // After an answer, after a call of a tool, twice in a row, and as the very last line.
            let [call, gave_back] = claude_tool();
            let many = claude_preview(&[
                claude_string("go"),
                claude_said("On it."),
                write(marker),
                write(marker),
                claude_string("now the tests"),
                call,
                gave_back,
                write(marker),
                claude_said("Running them."),
                write(marker),
            ]);
            assert_eq!(many, ["user: go", "agent: On it.", "user: now the tests", "agent: Running them."], "{marker:?}");
        }
    }
}

#[test]
fn words_that_only_mention_a_stop_are_a_message_of_the_person_and_stay() {
    let mention = "the line [Request interrupted by user] is what Claude Code writes where I press Escape";
    let more = "[Request interrupted by user] and then please go on";
    let other = "[Request interrupted by the weather]";
    let twice = "[Request interrupted by user]\n[Request interrupted by user]";
    let small = "[request interrupted by user]";
    let rows = claude_preview(&[claude_string(mention), claude_said("Yes."), claude_string(more), claude_parts(other), claude_parts(twice), claude_string(small)]);
    assert_eq!(
        rows,
        [format!("user: {mention}"), "agent: Yes.".to_string(), format!("user: {more}"), format!("user: {other}"), format!("user: {twice}"), format!("user: {small}")],
        "only the whole line is the stop"
    );
}

#[test]
fn a_stop_is_no_exchange_and_does_not_push_a_real_one_out_of_the_eight() {
    // Each answer is followed by the line of a stop. Counted as the person's message, the four newest stops would leave only four real exchanges.
    let mut lines = Vec::new();
    for at in 0..EXCHANGES {
        lines.push(claude_string(&format!("q{at}")));
        lines.push(claude_said(&format!("a{at}")));
        lines.push(claude_parts(STOP));
    }
    let rows = claude_preview(&lines);
    assert_eq!(rows.len(), 2 * EXCHANGES, "{rows:?}");
    assert_eq!(rows[0], "user: q0");
    assert_eq!(rows[rows.len() - 1], format!("agent: a{}", EXCHANGES - 1));
}

#[test]
fn what_codex_writes_where_the_person_stopped_a_turn_is_no_row_and_the_words_around_it_stay() {
    // Codex keeps an event of the kind `turn_aborted` (not a message at all) and a line of the role `user` in tags that tells the model that the
    // person stopped it on purpose: a program's words, which `is_added` has always taken out (this is ALREADY RIGHT: the test only pins it).
    let message = |role: &str, text: &str| json!({"type": "response_item", "payload": {"type": "message", "role": role, "content": [{"type": if role == "user" { "input_text" } else { "output_text" }, "text": text}]}}).to_string();
    let rows = rows_of(
        Product::Codex,
        &[
            message("user", "run the long job"),
            json!({"type": "response_item", "payload": {"type": "function_call", "name": "shell", "arguments": "{\"command\":[\"sleep\",\"90\"]}"}}).to_string(),
            json!({"type": "event_msg", "payload": {"type": "turn_aborted", "reason": "interrupted"}}).to_string(),
            message(
                "user",
                "<turn_aborted>\nThe user interrupted the previous turn on purpose. Any running unified exec processes were terminated. If any tools/commands were aborted, \
                 they may have been partially executed; verify current state before retrying.\n</turn_aborted>",
            ),
            message("user", "now the tests"),
            message("assistant", "Running them."),
        ],
    );
    assert_eq!(rows, ["user: run the long job", "user: now the tests", "agent: Running them."]);
}

#[test]
fn what_omp_and_pi_write_where_the_person_stopped_a_turn_is_the_agent_s_own_row_and_makes_no_message_of_the_person() {
    // omp and pi end the answer that was stopped with `stopReason: aborted` (and no marker of the person's): the words that it had said stay as what the
    // agent said, as the replay says them, and an answer with no words at all is no row (ALREADY RIGHT: the test only pins it).
    let message = |role: &str, parts: serde_json::Value, stop: Option<&str>| {
        let mut message = json!({"role": role, "content": parts});
        if let Some(stop) = stop {
            message["stopReason"] = json!(stop);
            message["errorMessage"] = json!("Request was aborted");
        }
        json!({"type": "message", "id": "m", "message": message}).to_string()
    };
    for product in [Product::Omp, Product::Pi] {
        let rows = rows_of(
            product,
            &[
                message("user", json!([{"type": "text", "text": "list the files"}]), None),
                message("assistant", json!([{"type": "text", "text": "a.rs and"}]), Some("aborted")),
                message("user", json!([{"type": "text", "text": "now the tests"}]), None),
                message("assistant", json!([]), Some("aborted")),
                message("user", json!([{"type": "text", "text": "and again"}]), None),
                message("assistant", json!([{"type": "text", "text": "Done."}]), Some("stop")),
            ],
        );
        assert_eq!(
            rows,
            ["user: list the files", "agent: a.rs and", "user: now the tests", "user: and again", "agent: Done."],
            "{}: an answer that was stopped is the agent's words; no row is the person's but his own",
            product.key()
        );
    }
}

#[test]
fn claude_s_words_of_a_stop_are_left_out_of_the_preview_of_every_agent_as_the_replay_leaves_them_out() {
    // The replay drops a line that says exactly this whatever the agent (`acp::transcript`, `whole_asked`), so the rows that it replaces do too.
    let codex = |role: &str, text: &str| json!({"type": "response_item", "payload": {"type": "message", "role": role, "content": [{"type": if role == "user" { "input_text" } else { "output_text" }, "text": text}]}}).to_string();
    let rows = rows_of(Product::Codex, &[codex("user", "go"), codex("assistant", "On it."), codex("user", STOP), codex("user", STOP_FOR_TOOL), codex("assistant", "Done.")]);
    assert_eq!(rows, ["user: go", "agent: On it.", "agent: Done."]);
    let omp = |role: &str, text: &str| json!({"type": "message", "id": "m", "message": {"role": role, "content": [{"type": "text", "text": text}]}}).to_string();
    for product in [Product::Omp, Product::Pi] {
        let rows = rows_of(product, &[omp("user", "go"), omp("assistant", "On it."), omp("user", STOP), omp("user", STOP_FOR_TOOL), omp("assistant", "Done.")]);
        assert_eq!(rows, ["user: go", "agent: On it.", "agent: Done."], "{}", product.key());
    }
}
