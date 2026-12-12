//! The twelve ways an agent fails, for omp, OpenCode, dsh, pi, Droid, Hermes Agent and Antigravity: one table for each, whose cells are in `twelve_failures_kit.rs`. A cell is the frames of a stand-in agent run
//! through the engine as a window hears it, and what a Thread must tell and offer of it; what an agent really said on a wire is named where the table takes it (the recordings in `real_signed_out/`, the frames
//! of the cards' own tests), and what is the shape of a provider's words only (`chat_states/error_shapes/`) is said so. A cell that another file holds is `pinned` to its test. No agent runs.

use super::hermes_failed_days::CLOSING as HERMES_CLOSING;
use super::twelve_failures_kit::{
    ANY, Agent, IN_DETAILS, IN_MESSAGE, Matrix, Tells, Wire, a_call_fails_and_the_agent_goes_on, a_tool_fails_and_the_agent_goes_on, no_answer,
};
use super::*;
use crate::acp::omp_rpc::{RpcStdoutFrame, format_prompt_error, parse_stdout_frame, prompt_error_data, translate_event_to_acp};
use crate::thread_states::errors_form::{Cause, status_in};
use crate::vendors::VendorId;

// ---- omp

/// omp as a window starts it: over its own protocol.
const OMP: Agent = Agent { vendor: VendorId::Omp, rpc: true };

/// What the bridge of omp makes of the failed `prompt_result`: the message of the error with the model, the status and whether omp calls it retryable after it, and the status in the data of the failure, where the
/// provider's words had one (`omp_rpc::format_prompt_error` and `prompt_error_data`, which the bridge itself calls).
fn omp_prompt_error(said: &str) -> Value {
    let status = status_in(said).map(u64::from);
    let mut error = json!({"message": said, "model": "claude-sonnet-4-5"});
    if let Some(status) = status {
        error["httpStatus"] = json!(status);
    }
    let message = format_prompt_error(Some(&error)).unwrap_or_default();
    let mut failure = json!({"code": -32603, "message": message});
    if let Some(data) = prompt_error_data(status) {
        failure["data"] = data;
    }
    failure
}

const OMP_ERROR: Wire = Wire { name: "omp's prompt error", error: omp_prompt_error, answer: no_answer };

/// The two frames of omp's own that a call of its shell tool that failed is, through the bridge as it translates them for the engine.
fn omp_call_fails(talk: &mut Talk) {
    for line in [
        r#"{"type":"tool_execution_start","toolCallId":"t1","toolName":"bash","args":{"command":"cargo test"}}"#,
        r#"{"type":"tool_execution_end","toolCallId":"t1","toolName":"bash","result":{"content":[{"type":"text","text":"error: could not compile `app`"}]},"isError":true}"#,
    ] {
        let Some(RpcStdoutFrame::Event(event)) = parse_stdout_frame(line) else { panic!("not a frame of omp: {line}") };
        for message in translate_event_to_acp("s1", &event, 1) {
            talk.ev(Ev::Agent(message));
        }
    }
}

#[test]
fn omp_tells_each_of_the_twelve_failures_in_plain_words_and_offers_the_one_way_on() {
    let mut matrix = Matrix::new("omp");
    matrix.pinned(
        1,
        "not signed in at the start",
        "tests/real_signed_out.rs",
        "a_signed_out_omp_opens_ready_and_its_first_message_ends_as_not_signed_in_with_the_action_that_signs_in",
    );
    // Mended to the new fact: omp's card reads the status that the provider answered with (`OmpQuirks::failure_cause`, held by `failures_told`), and a 402 is a limit of the plan there, so a balance that
    // is used up reads as that in omp's prompt error where the provider's words carry the 402; the same words in a message or in details carry no status, and are read by the words.
    matrix.provider_cells_told(
        OMP,
        ANY,
        &[OMP_ERROR, IN_MESSAGE, IN_DETAILS],
        &[
            ("the balance of the provider is used up (in omp's prompt error)", Tells::ByItsStatus, &[OMP_ERROR]),
            ("the balance of the provider is used up (in the words alone)", Tells::Cause(Cause::NoBalance), &[IN_MESSAGE, IN_DETAILS]),
        ],
    );
    matrix.pinned(
        4,
        "a rate limit with a wait that omp keeps",
        "tests/omp_retry_line.rs",
        "a_429_says_the_provider_is_limiting_and_another_reason_says_it_did_not_answer",
    );
    matrix.cell(8, "a call fails and omp goes on (omp's frames)", || a_call_fails_and_the_agent_goes_on(OMP, omp_call_fails));
    matrix.cell(8, "a call fails and omp goes on (the engine's frames)", || a_tool_fails_and_the_agent_goes_on(OMP));
    matrix.engine_cells(OMP);
    matrix.pinned(
        10,
        "omp asks by a method that nobody has",
        "tests/omp_unknown_request.rs",
        "a_request_by_a_method_this_build_does_not_name_is_cancelled_at_once_and_the_thread_says_so",
    );
    matrix.pinned(
        11,
        "omp's Bun is older than omp needs",
        "tests/omp_bun_version.rs",
        "a_thread_whose_omp_ended_for_an_old_bun_says_the_least_version_the_one_found_and_the_way_once",
    );
    matrix.finish();
}

// ---- OpenCode

const OPENCODE: Agent = Agent::of(VendorId::OpenCode);

/// How OpenCode 2.4.5 puts the words of a turn that failed on the wire (`real_signed_out/opencode-2.4.5.json`): the error of the protocol with the agent's own sentence behind `Internal error: ` and the
/// service in the data. Only the allowance of its free model was seen; the sentence of any other failure is a provider's, in the same place.
fn opencode_error(said: &str) -> Value {
    json!({"code": -32603, "message": format!("Internal error: {said}"), "data": {"service": "session"}})
}

const OPENCODE_ERROR: Wire = Wire { name: "OpenCode's internal error", error: opencode_error, answer: no_answer };

#[test]
fn opencode_tells_each_of_the_twelve_failures_in_plain_words_and_offers_the_one_way_on() {
    let mut matrix = Matrix::new("OpenCode");
    matrix.pinned(
        1,
        "not signed in at the start (the free allowance)",
        "tests/real_signed_out.rs",
        "a_signed_out_opencode_opens_ready_and_its_first_message_ends_as_the_refusal_of_its_provider_in_the_agents_own_sentence_with_the_ways_out_of_a_refusal",
    );
    matrix.provider_cells(OPENCODE, ANY, &[OPENCODE_ERROR, IN_MESSAGE]);
    matrix.pinned(
        4,
        "a rate limit with a wait that OpenCode keeps",
        "tests/opencode_retry.rs",
        "the_wait_of_opencode_2_is_told_to_the_window_and_the_thread_says_it_on_its_working_line",
    );
    matrix.cell(8, "a call fails and OpenCode goes on", || a_tool_fails_and_the_agent_goes_on(OPENCODE));
    matrix.engine_cells(OPENCODE);
    matrix.finish();
}

// ---- dsh

const DSH: Agent = Agent::of(VendorId::Dsh);

/// The providers whose words dsh may carry: its own route, and the models of the others.
const DSH_PROVIDERS: &[&str] = &["deepseek", "anthropic", "openai", "google", "xai", "zai", "moonshot", "openrouter", "local_router"];

/// How dsh puts the words of a turn that failed on the wire (the run of 2026-12-08, in `dsh_no_key.rs`): the internal error whose message is `turn failed: ` and the route that failed, with no field behind it. The
/// sentence of a provider is what comes last.
fn dsh_error(said: &str) -> Value {
    json!({"code": -32603, "message": format!("Internal error: turn failed: llm-deepseek: {said}")})
}

const DSH_ERROR: Wire = Wire { name: "dsh's internal error", error: dsh_error, answer: no_answer };

#[test]
fn dsh_tells_each_of_the_twelve_failures_in_plain_words_and_offers_the_one_way_on() {
    let mut matrix = Matrix::new("dsh");
    matrix.pinned(
        1,
        "not signed in at the start (no key)",
        "tests/dsh_no_key.rs",
        "a_dsh_that_has_no_key_for_its_provider_ends_its_first_message_as_a_sign_in_that_names_the_variable",
    );
    matrix.provider_cells(DSH, DSH_PROVIDERS, &[DSH_ERROR, IN_MESSAGE]);
    matrix.cell(8, "a call fails and dsh goes on", || a_tool_fails_and_the_agent_goes_on(DSH));
    matrix.engine_cells(DSH);
    matrix.finish();
}

// ---- pi

const PI: Agent = Agent::of(VendorId::Pi);

#[test]
fn pi_tells_each_of_the_twelve_failures_in_plain_words_and_offers_the_one_way_on() {
    let mut matrix = Matrix::new("pi");
    matrix.pinned(
        1,
        "not signed in at the start",
        "tests/real_signed_out.rs",
        "a_signed_out_pi_adapter_asks_to_sign_in_by_its_one_terminal_way_said_as_a_sign_in_in_a_terminal",
    );
    matrix.pinned(
        2,
        "the sign-in runs out in a turn (recorded refusal)",
        "tests/bad_day_wires.rs",
        "the_refusal_that_a_signed_out_program_really_sent_is_told_as_a_sign_in_when_it_comes_in_the_middle_of_a_turn",
    );
    matrix.pinned(2, "a call that says there is no key", "pi_rpc/turn_tests.rs", "a_call_that_says_there_is_no_key_asks_for_the_sign_in");
    // The bridge of pi puts what failed the turn as the message of the error.
    matrix.provider_cells(PI, ANY, &[IN_MESSAGE]);
    matrix.pinned(4, "pi's tries are told, and the turn that they gave up is told once", "tests/failures_told.rs", "the_turn_that_pi_gave_up_on_is_told_as_one_line_with_try_again");
    matrix.pinned(6, "a retry that gave up fails the turn with the last error", "pi_rpc/turn_tests.rs", "a_retry_that_gave_up_fails_the_turn_with_the_last_error");
    matrix.pinned(8, "a tool that failed is a row that failed (pi's records)", "pi_rpc/records_tests.rs", "a_tool_that_failed_is_a_row_that_failed");
    matrix.cell(8, "a call fails and pi goes on", || a_tool_fails_and_the_agent_goes_on(PI));
    matrix.engine_cells(PI);
    matrix.pinned(
        9,
        "pi ends in the middle of a turn (the bridge)",
        "pi_rpc/hostile_tests.rs",
        "a_pi_that_ends_in_the_middle_of_a_turn_ends_the_turn_with_a_failure",
    );
    matrix.pinned(10, "a record that is cut in the middle", "pi_rpc/hostile_tests.rs", "a_record_that_is_cut_in_the_middle_is_noise_and_the_next_one_is_read");
    matrix.finish();
}

// ---- Droid

const DROID: Agent = Agent::of(VendorId::Droid);

#[test]
fn droid_tells_each_of_the_twelve_failures_in_plain_words_and_offers_the_one_way_on() {
    let mut matrix = Matrix::new("Droid");
    matrix.pinned(
        1,
        "not signed in at the start",
        "tests/real_signed_out.rs",
        "a_signed_out_droid_asks_to_sign_in_by_the_two_ways_the_agent_drives_and_the_pairing_code_is_in_its_words",
    );
    matrix.pinned(
        2,
        "the sign-in runs out in a turn (recorded refusal)",
        "tests/bad_day_wires.rs",
        "the_refusal_that_a_signed_out_program_really_sent_is_told_as_a_sign_in_when_it_comes_in_the_middle_of_a_turn",
    );
    matrix.provider_cells(DROID, ANY, &[IN_MESSAGE, IN_DETAILS]);
    matrix.cell(8, "a call fails and Droid goes on", || a_tool_fails_and_the_agent_goes_on(DROID));
    matrix.engine_cells(DROID);
    matrix.finish();
}

// ---- Hermes Agent

const HERMES: Agent = Agent::of(VendorId::Hermes);

/// What Hermes Agent fails a turn with when its provider refused the request (SEEN on 2026-12-12, `hermes_failed_days.rs`): the protocol's own `Internal error` with the code's name as its details, which says
/// nothing of why.
fn hermes_failed_turn(_said: &str) -> Value {
    json!({"code": -32603, "message": "Internal error", "data": {"details": "admitted_turn_failed"}})
}

/// The answer that Hermes Agent says before it: the cause, and its own closing sentence as the last line.
fn hermes_answer(said: &str) -> Option<String> {
    Some(format!("{said}\n\n{HERMES_CLOSING}"))
}

const HERMES_FAILED_TURN: Wire = Wire { name: "Hermes's answer, then the failed turn", error: hermes_failed_turn, answer: hermes_answer };

#[test]
fn hermes_agent_tells_each_of_the_twelve_failures_in_plain_words_and_offers_the_one_way_on() {
    let mut matrix = Matrix::new("Hermes Agent");
    matrix.pinned(
        1,
        "not signed in at the start",
        "tests/real_signed_out.rs",
        "a_hermes_agent_that_was_never_set_up_asks_to_run_its_setup_from_the_frames_it_really_sent",
    );
    matrix.pinned(
        2,
        "a key that was refused, a model that is gone and a cap, as the agent said them (SEEN)",
        "tests/hermes_failed_days.rs",
        "a_day_that_the_provider_refused_the_turn_ends_it_once_as_the_cause_that_the_agent_said_and_is_not_sent_again",
    );
    matrix.pinned(
        2,
        "the failure copy that ends a turn well",
        "tests/bad_day_wires.rs",
        "the_sentences_of_the_failure_copy_of_hermes_end_the_turn_once_as_a_failure_and_are_not_sent_again",
    );
    // Only three causes were seen on a wire; the words of the other causes are a provider's, said in the same place.
    matrix.provider_cells(HERMES, ANY, &[HERMES_FAILED_TURN]);
    matrix.cell(8, "a call fails and Hermes Agent goes on", || a_tool_fails_and_the_agent_goes_on(HERMES));
    matrix.engine_cells(HERMES);
    matrix.finish();
}

// ---- Antigravity

const ANTIGRAVITY: Agent = Agent::of(VendorId::Antigravity);

#[test]
fn antigravity_tells_each_of_the_twelve_failures_in_plain_words_and_offers_the_one_way_on() {
    let mut matrix = Matrix::new("Antigravity");
    matrix.pinned(
        1,
        "not signed in at the start",
        "tests/real_signed_out.rs",
        "a_signed_out_antigravity_asks_to_sign_in_by_the_four_ways_it_lists_the_first_at_the_terminal",
    );
    matrix.pinned(
        2,
        "the sign-in runs out in a turn (recorded refusal)",
        "tests/bad_day_wires.rs",
        "the_refusal_that_a_signed_out_program_really_sent_is_told_as_a_sign_in_when_it_comes_in_the_middle_of_a_turn",
    );
    matrix.provider_cells(ANTIGRAVITY, ANY, &[IN_MESSAGE, IN_DETAILS]);
    matrix.cell(8, "a call fails and Antigravity goes on", || a_tool_fails_and_the_agent_goes_on(ANTIGRAVITY));
    matrix.engine_cells(ANTIGRAVITY);
    matrix.finish();
}
