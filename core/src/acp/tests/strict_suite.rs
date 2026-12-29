//! The unit suite held to strict mode (`fix135_strict_stand_ins`, s3): what the first whole run found, and what each finding became.
//!
//! Every test of `acp::`, `catalogue`, `chat::` and `chat_ui::` ran with strict mode on (`fail`, the default of a unit test): about 3,300
//! tests, 20,000 lines that Cursio built for an agent or an answer that it gave. Three findings, and no fault of what the engine sends:
//!
//! * `session/set_model`, which the engine sends to an agent that lists its models the older way (`models.availableModels` in the answer to
//!   `session/new`) and has no model setting. No copy of the schema has it any more: it is an EXTENSION, with its reason in
//!   `table::EXTENSIONS`, and the test below keeps it from passing as anything else.
//! * Two lines that a TEST built and no agent takes (a sloppy fixture, mended in the test, not in the engine): the bridge test of omp's own
//!   protocol asked for a `session/new` with no `mcpServers` (`acp::omp_rpc::tests::bridge_drives_initialize_session_thinking_bash_compact_fork_and_stats`;
//!   the engine always sends the list, empty or not), and `acp::tests::turns::what_is_sent_is_one_line_of_json_rpc` built a `session/prompt`
//!   from `{"text": ...}`, with no `sessionId` and no `prompt` (it only wants to see that a line has no newline in it).
//!
//! A test that builds a line on purpose that no agent takes says so with `with_mode(Mode::Warn, ..)` (`strict_modes.rs`), never by loosening.

use super::*;
use crate::acp::strict::table::{self, Kind, Verdict};

#[test]
fn the_older_way_of_choosing_a_model_is_an_extension_and_a_slip_of_it_is_not() {
    let older = json!({"sessionId": "s1", "modelId": "gpt-5"});
    assert_eq!(table::check(Kind::Request, "session/set_model", &older), Verdict::Extension);
    assert!(table::extension_reason("session/set_model").is_some_and(|why| why.contains("older way")), "the row says why it is there");
    // The names of the protocol are its own: a name that is one letter off is a slip, and no row lets it through.
    for slip in ["session/set_modle", "session/set_models", "session/setmodel"] {
        assert!(matches!(table::check(Kind::Request, slip, &older), Verdict::Invalid(_)), "{slip} is a slip of a name the protocol owns");
    }
    // The rows are about the names of the protocol: an agent's own namespace passes with no row at all.
    assert_eq!(table::check(Kind::Request, "cursor/anything", &json!({})), Verdict::Extension);
}

#[test]
fn a_prompt_with_no_session_and_a_new_session_with_no_servers_are_what_the_suite_found_and_are_refused() {
    let bare_prompt = json!({"text": "a\nb"});
    let words = match table::check(Kind::Request, "session/prompt", &bare_prompt) {
        Verdict::Invalid(words) => words,
        other => panic!("a prompt without a session must be refused, not {other}"),
    };
    assert_eq!(words, "params: wants \"sessionId\"");
    let bare_session = json!({"cwd": "/work"});
    let words = match table::check(Kind::Request, "session/new", &bare_session) {
        Verdict::Invalid(words) => words,
        other => panic!("a new session without its servers must be refused, not {other}"),
    };
    assert_eq!(words, "params: wants \"mcpServers\"");
    // The mended lines of the two tests fit.
    assert_eq!(table::check(Kind::Request, "session/new", &json!({"cwd": "/work", "mcpServers": []})), Verdict::Valid);
    assert_eq!(
        table::check(Kind::Request, "session/prompt", &json!({"sessionId": "s1", "prompt": [{"type": "text", "text": "a\nb"}]})),
        Verdict::Valid
    );
}
