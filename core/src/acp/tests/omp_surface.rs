//! The audit of omp 19.4.8's RPC surface, held against the bridge (`build153`, A5, for 18.16.0; moved to 19.1.0 by b3295 and to 19.4.8 on 2026-12-08). The table is what a person reads when a new omp comes
//! out: for each command of omp and each host UI method it says HANDLED (the bridge speaks it or names it), NOT NEEDED (the window does the thing another way or has no place for it,
//! and why) or IGNORED ON PURPOSE (omp offers it, the window could use it and leaves it, and why). It was read from the text that omp's program carries (`strings`, nothing run;
//! the study `research32_tern_omp_deep`) and, for 19.4.8, from the types of its RPC mode (`rpc-types.ts`: 78 commands, 13 host UI methods), so a test here cannot say that a
//! command WORKS, only that the table and the code say the same thing: a variant that is added to `RpcCommand` or taken out of it without a row here fails
//! `the_bridge_names_exactly_the_commands_it_was_audited_for`, and the header of `omp_rpc.rs` is held to the numbers of this table.
//!
//! What 19.1.0 added: three commands of its "remote session model controls" (`abort_and_deliver_queue`, `resume`, `get_model_picker`: NOT NEEDED, with the reasons below) and the
//! method `form`, which is how the `ask` tool is asked since then (HANDLED: `omp_form` reads the page, asks it as a card, checks omp's rules and answers with `data`).
//! `set_ask_dialog` stays HANDLED as it was: the bridge sends it when omp is ready, and since 19.1.0 omp answers it only for an extension's own `ask` dialog; the `ask` TOOL needs
//! no opt-in (`ui.formDialog`). What the releases after it added up to 19.4.8: one command, `clear_context` (19.3.0: NOT NEEDED), and no host UI method (the 13 are the same).

use std::collections::BTreeSet;

/// The verdict of a command that the bridge speaks (`RpcCommand`) or of a method that it names. The two other verdicts begin the reason of a row of `NOT_SPOKEN`.
pub(super) const HANDLED: &str = "HANDLED";

/// The `type` of the commands that `RpcCommand` speaks (`kind_name`), 55 of omp 19.4.8's 78, each HANDLED. A command is added here with the variant.
pub(super) const SPOKEN: [&str; 55] = [
    "prompt", "steer", "follow_up", "abort", "abort_and_prompt", "get_state", "set_model", "cycle_model", "get_available_models", "get_available_thinking_levels",
    "set_thinking_level", "cycle_thinking_level", "set_steering_mode", "set_follow_up_mode", "compact", "set_auto_compaction", "set_auto_retry", "abort_retry",
    "bash", "abort_bash", "get_session_stats", "fork", "branch", "get_branch_messages", "get_tree", "switch_session", "set_session_name", "new_session",
    "get_messages", "get_available_commands", "set_subagent_subscription", "remove_queued_message", "promote_queued_message", "goal", "cancel_subagent",
    "steer_subagent", "get_subagents", "set_ask_dialog", "set_host_tools", "btw", "btw_cancel", "get_btw_history", "get_logout_accounts", "logout",
    "set_fast_mode", "set_slow_mode", "abort_and_restore_queue", "get_session_lease", "get_subagent_messages", "set_event_filter",
    "get_login_providers", "login",
    "navigate_tree",
    // b1524: protocol 2 (a frame over 1 MiB comes in pieces that the bridge puts together) and the messages of a session by pages (where the whole is still too long to be sent).
    "negotiate_protocol", "get_messages_page",
];

/// The commands of omp 19.4.8 that the bridge does not speak, each with its verdict and why (the `Need` column of `omp_rpc_parity.md`). A reason begins with the verdict:
/// `NOT NEEDED` is a thing that the window does another way or has no place for; `IGNORED ON PURPOSE` is a thing that omp offers and the window could use, and leaves: a reason
/// that says `later` is a thing that a person would see or a large step, and `nobody asked` is a thing that no window has a place for.
pub(super) const NOT_SPOKEN: [(&str, &str); 23] = [
    ("open_session", "NOT NEEDED: switch_session, which the bridge sends, calls the same resolver of omp's source"),
    ("abort_branch_summary", "NOT NEEDED: stops the summary that navigate_tree may make; the window asks for no summary, so there is none to stop"),
    ("set_label", "IGNORED ON PURPOSE: names an entry of the tree; later (the Tree window has no field to name a point in, and what a real omp tells of a name is not seen)"),
    ("get_entries", "NOT NEEDED: entries since a cursor; the window reads the session files"),
    ("get_last_assistant_text", "NOT NEEDED: the last answer's text; the Thread has it"),
    ("set_interrupt_mode", "IGNORED ON PURPOSE: a setting that nobody asked for"),
    ("set_cache_warming", "IGNORED ON PURPOSE: a setting that nobody asked for"),
    ("set_todos", "NOT NEEDED: the host writing the todo phases; no window does"),
    ("set_host_uri_schemes", "NOT NEEDED: which URI schemes the host opens; no window says"),
    ("export_html", "IGNORED ON PURPOSE: writes the session as an HTML file; nobody asked"),
    ("handoff", "IGNORED ON PURPOSE: hands the conversation to a new session with a summary; nobody asked"),
    ("predict_word", "NOT NEEDED: Tern's ghost text in the composer; not Cursio's"),
    ("predict_word_feedback", "NOT NEEDED: the same"),
    ("dictation_start", "NOT NEEDED: voice; Cursio has a dictation of its own"),
    ("dictation_stop", "NOT NEEDED: the same"),
    ("live_start", "NOT NEEDED: voice and live sessions; not built"),
    ("live_connect", "NOT NEEDED: the same"),
    ("live_mute", "NOT NEEDED: the same"),
    ("live_stop", "NOT NEEDED: the same"),
    // The three of 19.1.0's remote session model controls (its changelog, `rpc-mode.ts`): what each does, read from omp's source, and what the window does in its place.
    ("abort_and_deliver_queue", "NOT NEEDED: the TUI's empty Enter (aborts the turn and lets the messages that wait go on); the window's Stop takes the queue back into the composer (`abort_and_restore_queue`) and a message that waits is sent now by `promote_queued_message`"),
    ("resume", "NOT NEEDED: the TUI's `.` and `c` (the interrupted turn goes on with no new message); a Thread goes on by a message of its own (`prompt`), which a collab guest has no use for here"),
    ("get_model_picker", "NOT NEEDED: omp's own picker (a search over its models, with their roles); the model chip lists `get_available_models` and sets `set_model`, the effort chip lists `get_available_thinking_levels` and sets `set_thinking_level`, and `auto` is one of its choices already (`ThinkingLevel::Auto`); a role is a thing of omp's own `/model` screen (`set_model` takes an optional `role`, which the bridge does not send)"),
    // What the releases after 19.1.0 added (the changelog of 19.3.0, `rpc-mode.ts` of 19.4.8): one command.
    ("clear_context", "NOT NEEDED: drops what the model holds of the turns so far (omp answers with `droppedCount`, the number of messages) and keeps the transcript and the session id; the Thread has no control that means this (a fresh start is `new_session`), so nothing sends it"),
];

/// The host UI methods of omp 19.4.8's `extension_ui_request` (`method:` of the RPC mode), 13 of them (the same as in 19.1.0), each with its verdict and what the bridge does. All of them are named by the bridge.
pub(super) const UI_METHODS: [(&str, &str, &str); 13] = [
    ("ask", HANDLED, "an extension's own ask dialog, once `set_ask_dialog` was sent (the bridge sends it when omp is ready): its questions are a card; the `ask` TOOL is a `form` since 19.1.0"),
    ("cancel", HANDLED, "omp takes a dialog back (its time ran out, or it was answered in omp's own screen): the card is closed by id (`$/cancel_request`)"),
    ("confirm", HANDLED, "a card of yes and no"),
    ("editor", HANDLED, "a card with a field of text, with what omp put in it"),
    ("form", HANDLED, "the ask tool of omp 19.1.0, ONE page of HTML: `omp_form` reads it and asks it as a card, checks omp's own rules before anything is sent and answers with `data` by the names of the form; a card that is let go of is `cancelled`"),
    ("input", HANDLED, "a card with a line of text, masked where omp says it is a secret"),
    ("notify", HANDLED, "a note of the Thread, with its level"),
    ("open_url", HANDLED, "the window opens the address, or tells it as a note; the page of a sign-in that this window began is the sign-in's"),
    ("select", HANDLED, "a card of choices, of one or, where omp marks them, of many"),
    ("setStatus", HANDLED, "a quiet line of the Thread with the key of the status; none where omp clears it; but the key `cursio.context.v1` is data of an extension and no line (`context_parts::omp_status`)"),
    ("setTitle", HANDLED, "the title of the session"),
    ("setWidget", HANDLED, "the lines of the widget as a quiet line, as a status is; none where omp clears it"),
    ("set_editor_text", HANDLED, "the text goes into the draft of the composer"),
];

/// The `type` of every command that `RpcCommand::kind_name` gives, read from the source of `omp_rpc.rs` (a variant cannot be listed without being made).
fn named_in_the_code() -> BTreeSet<String> {
    let source = crate::testkit::tree::read("core/src/acp/omp_rpc.rs");
    let start = source.find("pub fn kind_name(&self)").expect("kind_name is in omp_rpc.rs");
    let body = &source[start..];
    let body = &body[..body.find("pub fn into_frame").expect("into_frame follows kind_name")];
    body.lines().filter_map(|line| line.split_once("=> \"")).filter_map(|(_, rest)| rest.split_once('"')).map(|(name, _)| name.to_string()).collect()
}

#[test]
fn the_bridge_names_exactly_the_commands_it_was_audited_for() {
    let spoken: BTreeSet<&str> = SPOKEN.iter().copied().collect();
    let not: BTreeSet<&str> = NOT_SPOKEN.iter().map(|(name, _)| *name).collect();
    assert_eq!(spoken.len(), SPOKEN.len(), "no command is listed twice");
    assert_eq!(not.len(), NOT_SPOKEN.len(), "nor is one that is not spoken");
    assert!(spoken.is_disjoint(&not), "a command is spoken or it is not: {:?}", spoken.intersection(&not).collect::<Vec<_>>());
    assert_eq!(spoken.len() + not.len(), 78, "omp 19.4.8 has 78 commands in the union of its RPC mode (19.1.0 had 77: `clear_context` is new in 19.3.0; 18.16.0 had 74: `abort_and_deliver_queue`, `resume` and `get_model_picker` are new in 19.1.0)");

    let code = named_in_the_code();
    let code: BTreeSet<&str> = code.iter().map(String::as_str).collect();
    assert_eq!(code, spoken, "RpcCommand and this table say the same: a variant is added here, with its reason, when it is made");

    // The header of the file is held to the same numbers, so that it cannot go on saying the audit of an older omp.
    let source = crate::testkit::tree::read("core/src/acp/omp_rpc.rs");
    let header: String = source.lines().take_while(|line| line.starts_with("//!")).collect::<Vec<_>>().join("\n");
    for part in ["omp 19.4.8", "78 commands", "13 host UI methods"] {
        assert!(header.contains(part), "the header of omp_rpc.rs says `{part}`");
    }
}

#[test]
fn each_command_that_is_not_spoken_has_a_verdict_and_a_reason() {
    for (name, why) in NOT_SPOKEN {
        let reason = why.strip_prefix("NOT NEEDED: ").or_else(|| why.strip_prefix("IGNORED ON PURPOSE: "));
        assert!(reason.is_some_and(|reason| !reason.trim().is_empty()), "`{name}` is NOT NEEDED or IGNORED ON PURPOSE, and says why: {why}");
    }
}

#[test]
fn what_omp_19_1_0_added_has_its_verdict() {
    // The remote session model controls: none is spoken, and each says why the window does without it.
    for command in ["abort_and_deliver_queue", "resume", "get_model_picker"] {
        let row = NOT_SPOKEN.iter().find(|(name, _)| *name == command);
        assert!(row.is_some_and(|(_, why)| why.starts_with("NOT NEEDED: ")), "`{command}` has a row that says NOT NEEDED and why");
    }
    // `set_ask_dialog` is spoken as it was, and the `ask` tool is the `form`, which is named and handled.
    assert!(SPOKEN.contains(&"set_ask_dialog"));
    assert!(UI_METHODS.iter().any(|(method, verdict, _)| *method == "form" && *verdict == HANDLED));
}

#[test]
fn what_omp_19_3_0_added_has_its_verdict() {
    // `clear_context`: the context is reset and the transcript and the session id stay. No window sends it, and the row says why.
    let row = NOT_SPOKEN.iter().find(|(name, _)| *name == "clear_context");
    assert!(row.is_some_and(|(_, why)| why.starts_with("NOT NEEDED: ")), "`clear_context` has a row that says NOT NEEDED and why");
    assert!(!SPOKEN.contains(&"clear_context"), "and the bridge does not send it");
}

#[test]
fn every_host_ui_method_of_omp_is_named_by_the_bridge_and_has_a_verdict() {
    let source = crate::testkit::tree::read("core/src/acp/omp_rpc.rs");
    assert_eq!(UI_METHODS.len(), 13, "omp 19.4.8 has 13 host UI methods, as 19.1.0 had (18.16.0 had 12: `form` is new)");
    let unique: BTreeSet<&str> = UI_METHODS.iter().map(|(method, ..)| *method).collect();
    assert_eq!(unique.len(), UI_METHODS.len(), "no method is listed twice");
    for (method, verdict, how) in UI_METHODS {
        assert!(source.contains(&format!("\"{method}\"")), "omp_rpc.rs names the host UI method `{method}`");
        assert!(["HANDLED", "NOT NEEDED", "IGNORED ON PURPOSE"].contains(&verdict), "`{method}` has a verdict: {verdict}");
        assert!(!how.trim().is_empty(), "`{method}` says what the bridge does");
    }
}
