//! The audit of omp 18.16.0's RPC surface, held against the bridge (`build153`, A5). The table is what a person reads when a new omp comes out: which of
//! its commands the bridge speaks (`RpcCommand`), which it does not and why, and that omp's own list of host UI methods is all named. It was read from the
//! text that omp's program carries (`strings`, nothing run; the study `research32_tern_omp_deep`), so a test here cannot say that a
//! command WORKS, only that the table and the code say the same thing: a variant that is added to `RpcCommand` or taken out of it without a row here fails
//! `the_bridge_names_exactly_the_commands_it_was_audited_for`, and the header of `omp_rpc.rs` is held to the numbers of this table.

use std::collections::BTreeSet;

/// The `type` of the commands that `RpcCommand` speaks (`kind_name`), 48 of omp 18.16.0's 74. A command is added here with the variant.
pub(super) const SPOKEN: [&str; 48] = [
    "prompt", "steer", "follow_up", "abort", "abort_and_prompt", "get_state", "set_model", "cycle_model", "get_available_models", "get_available_thinking_levels",
    "set_thinking_level", "cycle_thinking_level", "set_steering_mode", "set_follow_up_mode", "compact", "set_auto_compaction", "set_auto_retry", "abort_retry",
    "bash", "abort_bash", "get_session_stats", "fork", "branch", "get_branch_messages", "get_tree", "switch_session", "set_session_name", "new_session",
    "get_messages", "get_available_commands", "set_subagent_subscription", "remove_queued_message", "promote_queued_message", "goal", "cancel_subagent",
    "steer_subagent", "get_subagents", "set_ask_dialog", "set_host_tools", "btw", "btw_cancel", "get_btw_history", "get_logout_accounts", "logout",
    "set_fast_mode", "set_slow_mode", "abort_and_restore_queue", "get_session_lease",
];

/// The commands of omp 18.16.0 that the bridge does not speak, each with why (the `Need` column of `omp_rpc_parity.md`). A reason that says `later` is a
/// thing that a person would see or a large step; `nobody asked` is a thing that no window has a place for.
pub(super) const NOT_SPOKEN: [(&str, &str); 26] = [
    ("open_session", "switch_session, which the bridge sends, calls the same resolver of omp's source"),
    ("navigate_tree", "moves the leaf inside one session file; the Tree window forks and branches instead (later)"),
    ("abort_branch_summary", "stops the summary that navigate_tree may make"),
    ("set_label", "names an entry of the tree; no window asks for it"),
    ("get_entries", "entries since a cursor; the window reads the session files"),
    ("get_messages_page", "messages by cursor and limit, the paged cure for a replay over 1 MiB; later (a failed replay says why since A1)"),
    ("get_last_assistant_text", "the last answer's text; the Thread has it"),
    ("get_subagent_messages", "a helper's messages from its file; later (a helper's transcript, visible)"),
    ("set_event_filter", "which events a host wants and whether updates are whole or deltas; later (the traffic of long answers)"),
    ("set_interrupt_mode", "a setting that nobody asked for"),
    ("set_cache_warming", "a setting that nobody asked for"),
    ("set_todos", "the host writing the todo phases; no window does"),
    ("set_host_uri_schemes", "which URI schemes the host opens; no window says"),
    ("export_html", "writes the session as an HTML file; nobody asked"),
    ("handoff", "hands the conversation to a new session with a summary; nobody asked"),
    ("login", "signs in over RPC; the sign-in is in the terminal (`acp::auth`), later"),
    ("get_login_providers", "which providers can sign in over RPC; the same"),
    ("negotiate_protocol", "protocol 2, frames over 1 MiB cut into chunks; later, and only if a real session meets the limit"),
    ("predict_word", "Tern's ghost text in the composer; not Cursio's"),
    ("predict_word_feedback", "the same"),
    ("dictation_start", "voice; Cursio has a dictation of its own"),
    ("dictation_stop", "the same"),
    ("live_start", "voice and live sessions; not built"),
    ("live_connect", "the same"),
    ("live_mute", "the same"),
    ("live_stop", "the same"),
];

/// The host UI methods of omp 18.16.0's `extension_ui_request` (`method:` of the RPC mode), 12 of them, all of which the bridge names.
const UI_METHODS: [&str; 12] =
    ["ask", "cancel", "confirm", "editor", "input", "notify", "open_url", "select", "setStatus", "setTitle", "setWidget", "set_editor_text"];

/// The `type` of every command that `RpcCommand::kind_name` gives, read from the source of `omp_rpc.rs` (a variant cannot be listed without being made).
fn named_in_the_code() -> BTreeSet<String> {
    let source = include_str!("../omp_rpc.rs");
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
    assert_eq!(spoken.len() + not.len(), 74, "omp 18.16.0 has 74 commands in the switch of its RPC mode");
    assert!(NOT_SPOKEN.iter().all(|(_, why)| !why.trim().is_empty()), "each command that is not spoken says why");

    let code = named_in_the_code();
    let code: BTreeSet<&str> = code.iter().map(String::as_str).collect();
    assert_eq!(code, spoken, "RpcCommand and this table say the same: a variant is added here, with its reason, when it is made");

    // The header of the file is held to the same numbers, so that it cannot go on saying the audit of an older omp.
    let source = include_str!("../omp_rpc.rs");
    let header: String = source.lines().take_while(|line| line.starts_with("//!")).collect::<Vec<_>>().join("\n");
    for part in ["omp 18.16.0", "74 commands"] {
        assert!(header.contains(part), "the header of omp_rpc.rs says `{part}`");
    }
}

#[test]
fn every_host_ui_method_of_omp_is_named_by_the_bridge() {
    let source = include_str!("../omp_rpc.rs");
    assert_eq!(UI_METHODS.len(), 12);
    for method in UI_METHODS {
        assert!(source.contains(&format!("\"{method}\"")), "omp_rpc.rs names the host UI method `{method}`");
    }
}
