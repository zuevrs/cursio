//! Native `omp --mode rpc` JSON-lines protocol wire types, pure translators to/from
//! Cursio's `acp::wire::Message` and `chat::Event`, and a stateful stdio bridge so
//! `cursio acp` can drive `omp --mode rpc` with full-fidelity thinking levels,
//! model switching, steering & live queue updates, `--goal` mode, subagents,
//! compaction & usage stats, host tools & URIs, extension slash commands (`command_output`),
//! `extension_ui_request` dialogs, and end-of-turn settle/error facts without any UI fork.
//!
//! Protocol parity audit (`omp` 18.6.1, 63 rows across ACP, RPC, extensions/hooks, goals,
//! warp events, and TSP): 45 full, 1 none (goals), 9 partial, 8 n.a. in a window
//! (`bash`/`abort_bash`, `predict_word*`, `live_*` audio capture, unsafe host writes,
//! TUI-only `ExtensionUIContext` hooks, and internal `_omp/*` ACP methods stay out).
//!
//! Omp added seven commands after 18.6.1 (`btw`, `btw_cancel`, `get_btw_history`, `set_slow_mode` and `abort_and_restore_queue` in 18.6.3, `get_logout_accounts` and `logout` in 18.7.0:
//! the header of `core/src/vendors/fixtures/omp_wire_frames.txt`) and the frames `btw_delta` and `btw_record` (18.6.3). The wire layer below knows them, so a line of a window that names
//! one reaches omp, and a side question's frames are told to the window as updates of their own. The panel of a side question sends `btw`, `btw_cancel`
//! and `get_btw_history` (`engine/btw.rs`: `Input::Btw`, `BtwCancel`, `ReadBtw`; their answers are `omp_btw_refused` and `omp_btw_history`, and the frames
//! `btw_record` and `btw_delta` are told as `Event::BtwTurn` and `BtwDelta`). The window of `/logout` sends the other two, as told below.
//!
//! Audit of omp 19.4.8 (b3295 made it for 19.1.0; build153 and A5 for 18.16.0): the RPC mode of its program has 78 commands and 13 host UI methods (read from its types,
//! `rpc-types.ts`, nothing run). The bridge speaks 55 of the commands (`RpcCommand::kind_name`) and does not speak the other 23, each of which has its verdict (NOT NEEDED or
//! IGNORED ON PURPOSE) and its reason in `src/acp/tests/omp_surface.rs`; it names all 13 methods (`ExtensionUiRequest`). 19.1.0 added three commands (`abort_and_deliver_queue`,
//! `resume`, `get_model_picker`: remote session model controls) and the method `form`, which is how the `ask` tool is asked since then; 19.3.0 added `clear_context` (the model's context is
//! reset, the transcript stays: NOT NEEDED) and nothing more up to 19.4.8. `omp_form` reads the page of HTML of a form,
//! asks it as one card and answers it with `data`. That file holds this header and the code to its table: a command that omp adds, or that the bridge learns, is red there until
//! the audit says it. The kinds of TSP (52 in 19.4.8) are held in `src/tsp/omp_kinds_tests.rs`.
//!
//! The other frames, which omp writes besides its answers and which a host writes back, are audited the same way against the list that omp itself
//! publishes (19.4.8; the list of 18.6.1 that this audit began with had 117 of them: `core/src/vendors/fixtures/omp_wire_frames.txt`), in `core/src/acp/tests/omp_frames.rs`: it lists 142 frame types
//! and the bridge does not name 35 of them (the 23 commands that are not spoken above, and 12 other frames, each with what becomes of a line of it).
//!
//! `get_login_providers` and `login` are spoken since the window of `/login` (`chat_ui::omp_sheets::login`), and `navigate_tree` since the Tree window goes to
//! another branch of the session (`chat_ui::omp_sheets::tree`): the tables of the audit were mended to those facts (53 spoken and 21 not at 18.16.0, 24 not at 19.1.0; 44 and 16 of the published
//! list, counted with `get_subagent_messages` and `set_event_filter`, which are spoken too; the list has no `navigate_tree`: it came after 18.6.1), and never loosened.
//! The shape of the parameters and of the answer of `navigate_tree` is read from omp's own source of the TUI's move (`navigateTree`), not from a frame of a real omp,
//! and a real one is owed.
//!
//! `get_logout_accounts` and `logout` are sent by the window of `/logout` (`chat_ui::omp_sheets::logout`, b2394) and are among the 55 that the audit counts as spoken. `get_logout_accounts` takes one
//! provider, so the window's question is the providers that omp has a key for first (the `authenticated` ones of `get_login_providers`) and then the accounts of each (`omp_logout.rs`), told as
//! one list; `logout` is sent when an account is picked and its answer is a note of the Thread. The shapes are read from omp's own source (`rpc-mode.ts` of 19.1.0), and a real one is owed.
//!
//! `negotiate_protocol` and `get_messages_page` are spoken since b1524 (55 spoken and 22 not at 19.1.0; 46 and 14 of the published list). In protocol 1 omp sends no frame over
//! 1 MiB, and the messages of a long session come back as a failure; the bridge asks for protocol 2 where omp's `ready` offers it, and a frame over 1 MiB then comes in pieces
//! (`rpc_chunk`, up to 64 MiB) that the bridge puts together (`Pieces`), and reads as the frame it is. The messages of a session whose replay is still too long are read by pages
//! (`get_messages_page`), and the open waits for them. The shapes are read from omp's own source (`rpc-frame.ts`, `rpc-messages.ts` of 18.18.6) and from the `ready` frame of a
//! recorded wire, not from a long session of a real omp, which is owed (`src/acp/tests/omp_protocol_two.rs`).

use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use super::omp_logout::{LogoutRead, SigningOut, logout_done_update};
use super::context_parts::omp_status;

// omp's background commands: the `/jobs` that the bridge asks for after a turn that left the session unsettled, and the `/jobs kill` of a Stop (`omp_jobs` reads the words).
mod jobs;

/// Thinking effort level supported by `omp --mode rpc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThinkingLevel {
    Off,
    Auto,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
}

impl ThinkingLevel {
    pub const ALL: [ThinkingLevel; 6] = [
        ThinkingLevel::Off,
        ThinkingLevel::Minimal,
        ThinkingLevel::Low,
        ThinkingLevel::Medium,
        ThinkingLevel::High,
        ThinkingLevel::Xhigh,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ThinkingLevel::Off => "off",
            ThinkingLevel::Auto => "auto",
            ThinkingLevel::Minimal => "minimal",
            ThinkingLevel::Low => "low",
            ThinkingLevel::Medium => "medium",
            ThinkingLevel::High => "high",
            ThinkingLevel::Xhigh => "xhigh",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThinkingLevel::Off => "Off",
            ThinkingLevel::Auto => "Auto",
            ThinkingLevel::Minimal => "minimal",
            ThinkingLevel::Low => "low",
            ThinkingLevel::Medium => "medium",
            ThinkingLevel::High => "high",
            ThinkingLevel::Xhigh => "xhigh",
        }
    }

    pub fn parse(word: &str) -> Option<ThinkingLevel> {
        match word.trim().to_ascii_lowercase().as_str() {
            "off" => Some(ThinkingLevel::Off),
            "auto" => Some(ThinkingLevel::Auto),
            "minimal" => Some(ThinkingLevel::Minimal),
            "low" => Some(ThinkingLevel::Low),
            "medium" => Some(ThinkingLevel::Medium),
            "high" => Some(ThinkingLevel::High),
            "xhigh" => Some(ThinkingLevel::Xhigh),
            _ => None,
        }
    }
}

/// How a prompt behaves when the agent is already streaming.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamingBehavior {
    #[serde(rename = "steer")]
    Steer,
    #[serde(rename = "followUp")]
    FollowUp,
}

/// Queue delivery mode for steering or follow-up messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QueueMode {
    #[serde(rename = "all")]
    All,
    #[serde(rename = "one-at-a-time")]
    OneAtATime,
}

/// Which queue (`steering` or `followUp`) a queued message belongs to in `omp --mode rpc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QueuedMessageKind {
    #[serde(rename = "steering")]
    Steering,
    #[serde(rename = "followUp")]
    FollowUp,
}

/// Goal lifecycle operation for `RpcCommand::Goal` (`get`, `create`, `resume`, `pause`, `drop`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GoalOp {
    Get,
    Create,
    Resume,
    Pause,
    Drop,
}

impl GoalOp {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "get" | "status" => Some(GoalOp::Get),
            "create" | "start" | "new" => Some(GoalOp::Create),
            "resume" => Some(GoalOp::Resume),
            "pause" => Some(GoalOp::Pause),
            "drop" | "clear" | "stop" => Some(GoalOp::Drop),
            _ => None,
        }
    }
}

/// Base64 image source in an RPC prompt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageSource {
    #[serde(rename = "type")]
    pub kind: String,
    pub media_type: String,
    pub data: String,
}

/// Image attachment on an RPC `prompt`, `steer`, or `follow_up` command.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageContent {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(rename = "mimeType", default, skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ImageSource>,
}

impl ImageContent {
    pub fn base64(mime_type: impl Into<String>, data: impl Into<String>) -> ImageContent {
        let mime = mime_type.into();
        let data = data.into();
        ImageContent {
            kind: "image".to_string(),
            data: Some(data.clone()),
            mime_type: Some(mime.clone()),
            source: Some(ImageSource { kind: "base64".to_string(), media_type: mime, data }),
        }
    }
}

/// Serializes `SetSubagentSubscription.enabled` as `"events"` or `"off"` on the wire.
fn serialize_subagent_subscription_level<S: serde::Serializer>(enabled: &bool, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(if *enabled { "events" } else { "off" })
}

/// Deserializes `SetSubagentSubscription` from either `"level": "events"|"progress"|"lifecycle"|"off"` or `"enabled": bool`.
fn deserialize_subagent_subscription_level<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    let val = Value::deserialize(deserializer)?;
    match &val {
        Value::Bool(b) => Ok(*b),
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "events" | "progress" | "lifecycle" | "on" | "true" => Ok(true),
            "off" | "none" | "false" => Ok(false),
            other => Err(serde::de::Error::custom(format!("invalid subagent subscription level: {other}"))),
        },
        _ => Err(serde::de::Error::custom("expected string or boolean for subagent subscription level")),
    }
}

/// A whole number that a frame of omp gives, read as one; anything else is no number, and the frame is still read (`ExtensionUiRequest::Select`).
fn count_if_it_is_one<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<usize>, D::Error> {
    Ok(Value::deserialize(deserializer)?.as_u64().and_then(|count| usize::try_from(count).ok()))
}

/// The places that a frame of omp lists, read as the whole numbers among them; a value that is no list names none.
fn places_that_are_places<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<usize>, D::Error> {
    let listed = Value::deserialize(deserializer)?;
    Ok(listed.as_array().into_iter().flatten().filter_map(|place| place.as_u64().and_then(|place| usize::try_from(place).ok())).collect())
}

/// How much of a message each `message_update` carries (`messageUpdates` of `set_event_filter`, omp 18.4.5). `Full` is what omp writes unless it is
/// asked: the message so far, twice (in `message` and in the `partial` of the event), so the bytes of an answer grow with the square of its length.
/// `Delta` is the message as its role and the event as its increment (`type`, `contentIndex`, `delta`), which is all that the bridge reads of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageUpdates {
    Full,
    Delta,
}

/// Every command accepted by `omp --mode rpc` on stdin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RpcCommand {
    Prompt {
        message: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        images: Vec<ImageContent>,
        #[serde(rename = "streamingBehavior", default, skip_serializing_if = "Option::is_none")]
        streaming_behavior: Option<StreamingBehavior>,
    },
    Steer {
        message: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        images: Vec<ImageContent>,
    },
    FollowUp {
        message: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        images: Vec<ImageContent>,
    },
    Abort,
    AbortAndPrompt {
        message: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        images: Vec<ImageContent>,
    },
    GetState,
    SetModel {
        provider: String,
        #[serde(rename = "modelId")]
        model_id: String,
    },
    CycleModel,
    GetAvailableModels,
    GetAvailableThinkingLevels,
    SetThinkingLevel {
        level: ThinkingLevel,
    },
    CycleThinkingLevel,
    SetSteeringMode {
        mode: QueueMode,
    },
    SetFollowUpMode {
        mode: QueueMode,
    },
    Compact {
        #[serde(rename = "customInstructions", default, skip_serializing_if = "Option::is_none")]
        custom_instructions: Option<String>,
    },
    #[serde(rename = "set_auto_compaction", alias = "set_auto_compact")]
    SetAutoCompact {
        #[serde(alias = "value")]
        enabled: bool,
    },
    SetAutoRetry {
        enabled: bool,
    },
    AbortRetry,
    Bash {
        command: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timeout: Option<u64>,
    },
    AbortBash,
    GetSessionStats,
    Fork {
        #[serde(rename = "entryId")]
        entry_id: String,
    },
    Branch {
        #[serde(rename = "entryId")]
        entry_id: String,
    },
    #[serde(rename = "get_branch_messages", alias = "get_fork_messages")]
    GetForkMessages,
    /// The tree of the session, every entry with its children inside it (omp's `/tree` and `/branch`): its answer is nested deeper than a
    /// parser takes, and is read by `omp_tree`, never as a frame.
    GetTree,
    SwitchSession {
        #[serde(rename = "sessionPath")]
        session_path: String,
    },
    SetSessionName {
        name: String,
    },
    NewSession {
        #[serde(rename = "parentSession", default, skip_serializing_if = "Option::is_none")]
        parent_session: Option<String>,
    },
    GetMessages,
    GetAvailableCommands,
    SetSubagentSubscription {
        #[serde(
            rename = "level",
            alias = "enabled",
            serialize_with = "serialize_subagent_subscription_level",
            deserialize_with = "deserialize_subagent_subscription_level"
        )]
        enabled: bool,
    },
    RemoveQueuedMessage {
        message: String,
        queue: QueuedMessageKind,
    },
    PromoteQueuedMessage {
        message: String,
    },
    Goal {
        op: GoalOp,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        objective: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        token_budget: Option<u64>,
    },
    #[serde(alias = "cancel_job")]
    CancelSubagent {
        #[serde(rename = "subagentId", alias = "jobId", alias = "toolCallId")]
        subagent_id: String,
    },
    SteerSubagent {
        #[serde(rename = "subagentId")]
        subagent_id: String,
        message: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        interrupt: Option<bool>,
    },
    GetSubagents {
        #[serde(rename = "includeCompleted", default, skip_serializing_if = "Option::is_none")]
        include_completed: Option<bool>,
    },
    /// A helper's own file, whole or from a byte: by the id that the roster gives it, or by the path of its file (omp answers `entries` and `messages`).
    GetSubagentMessages {
        #[serde(rename = "subagentId", default, skip_serializing_if = "Option::is_none")]
        subagent_id: Option<String>,
        #[serde(rename = "sessionFile", default, skip_serializing_if = "Option::is_none")]
        session_file: Option<String>,
        #[serde(rename = "fromByte", default, skip_serializing_if = "Option::is_none")]
        from_byte: Option<u64>,
    },
    SetAskDialog {
        enabled: bool,
    },
    SetHostTools {
        tools: Vec<RpcHostToolDef>,
    },
    // The commands that omp added after the 18.6.1 that the audit above was made on (`rpc-types.ts`; 18.6.3 and 18.7.0). A window sends them as a
    // line of its own (`from_engine`), and what comes back is a `response` frame and, for a side question, the frames `btw_delta` and
    // `btw_record` (`RpcEvent`).
    /// `btw`: a side question, answered apart from the session's turns. `record_id` names the topic that it goes on, when it goes on one.
    Btw {
        question: String,
        #[serde(rename = "recordId", default, skip_serializing_if = "Option::is_none")]
        record_id: Option<String>,
    },
    /// `btw_cancel`: stops the side question that runs, or the one that `record_id` names.
    BtwCancel {
        #[serde(rename = "recordId", default, skip_serializing_if = "Option::is_none")]
        record_id: Option<String>,
    },
    /// `get_btw_history`: the side topics of the session, as `btw_record` frames carry them.
    GetBtwHistory,
    /// `get_logout_accounts`: the accounts that are signed in for one provider, of which `logout` takes one.
    GetLogoutAccounts {
        #[serde(rename = "providerId")]
        provider_id: String,
    },
    /// `logout`: signs one account out, by the id that `get_logout_accounts` gave it.
    Logout {
        #[serde(rename = "providerId")]
        provider_id: String,
        #[serde(rename = "credentialId")]
        credential_id: u64,
    },
    /// `set_fast_mode`: turns fast mode on or off for the active model's family. omp answers `{enabled, active}`, and refuses a switch on that the
    /// model cannot take ("Fast mode is unavailable for the current model."). It is what the Fast switch of a Thread sends: the switch is never a
    /// `/fast` typed into a prompt, which a model could answer as words.
    SetFastMode {
        enabled: bool,
    },
    /// `set_slow_mode`: the other way of `set_fast_mode`, for the `/slow` of omp's own screen.
    SetSlowMode {
        enabled: bool,
    },
    /// `abort_and_restore_queue`: stops the turn and gives back what was queued behind it, oldest first, so that a window can put it in the
    /// draft again.
    AbortAndRestoreQueue,
    /// `get_session_lease`: which of these sessions a running omp holds (omp 18.14.1), as `{held, unknown}`. A running process holds the session it is in, so what
    /// is asked about is a session that this omp is NOT in. omp does not refuse a `switch_session` into a held session: it writes a copy of it under a new name and
    /// goes on there, so the person who meant to go on with the old talk is in a copy and nothing says so (`lease_to_ask`).
    GetSessionLease {
        #[serde(rename = "sessionIds")]
        session_ids: Vec<String>,
    },
    /// `set_event_filter` (omp 18.4.5): which events a host wants (`events`, the `type` of each, or the word `null` for all of them: omp wants the key
    /// there and not missing) and how much of a message each update carries (`message_updates`). The bridge sends it when omp says it is ready, with
    /// every event and the increment only, because it reads an update by the `type` and the `delta` of its event and by nothing else. An omp that does
    /// not know the command answers with a failure, which nothing looks at, and goes on as it was.
    SetEventFilter {
        events: Option<Vec<String>>,
        #[serde(rename = "messageUpdates", default, skip_serializing_if = "Option::is_none")]
        message_updates: Option<MessageUpdates>,
    },
    /// `get_login_providers`: the providers that omp can sign in to, each as `{id, name, available, authenticated}`.
    GetLoginProviders,
    /// `login`: signs in to one provider, by the id that `get_login_providers` gave it. omp answers when the sign-in ENDS (a person's walk to a browser: its own wait for a
    /// pasted code is ten minutes) and does not take another command in that time, but the answers to what it asked of the host (`extension_ui_response`).
    Login {
        #[serde(rename = "providerId")]
        provider_id: String,
    },
    /// `navigate_tree`: moves the place of the session (its leaf) to an entry of the tree, inside the one session file, and answers `{cancelled, editorText?}`: `editorText` is
    /// the words of a turn that was gone back to, which omp's own screen puts into its field. The entry is named under both of the names that omp's source gives an entry
    /// (`targetId` in the TUI's own move, `entryId` in the commands that take an entry), because a frame of a real omp for it has not been read: a name it does not use is not looked at.
    NavigateTree {
        #[serde(rename = "targetId")]
        target_id: String,
        #[serde(rename = "entryId")]
        entry_id: String,
        /// Whether omp is to write a summary of the branch that is left, which is a call of a model: its own rewind in place says `false`, and so does the window.
        summarize: bool,
    },
    /// `negotiate_protocol`: the bridge asks for protocol 2 where omp's `ready` offers it (`offers_pieces`). From omp's answer on, a frame that is over 1 MiB comes in pieces
    /// (`rpc_chunk`, up to 64 MiB put together by `Pieces`) and not as a failure (`success: false`) or with its longest texts cut short.
    NegotiateProtocol {
        #[serde(rename = "protocolVersion")]
        protocol_version: u64,
    },
    /// `get_messages_page`: the messages of the session from a place (`cursor`, which the page before gave as `nextCursor`; none for the first) and at most `limit` of them
    /// (256 at the most; a page is some 768 KiB at the most, and a message that is longer is a page of its own). A replay that omp could not send whole is read by these.
    GetMessagesPage {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cursor: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<u64>,
    },
}

impl RpcCommand {
    /// The `type` discriminator of the command on the JSON-lines wire.
    pub fn kind_name(&self) -> &'static str {
        match self {
            RpcCommand::Prompt { .. } => "prompt",
            RpcCommand::Steer { .. } => "steer",
            RpcCommand::FollowUp { .. } => "follow_up",
            RpcCommand::Abort => "abort",
            RpcCommand::AbortAndPrompt { .. } => "abort_and_prompt",
            RpcCommand::GetState => "get_state",
            RpcCommand::SetModel { .. } => "set_model",
            RpcCommand::CycleModel => "cycle_model",
            RpcCommand::GetAvailableModels => "get_available_models",
            RpcCommand::GetAvailableThinkingLevels => "get_available_thinking_levels",
            RpcCommand::SetThinkingLevel { .. } => "set_thinking_level",
            RpcCommand::CycleThinkingLevel => "cycle_thinking_level",
            RpcCommand::SetSteeringMode { .. } => "set_steering_mode",
            RpcCommand::SetFollowUpMode { .. } => "set_follow_up_mode",
            RpcCommand::Compact { .. } => "compact",
            RpcCommand::SetAutoCompact { .. } => "set_auto_compaction",
            RpcCommand::SetAutoRetry { .. } => "set_auto_retry",
            RpcCommand::AbortRetry => "abort_retry",
            RpcCommand::Bash { .. } => "bash",
            RpcCommand::AbortBash => "abort_bash",
            RpcCommand::GetSessionStats => "get_session_stats",
            RpcCommand::Fork { .. } => "fork",
            RpcCommand::Branch { .. } => "branch",
            RpcCommand::GetForkMessages => "get_branch_messages",
            RpcCommand::GetTree => "get_tree",
            RpcCommand::SwitchSession { .. } => "switch_session",
            RpcCommand::SetSessionName { .. } => "set_session_name",
            RpcCommand::NewSession { .. } => "new_session",
            RpcCommand::GetMessages => "get_messages",
            RpcCommand::GetAvailableCommands => "get_available_commands",
            RpcCommand::SetSubagentSubscription { .. } => "set_subagent_subscription",
            RpcCommand::RemoveQueuedMessage { .. } => "remove_queued_message",
            RpcCommand::PromoteQueuedMessage { .. } => "promote_queued_message",
            RpcCommand::Goal { .. } => "goal",
            RpcCommand::CancelSubagent { .. } => "cancel_subagent",
            RpcCommand::SteerSubagent { .. } => "steer_subagent",
            RpcCommand::GetSubagents { .. } => "get_subagents",
            RpcCommand::GetSubagentMessages { .. } => "get_subagent_messages",
            RpcCommand::SetAskDialog { .. } => "set_ask_dialog",
            RpcCommand::SetHostTools { .. } => "set_host_tools",
            RpcCommand::Btw { .. } => "btw",
            RpcCommand::BtwCancel { .. } => "btw_cancel",
            RpcCommand::GetBtwHistory => "get_btw_history",
            RpcCommand::GetLogoutAccounts { .. } => "get_logout_accounts",
            RpcCommand::Logout { .. } => "logout",
            RpcCommand::SetFastMode { .. } => "set_fast_mode",
            RpcCommand::SetSlowMode { .. } => "set_slow_mode",
            RpcCommand::AbortAndRestoreQueue => "abort_and_restore_queue",
            RpcCommand::GetSessionLease { .. } => "get_session_lease",
            RpcCommand::SetEventFilter { .. } => "set_event_filter",
            RpcCommand::GetLoginProviders => "get_login_providers",
            RpcCommand::Login { .. } => "login",
            RpcCommand::NavigateTree { .. } => "navigate_tree",
            RpcCommand::NegotiateProtocol { .. } => "negotiate_protocol",
            RpcCommand::GetMessagesPage { .. } => "get_messages_page",
        }
    }

    pub fn into_frame(self, id: impl Into<String>) -> RpcCommandFrame {
        RpcCommandFrame { id: Some(id.into()), command: self }
    }
}

/// A command frame with an optional request correlation `id` sent to `omp --mode rpc` on stdin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RpcCommandFrame {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(flatten)]
    pub command: RpcCommand,
}

impl RpcCommandFrame {
    pub fn to_json_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// Reply frame sent on stdin to answer an `extension_ui_request` dialog from `omp --mode rpc`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtensionUiResponse {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancelled: Option<bool>,
    /// What omp's `ask` dialog takes (fix187 t3): one `{id, selectedOptions, customInput?}` for each question, in order (`ask_answers`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<Value>,
    /// What omp 19.1.0's `form` dialog takes: ONE object of the form's own control names (`omp_form`), a string, a number or a list of strings for each.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl ExtensionUiResponse {
    pub fn value(id: impl Into<String>, value: impl Into<String>) -> ExtensionUiResponse {
        ExtensionUiResponse {
            kind: "extension_ui_response".to_string(),
            id: id.into(),
            value: Some(value.into()),
            confirmed: None,
            cancelled: None,
            answers: None,
            data: None,
        }
    }

    pub fn confirmed(id: impl Into<String>, confirmed: bool) -> ExtensionUiResponse {
        ExtensionUiResponse {
            kind: "extension_ui_response".to_string(),
            id: id.into(),
            value: None,
            confirmed: Some(confirmed),
            cancelled: None,
            answers: None,
            data: None,
        }
    }

    pub fn answers(id: impl Into<String>, answers: Value) -> ExtensionUiResponse {
        ExtensionUiResponse {
            kind: "extension_ui_response".to_string(),
            id: id.into(),
            value: None,
            confirmed: None,
            cancelled: None,
            answers: Some(answers),
            data: None,
        }
    }

    /// The answer of a `form`: the object of what each control of it was answered with.
    pub fn form(id: impl Into<String>, data: serde_json::Map<String, Value>) -> ExtensionUiResponse {
        ExtensionUiResponse {
            kind: "extension_ui_response".to_string(),
            id: id.into(),
            value: None,
            confirmed: None,
            cancelled: None,
            answers: None,
            data: Some(Value::Object(data)),
        }
    }

    pub fn cancelled(id: impl Into<String>) -> ExtensionUiResponse {
        ExtensionUiResponse {
            kind: "extension_ui_response".to_string(),
            id: id.into(),
            value: None,
            confirmed: None,
            cancelled: Some(true),
            answers: None,
            data: None,
        }
    }

    pub fn to_json_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// Definition of a host tool registered with `omp --mode rpc` via `set_host_tools`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RpcHostToolDef {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub description: String,
    #[serde(default)]
    pub parameters: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
}

/// Reply frame sent on stdin to answer a `host_tool_call` event from `omp --mode rpc`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HostToolResult {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    pub result: Value,
    #[serde(rename = "isError", default, skip_serializing_if = "Option::is_none")]
    pub is_error: Option<bool>,
}

impl HostToolResult {
    pub fn ok(id: impl Into<String>, result: Value) -> HostToolResult {
        HostToolResult {
            kind: "host_tool_result".to_string(),
            id: id.into(),
            result,
            is_error: None,
        }
    }

    pub fn error(id: impl Into<String>, message: impl Into<String>) -> HostToolResult {
        let msg = message.into();
        HostToolResult {
            kind: "host_tool_result".to_string(),
            id: id.into(),
            result: json!({
                "content": [{"type": "text", "text": msg}],
            }),
            is_error: Some(true),
        }
    }

    pub fn to_json_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// Reply frame sent on stdin to answer a `host_uri_request` event from `omp --mode rpc`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HostUriResult {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl HostUriResult {
    pub fn ok(id: impl Into<String>, data: Value) -> HostUriResult {
        HostUriResult {
            kind: "host_uri_result".to_string(),
            id: id.into(),
            data: Some(data),
            error: None,
        }
    }

    pub fn error(id: impl Into<String>, error: impl Into<String>) -> HostUriResult {
        HostUriResult {
            kind: "host_uri_result".to_string(),
            id: id.into(),
            data: None,
            error: Some(error.into()),
        }
    }

    pub fn to_json_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// Option metadata on a `select` dialog request.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionOptionDetail {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// `extension_ui_request` payloads emitted by `omp --mode rpc` on stdout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method")]
pub enum ExtensionUiRequest {
    #[serde(rename = "select")]
    Select {
        id: String,
        title: String,
        #[serde(default)]
        options: Vec<String>,
        #[serde(rename = "optionDetails", default, skip_serializing_if = "Vec::is_empty")]
        option_details: Vec<ExtensionOptionDetail>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timeout: Option<u64>,
        /// omp 19.0.0 asks a choice of MANY as this one `select`, asked again after every pick, and says so with this key and the next: how many rows from
        /// the first can be ticked (the row after them ends the question) and which of them stand ticked now (`Ticks`). Both are read leniently: a frame whose
        /// key has a shape that is not known stays a plain `select` that is answered, and never one that cannot be read, which would hold omp's turn.
        #[serde(rename = "markableCount", default, skip_serializing_if = "Option::is_none", deserialize_with = "count_if_it_is_one")]
        markable_count: Option<usize>,
        #[serde(rename = "checkedIndices", default, skip_serializing_if = "Vec::is_empty", deserialize_with = "places_that_are_places")]
        checked_indices: Vec<usize>,
    },
    #[serde(rename = "confirm")]
    Confirm {
        id: String,
        title: String,
        #[serde(default)]
        message: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timeout: Option<u64>,
    },
    #[serde(rename = "input")]
    Input {
        id: String,
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placeholder: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timeout: Option<u64>,
        /// The answer is a secret (a key, a password): omp 18.13.2 says so in the frame, and a host is to show the field masked and keep the
        /// answer out of everything it records. The shape is read from omp 18.16.0's own text with `strings`, not from a recorded wire.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        secret: bool,
    },
    #[serde(rename = "editor")]
    Editor {
        id: String,
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prefill: Option<String>,
        #[serde(rename = "promptStyle", default, skip_serializing_if = "Option::is_none")]
        prompt_style: Option<bool>,
    },
    #[serde(rename = "notify")]
    Notify {
        id: String,
        message: String,
        #[serde(rename = "notifyType", default, skip_serializing_if = "Option::is_none")]
        notify_type: Option<String>,
    },
    #[serde(rename = "setStatus")]
    SetStatus {
        id: String,
        #[serde(rename = "statusKey")]
        status_key: String,
        #[serde(rename = "statusText", default, skip_serializing_if = "Option::is_none")]
        status_text: Option<String>,
    },
    #[serde(rename = "setWidget")]
    SetWidget {
        id: String,
        #[serde(rename = "widgetKey")]
        widget_key: String,
        #[serde(rename = "widgetLines", default, skip_serializing_if = "Option::is_none")]
        widget_lines: Option<Vec<String>>,
        #[serde(rename = "widgetPlacement", default, skip_serializing_if = "Option::is_none")]
        widget_placement: Option<String>,
    },
    #[serde(rename = "setTitle")]
    SetTitle {
        id: String,
        title: String,
    },
    #[serde(rename = "ask")]
    Ask {
        id: String,
        #[serde(default)]
        questions: Vec<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timeout: Option<u64>,
    },
    #[serde(rename = "cancel")]
    Cancel {
        id: String,
        #[serde(rename = "targetId")]
        target_id: String,
    },
    #[serde(rename = "open_url", alias = "openUrl")]
    OpenUrl {
        id: String,
        url: String,
        /// What omp says to do on the page of a sign-in (the code to enter, for a flow that shows one): said in the Thread with the address.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instructions: Option<String>,
    },
    #[serde(rename = "set_editor_text", alias = "setEditorText")]
    SetEditorText {
        id: String,
        text: String,
    },
    /// omp 19.1.0's `ask` tool: the WHOLE of its questions as one HTML `<form>` (`omp_form` reads it and asks it as a card, field after field). The answer is one `data` object
    /// (`ExtensionUiResponse::form`); omp owns `timeout` (it sends a `cancel` for this id, and submits the form's own defaults).
    #[serde(rename = "form")]
    Form {
        id: String,
        #[serde(default)]
        html: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timeout: Option<u64>,
        /// Where the bridge asks this form AGAIN, for the fields that broke a rule of it (`omp_form::Retry`). Never on the wire: omp's frame has no such key.
        #[serde(skip)]
        retry: Option<Box<crate::acp::omp_form::Retry>>,
    },
    /// A method that no variant above names (a later omp adds more). Only the name of the method is told, so none of its fields is read and the
    /// line is never refused for them. The bridge cancels one that has an id at once, because omp holds its turn until an ask is answered, and tells the Thread that omp asked
    /// for something this build cannot show yet (`from_rpc_defer_host_tool`). It stays the LAST variant: `other` takes every name that the variants before it do not.
    #[serde(other)]
    Unknown,
}

impl ExtensionUiRequest {
    pub fn id(&self) -> &str {
        match self {
            ExtensionUiRequest::Select { id, .. }
            | ExtensionUiRequest::Confirm { id, .. }
            | ExtensionUiRequest::Input { id, .. }
            | ExtensionUiRequest::Editor { id, .. }
            | ExtensionUiRequest::Notify { id, .. }
            | ExtensionUiRequest::SetStatus { id, .. }
            | ExtensionUiRequest::SetWidget { id, .. }
            | ExtensionUiRequest::SetTitle { id, .. }
            | ExtensionUiRequest::Ask { id, .. }
            | ExtensionUiRequest::Cancel { id, .. }
            | ExtensionUiRequest::OpenUrl { id, .. }
            | ExtensionUiRequest::SetEditorText { id, .. }
            | ExtensionUiRequest::Form { id, .. } => id,
            // None of its fields is kept: the id to answer it by is read from the line itself (`cancel_for_unread_dialog`), and nothing here waits for one.
            ExtensionUiRequest::Unknown => "",
        }
    }

    pub fn is_dialog(&self) -> bool {
        matches!(
            self,
            ExtensionUiRequest::Select { .. }
                | ExtensionUiRequest::Confirm { .. }
                | ExtensionUiRequest::Input { .. }
                | ExtensionUiRequest::Editor { .. }
                | ExtensionUiRequest::Ask { .. }
                | ExtensionUiRequest::Form { .. }
        )
    }
}

/// Streaming assistant message delta inside `message_update`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AssistantMessageEvent {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<String>,
    #[serde(rename = "contentIndex", default, skip_serializing_if = "Option::is_none")]
    pub content_index: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Every event frame emitted by `omp --mode rpc` on stdout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum RpcEvent {
    #[serde(rename = "ready")]
    Ready {
        #[serde(rename = "protocolVersion", default)]
        protocol_version: Option<u64>,
        /// What omp says it can speak and take of a frame, as it wrote it: the bridge asks for protocol 2 only where all three are what it reads (`offers_pieces`).
        #[serde(rename = "supportedProtocolVersions", default, skip_serializing_if = "Value::is_null")]
        supported_protocol_versions: Value,
        #[serde(rename = "maxFrameBytes", default, skip_serializing_if = "Value::is_null")]
        max_frame_bytes: Value,
        #[serde(rename = "maxReassembledFrameBytes", default, skip_serializing_if = "Value::is_null")]
        max_reassembled_frame_bytes: Value,
    },
    #[serde(rename = "available_commands_update")]
    AvailableCommandsUpdate {
        #[serde(default)]
        commands: Vec<Value>,
    },
    #[serde(rename = "agent_start")]
    AgentStart,
    #[serde(rename = "agent_end")]
    AgentEnd {
        #[serde(default)]
        messages: Vec<Value>,
        /// What omp says of the end, read as words of any type (a newer omp or a stranger may write a key of another kind, and the end of a turn is still the end): whether the run
        /// YIELDED, which omp's own `prompt_result` follows (`yielded`, and for a session that omits it `isTerminal`, false where a continuation or an async delivery remains), and
        /// whether the only thing that could resume the agent is the result of a background job (`awaitingAsyncWork`).
        #[serde(default, skip_serializing_if = "Value::is_null")]
        yielded: Value,
        #[serde(rename = "isTerminal", default, skip_serializing_if = "Value::is_null")]
        is_terminal: Value,
        #[serde(rename = "awaitingAsyncWork", default, skip_serializing_if = "Value::is_null")]
        awaiting_async_work: Value,
    },
    #[serde(rename = "turn_start")]
    TurnStart,
    #[serde(rename = "turn_end")]
    TurnEnd {
        #[serde(default)]
        message: Value,
        #[serde(rename = "toolResults", default)]
        tool_results: Vec<Value>,
    },
    #[serde(rename = "message_start")]
    MessageStart {
        #[serde(rename = "messageId", default)]
        message_id: Option<String>,
        #[serde(default)]
        message: Value,
    },
    #[serde(rename = "message_update")]
    MessageUpdate {
        #[serde(rename = "messageId", default)]
        message_id: Option<String>,
        #[serde(default)]
        message: Value,
        #[serde(rename = "assistantMessageEvent")]
        assistant_message_event: AssistantMessageEvent,
    },
    #[serde(rename = "message_end")]
    MessageEnd {
        #[serde(rename = "messageId", default)]
        message_id: Option<String>,
        #[serde(default)]
        message: Value,
    },
    #[serde(rename = "tool_execution_start")]
    ToolExecutionStart {
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
        #[serde(rename = "toolName")]
        tool_name: String,
        #[serde(default)]
        args: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        intent: Option<String>,
    },
    #[serde(rename = "tool_execution_update")]
    ToolExecutionUpdate {
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
        #[serde(rename = "toolName")]
        tool_name: String,
        #[serde(default)]
        args: Value,
        #[serde(rename = "partialResult", default)]
        partial_result: Value,
    },
    #[serde(rename = "tool_execution_end")]
    ToolExecutionEnd {
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
        #[serde(rename = "toolName")]
        tool_name: String,
        #[serde(default)]
        result: Value,
        #[serde(rename = "isError", default)]
        is_error: bool,
    },
    #[serde(rename = "auto_compaction_start")]
    AutoCompactionStart {
        #[serde(default)]
        reason: String,
        #[serde(default)]
        action: Option<String>,
    },
    #[serde(rename = "auto_compaction_end")]
    AutoCompactionEnd {
        #[serde(default)]
        action: Option<String>,
        #[serde(default)]
        result: Value,
        #[serde(default)]
        aborted: bool,
        #[serde(rename = "willRetry", default)]
        will_retry: bool,
        #[serde(rename = "errorMessage", default)]
        error_message: Option<String>,
        #[serde(default)]
        skipped: Option<bool>,
    },
    #[serde(rename = "auto_retry_start")]
    AutoRetryStart {
        attempt: u64,
        #[serde(rename = "maxAttempts")]
        max_attempts: u64,
        #[serde(rename = "delayMs")]
        delay_ms: u64,
        #[serde(rename = "errorMessage")]
        error_message: String,
    },
    #[serde(rename = "auto_retry_end")]
    AutoRetryEnd {
        success: bool,
        attempt: u64,
        #[serde(rename = "finalError", default)]
        final_error: Option<String>,
    },
    #[serde(rename = "extension_ui_request")]
    ExtensionUiRequest(ExtensionUiRequest),
    #[serde(rename = "prompt_result")]
    PromptResult {
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        status: String,
        #[serde(default)]
        error: Option<Value>,
        #[serde(rename = "agentInvoked", default)]
        agent_invoked: Option<bool>,
        #[serde(rename = "sessionSettled", default)]
        session_settled: Option<bool>,
    },
    #[serde(rename = "session_settled")]
    SessionSettled {
        #[serde(rename = "promptId", default)]
        prompt_id: Option<String>,
        #[serde(default)]
        status: Option<String>,
    },
    #[serde(rename = "command_output", alias = "extension_command_output")]
    CommandOutput {
        #[serde(default)]
        command: Option<String>,
        #[serde(default)]
        text: String,
    },
    #[serde(rename = "host_tool_call")]
    HostToolCall {
        id: String,
        #[serde(rename = "toolCallId", default)]
        tool_call_id: Option<String>,
        #[serde(rename = "toolName")]
        tool_name: String,
        #[serde(default, alias = "arguments")]
        args: Value,
    },
    #[serde(rename = "host_tool_cancel")]
    HostToolCancel {
        #[serde(default)]
        id: Option<String>,
        #[serde(rename = "targetId")]
        target_id: String,
    },
    #[serde(rename = "host_uri_request")]
    HostUriRequest {
        id: String,
        action: String,
        uri: String,
        #[serde(default)]
        options: Option<Value>,
    },
    #[serde(rename = "host_uri_cancel")]
    HostUriCancel {
        #[serde(default)]
        id: Option<String>,
        #[serde(rename = "targetId")]
        target_id: String,
    },
    #[serde(rename = "queue_update")]
    QueueUpdate {
        #[serde(default)]
        steering: Vec<String>,
        #[serde(rename = "followUp", default)]
        follow_up: Vec<String>,
    },
    #[serde(rename = "goal_updated")]
    GoalUpdated {
        #[serde(default)]
        goal: Value,
        #[serde(default)]
        state: Option<Value>,
    },
    #[serde(rename = "config_update")]
    ConfigUpdate {
        #[serde(default)]
        model: Option<Value>,
        #[serde(rename = "thinkingLevel", default)]
        thinking_level: Option<String>,
        #[serde(rename = "fastMode", alias = "fastModeEnabled", default)]
        fast_mode: Option<bool>,
        #[serde(rename = "serviceTier", default)]
        service_tier: Option<String>,
    },
    #[serde(rename = "model_changed")]
    ModelChanged {
        #[serde(default)]
        model: Option<Value>,
    },
    #[serde(rename = "thinking_level_changed")]
    ThinkingLevelChanged {
        #[serde(rename = "thinkingLevel", default)]
        thinking_level: Option<String>,
        #[serde(default)]
        configured: Option<String>,
        #[serde(default)]
        resolved: Option<String>,
    },
    #[serde(rename = "session_info_update")]
    SessionInfoUpdate {
        #[serde(rename = "sessionId", default)]
        session_id: Option<String>,
        #[serde(default)]
        title: Option<String>,
    },
    #[serde(rename = "notice")]
    Notice {
        #[serde(alias = "severity", default)]
        level: Option<String>,
        #[serde(alias = "text", default)]
        message: String,
        #[serde(default)]
        source: Option<String>,
    },
    /// Text that is added to the answer of the side question `record_id` (omp 18.6.3).
    #[serde(rename = "btw_delta")]
    BtwDelta {
        #[serde(rename = "recordId", default)]
        record_id: String,
        #[serde(default)]
        delta: String,
    },
    /// The side topic as it is, on every change of its life: begun, answered, cancelled, failed (omp 18.6.3).
    #[serde(rename = "btw_record")]
    BtwRecord {
        #[serde(default)]
        record: Value,
    },
    /// omp put another model in the place of one that failed (omp 18.6.1, `fix185` t4, b744): the one that failed, the one that takes its
    /// place, which of omp's models it is (`default`, `plan` ...) and why, when omp says.
    #[serde(rename = "retry_fallback_applied")]
    RetryFallbackApplied {
        #[serde(default)]
        from: String,
        #[serde(default)]
        to: String,
        #[serde(default)]
        role: String,
        #[serde(default)]
        reason: Option<String>,
    },
    /// The model that took the place of another answered. Read and not worded: the note of `retry_fallback_applied` said it.
    #[serde(rename = "retry_fallback_succeeded")]
    RetryFallbackSucceeded,
    /// A rule of omp's (TTSR) matched what the model was writing, one event for each violation. `rules` are omp's own objects: only their
    /// names are said.
    #[serde(rename = "ttsr_triggered")]
    TtsrTriggered {
        #[serde(default)]
        rules: Vec<Value>,
    },
    /// omp reminds the model of its todo list. Read and not worded: the list is the one that the `todo` tool already told.
    #[serde(rename = "todo_reminder")]
    TodoReminder,
    /// omp cleared its todo list: the window clears its own and says so.
    #[serde(rename = "todo_auto_clear")]
    TodoAutoClear,
    /// A message from another agent through omp's IRC: a custom message of the session, whose words are in its `details` (`irc_words`). It is a note of the Thread.
    #[serde(rename = "irc_message")]
    IrcMessage {
        #[serde(default)]
        message: Value,
    },
    /// The warnings about omp's configuration changed. Read and not worded: the settings sheet reads the file itself.
    #[serde(rename = "config_warnings_changed")]
    ConfigWarningsChanged,
    /// A refresh of the provider's prompt cache began. Read and not worded: it is omp's upkeep and no event of the Thread.
    #[serde(rename = "cache_warming_start")]
    CacheWarmingStart,
    /// The refresh of the prompt cache that `cache_warming_start` announced ended. Read and not worded, as it.
    #[serde(rename = "cache_warming_end")]
    CacheWarmingEnd,
    /// The advisor model gave the turn back. Read and not worded.
    #[serde(rename = "advisor_yielded")]
    AdvisorYielded,
    /// A manual compaction began (omp 18.13.3: the RPC `compact`, omp's own `/compact`, an extension's `ctx.compact()`); `mode` names the way of
    /// compacting when there is one. Told as a compaction that omp starts by itself is (`manual_compaction_as_auto`), unless it is the person's own.
    #[serde(rename = "manual_compaction_start")]
    ManualCompactionStart {
        #[serde(default)]
        mode: Option<String>,
    },
    /// The compaction that `manual_compaction_start` announced is over. omp gives a skipped one and an aborted one their words in `errorMessage`, and
    /// they are no failure (`manual_compaction_as_auto`).
    #[serde(rename = "manual_compaction_end")]
    ManualCompactionEnd {
        #[serde(default)]
        result: Value,
        #[serde(default)]
        aborted: bool,
        #[serde(default)]
        skipped: Option<bool>,
        #[serde(rename = "errorMessage", default)]
        error_message: Option<String>,
    },
}

/// A command `response` frame emitted by `omp --mode rpc` on stdout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RpcResponseFrame {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub command: String,
    pub success: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// Any JSON line received from `omp --mode rpc` on stdout.
#[derive(Clone, Debug, PartialEq)]
pub enum RpcStdoutFrame {
    Response(RpcResponseFrame),
    Event(RpcEvent),
    Subagent(Value),
    /// A piece of a frame that omp cut in protocol 2 (`rpc_chunk`): the bridge puts the pieces together (`Pieces`) and reads the frame that they make.
    Chunk(RpcChunkFrame),
}

/// One piece of a frame that omp cut in protocol 2 (`RpcChunkFrame` of `rpc-types.ts`): the bytes of the frame's JSON from `index` times 256 KiB on, as base64.
/// Every piece of a frame has the same `chunkId`, `count` and `byteLength` (the length of the whole frame in bytes).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RpcChunkFrame {
    #[serde(rename = "chunkId")]
    pub chunk_id: String,
    pub index: u64,
    pub count: u64,
    #[serde(rename = "byteLength")]
    pub byte_length: u64,
    pub data: String,
}

/// The least that a frame is when omp cuts it in pieces: a frame under 1 MiB is written whole (`MAX_RPC_FRAME_BYTES` of omp's `rpc-frame.ts`).
const RPC_FRAME_BYTES: u64 = 1 << 20;
/// The most that the pieces of one frame make together (`MAX_RPC_REASSEMBLED_BYTES`): a frame that is longer is not cut, and omp writes a failure in its place.
const RPC_WHOLE_BYTES: u64 = 64 << 20;
/// The most bytes of the frame that one piece holds (`RPC_CHUNK_PAYLOAD_BYTES`), before they are written as base64.
const RPC_PIECE_BYTES: usize = 256 << 10;
/// The most pieces that a frame is cut in, which is what 64 MiB comes to in pieces of 256 KiB.
const RPC_PIECES_MOST: u64 = RPC_WHOLE_BYTES.div_ceil(RPC_PIECE_BYTES as u64);
/// The longest name that a frame in pieces has (`chunkId`), in characters.
const RPC_CHUNK_ID_CHARS: usize = 128;

/// Whether omp's `ready` offers what the bridge reads of protocol 2: 2 among the protocols that it speaks, and the frame that is cut and the frame that the pieces make
/// as `RPC_FRAME_BYTES` and `RPC_WHOLE_BYTES` say (omp's own client asks for protocol 2 on the same three facts). An omp that says anything else is left in protocol 1.
fn offers_pieces(supported: &Value, max_frame: &Value, max_whole: &Value) -> bool {
    supported.as_array().is_some_and(|versions| versions.iter().any(|version| version.as_u64() == Some(2)))
        && max_frame.as_u64() == Some(RPC_FRAME_BYTES)
        && max_whole.as_u64() == Some(RPC_WHOLE_BYTES)
}

/// The bytes that `text` is as base64 of the standard alphabet, with its padding and no other character, and with the bits that the padding leaves unused all zero: the one
/// way that each string of bytes is written, and what `Buffer.from(text, "base64")` of omp's own decoder takes. None for any other text, and for none.
fn base64_canonical(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return None;
    }
    let padding = bytes.iter().rev().take_while(|byte| **byte == b'=').count();
    if padding > 2 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0u32);
    for &byte in &bytes[..bytes.len() - padding] {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = (held << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    (held == 0).then_some(out)
}

/// What one piece of a frame comes to (`Pieces::put`).
enum Put {
    /// It is held with the pieces before it, for the ones that follow.
    Held,
    /// It was the last: the frame that the pieces make, as the line of text that omp wrote.
    Whole(String),
    /// It is not what omp writes, or does not fit the pieces that were held: those are let go of, and so is this one.
    Wrong,
}

/// The frame that omp is cutting (protocol 2), as far as its pieces have come. omp writes the pieces of a frame one after another with no other frame between them, and its
/// own decoder (`RpcFrameDecoder` of `rpc-frame.ts`) takes exactly these; the bridge makes the same checks, so that no piece that omp's own client would refuse is believed.
#[derive(Default)]
struct Pieces {
    held: Option<HeldPieces>,
}

struct HeldPieces {
    chunk_id: String,
    count: u64,
    length: u64,
    next: u64,
    bytes: Vec<u8>,
}

impl std::fmt::Debug for Pieces {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Pieces").field("held", &self.held.as_ref().map(|held| (held.next, held.count))).finish()
    }
}

impl Pieces {
    /// Puts a piece with the ones before it. A piece that is wrong ends the frame that was held: nothing of it is told.
    fn put(&mut self, piece: &RpcChunkFrame) -> Put {
        let held = self.held.take();
        let fits = !piece.chunk_id.is_empty()
            && piece.chunk_id.chars().count() <= RPC_CHUNK_ID_CHARS
            && (2..=RPC_PIECES_MOST).contains(&piece.count)
            && piece.index < piece.count
            && (RPC_FRAME_BYTES..=RPC_WHOLE_BYTES).contains(&piece.byte_length);
        // A piece holds 256 KiB at the most, and base64 of that is 4/3 as long: a longer text is not decoded.
        if !fits || piece.data.len() > RPC_PIECE_BYTES.div_ceil(3) * 4 {
            return Put::Wrong;
        }
        let Some(bytes) = base64_canonical(&piece.data).filter(|bytes| bytes.len() <= RPC_PIECE_BYTES) else {
            return Put::Wrong;
        };
        let mut held = match held {
            Some(held) => held,
            None if piece.index == 0 => {
                let mut room = Vec::new();
                if room.try_reserve_exact(piece.byte_length as usize).is_err() {
                    return Put::Wrong;
                }
                HeldPieces { chunk_id: piece.chunk_id.clone(), count: piece.count, length: piece.byte_length, next: 0, bytes: room }
            }
            None => return Put::Wrong,
        };
        if held.chunk_id != piece.chunk_id || held.count != piece.count || held.length != piece.byte_length || held.next != piece.index {
            return Put::Wrong;
        }
        held.bytes.extend_from_slice(&bytes);
        held.next += 1;
        if held.bytes.len() as u64 > held.length {
            return Put::Wrong;
        }
        if held.next < held.count {
            self.held = Some(held);
            return Put::Held;
        }
        if held.bytes.len() as u64 != held.length {
            return Put::Wrong;
        }
        String::from_utf8(held.bytes).map_or(Put::Wrong, Put::Whole)
    }

    /// A frame that is no piece came while a frame was being put together: that frame will not be finished, and is let go of. True when there was one.
    fn cut_off(&mut self) -> bool {
        self.held.take().is_some()
    }
}

/// Maximum byte length of a single JSON line accepted by `parse_command` or `parse_stdout_frame` (2 MiB).
pub const MAX_RPC_LINE_BYTES: usize = 2 * 1024 * 1024;

/// What the notice of a compaction that failed begins with (`Compaction failed: <why>`), which the engine knows again: the frame that ends the compaction
/// after it need not say it a second time.
pub const COMPACTION_FAILED: &str = "Compaction failed";

/// What a Thread says of a message of omp that was longer than `MAX_RPC_LINE_BYTES` and was left out (the engine says it once for a turn,
/// `Engine::frame_left_out`). The bound in it is written from the constant, so the line and the bound cannot say two things.
pub fn left_out_words() -> String {
    format!("\u{2026} a message of more than {} MiB from omp is left out", MAX_RPC_LINE_BYTES >> 20)
}

/// The longest note that an IRC message is, in characters: the words are another agent's and a note is one line of the Thread.
const IRC_NOTE_MOST: usize = 300;

/// What the Thread says of an IRC message that omp tells (`irc_message`): who wrote and what, as one quiet line. `irc:incoming` is a message that reached the
/// agent (`IRC from Scout: ...`; the words are `details.message`) and `irc:relay` one that passed between two helpers (`IRC Scout -> Reader: ...`; the words
/// are `details.body`). `content` is the envelope that the model reads, not words for people, and is not used. A card with no sender, no words or no
/// details says nothing. They are another agent's words, so each piece is one line without what turns it round (`wire::tidy`) and the note is cut whole.
pub(super) fn irc_words(message: &Value) -> Option<String> {
    let details = message.get("details")?;
    let one = |key: &str| details.get(key).and_then(Value::as_str).and_then(|text| crate::wire::tidy(text, IRC_NOTE_MOST));
    let from = one("from")?;
    let note = match message.get("customType").and_then(Value::as_str) {
        Some("irc:incoming") => format!("IRC from {from}: {}", one("message")?),
        Some("irc:relay") => format!("IRC {from} -> {}: {}", one("to")?, one("body")?),
        _ => return None,
    };
    crate::wire::tidy(&note, IRC_NOTE_MOST)
}

/// The words that omp's `success: false` carries when a frame would be over what it sends in one answer: 1 MiB in protocol 1, and 64 MiB in protocol 2.
const TRANSPORT_LIMIT: &str = "exceeded the transport limit";

/// What a card says when omp would not send the file of a helper (a failed `get_subagent_messages`): that it could not be read here, why, and the way on.
/// The file of a long helper is over what omp sends in one answer (`limit`: 1 MiB, or 64 MiB once protocol 2 is agreed), which is the failure that comes in practice, so it is said
/// in plain words, and a second press would only meet it again: the way on is to ask the agent, which was told what the helper found. Another failure says omp's own
/// words (the agent's text: one line, cut, and without the characters that turn a line round) and the way on is the chip, which stays.
pub(super) fn helper_read_failed_words(error: Option<&str>, limit: &str) -> String {
    let head = "Could not read this subagent here";
    let again = "Press Transcript to try again";
    match error.map(str::trim).filter(|error| !error.is_empty()) {
        Some(error) if error.contains(TRANSPORT_LIMIT) => {
            crate::io_words::with_next(&format!("{head}: it is over the {limit} that omp sends in one answer"), "Ask the agent what the subagent found")
        }
        Some(error) => {
            let said = crate::wire::tidy(error, 200).map_or_else(|| head.to_string(), |why| format!("{head}: {why}"));
            crate::io_words::with_next(&said, again)
        }
        None => crate::io_words::with_next(head, again),
    }
}

/// What one message of omp's own file says, as updates of the Thread: the words of the user and of the assistant, its thinking, its calls and what they
/// printed. The session's own `get_messages` and the file of a helper (`get_subagent_messages`) are read with the same words, so that a message says the
/// same in both.
pub(super) fn message_updates(inner: &Value) -> Vec<Value> {
    let mut updates = Vec::new();
    let role = inner.get("role").and_then(Value::as_str).unwrap_or_default();
    match role {
        "user" | "assistant" => {
            let update_kind = if role == "user" { "user_message_chunk" } else { "agent_message_chunk" };
            if let Some(text) = inner.get("content").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                updates.push(json!({"sessionUpdate": update_kind, "content": {"type": "text", "text": text}}));
            } else if let Some(blocks) = inner.get("content").and_then(Value::as_array) {
                for block in blocks {
                    match block.get("type").and_then(Value::as_str) {
                        Some("thinking" | "reasoning") if role == "assistant" => {
                            if let Some(thought) = block.get("thinking").or_else(|| block.get("text")).and_then(Value::as_str).filter(|s| !s.is_empty()) {
                                updates.push(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": thought}}));
                            }
                        }
                        Some("toolCall" | "tool_use" | "tool-call") if role == "assistant" => {
                            if let Some(call_id) = block.get("id").or_else(|| block.get("toolCallId")).and_then(Value::as_str).filter(|s| !s.is_empty()) {
                                let name = block.get("name").and_then(Value::as_str).unwrap_or("tool");
                                let args = block.get("arguments").or_else(|| block.get("input")).cloned().unwrap_or_else(|| json!({}));
                                let intent = block.get("intent").and_then(Value::as_str);
                                let title = tool_title(name, &args, intent);
                                let kind = tool_kind_for(name, &args);
                                updates.push(json!({
                                    "sessionUpdate": "tool_call",
                                    "toolCallId": call_id,
                                    "name": name,
                                    "title": title,
                                    "kind": kind,
                                    "status": "in_progress",
                                    "rawInput": args
                                }));
                            }
                        }
                        _ => {
                            if let Some(text) = block.get("text").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                                updates.push(json!({"sessionUpdate": update_kind, "content": {"type": "text", "text": text}}));
                            }
                        }
                    }
                }
            }
        }
        "toolResult" => {
            if let Some(call_id) = inner.get("toolCallId").or_else(|| inner.get("tool_call_id")).and_then(Value::as_str).filter(|s| !s.is_empty()) {
                let is_err = inner.get("isError").and_then(Value::as_bool).unwrap_or(false);
                let mut content = Vec::new();
                if let Some(s) = inner.get("content").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    content.push(json!({"type": "content", "content": {"type": "text", "text": s}}));
                } else if let Some(blocks) = inner.get("content").and_then(Value::as_array) {
                    for block in blocks {
                        if let Some(text) = block.get("text").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                            content.push(json!({"type": "content", "content": {"type": "text", "text": text}}));
                        } else if block.get("type").and_then(Value::as_str) == Some("image")
                            && let Some(picture) = picture_block(block)
                        {
                            content.push(picture);
                        }
                    }
                }
                let mut update = json!({
                    "sessionUpdate": "tool_call_update",
                    "toolCallId": call_id,
                    "status": if is_err { "failed" } else { "completed" },
                    "content": content
                });
                // The time that a command took and the code that it ended with are in the `details` of its result, and the card reads the lines that the command printed out of the words with them
                // (`vendors::omp::omp_shell_output`). A command that is told again says them as the one that ran in this window did (`tool_execution_end` hands over the whole result), so that its
                // row has the lines and the code, and not omp's notices for them. The same goes for the files that a call changed: its row has its change from them (`says_a_change`).
                if let Some(details) = inner.get("details").filter(|details| is_of_a_command(details) || says_a_change(details)) {
                    let words = match inner.get("content") {
                        Some(Value::String(words)) => json!([{"type": "text", "text": words}]),
                        Some(blocks @ Value::Array(_)) => blocks.clone(),
                        _ => json!([]),
                    };
                    update["rawOutput"] = json!({"content": words, "details": details});
                }
                updates.push(update);
            }
        }
        _ => {}
    }
    updates
}

/// What a Thread says when omp would not send the messages of the session that it went back to (a failed `get_messages`). In protocol 1 omp sends
/// no frame over `maxFrameBytes`, 1 MiB (its `ready` frame says so), and a longer answer is replaced by `success: false` with the words that
/// `TRANSPORT_LIMIT` holds; the messages of a long session are over it, and that is the failure that comes in practice, so it is said in plain words
/// and with the reason. Another failure says omp's own words (the agent's text: cut, and without the characters that turn a line round).
pub fn replay_failed_words(error: Option<&str>) -> String {
    replay_words_for_limit(error, "1 MiB")
}

/// The words of `replay_failed_words` for the limit that is in force: 1 MiB in protocol 1, and 64 MiB once protocol 2 is agreed (`OmpRpcBridge::limit_words`).
fn replay_words_for_limit(error: Option<&str>, limit: &str) -> String {
    let head = "omp could not send the earlier messages of this session";
    match error.map(str::trim).filter(|error| !error.is_empty()) {
        Some(error) if error.contains(TRANSPORT_LIMIT) => format!("{head}: they are over the {limit} that omp sends in one answer. omp remembers them, and this Thread goes on from them"),
        Some(error) => format!("{head}: {}", crate::wire::without_turning(crate::graphemes::head(error, 200))),
        None => head.to_string(),
    }
}

/// What a Thread says of an address that omp, or an extension of it, asks the window to open: the address is the agent's text and a person
/// reads this line, so it is said without the characters that turn a line round (`wire::without_turning`, fix107 s5, CVE-2021-42574).
pub fn open_url_words(url: &str) -> String {
    format!("Open URL: {}", crate::wire::without_turning(url))
}

/// What a Thread says of a request for an address that is refused: the action and the address are the agent's text, as above.
fn refused_uri(action: &str, uri: &str) -> String {
    format!("Refused host URI request ({}): {}", crate::wire::without_turning(action), crate::wire::without_turning(uri))
}

/// The longest model name, role and rule name of omp's that a note carries, and the longest reason: they are omp's words and a note is one line
/// of a Thread. `wire::tidy` makes each one line, without what turns it round, and cuts it whole with a mark.
const NOTE_NAME_CHARS: usize = 80;
const NOTE_REASON_CHARS: usize = 120;
/// How many rules a note names: omp may match several in one event, and a long list is no help to a person.
const NOTE_RULES: usize = 3;

/// What a Thread says when omp puts another model in the place of one that failed (`retry_fallback_applied`, `fix185` t4, b744): the model it
/// took, the one it left, the reason when omp gives one, and which of its models it is when that is not the main one. None where omp names no
/// model to go to. omp's names and reason are its text, so they are said as `wire::tidy` makes them.
fn fallback_words(from: &str, to: &str, role: &str, reason: Option<&str>) -> Option<String> {
    let to = crate::wire::tidy(to, NOTE_NAME_CHARS)?;
    let mut words = match crate::wire::tidy(from, NOTE_NAME_CHARS) {
        Some(from) => format!("Using {to} in place of {from}"),
        None => format!("Using {to} as a fallback"),
    };
    if let Some(role) = crate::wire::tidy(role, NOTE_NAME_CHARS).filter(|role| role != "default") {
        words.push_str(&format!(" for the {role} role"));
    }
    if let Some(reason) = reason.and_then(|reason| crate::wire::tidy(reason, NOTE_REASON_CHARS)) {
        words.push_str(&format!(": {reason}"));
    }
    Some(words)
}

/// What a Thread says when a rule of omp's (TTSR) matched what the model was writing (`ttsr_triggered`): omp may cut the answer there and write it
/// again, and a person who sees the text change would otherwise not know why. The rules are named by their `name` (at most three). It says `may`
/// because omp can also let a rule wait for the end of the message, and the event does not say which it did.
fn cut_answer_words(rules: &[Value]) -> String {
    let names: Vec<String> = rules
        .iter()
        .filter_map(|rule| rule.get("name").and_then(Value::as_str))
        .filter_map(|name| crate::wire::tidy(name, NOTE_NAME_CHARS))
        .take(NOTE_RULES)
        .collect();
    let rule = if names.is_empty() { String::new() } else { format!(": {}", names.join(", ")) };
    format!("A rule matched the answer{rule}. omp may cut the answer short and write it again.")
}

/// What a Thread says when omp clears its todo list (`todo_auto_clear`).
const TODOS_CLEARED_WORDS: &str = "The todo list was cleared.";

/// What the Thread says where a form was cancelled by the person or by a failure: omp ends the turn at a cancelled form (`agent_end` follows and the model is sent nothing more).
const FORM_CANCELLED_WORDS: &str = tr_const!("The question was canceled, so the turn is over.");

/// A note of the bridge's own for the engine, with the level that the engine reads (`error` is red, the others are notes like any).
fn note_update(session_id: &str, level: &str, words: &str) -> Message {
    session_update_notice(session_id, json!({"sessionUpdate": "notice", "level": level, "message": words}))
}

/// Maximum in-flight RPC requests or elicitation dialogs tracked by `OmpRpcBridge`.
pub const MAX_PENDING_RPC: usize = 512;

/// Parses a JSON line sent to `omp --mode rpc` into a command frame.
pub fn parse_command(line: &str) -> Option<RpcCommandFrame> {
    if line.len() > MAX_RPC_LINE_BYTES {
        return None;
    }
    serde_json::from_str(line.trim()).ok()
}

/// Parses a JSON line emitted by `omp --mode rpc` on stdout.
pub fn parse_stdout_frame(line: &str) -> Option<RpcStdoutFrame> {
    parse_stdout_frame_within(line, MAX_RPC_LINE_BYTES)
}

/// Parses a frame of at most `most` bytes: a line is read to `MAX_RPC_LINE_BYTES`, and a frame that omp cut in pieces and the bridge put together to what pieces make
/// (`RPC_WHOLE_BYTES`).
fn parse_stdout_frame_within(line: &str, most: usize) -> Option<RpcStdoutFrame> {
    if line.len() > most {
        return None;
    }
    // A string that Bun cut between the halves of a letter is read with the replacement character in its place (`lone_halves`).
    let value: Value = crate::lone_halves::value_of(line.trim())?;
    match value.get("type").and_then(Value::as_str)? {
        "response" => serde_json::from_value(value).ok().map(RpcStdoutFrame::Response),
        "rpc_chunk" => serde_json::from_value(value).ok().map(RpcStdoutFrame::Chunk),
        "subagent" | "subagent_lifecycle" | "subagent_progress" | "subagent_event" => Some(RpcStdoutFrame::Subagent(value)),
        _ => serde_json::from_value(value).ok().map(RpcStdoutFrame::Event),
    }
}

pub use super::dialect::{is_aborted_details, is_bare_tool_title, is_never_ran_details, is_omp_uri};

/// Maps an `omp` tool name to an ACP `ToolKind` string (`read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch`, `other`), and a search of
/// the web to Cursio's own kind of that (`activity::WEB_SEARCH`: it is no page fetched).
pub fn tool_kind(tool_name: &str) -> &'static str {
    match tool_name {
        "read" | "lsp" => "read",
        "edit" | "write" | "notebook" | "ast_edit" => "edit",
        "rm" | "delete" => "delete",
        "mv" | "move" => "move",
        "grep" | "find" | "ast_grep" => "search",
        // `eval` runs a cell of code, as `python` did before it, and is a command to the Thread as that was.
        "bash" | "python" | "ssh" | "eval" => "execute",
        "think" | "todo" | "todo_write" => "think",
        "fetch" | "render_mermaid" => "fetch",
        "web_search" => crate::activity::WEB_SEARCH,
        "task" | "subagent" => "subagent",
        _ => "other",
    }
}

/// Maps an `omp` tool name and its arguments to an ACP `ToolKind` string.
/// A `write` or `edit` to an internal URI (`xd://agent_start`, `proc://...`, `skill://...`) is a device or host call (`"other"`),
/// never a file edit (`"edit"`).
pub fn tool_kind_for(tool_name: &str, args: &Value) -> &'static str {
    if matches!(tool_name, "edit" | "write" | "notebook" | "ast_edit") && super::dialect::omp_uri_in_args(args).is_some() {
        return "other";
    }
    tool_kind(tool_name)
}

/// Builds a human-readable title for a tool execution frame.
pub fn tool_title(tool_name: &str, args: &Value, intent: Option<&str>) -> String {
    if let Some((scheme, rest)) = super::dialect::omp_uri_in_args(args) {
        if matches!(tool_name, "edit" | "write" | "notebook" | "ast_edit") {
            return super::dialect::omp_device_call_title(scheme, rest);
        }
        if tool_name == "read" {
            if let Some(intent) = intent
                .or_else(|| args.get("i").and_then(Value::as_str))
                .or_else(|| args.get("intent").and_then(Value::as_str))
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return intent.to_string();
            }
            return super::dialect::omp_uri_read_title(scheme, rest);
        }
    }
    if let Some(intent) = intent.map(str::trim).filter(|s| !s.is_empty()) {
        return intent.to_string();
    }
    if let Some(intent) = args
        .get("intent")
        .or_else(|| args.get("i"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return intent.to_string();
    }
    for key in ["path", "file_path", "command", "pattern", "url", "query"] {
        if let Some(arg) = args.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
            return format!("{tool_name}: {arg}");
        }
    }
    if tool_name == "eval"
        && let Some(label) = eval_label(args)
    {
        return format!("{tool_name}: {label}");
    }
    tool_name.to_string()
}

/// The longest label of a cell of `eval` that a title says, in characters: a first line of code can be as long as a file.
const MOST_EVAL_LABEL: usize = 120;

/// What a cell of `eval` is called, which it has no key of the others for: the short label that omp asks the model to give it (`title`), and where it gave none the first line of the code that has
/// words in it. The code itself is told beside the title (`dialect::omp_code_of`).
fn eval_label(args: &Value) -> Option<String> {
    let first_line = |key: &str| args.get(key).and_then(Value::as_str).and_then(|words| words.lines().map(str::trim).find(|line| !line.is_empty()));
    first_line("title").or_else(|| first_line("code")).map(|line| super::transcript::cut(line, MOST_EVAL_LABEL))
}

/// Extracts the secondary `Tool.args` text for an `omp` tool call:
/// for a device/URI write (`write xd://agent_start`), the call's intent (`Starting first omp agent`);
/// for a shell command, the command string.
pub fn tool_args(tool_name: &str, args: &Value, intent: Option<&str>) -> Option<String> {
    if matches!(tool_name, "edit" | "write" | "notebook" | "ast_edit") && super::dialect::omp_uri_in_args(args).is_some() {
        return intent
            .or_else(|| args.get("i").and_then(Value::as_str))
            .or_else(|| args.get("intent").and_then(Value::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
    }
    args.get("command").and_then(Value::as_str).map(str::to_string)
}

/// Extracts ACP `locations` (`[{path, line}]`) from tool arguments or results.
pub fn tool_locations(args: &Value, result: Option<&Value>) -> Vec<Value> {
    let mut path = args.get("path").or_else(|| args.get("file_path")).and_then(Value::as_str);
    if path.is_none()
        && let Some(res) = result
    {
        path = res
            .get("details")
            .and_then(|d| d.get("path").or_else(|| d.get("file_path")))
            .and_then(Value::as_str);
    }
    let Some(path) = path.filter(|s| !s.is_empty() && !super::dialect::is_omp_uri(s)) else {
        return Vec::new();
    };
    let line = args.get("offset").or_else(|| args.get("line")).and_then(Value::as_u64);
    match line {
        Some(line) => vec![json!({"path": path, "line": line})],
        None => vec![json!({"path": path})],
    }
}

/// Extracts ACP tool `content` blocks from an `omp` tool `result` or `partialResult`.
pub fn tool_content(result: &Value) -> Vec<Value> {
    if let Some(blocks) = result.get("content").and_then(Value::as_array) {
        let mapped: Vec<Value> = blocks
            .iter()
            .filter_map(|block| match block.get("type").and_then(Value::as_str) {
                Some("text") => {
                    let text = block.get("text").and_then(Value::as_str)?;
                    (!text.is_empty()).then(|| json!({"type": "content", "content": {"type": "text", "text": text}}))
                }
                Some("image") => picture_block(block),
                _ => None,
            })
            .collect();
        if !mapped.is_empty() {
            return mapped;
        }
    }
    if let Some(text) = result.get("output").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        return vec![json!({"type": "content", "content": {"type": "text", "text": text}})];
    }
    Vec::new()
}

/// Whether the `details` of a result are a command's: the time that it took, or the code that it ended with.
fn is_of_a_command(details: &Value) -> bool {
    ["wallTimeMs", "exitCode"].iter().any(|key| details.get(key).is_some_and(Value::is_number))
}

/// Whether the `details` of a result say what a call changed in files: the text of a file before and after it (`oldText`, `newText`), or that of each of several files (`perFileResults`). The row of
/// an `edit` has its change from them, and from nothing in the call itself where the call is a patch in omp's default mode, which names its files in a form that the Thread does not read.
fn says_a_change(details: &Value) -> bool {
    let is_text = |key: &str| details.get(key).is_some_and(Value::is_string);
    (is_text("oldText") && is_text("newText")) || details.get("perFileResults").and_then(Value::as_array).is_some_and(|files| !files.is_empty())
}

/// A picture that omp's content holds (`{"type": "image", "data", "mimeType"}`: a page that was read, a chart that a cell drew) as the content block that the Thread draws; none for a block
/// with no data. A call says it so where it ran and where it is told again from the session's messages, so that a picture is not lost on the way back.
fn picture_block(block: &Value) -> Option<Value> {
    let data = block.get("data").and_then(Value::as_str)?;
    let mime = block.get("mimeType").and_then(Value::as_str).unwrap_or("image/png");
    Some(json!({"type": "content", "content": {"type": "image", "data": data, "mimeType": mime}}))
}

/// Converts an `ExtensionUiRequest` dialog (`select`, `confirm`, `input`, `editor`) into an ACP
/// `elicitation/create` `Message::Request` so Cursio's `Engine` and `chat_ui` render it natively.
pub fn extension_ui_to_elicitation(session_id: &str, request_id: Value, req: &ExtensionUiRequest) -> Option<Message> {
    // A choice of many that omp asks as a list of ticks is the card of an `ask` question of many, made by that mapping and by no second one.
    if let Some(ticks) = Ticks::of(req) {
        return ticks.form(session_id, request_id);
    }
    let (title, prop) = match req {
        ExtensionUiRequest::Select { title, options, option_details, .. } => {
            if options.is_empty() {
                return None;
            }
            let has_details = option_details.iter().any(|d| d.description.as_deref().is_some_and(|s| !s.is_empty()));
            let prop = if has_details {
                let one_of: Vec<Value> = options
                    .iter()
                    .enumerate()
                    .map(|(idx, opt)| {
                        let mut item = json!({"const": opt, "title": opt});
                        if let Some(desc) = option_details.get(idx).and_then(|d| d.description.as_deref()).filter(|s| !s.is_empty()) {
                            item["description"] = json!(desc);
                        }
                        item
                    })
                    .collect();
                json!({"type": "string", "oneOf": one_of})
            } else {
                json!({"type": "string", "enum": options})
            };
            (title.clone(), prop)
        }
        ExtensionUiRequest::Confirm { title, message, .. } => {
            let prompt = if message.trim().is_empty() {
                title.clone()
            } else if title.trim().is_empty() {
                message.clone()
            } else {
                format!("{title} — {message}")
            };
            (prompt, json!({"type": "boolean"}))
        }
        ExtensionUiRequest::Input { title, placeholder, secret, .. } => {
            let mut prop = json!({"type": "string"});
            if let Some(ph) = placeholder.as_deref().filter(|s| !s.is_empty()) {
                prop["description"] = json!(ph);
            }
            // JSON Schema's own word for a value that is given and never shown again: the form is masked and its answer kept out of the Thread.
            if *secret {
                prop["writeOnly"] = json!(true);
            }
            (title.clone(), prop)
        }
        ExtensionUiRequest::Editor { title, prefill, .. } => {
            let mut prop = json!({"type": "string"});
            if let Some(pf) = prefill.as_deref().filter(|s| !s.is_empty()) {
                prop["default"] = json!(pf);
            }
            (title.clone(), prop)
        }
        ExtensionUiRequest::Ask { questions, .. } => {
            if questions.is_empty() {
                return None;
            }
            let mut props = serde_json::Map::new();
            let mut req_keys = Vec::new();
            let mut first_title = String::new();
            for (idx, q) in questions.iter().enumerate() {
                let q_id = q
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("q{idx}"));
                let prop_key = if questions.len() > 1 {
                    format!("q{idx}")
                } else {
                    q_id.clone()
                };
                let q_text = q
                    .get("question")
                    .or_else(|| q.get("title"))
                    .or_else(|| q.get("prompt"))
                    .and_then(Value::as_str)
                    .unwrap_or(&q_id)
                    .to_string();
                if first_title.is_empty() {
                    first_title = q_text.clone();
                }
                let header = q
                    .get("header")
                    .or_else(|| q.get("description"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty());
                let multi = q
                    .get("multi")
                    .or_else(|| q.get("multiSelect"))
                    .or_else(|| q.get("multi_select"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let opts = q.get("options").and_then(Value::as_array);
                let mut schema = if let Some(opts) = opts.filter(|o| !o.is_empty()) {
                    // Each entry keeps the place of its option in the question: `recommended` counts options, and one that has no label is left out.
                    let entries: Vec<(usize, Value)> = opts
                        .iter()
                        .enumerate()
                        .filter_map(|(place, opt)| {
                            if let Some(s) = opt.as_str() {
                                Some((place, json!({"const": s, "title": s})))
                            } else {
                                let label = opt.get("label").or_else(|| opt.get("title")).or_else(|| opt.get("value")).and_then(Value::as_str)?;
                                let mut entry = json!({"const": label, "title": label});
                                if let Some(desc) = opt.get("description").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                                    entry["description"] = json!(desc);
                                }
                                Some((place, entry))
                            }
                        })
                        .collect();
                    let one_of: Vec<Value> = entries.iter().map(|(_, entry)| entry.clone()).collect();
                    if multi {
                        let mut s = json!({"type": "array", "title": q_text, "items": {"type": "string", "oneOf": one_of}});
                        // The labels that stand ticked before anyone has answered: only a list of ticks says so (`Ticks::question`), no frame of omp's own `ask`.
                        if let Some(ticked) = q.get("ticked").and_then(Value::as_array).filter(|ticked| !ticked.is_empty()) {
                            s["default"] = Value::Array(ticked.clone());
                        }
                        s
                    } else {
                        let mut s = json!({"type": "string", "title": q_text, "oneOf": one_of});
                        if let Some(rec) = q.get("recommended").and_then(Value::as_u64)
                            && let Some(def_label) = entries
                                .iter()
                                .find(|(place, _)| *place as u64 == rec)
                                .and_then(|(_, entry)| entry.get("const"))
                                .and_then(Value::as_str)
                        {
                            s["default"] = json!(def_label);
                        }
                        s
                    }
                } else {
                    json!({"type": "string", "title": q_text})
                };
                if let Some(h) = header {
                    schema["description"] = json!(h);
                }
                req_keys.push(prop_key.clone());
                props.insert(prop_key.clone(), schema);
                if opts.is_some_and(|o| !o.is_empty()) {
                    props.insert(format!("{prop_key}__other"), json!({"type": "string", "title": "Other (type your own)"}));
                }
            }
            let msg_text = if questions.len() == 1 {
                first_title
            } else {
                format!("Answer {} questions", questions.len())
            };
            return Some(Message::Request {
                id: request_id,
                method: "elicitation/create".to_string(),
                params: json!({
                    "mode": "form",
                    "sessionId": session_id,
                    "message": msg_text,
                    "requestedSchema": {
                        "type": "object",
                        "properties": props,
                        "required": req_keys,
                    },
                }),
            });
        }
        // omp 19.1.0's `ask`: the form that its HTML holds, as the same card (`omp_form::card`); none where nothing in it can be asked.
        ExtensionUiRequest::Form { html, retry, .. } => {
            let card = crate::acp::omp_form::card(html, retry.as_deref())?;
            return Some(Message::Request {
                id: request_id,
                method: "elicitation/create".to_string(),
                params: json!({"mode": "form", "sessionId": session_id, "message": card.message, "requestedSchema": card.schema}),
            });
        }
        _ => return None,
    };
    Some(Message::Request {
        id: request_id,
        method: "elicitation/create".to_string(),
        params: json!({
            "mode": "form",
            "sessionId": session_id,
            "message": title,
            "requestedSchema": {
                "type": "object",
                "properties": {"value": prop},
                "required": ["value"],
            },
        }),
    })
}

/// Converts an ACP `elicitation/create` response payload (`{action: "accept"|"cancel"|"decline", content: {value: ...}}`)
/// back into an `omp --mode rpc` `ExtensionUiResponse`.
pub fn elicitation_reply_to_extension_ui(ext_id: impl Into<String>, req: &ExtensionUiRequest, result: &Value) -> ExtensionUiResponse {
    let ext_id = ext_id.into();
    if result.get("action").and_then(Value::as_str) != Some("accept") {
        return ExtensionUiResponse::cancelled(ext_id);
    }
    let content = result.get("content");
    let val = content.and_then(|c| c.get("value"));
    // A list of ticks is answered by the first pick that makes the card's ticks; the picks after it are made as omp asks for the list again (`Picking`, kept by the bridge).
    if let Some(ticks) = Ticks::of(req) {
        return match content.and_then(Value::as_object) {
            Some(content) => ticks.begin(&ext_id, ticks.wish(content)).0,
            None => ExtensionUiResponse::cancelled(ext_id),
        };
    }
    match req {
        ExtensionUiRequest::Confirm { .. } => {
            let confirmed = val.and_then(Value::as_bool).unwrap_or(false);
            ExtensionUiResponse::confirmed(ext_id, confirmed)
        }
        ExtensionUiRequest::Select { .. } | ExtensionUiRequest::Input { .. } | ExtensionUiRequest::Editor { .. } => {
            match val.and_then(Value::as_str) {
                Some(text) => ExtensionUiResponse::value(ext_id, text),
                None => ExtensionUiResponse::cancelled(ext_id),
            }
        }
        ExtensionUiRequest::Ask { questions, .. } => {
            let Some(map) = content.and_then(Value::as_object) else {
                return ExtensionUiResponse::cancelled(ext_id);
            };
            ExtensionUiResponse::answers(ext_id, ask_answers(questions, map))
        }
        // A form is answered with its data where every rule holds; where one is broken the bridge asks the field again (`OmpRpcBridge::answer_form`), and a caller that
        // cannot ask again gives nothing.
        ExtensionUiRequest::Form { html, retry, .. } => match crate::acp::omp_form::answered(html, retry.as_deref(), result) {
            crate::acp::omp_form::Answered::Data(data) => ExtensionUiResponse::form(ext_id, data),
            _ => ExtensionUiResponse::cancelled(ext_id),
        },
        _ => ExtensionUiResponse::cancelled(ext_id),
    }
}

/// The label that a form offers for an option of an `ask` question (`extension_ui_to_elicitation` offers the same words).
fn ask_option_label(option: &Value) -> Option<&str> {
    option.as_str().or_else(|| option.get("label").or_else(|| option.get("title")).or_else(|| option.get("value")).and_then(Value::as_str))
}

/// The `answers` of omp's `ask` dialog as its `parseAskDialogResponse` takes them (fix187 t3, `rpc-mode.ts`): an ARRAY with one entry for each question
/// in the order they were asked, `{id, selectedOptions, customInput?}`: the question's own id, the labels that were chosen (labels of THAT question, none
/// twice) and the person's own words. omp throws at any other shape and the tool then fails, and at a question of one choice that has a choice and words
/// together, so for that one the words win. A label that the question does not have is left out here and not sent for omp to throw at. The form keeps
/// its answers under `q0`, `q1`... (the question's own id for a single question) and the words under `<key>__other` (`extension_ui_to_elicitation`); a
/// question with no options to choose from is answered by words only, which the form keeps under the question's key.
fn ask_answers(questions: &[Value], content: &serde_json::Map<String, Value>) -> Value {
    let words_of = |key: &str| content.get(key).and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty()).map(str::to_string);
    let answers = questions
        .iter()
        .enumerate()
        .map(|(idx, question)| {
            let id = question.get("id").and_then(Value::as_str).filter(|id| !id.is_empty()).map(str::to_string).unwrap_or_else(|| format!("q{idx}"));
            let labels: Vec<&str> = question.get("options").and_then(Value::as_array).into_iter().flatten().filter_map(ask_option_label).collect();
            let multi = question
                .get("multi")
                .or_else(|| question.get("multiSelect"))
                .or_else(|| question.get("multi_select"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let key = format!("q{idx}");
            let mut custom = words_of(&format!("{key}__other")).or_else(|| words_of(&format!("{id}__other")));
            let mut selected: Vec<String> = Vec::new();
            match content.get(&key).or_else(|| content.get(&id)) {
                Some(Value::String(text)) if labels.is_empty() => custom = custom.or_else(|| Some(text.trim().to_string()).filter(|text| !text.is_empty())),
                Some(Value::String(label)) => selected.extend(Some(label.clone()).filter(|label| labels.contains(&label.as_str()))),
                Some(Value::Array(chosen)) => {
                    for label in chosen.iter().filter_map(Value::as_str) {
                        if labels.contains(&label) && !selected.iter().any(|kept| kept == label) {
                            selected.push(label.to_string());
                        }
                    }
                }
                _ => {}
            }
            if !multi {
                selected.truncate(1);
                if custom.is_some() {
                    selected.clear();
                }
            }
            let mut entry = json!({"id": id, "selectedOptions": selected});
            if let Some(words) = custom {
                entry["customInput"] = json!(words);
            }
            entry
        })
        .collect();
    Value::Array(answers)
}

// ---- a choice of many that omp 19 asks as a list of ticks

/// The text of the row for words of the person's own, which omp puts last among the rows that can be ticked.
const OMP_OTHER_ROW: &str = "Other (type your own)";

/// The key of the one question that the card of a list of ticks is made of (its words go under `ticks__other`, as an `ask` question's go under its own key).
const TICKS_KEY: &str = "ticks";

/// A `select` of omp 19.0.0 that is a choice of MANY. omp's `ask` tool puts such a question to a host that did not take the `ask` frame as a `select` that it asks
/// again after every pick: a pick ticks a row or unticks it, and the list comes back with the new ticks (`checkedIndices`). The rows that can be ticked come first
/// (`markableCount` of them), the last of them is `Other (type your own)`, which omp follows with an `input` for the words, and the row after them ends the question.
/// A list that comes back after each pick cannot be put to a person, so the Thread shows ONE card of it with every tick on it (the card of an `ask` question of many),
/// and the bridge makes the picks of that card one by one (`Picking`). Read from a recorded wire of omp 19.0.0.
#[derive(Clone, Debug, PartialEq)]
struct Ticks {
    title: String,
    /// Every row as omp worded it: the ones that can be ticked, then the one that ends the question.
    rows: Vec<String>,
    /// What a row says besides its words (`optionDetails`), for the rows that say something.
    notes: Vec<Option<String>>,
    /// How many rows, from the first, can be ticked: the row at this place ends the question.
    markable: usize,
    /// The rows that stand ticked now.
    checked: BTreeSet<usize>,
}

/// What a person's card says of a list of ticks: the rows ticked on it and the words they wrote, if they wrote some.
#[derive(Debug, PartialEq)]
struct Wish {
    rows: BTreeSet<usize>,
    words: Option<String>,
}

/// The question that omp's title asks, which reads the same in every frame of one list. omp words the count of the ticked rows into the title in two places, and neither is part of
/// the question: in front of the line that asks (`(2 selected) Which of these do you want?`, omp 19.0.0 as it ran on 2026-12-09, and after the paragraph of context where the question
/// has one), and, in the recording of 2026-11-19, as a last paragraph that names the list of rows (`Options`, or `(2 selected) Options`). A count left in the question makes the
/// list that comes after a pick another question, and the person is given a card for every tick.
fn question_of_title(title: &str) -> String {
    let question = match title.rsplit_once("\n\n") {
        Some((question, list)) if !question.trim().is_empty() && (list == "Options" || (list.starts_with('(') && list.ends_with(" selected) Options"))) => question,
        _ => title,
    };
    question.split("\n\n").map(without_count).collect::<Vec<_>>().join("\n\n")
}

/// The paragraph without the count `(N selected) ` that omp puts in front of its question once rows are ticked.
fn without_count(paragraph: &str) -> &str {
    let counted = paragraph
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(" selected) "))
        .filter(|(count, question)| !count.is_empty() && count.bytes().all(|byte| byte.is_ascii_digit()) && !question.trim().is_empty());
    counted.map_or(paragraph, |(_, question)| question)
}

impl Ticks {
    /// The list of ticks that `req` is, if it is one: a `select` that says how many of its rows can be ticked, with a row to tick and the row that ends the list
    /// after the ones that can be. Any other `select` is a choice of one, and is answered as it always was.
    fn of(req: &ExtensionUiRequest) -> Option<Ticks> {
        let ExtensionUiRequest::Select { title, options, option_details, markable_count: Some(markable), checked_indices, .. } = req else {
            return None;
        };
        if *markable == 0 || *markable >= options.len() {
            return None;
        }
        let notes = (0..options.len()).map(|row| option_details.get(row).and_then(|detail| detail.description.clone()).filter(|text| !text.is_empty())).collect();
        let checked = checked_indices.iter().copied().filter(|row| *row < *markable).collect();
        Some(Ticks { title: title.clone(), rows: options.clone(), notes, markable: *markable, checked })
    }

    /// The row for the person's own words, where omp's list has it: the last row that can be ticked, worded as omp words it.
    fn other(&self) -> Option<usize> {
        let last = self.markable - 1;
        (self.rows[last] == OMP_OTHER_ROW).then_some(last)
    }

    /// The question of the card, worded as an `ask` question of many so that the one mapping of such a question makes the card and reads its answer: every row that
    /// can be ticked but the one for words, and the ones that stand ticked as `ticked`.
    fn question(&self) -> Value {
        let other = self.other();
        let offered: Vec<usize> = (0..self.markable).filter(|row| Some(*row) != other).collect();
        let options: Vec<Value> = offered
            .iter()
            .map(|&row| {
                let mut option = json!({"label": self.rows[row]});
                if let Some(note) = &self.notes[row] {
                    option["description"] = json!(note);
                }
                option
            })
            .collect();
        let mut question = json!({"id": TICKS_KEY, "question": question_of_title(&self.title), "options": options, "multi": true});
        let ticked: Vec<&str> = offered.iter().filter(|&&row| self.checked.contains(&row)).map(|&row| self.rows[row].as_str()).collect();
        if !ticked.is_empty() {
            question["ticked"] = json!(ticked);
        }
        question
    }

    /// The form that the card is made of: the mapping of an `ask` question makes it, and where omp's list has no row for words the card has no line for them.
    fn form(&self, session_id: &str, request_id: Value) -> Option<Message> {
        let ask = ExtensionUiRequest::Ask { id: String::new(), questions: vec![self.question()], timeout: None };
        let mut form = extension_ui_to_elicitation(session_id, request_id, &ask)?;
        if self.other().is_none()
            && let Message::Request { params, .. } = &mut form
            && let Some(properties) = params.pointer_mut("/requestedSchema/properties").and_then(Value::as_object_mut)
        {
            properties.remove(&format!("{TICKS_KEY}__other"));
        }
        Some(form)
    }

    /// What a person's answer to the card says, read as an `ask` answer is (`ask_answers`): the rows ticked, and the words where omp's list has a row for them.
    fn wish(&self, content: &serde_json::Map<String, Value>) -> Wish {
        let other = self.other();
        let answers = ask_answers(&[self.question()], content);
        let rows = answers[0]["selectedOptions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(|label| (0..self.markable).find(|&row| Some(row) != other && self.rows[row] == label))
            .collect();
        let words = answers[0]["customInput"].as_str().filter(|_| other.is_some()).map(str::to_string);
        Wish { rows, words }
    }

    /// The picks that turn the ticks that stand now into the ones on the card, in the order of the rows: one for each row that is to change, and one for the row for
    /// words where words were written (omp then asks for them).
    fn picks(&self, wish: &Wish) -> VecDeque<usize> {
        let other = self.other();
        (0..self.markable)
            .filter(|&row| if Some(row) == other { wish.words.is_some() } else { wish.rows.contains(&row) != self.checked.contains(&row) })
            .collect()
    }

    /// The first pick for what the card says, answering the frame `id`, and the rest of the picks kept as a `Picking`. With nothing to tick or untick and no words
    /// the question ends at once, with the row that ends it.
    fn begin(&self, id: &str, wish: Wish) -> (ExtensionUiResponse, Option<Picking>) {
        let mut todo = self.picks(&wish);
        let Some(row) = todo.pop_front() else {
            return (ExtensionUiResponse::value(id, self.rows[self.markable].clone()), None);
        };
        let mut picking = Picking {
            question: question_of_title(&self.title),
            rows: self.rows[..self.markable].to_vec(),
            markable: self.markable,
            other: self.other(),
            words: wish.words,
            todo,
            expected: self.checked.clone(),
            words_due: false,
            stopped: false,
            last: id.to_string(),
        };
        let first = picking.pick(row, id);
        (first, Some(picking))
    }
}

/// The picks that are still to be made for a list of ticks that a person has answered as one card. omp asks the list again after each pick, and each time the bridge
/// makes the next (`Picking::on`) until none is left and the row that ends the question is picked; the row for words is followed by its `input`, answered with the words.
/// The picking ends with that last pick, with a Stop, with a turn that ends, with an omp that takes its frame back, and with any frame that is not the list as the
/// picks made it, so that no question the person did not answer is ever answered for them.
#[derive(Debug)]
struct Picking {
    /// What the list asked, to tell it from another question that has the same rows.
    question: String,
    /// The rows that can be ticked, as the first list worded them: the row that ends the question is the one of the frame that is answered with it.
    rows: Vec<String>,
    markable: usize,
    other: Option<usize>,
    words: Option<String>,
    /// The rows still to pick, in order.
    todo: VecDeque<usize>,
    /// The rows that must stand ticked in the list that omp asks next, as the picks made leave them.
    expected: BTreeSet<usize>,
    /// The row for words was picked, and omp's `input` for them has not come yet.
    words_due: bool,
    /// A Stop was pressed: the list that omp asks next is answered `cancelled`.
    stopped: bool,
    /// The id of the frame that was answered last, which an omp that takes that frame back (`cancel`) ends the picking by.
    last: String,
}

/// What `Picking::on` makes of a frame that omp asks.
enum Played {
    /// The picks go on: this answers the frame.
    Answer(ExtensionUiResponse),
    /// The question ends with this answer: the row that ends it, or `cancelled` after a Stop.
    Last(ExtensionUiResponse),
    /// The frame is no next frame of this question: the picking is over, and the frame is put to the person like any other.
    Over,
}

impl Picking {
    /// The pick of `row`, which answers the frame `id`.
    fn pick(&mut self, row: usize, id: &str) -> ExtensionUiResponse {
        self.last = id.to_string();
        if Some(row) == self.other {
            self.words_due = true;
        } else if !self.expected.remove(&row) {
            self.expected.insert(row);
        }
        ExtensionUiResponse::value(id, self.rows[row].clone())
    }

    /// The answer to a frame that omp asks while the picks go on: the list again, once it stands as the picks made it and says the same question, or the `input` for the
    /// words that were picked. After a Stop the list is answered `cancelled`, where it is this question's.
    fn on(&mut self, req: &ExtensionUiRequest) -> Played {
        match req {
            ExtensionUiRequest::Input { id, .. } if self.words_due => {
                self.words_due = false;
                if self.stopped {
                    return Played::Last(ExtensionUiResponse::cancelled(id));
                }
                self.last = id.clone();
                self.expected.extend(self.other);
                Played::Answer(ExtensionUiResponse::value(id, self.words.clone().unwrap_or_default()))
            }
            ExtensionUiRequest::Select { id, title, .. } => {
                let Some(list) = Ticks::of(req) else { return Played::Over };
                if list.markable != self.markable || list.rows[..list.markable] != self.rows[..] || question_of_title(title) != self.question {
                    return Played::Over;
                }
                if self.stopped {
                    return Played::Last(ExtensionUiResponse::cancelled(id));
                }
                if self.words_due || list.checked != self.expected {
                    return Played::Over;
                }
                match self.todo.pop_front() {
                    Some(row) => Played::Answer(self.pick(row, id)),
                    None => Played::Last(ExtensionUiResponse::value(id, list.rows[list.markable].clone())),
                }
            }
            _ => Played::Over,
        }
    }
}

/// The cancelling of a line of omp's output that asked for something and was not read (fix187 t3): omp holds its turn until an `extension_ui_request` that
/// waits is answered, and a line that the bridge cannot read (a method that a later omp adds, a list that is none) reaches the Thread as noise and nothing
/// answers it. `cancelled` is the person's no that omp knows (`wire/frames.ts`, `CancelUiResponse`), by the id of the request; omp ignores an answer to an id
/// it does not hold, so a line that asked for no answer is harmless to answer. None for a line that is no request, or one with no id to answer by.
pub fn cancel_for_unread_dialog(line: &str) -> Option<String> {
    let frame: Value = crate::lone_halves::value_of(line)?;
    if frame.get("type").and_then(Value::as_str) != Some("extension_ui_request") {
        return None;
    }
    let id = frame.get("id").and_then(Value::as_str).filter(|id| !id.is_empty())?;
    Some(ExtensionUiResponse::cancelled(id).to_json_line())
}

/// Formats an `omp --mode rpc` `prompt_result` `error` payload (either a plain string or a structured
/// `{ message, provider, model, httpStatus, retryable }` object) into a human-readable string.
pub fn format_prompt_error(error: Option<&Value>) -> Option<String> {
    let err = error?;
    if let Some(s) = err.as_str().map(str::trim).filter(|s| !s.is_empty()) {
        return Some(s.to_string());
    }
    let obj = err.as_object()?;
    let msg = obj
        .get("message")
        .or_else(|| obj.get("error"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("error");
    let mut meta = Vec::new();
    if let Some(model) = obj.get("model").or_else(|| obj.get("provider")).and_then(Value::as_str).filter(|s| !s.is_empty()) {
        meta.push(model.to_string());
    }
    if let Some(status) = obj.get("httpStatus").or_else(|| obj.get("statusCode")).and_then(Value::as_u64) {
        meta.push(format!("HTTP {status}"));
    }
    if obj.get("retryable").and_then(Value::as_bool) == Some(true) {
        meta.push("retryable".to_string());
    }
    if meta.is_empty() {
        Some(msg.to_string())
    } else {
        Some(format!("{msg} ({})", meta.join(", ")))
    }
}

/// The `data` of the failure that a prompt's error is: the status that the provider answered with, as `httpStatus`, which omp's card reads
/// (`failure_cause`) so that the state of a failed turn is not guessed from the words of the message. Nothing where there is no status: what
/// is not said is not made up.
pub fn prompt_error_data(status: Option<u64>) -> Option<Value> {
    status.map(|status| json!({"httpStatus": status}))
}

/// Converts a `session/update` notification body into an `acp::wire::Message::Notice`.
/// The update that tells the engine of the rows of the roster that belong to the call `call`: the one form of every word about the roster.
fn roster_update(call: &str, rows: &[plan::Subagent]) -> Value {
    json!({"sessionUpdate": "subagent_progress", "toolCallId": call, "progress": rows})
}

pub fn session_update_notice(session_id: &str, update: Value) -> Message {
    Message::Notice {
        method: "session/update".to_string(),
        params: json!({
            "sessionId": session_id,
            "update": update,
        }),
    }
}

/// What omp tells when the provider made a request fail and it waits to ask again (`auto_retry_start`): the try that comes next and how
/// many it may make, how long it waits, and the provider's own reason, which may run over several lines. The bridge words it as a note
/// (`Retrying (1/10) in 30000ms: reason`, see `translate_event_to_chat`) and, in brackets as a thought, to the engine (see
/// `translate_event_to_acp`, which wraps every note so). A Thread reads it back from either (`retry_notice`, `retry_words`) and says
/// `line` where the words would have been a thought (`ChatLog::retry`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetryNotice {
    pub attempt: u64,
    pub of: u64,
    pub delay_ms: u64,
    pub reason: String,
}

/// The longest notice that is read: words of more than this are what they were, whatever they begin with.
const RETRY_NOTICE_MOST: usize = 4096;
/// How many characters of the provider's first line of reason are kept for the tooltip of the line.
const RETRY_WHY_CHARS: usize = 160;

/// The notice that a whole chunk of thought is, or None: the chunk is `[Retrying (1/10) in 30000ms: reason]` with the newlines round it
/// that `translate_event_to_acp` puts, and nothing besides. A thought that only speaks of a retry, or that goes on after the notice, is a
/// thought. A chunk of notices only is the last of them: a window that comes late is told the thoughts that were kept as one chunk
/// (`Telling::keep_one` joins them), and the wait that is on is the last.
pub fn retry_notice(chunk: &str) -> Option<RetryNotice> {
    let inner = chunk.trim().strip_prefix('[')?.strip_suffix(']')?;
    let mut last = None;
    for words in inner.split("]\n\n[") {
        last = Some(retry_words(words)?);
    }
    last
}

/// The notice from the words of the note itself, with no brackets round them (`translate_event_to_chat` says them so).
pub fn retry_words(words: &str) -> Option<RetryNotice> {
    if words.len() > RETRY_NOTICE_MOST {
        return None;
    }
    let (counts, rest) = words.strip_prefix("Retrying (")?.split_once(") in ")?;
    let (attempt, of) = counts.split_once('/')?;
    let (delay, reason) = rest.split_once("ms:")?;
    Some(RetryNotice { attempt: attempt.parse().ok()?, of: of.parse().ok()?, delay_ms: delay.parse().ok()?, reason: reason.trim().to_string() })
}

impl RetryNotice {
    /// The provider says that it limits the requests (a 429, or one of the other ways to say so), against its failing or not answering.
    pub fn limited(&self) -> bool {
        crate::accounts::is_rate_limit_error(&self.reason)
    }

    /// What the working line of a Thread says while omp waits: the seconds are the delay rounded, and nothing counts them down. An agent that does not say how many
    /// attempts it makes (`of` is 0: OpenCode 2) is told by the attempt alone.
    pub fn line(&self) -> String {
        let secs = (self.delay_ms / 1000 + u64::from(self.delay_ms % 1000 >= 500)).max(1);
        let what = if self.limited() { "The provider is limiting requests." } else { "The provider did not answer." };
        if self.of == 0 {
            return format!("{what} Trying again in {secs} s (attempt {}).", self.attempt);
        }
        format!("{what} Trying again in {secs} s ({} of {}).", self.attempt, self.of)
    }

    /// The first line of the provider's reason, for the tooltip of the line; none when it gave no words.
    pub fn why(&self) -> Option<String> {
        let first = self.reason.lines().map(str::trim).find(|line| !line.is_empty())?;
        let kept = crate::graphemes::head(first, RETRY_WHY_CHARS);
        Some(if kept.len() < first.len() { format!("{kept}\u{2026}") } else { kept.to_string() })
    }
}

/// A manual compaction (omp 18.13.3: the RPC `compact`, omp's own `/compact`, an extension's `ctx.compact()`) is told as one that omp starts by itself: the
/// same notes, the same wait of what is typed meanwhile (`compaction.rs`), the same end. omp puts the words of a skipped end and of an aborted one in
/// `errorMessage`, and they are no failure: only an end that is neither skipped nor aborted and has words is a compaction that failed.
fn manual_compaction_as_auto(event: &RpcEvent) -> Option<RpcEvent> {
    match event {
        RpcEvent::ManualCompactionStart { mode } => Some(RpcEvent::AutoCompactionStart { reason: mode.clone().unwrap_or_default(), action: None }),
        RpcEvent::ManualCompactionEnd { result, aborted, skipped, error_message } => {
            let quiet = *aborted || *skipped == Some(true);
            Some(RpcEvent::AutoCompactionEnd {
                action: None,
                result: result.clone(),
                aborted: *aborted,
                will_retry: false,
                error_message: if quiet { None } else { error_message.clone() },
                skipped: *skipped,
            })
        }
        _ => None,
    }
}

/// The title of the card that the reply of a slash command is: the command's own name with its slash (`/context`), as omp says it in `command_output`
/// (`command`, with the slash or without it); `Command reply` where omp says none. The two paths that omp has into the window, the ACP bridge
/// (`translate_event_to_acp`) and the terminal session (`translate_event_to_chat`), both take it from here, so the same reply has the same title on both. The words
/// are two on purpose: the ACP engine reads a call's title for the kind it names (`dialect::canonical_kind`), and a bare `Command` is the name of the tool that runs
/// commands, so the reply would have come out of the engine as a command that ran.
fn slash_title(command: Option<&str>) -> String {
    let name = command.map(|command| command.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|name| !name.is_empty());
    match name {
        Some(name) if name.starts_with('/') => name,
        Some(name) => format!("/{name}"),
        None => "Command reply".to_string(),
    }
}

/// The id and the title of the call that a slash command's reply is told as, and none for a reply of nothing (a command that only did something, `/clear`, has
/// no card of blanks). Each reply is a call of its own: a call that is told under an id that another has is that call again, and a second `/context` would
/// have written over the first, so the id is a number of this process, as the bridge has no memory of a reply that these functions could keep one in.
fn slash_call(command: Option<&str>, text: &str) -> Option<(String, String)> {
    static REPLIES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if text.trim().is_empty() {
        return None;
    }
    let number = REPLIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    Some((format!("omp-slash-{number}"), slash_title(command)))
}

/// Pure translator from an `RpcEvent` to ACP `Message` frames (`session/update` notifications and `elicitation/create` requests).
pub fn translate_event_to_acp(session_id: &str, event: &RpcEvent, elicit_id: u64) -> Vec<Message> {
    match event {
        RpcEvent::AutoCompactionStart { reason, .. } => vec![session_update_notice(
            session_id,
            json!({
                "sessionUpdate": "compaction_update",
                "status": "in_progress",
                "reason": reason,
            }),
        )],
        // An end with no summary says why in a notice first, and then that the compaction is over: a message that waited for it is let go
        // after the notice (`Engine::compaction_said`), as it is after the note of one that finished.
        RpcEvent::AutoCompactionEnd { result, aborted, error_message, skipped, .. } => {
            if let Some(err) = error_message.as_deref().filter(|s| !s.is_empty()) {
                vec![
                    session_update_notice(
                        session_id,
                        json!({"sessionUpdate": "notice", "level": "error", "message": format!("{COMPACTION_FAILED}: {err}")}),
                    ),
                    session_update_notice(session_id, json!({"sessionUpdate": "compaction_update", "status": "failed"})),
                ]
            } else if *aborted || skipped == &Some(true) {
                let msg = if *aborted { "Compaction aborted" } else { "Compaction skipped" };
                vec![
                    session_update_notice(session_id, json!({"sessionUpdate": "notice", "level": "info", "message": msg})),
                    session_update_notice(session_id, json!({"sessionUpdate": "compaction_update", "status": "cancelled"})),
                ]
            } else {
                let mut update = json!({"sessionUpdate": "compaction_update", "status": "completed"});
                if let Some(before) = result.get("tokensBefore").and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.round() as u64))) {
                    update["tokensBefore"] = json!(before);
                }
                if let Some(after) = result
                    .get("tokensAfter")
                    .or_else(|| result.get("tokens"))
                    .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.round() as u64)))
                {
                    update["tokensAfter"] = json!(after);
                }
                if let Some(summary) = result.get("summary").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    update["summary"] = json!(summary);
                }
                vec![session_update_notice(session_id, update)]
            }
        }
        RpcEvent::AvailableCommandsUpdate { .. }
        | RpcEvent::MessageUpdate { .. }
        | RpcEvent::AutoRetryStart { .. }
        | RpcEvent::AutoRetryEnd { .. } => translate_event_to_chat(event, elicit_id)
            .into_iter()
            .filter_map(|ev| match ev {
                chat::Event::Commands { items } => {
                    let available: Vec<Value> = items
                        .into_iter()
                        .map(|c| {
                            let mut obj = json!({"name": c.name, "description": c.about});
                            if let Some(hint) = c.hint {
                                obj["input"] = json!({"hint": hint});
                            }
                            obj
                        })
                        .collect();
                    Some(session_update_notice(
                        session_id,
                        json!({"sessionUpdate": "available_commands_update", "availableCommands": available}),
                    ))
                }
                chat::Event::Said { text, .. } => Some(session_update_notice(
                    session_id,
                    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}),
                )),
                chat::Event::Thought { text, .. } => Some(session_update_notice(
                    session_id,
                    json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": text}}),
                )),
                chat::Event::Note { text, .. } => Some(session_update_notice(
                    session_id,
                    json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": format!("\n[{text}]\n")}}),
                )),
                _ => None,
            })
            .collect(),
        RpcEvent::ToolExecutionStart { tool_call_id, tool_name, args, intent } => {
            let title = tool_title(tool_name, args, intent.as_deref());
            let kind = tool_kind_for(tool_name, args);
            let locations = tool_locations(args, None);
            let mut raw_input = args.clone();
            if let Some(intent) = intent.as_deref().map(str::trim).filter(|s| !s.is_empty())
                && let Some(obj) = raw_input.as_object_mut()
                && !obj.contains_key("i")
                && !obj.contains_key("intent")
            {
                obj.insert("i".to_string(), Value::String(intent.to_string()));
            }
            let mut update = json!({
                "sessionUpdate": "tool_call",
                "toolCallId": tool_call_id,
                "name": tool_name,
                "title": title,
                "kind": kind,
                "status": "in_progress",
                "rawInput": raw_input,
            });
            if !locations.is_empty() {
                update["locations"] = Value::Array(locations);
            }
            let mut notices = vec![session_update_notice(session_id, update)];
            if matches!(tool_name.as_str(), "todo" | "todo_write")
                && let Some(phases) = plan::phases_of_result(args)
            {
                let entries: Vec<Value> = phases
                    .iter()
                    .flat_map(|p| &p.tasks)
                    .map(|t| {
                        let st = match t.status {
                            plan::TodoStatus::Completed | plan::TodoStatus::Abandoned => "completed",
                            plan::TodoStatus::InProgress => "in_progress",
                            plan::TodoStatus::Pending | plan::TodoStatus::Blocked => "pending",
                        };
                        json!({"content": t.content, "priority": "medium", "status": st})
                    })
                    .collect();
                notices.push(session_update_notice(
                    session_id,
                    json!({"sessionUpdate": "todo_state", "phases": phases}),
                ));
                notices.push(session_update_notice(session_id, json!({"sessionUpdate": "plan", "entries": entries})));
            }
            notices
        }
        RpcEvent::ToolExecutionUpdate { tool_call_id, args, partial_result, .. } => {
            let content = tool_content(partial_result);
            let locations = tool_locations(args, Some(partial_result));
            let mut update = json!({
                "sessionUpdate": "tool_call_update",
                "toolCallId": tool_call_id,
                "status": "in_progress",
                "rawOutput": partial_result,
            });
            if !content.is_empty() {
                update["content"] = Value::Array(content);
            }
            if !locations.is_empty() {
                update["locations"] = Value::Array(locations);
            }
            vec![session_update_notice(session_id, update)]
        }
        RpcEvent::ToolExecutionEnd { tool_call_id, tool_name, result, is_error } => {
            let status = if *is_error { "failed" } else { "completed" };
            let content = tool_content(result);
            let locations = tool_locations(&Value::Null, Some(result));
            let mut update = json!({
                "sessionUpdate": "tool_call_update",
                "toolCallId": tool_call_id,
                "status": status,
                "rawOutput": result,
            });
            if !content.is_empty() {
                update["content"] = Value::Array(content);
            }
            if !locations.is_empty() {
                update["locations"] = Value::Array(locations);
            }
            let mut notices = vec![session_update_notice(session_id, update)];
            if !*is_error
                && matches!(tool_name.as_str(), "todo" | "todo_write")
                && let Some(phases) = plan::phases_of_result(result)
            {
                let entries: Vec<Value> = phases
                    .iter()
                    .flat_map(|p| &p.tasks)
                    .map(|t| {
                        let st = match t.status {
                            plan::TodoStatus::Completed | plan::TodoStatus::Abandoned => "completed",
                            plan::TodoStatus::InProgress => "in_progress",
                            plan::TodoStatus::Pending | plan::TodoStatus::Blocked => "pending",
                        };
                        json!({"content": t.content, "priority": "medium", "status": st})
                    })
                    .collect();
                notices.push(session_update_notice(
                    session_id,
                    json!({"sessionUpdate": "todo_state", "phases": phases}),
                ));
                notices.push(session_update_notice(session_id, json!({"sessionUpdate": "plan", "entries": entries})));
            }
            notices
        }
        RpcEvent::ExtensionUiRequest(req) => match req {
            ExtensionUiRequest::SetTitle { title, .. } => vec![session_update_notice(
                session_id,
                json!({"sessionUpdate": "session_info_update", "title": title}),
            )],
            ExtensionUiRequest::OpenUrl { url, .. } => vec![session_update_notice(
                session_id,
                json!({"sessionUpdate": "open_url", "url": crate::wire::without_turning(url)}),
            )],
            ExtensionUiRequest::SetEditorText { text, .. } => vec![session_update_notice(
                session_id,
                json!({"sessionUpdate": "set_editor_text", "text": text}),
            )],
            ExtensionUiRequest::Cancel { .. } => Vec::new(),
            // The status line that an extension writes for the window's own reading of the context is data (`omp_status`): it is told by the bridge as a fact bound to the session, and is no line of the Thread.
            ExtensionUiRequest::SetStatus { status_key, .. } if status_key == omp_status::KEY => Vec::new(),
            // What an extension tells goes on as a notice WITH its level (`info` where it gave none), and not as a thought of the line: the
            // Thread reds an error alone, as it does for a notice of any other agent (b745).
            ExtensionUiRequest::Notify { message, notify_type, .. } => vec![session_update_notice(
                session_id,
                json!({
                    "sessionUpdate": "notice",
                    "level": notify_type.as_deref().filter(|kind| !kind.is_empty()).unwrap_or("info"),
                    "message": message,
                }),
            )],
            _ if req.is_dialog() => extension_ui_to_elicitation(session_id, Value::from(elicit_id), req).into_iter().collect(),
            _ => translate_event_to_chat(event, elicit_id)
                .into_iter()
                .filter_map(|ev| match ev {
                    chat::Event::Note { text, .. } => Some(session_update_notice(
                        session_id,
                        json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": format!("\n[{text}]\n")}}),
                    )),
                    _ => None,
                })
                .collect(),
        },
        // What a slash command replied is a finished call of its own kind, titled with the command (`slash_call`), and no message of the agent. omp draws the bars of `/context` in colours. What
        // this bridge says reaches the engine as it is made and not through `wire::parse`, which makes the words of an agent's line inert and tells their colours beside them, so the same is done here:
        // the words carry no escape, and the colours stand in the update's table (`wire::INK`) for the card to draw. A card never shows the bytes of an escape.
        RpcEvent::CommandOutput { command, text } => slash_call(command.as_deref(), text)
            .map(|(id, title)| {
                let mut update = json!({
                    "sessionUpdate": "tool_call",
                    "toolCallId": id,
                    "title": title,
                    "kind": crate::activity::SLASH,
                    "status": "completed",
                    "content": [{"type": "content", "content": {"type": "text", "text": super::wire::inert(text)}}],
                });
                let inks = crate::escapes::inked_lines(text);
                if !inks.is_empty()
                    && let Ok(table) = serde_json::to_value(&inks)
                {
                    update[super::wire::INK] = table;
                }
                session_update_notice(session_id, update)
            })
            .into_iter()
            .collect(),
        RpcEvent::HostToolCall { tool_name, .. } => vec![session_update_notice(
            session_id,
            json!({"sessionUpdate": "notice", "level": "error", "message": format!("Refused host tool call: {tool_name}")}),
        )],
        RpcEvent::HostUriRequest { action, uri, .. } => {
            if action == "open" || uri.starts_with("file://") || uri.starts_with("http://") || uri.starts_with("https://") {
                vec![session_update_notice(
                    session_id,
                    json!({"sessionUpdate": "open_url", "url": crate::wire::without_turning(uri)}),
                )]
            } else {
                vec![session_update_notice(
                    session_id,
                    json!({"sessionUpdate": "notice", "level": "error", "message": refused_uri(action, uri)}),
                )]
            }
        }
        RpcEvent::Ready { .. }
        | RpcEvent::AgentStart
        | RpcEvent::AgentEnd { .. }
        | RpcEvent::TurnStart
        | RpcEvent::TurnEnd { .. }
        | RpcEvent::MessageStart { .. }
        | RpcEvent::MessageEnd { .. }
        | RpcEvent::PromptResult { .. }
        | RpcEvent::SessionSettled { .. }
        | RpcEvent::HostToolCancel { .. }
        | RpcEvent::HostUriCancel { .. } => Vec::new(),
        RpcEvent::QueueUpdate { steering, follow_up } => vec![session_update_notice(
            session_id,
            json!({
                "sessionUpdate": "queue_update",
                "steering": steering,
                "followUp": follow_up,
            }),
        )],
        RpcEvent::GoalUpdated { goal, state } => {
            let parsed = parse_goal(goal).or_else(|| state.as_ref().and_then(|s| s.get("goal")).and_then(parse_goal));
            vec![session_update_notice(
                session_id,
                json!({
                    "sessionUpdate": "goal_updated",
                    "goal": parsed,
                }),
            )]
        }
        RpcEvent::SessionInfoUpdate { session_id: sid, title } => {
            let target_sid = sid.as_deref().filter(|s| !s.is_empty()).unwrap_or(session_id);
            match title.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(t) => vec![session_update_notice(
                    target_sid,
                    json!({"sessionUpdate": "session_info_update", "title": t}),
                )],
                None => Vec::new(),
            }
        }
        RpcEvent::Notice { level, message, source } => {
            let trimmed = message.trim();
            if trimmed.is_empty() {
                Vec::new()
            } else {
                let mut update = json!({
                    "sessionUpdate": "notice",
                    "level": level.as_deref().filter(|s| !s.is_empty()).unwrap_or("info"),
                    "message": trimmed,
                });
                if let Some(src) = source.as_deref().filter(|s| !s.is_empty()) {
                    update["source"] = json!(src);
                }
                vec![session_update_notice(session_id, update)]
            }
        }
        // A side question is told to the window as its own kinds of update, which the engine reads for the panel (`engine/btw.rs`): its
        // answer is not the agent's words, and the Thread must not take it for them.
        RpcEvent::BtwDelta { record_id, delta } => vec![session_update_notice(
            session_id,
            json!({"sessionUpdate": "btw_delta", "recordId": record_id, "delta": delta}),
        )],
        RpcEvent::BtwRecord { record } => vec![session_update_notice(session_id, json!({"sessionUpdate": "btw_record", "record": record}))],
        RpcEvent::ManualCompactionStart { .. } | RpcEvent::ManualCompactionEnd { .. } => {
            manual_compaction_as_auto(event).map(|auto| translate_event_to_acp(session_id, &auto, elicit_id)).unwrap_or_default()
        }
        RpcEvent::ConfigUpdate { .. }
        | RpcEvent::ModelChanged { .. }
        | RpcEvent::ThinkingLevelChanged { .. } => Vec::new(),
        RpcEvent::RetryFallbackApplied { from, to, role, reason } => fallback_words(from, to, role, reason.as_deref())
            .map(|words| vec![note_update(session_id, "warning", &words)])
            .unwrap_or_default(),
        RpcEvent::TtsrTriggered { rules } => vec![note_update(session_id, "info", &cut_answer_words(rules))],
        // The list goes first and the note after it, so that the window says why the list is gone below the place where it stood.
        RpcEvent::TodoAutoClear => vec![
            session_update_notice(session_id, json!({"sessionUpdate": "todo_auto_clear"})),
            note_update(session_id, "info", TODOS_CLEARED_WORDS),
        ],
        RpcEvent::IrcMessage { message } => irc_words(message).map(|words| vec![note_update(session_id, "info", &words)]).unwrap_or_default(),
        RpcEvent::RetryFallbackSucceeded
        | RpcEvent::TodoReminder
        | RpcEvent::ConfigWarningsChanged
        | RpcEvent::CacheWarmingStart
        | RpcEvent::CacheWarmingEnd
        | RpcEvent::AdvisorYielded => Vec::new(),
    }
}

/// Parses a `Goal` JSON object (or `{ goal: { ... } }` wrapper) from `omp --mode rpc` into `chat::Goal`.
pub fn parse_goal(val: &Value) -> Option<chat::Goal> {
    if val.is_null() {
        return None;
    }
    let obj = val.get("goal").filter(|g| g.is_object()).unwrap_or(val);
    if !obj.is_object() {
        return None;
    }
    if obj.get("dropped").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let status = obj
        .get("status")
        .or_else(|| val.get("state").and_then(|s| s.get("mode")))
        .and_then(Value::as_str)
        .unwrap_or("active")
        .trim()
        .to_string();
    if status.eq_ignore_ascii_case("dropped") {
        return None;
    }
    let objective = obj
        .get("objective")
        .or_else(|| obj.get("title"))
        .or_else(|| obj.get("description"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if objective.is_empty() {
        return None;
    }
    let id = obj.get("id").and_then(Value::as_str).unwrap_or("goal").to_string();
    let num = |k: &str| obj.get(k).or_else(|| obj.get("budget").and_then(|b| b.get(k))).and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.round() as u64)));
    let tokens_used = num("tokensUsed").or_else(|| num("tokens_used"));
    let token_budget = num("tokenBudget").or_else(|| num("token_budget")).or_else(|| num("tokens"));
    let time_used_seconds = num("timeUsedSeconds").or_else(|| num("time_used_seconds"));
    let time_budget_seconds = num("timeBudgetSeconds").or_else(|| num("time_budget_seconds"));
    Some(chat::Goal {
        id,
        objective,
        status,
        tokens_used,
        token_budget,
        time_used_seconds,
        time_budget_seconds,
        actions: None,
    })
}

/// A count of tokens in few characters (`41k`, `9k`, `8.2k`, `200k`, `1M`): the one `chat::compact` writes.
pub use crate::chat::compact as compact_tokens;

/// Pure translator from an `RpcEvent` directly into Cursio's `chat::Event` stream.
pub fn translate_event_to_chat(event: &RpcEvent, ask_id: u64) -> Vec<chat::Event> {
    match event {
        RpcEvent::AvailableCommandsUpdate { commands } => {
            let mut items: Vec<chat::Command> = commands
                .iter()
                .filter_map(|cmd| {
                    let name = cmd.get("name").and_then(Value::as_str)?.trim().trim_start_matches('/').to_string();
                    if name.is_empty() {
                        return None;
                    }
                    let mut about = cmd.get("description").and_then(Value::as_str).unwrap_or_default().trim().to_string();
                    if let Some(source) = cmd.get("source").and_then(Value::as_str).filter(|s| !s.is_empty() && *s != "builtin") {
                        about = if about.is_empty() {
                            format!("[{source}]")
                        } else {
                            format!("{about} [{source}]")
                        };
                    }
                    let hint = cmd
                        .get("input")
                        .and_then(|i| i.get("hint"))
                        .or_else(|| cmd.get("hint"))
                        .or_else(|| cmd.get("argumentHint"))
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);
                    Some(chat::Command { name, about, hint })
                })
                .collect();
            for (builtin, about, hint) in [
                ("compact", "Compact conversation context", Some("[instructions]")),
                ("goal", "Create, pause, resume, or clear a session goal", Some("<objective | pause | resume | clear>")),
            ] {
                if !items.iter().any(|c| c.name == builtin) {
                    items.push(chat::Command {
                        name: builtin.to_string(),
                        about: about.to_string(),
                        hint: hint.map(str::to_string),
                    });
                }
            }
            vec![chat::Event::Commands { items }]
        }
        RpcEvent::MessageUpdate { assistant_message_event, .. } => match assistant_message_event.kind.as_str() {
            "text_delta" => assistant_message_event
                .delta
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(|text| chat::Event::Said { text: text.to_string(), fresh: false })
                .into_iter()
                .collect(),
            "thinking_delta" => assistant_message_event
                .delta
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(|text| chat::Event::Thought { text: text.to_string() })
                .into_iter()
                .collect(),
            _ => Vec::new(),
        },
        RpcEvent::ToolExecutionStart { tool_call_id, tool_name, args, intent } => {
            let title = tool_title(tool_name, args, intent.as_deref());
            let kind = tool_kind_for(tool_name, args).to_string();
            let mut out = vec![chat::Event::ToolBegan {
                id: tool_call_id.clone(),
                title,
                kind,
                parent: None,
                agent: None,
                args: tool_args(tool_name, args, intent.as_deref()),
            }];
            if matches!(tool_name.as_str(), "todo" | "todo_write")
                && let Some(phases) = plan::phases_of_result(args)
            {
                out.push(chat::Event::Todos { phases });
            }
            out
        }
        RpcEvent::ToolExecutionUpdate { tool_call_id, tool_name, args, .. } => {
            let title = tool_title(tool_name, args, None);
            let kind = tool_kind_for(tool_name, args).to_string();
            vec![chat::Event::ToolBegan {
                id: tool_call_id.clone(),
                title,
                kind,
                parent: None,
                agent: None,
                args: tool_args(tool_name, args, None),
            }]
        }
        RpcEvent::ToolExecutionEnd { tool_call_id, tool_name, result, is_error } => {
            let details: Vec<Detail> = tool_content(result)
                .iter()
                .filter_map(|c| c.get("content")?.get("text")?.as_str())
                .flat_map(str::lines)
                .map(|l| Detail::Output(super::transcript::held_line(l)))
                .collect();
            let stopped = *is_error && super::dialect::is_aborted_details(&details);
            let mut out = vec![chat::Event::ToolEnded {
                id: tool_call_id.clone(),
                title: tool_name.clone(),
                ok: !*is_error,
                details,
                stopped,
            }];
            if !*is_error
                && let Some(phases) = plan::phases_of_result(result)
            {
                out.push(chat::Event::Todos { phases });
            }
            out
        }
        RpcEvent::AutoCompactionStart { reason, .. } => {
            let msg = if reason.is_empty() { "Compacting context…".to_string() } else { format!("Compacting context ({reason})…") };
            vec![chat::Event::Note { text: msg, bad: false }]
        }
        RpcEvent::AutoCompactionEnd { result, aborted, error_message, skipped, .. } => {
            if let Some(err) = error_message.as_deref().filter(|s| !s.is_empty()) {
                vec![chat::Event::Note { text: format!("Compaction failed: {err}"), bad: true }]
            } else if *aborted {
                vec![chat::Event::Note { text: "Compaction aborted".to_string(), bad: false }]
            } else if skipped == &Some(true) {
                vec![chat::Event::Note { text: "Compaction skipped".to_string(), bad: false }]
            } else if let Some(tokens) = result.get("tokensBefore").and_then(Value::as_u64) {
                let after = result.get("tokensAfter").or_else(|| result.get("tokens")).and_then(Value::as_u64);
                let text = match after {
                    Some(a) => format!("compacted: {} -> {} (Compacted context from {tokens} tokens)", compact_tokens(tokens), compact_tokens(a)),
                    None => format!("compacted: {} (Compacted context from {tokens} tokens)", compact_tokens(tokens)),
                };
                vec![chat::Event::Note { text, bad: false }]
            } else {
                vec![chat::Event::Note { text: "Compaction complete".to_string(), bad: false }]
            }
        }
        RpcEvent::AutoRetryStart { attempt, max_attempts, delay_ms, error_message } => vec![chat::Event::Note {
            text: format!("Retrying ({attempt}/{max_attempts}) in {delay_ms}ms: {error_message}"),
            bad: false,
        }],
        RpcEvent::AutoRetryEnd { success, attempt, final_error } => {
            if *success {
                vec![chat::Event::Note { text: format!("Retry #{attempt} succeeded"), bad: false }]
            } else {
                vec![chat::Event::Note {
                    text: format!("Retry #{attempt} failed: {}", final_error.as_deref().unwrap_or("unknown error")),
                    bad: true,
                }]
            }
        }
        RpcEvent::ExtensionUiRequest(req) => match req {
            ExtensionUiRequest::Select { title, options, option_details, .. } => {
                let notes: Vec<String> = options
                    .iter()
                    .enumerate()
                    .map(|(i, _)| {
                        option_details
                            .get(i)
                            .and_then(|d| d.description.clone())
                            .unwrap_or_default()
                    })
                    .collect();
                vec![chat::Event::Ask {
                    id: ask_id,
                    what: AskKind::Question,
                    title: title.clone(),
                    details: Vec::new(),
                    offers: options.clone(),
                    shape: chat::Shape { notes, ..chat::Shape::default() },
                }]
            }
            ExtensionUiRequest::Confirm { title, message, .. } => {
                let prompt = if message.trim().is_empty() {
                    title.clone()
                } else if title.trim().is_empty() {
                    message.clone()
                } else {
                    format!("{title} — {message}")
                };
                vec![chat::Event::Ask {
                    id: ask_id,
                    what: AskKind::Question,
                    title: prompt,
                    details: Vec::new(),
                    offers: vec![elicit::YES.to_string(), elicit::NO.to_string()],
                    shape: chat::Shape::default(),
                }]
            }
            ExtensionUiRequest::Input { title, placeholder, secret, .. } => vec![chat::Event::Ask {
                id: ask_id,
                what: AskKind::Question,
                title: title.clone(),
                details: Vec::new(),
                offers: Vec::new(),
                shape: chat::Shape {
                    free: Some(placeholder.clone().unwrap_or_else(|| title.clone())),
                    head: placeholder.clone(),
                    secret: *secret,
                    ..chat::Shape::default()
                },
            }],
            ExtensionUiRequest::Editor { title, prefill, .. } => vec![chat::Event::Ask {
                id: ask_id,
                what: AskKind::Question,
                title: title.clone(),
                details: Vec::new(),
                offers: Vec::new(),
                shape: chat::Shape {
                    free: Some(title.clone()),
                    head: prefill.clone(),
                    ..chat::Shape::default()
                },
            }],
            ExtensionUiRequest::Notify { message, notify_type, .. } => vec![chat::Event::Note {
                text: message.clone(),
                bad: notify_type.as_deref() == Some("error"),
            }],
            ExtensionUiRequest::SetStatus { status_key, .. } if status_key == omp_status::KEY => Vec::new(),
            ExtensionUiRequest::SetStatus { status_key, status_text, .. } => match status_text.as_deref().filter(|s| !s.is_empty()) {
                Some(text) => vec![chat::Event::Note { text: format!("{status_key}: {text}"), bad: false }],
                None => Vec::new(),
            },
            ExtensionUiRequest::SetWidget { widget_key, widget_lines, .. } => match widget_lines.as_ref().filter(|l| !l.is_empty()) {
                Some(lines) => vec![chat::Event::Note { text: format!("{widget_key}: {}", lines.join(" / ")), bad: false }],
                None => Vec::new(),
            },
            // An ask of a method that is not known is told by the bridge, which cancels it in the same breath (`from_rpc_defer_host_tool`); alone it is no row. A `form` is the
            // bridge's too: it is asked as a card (`omp_form`) and answered by the bridge, and the Thread of a terminal session has no form to draw.
            ExtensionUiRequest::SetTitle { .. } | ExtensionUiRequest::Cancel { .. } | ExtensionUiRequest::Form { .. } | ExtensionUiRequest::Unknown => Vec::new(),
            ExtensionUiRequest::OpenUrl { url, .. } => vec![chat::Event::Note { text: open_url_words(url), bad: false }],
            ExtensionUiRequest::SetEditorText { text, .. } => vec![chat::Event::EditorText { text: text.clone() }],
            ExtensionUiRequest::Ask { questions, .. } => {
                let total = questions.len();
                questions
                    .iter()
                    .enumerate()
                    .map(|(idx, q)| {
                        let title = q
                            .get("question")
                            .or_else(|| q.get("title"))
                            .and_then(Value::as_str)
                            .unwrap_or("Question")
                            .to_string();
                        let head = q
                            .get("header")
                            .or_else(|| q.get("description"))
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string);
                        let offers: Vec<String> = q
                            .get("options")
                            .and_then(Value::as_array)
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|o| {
                                        o.as_str()
                                            .or_else(|| o.get("label").and_then(Value::as_str))
                                            .or_else(|| o.get("title").and_then(Value::as_str))
                                            .map(str::to_string)
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        let multi = q
                            .get("multi")
                            .or_else(|| q.get("multiSelect"))
                            .or_else(|| q.get("multi_select"))
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        chat::Event::Ask {
                            id: ask_id.saturating_add(idx as u64),
                            what: AskKind::Question,
                            title,
                            details: Vec::new(),
                            offers,
                            shape: chat::Shape {
                                head,
                                multi,
                                free: Some("Other (type your own)".to_string()),
                                step: (total > 1).then_some((idx, total)),
                                ..chat::Shape::default()
                            },
                        }
                    })
                    .collect()
            }
        },
        // The same call as on the ACP path: begun and ended at once, titled with the command, its lines the reply as it came. omp draws the bars of `/context` in colours: the words
        // of a call are plain and the colours are told beside them (`Event::Ink`), as `wire::parse` does for the line of an agent that speaks ACP, so a card never shows the bytes of an escape.
        RpcEvent::CommandOutput { command, text } => match slash_call(command.as_deref(), text) {
            Some((id, title)) => {
                let inks = crate::escapes::inked_lines(text);
                let details = text.lines().map(|line| Detail::Output(super::wire::inert(&super::transcript::held_line(line)).into_owned())).collect();
                let mut told = vec![
                    chat::Event::ToolBegan { id: id.clone(), title: title.clone(), kind: crate::activity::SLASH.to_string(), parent: None, agent: None, args: None },
                    chat::Event::ToolEnded { id: id.clone(), title, ok: true, details, stopped: false },
                ];
                if !inks.is_empty() {
                    told.push(chat::Event::Ink { id, lines: inks });
                }
                told
            }
            None => Vec::new(),
        },
        RpcEvent::HostToolCall { tool_name, .. } => vec![chat::Event::Note {
            text: format!("Refused host tool call: {tool_name}"),
            bad: true,
        }],
        RpcEvent::HostUriRequest { action, uri, .. } => {
            let ok = action == "open" || uri.starts_with("file://") || uri.starts_with("http://") || uri.starts_with("https://");
            vec![chat::Event::Note { text: if ok { open_url_words(uri) } else { refused_uri(action, uri) }, bad: !ok }]
        }
        RpcEvent::PromptResult { status, error, .. } => match status.as_str() {
            "aborted" => vec![chat::Event::Done { how: chat::How::Stopped, words: "Stopped".to_string(), secs: 0 }],
            "error" => vec![chat::Event::Done {
                how: chat::How::Failed,
                // omp's own words, as one plain line as the engine's footer has them (`error_line`, b781).
                words: crate::error_line::plain(&format_prompt_error(error.as_ref()).unwrap_or_else(|| "error".to_string())),
                secs: 0,
            }],
            _ => vec![chat::Event::Done { how: chat::How::Fine, words: String::new(), secs: 0 }],
        },
        RpcEvent::Ready { .. }
        | RpcEvent::AgentStart
        | RpcEvent::AgentEnd { .. }
        | RpcEvent::TurnStart
        | RpcEvent::TurnEnd { .. }
        | RpcEvent::MessageStart { .. }
        | RpcEvent::MessageEnd { .. }
        | RpcEvent::SessionSettled { .. }
        | RpcEvent::HostToolCancel { .. }
        | RpcEvent::HostUriCancel { .. } => Vec::new(),
        RpcEvent::QueueUpdate { steering, follow_up } => steering
            .iter()
            .chain(follow_up.iter())
            .filter(|s| !s.trim().is_empty())
            .map(|text| chat::Event::User { text: text.clone(), queued: true, files: Vec::new() })
            .collect(),
        RpcEvent::GoalUpdated { goal, state } => {
            let parsed = parse_goal(goal).or_else(|| state.as_ref().and_then(|s| s.get("goal")).and_then(parse_goal));
            vec![chat::Event::Goal { goal: parsed }]
        }
        RpcEvent::Notice { level, message, .. } => {
            let trimmed = message.trim();
            if trimmed.is_empty() {
                Vec::new()
            } else {
                vec![chat::Event::Note {
                    text: trimmed.to_string(),
                    bad: matches!(level.as_deref(), Some("error" | "fatal")),
                }]
            }
        }
        RpcEvent::ConfigUpdate { .. }
        | RpcEvent::ModelChanged { .. }
        | RpcEvent::ThinkingLevelChanged { .. }
        | RpcEvent::SessionInfoUpdate { .. }
        | RpcEvent::BtwDelta { .. }
        | RpcEvent::BtwRecord { .. } => Vec::new(),
        RpcEvent::ManualCompactionStart { .. } | RpcEvent::ManualCompactionEnd { .. } => {
            manual_compaction_as_auto(event).map(|auto| translate_event_to_chat(&auto, ask_id)).unwrap_or_default()
        }
        RpcEvent::RetryFallbackApplied { from, to, role, reason } => fallback_words(from, to, role, reason.as_deref())
            .map(|text| vec![chat::Event::Note { text, bad: false }])
            .unwrap_or_default(),
        RpcEvent::TtsrTriggered { rules } => vec![chat::Event::Note { text: cut_answer_words(rules), bad: false }],
        RpcEvent::TodoAutoClear => vec![
            chat::Event::Todos { phases: Vec::new() },
            chat::Event::Note { text: TODOS_CLEARED_WORDS.to_string(), bad: false },
        ],
        RpcEvent::IrcMessage { message } => irc_words(message).map(|text| vec![chat::Event::Note { text, bad: false }]).unwrap_or_default(),
        RpcEvent::RetryFallbackSucceeded
        | RpcEvent::TodoReminder
        | RpcEvent::ConfigWarningsChanged
        | RpcEvent::CacheWarmingStart
        | RpcEvent::CacheWarmingEnd
        | RpcEvent::AdvisorYielded => Vec::new(),
    }
}

/// The most rows of each list of a session's facts that are told (`stats_facts_update`), and the longest name in one, in characters.
const STATS_FACTS_MOST: usize = 12;
const STATS_FACTS_NAME: usize = 60;

/// The models that served the answers (`routedModels`) and the edits that omp refused, by why (`editRejections`), of a `get_session_stats` answer (omp 18.16.0;
/// omp leaves a list out of the answer when it is empty): each as `[name, how many]`, the most first and then by name, as omp's own `/session` lists them. A
/// count of none and a name of nothing are not rows. None where there is nothing to say.
pub fn stats_facts_update(stats: &Value) -> Option<Value> {
    let list = |key: &str| -> Vec<(String, u64)> {
        let Some(counts) = stats.get(key).and_then(Value::as_object) else { return Vec::new() };
        let mut rows: Vec<(String, u64)> = counts
            .iter()
            .filter_map(|(name, count)| Some((crate::graphemes::head(name.trim(), STATS_FACTS_NAME).to_string(), count.as_u64().filter(|count| *count > 0)?)))
            .filter(|(name, _)| !name.is_empty())
            .collect();
        rows.sort_by(|(a, x), (b, y)| y.cmp(x).then_with(|| a.cmp(b)));
        rows.truncate(STATS_FACTS_MOST);
        rows
    };
    let (served, refused) = (list("routedModels"), list("editRejections"));
    (!served.is_empty() || !refused.is_empty()).then(|| json!({"sessionUpdate": "omp_stats_facts", "served": served, "refused": refused}))
}

/// Converts a `get_session_stats` data payload into an ACP `usage_update` notification object.
pub fn stats_to_usage_update(stats: &Value, context_window: u64) -> Option<Value> {
    let Some(chat::Event::Usage { used, size, cost }) = stats_to_chat_usage(stats, context_window) else {
        return None;
    };
    let mut update = json!({
        "sessionUpdate": "usage_update",
        "used": used,
        "size": size,
    });
    if let Some(cost) = cost {
        update["cost"] = json!({"amount": cost.amount, "currency": cost.currency});
    }
    Some(update)
}

/// Converts a `get_session_stats`, `contextUsage`, or `AssistantMessage.usage` payload into a `chat::Event::Usage`.
pub fn stats_to_chat_usage(stats: &Value, context_window: u64) -> Option<chat::Event> {
    let as_num = |v: &Value| -> Option<u64> {
        v.as_u64().or_else(|| v.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as u64))
    };
    let ctx_usage = stats.get("contextUsage");
    let tokens = stats.get("tokens");
    let used = ctx_usage
        .and_then(|c| c.get("tokens"))
        .and_then(as_num)
        .filter(|&n| n > 0)
        .or_else(|| tokens.and_then(as_num).filter(|&n| n > 0))
        .or_else(|| tokens.and_then(|t| t.get("total").and_then(as_num).filter(|&n| n > 0)))
        .or_else(|| stats.get("totalTokens").and_then(as_num).filter(|&n| n > 0))
        .or_else(|| {
            let t = tokens.filter(|v| v.is_object()).unwrap_or(stats);
            let input = t.get("input").or_else(|| t.get("inputTokens")).and_then(as_num);
            let output = t.get("output").or_else(|| t.get("outputTokens")).and_then(as_num);
            let cache_read = t.get("cacheRead").or_else(|| t.get("cacheReadTokens")).and_then(as_num);
            let cache_write = t.get("cacheWrite").or_else(|| t.get("cacheWriteTokens")).and_then(as_num);
            if input.is_none() && output.is_none() && cache_read.is_none() && cache_write.is_none() {
                return t.get("total").and_then(as_num);
            }
            Some(
                input
                    .unwrap_or(0)
                    .saturating_add(output.unwrap_or(0))
                    .saturating_add(cache_read.unwrap_or(0))
                    .saturating_add(cache_write.unwrap_or(0)),
            )
        })
        .or_else(|| tokens.and_then(as_num))
        .or_else(|| stats.get("totalTokens").and_then(as_num))?;
    let size = ctx_usage
        .and_then(|c| c.get("contextWindow"))
        .and_then(as_num)
        .or_else(|| stats.get("contextWindow").and_then(as_num))
        .filter(|&w| w > 0)
        .unwrap_or(if context_window > 0 { context_window } else { 200_000 });
    let cost = stats
        .get("cost")
        .and_then(|c| c.as_f64().or_else(|| c.get("total").and_then(Value::as_f64)))
        .or_else(|| stats.get("totalCost").and_then(Value::as_f64))
        .or_else(|| stats.get("costUsd").and_then(Value::as_f64))
        .filter(|c| c.is_finite() && *c >= 0.0)
        .map(|amount| chat::Cost { amount, currency: "USD".to_string() });
    Some(chat::Event::Usage { used, size, cost })
}

/// What a window is told when it asks for omp's Plan mode over rpc, where there is none (`fix170`): omp's RPC has no command that enters it, because it
/// is a mode of omp's own screen, and a `/plan` that was sent as a prompt in its place went to the model as words.
pub const PLAN_IS_IN_ITS_OWN_SCREEN: &str = "omp's Plan mode is in its own screen, not in a Thread";

/// What a Thread is told when it is asked to go to a session by its id after omp began without it (`way_not_to_open`): omp opens a session in a running
/// Thread by its file only; New tab starts omp in the session by its id.
pub const SESSION_BY_ITS_ID: &str = "omp opens a session in this Thread by its file, not by its id; New tab opens it by its id";

/// What it is told for the file of a session of another folder: omp cancels that switch (and leaves a lock file in the folder it runs in).
pub const SESSION_OF_ANOTHER_FOLDER: &str = "omp cannot open a session of another folder in this Thread; New tab opens it where it was made";

/// What a Thread is told when omp says that another omp holds the session that was asked for (`get_session_lease`). The words are the ones that make the engine wait and
/// ask again (`held_session_phrases!`): the other omp may be on its way out. They also say what omp would have done: it does not refuse a switch into a held session, it
/// writes a copy under a new name and goes on there, so what was meant would be left behind.
pub const SESSION_HELD: &str = "the session is in use by another omp that has it open; going into it would make a copy of it and leave this one behind";

/// A switch of session that waits for the answer to who holds the session: the engine's request, the file it names, the id of that session and the id of the
/// `get_session_lease` command that was sent (only its answer is taken for this wait's).
#[derive(Debug)]
struct LeaseWait {
    acp_id: Value,
    method: String,
    target: String,
    session: String,
    question: String,
}

/// A sign-in that the window began (`omp/login`): which provider, and what the window calls it (the words of the notes that say how it goes).
#[derive(Clone, Debug)]
struct SignIn {
    request: String,
    provider: String,
    name: String,
}

/// The update that says a sign-in that the window began is over: `error` is omp's reason where it did not end well.
fn login_done_update(provider: &str, name: &str, error: Option<&str>) -> Value {
    let mut update = json!({"sessionUpdate": "omp_login_done", "providerId": provider, "name": name});
    if let Some(why) = error {
        update["error"] = json!(why);
    }
    update
}

/// Why a second sign-in is not sent while one waits: omp answers `login` when the person is done, and takes no other command until then, so a second would stand behind
/// the first with nothing said.
fn login_still_waiting(name: &str) -> String {
    format!("the sign-in to {name} is still waiting for its browser, and omp takes nothing else until it ends")
}

/// The id of the session that a file of omp's holds. omp names the file of a session `<time>_<id>.jsonl` (`sessions::filed`); a name of any other shape has no id to
/// be asked about.
fn session_of_file(file: &str) -> Option<String> {
    let name = std::path::Path::new(file).file_name()?.to_str()?;
    let (_, id) = name.strip_suffix(".jsonl")?.rsplit_once('_')?;
    (!id.is_empty() && id.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '-')).then(|| id.to_string())
}

/// What it is told when omp cancelled a switch and gave no reason, and when it said no and gave none.
const SWITCH_CANCELLED: &str = "omp cancelled the switch to that session";
const SWITCH_NOT_MADE: &str = "omp could not switch to that session";

/// The words of a switch of sessions that did not happen: omp's own reason when it gave one, else words for what happened (omp answers a switch it will not
/// make with `cancelled` and no reason), never the name of the command.
fn switch_failed_words(error: Option<String>, cancelled: bool, command: &str) -> String {
    match error.filter(|error| !error.trim().is_empty()) {
        Some(error) => error,
        None if command == "new_session" => {
            if cancelled { "omp cancelled the new session" } else { "omp could not begin a new session" }.to_string()
        }
        None if cancelled => SWITCH_CANCELLED.to_string(),
        None => SWITCH_NOT_MADE.to_string(),
    }
}

/// The words of a move of the place that did not happen: omp's own reason when it gave one, else words for what happened (omp answers a move it will not make with
/// `cancelled`, and a summary that was asked for and stopped is the same), never the name of the command, and what to do next: the window of the tree has gone
/// away on the pick, so there is no row left to press again.
fn navigate_failed_words(error: Option<String>, cancelled: bool) -> String {
    let what = match error.filter(|error| !error.trim().is_empty()) {
        Some(error) => error,
        None if cancelled => "omp cancelled it and gave no reason".to_string(),
        None => "omp did not move and gave no reason".to_string(),
    };
    crate::io_words::with_next(&what, "Open the tree and pick the turn again")
}

/// Builds ACP `configOptions` for `model`, `thinking` (`off|auto|minimal|low|medium|high|xhigh`) and, where omp says it, the `fast` switch, from RPC state.
/// There is NO `mode` among them, on purpose: omp's RPC has no command that enters or leaves its Plan mode, which belongs to omp's own screen, and a `/plan`
/// that was sent as a prompt in its place went to the model as words (`fix170`). A window that is given no `mode` shows no Mode and offers no `/plan`.
/// The session builds them with `build_config_options_of`; this one, with no `fast` switch, is what the tests ask.
#[cfg(any(test, test_support))]
pub fn build_config_options(current_model: &str, models: &[Value], thinking: ThinkingLevel, levels: &[ThinkingLevel]) -> Vec<Value> {
    build_config_options_of(current_model, models, thinking, levels, None)
}

fn build_config_options_of(
    current_model: &str,
    models: &[Value],
    thinking: ThinkingLevel,
    levels: &[ThinkingLevel],
    fast_mode: Option<bool>,
) -> Vec<Value> {
    let mut options = Vec::new();
    let mut model_choices: Vec<Value> = models
        .iter()
        .filter_map(|m| {
            let provider = m.get("provider").and_then(Value::as_str).unwrap_or_default();
            let id = m.get("id").or_else(|| m.get("modelId")).and_then(Value::as_str)?;
            let value = if provider.is_empty() || id.contains('/') {
                id.to_string()
            } else {
                format!("{provider}/{id}")
            };
            let name = m.get("name").or_else(|| m.get("label")).and_then(Value::as_str).unwrap_or(id);
            Some(json!({"value": value, "name": name, "description": value}))
        })
        .collect();
    if model_choices.is_empty() && !current_model.is_empty() {
        model_choices.push(json!({"value": current_model, "name": current_model, "description": current_model}));
    }
    let cur_model = if !model_choices.is_empty() {
        let cur = if current_model.is_empty() {
            model_choices[0]["value"].as_str().unwrap_or_default()
        } else {
            current_model
        };
        options.push(json!({
            "id": "model",
            "name": "Model",
            "category": "model",
            "type": "select",
            "currentValue": cur,
            "options": model_choices,
        }));
        cur
    } else {
        current_model
    };
    let on = models.iter().find(|m| {
        let provider = m.get("provider").and_then(Value::as_str).unwrap_or_default();
        let Some(id) = m.get("id").or_else(|| m.get("modelId")).and_then(Value::as_str) else {
            return false;
        };
        let full = if provider.is_empty() || id.contains('/') {
            id.to_string()
        } else {
            format!("{provider}/{id}")
        };
        full == cur_model || id == cur_model
    });
    let supports_reasoning = on.and_then(|m| m.get("reasoning").and_then(Value::as_bool)).unwrap_or(true);
    // A model whose entry says `thinking.requiresEffort` cannot be turned off: for `off` omp sends the model's lowest level and goes on reporting `off`, so a row
    // for it would have the chip say what the request does not do. The entry is omp's own word (`get_available_models`, and `get_state` for the model that is on).
    let needs_effort = supports_reasoning && on.and_then(|m| m.pointer("/thinking/requiresEffort")).and_then(Value::as_bool) == Some(true);
    let mut thinking_choices = Vec::new();
    if !needs_effort {
        thinking_choices.push(json!({"value": "off", "name": "Off"}));
    }
    thinking_choices.push(json!({"value": "auto", "name": "Auto", "description": "Auto-detect per prompt"}));
    if supports_reasoning {
        let offered = if levels.is_empty() { &ThinkingLevel::ALL[..] } else { levels };
        for level in offered {
            if !matches!(*level, ThinkingLevel::Off | ThinkingLevel::Auto) {
                thinking_choices.push(json!({"value": level.as_str(), "name": level.label()}));
            }
        }
    }
    let cur_thinking = if !supports_reasoning && !matches!(thinking, ThinkingLevel::Off | ThinkingLevel::Auto) {
        "off"
    } else {
        thinking.as_str()
    };
    options.push(json!({
        "id": "thinking",
        "name": "Thinking",
        "category": "thought_level",
        "type": "select",
        "currentValue": cur_thinking,
        "options": thinking_choices,
    }));
    if let Some(fast) = fast_mode {
        options.push(json!({
            "id": "fast",
            "name": "Fast mode",
            "category": "model_config",
            "type": "boolean",
            "currentValue": fast,
        }));
    }
    options
}

/// Pure translation from an ACP client request (`session/prompt`, `session/set_config_option`, `session/cancel`, `session/fork`, etc.)
/// or a `chat::Input` into one or more `RpcCommand`s.
///
/// Recognises `!cmd` for direct `bash` execution and `/compact [instructions]` for context compaction.
pub fn translate_acp_to_rpc(message: &Message, streaming: bool) -> Vec<RpcCommand> {
    match message {
        Message::Request { method, params, .. } | Message::Notice { method, params } => match method.as_str() {
            "session/cancel" => translate_chat_input_to_rpc(&chat::Input::Cancel, streaming),
            "session/set_config_option" => {
                let config_id = params.get("configId").and_then(Value::as_str).unwrap_or_default();
                let value_raw = params.get("value");
                let value = value_raw.and_then(Value::as_str).unwrap_or_default();
                let bool_val = value_raw
                    .and_then(Value::as_bool)
                    .unwrap_or_else(|| matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "on" | "1" | "yes"));
                match config_id {
                    // omp's RPC has no way to enter or leave its Plan mode: a `/plan` typed into a prompt is not handled by omp's own commands
                    // (it is the screen's), so its model would be asked to answer the word. No command is the true answer (`fix170`).
                    "mode" => Vec::new(),
                    "fast" | "fast_mode" => vec![RpcCommand::SetFastMode { enabled: bool_val }],
                    "thinking" | "thought_level" => match ThinkingLevel::parse(value) {
                        Some(level) => vec![RpcCommand::SetThinkingLevel { level }],
                        None => Vec::new(),
                    },
                    "model" => {
                        if value == "cycle" {
                            vec![RpcCommand::CycleModel]
                        } else if let Some((provider, model_id)) = value.split_once('/') {
                            vec![RpcCommand::SetModel { provider: provider.to_string(), model_id: model_id.to_string() }]
                        } else if !value.is_empty() {
                            vec![RpcCommand::SetModel { provider: String::new(), model_id: value.to_string() }]
                        } else {
                            Vec::new()
                        }
                    }
                    "steering_mode" => match value {
                        "all" => vec![RpcCommand::SetSteeringMode { mode: QueueMode::All }],
                        "one-at-a-time" => vec![RpcCommand::SetSteeringMode { mode: QueueMode::OneAtATime }],
                        _ => Vec::new(),
                    },
                    "follow_up_mode" => match value {
                        "all" => vec![RpcCommand::SetFollowUpMode { mode: QueueMode::All }],
                        "one-at-a-time" => vec![RpcCommand::SetFollowUpMode { mode: QueueMode::OneAtATime }],
                        _ => Vec::new(),
                    },
                    "auto_compact" | "auto_compaction" => vec![RpcCommand::SetAutoCompact { enabled: bool_val }],
                    "auto_retry" => vec![RpcCommand::SetAutoRetry { enabled: bool_val }],
                    _ => Vec::new(),
                }
            }
            // omp's `fork` takes the id of an ENTRY of the session it is in and nothing else: a session id is no entry (`Invalid entry ID for forking`),
            // and a fork by a session id is a copy of its file that the bridge makes (`OmpRpcBridge::fork_from_state`), never this command.
            "session/fork" => match params.get("entryId").and_then(Value::as_str).filter(|entry| !entry.is_empty()) {
                Some(entry_id) => vec![RpcCommand::Fork { entry_id: entry_id.to_string() }],
                None => Vec::new(),
            },
            "session/load" | "session/resume" => {
                let session_path = params.get("sessionId").and_then(Value::as_str).unwrap_or_default().to_string();
                vec![RpcCommand::SwitchSession { session_path }]
            }
            "session/prompt" => translate_prompt_params_to_rpc(params, streaming),
            _ => Vec::new(),
        },
        Message::Response { .. } => Vec::new(),
    }
}

/// Extracts prompt text and images from ACP `session/prompt` params and translates them into an `RpcCommand`
/// (`Bash` for `!cmd`, `Compact` for `/compact`, `Fork` for `/fork`, `SetSessionName` for `/name` or `/rename`, or `Prompt`).
pub fn translate_prompt_params_to_rpc(params: &Value, streaming: bool) -> Vec<RpcCommand> {
    let mut text_parts = Vec::new();
    let mut images = Vec::new();
    if let Some(items) = params.get("prompt").and_then(Value::as_array) {
        for item in items {
            match item.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(t) = item.get("text").and_then(Value::as_str) {
                        text_parts.push(t);
                    }
                }
                Some("image") => {
                    if let (Some(data), Some(mime)) = (item.get("data").and_then(Value::as_str), item.get("mimeType").and_then(Value::as_str)) {
                        images.push(ImageContent::base64(mime, data));
                    }
                }
                Some("resource") => {
                    if let Some(res) = item.get("resource") {
                        let uri = res.get("uri").and_then(Value::as_str).unwrap_or_default();
                        if let Some(t) = res.get("text").and_then(Value::as_str) {
                            text_parts.push(t);
                        } else if let (Some(blob), Some(mime)) = (res.get("blob").and_then(Value::as_str), res.get("mimeType").and_then(Value::as_str))
                            && mime.starts_with("image/")
                        {
                            images.push(ImageContent::base64(mime, blob));
                        } else if !uri.is_empty() {
                            text_parts.push(uri);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let text = text_parts.join("\n");
    translate_prompt_text_to_rpc(&text, images, streaming)
}

/// Translates a user message string (`!cmd`, `/compact`, `/fork`, `/rename`, or regular prompt) into an `RpcCommand`.
pub fn translate_prompt_text_to_rpc(text: &str, images: Vec<ImageContent>, streaming: bool) -> Vec<RpcCommand> {
    let trimmed = text.trim();
    if images.is_empty() {
        if let Some(cmd) = trimmed.strip_prefix('!').map(str::trim).filter(|s| !s.is_empty()) {
            return vec![RpcCommand::Bash { command: cmd.to_string(), timeout: None }];
        }
        if trimmed == "/compact" || trimmed.starts_with("/compact ") {
            let custom = trimmed.strip_prefix("/compact").map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            return vec![RpcCommand::Compact { custom_instructions: custom }];
        }
        if let Some(entry) = trimmed.strip_prefix("/fork ").map(str::trim).filter(|s| !s.is_empty()) {
            return vec![RpcCommand::Fork { entry_id: entry.to_string() }];
        }
        if let Some(name) = trimmed.strip_prefix("/rename ").or_else(|| trimmed.strip_prefix("/name ")).map(str::trim).filter(|s| !s.is_empty()) {
            return vec![RpcCommand::SetSessionName { name: name.to_string() }];
        }
        if trimmed == "/goal" || trimmed.starts_with("/goal ") {
            let rest = trimmed.strip_prefix("/goal").map(str::trim).unwrap_or_default();
            if rest.is_empty() || rest.eq_ignore_ascii_case("status") || rest.eq_ignore_ascii_case("get") {
                return vec![RpcCommand::Goal { op: GoalOp::Get, objective: None, token_budget: None }];
            }
            if rest.eq_ignore_ascii_case("pause") {
                return vec![RpcCommand::Goal { op: GoalOp::Pause, objective: None, token_budget: None }];
            }
            if rest.eq_ignore_ascii_case("resume") {
                return vec![RpcCommand::Goal { op: GoalOp::Resume, objective: None, token_budget: None }];
            }
            if matches!(rest.to_ascii_lowercase().as_str(), "drop" | "clear" | "stop") {
                return vec![RpcCommand::Goal { op: GoalOp::Drop, objective: None, token_budget: None }];
            }
            let obj = rest
                .strip_prefix("create ")
                .or_else(|| rest.strip_prefix("start "))
                .or_else(|| rest.strip_prefix("new "))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(rest);
            return vec![RpcCommand::Goal { op: GoalOp::Create, objective: Some(obj.to_string()), token_budget: None }];
        }
    }
    vec![RpcCommand::Prompt {
        message: text.to_string(),
        images,
        streaming_behavior: streaming.then_some(StreamingBehavior::FollowUp),
    }]
}

/// Pure translation from a `chat::Input` directly into `RpcCommand`s.
pub fn translate_chat_input_to_rpc(input: &chat::Input, streaming: bool) -> Vec<RpcCommand> {
    match input {
        chat::Input::Say { text, .. } => translate_prompt_text_to_rpc(text, Vec::new(), streaming),
        chat::Input::Cancel => vec![RpcCommand::Abort, RpcCommand::AbortBash, RpcCommand::AbortRetry],
        chat::Input::Unqueue { text, .. } => vec![
            RpcCommand::RemoveQueuedMessage { message: text.clone(), queue: QueuedMessageKind::FollowUp },
            RpcCommand::RemoveQueuedMessage { message: text.clone(), queue: QueuedMessageKind::Steering },
        ],
        chat::Input::QueueMove { from, to, .. } if from == to => vec![RpcCommand::PromoteQueuedMessage { message: String::new() }],
        chat::Input::SendNow { text, .. } => vec![RpcCommand::PromoteQueuedMessage { message: text.clone() }],
        chat::Input::Goal { op, objective } => GoalOp::parse(op)
            .map(|op| RpcCommand::Goal {
                op,
                objective: objective.clone().filter(|s| !s.trim().is_empty()),
                token_budget: None,
            })
            .into_iter()
            .collect(),
        chat::Input::CancelSubagent { id } => vec![RpcCommand::CancelSubagent { subagent_id: id.clone() }],
        chat::Input::SteerSubagent { id, message } => vec![RpcCommand::SteerSubagent {
            subagent_id: id.clone(),
            message: message.clone(),
            interrupt: None,
        }],
        chat::Input::Set { id, value } => {
            let msg = Message::Request {
                id: Value::from(1),
                method: "session/set_config_option".to_string(),
                params: json!({"configId": id, "value": value}),
            };
            translate_acp_to_rpc(&msg, streaming)
        }
        _ => Vec::new(),
    }
}

/// Determines whether `command` should be driven via `omp --mode rpc` and returns the normalized
/// command vector (e.g. expanding `omp` or `omp acp` to `omp --mode rpc`). A line that names omp's second mode, `--mode rpc-ui`, is omp's protocol
/// as well (`omp_mode`, fix187): it keeps its mode and is written with the two words, as `--mode=rpc` is.
pub fn resolve_omp_rpc_command(command: &[String], flag_omp_rpc: bool) -> Option<Vec<String>> {
    if command.is_empty() {
        return None;
    }
    let named = super::omp_mode::named(command);
    // By the names that the card of the agent knows the program by (`omp.exe` and `omp.cmd` on Windows, in any case), not by the bare word alone.
    let is_omp_bin = crate::vendors::by_binary(&command[0]) == Some(crate::vendors::VendorId::Omp);
    let is_omp_default = is_omp_bin
        && !super::omp_mode::names_another(command)
        && command.get(1).map(String::as_str) != Some("config");
    if !flag_omp_rpc && named.is_none() && !is_omp_default {
        return None;
    }
    if let Some(found) = named {
        return Some(super::omp_mode::with_words(command, found, &[super::omp_mode::FLAG, found.mode.word()]));
    }
    let mut out = command.to_vec();
    if out.get(1).map(String::as_str) == Some("acp") {
        out.splice(1..2, [super::omp_mode::FLAG.to_string(), super::omp_mode::RPC.to_string()]);
    } else {
        out.splice(1..1, [super::omp_mode::FLAG.to_string(), super::omp_mode::RPC.to_string()]);
    }
    Some(out)
}

/// Converts an `omp --mode rpc` command vector back to `omp acp` so `cursio acp` can fall back
/// automatically when `omp --mode rpc` fails to spawn or exits before answering its first request. The same for `--mode rpc-ui` (`omp_mode`).
pub fn fallback_omp_acp_command(command: &[String]) -> Option<Vec<String>> {
    let found = super::omp_mode::named(command)?;
    Some(super::omp_mode::with_words(command, found, &["acp"]))
}

/// `command` (`omp --mode rpc ...`) as it is started to go back to `session`: the same words with omp's own `--resume <session>` right after `--mode rpc`
/// (or `--mode rpc-ui`).
/// omp's rpc has no way to open a session by its id once it runs (a bare id given to `switch_session` is read as a path), so omp is started IN the session.
/// The command is left as it is when it has a `--resume` already, when `session` is no name that omp reads as a session, or when it is no `--mode rpc` command.
pub fn resumed_command(command: &[String], session: &str) -> Vec<String> {
    let mut out = command.to_vec();
    if !names_one_session(session) || has_resume_flag(command) {
        return out;
    }
    let Some(found) = super::omp_mode::named(command) else {
        return out;
    };
    out.insert(found.end(), session.to_string());
    out.insert(found.end(), "--resume".to_string());
    out
}

/// Whether `session` is a name that omp's `--resume` reads as a session: an id or the start of one (no blank and no slash in it), or the whole path of
/// a file (a blank is no harm there: the command is a list of words and not a line for a shell, and a person's folder may have one in its name). A word that
/// begins with a dash would be read as another flag, and a relative path is no id and no file that omp finds from another folder.
fn names_one_session(session: &str) -> bool {
    !session.is_empty()
        && !session.starts_with('-')
        && (std::path::Path::new(session).is_absolute() || !session.contains(|letter: char| letter.is_whitespace() || letter == '/' || letter == '\\'))
}

/// Whether the command already says which session omp starts in: whoever wrote it chose, and Cursio does not add another.
fn has_resume_flag(command: &[String]) -> bool {
    command.iter().any(|word| word == "--resume" || word == "-r" || word.starts_with("--resume="))
}

/// The session that a command starts omp in with its own `--resume` (`--resume ID`, `--resume=ID` or `-r ID`), when it names one: the bridge is IN that
/// session from the first moment, so a request to go to it is no switch (`for_command`).
pub fn resume_flag_of(command: &[String]) -> Option<String> {
    let named = |value: &str| (!value.is_empty() && !value.starts_with('-')).then(|| value.to_string());
    for (at, word) in command.iter().enumerate() {
        if let Some(value) = word.strip_prefix("--resume=") {
            return named(value);
        }
        if word == "--resume" || word == "-r" {
            return command.get(at + 1).and_then(|value| named(value));
        }
    }
    None
}

#[derive(Clone)]
enum HostToolBackend {
    Cursio(std::sync::Arc<crate::mcp::Server>),
    Stdio(std::sync::Arc<std::sync::Mutex<StdioMcpClient>>),
}

impl std::fmt::Debug for HostToolBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HostToolBackend::Cursio(_) => f.write_str("HostToolBackend::Cursio"),
            HostToolBackend::Stdio(_) => f.write_str("HostToolBackend::Stdio"),
        }
    }
}

/// A registered `host_tool_call` prepared under the bridge lock so it can execute without holding
/// the bridge mutex or blocking the `omp` stdout reader thread.
pub struct PendingHostToolCall {
    id: String,
    tool_name: String,
    args: Value,
    backend: HostToolBackend,
    cancel: crate::mcp::Cancel,
}

impl PendingHostToolCall {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn execute(self) -> HostToolResult {
        let mut res = match &self.backend {
            HostToolBackend::Cursio(server) => {
                let req = json!({
                    "jsonrpc": "2.0",
                    "id": 2,
                    "method": "tools/call",
                    "params": {
                        "name": self.tool_name,
                        "arguments": self.args,
                    }
                });
                match server.answer(&req, &self.cancel) {
                    Some(reply) => {
                        if let Some(err) = reply.get("error") {
                            let msg = err.get("message").and_then(Value::as_str).unwrap_or("tool call failed");
                            HostToolResult::error(&self.id, msg)
                        } else if let Some(result) = reply.get("result").cloned() {
                            mcp_result_to_host_tool_result(&self.id, result)
                        } else {
                            HostToolResult::error(&self.id, "empty tool result")
                        }
                    }
                    None => {
                        let msg = if self.cancel.load(std::sync::atomic::Ordering::Relaxed) {
                            TOOL_CANCELLED
                        } else {
                            // fix125: a person reads a tool's error in the Thread, and `tool server` is the code's word for what answers.
                            "tool call got no answer"
                        };
                        HostToolResult::error(&self.id, msg)
                    }
                }
            }
            HostToolBackend::Stdio(client) => client
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .call_tool(&self.tool_name, &self.args, &self.cancel),
        };
        res.id = self.id;
        res
    }
}

/// How long a tool server is given to answer. The first is for each of the two questions that start it (`initialize`, then `tools/list`: the bridge is held while they are asked, and a
/// server that said nothing held it for ever); the second is for one call of a tool. A server that is silent for that long did not answer, and the Thread says so (b4835).
#[derive(Clone, Copy, Debug)]
struct Waits {
    start: std::time::Duration,
    call: std::time::Duration,
}

/// What a tool server is given: starting one may fetch it first (`npx -y`), so the first is long, and a call may be a long job, so the second is longer. A person who does not want to
/// wait stops the turn, and that ends the wait at once (`STOP_LOOK`).
const WAITS: Waits = Waits { start: std::time::Duration::from_secs(45), call: std::time::Duration::from_secs(600) };

/// How often a wait for a tool server looks at whether the turn was stopped.
const STOP_LOOK: std::time::Duration = std::time::Duration::from_millis(100);

/// What the stop of a turn is told as, to the tool that was waiting: the words that the server of Cursio's own tools uses for it too.
const TOOL_CANCELLED: &str = "tool call was cancelled";

/// Why a question of a tool server has no answer.
enum Unanswered {
    /// The server answered with an error of its own, in its words.
    Said(String),
    /// Nothing came: it was silent for as long as it was given, or closed its output, or could not be written to; in words.
    Silent(String),
    /// The turn was stopped while the question was out.
    Stopped,
}

impl Unanswered {
    fn words(self) -> String {
        match self {
            Unanswered::Said(words) | Unanswered::Silent(words) => words,
            Unanswered::Stopped => TOOL_CANCELLED.to_string(),
        }
    }
}

struct StdioMcpClient {
    command: String,
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    /// What the server wrote, a line at a time: a thread of its own reads the pipe and sends the lines here, so that a wait for one can end by the clock or by a stop, which a read of the
    /// pipe itself cannot. The thread ends with the pipe, when the server does.
    lines: std::sync::mpsc::Receiver<String>,
    next_id: u64,
    waits: Waits,
}

/// Reads what a tool server writes, a line at a time, and sends each line on (the thread of a `StdioMcpClient`). It ends when the server closes its output or the client is gone.
fn send_lines(output: std::process::ChildStdout, send: &std::sync::mpsc::Sender<String>) {
    use std::io::BufRead;
    let mut output = std::io::BufReader::new(output);
    loop {
        let mut line = String::new();
        match output.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                if send.send(line).is_err() {
                    return;
                }
            }
        }
    }
}

/// Ends a tool server and what it started, and waits for the leader: a server that is named by `npx` is a script of npm (`npx.cmd` through `cmd` on Windows) that started it, and ending the script alone
/// left the server running with nobody to say a word to it. The server leads a group of its own (`spawn_within`), so it is the leader's number that names every program of it.
fn end_server(child: &mut std::process::Child) {
    let _ = crate::os_process::kill_hard_group(child.id() as crate::os_process::Pid);
    let _ = child.kill();
    let _ = child.wait();
}

impl Drop for StdioMcpClient {
    fn drop(&mut self) {
        end_server(&mut self.child);
    }
}

impl StdioMcpClient {
    fn spawn_within(command: &str, args: &[String], env_pairs: &[(String, String)], waits: Waits) -> Result<StdioMcpClient, String> {
        use std::process::Stdio;
        // A bare name is found in the places that every door searches, and never left to the system: it would look the name up on the
        // PATH that the entry's own `env` gives, or the process's, a relative entry of which is a folder of the project (fix114 q1).
        let program = crate::agents::way_to(command, &crate::agents::search_dirs()).ok_or_else(|| format!("{command} is not on this computer"))?;
        let mut cmd = crate::os_exec::command(program);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for (k, v) in env_pairs {
            cmd.env(k, v);
        }
        // The server leads a group of its own, so that it and what it starts are ended together (`Drop`).
        crate::os_process::own_group(&mut cmd);
        // The reason alone: `configure_mcp_servers` says which server it is, in a line of the Thread (b2948).
        let mut child = cmd.spawn().map_err(|e| crate::io_words::why(&e))?;
        let stdin = child.stdin.take().ok_or_else(|| "missing MCP stdin".to_string())?;
        let stdout = child.stdout.take().ok_or_else(|| "missing MCP stdout".to_string())?;
        let (send, lines) = std::sync::mpsc::channel();
        if let Err(error) = std::thread::Builder::new().name("mcp-server-lines".to_string()).spawn(move || send_lines(stdout, &send)) {
            // No client is made to end it in `Drop`, so it is ended here the same way: the server and what it started.
            end_server(&mut child);
            return Err(crate::io_words::why(&error));
        }
        let mut client = StdioMcpClient {
            command: command.to_string(),
            child,
            stdin,
            lines,
            next_id: 1,
            waits,
        };
        let never = crate::mcp::Cancel::new(std::sync::atomic::AtomicBool::new(false));
        let _ = client
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": {},
                    "clientInfo": {"name": "cursio-omp-rpc", "version": "1.0"}
                }),
                waits.start,
                &never,
            )
            .map_err(Unanswered::words)?;
        let _ = client.notify("notifications/initialized", json!({}));
        Ok(client)
    }

    fn notify(&mut self, method: &str, params: Value) -> Result<(), String> {
        use std::io::Write;
        let line = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        }))
        .map_err(|e| e.to_string())?;
        writeln!(self.stdin, "{line}").map_err(|e| crate::io_words::why(&e))?;
        self.stdin.flush().map_err(|e| crate::io_words::why(&e))
    }

    /// One question to the server and its answer, within `wait`: a server that says nothing for that long did not answer (the words say which, what and how long), and a stop of the
    /// turn (`stop`) ends the wait at once, so that neither holds what waits for it for ever (b4835).
    fn request(&mut self, method: &str, params: Value, wait: std::time::Duration, stop: &crate::mcp::Cancel) -> Result<Value, Unanswered> {
        use std::io::Write;
        use std::sync::mpsc::RecvTimeoutError;
        let req_id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let line = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "method": method,
            "params": params,
        }))
        .map_err(|e| Unanswered::Said(e.to_string()))?;
        writeln!(self.stdin, "{line}").map_err(|e| Unanswered::Silent(crate::io_words::why(&e)))?;
        self.stdin.flush().map_err(|e| Unanswered::Silent(crate::io_words::why(&e)))?;
        let deadline = std::time::Instant::now() + wait;
        for _ in 0..64 {
            // A line is waited for in short looks: a stop of the turn is met within one of them, and the time that the server has is the whole of `wait`.
            let heard = loop {
                if stop.load(std::sync::atomic::Ordering::Relaxed) {
                    return Err(Unanswered::Stopped);
                }
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                if left.is_zero() {
                    let waited = crate::elapsed::span(wait.as_secs().max(1));
                    return Err(Unanswered::Silent(format!("MCP server '{}' did not answer {method} in {waited}", self.command)));
                }
                match self.lines.recv_timeout(left.min(STOP_LOOK)) {
                    Ok(heard) => break heard,
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => {
                        return Err(Unanswered::Silent(format!("MCP server '{}' closed stdout", self.command)));
                    }
                }
            };
            let Ok(val) = serde_json::from_str::<Value>(heard.trim()) else {
                continue;
            };
            if val.get("id").and_then(Value::as_u64) == Some(req_id) {
                if let Some(err) = val.get("error") {
                    let msg = err.get("message").and_then(Value::as_str).unwrap_or("MCP error");
                    return Err(Unanswered::Said(msg.to_string()));
                }
                return Ok(val.get("result").cloned().unwrap_or(Value::Null));
            }
        }
        Err(Unanswered::Silent(format!("MCP server '{}' did not answer {method}", self.command)))
    }

    /// The tools that the server offers. An empty list is a server that has none, or one that answered with an error of its own, as it always was; a server that did not answer at all
    /// is an `Err` in words, for the line of the Thread that says it did not start.
    fn list_tools(&mut self) -> Result<Vec<RpcHostToolDef>, String> {
        let never = crate::mcp::Cancel::new(std::sync::atomic::AtomicBool::new(false));
        match self.request("tools/list", json!({}), self.waits.start, &never) {
            Ok(res) => Ok(mcp_tools_to_host_defs(&res)),
            Err(Unanswered::Said(_)) => Ok(Vec::new()),
            Err(unanswered) => Err(unanswered.words()),
        }
    }

    fn call_tool(&mut self, name: &str, arguments: &Value, stop: &crate::mcp::Cancel) -> HostToolResult {
        match self.request("tools/call", json!({"name": name, "arguments": arguments}), self.waits.call, stop) {
            Ok(res) => mcp_result_to_host_tool_result("", res),
            Err(unanswered) => HostToolResult::error("", unanswered.words()),
        }
    }
}

fn mcp_tools_to_host_defs(result: &Value) -> Vec<RpcHostToolDef> {
    let Some(arr) = result.get("tools").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(name) = item.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
            continue;
        };
        let label = item
            .get("title")
            .or_else(|| item.get("label"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| Some(name.to_string()));
        let description = item
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let parameters = item
            .get("inputSchema")
            .or_else(|| item.get("parameters"))
            .cloned()
            .unwrap_or_else(|| json!({"type": "object", "properties": {}}));
        out.push(RpcHostToolDef {
            name: name.to_string(),
            label,
            description,
            parameters,
            hidden: None,
        });
    }
    out
}

fn mcp_result_to_host_tool_result(id: impl Into<String>, res: Value) -> HostToolResult {
    let is_error = res.get("isError").and_then(Value::as_bool).filter(|&b| b);
    let content = res
        .get("content")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_else(|| vec![json!({"type": "text", "text": res.to_string()})]);
    let mut result_obj = json!({"content": content});
    if let Some(details) = res.get("details").or_else(|| res.get("structuredContent")) {
        result_obj["details"] = details.clone();
    }
    if is_error == Some(true) {
        HostToolResult {
            kind: "host_tool_result".to_string(),
            id: id.into(),
            result: result_obj,
            is_error: Some(true),
        }
    } else {
        HostToolResult::ok(id, result_obj)
    }
}

/// A fork of a session by its id, kept until omp has said where it files its sessions (`fork_from_state`).
#[derive(Debug)]
struct ForkByCopy {
    /// The request of the engine, which is answered when the program is in the copy.
    acp_id: Value,
    /// The session that is copied, by its id.
    source: String,
}

/// Stateful bridge between Cursio's `Engine` (which speaks ACP JSON-RPC 2.0 `Message`) and an `omp --mode rpc` child process.
/// How many messages a page of a replay asks for: the most that omp gives (256).
const REPLAY_PAGE: u64 = 256;
/// The most pages that one replay is read in: a session of this many pages is more than a Thread can show, and an omp that never says which page is the last is not waited for for ever.
const REPLAY_PAGES_MOST: usize = 4096;

/// A replay that is read by pages (`get_messages_page`) because omp could not send the messages whole: which page is waited for, and what omp said of the whole.
#[derive(Debug)]
struct Paging {
    /// The id of the question of the page that is waited for.
    waiting: String,
    /// The cursor that page was asked with (none for the first): a page that names it again as the next is a loop.
    asked_with: Option<String>,
    /// How many pages were asked for.
    pages: usize,
    /// What omp said when it could not send the whole: the reason that is told where no page can be read either.
    because: String,
}

/// A change of a setting that the engine asked for and omp has not answered yet: the command that went to omp for it, and what it asked. Each is answered by omp's answer to its own command, so that
/// two changes that are out together (the model and then the effort, as a start by a profile or a choice of both makes them) are each given their own answer, whichever order omp answers in.
#[derive(Debug, Default)]
struct PendingConfig {
    /// The id of the command that went to omp (`rpc_N`).
    rpc_id: String,
    /// The kind of the command (`RpcCommand::kind_name`), by which an answer that names no id of ours is matched.
    command: &'static str,
    /// The engine's request that omp's answer to this command answers; none for a second command that one request made.
    acp_id: Option<Value>,
    thinking: Option<ThinkingLevel>,
    model: Option<String>,
    fast: Option<bool>,
}

/// How many changes that wait for omp's answer are kept: a change that omp never answers is not kept for ever.
const MOST_PENDING_CONFIGS: usize = 16;

/// A `!command` that was said and has not ended: the turn that it holds ends with its answer, and no other answer of omp's `bash` is its end.
#[derive(Debug)]
struct PendingBash {
    /// The engine's `session/prompt` that the command's end answers.
    acp_id: Value,
    /// The call that the Thread draws for the command.
    call_id: String,
    /// The id of the frame that began it, which its answer carries: an answer that comes late for an earlier command (one that the turn went on without) is no answer of this one.
    rpc_id: String,
}

/// The answer to a prompt that omp's `agent_end` ended, held for the frames that come right after it (b4798). omp says in `agent_end` that the run yielded, and a moment later in
/// `prompt_result` whether the session is SETTLED (`sessionSettled`: nothing live, queued or running in the background that could wake it again); the engine is told that first, so
/// that the end of the turn is a done-for-now where something could wake the session (`omp_settle`). An omp that does not say the end yielded is answered at the end, as it was.
#[derive(Debug)]
struct HeldEnd {
    id: Value,
    result: Result<Value, Failure>,
    /// How many answers to the bridge's own requests have come since the end: the second lets the answer go whatever else was said, for an omp whose `prompt_result` does not come.
    responses: u8,
}

#[derive(Debug)]
pub struct OmpRpcBridge {
    pub session_id: String,
    pub model: String,
    pub models: Vec<Value>,
    pub thinking: ThinkingLevel,
    pub thinking_levels: Vec<ThinkingLevel>,
    pub fast_mode: Option<bool>,
    pub context_window: u64,
    pub streaming: bool,
    next_req_seq: u64,
    next_elicit_id: u64,
    pending_session_open: Option<(Value, String)>,
    /// Whether omp has answered `get_available_models`, with its list or with a refusal. A session that is opened before it has says so (`modelsPending`),
    /// and the update that brings the list says that it is the list (`modelsListed`): a model that was asked for at the start waits for it (fix209,
    /// `engine/model_wait.rs`).
    models_answered: bool,
    /// The session that was open when another was asked for (`switch_session`): the one to be in again when omp will not switch.
    switching_from: Option<String>,
    /// A switch was refused: the `get_messages` that was asked for along with it is of the session that stays, and is not told as the other's.
    drop_replay: bool,
    /// Whether omp agreed to protocol 2 (`negotiate_protocol`): what it cannot send whole is then over 64 MiB and no longer over 1 MiB, which the words of a replay that failed say.
    protocol_two: bool,
    /// The frame that omp is cutting in pieces, as far as its pieces have come (protocol 2).
    pieces: Pieces,
    /// Whether the Thread was told of a frame whose pieces did not fit: once is enough, for it is the program that is wrong.
    pieces_told: bool,
    /// The replay that is read by pages, because omp could not send the messages whole.
    paging: Option<Paging>,
    /// The `get_state` that came while pages of the replay were still to come: the open that it ends waits for the rows, and ends when they are told (`end_paging`).
    state_held: Option<RpcResponseFrame>,
    pending_prompt_acp_id: Option<Value>,
    /// The answer to the prompt that `agent_end` ended, while omp's word on the session is waited for (`HeldEnd`, `release_end`).
    held_end: Option<HeldEnd>,
    /// The engine was told that something could still wake the session and has not been told since that it is quiet: the frame `session_settled` is told it (`settle_notice`).
    unsettled_told: bool,
    /// The `!command` that holds the turn (`PendingBash`).
    pending_bash_call: Option<PendingBash>,
    pending_compact_acp_id: Option<Value>,
    /// A switch into a session whose file names an id waits for omp's answer to who holds that session (`get_session_lease`): nothing is switched until it
    /// comes (`lease_to_ask`, `lease_answered`).
    lease_wait: Option<LeaseWait>,
    /// The changes of a setting that the engine asked for and omp has not answered, oldest first (`PendingConfig`).
    pending_configs: Vec<PendingConfig>,
    /// The `get_state` that was put to omp because it said `model_changed` and did not say which model (fix197, b829): the id of the question, none where no
    /// question is out. Its answer tells the engine the options; until it comes, the bridge tells none out of what it holds, which is the old model.
    state_asked_for_chip: Option<String>,
    pending_fork_acp_id: Option<Value>,
    /// A fork of a session by its id waits for the `get_state` in which omp says which folder it files its sessions in: the copy is made there.
    pending_fork_copy: Option<ForkByCopy>,
    /// The copy that the program was sent into and has not yet said it is in, and the session it is a copy of: a switch that omp will not make
    /// takes the copy away again, so that a failed fork leaves no file in the folder of omp's sessions.
    fork_copy_file: Option<(std::path::PathBuf, String)>,
    /// Whether the program was started with no tools and no extensions, so that it can change nothing: omp's protocol has no mode that only reads
    /// (`PLAN_IS_IN_ITS_OWN_SCREEN`), and a side (`vendors::side`) asks for one. Only this start is told as a mode of `plan`, never another.
    cannot_change: bool,
    pending_branch_turn: Option<usize>,
    /// The turns of the way were asked for, for the tree window (`get_branch_messages`): the answer is the window's, and no rewind's.
    tree_way_pending: bool,
    /// The turns of the way that the window was last told: what is told again with the reason where the whole tree cannot be read.
    tree_way: Vec<crate::chat::TreeTurn>,
    deferred_after_branch: Vec<RpcCommand>,
    pending_goal_acp_id: Option<Value>,
    pending_elicit: HashMap<u64, ExtensionUiRequest>,
    /// The picks that are still to be made for a list of ticks that a person has answered as one card, as omp asks the list again (`Picking`).
    picking: Option<Picking>,
    /// A Stop was asked and the run that it stops has not ended: a form that the Stop cancels is no news for the Thread, because the line that ends the Stop says that the turn is over.
    stopped: bool,
    /// The sign-in that a window began and omp has not ended: the page that omp opens belongs to it, and no other is sent behind it (`login_still_waiting`).
    login: Option<SignIn>,
    /// The reading of the accounts that the window of `/logout` asked for, while its answers are waited for (`omp_logout.rs`).
    logout_read: Option<LogoutRead>,
    /// The sign-outs that the window began and omp has not answered, by the id of the command: which provider and account, and the words the window used for them in the note that says how it went.
    signing_out: HashMap<String, SigningOut>,
    /// The entry of the session's tree that the open being made is to stand at (`leaf` of a `session/load` into the session omp is in): it is moved to before the messages are read
    /// (`begin_switch`), so that what is read is the way that ends there.
    pending_leaf: Option<String>,
    /// The words that omp gave back with that move (`editorText`: those of the turn that was gone back to), told for the field once the open is done.
    leaf_text: Option<String>,
    pending_promote: HashMap<String, String>,
    /// The side questions that were sent (`btw`) and have no end yet, by the id of the request, each with the topic it goes on from: omp's answer to a question that it did
    /// not take does not say which one it was.
    pending_btw: HashMap<String, Option<String>>,
    req_commands: HashMap<String, String>,
    roster: plan::Roster,
    /// The commands that omp runs in the background, and the prompts of the bridge's own that ask for them and stop them (`jobs.rs`).
    jobs: jobs::Jobs,
    host_tool_defs: Vec<RpcHostToolDef>,
    host_tool_backends: Vec<HostToolBackend>,
    /// What each of the backends listed when it was last asked, whole and in the order of the backends: the tools that omp was told are the first of each name among them (`registered`).
    host_tool_listed: Vec<Vec<RpcHostToolDef>>,
    host_tool_routes: HashMap<String, usize>,
    /// How long the servers of Cursio's own that a session listed may ask for the window that the person lent to the Thread: until the next session is begun on this bridge, or the bridge
    /// ends. A call of the session before that is still on its way is then refused, and is given nothing of what is lent to the session after (`configure_mcp_servers`).
    window_tenure: Option<crate::mcp::window::Tenure>,
    in_flight_host_tools: HashMap<String, crate::mcp::Cancel>,
    /// What the helpers said, which is kept between their frames until a block of it ends (`omp_helper`).
    helper_words: super::omp_helper::Words,
    /// The reads of a helper's file that omp was asked for and has not answered, by the id of the request.
    helper_reads: HashMap<String, super::omp_helper::Reading>,
    /// The tool servers that a session listed and that did not start, which the Thread has been told of: each is told once (`configure_mcp_servers`).
    tool_servers_told: std::collections::HashSet<String>,
    /// How long a tool server of a session's list is given to answer (`WAITS`; a test gives a short one).
    tool_waits: Waits,
    /// Whether the start of the program lets an extension run, so that the status line of one is read (`omp_status::armed`).
    context_channel: bool,
    /// The session, the model and the generation of the last reading of an extension that was kept: one that comes with a lower generation for the same session and model is a reply that came late.
    context_seen: Option<(String, String, u64)>,
    /// The last lines of an extension that came when the bridge could not yet say which session or model it is in (at a start, or between two sessions), oldest first and at most `PARKED_READINGS`; they are read again when the
    /// session or the model of the bridge changes (`context_unparked`).
    context_parked: Vec<String>,
    /// The session and the model that the bridge was in when the newest of `context_parked` came.
    context_parked_in: (String, String),
}

/// How many lines of an extension that came before the session was known are kept until it is: omp says the first reading of a session as it opens it, and a line of the session it left may follow.
const PARKED_READINGS: usize = 4;

impl Default for OmpRpcBridge {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(clippy::wrong_self_convention)]
impl OmpRpcBridge {
    /// The bridge of omp as it is started with `command`: when that names a session by omp's own `--resume`, the bridge is in that session from the first moment
    /// (`resume_flag_of`).
    pub fn for_command(command: &[String]) -> OmpRpcBridge {
        let mut bridge = OmpRpcBridge::new();
        // omp that was started in a session by its own flag is in it already: a request to load that session is no switch (`way_to_open`).
        if let Some(session) = resume_flag_of(command) {
            bridge.session_id = session;
        }
        let has = |flag: &str| command.iter().any(|word| word == flag);
        bridge.cannot_change = has("--no-tools") && has("--no-extensions");
        bridge.context_channel = omp_status::armed(command);
        bridge
    }

    /// The fact that the status line of an extension makes for the engine (`omp_status`), or none: where the start of the program shut extensions out, where the text is not the line, where it is of another
    /// session or another model than the one omp is in (a reply that came after a switch), and where a reading of the same session and model was kept with a higher generation (a reply that came after a
    /// compaction). omp's extension says the first reading of a session as it is in it, before the answers that tell the bridge which session that is: a line that comes where the session or the model is not
    /// known yet, or between two sessions (`between_sessions`), waits for them (`context_unparked`); one that comes at any other time for another session is of a session that is over.
    fn context_status(&mut self, text: Option<&str>) -> Option<Value> {
        if !self.context_channel {
            return None;
        }
        let text = text?;
        let reading = omp_status::read(text)?;
        let known = !self.session_id.is_empty() && !self.model.is_empty();
        if !known || reading.session != self.session_id || reading.model != self.model {
            if !known || self.between_sessions() {
                self.context_parked.push(text.to_string());
                if self.context_parked.len() > PARKED_READINGS {
                    self.context_parked.remove(0);
                }
                self.context_parked_in = (self.session_id.clone(), self.model.clone());
            }
            return None;
        }
        let late = self.context_seen.as_ref().is_some_and(|(session, model, generation)| *session == reading.session && *model == reading.model && *generation > reading.generation);
        if late {
            return None;
        }
        self.context_seen = Some((reading.session.clone(), reading.model.clone(), reading.generation));
        Some(omp_status::update_of(&reading))
    }

    /// Whether the bridge has asked omp to open another session and has not yet been told which one it is in (`begin_switch`, `session/new`, a fork).
    fn between_sessions(&self) -> bool {
        self.pending_session_open.is_some() || self.switching_from.is_some()
    }

    /// The updates of the lines that waited for the session and the model of the bridge (`context_status`), once either of them has changed. Each line is read as if it had come now, so a line of another
    /// session or model, or of an older generation, is dropped as it would be, and the rest are told in the order they came; a line of a session that the bridge is not in yet, while it is between two, waits on.
    fn context_unparked(&mut self) -> Vec<Value> {
        if self.context_parked.is_empty() || (&self.context_parked_in.0, &self.context_parked_in.1) == (&self.session_id, &self.model) {
            return Vec::new();
        }
        let parked = std::mem::take(&mut self.context_parked);
        parked.iter().filter_map(|text| self.context_status(Some(text))).collect()
    }

    /// Why a request to go to `target`, from a Thread in the folder `cwd`, is not made at all, or `None` when it is made (or needs nothing). omp's
    /// `switch_session` takes a FILE: any other name is a path relative to the folder omp runs in, where it makes a new EMPTY session and writes it
    /// (the id as its name, and a hidden `.ID.lock.os`) into the person's own folder (the real check of 2026-11-02, C53). So a name that is no
    /// absolute path is refused. A file of another folder is refused too where its folder is known to be another (omp names the folder of its sessions
    /// by the path they are for, `--tmp-x--`): omp answers that switch with `cancelled` after it has left its lock. A name of any other shape is left to
    /// omp, which answers `cancelled` for a file that is not of this folder.
    fn way_not_to_open(&self, target: &str, cwd: &str) -> Option<&'static str> {
        if target.is_empty() || target == self.session_id {
            return None;
        }
        let file = std::path::Path::new(target);
        if !file.is_absolute() {
            return Some(SESSION_BY_ITS_ID);
        }
        let of_folder = file.parent().and_then(|dir| dir.file_name()).and_then(|name| name.to_str());
        let of_folder = of_folder.filter(|name| name.len() > 4 && name.starts_with("--") && name.ends_with("--"))?;
        if cwd.is_empty() {
            return None;
        }
        let here = crate::os_fs::canonical(cwd).unwrap_or_else(|_| std::path::PathBuf::from(cwd));
        // The letters of the name are told apart by their case on a Unix and not on Windows, as the list of sessions has it (`after_name`): a folder that a terminal
        // made under `c:\work\app` is the folder of `C:\Work\App`.
        let own = crate::vendors::omp::project_folder(&here);
        (crate::vendors::after_name(of_folder, &own) != Some("")).then_some(SESSION_OF_ANOTHER_FOLDER)
    }

    /// The session that omp is to be asked about before it is switched to `target`: the id in the name of a file `<time>_<id>.jsonl`, when omp is not in that
    /// session. None where no switch is made, where the name has no id (nothing is known of the session), and where omp is in it already: the session that omp is in
    /// is held by omp itself, which says nothing of whether another holds it.
    fn lease_to_ask(&self, target: &str) -> Option<String> {
        if target.is_empty() || target == self.session_id {
            return None;
        }
        session_of_file(target).filter(|session| *session != self.session_id)
    }

    /// Goes to the session `target` when it is not the one omp is in (its file is switched to, then its messages and its state are asked for), as a request to go
    /// back to a session does at once where nobody could hold it.
    fn begin_switch(&mut self, id: Value, method: String, target: String, to_rpc: &mut Vec<String>) {
        if !target.is_empty() && target != self.session_id {
            self.switching_from = Some(std::mem::replace(&mut self.session_id, target.clone()));
            self.send_cmd(RpcCommand::SwitchSession { session_path: target }, to_rpc);
        }
        let leaf = self.pending_leaf.take();
        if method == "session/load" {
            // The place comes first: omp moves its leaf, and the messages that are read next are those of the way that ends there.
            if let Some(leaf) = leaf {
                self.send_cmd(RpcCommand::NavigateTree { target_id: leaf.clone(), entry_id: leaf, summarize: false }, to_rpc);
            }
            self.send_cmd(RpcCommand::GetMessages, to_rpc);
        }
        self.pending_session_open = Some((id, method));
        self.send_cmd(RpcCommand::GetState, to_rpc);
    }

    /// What omp cannot send in one answer, in the words of a person: 1 MiB until protocol 2 is agreed, and 64 MiB after.
    fn limit_words(&self) -> &'static str {
        if self.protocol_two { "64 MiB" } else { "1 MiB" }
    }

    /// The note that says that the messages of the session could not be read (`omp_replay_failed`): omp's own words, or the plain ones where it was the limit, which is
    /// 1 MiB (`replay_failed_words`) until protocol 2 is agreed and 64 MiB after.
    fn replay_failed_note(&self, error: Option<&str>) -> Message {
        let why = if self.protocol_two { replay_words_for_limit(error, self.limit_words()) } else { replay_failed_words(error) };
        session_update_notice(&self.session_id, json!({"sessionUpdate": "omp_replay_failed", "why": why}))
    }

    /// The replay that was read by pages is over, whole or as far as it went: the state of the open that was held for it is read now, so that the open is answered after the rows.
    fn end_paging(&mut self, to_rpc: &mut Vec<String>, to_engine: &mut Vec<Message>) {
        self.paging = None;
        if let Some(state) = self.state_held.take() {
            self.handle_rpc_response(state, to_rpc, to_engine);
        }
    }

    /// A frame that omp cut in pieces could not be put together (a piece is missing, or comes out of order, or is not what omp writes): the frame is left out, and the Thread is told
    /// once, for it is the program that is wrong and not a thing that a person can mend.
    fn tell_pieces_left_out(&mut self, to_engine: &mut Vec<Message>) {
        if !std::mem::replace(&mut self.pieces_told, true) {
            to_engine.push(note_update(&self.session_id, "warning", tr!("A long message from omp came in pieces that did not fit together, so it was left out.")));
        }
    }

    /// omp answered who holds the session that a switch waits for. A session that is held is not gone to: it is answered in the words that make the engine wait and
    /// ask again (`SESSION_HELD`). An answer that says no (omp before 18.14.1 has no such command), one that does not name the session, and one that comes to a
    /// question that is no longer waited for change nothing: the switch is made as it was made before the question.
    fn lease_answered(&mut self, resp: &RpcResponseFrame, to_rpc: &mut Vec<String>, to_engine: &mut Vec<Message>) {
        if self.lease_wait.as_ref().is_none_or(|wait| resp.id.as_deref() != Some(wait.question.as_str())) {
            return;
        }
        let Some(wait) = self.lease_wait.take() else { return };
        let held = resp.success
            && resp
                .data
                .as_ref()
                .and_then(|data| data.get("held"))
                .and_then(Value::as_array)
                .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(wait.session.as_str())));
        if held {
            to_engine.push(Message::Response { id: wait.acp_id, result: Err(Failure { code: -32603, message: SESSION_HELD.to_string(), data: None }) });
        } else {
            self.begin_switch(wait.acp_id, wait.method, wait.target, to_rpc);
        }
    }

    pub fn new() -> OmpRpcBridge {
        OmpRpcBridge {
            session_id: "omp-rpc-1".to_string(),
            model: String::new(),
            models: Vec::new(),
            thinking: ThinkingLevel::Medium,
            thinking_levels: ThinkingLevel::ALL.to_vec(),
            fast_mode: None,
            context_window: 200_000,
            streaming: false,
            next_req_seq: 1,
            next_elicit_id: 9_000,
            pending_session_open: None,
            models_answered: false,
            switching_from: None,
            drop_replay: false,
            protocol_two: false,
            pieces: Pieces::default(),
            pieces_told: false,
            paging: None,
            state_held: None,
            pending_prompt_acp_id: None,
            held_end: None,
            unsettled_told: false,
            pending_bash_call: None,
            pending_compact_acp_id: None,
            lease_wait: None,
            pending_configs: Vec::new(),
            state_asked_for_chip: None,
            pending_fork_acp_id: None,
            pending_fork_copy: None,
            fork_copy_file: None,
            cannot_change: false,
            pending_branch_turn: None,
            tree_way_pending: false,
            tree_way: Vec::new(),
            deferred_after_branch: Vec::new(),
            pending_goal_acp_id: None,
            pending_elicit: HashMap::new(),
            picking: None,
            stopped: false,
            login: None,
            logout_read: None,
            signing_out: HashMap::new(),
            pending_leaf: None,
            leaf_text: None,
            pending_promote: HashMap::new(),
            pending_btw: HashMap::new(),
            req_commands: HashMap::new(),
            roster: plan::Roster::default(),
            jobs: jobs::Jobs::default(),
            host_tool_defs: Vec::new(),
            host_tool_backends: Vec::new(),
            host_tool_listed: Vec::new(),
            host_tool_routes: HashMap::new(),
            window_tenure: None,
            in_flight_host_tools: HashMap::new(),
            helper_words: super::omp_helper::Words::default(),
            helper_reads: HashMap::new(),
            tool_servers_told: std::collections::HashSet::new(),
            tool_waits: WAITS,
            context_channel: true,
            context_seen: None,
            context_parked: Vec::new(),
            context_parked_in: (String::new(), String::new()),
        }
    }

    /// Number of in-flight RPC commands tracked by the bridge.
    pub fn pending_command_count(&self) -> usize {
        self.req_commands.len()
    }

    /// Number of in-flight interactive extension UI elicitations tracked by the bridge.
    pub fn pending_elicit_count(&self) -> usize {
        self.pending_elicit.len()
    }

    /// Whether picks are still to be made for a list of ticks that a person answered (`Picking`): none is left once the question has ended.
    #[cfg(any(test, test_support))]
    pub fn is_picking(&self) -> bool {
        self.picking.is_some()
    }

    fn alloc_rpc_id(&mut self, cmd_name: &str) -> String {
        let id = format!("rpc_{}", self.next_req_seq);
        self.next_req_seq = self.next_req_seq.wrapping_add(1);
        if self.req_commands.len() >= MAX_PENDING_RPC
            && let Some(drop_key) = self.req_commands.keys().next().cloned()
        {
            self.req_commands.remove(&drop_key);
        }
        self.req_commands.insert(id.clone(), cmd_name.to_string());
        id
    }

    fn send_cmd(&mut self, cmd: RpcCommand, out_rpc: &mut Vec<String>) -> String {
        if matches!(cmd, RpcCommand::Abort | RpcCommand::AbortAndPrompt { .. } | RpcCommand::AbortAndRestoreQueue) {
            self.cancel_all_host_tools();
        }
        // What the person says reaches omp with the tools of the servers as they are now, told before it: a turn does not begin with the tools of the start of the session.
        if matches!(cmd, RpcCommand::Prompt { .. } | RpcCommand::Steer { .. } | RpcCommand::FollowUp { .. } | RpcCommand::AbortAndPrompt { .. }) {
            self.refresh_host_tools(out_rpc);
        }
        let id = self.alloc_rpc_id(cmd.kind_name());
        out_rpc.push(cmd.into_frame(id.clone()).to_json_line());
        id
    }

    /// Tells the window of the accounts the list, once the reading that it asked for waits for no answer any more (`LogoutRead`).
    fn logout_read_over(&mut self, to_engine: &mut Vec<Message>) {
        if !self.logout_read.as_ref().is_some_and(LogoutRead::is_over) {
            return;
        }
        if let Some(read) = self.logout_read.take() {
            to_engine.push(session_update_notice(&self.session_id, read.update()));
        }
    }

    /// Starts the tool servers that a session lists, and gives what the Thread is to be told of them: one quiet line for each server that did not start, in words, and said once for the
    /// session (a load or a fork reads the same list again) (b2948).
    fn configure_mcp_servers(&mut self, params: &Value, to_rpc: &mut Vec<String>) -> Vec<Message> {
        self.configure_mcp_servers_with(params, to_rpc, crate::mcp::window::relayed_for(crate::vendors::VendorId::Omp))
    }

    /// `configure_mcp_servers` with `window`, the one that the servers of Cursio's own are to ask for: the one this computer has for omp, or a test's own.
    fn configure_mcp_servers_with(&mut self, params: &Value, to_rpc: &mut Vec<String>, window: Option<std::sync::Arc<dyn crate::mcp::window::Lent>>) -> Vec<Message> {
        // A session that is begun replaces the one before it, whatever it lists: what the servers of that one may ask of the window ends here, and a call of one of them that is still on its way is
        // refused. The window's process knows the Thread by its pane and not by its session, and would answer that call with what the person lent to this one (`mcp::window::Tenure`).
        self.window_tenure = Some(crate::mcp::window::Tenure::begin());
        let Some(servers) = params.get("mcpServers").and_then(Value::as_array) else {
            return Vec::new();
        };
        if servers.is_empty() {
            return Vec::new();
        }
        let mut defs: Vec<RpcHostToolDef> = Vec::new();
        let mut backends: Vec<HostToolBackend> = Vec::new();
        let mut listed: Vec<Vec<RpcHostToolDef>> = Vec::new();
        let mut routes: HashMap<String, usize> = HashMap::new();
        // The servers that did not start: how the session calls each, and why.
        let mut unstarted: Vec<(String, String)> = Vec::new();

        for srv in servers {
            let Some(command) = srv.get("command").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
                continue;
            };
            let name = srv.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(command).to_string();
            let args: Vec<String> = srv
                .get("args")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            let env_pairs: Vec<(String, String)> = srv
                .get("env")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            let name = item.get("name")?.as_str()?.to_string();
                            let value = item.get("value")?.as_str()?.to_string();
                            Some((name, value))
                        })
                        .collect()
                })
                .unwrap_or_default();

            if args.first().map(String::as_str) == Some("mcp")
                && let Ok(opts) = crate::mcp::Options::parse(&args[1..])
            {
                let pane = env_pairs
                    .iter()
                    .find(|(k, _)| k == "CURSIO_PANE")
                    .and_then(|(_, v)| v.trim().parse::<u32>().ok())
                    .or_else(|| std::env::var("CURSIO_PANE").ok().and_then(|v| v.trim().parse::<u32>().ok()));
                // Run at every call, so a bare name is found now or the entry is left out (as a server that does not start is).
                let Some(exe) = crate::agents::way_to(command, &crate::agents::search_dirs()) else {
                    unstarted.push((name, format!("{command} is not on this computer")));
                    continue;
                };
                let spawner = crate::mcp::Spawner::of(&exe);
                // The window that the person may lend to this Thread's agent is the one tool that this server lists while it is lent (`mcp::window`): where it is the tool's own, the window's process says
                // from the connection whether this program is in the pane of a Thread that was lent one, and a server that is asked again (`refresh_host_tools`) lists it only while that is so, and
                // only while this session lasts (`window_tenure`).
                let held = self.window_tenure.as_ref().zip(window.clone()).map(|(tenure, window)| tenure.holds(window));
                let server = crate::mcp::Server::new(&opts, Box::new(spawner)).in_pane(pane).with_window(held);
                let cancel = crate::mcp::Cancel::new(std::sync::atomic::AtomicBool::new(false));
                if let Some(reply) = server.answer(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}}), &cancel)
                    && let Some(result) = reply.get("result")
                {
                    let srv_defs = mcp_tools_to_host_defs(result);
                    // Kept though it lists nothing yet: what a server of Cursio's own lists changes while a session goes on, and only a server that is kept is asked again (`refresh_host_tools`).
                    let backend_idx = backends.len();
                    backends.push(HostToolBackend::Cursio(std::sync::Arc::new(server)));
                    listed.push(srv_defs.clone());
                    for def in srv_defs {
                        if let std::collections::hash_map::Entry::Vacant(e) = routes.entry(def.name.clone()) {
                            e.insert(backend_idx);
                            defs.push(def);
                        }
                    }
                }
                continue;
            }

            match StdioMcpClient::spawn_within(command, &args, &env_pairs, self.tool_waits) {
                Ok(mut client) => match client.list_tools() {
                    Ok(srv_defs) => {
                        if !srv_defs.is_empty() {
                            let backend_idx = backends.len();
                            backends.push(HostToolBackend::Stdio(std::sync::Arc::new(std::sync::Mutex::new(client))));
                            listed.push(srv_defs.clone());
                            for def in srv_defs {
                                if let std::collections::hash_map::Entry::Vacant(e) = routes.entry(def.name.clone()) {
                                    e.insert(backend_idx);
                                    defs.push(def);
                                }
                            }
                        }
                    }
                    // A server that took the question and said nothing is told like one that did not start: the row says which and why, and the session goes on without its tools.
                    Err(why) => unstarted.push((name, why)),
                },
                Err(why) => unstarted.push((name, why)),
            }
        }

        self.host_tool_defs = defs.clone();
        self.host_tool_backends = backends;
        self.host_tool_listed = listed;
        self.host_tool_routes = routes;
        if !defs.is_empty() {
            self.send_cmd(RpcCommand::SetHostTools { tools: defs }, to_rpc);
        }
        let mut notes = Vec::new();
        for (name, why) in unstarted {
            if self.tool_servers_told.insert(name.clone()) {
                let words = tr_f!("The MCP server {name} did not start: {why}", name = name, why = why);
                notes.push(session_update_notice(&self.session_id, json!({"sessionUpdate": "notice", "level": "info", "message": words})));
            }
        }
        notes
    }

    /// The tools that omp is told of, and the backend that a call of each goes to, from what each backend lists: the first backend that names a tool serves it, as when a session lists its servers.
    fn registered(listed: &[Vec<RpcHostToolDef>]) -> (Vec<RpcHostToolDef>, HashMap<String, usize>) {
        let mut defs = Vec::new();
        let mut routes = HashMap::new();
        for (backend, tools) in listed.iter().enumerate() {
            for def in tools {
                if let std::collections::hash_map::Entry::Vacant(slot) = routes.entry(def.name.clone()) {
                    slot.insert(backend);
                    defs.push(def.clone());
                }
            }
        }
        (defs, routes)
    }

    /// The tool servers that run in this program are asked for their tools again, and omp is told the whole set once more when it is not the one it has. What a server of Cursio's own lists changes
    /// while a session goes on (a plugin that was switched on or off, a window that the person lent to this Thread or took back), and omp takes its host tools only from what it is told, so a
    /// session that listed them once would never see the change. It is asked before what the person says goes on to omp (`send_cmd`), so a turn begins with the tools as they are now; a tool
    /// that was taken away while a turn went on is refused by its server when it is called. A server that does not answer keeps what it listed before, and a server that is a program of its own
    /// is not asked here: the question would wait for it. Whether omp was told.
    fn refresh_host_tools(&mut self, to_rpc: &mut Vec<String>) -> bool {
        let cancel = crate::mcp::Cancel::new(std::sync::atomic::AtomicBool::new(false));
        let mut listed = self.host_tool_listed.clone();
        for (at, backend) in self.host_tool_backends.iter().enumerate() {
            let HostToolBackend::Cursio(server) = backend else { continue };
            let asked = server.answer(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}}), &cancel);
            if let Some(result) = asked.as_ref().and_then(|reply| reply.get("result"))
                && let Some(slot) = listed.get_mut(at)
            {
                *slot = mcp_tools_to_host_defs(result);
            }
        }
        let (defs, routes) = Self::registered(&listed);
        self.host_tool_listed = listed;
        if defs == self.host_tool_defs {
            return false;
        }
        self.host_tool_defs = defs.clone();
        self.host_tool_routes = routes;
        self.send_cmd(RpcCommand::SetHostTools { tools: defs }, to_rpc);
        true
    }

    fn prepare_host_tool(&mut self, id: &str, tool_name: &str, args: &Value) -> Option<PendingHostToolCall> {
        let &backend_idx = self.host_tool_routes.get(tool_name)?;
        let backend = self.host_tool_backends.get(backend_idx)?.clone();
        let cancel = crate::mcp::Cancel::new(std::sync::atomic::AtomicBool::new(false));
        if self.in_flight_host_tools.len() >= MAX_PENDING_RPC
            && let Some(drop_key) = self.in_flight_host_tools.keys().next().cloned()
        {
            self.in_flight_host_tools.remove(&drop_key);
        }
        self.in_flight_host_tools.insert(id.to_string(), std::sync::Arc::clone(&cancel));
        Some(PendingHostToolCall {
            id: id.to_string(),
            tool_name: tool_name.to_string(),
            args: args.clone(),
            backend,
            cancel,
        })
    }

    pub fn finish_host_tool(&mut self, id: &str) {
        self.in_flight_host_tools.remove(id);
    }

    fn cancel_host_tool(&mut self, id: &str) {
        if let Some(cancel) = self.in_flight_host_tools.remove(id) {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn cancel_all_host_tools(&mut self) {
        for (_, cancel) in self.in_flight_host_tools.drain() {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// What the window is told of the tree (`omp_tree`, which the engine makes `Event::Tree`): the turns, whether they are all of the tree or only the
    /// way to where the session is, and why the tree could not be read.
    fn tree_update(&self, turns: Vec<crate::chat::TreeTurn>, complete: bool, error: Option<String>) -> Message {
        session_update_notice(&self.session_id, json!({"sessionUpdate": "omp_tree", "turns": turns, "complete": complete, "error": error}))
    }

    /// Rewinds the active `omp --mode rpc` session in place to the `user_turn_index`-th user message
    /// by requesting `get_branch_messages` and then sending `branch` with that entry's `entryId`.
    /// Any prompt or queued message sent before `get_branch_messages` resolves is held and flushed
    /// immediately after `branch`.
    pub fn truncate_to_user_turn(&mut self, user_turn_index: usize, to_rpc: &mut Vec<String>) {
        self.pending_branch_turn = Some(user_turn_index);
        self.send_cmd(RpcCommand::GetForkMessages, to_rpc);
    }

    pub fn config_options(&self) -> Vec<Value> {
        let mut options = build_config_options_of(&self.model, &self.models, self.thinking, &self.thinking_levels, self.fast_mode);
        if self.cannot_change {
            // The one start that is told to the engine as a mode that only reads: a program with no tools and no extensions answers and changes nothing, which
            // is what a side asks of its agent (`Options::side`). The mode is no switch: it is the only value there is.
            options.push(json!({
                "id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "plan",
                "options": [{"value": "plan", "name": "Read only", "description": "omp was started with no tools: it answers and changes nothing"}],
            }));
        }
        options
    }

    /// Whether what the bridge holds of the settings may be behind omp: the engine asked for a change that omp has not answered yet, or a `model_changed` that
    /// named no model was put to omp and is not answered yet (fix197, b829). omp 18.14.0 says `model_changed` (no model) and `thinking_level_changed` BEFORE it
    /// answers `set_model`, and the bridge learns the model from the answer, so an update made out of its own options in between says the OLD model: the person
    /// chose, the chip said the new one, then the old one twice, then the new one again. While this is so the events teach what they carry and tell the engine
    /// nothing, and the answer (to the change or to the question) tells the whole truth in one message.
    fn options_may_lag(&self) -> bool {
        !self.pending_configs.is_empty() || self.state_asked_for_chip.is_some()
    }

    /// The options as an update for the engine, told only where they are not behind omp (`options_may_lag`).
    fn tell_options(&self, to_engine: &mut Vec<Message>) {
        if !self.options_may_lag() {
            to_engine.push(session_update_notice(&self.session_id, json!({"sessionUpdate": "config_option_update", "configOptions": self.config_options()})));
        }
    }

    /// The update that tells the engine whether anything could still wake omp's session (`omp_settle`), kept so that the end of it is told once (`unsettled_told`).
    fn settle_notice(&mut self, settled: bool) -> Message {
        self.unsettled_told = !settled;
        session_update_notice(&self.session_id, json!({"sessionUpdate": "omp_settle", "settled": settled}))
    }

    /// Lets go of the answer that waited for omp's word on the session (`HeldEnd`). `settled` is what `prompt_result` said, none where nothing did: a session that is not settled is
    /// told to the engine ahead of the answer.
    fn release_end(&mut self, settled: Option<bool>, to_engine: &mut Vec<Message>) {
        let Some(held) = self.held_end.take() else {
            return;
        };
        if settled == Some(false) {
            to_engine.push(self.settle_notice(false));
        }
        to_engine.push(Message::Response { id: held.id, result: held.result });
    }

    /// Processes a JSON-RPC 2.0 line emitted by `Engine` (`Out::Agent`), returning `(rpc_lines_to_send, acp_messages_for_engine)`.
    pub fn from_engine(&mut self, line: &str) -> (Vec<String>, Vec<Message>) {
        let mut to_rpc = Vec::new();
        let mut to_engine = Vec::new();
        if let Some(frame) = parse_command(line) {
            if frame.id.is_some() {
                to_rpc.push(line.to_string());
            } else {
                self.send_cmd(frame.command, &mut to_rpc);
            }
            return (to_rpc, to_engine);
        }
        if serde_json::from_str::<ExtensionUiResponse>(line.trim())
            .is_ok_and(|ext| ext.kind == "extension_ui_response")
            || serde_json::from_str::<HostToolResult>(line.trim())
                .is_ok_and(|res| res.kind == "host_tool_result")
            || serde_json::from_str::<HostUriResult>(line.trim())
                .is_ok_and(|res| res.kind == "host_uri_result")
        {
            to_rpc.push(line.to_string());
            return (to_rpc, to_engine);
        }
        let Some(msg) = parse(line) else {
            return (to_rpc, to_engine);
        };
        match msg {
            Message::Request { id, method, params } => match method.as_str() {
                "initialize" => {
                    self.send_cmd(RpcCommand::SetSubagentSubscription { enabled: true }, &mut to_rpc);
                    self.send_cmd(RpcCommand::GetAvailableModels, &mut to_rpc);
                    self.send_cmd(RpcCommand::GetAvailableThinkingLevels, &mut to_rpc);
                    self.send_cmd(RpcCommand::GetAvailableCommands, &mut to_rpc);
                    to_engine.push(Message::Response {
                        id,
                        result: Ok(json!({
                            "protocolVersion": PROTOCOL,
                            "agentInfo": {"name": "omp", "title": "omp", "version": "rpc"},
                            "agentCapabilities": {
                                "loadSession": true,
                                "promptCapabilities": {"embeddedContext": true, "image": true},
                                "sessionCapabilities": {"fork": {}, "resume": {}},
                            },
                            "authMethods": [],
                        })),
                    });
                }
                "session/new" => {
                    to_engine.extend(self.configure_mcp_servers(&params, &mut to_rpc));
                    self.pending_session_open = Some((id, "session/new".to_string()));
                    self.lease_wait = None;
                    self.send_cmd(RpcCommand::GetState, &mut to_rpc);
                }
                "session/load" | "session/resume" => {
                    let target = params.get("sessionId").and_then(Value::as_str).unwrap_or_default().to_string();
                    // What omp would do with a name that is no file of this folder is worse than a refusal (`way_not_to_open`): it is not asked.
                    let cwd = params.get("cwd").and_then(Value::as_str).unwrap_or_default();
                    if let Some(words) = self.way_not_to_open(&target, cwd) {
                        to_engine.push(Message::Response {
                            id,
                            result: Err(Failure { code: -32602, message: words.to_string(), data: None }),
                        });
                        return (to_rpc, to_engine);
                    }
                    to_engine.extend(self.configure_mcp_servers(&params, &mut to_rpc));
                    // A place in the session's tree that the window asked to stand at (`leaf`): kept for `begin_switch`, and only for the session that omp is in, since no
                    // other file is walked with a place of this one.
                    self.leaf_text = None;
                    self.pending_leaf = params
                        .get("leaf")
                        .and_then(Value::as_str)
                        .filter(|leaf| !leaf.is_empty() && (target.is_empty() || target == self.session_id))
                        .map(str::to_string);
                    // A request that comes now is the one that is waited for: an answer that comes late to an older question starts nothing.
                    self.lease_wait = None;
                    // A switch into a session that ANOTHER omp holds is not refused by omp, which writes a copy and goes on there (omp 18.14.1 says who holds
                    // what: `get_session_lease`). So omp is asked first, and the switch is made when the answer says that nobody holds that session.
                    if let Some(session) = self.lease_to_ask(&target) {
                        let question = self.send_cmd(RpcCommand::GetSessionLease { session_ids: vec![session.clone()] }, &mut to_rpc);
                        self.lease_wait = Some(LeaseWait { acp_id: id, method, target, session, question });
                        return (to_rpc, to_engine);
                    }
                    self.begin_switch(id, method, target, &mut to_rpc);
                }
                "session/fork" => {
                    to_engine.extend(self.configure_mcp_servers(&params, &mut to_rpc));
                    let named = |key: &str| params.get(key).and_then(Value::as_str).filter(|name| !name.is_empty()).map(str::to_string);
                    match (named("entryId"), named("sessionId")) {
                        // A MESSAGE of the session that the program is in: omp's own `fork`, which moves the program into the fork. It takes the id of
                        // an entry and nothing else (`Invalid entry ID for forking`), so it is asked for no other name.
                        (Some(entry), _) => {
                            self.pending_fork_acp_id = Some(id);
                            self.send_cmd(RpcCommand::GetForkMessages, &mut to_rpc);
                            self.send_cmd(RpcCommand::Fork { entry_id: entry }, &mut to_rpc);
                        }
                        // A SESSION by its id (a Thread's Fork, a side): omp cannot fork what it is not in, so the session's file is copied into the folder
                        // omp files in (`omp_copy`) and omp is sent into the copy. Where that folder is, omp says in `get_state`.
                        (None, Some(source)) => {
                            self.pending_fork_copy = Some(ForkByCopy { acp_id: id, source });
                            self.send_cmd(RpcCommand::GetState, &mut to_rpc);
                        }
                        (None, None) => to_engine.push(Message::Response {
                            id,
                            result: Err(Failure { code: -32602, message: "omp could not fork: no session was named".to_string(), data: None }),
                        }),
                    }
                }
                "session/set_config_option" => {
                    let config_id = params.get("configId").or_else(|| params.get("id")).and_then(Value::as_str).unwrap_or_default().to_string();
                    // No `mode` is offered (`build_config_options_of`), so this is a window or a script that asks for one all the same: omp is sent nothing,
                    // least of all a prompt that its model would answer, and the answer says why.
                    if config_id == "mode" {
                        to_engine.push(Message::Response {
                            id,
                            result: Err(Failure { code: -32602, message: PLAN_IS_IN_ITS_OWN_SCREEN.to_string(), data: None }),
                        });
                        return (to_rpc, to_engine);
                    }
                    let cmds = translate_acp_to_rpc(&Message::Request { id: id.clone(), method, params }, self.streaming);
                    if cmds.is_empty() {
                        to_engine.push(Message::Response {
                            id,
                            result: Ok(json!({"configOptions": self.config_options()})),
                        });
                    } else {
                        let mut acp_id = Some(id.clone());
                        for mut cmd in cmds {
                            let mut waiting = PendingConfig { command: cmd.kind_name(), acp_id: acp_id.take(), ..PendingConfig::default() };
                            if let RpcCommand::SetThinkingLevel { level } = &cmd {
                                waiting.thinking = Some(*level);
                            } else if let RpcCommand::SetFastMode { enabled } = &cmd {
                                waiting.fast = Some(*enabled);
                            } else if let RpcCommand::SetModel { provider, model_id } = &mut cmd {
                                if provider.is_empty()
                                    && let Some(found_prov) = self.models.iter().find_map(|m| {
                                        let mid = m.get("id").or_else(|| m.get("modelId")).and_then(Value::as_str)?;
                                        (mid == model_id).then(|| m.get("provider").and_then(Value::as_str).unwrap_or_default().to_string())
                                    })
                                    && !found_prov.is_empty()
                                {
                                    *provider = found_prov;
                                }
                                waiting.model = Some(if provider.is_empty() {
                                    model_id.clone()
                                } else {
                                    format!("{provider}/{model_id}")
                                });
                            }
                            waiting.rpc_id = self.send_cmd(cmd, &mut to_rpc);
                            self.pending_configs.push(waiting);
                            if self.pending_configs.len() > MOST_PENDING_CONFIGS {
                                self.pending_configs.remove(0);
                            }
                        }
                    }
                }
                "session/prompt" => {
                    self.stopped = false;
                    let cmds = translate_prompt_params_to_rpc(&params, self.streaming);
                    for cmd in cmds {
                        match &cmd {
                            RpcCommand::Bash { command, .. } => {
                                let call_id = format!("bash_{}", self.next_req_seq);
                                to_engine.push(session_update_notice(
                                    &self.session_id,
                                    json!({
                                        "sessionUpdate": "tool_call",
                                        "toolCallId": call_id,
                                        "title": format!("bash: {command}"),
                                        "kind": "execute",
                                        "status": "in_progress",
                                        "rawInput": {"command": command},
                                    }),
                                ));
                                let rpc_id = self.send_cmd(cmd, &mut to_rpc);
                                self.pending_bash_call = Some(PendingBash { acp_id: id.clone(), call_id, rpc_id });
                            }
                            RpcCommand::Compact { .. } => {
                                self.pending_compact_acp_id = Some(id.clone());
                                to_engine.push(session_update_notice(
                                    &self.session_id,
                                    json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "Compacting context…\n"}}),
                                ));
                                self.send_cmd(cmd, &mut to_rpc);
                            }
                            RpcCommand::Fork { .. } | RpcCommand::Branch { .. } | RpcCommand::SetSessionName { .. } => {
                                self.pending_prompt_acp_id = Some(id.clone());
                                self.send_cmd(cmd, &mut to_rpc);
                            }
                            RpcCommand::Goal { .. } => {
                                self.pending_goal_acp_id = Some(id.clone());
                                self.send_cmd(cmd, &mut to_rpc);
                            }
                            _ => {
                                self.pending_prompt_acp_id = Some(id.clone());
                                if self.pending_branch_turn.is_some() {
                                    self.deferred_after_branch.push(cmd);
                                } else {
                                    self.send_cmd(cmd, &mut to_rpc);
                                }
                            }
                        }
                    }
                }
                "session/cancel" => {
                    self.stop_picking();
                    self.stopped = true;
                    for cmd in translate_acp_to_rpc(&Message::Request { id: id.clone(), method, params }, self.streaming) {
                        self.send_cmd(cmd, &mut to_rpc);
                    }
                    to_engine.push(Message::Response { id, result: Ok(json!({})) });
                }
                _ => {}
            },
            Message::Notice { method, params } => {
                match method.as_str() {
                    "session/cancel" => {
                        self.stop_picking();
                        self.stopped = true;
                        for cmd in translate_acp_to_rpc(&Message::Notice { method, params }, self.streaming) {
                            self.send_cmd(cmd, &mut to_rpc);
                        }
                    }
                    "omp/follow_up" => {
                        if let Some(msg) = params.get("message").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                            let cmd = RpcCommand::FollowUp { message: msg.to_string(), images: Vec::new() };
                            if self.pending_branch_turn.is_some() {
                                self.deferred_after_branch.push(cmd);
                            } else {
                                self.send_cmd(cmd, &mut to_rpc);
                            }
                        }
                    }
                    "omp/steer" => {
                        if let Some(msg) = params.get("message").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                            let cmd = RpcCommand::Steer { message: msg.to_string(), images: Vec::new() };
                            if self.pending_branch_turn.is_some() {
                                self.deferred_after_branch.push(cmd);
                            } else {
                                self.send_cmd(cmd, &mut to_rpc);
                            }
                        }
                    }
                    // The model window opened: the models are read again, so that it lists what omp has now.
                    "omp/models" => {
                        self.send_cmd(RpcCommand::GetAvailableModels, &mut to_rpc);
                    }
                    // The tree window opened: the turns of the way are asked for first (a short answer, which the window shows at once) and the
                    // whole tree after it (a long one, whose line may be over the bound and then never comes). A rewind in flight owns
                    // `get_branch_messages`, and the way is left to the tree.
                    "omp/tree" => {
                        if self.pending_branch_turn.is_none() && !self.tree_way_pending {
                            self.tree_way_pending = true;
                            self.send_cmd(RpcCommand::GetForkMessages, &mut to_rpc);
                        }
                        self.send_cmd(RpcCommand::GetTree, &mut to_rpc);
                    }
                    // The window of the providers opened: omp is asked which it can sign in to, and the answer is one update (`omp_login_providers`).
                    "omp/login_providers" => {
                        self.send_cmd(RpcCommand::GetLoginProviders, &mut to_rpc);
                    }
                    // A side question of the window's panel (`/btw`): omp answers it from the session as it stands. The answer comes as frames (`btw_delta`, `btw_record`) and,
                    // when it is over, as the response; the one that omp did not take is told as its own update, with the topic that it went on from (`handle_rpc_response`).
                    "omp/btw" => {
                        let question = params.get("question").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
                        let record_id = params.get("recordId").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
                        if let Some(question) = question {
                            if self.pending_btw.len() >= MAX_PENDING_RPC {
                                to_engine.push(session_update_notice(&self.session_id, json!({
                                    "sessionUpdate": "omp_btw_refused", "recordId": record_id, "error": "busy"
                                })));
                            } else {
                                // omp 19 otherwise inherits the session's steering preference.
                                let id = self.alloc_rpc_id("btw");
                                let command = RpcCommand::Btw { question: question.to_string(), record_id: record_id.clone() };
                                let mut frame = json!(command.into_frame(id.clone()));
                                frame["inject"] = json!(false);
                                to_rpc.push(frame.to_string());
                                self.pending_btw.insert(id, record_id);
                            }
                        }
                    }
                    // The answer that is being written is stopped. `btw_cancel` overtakes the serial queue in omp, so it reaches a question that is still being answered.
                    "omp/btw_cancel" => {
                        let record_id = params.get("recordId").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
                        self.send_cmd(RpcCommand::BtwCancel { record_id }, &mut to_rpc);
                    }
                    // The panel of the side questions opened: omp lists the topics it keeps for the session (`omp_btw_history`).
                    "omp/btw_history" => {
                        self.send_cmd(RpcCommand::GetBtwHistory, &mut to_rpc);
                    }
                    // A provider was picked: omp signs in to it. omp answers when the person is done at the browser and takes nothing else until then, so a second
                    // pick is not sent, and says why.
                    "omp/login" => {
                        let provider = params.get("providerId").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
                        let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
                        if let Some(provider) = provider {
                            if let Some(waiting) = &self.login {
                                let why = login_still_waiting(&waiting.name);
                                to_engine.push(session_update_notice(&self.session_id, login_done_update(provider, name, Some(&why))));
                            } else {
                                let request = self.send_cmd(RpcCommand::Login { provider_id: provider.to_string() }, &mut to_rpc);
                                self.login = Some(SignIn { request, provider: provider.to_string(), name: name.to_string() });
                            }
                        }
                    }
                    // The window of the accounts opened (`/logout`): omp is asked for the providers it has a key for, then for the accounts of each, and the window is told the list once, when the
                    // last answer is in (`omp_logout_accounts`). A window that asks again takes the place of the reading before it.
                    "omp/logout_accounts" => {
                        let id = self.send_cmd(RpcCommand::GetLoginProviders, &mut to_rpc);
                        self.logout_read = Some(LogoutRead::asking(id));
                    }
                    // An account was picked there: omp signs it out. The end is told as `omp_logout_done`, with the words that the window gave for the provider and the account.
                    "omp/logout" => {
                        let provider = params.get("providerId").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
                        let credential = params.get("credentialId").and_then(Value::as_u64);
                        if let (Some(provider), Some(credential)) = (provider, credential) {
                            let id = self.send_cmd(RpcCommand::Logout { provider_id: provider.to_string(), credential_id: credential }, &mut to_rpc);
                            if self.signing_out.len() < MAX_PENDING_RPC {
                                let words = |key: &str| params.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
                                self.signing_out.insert(id, SigningOut { provider: provider.to_string(), name: words("name"), label: words("label") });
                            }
                        }
                    }
                    "omp/branch" | "omp/truncate" => {
                        if let Some(idx) = params
                            .get("userTurnIndex")
                            .or_else(|| params.get("user_turn_index"))
                            .and_then(Value::as_u64)
                        {
                            self.truncate_to_user_turn(idx as usize, &mut to_rpc);
                        }
                    }
                    "omp/promote_queued_message" => {
                        if let Some(msg) = params.get("message").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                            let id = self.send_cmd(RpcCommand::PromoteQueuedMessage { message: msg.to_string() }, &mut to_rpc);
                            if self.pending_promote.len() < MAX_PENDING_RPC {
                                self.pending_promote.insert(id, msg.to_string());
                            }
                        }
                    }
                    "omp/remove_queued_message" => {
                        if let Some(msg) = params.get("message").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                            self.send_cmd(
                                RpcCommand::RemoveQueuedMessage { message: msg.to_string(), queue: QueuedMessageKind::FollowUp },
                                &mut to_rpc,
                            );
                            self.send_cmd(
                                RpcCommand::RemoveQueuedMessage { message: msg.to_string(), queue: QueuedMessageKind::Steering },
                                &mut to_rpc,
                            );
                        }
                    }
                    "omp/goal" => {
                        if let Some(op_str) = params.get("op").and_then(Value::as_str)
                            && let Some(op) = GoalOp::parse(op_str)
                        {
                            let objective = params.get("objective").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
                            let token_budget = params.get("tokenBudget").or_else(|| params.get("token_budget")).and_then(Value::as_u64);
                            self.send_cmd(RpcCommand::Goal { op, objective, token_budget }, &mut to_rpc);
                        }
                    }
                    // A Stop of a command that omp runs in the background: the plain prompt of omp's own `/jobs kill`, never a signal (`jobs.rs`).
                    "omp/stop_job" => self.jobs_stop(&params, &mut to_rpc, &mut to_engine),
                    "omp/cancel_subagent" | "omp/cancel_job" => {
                        if let Some(id) = params
                            .get("subagentId")
                            .or_else(|| params.get("jobId"))
                            .or_else(|| params.get("toolCallId"))
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty())
                        {
                            self.send_cmd(RpcCommand::CancelSubagent { subagent_id: id.to_string() }, &mut to_rpc);
                        }
                    }
                    "omp/read_helper" => {
                        // The chip of a helper's card: its file is asked for once at a time. The helper need not be one that this bridge saw begin (a window
                        // that was opened late did not): omp knows the helpers that ran in its process, and an id that it does not know is its error to say.
                        if let (Some(id), Some(card)) = (
                            params.get("subagentId").and_then(Value::as_str).filter(|s| !s.is_empty()),
                            params.get("card").and_then(Value::as_str).filter(|s| !s.is_empty()),
                        ) && !self.helper_reads.values().any(|read| read.helper == id)
                        {
                            let (reading, rows) = self.helper_words.reading(id, card);
                            let asked = RpcCommand::GetSubagentMessages { subagent_id: Some(id.to_string()), session_file: None, from_byte: None };
                            let request = self.send_cmd(asked, &mut to_rpc);
                            self.helper_reads.insert(request, reading);
                            for update in rows {
                                to_engine.push(session_update_notice(&self.session_id, update));
                            }
                        }
                    }
                    "omp/steer_subagent" => {
                        if let (Some(id), Some(msg)) = (
                            params.get("subagentId").and_then(Value::as_str).filter(|s| !s.is_empty()),
                            params.get("message").and_then(Value::as_str).filter(|s| !s.is_empty()),
                        ) {
                            let interrupt = params.get("interrupt").and_then(Value::as_bool);
                            self.send_cmd(
                                RpcCommand::SteerSubagent {
                                    subagent_id: id.to_string(),
                                    message: msg.to_string(),
                                    interrupt,
                                },
                                &mut to_rpc,
                            );
                        }
                    }
                    _ => {}
                }
            }
            Message::Response { id, result } => {
                if let Some(elicit_num) = id.as_u64()
                    && let Some(req) = self.pending_elicit.remove(&elicit_num)
                {
                    match (&req, &result) {
                        // A form is answered with its data, or asked again for the fields that broke a rule of it.
                        (ExtensionUiRequest::Form { .. }, Ok(val)) => self.answer_form(&req, val, &mut to_rpc, &mut to_engine),
                        // A form that failed on the way is cancelled as one that was given up: the turn of omp ends with it, and the Thread says so.
                        (ExtensionUiRequest::Form { id, .. }, Err(_)) => {
                            to_rpc.push(ExtensionUiResponse::cancelled(id.as_str()).to_json_line());
                            self.say_form_cancelled(&mut to_engine);
                        }
                        _ => {
                            let ext_resp = match result {
                                Ok(val) => self.answer_dialog(&req, &val),
                                Err(_) => ExtensionUiResponse::cancelled(req.id()),
                            };
                            to_rpc.push(ext_resp.to_json_line());
                        }
                    }
                }
            }
        }
        (to_rpc, to_engine)
    }

    /// A form of omp 19.1.0 that the person answered (`omp_form`): omp is sent the data of it where every rule of the form holds. Where a field breaks one, omp is sent nothing yet:
    /// the Thread is told which rule and the fields that broke one are asked again as a card of their own (a new request of the same form, which keeps what was answered well).
    /// A form that cannot be answered after `MOST_ROUNDS` of that is let go of with a line that says why, and a form that was not accepted is `cancelled`.
    fn answer_form(&mut self, req: &ExtensionUiRequest, result: &Value, to_rpc: &mut Vec<String>, to_engine: &mut Vec<Message>) {
        use crate::acp::omp_form::Answered;
        let ExtensionUiRequest::Form { id, html, timeout, retry } = req else {
            return;
        };
        match crate::acp::omp_form::answered(html, retry.as_deref(), result) {
            Answered::Data(data) => to_rpc.push(ExtensionUiResponse::form(id.as_str(), data).to_json_line()),
            // omp ends the turn at a form that was cancelled (it sends the model nothing more), so the Thread says that the question is over and the turn with it, unless it was a Stop that cancelled it.
            Answered::Cancelled => {
                to_rpc.push(ExtensionUiResponse::cancelled(id.as_str()).to_json_line());
                self.say_form_cancelled(to_engine);
            }
            Answered::Gave(words) => {
                to_rpc.push(ExtensionUiResponse::cancelled(id.as_str()).to_json_line());
                to_engine.push(note_update(&self.session_id, "warning", &words));
            }
            Answered::Again { retry, lines } => {
                let again = ExtensionUiRequest::Form { id: id.clone(), html: html.clone(), timeout: *timeout, retry: Some(Box::new(retry)) };
                let elicit_id = self.next_elicit_id;
                match extension_ui_to_elicitation(&self.session_id, Value::from(elicit_id), &again) {
                    Some(card) => {
                        self.next_elicit_id = self.next_elicit_id.wrapping_add(1);
                        self.pending_elicit.insert(elicit_id, again);
                        to_engine.push(note_update(&self.session_id, "warning", &lines.join("\n")));
                        to_engine.push(card);
                    }
                    None => to_rpc.push(ExtensionUiResponse::cancelled(id.as_str()).to_json_line()),
                }
            }
        }
    }

    /// The Thread's note that a form was cancelled and the turn with it. A Stop is told by the line that ends it, so a form that the Stop cancels adds no note to say it again.
    fn say_form_cancelled(&self, to_engine: &mut Vec<Message>) {
        if !self.stopped {
            to_engine.push(note_update(&self.session_id, "info", tr!(FORM_CANCELLED_WORDS)));
        }
    }

    /// What omp is answered for a dialog that the person answered. A list of ticks is answered by its first pick, and the picks after it are kept to be made as omp
    /// asks the list again (`Picking`); every other dialog is answered at once, as `elicitation_reply_to_extension_ui` says.
    fn answer_dialog(&mut self, req: &ExtensionUiRequest, result: &Value) -> ExtensionUiResponse {
        if let Some(ticks) = Ticks::of(req)
            && result.get("action").and_then(Value::as_str) == Some("accept")
            && let Some(content) = result.get("content").and_then(Value::as_object)
        {
            let (first, picking) = ticks.begin(req.id(), ticks.wish(content));
            self.picking = picking;
            return first;
        }
        elicitation_reply_to_extension_ui(req.id(), req, result)
    }

    /// A frame of a list of ticks that a person answered, asked again by omp, or the `input` for the words that were picked: answered with the next pick (`Picking::on`).
    /// None for a frame that is no part of it, which the picking does not outlive.
    fn play_picks(&mut self, req: &ExtensionUiRequest) -> Option<ExtensionUiResponse> {
        let played = self.picking.as_mut()?.on(req);
        match played {
            Played::Answer(answer) => Some(answer),
            Played::Last(answer) => {
                self.picking = None;
                Some(answer)
            }
            Played::Over => {
                self.picking = None;
                None
            }
        }
    }

    /// A Stop: the picks that are left are not made, and the list that omp asks next is answered `cancelled`, so that no frame of it is left waiting.
    fn stop_picking(&mut self) {
        if let Some(picking) = self.picking.as_mut() {
            picking.stopped = true;
        }
    }

    /// Processes a JSON line emitted by `omp --mode rpc` on stdout, returning `(rpc_lines_to_send, acp_messages_for_engine)`.
    #[cfg(any(test, test_support))]
    pub fn from_rpc(&mut self, line: &str) -> (Vec<String>, Vec<Message>) {
        let (mut to_rpc, to_engine, pending) = self.from_rpc_defer_host_tool(line);
        if let Some(call) = pending {
            let id = call.id().to_string();
            let reply = call.execute();
            self.finish_host_tool(&id);
            to_rpc.push(reply.to_json_line());
        }
        (to_rpc, to_engine)
    }

    /// Processes a JSON line emitted by `omp --mode rpc` on stdout, returning any registered `host_tool_call`
    /// as a [`PendingHostToolCall`] so the caller can execute it outside the bridge mutex.
    pub fn from_rpc_defer_host_tool(&mut self, line: &str) -> (Vec<String>, Vec<Message>, Option<PendingHostToolCall>) {
        let (to_rpc, mut to_engine, pending) = self.read_frame(line, false);
        // What an extension said before the frame that tells the session was read comes after it: the answer of an open is told before the first reading of the session it opened.
        for update in self.context_unparked() {
            to_engine.push(session_update_notice(&self.session_id, update));
        }
        (to_rpc, to_engine, pending)
    }

    /// Reads one frame of omp: a line as omp wrote it, or (`whole`) the frame that the pieces of a long one made when the last had come, which may be as long as the pieces
    /// make (`RPC_WHOLE_BYTES`) and not as long as a line may be.
    fn read_frame(&mut self, line: &str, whole: bool) -> (Vec<String>, Vec<Message>, Option<PendingHostToolCall>) {
        let mut to_rpc = Vec::new();
        let mut to_engine = Vec::new();
        // The tree is nested deeper than the parser takes (a session of a hundred turns is some five hundred levels): it is read by the scanner of
        // `omp_tree` before anything is parsed, and goes to the window as turns.
        if let Some(answer) = super::omp_tree::answer(line) {
            if let Some(id) = super::omp_tree::request_id(line) {
                self.req_commands.remove(id);
            }
            let (turns, error) = match answer {
                super::omp_tree::Answer::Read(turns) if !turns.is_empty() => (turns, None),
                // A tree with no turn that the person wrote, where the way had some, is a tree that was not understood: the way stands.
                super::omp_tree::Answer::Read(_) => (self.tree_way.clone(), None),
                super::omp_tree::Answer::Failed(words) => (self.tree_way.clone(), Some(words)),
            };
            to_engine.push(self.tree_update(turns, true, error));
            return (to_rpc, to_engine, None);
        }
        let parsed = if whole { parse_stdout_frame_within(line, RPC_WHOLE_BYTES as usize) } else { parse_stdout_frame(line) };
        let Some(frame) = parsed else {
            return (to_rpc, to_engine, None);
        };
        // A frame that is no piece, between the pieces of another, ends that frame: omp writes none there, and the pieces that are left would not make it.
        if !matches!(frame, RpcStdoutFrame::Chunk(_)) && self.pieces.cut_off() {
            self.tell_pieces_left_out(&mut to_engine);
        }
        match frame {
            RpcStdoutFrame::Chunk(piece) => {
                if whole {
                    // The frame that pieces made is no piece of another frame: omp's own decoder does not take pieces of pieces.
                    self.tell_pieces_left_out(&mut to_engine);
                } else {
                    match self.pieces.put(&piece) {
                        Put::Held => {}
                        Put::Whole(text) => return self.read_frame(&text, true),
                        Put::Wrong => self.tell_pieces_left_out(&mut to_engine),
                    }
                }
            }
            RpcStdoutFrame::Response(resp) => {
                // The second answer of omp to what the bridge has asked since `agent_end` lets go of a held end whatever else has been said: an omp whose `prompt_result` does not come is not waited for.
                if let Some(held) = self.held_end.as_mut() {
                    held.responses = held.responses.saturating_add(1);
                    if held.responses >= 2 {
                        self.release_end(None, &mut to_engine);
                    }
                }
                self.handle_rpc_response(resp, &mut to_rpc, &mut to_engine)
            }
            RpcStdoutFrame::Event(event) => {
                // Any frame but the two that carry omp's word on the session lets go of an answer that waited for it: omp has gone on, and the word is not coming (b4798).
                if !matches!(event, RpcEvent::PromptResult { .. } | RpcEvent::SessionSettled { .. }) {
                    self.release_end(None, &mut to_engine);
                }
                match &event {
                    RpcEvent::Ready { supported_protocol_versions, max_frame_bytes, max_reassembled_frame_bytes, .. } => {
                        // A program that has just begun: what was agreed with the one before it, and the frame that it was cutting, are not this one's.
                        self.protocol_two = false;
                        self.pieces = Pieces::default();
                        // Protocol 2 first, where omp offers what the bridge reads of it: whatever else is asked for, a frame that omp then writes over 1 MiB is not lost.
                        if offers_pieces(supported_protocol_versions, max_frame_bytes, max_reassembled_frame_bytes) {
                            self.send_cmd(RpcCommand::NegotiateProtocol { protocol_version: 2 }, &mut to_rpc);
                        }
                        self.send_cmd(RpcCommand::SetAskDialog { enabled: true }, &mut to_rpc);
                        // Every event, each update as its increment only (`MessageUpdates`): a long answer is not written again whole with each word.
                        self.send_cmd(RpcCommand::SetEventFilter { events: None, message_updates: Some(MessageUpdates::Delta) }, &mut to_rpc);
                    }
                    RpcEvent::AgentStart => {
                        self.streaming = true;
                        self.stopped = false;
                    }
                    RpcEvent::AgentEnd { messages, yielded, is_terminal, awaiting_async_work } => {
                        let was_stopped = self.stopped;
                        self.streaming = false;
                        self.picking = None;
                        self.stopped = false;
                        self.cancel_all_host_tools();
                        self.send_cmd(RpcCommand::GetSessionStats, &mut to_rpc);
                        // A PAUSE is an `agent_end` that says both `yielded` and `isTerminal` are false (omp 19.4.3): the model's loop stopped and the session goes on by itself (a reminder of open todos, a retry,
                        // a compaction or a hook that continues the run). A run opens at its first `agent_start` and closes at exactly one terminal `agent_end`, which `prompt_result` follows, so the prompt is
                        // not answered at a pause: the turn would end there and the rest of the run would go on with no turn around it. It is answered at the end that yields, or at `prompt_result`. An omp that
                        // says less (an older one says neither flag) and a turn that the person stopped are answered at this end, as they always were.
                        let pause = !was_stopped && yielded.as_bool() == Some(false) && is_terminal.as_bool() == Some(false);
                        if !pause && let Some(acp_id) = self.pending_prompt_acp_id.take() {
                            let last_assistant = messages.iter().rev().find(|m| {
                                m.get("role").and_then(Value::as_str) == Some("assistant")
                                    || m.get("message").and_then(|inner| inner.get("role")).and_then(Value::as_str) == Some("assistant")
                            });
                            let msg_obj = last_assistant.and_then(|m| m.get("message").or(Some(m)));
                            let stop_reason = msg_obj.and_then(|m| m.get("stopReason")).and_then(Value::as_str).unwrap_or_default();
                            let err_msg = msg_obj
                                .and_then(|m| m.get("errorMessage").or_else(|| m.get("error")))
                                .and_then(Value::as_str)
                                .filter(|s| !s.is_empty());
                            let result = if stop_reason == "error"
                                && let Some(err) = err_msg
                            {
                                let status = msg_obj.and_then(|m| m.get("errorStatus")).and_then(Value::as_u64);
                                Err(Failure { code: -32603, message: err.to_string(), data: prompt_error_data(status) })
                            } else {
                                let acp_stop = if stop_reason == "aborted" { "cancelled" } else { "end_turn" };
                                Ok(json!({"stopReason": acp_stop}))
                            };
                            // An omp that says this end is the run's yield (`yielded`, or `isTerminal` where it omits that) follows it with `prompt_result`, which says whether the session
                            // is settled: the answer waits for that word, a frame or two (`HeldEnd`, b4798). An end that omp does not call a yield, or says nothing of, is answered now as
                            // it always was, and one that says that only a background job could resume the agent is the first word that something could still wake it.
                            if yielded.as_bool().or(is_terminal.as_bool()) == Some(true) {
                                self.held_end = Some(HeldEnd { id: acp_id, result, responses: 0 });
                            } else {
                                if awaiting_async_work.as_bool() == Some(true) {
                                    to_engine.push(self.settle_notice(false));
                                }
                                to_engine.push(Message::Response { id: acp_id, result });
                            }
                        }
                        // A run that omp began by itself (a job woke the agent) has no prompt that `prompt_result` ends: where it ended waiting for another job, the commands that run are asked for here.
                        if !pause && self.held_end.is_none() && !self.jobs_prompt_is_out() && awaiting_async_work.as_bool() == Some(true) {
                            self.jobs_after(true, &mut to_rpc);
                        }
                    }
                    RpcEvent::MessageEnd { message, .. } => {
                        let inner = message.get("message").unwrap_or(message);
                        if let Some(usage) = inner.get("usage").filter(|u| u.is_object())
                            && let Some(update) = stats_to_usage_update(usage, self.context_window)
                        {
                            to_engine.push(session_update_notice(&self.session_id, update));
                        }
                    }
                    // The page that omp opens for a sign-in that this window began is the sign-in's: it is told with the provider it belongs to and the words that omp gives
                    // with it, and the window opens it. The same frame with no sign-in of ours behind it is what it always was, a note with the address.
                    RpcEvent::ExtensionUiRequest(ExtensionUiRequest::OpenUrl { url, instructions, .. }) if self.login.is_some() => {
                        if let Some(wait) = &self.login {
                            let mut update = json!({"sessionUpdate": "omp_login_link", "providerId": wait.provider, "name": wait.name, "url": url});
                            if let Some(words) = instructions.as_deref().filter(|words| !words.trim().is_empty()) {
                                update["instructions"] = json!(words);
                            }
                            to_engine.push(session_update_notice(&self.session_id, update));
                        }
                        return (to_rpc, to_engine, None);
                    }
                    RpcEvent::ExtensionUiRequest(ExtensionUiRequest::Cancel { target_id, .. }) => {
                        // omp took its dialog back (the person answered it in omp's own screen, or its time ran out): the question stood in the
                        // Thread for good. The engine is told in ACP's own words, which it already understands from Codex (`$/cancel_request`).
                        let taken: Vec<u64> = self.pending_elicit.iter().filter(|(_, request)| request.id() == target_id).map(|(id, _)| *id).collect();
                        for elicit_id in taken {
                            self.pending_elicit.remove(&elicit_id);
                            to_engine.push(Message::Notice { method: "$/cancel_request".to_string(), params: json!({"requestId": elicit_id}) });
                        }
                        // The frame of a list of ticks that the picks were answering is taken back: there is nothing for the picks to go on with.
                        if self.picking.as_ref().is_some_and(|picking| &picking.last == target_id) {
                            self.picking = None;
                        }
                        return (to_rpc, to_engine, None);
                    }
                    // An ask by a method that this build does not name (a later omp than 19.1.0 may add one): omp holds its turn until it is answered and nothing here can show it, so it is
                    // cancelled at once by the id of its line, and the Thread says so. A line with no id is a notification, which asks for no answer and gets none.
                    RpcEvent::ExtensionUiRequest(ExtensionUiRequest::Unknown) => {
                        if let Some(reply) = cancel_for_unread_dialog(line) {
                            to_rpc.push(reply);
                            to_engine.push(note_update(&self.session_id, "warning", tr!("omp asked for something this build cannot show yet, so it was canceled.")));
                        }
                        return (to_rpc, to_engine, None);
                    }
                    RpcEvent::ExtensionUiRequest(req) if req.is_dialog() => {
                        // Where the person already answered this question as one card of ticks, the frame is the list asked again, and the next pick answers it.
                        if let Some(pick) = self.play_picks(req) {
                            to_rpc.push(pick.to_json_line());
                            return (to_rpc, to_engine, None);
                        }
                        let elicit_id = self.next_elicit_id;
                        if let Some(msg) = extension_ui_to_elicitation(&self.session_id, Value::from(elicit_id), req) {
                            self.next_elicit_id = self.next_elicit_id.wrapping_add(1);
                            if self.pending_elicit.len() >= MAX_PENDING_RPC
                                && let Some(&oldest_id) = self.pending_elicit.keys().min()
                                && let Some(pushed_out) = self.pending_elicit.remove(&oldest_id)
                            {
                                // omp holds its turn until the form is answered, and nothing will answer one that is no longer kept: it is cancelled (fix187 t3).
                                to_rpc.push(ExtensionUiResponse::cancelled(pushed_out.id()).to_json_line());
                            }
                            self.pending_elicit.insert(elicit_id, req.clone());
                            to_engine.push(msg);
                        } else {
                            to_rpc.push(ExtensionUiResponse::cancelled(req.id()).to_json_line());
                            // A form that has no field to ask is no silent cancel: the turn of omp ends with it, and the Thread says why.
                            if matches!(req, ExtensionUiRequest::Form { .. }) {
                                to_engine.push(note_update(&self.session_id, "warning", tr!("omp asked a form with nothing in it that can be answered, so it was canceled and the turn is over.")));
                            }
                        }
                        return (to_rpc, to_engine, None);
                    }
                    RpcEvent::HostToolCall { id, tool_name, args, .. } => {
                        if let Some(pending) = self.prepare_host_tool(id, tool_name, args) {
                            return (to_rpc, to_engine, Some(pending));
                        }
                        to_rpc.push(
                            HostToolResult::error(
                                id,
                                format!("Host tool '{tool_name}' is not registered in this window"),
                            )
                            .to_json_line(),
                        );
                    }
                    RpcEvent::HostToolCancel { target_id, .. } => {
                        self.cancel_host_tool(target_id);
                        return (to_rpc, to_engine, None);
                    }
                    RpcEvent::HostUriRequest { id, action, uri, .. } => {
                        let ok = action == "open" || uri.starts_with("file://") || uri.starts_with("http://") || uri.starts_with("https://");
                        if ok {
                            to_rpc.push(HostUriResult::ok(id, json!({"opened": true, "uri": uri})).to_json_line());
                        } else {
                            to_rpc.push(
                                HostUriResult::error(
                                    id,
                                    format!("Host URI action '{action}' is not supported for '{uri}'"),
                                )
                                .to_json_line(),
                            );
                        }
                    }
                    // The end of a prompt of the bridge's own is no end of a turn: it answers nobody and settles nothing (`jobs.rs`).
                    RpcEvent::PromptResult { id, .. } if self.jobs_result(id.as_deref(), &mut to_rpc) => {
                        return (to_rpc, to_engine, None);
                    }
                    RpcEvent::PromptResult { status, error, session_settled, .. } => {
                        // Whether this ends a prompt that the person is waiting for: only the end of a turn of theirs asks for the commands that run.
                        let theirs = self.pending_prompt_acp_id.is_some() || self.held_end.is_some();
                        self.streaming = false;
                        self.picking = None;
                        self.cancel_all_host_tools();
                        self.send_cmd(RpcCommand::GetSessionStats, &mut to_rpc);
                        // omp says by the result that no background work remains: a helper that ran apart and was never told to end is over before the turn is, so the Done that
                        // this ends is not told as one that waits for it (`close_jobs_apart`; the frame `session_settled` that follows says the same, and closes none again).
                        if *session_settled == Some(true) {
                            to_engine.extend(self.close_jobs_apart());
                            self.jobs_settled(&mut to_engine);
                        }
                        // What omp says of the session goes to the engine ahead of the answer, for the end of the turn is a done-for-now where something could wake the session (`omp_settle`, b4798).
                        if self.held_end.is_some() {
                            self.release_end(*session_settled, &mut to_engine);
                        } else if *session_settled == Some(false) && self.pending_prompt_acp_id.is_some() {
                            to_engine.push(self.settle_notice(false));
                        }
                        if let Some(acp_id) = self.pending_prompt_acp_id.take() {
                            let stop_reason = match status.as_str() {
                                "aborted" => "cancelled",
                                _ => "end_turn",
                            };
                            if status == "error"
                                && let Some(err) = format_prompt_error(error.as_ref())
                            {
                                let status = error
                                    .as_ref()
                                    .and_then(|error| error.get("httpStatus").or_else(|| error.get("statusCode")))
                                    .and_then(Value::as_u64);
                                to_engine.push(Message::Response {
                                    id: acp_id,
                                    result: Err(Failure { code: -32603, message: err, data: prompt_error_data(status) }),
                                });
                            } else {
                                to_engine.push(Message::Response {
                                    id: acp_id,
                                    result: Ok(json!({"stopReason": stop_reason})),
                                });
                            }
                        }
                        // The turn is over and the line is free: where omp says something could still wake the session, the commands that run are asked for.
                        self.jobs_after(theirs && *session_settled == Some(false), &mut to_rpc);
                        return (to_rpc, to_engine, None);
                    }
                    RpcEvent::SessionSettled { status, .. } => {
                        self.streaming = false;
                        self.picking = None;
                        // omp says here that no background work remains: a helper that ran apart and was never told to end is over, and the engine is told so for
                        // each call that began one, so that no row of the roster (its card, the tray, the count that the Done carries) outlives its job.
                        to_engine.extend(self.close_jobs_apart());
                        self.jobs_settled(&mut to_engine);
                        // An answer that waited for omp's word on the session has it now: the session is quiet.
                        self.release_end(None, &mut to_engine);
                        if let Some(acp_id) = self.pending_prompt_acp_id.take() {
                            let stop_reason = if status.as_deref() == Some("aborted") {
                                "cancelled"
                            } else {
                                "end_turn"
                            };
                            to_engine.push(Message::Response {
                                id: acp_id,
                                result: Ok(json!({"stopReason": stop_reason})),
                            });
                        }
                        // What was said to be left that could wake the session is over: the Thread that was told it was done for now is told it is done (`Engine::omp_settle`).
                        if self.unsettled_told {
                            to_engine.push(self.settle_notice(true));
                        }
                        self.jobs_pump(&mut to_rpc);
                        return (to_rpc, to_engine, None);
                    }
                    RpcEvent::ConfigUpdate {
                        model,
                        thinking_level,
                        fast_mode,
                        ..
                    } => {
                        if let Some(m) = model {
                            self.apply_model_value(m);
                        }
                        if let Some(tl) = thinking_level.as_deref().and_then(ThinkingLevel::parse) {
                            self.thinking = tl;
                        }
                        if let Some(fm) = fast_mode {
                            self.fast_mode = Some(*fm);
                        }
                        self.tell_options(&mut to_engine);
                        return (to_rpc, to_engine, None);
                    }
                    RpcEvent::ModelChanged { model } => {
                        if let Some(m) = model {
                            self.apply_model_value(m);
                        } else if self.pending_configs.is_empty() {
                            // omp 18.14.0 says THAT the model changed and not which (fix197, b829). With no change of the engine's waiting, nobody else will
                            // say it: omp is asked, and its answer is what tells the options. Where a change waits, its answer is the one that says the model.
                            let question = self.send_cmd(RpcCommand::GetState, &mut to_rpc);
                            self.state_asked_for_chip = Some(question);
                        }
                        self.tell_options(&mut to_engine);
                        return (to_rpc, to_engine, None);
                    }
                    RpcEvent::ThinkingLevelChanged {
                        thinking_level,
                        configured,
                        resolved,
                    } => {
                        let lvl = thinking_level
                            .as_deref()
                            .or(configured.as_deref())
                            .or(resolved.as_deref())
                            .and_then(ThinkingLevel::parse);
                        if let Some(tl) = lvl {
                            self.thinking = tl;
                        }
                        self.tell_options(&mut to_engine);
                        return (to_rpc, to_engine, None);
                    }
                    RpcEvent::SessionInfoUpdate { session_id, .. } => {
                        if let Some(sid) = session_id.as_deref().filter(|s| !s.is_empty()) {
                            self.session_id = sid.to_string();
                        }
                    }
                    RpcEvent::AvailableCommandsUpdate { commands } => self.jobs_commands_said(commands),
                    // What an extension of the person's says the context is made of (`omp_status`): kept where it is for the session and the model that omp is in and is not a late reply, and told to the
                    // engine as a fact. The line is data and never a note of the Thread, whether it is kept or not.
                    RpcEvent::ExtensionUiRequest(ExtensionUiRequest::SetStatus { status_key, status_text, .. }) if status_key == omp_status::KEY => {
                        if let Some(update) = self.context_status(status_text.as_deref()) {
                            to_engine.push(session_update_notice(&self.session_id, update));
                        }
                        return (to_rpc, to_engine, None);
                    }
                    // The reply to a `/jobs` that the bridge asked for is read for the commands that run and is no card of the Thread (`jobs.rs`).
                    RpcEvent::CommandOutput { command, text } if self.jobs_output(command.as_deref(), text, &mut to_rpc, &mut to_engine) => {
                        return (to_rpc, to_engine, None);
                    }
                    // The person's own `/compact` is told by what the bridge says when it sends the command and by the answer to it (`compact`): the events
                    // that omp 18.13.3 puts around the same compaction would tell it twice.
                    RpcEvent::ManualCompactionStart { .. } | RpcEvent::ManualCompactionEnd { .. } if self.pending_compact_acp_id.is_some() => {
                        return (to_rpc, to_engine, None);
                    }
                    _ => {}
                }
                to_engine.extend(translate_event_to_acp(&self.session_id, &event, self.next_elicit_id));
            }
            RpcStdoutFrame::Subagent(val) => {
                let parent_call = val
                    .get("payload")
                    .and_then(|p| p.get("parentToolCallId"))
                    .and_then(Value::as_str)
                    .or_else(|| self.roster.agents().iter().find_map(|a| a.parent_call.as_deref()))
                    .unwrap_or("subagent_rpc")
                    .to_string();
                let mut changed = self.roster.frame(&val);
                if !changed
                    && val.get("type").and_then(Value::as_str) == Some("subagent_progress")
                    && let Some(payload) = val.get("payload")
                    && let Some(progress) = payload.get("progress")
                    && let Some(agents) = plan::agents_of_progress(progress)
                {
                    changed = self.roster.told_by_task(&parent_call, agents);
                }
                if changed {
                    let mut update = roster_update(&parent_call, self.roster.agents());
                    if let Some(payload) = val.get("payload")
                        && let Some(parent) = payload.get("parentToolCallId").and_then(Value::as_str)
                    {
                        update["parentToolCallId"] = json!(parent);
                    }
                    to_engine.push(session_update_notice(&self.session_id, update));
                }
                // The list keeps the newest helpers and lets the oldest go: the Thread is told that it is not the whole of what ran, where the count first passes one, ten, a hundred (b2673).
                if let Some(count) = self.roster.left_out_news() {
                    let words = tr_f!("The list of subagents keeps the newest {most}; older ones left out so far: {count}.", most = plan::MOST_AGENTS, count = count);
                    to_engine.push(session_update_notice(&self.session_id, json!({"sessionUpdate": "notice", "level": "info", "message": words})));
                }
                if val.get("type").and_then(Value::as_str) == Some("subagent_lifecycle")
                    && let Some(id) = val.get("payload").and_then(|p| p.get("id")).and_then(Value::as_str)
                    && let Some(agent) = self.roster.agents().iter().find(|a| a.id == id)
                    && agent.status.is_over()
                {
                    // A helper that is over has said what it had: what it was saying when it ended is said now.
                    let card = format!("{}:{id}", agent.parent_call.as_deref().unwrap_or(parent_call.as_str()));
                    for update in self.helper_words.end(id, &card) {
                        to_engine.push(session_update_notice(&self.session_id, update));
                    }
                }
                if val.get("type").and_then(Value::as_str) == Some("subagent_event")
                    && let (Some(sub_id), Some(ev)) = (
                        val.get("subagentId")
                            .and_then(Value::as_str)
                            .or_else(|| val.get("payload").and_then(|p| p.get("id")).and_then(Value::as_str)),
                        val.get("event").or_else(|| val.get("payload").and_then(|p| p.get("event"))),
                    )
                {
                    let sub_parent = self
                        .roster
                        .agents()
                        .iter()
                        .find(|a| a.id == sub_id)
                        .and_then(|a| a.parent_call.as_deref())
                        .unwrap_or(parent_call.as_str());
                    let sub_parent = format!("{sub_parent}:{sub_id}");
                    // What the helper itself said stands in its card where it came, before the call that it makes next, so it is told first (`omp_helper`).
                    // A helper that the roster has not been told of has no card to stand in.
                    if self.roster.agents().iter().any(|a| a.id == sub_id) {
                        for update in self.helper_words.event(sub_id, &sub_parent, ev) {
                            to_engine.push(session_update_notice(&self.session_id, update));
                        }
                    }
                    if let Ok(sub_rpc_ev) = serde_json::from_value::<RpcEvent>(ev.clone()) {
                        for mut msg in translate_event_to_acp(&self.session_id, &sub_rpc_ev, self.next_elicit_id) {
                            if let Message::Notice { params, .. } = &mut msg
                                && let Some(upd) = params.get_mut("update").and_then(Value::as_object_mut)
                                && matches!(upd.get("sessionUpdate").and_then(Value::as_str), Some("tool_call" | "tool_call_update"))
                            {
                                if let Some(tc_id) = upd.get("toolCallId").and_then(Value::as_str).map(str::to_string) {
                                    upd.insert("toolCallId".to_string(), json!(format!("{sub_id}:{tc_id}")));
                                }
                                upd.insert("parentToolCallId".to_string(), json!(sub_parent));
                                to_engine.push(msg);
                            }
                        }
                    }
                }
            }
        }
        (to_rpc, to_engine, None)
    }

    /// The notices that close the helpers which run apart from their turn and were never told to end (`Roster::close_apart`): one for each call that began
    /// them, with the rows as they are now, in the form of every other word about the roster. Nothing where none is at work.
    fn close_jobs_apart(&mut self) -> Vec<Message> {
        let mut by_call: Vec<(String, Vec<plan::Subagent>)> = Vec::new();
        for row in self.roster.close_apart() {
            let call = row.parent_call.clone().unwrap_or_else(|| "subagent_rpc".to_string());
            match by_call.iter_mut().find(|(known, _)| *known == call) {
                Some((_, rows)) => rows.push(row),
                None => by_call.push((call, vec![row])),
            }
        }
        by_call
            .into_iter()
            .map(|(call, rows)| session_update_notice(&self.session_id, roster_update(&call, &rows)))
            .collect()
    }

    fn apply_model_value(&mut self, model_val: &Value) {
        if let Some(s) = model_val.as_str().map(str::trim).filter(|s| !s.is_empty()) {
            self.model = s.to_string();
            return;
        }
        if let Some(obj) = model_val.as_object() {
            let provider = obj.get("provider").and_then(Value::as_str).unwrap_or_default();
            if let Some(id) = obj.get("id").or_else(|| obj.get("modelId")).and_then(Value::as_str) {
                let full_id = if provider.is_empty() || id.contains('/') {
                    id.to_string()
                } else {
                    format!("{provider}/{id}")
                };
                self.model = full_id;
                if let Some(existing) = self.models.iter_mut().find(|m| {
                    let mid = m.get("id").or_else(|| m.get("modelId")).and_then(Value::as_str).unwrap_or_default();
                    let mprov = m.get("provider").and_then(Value::as_str).unwrap_or_default();
                    mid == id && (mprov == provider || mprov.is_empty() || provider.is_empty())
                }) {
                    *existing = model_val.clone();
                } else {
                    self.models.push(model_val.clone());
                }
            }
            if let Some(cw) = obj.get("contextWindow").and_then(Value::as_u64).filter(|&w| w > 0) {
                self.context_window = cw;
            }
        }
    }

    /// omp has said where it files its sessions (the folder of `sessionFile` in `get_state`): the session that a fork names is copied into that folder
    /// and omp is sent into the copy by its file, which is the one way that omp opens a session by a request (`omp_copy`). The request of the engine is
    /// answered when omp is in the copy (the `get_state` that follows the switch), or with the plain words of what could not be done.
    fn fork_from_state(&mut self, fork: ForkByCopy, resp: &RpcResponseFrame, to_rpc: &mut Vec<String>, to_engine: &mut Vec<Message>) {
        let ForkByCopy { acp_id, source } = fork;
        let made = match (&resp.data, resp.success) {
            (Some(data), true) => {
                self.apply_state(data);
                super::omp_copy::fork_by_copy(&source, Some(data), std::time::SystemTime::now())
            }
            _ => Err(format!("omp could not copy the session {source}: it did not say where it keeps its sessions")),
        };
        match made {
            Ok(made) => {
                self.switching_from = Some(std::mem::replace(&mut self.session_id, made.id.clone()));
                self.fork_copy_file = Some((made.path.clone(), source));
                self.send_cmd(RpcCommand::SwitchSession { session_path: made.path.to_string_lossy().into_owned() }, to_rpc);
                self.pending_session_open = Some((acp_id, "session/fork".to_string()));
                self.send_cmd(RpcCommand::GetState, to_rpc);
            }
            Err(message) => to_engine.push(Message::Response { id: acp_id, result: Err(Failure { code: -32603, message, data: None }) }),
        }
    }

    fn apply_state(&mut self, data: &Value) {
        if let Some(sid) = data.get("sessionId").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            self.session_id = sid.to_string();
        }
        if let Some(model_obj) = data.get("model") {
            self.apply_model_value(model_obj);
        }
        if let Some(tl) = data.get("thinkingLevel").and_then(Value::as_str).and_then(ThinkingLevel::parse) {
            self.thinking = tl;
        }
        if let Some(fm) = data
            .get("fastMode")
            .or_else(|| data.get("fastModeEnabled"))
            .and_then(Value::as_bool)
        {
            self.fast_mode = Some(fm);
        }
        if let Some(cw) = data
            .get("contextUsage")
            .and_then(|c| c.get("contextWindow"))
            .and_then(Value::as_u64)
            .filter(|&w| w > 0)
        {
            self.context_window = cw;
        }
        if let Some(streaming) = data.get("isStreaming").and_then(Value::as_bool) {
            self.streaming = streaming;
        }
    }

    fn handle_rpc_response(&mut self, resp: RpcResponseFrame, to_rpc: &mut Vec<String>, to_engine: &mut Vec<Message>) {
        if let Some(id) = &resp.id {
            self.req_commands.remove(id);
        }
        // The answer to a prompt of the bridge's own (`/jobs`, `/jobs kill`) is no answer to the person's prompt.
        if resp.command == "prompt" && self.jobs_owns(resp.id.as_deref()) {
            self.jobs_answered(&resp, to_rpc, to_engine);
            return;
        }
        match resp.command.as_str() {
            "get_available_models" => {
                self.models_answered = true;
                if let Some(models) = resp.data.as_ref().and_then(|d| d.get("models")).and_then(Value::as_array) {
                    self.models = models.clone();
                    // What the catalog says of each model is not in the option list (`config_options` names a model by its value and its name):
                    // it goes in a word of its own.
                    let facts = super::omp_facts::facts_of(models);
                    if !facts.is_empty() {
                        to_engine.push(session_update_notice(&self.session_id, json!({"sessionUpdate": "omp_model_facts", "models": facts})));
                    }
                }
                // After the session is open the options say the list, and `modelsListed` says that this is all of it, also when omp had none to give: a model
                // that was asked for at the start was waiting for this word (fix209).
                if self.pending_session_open.is_none() {
                    to_engine.push(session_update_notice(
                        &self.session_id,
                        json!({"sessionUpdate": "config_option_update", "configOptions": self.config_options(), "modelsListed": true}),
                    ));
                }
            }
            // The providers that the window of the accounts asked for (`omp/logout_accounts`): omp is asked for the accounts of each that it has a key for, and the window is told the list once
            // the last answer is in. The question of the window of the sign-in has another id, and is answered below as it always was.
            "get_login_providers" if self.logout_read.as_ref().is_some_and(|read| read.is_providers(resp.id.as_deref())) => {
                let asked = match self.logout_read.as_mut() {
                    Some(read) => read.providers_heard(resp.success, resp.data.as_ref(), resp.error.as_deref()),
                    None => Vec::new(),
                };
                for (provider, name) in asked {
                    let id = self.send_cmd(RpcCommand::GetLogoutAccounts { provider_id: provider.clone() }, to_rpc);
                    if let Some(read) = self.logout_read.as_mut() {
                        read.asked_of(id, provider, name);
                    }
                }
                self.logout_read_over(to_engine);
            }
            "get_logout_accounts" if self.logout_read.as_ref().is_some_and(|read| read.is_accounts(resp.id.as_deref())) => {
                if let (Some(read), Some(id)) = (self.logout_read.as_mut(), resp.id.as_deref()) {
                    read.accounts_heard(id, resp.success, resp.data.as_ref(), resp.error.as_deref());
                }
                self.logout_read_over(to_engine);
            }
            // omp's answer to the window of the providers: told whole, as one update; a refusal (an omp that has no such command) is told with its own reason.
            "get_login_providers" => {
                let providers = resp.data.as_ref().filter(|_| resp.success).and_then(|data| data.get("providers")).cloned().unwrap_or_else(|| json!([]));
                let mut update = json!({"sessionUpdate": "omp_login_providers", "providers": providers});
                if !resp.success {
                    update["error"] = json!(resp.error.as_deref().unwrap_or("omp refused the question"));
                }
                to_engine.push(session_update_notice(&self.session_id, update));
            }
            // A sign-in that omp has done changes which providers have models to offer: the list that the window was told at the start is read again
            // (`omp_model_facts` replaces the facts, `config_option_update` the options). When it was the window's own, the end is told too, with omp's reason
            // where it failed, and the next one may be sent.
            "login" => {
                // A late reply cannot resolve a newer provider's browser flow.
                if let Some(waiting) = &self.login
                    && resp.id.as_deref() != Some(waiting.request.as_str())
                {
                    return;
                }
                if resp.success {
                    self.send_cmd(RpcCommand::GetAvailableModels, to_rpc);
                }
                if let Some(done) = self.login.take() {
                    let error = if resp.success { None } else { Some(resp.error.as_deref().unwrap_or("omp gave no reason")) };
                    to_engine.push(session_update_notice(&self.session_id, login_done_update(&done.provider, &done.name, error)));
                }
            }
            // A sign-out that omp has done takes models away: the list that the window was told is read again. When it was the window's own, how it went is told too: what omp says the
            // provider is still signed in through (`remainingSource`), the reason where omp forgot the account and the provider could not confirm revoking the login (`signOutError`, omp 19.4.1,
            // read beside `remainingSource`: the login may still stand there), or its reason where it failed.
            "logout" => {
                if resp.success {
                    self.send_cmd(RpcCommand::GetAvailableModels, to_rpc);
                }
                if let Some(done) = resp.id.as_ref().and_then(|id| self.signing_out.remove(id)) {
                    let data = resp.data.as_ref().filter(|_| resp.success);
                    let remaining = data.and_then(|data| data.get("remainingSource")).and_then(Value::as_str);
                    let unconfirmed = data.and_then(|data| data.get("signOutError")).and_then(Value::as_str).filter(|why| !why.trim().is_empty());
                    let error = if resp.success { None } else { Some(resp.error.as_deref().unwrap_or("omp gave no reason")) };
                    to_engine.push(session_update_notice(&self.session_id, logout_done_update(&done, remaining, unconfirmed, error)));
                }
            }
            "get_available_thinking_levels" => {
                if let Some(levels) = resp.data.as_ref().and_then(|d| d.get("levels")).and_then(Value::as_array) {
                    let parsed: Vec<ThinkingLevel> = levels.iter().filter_map(Value::as_str).filter_map(ThinkingLevel::parse).collect();
                    if !parsed.is_empty() {
                        self.thinking_levels = parsed;
                        if self.pending_session_open.is_none() {
                            to_engine.push(session_update_notice(
                                &self.session_id,
                                json!({"sessionUpdate": "config_option_update", "configOptions": self.config_options()}),
                            ));
                        }
                    }
                }
            }
            "get_available_commands" | "get_commands" => {
                if let Some(commands) = resp.data.as_ref().and_then(|d| d.get("commands")).and_then(Value::as_array) {
                    self.jobs_commands_said(commands);
                    to_engine.extend(translate_event_to_acp(
                        &self.session_id,
                        &RpcEvent::AvailableCommandsUpdate { commands: commands.clone() },
                        self.next_elicit_id,
                    ));
                }
            }
            "get_session_lease" => self.lease_answered(&resp, to_rpc, to_engine),
            // The move of the place that a session open asked for (`navigate_tree`). A move that did not happen ends the open with omp's reason, and what omp is then asked to read
            // is not told (`drop_replay`): the Thread stays as it was. One that did brings the words of the turn that was gone back to, told after the open (`leaf_text`).
            "navigate_tree" if self.pending_session_open.is_some() => {
                let cancelled = resp.data.as_ref().and_then(|data| data.get("cancelled")).and_then(Value::as_bool) == Some(true);
                if !resp.success || cancelled {
                    self.drop_replay = true;
                    self.leaf_text = None;
                    if let Some((acp_id, _)) = self.pending_session_open.take() {
                        let message = navigate_failed_words(resp.error, cancelled);
                        to_engine.push(Message::Response { id: acp_id, result: Err(Failure { code: -32603, message, data: None }) });
                    }
                } else {
                    let words = resp.data.as_ref().and_then(|data| data.get("editorText")).and_then(Value::as_str);
                    self.leaf_text = words.filter(|words| !words.trim().is_empty()).map(str::to_string);
                }
            }
            "switch_session" | "new_session" => {
                let cancelled = resp
                    .data
                    .as_ref()
                    .and_then(|d| d.get("cancelled"))
                    .and_then(Value::as_bool)
                    == Some(true);
                // omp stays in the session it was in when it will not switch: so does the bridge, and what it was asked to read of the other
                // one is not told (`drop_replay`).
                let before = self.switching_from.take();
                // The switch into the copy of a fork (`fork_from_state`): when omp would not make it the copy is of no use, and goes. No replay was
                // asked for with it, so none is to be dropped.
                let copy = self.fork_copy_file.take();
                if (!resp.success || cancelled)
                    && let Some(before) = before
                {
                    self.session_id = before;
                    self.drop_replay = copy.is_none();
                }
                let said_by_omp = resp.error.clone();
                if (!resp.success || cancelled)
                    && let Some((acp_id, _)) = self.pending_session_open.take()
                {
                    let message = match &copy {
                        Some((_, source)) => format!("omp could not go to the copy of the session {source}: {}", switch_failed_words(said_by_omp, cancelled, &resp.command)),
                        None => switch_failed_words(resp.error, cancelled, &resp.command),
                    };
                    to_engine.push(Message::Response { id: acp_id, result: Err(Failure { code: -32603, message, data: None }) });
                }
                if (!resp.success || cancelled)
                    && let Some((file, _)) = copy
                {
                    let _ = std::fs::remove_file(file);
                }
            }
            // omp's answer to the question of protocol 2: from it on a frame over 1 MiB comes in pieces (`Pieces`), up to 64 MiB, and the words of a limit say so.
            "negotiate_protocol" => {
                self.protocol_two = resp.success && resp.data.as_ref().and_then(|data| data.get("protocolVersion")).and_then(Value::as_u64) == Some(2);
            }
            "get_messages" => {
                let stale = std::mem::take(&mut self.drop_replay);
                // The answer that omp could not give is told to the engine, and was dropped without a word before (A1): a session whose messages are
                // over what omp sends in one answer comes back as nothing, and the Thread above it was empty and said nothing of why. Where an open waits for the
                // messages and the cause is that limit, they are asked for by pages (`get_messages_page`) first, and the open waits for them (`state_held`).
                if !resp.success && !stale {
                    let over_the_limit = resp.error.as_deref().is_some_and(|error| error.contains(TRANSPORT_LIMIT));
                    if over_the_limit && self.pending_session_open.is_some() {
                        let waiting = self.send_cmd(RpcCommand::GetMessagesPage { cursor: None, limit: Some(REPLAY_PAGE) }, to_rpc);
                        self.paging = Some(Paging { waiting, asked_with: None, pages: 1, because: resp.error.clone().unwrap_or_default() });
                    } else {
                        to_engine.push(self.replay_failed_note(resp.error.as_deref()));
                    }
                }
                if resp.success
                    && !stale
                    && let Some(messages) = resp.data.as_ref().and_then(|d| d.get("messages")).and_then(Value::as_array)
                {
                    for msg in messages {
                        let inner = msg.get("message").unwrap_or(msg);
                        for update in message_updates(inner) {
                            to_engine.push(session_update_notice(&self.session_id, update));
                        }
                    }
                }
            }
            // A page of the replay that omp could not send whole (`paging`): its messages are told as the session's own, the next page is asked for until omp says that there is none,
            // and then the open that waited for them is answered. A page that omp will not send, or that is no page, ends the replay with the words of why (`end_paging`).
            "get_messages_page" => {
                let Some(mut paging) = self.paging.take_if(|paging| resp.id.as_deref() == Some(paging.waiting.as_str())) else {
                    return;
                };
                let page = resp.data.as_ref().filter(|_| resp.success);
                let Some(messages) = page.and_then(|data| data.get("messages")).and_then(Value::as_array) else {
                    // omp's own reason where it names one of its own (the session was busy, or changed under the cursor); any other failure, and an omp that has no such command, says
                    // no more than the reason that the whole could not be sent.
                    let own = if matches!(resp.code.as_deref(), Some("session_busy" | "stale_cursor")) { resp.error.as_deref() } else { None };
                    to_engine.push(self.replay_failed_note(own.or(Some(paging.because.as_str()))));
                    self.end_paging(to_rpc, to_engine);
                    return;
                };
                for msg in messages {
                    let inner = msg.get("message").unwrap_or(msg);
                    for update in message_updates(inner) {
                        to_engine.push(session_update_notice(&self.session_id, update));
                    }
                }
                let next = page.and_then(|data| data.get("nextCursor")).and_then(Value::as_str).filter(|cursor| !cursor.is_empty());
                match next {
                    None => {}
                    Some(cursor) if paging.pages < REPLAY_PAGES_MOST && paging.asked_with.as_deref() != Some(cursor) => {
                        paging.waiting = self.send_cmd(RpcCommand::GetMessagesPage { cursor: Some(cursor.to_string()), limit: Some(REPLAY_PAGE) }, to_rpc);
                        paging.asked_with = Some(cursor.to_string());
                        paging.pages += 1;
                        self.paging = Some(paging);
                        return;
                    }
                    // The same cursor again, or more pages than a Thread can show: the rows that were read stand, and the Thread says that it is not all.
                    Some(_) => to_engine.push(self.replay_failed_note(Some(paging.because.as_str()))),
                }
                self.end_paging(to_rpc, to_engine);
            }
            "get_subagent_messages" => {
                // The file of a helper, asked for by the chip of its card: its words and calls stand in the card, or the row that was reading says why not.
                if let Some(reading) = resp.id.as_ref().and_then(|id| self.helper_reads.remove(id)) {
                    let data = resp.data.as_ref().filter(|_| resp.success);
                    let entries: Vec<Value> = match data {
                        Some(data) => match data.get("entries").and_then(Value::as_array).filter(|entries| !entries.is_empty()) {
                            Some(entries) => entries.clone(),
                            None => data
                                .get("messages")
                                .and_then(Value::as_array)
                                .map(|messages| messages.iter().map(|message| json!({"type": "message", "message": message})).collect())
                                .unwrap_or_default(),
                        },
                        None => Vec::new(),
                    };
                    let limit = self.limit_words();
                    let updates = if data.is_some() {
                        self.helper_words.read(&reading, &entries)
                    } else {
                        self.helper_words.read_failed(&reading, &helper_read_failed_words(resp.error.as_deref(), limit))
                    };
                    for update in updates {
                        to_engine.push(session_update_notice(&self.session_id, update));
                    }
                }
            }
            "get_state" => {
                // The answer to the question that a `model_changed` with no model put to omp (fix197, b829), found by its id before the arms below, which take
                // the first `get_state` that comes: it is learned, and the options are what is told of it (the title, the plan, the usage and the queue have
                // events of their own). Where a change of the engine's waits, its answer tells them, and where a session is being opened, so does the open's.
                if resp.id.is_some() && resp.id == self.state_asked_for_chip {
                    self.state_asked_for_chip = None;
                    if let Some(data) = resp.data.as_ref().filter(|_| resp.success) {
                        self.apply_state(data);
                        if self.pending_session_open.is_none() {
                            self.tell_options(to_engine);
                        }
                    }
                    return;
                }
                // The open that this state ends waits for the rows of the replay, which come by pages (`paging`): the state is kept, and read when the last page is told (`end_paging`),
                // or the Thread would be told that the session is open while its messages were still to come.
                if self.paging.is_some() && self.pending_session_open.is_some() && self.pending_fork_copy.is_none() {
                    self.state_held = Some(resp);
                    return;
                }
                if let Some(fork) = self.pending_fork_copy.take() {
                    return self.fork_from_state(fork, &resp, to_rpc, to_engine);
                }
                if !resp.success {
                    if let Some((acp_id, _)) = self.pending_session_open.take() {
                        to_engine.push(Message::Response {
                            id: acp_id,
                            result: Err(Failure {
                                code: -32603,
                                message: resp.error.unwrap_or_else(|| "get_state failed".to_string()),
                                data: None,
                            }),
                        });
                    }
                    return;
                }
                if let Some(data) = &resp.data {
                    self.apply_state(data);
                    if let Some(name) = data.get("sessionName").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                        to_engine.push(session_update_notice(
                            &self.session_id,
                            json!({"sessionUpdate": "session_info_update", "title": name}),
                        ));
                    }
                    if let Some(phases) = plan::phases_of_state(data).filter(|p| !p.is_empty()) {
                        to_engine.push(session_update_notice(
                            &self.session_id,
                            json!({"sessionUpdate": "todo_state", "phases": phases}),
                        ));
                    }
                    if let Some(goal) = data
                        .get("goal")
                        .and_then(parse_goal)
                        .or_else(|| data.get("goalMode").and_then(parse_goal))
                    {
                        to_engine.push(session_update_notice(
                            &self.session_id,
                            json!({"sessionUpdate": "goal_updated", "goal": goal}),
                        ));
                    }
                    if data.get("contextUsage").is_some()
                        && let Some(update) = stats_to_usage_update(data, self.context_window)
                    {
                        to_engine.push(session_update_notice(&self.session_id, update));
                    }
                    if let Some(qm) = data.get("queuedMessages") {
                        let steering: Vec<String> = qm
                            .get("steering")
                            .and_then(Value::as_array)
                            .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect())
                            .unwrap_or_default();
                        let follow_up: Vec<String> = qm
                            .get("followUp")
                            .and_then(Value::as_array)
                            .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect())
                            .unwrap_or_default();
                        if !steering.is_empty() || !follow_up.is_empty() {
                            to_engine.push(session_update_notice(
                                &self.session_id,
                                json!({
                                    "sessionUpdate": "queue_update",
                                    "steering": steering,
                                    "followUp": follow_up,
                                }),
                            ));
                        }
                    }
                }
                if let Some((acp_id, _)) = self.pending_session_open.take() {
                    let mut opened = json!({
                        "sessionId": self.session_id,
                        "configOptions": self.config_options(),
                    });
                    // omp has not listed its models yet: the engine is told, for it cannot know it from the options (`engine/model_wait.rs`).
                    if !self.models_answered {
                        opened["modelsPending"] = json!(true);
                    }
                    to_engine.push(Message::Response { id: acp_id, result: Ok(opened) });
                    // The words of the turn that the place was moved back to, for the field: after the open, which begins the Thread again and would take them away.
                    if let Some(words) = self.leaf_text.take() {
                        to_engine.push(session_update_notice(&self.session_id, json!({"sessionUpdate": "set_editor_text", "text": words})));
                    }
                }
            }
            "set_thinking_level"
            | "cycle_thinking_level"
            | "set_model"
            | "cycle_model"
            | "set_steering_mode"
            | "set_follow_up_mode"
            | "set_auto_compaction"
            | "set_auto_compact"
            | "set_auto_retry"
            | "set_fast_mode" => {
                // The change that this answer is for: by the id of its command, or, where the answer names none of ours, the oldest change of the same command that waits.
                let waited = {
                    let at = resp.id.as_deref().and_then(|id| self.pending_configs.iter().position(|waiting| waiting.rpc_id == id));
                    let at = at.or_else(|| self.pending_configs.iter().position(|waiting| waiting.command == resp.command));
                    at.map(|at| self.pending_configs.remove(at))
                };
                let (req_thinking, req_model, req_fast) = waited.as_ref().map_or((None, None, None), |waited| (waited.thinking, waited.model.clone(), waited.fast));
                if resp.success {
                    if let Some(tl) = req_thinking {
                        self.thinking = tl;
                    }
                    if let Some(m) = req_model {
                        self.model = m;
                    }
                    // omp says what the switch is now (`{enabled, active}`: `active` is whether the model uses it, which is not what the switch says);
                    // what was asked is what it is only where omp said nothing.
                    if resp.command == "set_fast_mode" {
                        let told = resp.data.as_ref().and_then(|data| data.get("enabled")).and_then(Value::as_bool);
                        if let Some(enabled) = told.or(req_fast) {
                            self.fast_mode = Some(enabled);
                        }
                    }
                    if let Some(data) = &resp.data {
                        self.apply_state(data);
                        if let Some(tl) = data.get("level").and_then(Value::as_str).and_then(ThinkingLevel::parse) {
                            self.thinking = tl;
                        }
                        if let Some(id) = data.get("id").or_else(|| data.get("modelId")).and_then(Value::as_str) {
                            let provider = data.get("provider").and_then(Value::as_str).unwrap_or_default();
                            self.model = if provider.is_empty() || id.contains('/') { id.to_string() } else { format!("{provider}/{id}") };
                        }
                    }
                }
                let opts = self.config_options();
                if let Some(acp_id) = waited.and_then(|waited| waited.acp_id) {
                    if resp.success {
                        to_engine.push(Message::Response { id: acp_id, result: Ok(json!({"configOptions": opts})) });
                    } else {
                        to_engine.push(Message::Response {
                            id: acp_id,
                            result: Err(Failure { code: -32603, message: resp.error.unwrap_or_else(|| "config error".to_string()), data: None }),
                        });
                    }
                } else if resp.success {
                    to_engine.push(session_update_notice(&self.session_id, json!({"sessionUpdate": "config_option_update", "configOptions": opts})));
                }
            }
            "bash" => {
                // The answer of the command that holds the turn. One that comes late for an earlier command, which the turn went on without, is no answer of the command that holds it now:
                // it ends nothing and tells nothing.
                if !self.pending_bash_call.as_ref().is_some_and(|pending| resp.id.as_deref().is_none_or(|id| id == pending.rpc_id)) {
                    return;
                }
                if let Some(PendingBash { acp_id, call_id, .. }) = self.pending_bash_call.take() {
                    let output = resp.data.as_ref().and_then(|d| d.get("output")).and_then(Value::as_str).unwrap_or_default();
                    let exit_code = resp.data.as_ref().and_then(|d| d.get("exitCode")).and_then(Value::as_i64).unwrap_or(0);
                    // A command that omp ended because it was told to (`abort_bash`, the Stop of the Thread) is answered with `cancelled` and no exit code: it is no command that went well,
                    // and the turn that it held is the one that was stopped, as the turn of a run that omp aborts is (`aborted`).
                    let stopped = resp.success && resp.data.as_ref().and_then(|d| d.get("cancelled")).and_then(Value::as_bool) == Some(true);
                    let failed = !resp.success || exit_code != 0 || stopped;
                    to_engine.push(session_update_notice(
                        &self.session_id,
                        json!({
                            "sessionUpdate": "tool_call_update",
                            "toolCallId": call_id,
                            "status": if failed { "failed" } else { "completed" },
                            "content": [{"type": "content", "content": {"type": "text", "text": output}}],
                            "rawOutput": resp.data.clone().unwrap_or(Value::Null),
                        }),
                    ));
                    if !output.is_empty() {
                        to_engine.push(session_update_notice(
                            &self.session_id,
                            json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": output}}),
                        ));
                    }
                    if resp.success {
                        let reason = if stopped { "cancelled" } else { "end_turn" };
                        to_engine.push(Message::Response { id: acp_id, result: Ok(json!({"stopReason": reason})) });
                    } else {
                        to_engine.push(Message::Response {
                            id: acp_id,
                            result: Err(Failure {
                                code: -32603,
                                message: resp.error.unwrap_or_else(|| "bash failed".to_string()),
                                data: None,
                            }),
                        });
                    }
                }
            }
            "compact" => {
                self.send_cmd(RpcCommand::GetSessionStats, to_rpc);
                if let Some(acp_id) = self.pending_compact_acp_id.take() {
                    if !resp.success {
                        to_engine.push(Message::Response {
                            id: acp_id,
                            result: Err(Failure {
                                code: -32603,
                                message: resp.error.unwrap_or_else(|| "compact failed".to_string()),
                                data: None,
                            }),
                        });
                        return;
                    }
                    let summary = resp
                        .data
                        .as_ref()
                        .and_then(|d| d.get("summary"))
                        .and_then(Value::as_str)
                        .unwrap_or("Context compacted.");
                    let text = if let Some(data) = &resp.data
                        && let (Some(b), Some(a)) = (
                            data.get("tokensBefore").and_then(Value::as_u64),
                            data.get("tokensAfter").or_else(|| data.get("tokens")).and_then(Value::as_u64),
                        )
                    {
                        format!("compacted: {} -> {} — {summary}", compact_tokens(b), compact_tokens(a))
                    } else {
                        summary.to_string()
                    };
                    to_engine.push(session_update_notice(
                        &self.session_id,
                        json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}),
                    ));
                    to_engine.push(Message::Response { id: acp_id, result: Ok(json!({"stopReason": "end_turn"})) });
                }
            }
            "get_session_stats" => {
                if let Some(data) = &resp.data {
                    if let Some(update) = stats_to_usage_update(data, self.context_window) {
                        to_engine.push(session_update_notice(&self.session_id, update));
                    }
                    if let Some(update) = stats_facts_update(data) {
                        to_engine.push(session_update_notice(&self.session_id, update));
                    }
                }
            }
            "get_branch_messages" | "get_fork_messages" => {
                if self.pending_branch_turn.is_none() && std::mem::take(&mut self.tree_way_pending) {
                    // The way for the tree window. A failure says nothing: the whole tree is still on its way, and the window waits for it.
                    if resp.success {
                        self.tree_way = resp.data.as_ref().and_then(|d| d.get("messages")).map(super::omp_tree::way_of).unwrap_or_default();
                        to_engine.push(self.tree_update(self.tree_way.clone(), false, None));
                    }
                } else if let Some(turn_idx) = self.pending_branch_turn.take() {
                    if resp.success
                        && let Some(entry_id) = resp
                            .data
                            .as_ref()
                            .and_then(|d| d.get("messages"))
                            .and_then(Value::as_array)
                            .and_then(|msgs| msgs.get(turn_idx))
                            .and_then(|m| m.get("entryId"))
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty())
                    {
                        self.send_cmd(RpcCommand::Branch { entry_id: entry_id.to_string() }, to_rpc);
                    }
                    for cmd in std::mem::take(&mut self.deferred_after_branch) {
                        self.send_cmd(cmd, to_rpc);
                    }
                }
            }
            "fork" | "branch" => {
                let acp_id = if resp.command == "branch" {
                    self.pending_fork_acp_id.take()
                } else {
                    self.pending_fork_acp_id.take().or_else(|| self.pending_prompt_acp_id.take())
                };
                let cancelled = resp
                    .data
                    .as_ref()
                    .and_then(|d| d.get("cancelled"))
                    .and_then(Value::as_bool)
                    == Some(true);
                if resp.success
                    && !cancelled
                    && let Some(new_sid) = resp
                        .data
                        .as_ref()
                        .and_then(|d| d.get("sessionId").or_else(|| d.get("sessionFile")))
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                {
                    self.session_id = new_sid.to_string();
                }
                if let Some(acp_id) = acp_id {
                    if resp.success && !cancelled {
                        to_engine.push(Message::Response {
                            id: acp_id,
                            result: Ok(json!({
                                "sessionId": self.session_id,
                                "stopReason": "end_turn",
                                "configOptions": self.config_options(),
                            })),
                        });
                    } else {
                        let msg = if cancelled {
                            "fork cancelled".to_string()
                        } else {
                            resp.error.unwrap_or_else(|| "fork failed".to_string())
                        };
                        to_engine.push(Message::Response {
                            id: acp_id,
                            result: Err(Failure { code: -32603, message: msg, data: None }),
                        });
                    }
                }
            }
            "set_session_name" => {
                if let Some(acp_id) = self.pending_prompt_acp_id.take() {
                    if resp.success {
                        to_engine.push(Message::Response { id: acp_id, result: Ok(json!({"stopReason": "end_turn"})) });
                    } else {
                        to_engine.push(Message::Response {
                            id: acp_id,
                            result: Err(Failure {
                                code: -32603,
                                message: resp.error.unwrap_or_else(|| "set_session_name failed".to_string()),
                                data: None,
                            }),
                        });
                    }
                }
            }
            "prompt" => {
                if !resp.success {
                    if let Some(acp_id) = self.pending_prompt_acp_id.take() {
                        to_engine.push(Message::Response {
                            id: acp_id,
                            result: Err(Failure { code: -32603, message: resp.error.unwrap_or_else(|| "prompt failed".to_string()), data: None }),
                        });
                    }
                } else if resp
                    .data
                    .as_ref()
                    .and_then(|d| d.get("agentInvoked"))
                    .and_then(Value::as_bool)
                    == Some(false)
                {
                    if let Some(output) = resp
                        .data
                        .as_ref()
                        .and_then(|d| d.get("output").or_else(|| d.get("message")))
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                    {
                        to_engine.push(session_update_notice(
                            &self.session_id,
                            json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": output}}),
                        ));
                    }
                    if let Some(acp_id) = self.pending_prompt_acp_id.take() {
                        to_engine.push(Message::Response {
                            id: acp_id,
                            result: Ok(json!({"stopReason": "end_turn"})),
                        });
                    }
                }
            }
            "promote_queued_message" => {
                let msg = resp.id.as_ref().and_then(|id| self.pending_promote.remove(id));
                let promoted = resp
                    .data
                    .as_ref()
                    .and_then(|d| d.get("promoted"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                    if (!resp.success || !promoted)
                        && let Some(msg) = msg.filter(|s| !s.is_empty())
                    {
                        self.send_cmd(RpcCommand::Steer { message: msg, images: Vec::new() }, to_rpc);
                    }
                }
            "goal" => {
                if resp.success {
                    let parsed = resp.data.as_ref().and_then(parse_goal);
                    to_engine.push(session_update_notice(
                        &self.session_id,
                        json!({"sessionUpdate": "goal_updated", "goal": parsed}),
                    ));
                    if let Some(acp_id) = self.pending_goal_acp_id.take() {
                        let summary = match &parsed {
                            Some(g) => format!("Goal ({}): {}", g.status, g.objective),
                            None => "Goal cleared.".to_string(),
                        };
                        to_engine.push(session_update_notice(
                            &self.session_id,
                            json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": summary}}),
                        ));
                        to_engine.push(Message::Response { id: acp_id, result: Ok(json!({"stopReason": "end_turn"})) });
                    }
                } else if let Some(acp_id) = self.pending_goal_acp_id.take() {
                    to_engine.push(Message::Response {
                        id: acp_id,
                        result: Err(Failure {
                            code: -32603,
                            message: resp.error.unwrap_or_else(|| "goal command failed".to_string()),
                            data: None,
                        }),
                    });
                }
            }
            // A side question is over: its record is the last word of it (the frame `btw_record` said the same when it ended, and the window takes the one it has for a record
            // told again). A question that omp did not take is told with the reason, and the topic that it went on from where it did. A refusal of the stop (`btw_cancel`) says
            // nothing: the answer was stopped, or was over already.
            "btw" => {
                let asked = resp.id.as_ref().and_then(|id| self.pending_btw.remove(id)).flatten();
                if resp.success {
                    if let Some(record) = resp.data.as_ref().and_then(|data| data.get("record")).filter(|record| record["id"].is_string()) {
                        to_engine.push(session_update_notice(&self.session_id, json!({"sessionUpdate": "btw_record", "record": record})));
                    } else {
                        to_engine.push(session_update_notice(&self.session_id, json!({"sessionUpdate":"omp_btw_refused", "recordId":asked})));
                    }
                } else {
                    let why = resp.error.as_deref().unwrap_or("omp did not take the question");
                    to_engine.push(session_update_notice(&self.session_id, json!({"sessionUpdate": "omp_btw_refused", "recordId": asked, "error": why})));
                }
            }
            // The topics that omp keeps for the session, told whole as one update; an omp that has no such command is told with its reason.
            "get_btw_history" => {
                let records = resp.data.as_ref().filter(|_| resp.success).and_then(|data| data.get("records")).cloned().unwrap_or_else(|| json!([]));
                let mut update = json!({"sessionUpdate": "omp_btw_history", "records": records});
                if !resp.success {
                    update["error"] = json!(resp.error.as_deref().unwrap_or("omp did not list its side questions"));
                }
                to_engine.push(session_update_notice(&self.session_id, update));
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmpModelPreset {
    pub name: String,
    pub roles: std::collections::BTreeMap<String, String>,
}

pub const CANONICAL_OMP_ROLES: &[&str] = &["default", "smol", "slow", "plan", "commit"];

impl OmpModelPreset {
    pub fn default_model(&self) -> Option<&str> {
        self.roles.get("default").map(String::as_str)
    }

    pub fn summary(&self) -> String {
        format_roles_map(&self.roles)
    }

    pub fn note_summary(&self) -> String {
        let s = self.summary();
        if s.is_empty() {
            format!("Preset {}", self.name)
        } else {
            format!("Preset {}: {s}", self.name)
        }
    }
}

pub fn format_roles_map(roles: &std::collections::BTreeMap<String, String>) -> String {
    let mut parts = Vec::new();
    for &key in CANONICAL_OMP_ROLES {
        if let Some(val) = roles.get(key) {
            parts.push(format!("{key}={val}"));
        }
    }
    for (key, val) in roles {
        if !CANONICAL_OMP_ROLES.contains(&key.as_str()) {
            parts.push(format!("{key}={val}"));
        }
    }
    parts.join(", ")
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OmpModelConfig {
    pub roles: std::collections::BTreeMap<String, String>,
    pub presets: Vec<OmpModelPreset>,
}

#[cfg(any(test, test_support))]
thread_local! {
    static TEST_OMP_AGENT_DIR: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

#[cfg(any(test, test_support))]
pub fn with_test_omp_agent_dir<T>(dir: &std::path::Path, f: impl FnOnce() -> T) -> T {
    struct Reset(Option<std::path::PathBuf>);
    impl Drop for Reset {
        fn drop(&mut self) {
            TEST_OMP_AGENT_DIR.with(|cell| *cell.borrow_mut() = self.0.take());
        }
    }
    let prev = TEST_OMP_AGENT_DIR.with(|cell| cell.borrow_mut().replace(dir.to_path_buf()));
    let _reset = Reset(prev);
    f()
}

pub fn omp_agent_dir() -> Option<std::path::PathBuf> {
    #[cfg(any(test, test_support))]
    {
        TEST_OMP_AGENT_DIR.with(|cell| cell.borrow().clone())
    }
    #[cfg(not(any(test, test_support)))]
    {
        let dir = crate::vendors::omp::omp_folder();
        (!dir.as_os_str().is_empty()).then_some(dir)
    }
}

fn strip_yaml_comment(line: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if in_double => {
                i += 2;
                continue;
            }
            b'\'' if !in_double => in_single = !in_single,
            b'"' if !in_single => in_double = !in_double,
            b'#' if !in_single && !in_double && (i == 0 || bytes[i - 1].is_ascii_whitespace()) => {
                return &line[..i];
            }
            _ => {}
        }
        i += 1;
    }
    line
}

fn unquote_yaml_scalar(raw: &str) -> String {
    let s = raw.trim();
    if s.len() >= 2 && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\''))) {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

fn split_yaml_key_value(trimmed: &str) -> Option<(String, String)> {
    let colon = trimmed.find(':')?;
    let key = unquote_yaml_scalar(&trimmed[..colon]);
    if key.is_empty() {
        return None;
    }
    let val = trimmed[colon + 1..].trim();
    Some((key, val.to_string()))
}

fn parse_inline_yaml_map(flow: &str, out: &mut std::collections::BTreeMap<String, String>) {
    let s = flow.trim();
    let Some(inner) = s.strip_prefix('{').and_then(|s| s.strip_suffix('}')) else {
        return;
    };
    for part in inner.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((k, v)) = split_yaml_key_value(part) {
            let v = unquote_yaml_scalar(&v);
            if !v.is_empty() {
                out.insert(k, v);
            }
        }
    }
}

/// What is said of a config whose model roles are not in the form that lines can be added to: the roles are not changed, and the file is left as it is.
const ROLES_NOT_BY_LINES: &str = "has its model roles in a form that Cursio does not rewrite, so nothing was changed; set the role in omp itself";

/// Puts the roles of `updates` into the YAML text of omp's config, line by line: the rest of the file is as it was. A file whose roles are not a block of lines (the whole file is one
/// `{ ... }`, or `modelRoles` is a scalar, a list, or a `{` that is not closed on its line) is not given lines that omp could not read: that is said and nothing is written.
fn update_yaml_model_roles(existing: &str, updates: &[(&str, &str)]) -> Result<String, String> {
    if updates.is_empty() {
        return Ok(existing.to_string());
    }
    if existing.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with('#')).is_some_and(|line| line.starts_with(['{', '['])) {
        return Err(ROLES_NOT_BY_LINES.to_string());
    }
    let mut lines: Vec<String> = existing.lines().map(str::to_string).collect();
    let mut section_idx: Option<usize> = None;
    for (idx, line) in lines.iter().enumerate() {
        let clean = strip_yaml_comment(line);
        let indent = clean.len() - clean.trim_start().len();
        if indent == 0
            && let Some((key, _)) = split_yaml_key_value(clean.trim())
            && key == "modelRoles"
        {
            section_idx = Some(idx);
            break;
        }
    }

    if let Some(sec_start) = section_idx {
        // Check if `modelRoles:` has an inline flow map on the header line.
        let header_clean = strip_yaml_comment(&lines[sec_start]).trim().to_string();
        let rest = split_yaml_key_value(&header_clean).map(|(_, rest)| rest).unwrap_or_default();
        if !rest.is_empty() && !(rest.starts_with('{') && rest.ends_with('}')) {
            return Err(ROLES_NOT_BY_LINES.to_string());
        }
        if rest.starts_with('{') {
            let mut merged = std::collections::BTreeMap::new();
            parse_inline_yaml_map(&rest, &mut merged);
            for &(k, v) in updates {
                merged.insert(k.to_string(), v.to_string());
            }
            let mut replacement = Vec::with_capacity(merged.len() + 1);
            replacement.push("modelRoles:".to_string());
            for &canon in CANONICAL_OMP_ROLES {
                if let Some(v) = merged.remove(canon) {
                    replacement.push(format!("  {canon}: {v}"));
                }
            }
            for (k, v) in merged {
                replacement.push(format!("  {k}: {v}"));
            }
            lines.splice(sec_start..=sec_start, replacement);
            let mut out = lines.join("\n");
            out.push('\n');
            return Ok(out);
        }

        // Find end of the `modelRoles:` block (up to the next indent-0 key).
        let mut sec_end = lines.len();
        let mut child_indent: Option<usize> = None;
        let mut last_role_line = sec_start;
        for (idx, line) in lines.iter().enumerate().skip(sec_start + 1) {
            let clean = strip_yaml_comment(line);
            let trimmed = clean.trim();
            if trimmed.is_empty() {
                continue;
            }
            let indent = clean.len() - clean.trim_start().len();
            if indent == 0 {
                sec_end = idx;
                break;
            }
            let ci = *child_indent.get_or_insert(indent);
            if indent == ci && split_yaml_key_value(trimmed).is_some() {
                last_role_line = idx;
            }
        }
        let indent_spaces = " ".repeat(child_indent.unwrap_or(2));
        for &(role, model) in updates {
            let mut found = false;
            for line in lines.iter_mut().take(sec_end).skip(sec_start + 1) {
                let clean = strip_yaml_comment(line);
                let trimmed = clean.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let indent = clean.len() - clean.trim_start().len();
                if indent == child_indent.unwrap_or(2)
                    && let Some((k, _)) = split_yaml_key_value(trimmed)
                    && k == role
                {
                    *line = format!("{indent_spaces}{role}: {model}");
                    found = true;
                    break;
                }
            }
            if !found {
                last_role_line += 1;
                sec_end += 1;
                lines.insert(last_role_line, format!("{indent_spaces}{role}: {model}"));
            }
        }
        let mut out = lines.join("\n");
        out.push('\n');
        Ok(out)
    } else {
        let mut out = existing.to_string();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("modelRoles:\n");
        for &(role, model) in updates {
            out.push_str(&format!("  {role}: {model}\n"));
        }
        Ok(out)
    }
}

impl OmpModelConfig {
    pub fn parse(yaml: &str) -> Self {
        let mut cfg = Self::default();
        if yaml.trim_start().starts_with('{')
            && let Ok(Value::Object(root)) = serde_json::from_str::<Value>(yaml)
        {
            if let Some(Value::Object(roles)) = root.get("modelRoles") {
                for (k, v) in roles {
                    if let Some(s) = v.as_str().filter(|s| !s.is_empty()) {
                        cfg.roles.insert(k.clone(), s.to_string());
                    }
                }
            }
            if let Some(Value::Object(presets)) = root.get("modelPresets") {
                for (name, entry) in presets {
                    if let Some(obj) = entry.as_object() {
                        let role_obj = obj
                            .get("modelRoles")
                            .or_else(|| obj.get("roles"))
                            .and_then(Value::as_object)
                            .unwrap_or(obj);
                        let mut roles = std::collections::BTreeMap::new();
                        for (rk, rv) in role_obj {
                            if let Some(s) = rv.as_str().filter(|s| !s.is_empty()) {
                                roles.insert(rk.clone(), s.to_string());
                            }
                        }
                        if !roles.is_empty() {
                            cfg.presets.push(OmpModelPreset { name: name.clone(), roles });
                        }
                    }
                }
            }
            return cfg;
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        enum TopSection {
            None,
            ModelRoles,
            ModelPresets,
        }

        let mut section = TopSection::None;
        let mut preset_indent: Option<usize> = None;

        for raw_line in yaml.lines() {
            let clean = strip_yaml_comment(raw_line);
            let trimmed = clean.trim();
            if trimmed.is_empty() {
                continue;
            }
            let indent = clean.len() - clean.trim_start().len();
            if indent == 0 {
                preset_indent = None;
                if let Some((key, rest)) = split_yaml_key_value(trimmed) {
                    match key.as_str() {
                        "modelRoles" => {
                            section = TopSection::ModelRoles;
                            if rest.starts_with('{') {
                                parse_inline_yaml_map(&rest, &mut cfg.roles);
                            }
                        }
                        "modelPresets" => {
                            section = TopSection::ModelPresets;
                        }
                        _ => {
                            section = TopSection::None;
                        }
                    }
                } else {
                    section = TopSection::None;
                }
                continue;
            }

            match section {
                TopSection::None => {}
                TopSection::ModelRoles => {
                    if let Some((k, v)) = split_yaml_key_value(trimmed) {
                        let v = unquote_yaml_scalar(&v);
                        if !v.is_empty() {
                            cfg.roles.insert(k, v);
                        }
                    }
                }
                TopSection::ModelPresets => {
                    let p_indent = *preset_indent.get_or_insert(indent);
                    if indent == p_indent {
                        if let Some((name, rest)) = split_yaml_key_value(trimmed) {
                            let mut roles = std::collections::BTreeMap::new();
                            if rest.starts_with('{') {
                                parse_inline_yaml_map(&rest, &mut roles);
                            }
                            cfg.presets.push(OmpModelPreset { name, roles });
                        }
                    } else if indent > p_indent
                        && let Some(current) = cfg.presets.last_mut()
                        && let Some((k, v)) = split_yaml_key_value(trimmed)
                    {
                        if (k == "modelRoles" || k == "roles") && (v.is_empty() || v.starts_with('{')) {
                            if v.starts_with('{') {
                                parse_inline_yaml_map(&v, &mut current.roles);
                            }
                        } else {
                            let v = unquote_yaml_scalar(&v);
                            if !v.is_empty() {
                                current.roles.insert(k, v);
                            }
                        }
                    }
                }
            }
        }
        cfg.presets.retain(|p| !p.roles.is_empty());
        cfg
    }

    #[cfg(any(test, test_support))]
    pub fn config_path() -> std::path::PathBuf {
        #[cfg(any(test, test_support))]
        if let Some(dir) = TEST_OMP_AGENT_DIR.with(|cell| cell.borrow().clone()) {
            return dir.join("config.yml");
        }
        crate::vendors::omp::omp_folder().join("config.yml")
    }

    pub fn load() -> Self {
        let Some(dir) = omp_agent_dir() else {
            return Self::default();
        };
        Self::load_from_dir(&dir)
    }

    pub fn load_from_dir(dir: &std::path::Path) -> Self {
        let path = dir.join("config.yml");
        // A pipe or a device in the place of the file gives no roles, and is not waited for.
        match crate::os_fs::read_their_text(&path) {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::default(),
        }
    }

    pub fn preset(&self, name: &str) -> Option<&OmpModelPreset> {
        self.presets
            .iter()
            .find(|p| p.name == name)
            .or_else(|| self.presets.iter().find(|p| p.name.eq_ignore_ascii_case(name)))
    }

    pub fn active_preset(&self, session_model: Option<&str>) -> Option<&str> {
        if self.presets.is_empty() {
            return None;
        }
        // 1. Exact match of all roles in the preset against `self.roles`.
        if !self.roles.is_empty()
            && let Some(found) = self
                .presets
                .iter()
                .find(|p| !p.roles.is_empty() && p.roles.iter().all(|(k, v)| self.roles.get(k) == Some(v)))
        {
            return Some(found.name.as_str());
        }
        // 2. Match by active session model against preset's `default` role.
        if let Some(m) = session_model.filter(|s| !s.is_empty())
            && let Some(found) = self.presets.iter().find(|p| p.default_model() == Some(m))
        {
            return Some(found.name.as_str());
        }
        // 3. Match by `self.roles["default"]` against preset's `default` role.
        if let Some(def) = self.roles.get("default").map(String::as_str)
            && let Some(found) = self.presets.iter().find(|p| p.default_model() == Some(def))
        {
            return Some(found.name.as_str());
        }
        Some(self.presets[0].name.as_str())
    }

    /// A config that is not there is made; one that cannot be read is not replaced by one that says only the role. It is written the
    /// way an agent's settings are (`install::rewrite_keeping_first`): whole or not at all, with its mode, through a link, and not
    /// over what omp saved since it was read. The file as it was before the first change is kept beside it as `config.yml.cursio-backup`
    /// and stays: the sheet writes at every click, and a copy made at each would keep nothing but the last.
    pub fn set_role_in_dir(dir: &std::path::Path, role: &str, model: &str) -> std::io::Result<Self> {
        let mut updated = String::new();
        crate::install::rewrite_keeping_first(&dir.join("config.yml"), |existing| {
            // The line ends of a config that has them all the Windows way stay so: the roles are put in by lines, and the rest of the file is not to change.
            updated = crate::atomic_file::edit_keeping_line_ends(existing.unwrap_or_default(), |lf| update_yaml_model_roles(lf, &[(role, model)]))?;
            Ok(Some(updated.clone()))
        })
        .map_err(std::io::Error::other)?;
        Ok(Self::parse(&updated))
    }

    pub fn apply_preset_in_dir(dir: &std::path::Path, name: &str) -> std::io::Result<Option<OmpModelPreset>> {
        let mut applied = None;
        crate::install::rewrite_keeping_first(&dir.join("config.yml"), |existing| {
            let existing = existing.unwrap_or_default();
            let cfg = Self::parse(existing);
            let Some(preset) = cfg.preset(name).cloned() else {
                return Ok(None);
            };
            let mut updates: Vec<(&str, &str)> = Vec::with_capacity(preset.roles.len());
            for &canon in CANONICAL_OMP_ROLES {
                if let Some(val) = preset.roles.get(canon) {
                    updates.push((canon, val.as_str()));
                }
            }
            for (k, val) in &preset.roles {
                if !CANONICAL_OMP_ROLES.contains(&k.as_str()) {
                    updates.push((k.as_str(), val.as_str()));
                }
            }
            let updated = crate::atomic_file::edit_keeping_line_ends(existing, |lf| update_yaml_model_roles(lf, &updates))?;
            applied = Some(preset);
            Ok(Some(updated))
        })
        .map_err(std::io::Error::other)?;
        Ok(applied)
    }

    pub fn set_role(role: &str, model: &str) -> std::io::Result<Self> {
        let dir = omp_agent_dir().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no omp agent dir"))?;
        Self::set_role_in_dir(&dir, role, model)
    }

    pub fn apply_preset(name: &str) -> std::io::Result<Option<OmpModelPreset>> {
        let dir = omp_agent_dir().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no omp agent dir"))?;
        Self::apply_preset_in_dir(&dir, name)
    }
}

/// Which program a tool server of omp's list is started by (fix114 q1).
#[cfg(test)]
mod tool_server_path_tests;

/// A tool server that takes a question and does not answer it (b4835).
#[cfg(test)]
mod tool_server_silent_tests;

/// A tool server that is a script is ended with what it started when its client goes (Windows: `npx.cmd`).
#[cfg(test)]
mod tool_server_group_tests;

/// What the Thread is told of the helpers that the roster let go of (b2673).
#[cfg(test)]
mod left_out_helpers_tests;

/// What the bridge tells the engine of omp's events while a change that the engine asked for waits for its answer (fix197, b829).
#[cfg(test)]
mod change_in_flight_tests;

/// What the bridge tells the engine of the helpers that run apart from their turn when omp says that its session has settled.
#[cfg(test)]
mod settled_closes_jobs_tests;

/// What the bridge does for the background commands of omp (`jobs.rs`): asking `/jobs` after a turn that left the session unsettled, the Stop that is a plain prompt, and what it never asks.
#[cfg(test)]
mod jobs_tests;

/// What the bridge tells the engine of a `!command` that is stopped, and of an answer that comes late for one that the turn went on without.
#[cfg(test)]
mod bash_tests;

/// The tools that omp is told of while a session goes on: a server of Cursio's own that lists another set before what the person says goes on to omp.
#[cfg(test)]
mod host_tools_refresh_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rpc_command_serializes_and_roundtrips_with_its_wire_fields() {
        let img = ImageContent::base64("image/png", "iVBORw0KGgo=");
        let cases: Vec<(RpcCommand, Value)> = vec![
            (
                RpcCommand::Prompt {
                    message: "fix bug".into(),
                    images: vec![img.clone()],
                    streaming_behavior: Some(StreamingBehavior::Steer),
                },
                json!({
                    "type": "prompt",
                    "message": "fix bug",
                    "images": [{
                        "type": "image",
                        "data": "iVBORw0KGgo=",
                        "mimeType": "image/png",
                        "source": {"type": "base64", "media_type": "image/png", "data": "iVBORw0KGgo="}
                    }],
                    "streamingBehavior": "steer"
                }),
            ),
            (
                RpcCommand::Prompt {
                    message: "follow up".into(),
                    images: Vec::new(),
                    streaming_behavior: Some(StreamingBehavior::FollowUp),
                },
                json!({"type": "prompt", "message": "follow up", "streamingBehavior": "followUp"}),
            ),
            (RpcCommand::Steer { message: "now".into(), images: Vec::new() }, json!({"type": "steer", "message": "now"})),
            (RpcCommand::FollowUp { message: "later".into(), images: Vec::new() }, json!({"type": "follow_up", "message": "later"})),
            (RpcCommand::Abort, json!({"type": "abort"})),
            (RpcCommand::GetState, json!({"type": "get_state"})),
            (
                RpcCommand::SetModel { provider: "anthropic".into(), model_id: "claude-sonnet-4-5".into() },
                json!({"type": "set_model", "provider": "anthropic", "modelId": "claude-sonnet-4-5"}),
            ),
            (RpcCommand::CycleModel, json!({"type": "cycle_model"})),
            (
                RpcCommand::SetThinkingLevel { level: ThinkingLevel::Xhigh },
                json!({"type": "set_thinking_level", "level": "xhigh"}),
            ),
            (
                RpcCommand::SetSteeringMode { mode: QueueMode::OneAtATime },
                json!({"type": "set_steering_mode", "mode": "one-at-a-time"}),
            ),
            (
                RpcCommand::SetFollowUpMode { mode: QueueMode::All },
                json!({"type": "set_follow_up_mode", "mode": "all"}),
            ),
            (
                RpcCommand::Compact { custom_instructions: Some("keep diffs".into()) },
                json!({"type": "compact", "customInstructions": "keep diffs"}),
            ),
            (RpcCommand::SetAutoCompact { enabled: true }, json!({"type": "set_auto_compaction", "enabled": true})),
            (RpcCommand::SetAutoRetry { enabled: false }, json!({"type": "set_auto_retry", "enabled": false})),
            (RpcCommand::SetFastMode { enabled: true }, json!({"type": "set_fast_mode", "enabled": true})),
            (RpcCommand::SetFastMode { enabled: false }, json!({"type": "set_fast_mode", "enabled": false})),
            (RpcCommand::AbortRetry, json!({"type": "abort_retry"})),
            (RpcCommand::Bash { command: "cargo test".into(), timeout: Some(30_000) }, json!({"type": "bash", "command": "cargo test", "timeout": 30_000})),
            (RpcCommand::AbortBash, json!({"type": "abort_bash"})),
            (RpcCommand::GetSessionStats, json!({"type": "get_session_stats"})),
            (RpcCommand::Fork { entry_id: "entry_42".into() }, json!({"type": "fork", "entryId": "entry_42"})),
            (RpcCommand::GetForkMessages, json!({"type": "get_branch_messages"})),
            (
                RpcCommand::SwitchSession { session_path: "/tmp/s1.jsonl".into() },
                json!({"type": "switch_session", "sessionPath": "/tmp/s1.jsonl"}),
            ),
            (RpcCommand::SetSessionName { name: "Refactor RPC".into() }, json!({"type": "set_session_name", "name": "Refactor RPC"})),
            (RpcCommand::SetSubagentSubscription { enabled: true }, json!({"type": "set_subagent_subscription", "level": "events"})),
            (RpcCommand::SetSubagentSubscription { enabled: false }, json!({"type": "set_subagent_subscription", "level": "off"})),
        ];

        for (cmd, expected) in cases {
            let val = serde_json::to_value(&cmd).expect("serialize command");
            assert_eq!(val, expected);
            let framed = cmd.clone().into_frame("req_1");
            let line = framed.to_json_line();
            let parsed = parse_command(&line).expect("parse command line");
            assert_eq!(parsed.id.as_deref(), Some("req_1"));
            assert_eq!(parsed.command, cmd);
        }

        // All 6 thinking levels roundtrip cleanly.
        for (word, level) in [
            ("off", ThinkingLevel::Off),
            ("minimal", ThinkingLevel::Minimal),
            ("low", ThinkingLevel::Low),
            ("medium", ThinkingLevel::Medium),
            ("high", ThinkingLevel::High),
            ("xhigh", ThinkingLevel::Xhigh),
        ] {
            assert_eq!(ThinkingLevel::parse(word), Some(level));
            assert_eq!(level.as_str(), word);
            let cmd = RpcCommand::SetThinkingLevel { level };
            let v = serde_json::to_value(&cmd).unwrap();
            assert_eq!(v["level"], word);
        }
    }

    #[test]
    fn every_rpc_event_and_extension_ui_request_translates_to_acp_and_chat_events() {
        // Lifecycle events
        for line in [
            r#"{"type":"agent_start"}"#,
            r#"{"type":"agent_end","messages":[]}"#,
            r#"{"type":"turn_start"}"#,
            r#"{"type":"turn_end","message":{"role":"assistant"},"toolResults":[]}"#,
            r#"{"type":"message_start","messageId":"m1","message":{"role":"assistant"}}"#,
            r#"{"type":"message_end","messageId":"m1","message":{"role":"assistant"}}"#,
        ] {
            let Some(RpcStdoutFrame::Event(ev)) = parse_stdout_frame(line) else {
                panic!("failed to parse lifecycle event: {line}");
            };
            assert!(translate_event_to_acp("s1", &ev, 1).is_empty());
            assert!(translate_event_to_chat(&ev, 1).is_empty());
        }

        // Streaming text & thinking deltas
        let text_up = parse_stdout_frame(
            r#"{"type":"message_update","messageId":"m1","message":{"role":"assistant"},"assistantMessageEvent":{"type":"text_delta","delta":"Hello world"}}"#,
        )
        .unwrap();
        if let RpcStdoutFrame::Event(ev) = text_up {
            let acp = translate_event_to_acp("s1", &ev, 1);
            assert_eq!(acp.len(), 1);
            let chat = translate_event_to_chat(&ev, 1);
            assert_eq!(chat, vec![chat::Event::Said { text: "Hello world".into(), fresh: false }]);
        }

        let thought_up = parse_stdout_frame(
            r#"{"type":"message_update","messageId":"m1","message":{"role":"assistant"},"assistantMessageEvent":{"type":"thinking_delta","delta":"Checking types"}}"#,
        )
        .unwrap();
        if let RpcStdoutFrame::Event(ev) = thought_up {
            let acp = translate_event_to_acp("s1", &ev, 1);
            assert_eq!(acp.len(), 1);
            let chat = translate_event_to_chat(&ev, 1);
            assert_eq!(chat, vec![chat::Event::Thought { text: "Checking types".into() }]);
        }

        // Tool execution start / update / end
        let t_start = parse_stdout_frame(
            r#"{"type":"tool_execution_start","toolCallId":"tc_1","toolName":"read","args":{"path":"src/main.rs","offset":10},"intent":"Read main.rs"}"#,
        )
        .unwrap();
        if let RpcStdoutFrame::Event(ev) = t_start {
            let chat = translate_event_to_chat(&ev, 1);
            assert!(matches!(&chat[0], chat::Event::ToolBegan { id, title, kind, .. } if id == "tc_1" && title == "Read main.rs" && kind == "read"));
        }

        let t_update = parse_stdout_frame(
            r#"{"type":"tool_execution_update","toolCallId":"tc_1","toolName":"bash","args":{"command":"ls"},"partialResult":{"content":[{"type":"text","text":"a.rs\nb.rs"}]}}"#,
        )
        .unwrap();
        if let RpcStdoutFrame::Event(ev) = t_update {
            let chat = translate_event_to_chat(&ev, 1);
            assert!(matches!(&chat[0], chat::Event::ToolBegan { id, args: Some(cmd), .. } if id == "tc_1" && cmd == "ls"));
        }

        let t_end = parse_stdout_frame(
            r#"{"type":"tool_execution_end","toolCallId":"tc_1","toolName":"bash","result":{"content":[{"type":"text","text":"done"}]},"isError":false}"#,
        )
        .unwrap();
        if let RpcStdoutFrame::Event(ev) = t_end {
            let chat = translate_event_to_chat(&ev, 1);
            assert!(matches!(&chat[0], chat::Event::ToolEnded { id, ok: true, details, .. } if id == "tc_1" && details.len() == 1));
        }

        // Auto-compaction and auto-retry events
        for (line, expected_sub, is_bad) in [
            (r#"{"type":"auto_compaction_start","reason":"threshold"}"#, "Compacting context (threshold)", false),
            (r#"{"type":"auto_compaction_end","result":{"tokensBefore":42000},"aborted":false,"willRetry":false}"#, "Compacted context from 42000 tokens", false),
            (r#"{"type":"auto_retry_start","attempt":1,"maxAttempts":3,"delayMs":1000,"errorMessage":"rate limit"}"#, "Retrying (1/3) in 1000ms: rate limit", false),
            (r#"{"type":"auto_retry_end","success":false,"attempt":3,"finalError":"overloaded"}"#, "Retry #3 failed: overloaded", true),
        ] {
            let Some(RpcStdoutFrame::Event(ev)) = parse_stdout_frame(line) else { panic!("{line}") };
            assert_eq!(translate_event_to_acp("s1", &ev, 1).len(), 1);
            let chat = translate_event_to_chat(&ev, 1);
            assert!(matches!(&chat[0], chat::Event::Note { text, bad } if text.contains(expected_sub) && *bad == is_bad), "{chat:?}");
        }

        // All 8 extension_ui_request methods + extension_ui_response
        let select_line = r#"{"type":"extension_ui_request","id":"u1","method":"select","title":"Pick target","options":["debug","release"],"optionDetails":[{"description":"Fast build"},{"description":"Optimized"}]}"#;
        let Some(RpcStdoutFrame::Event(RpcEvent::ExtensionUiRequest(sel_req))) = parse_stdout_frame(select_line) else { panic!() };
        let elicit_msg = extension_ui_to_elicitation("s1", Value::from(77), &sel_req).unwrap();
        if let Message::Request { params, .. } = &elicit_msg {
            let form = elicit::form_of(params).expect("valid elicit form for select");
            assert_eq!(elicit::asking(&form, 0), "Pick target");
        }
        let sel_resp = elicitation_reply_to_extension_ui("u1", &sel_req, &json!({"action": "accept", "content": {"value": "release"}}));
        assert_eq!(serde_json::to_value(&sel_resp).unwrap(), json!({"type": "extension_ui_response", "id": "u1", "value": "release"}));

        let confirm_line = r#"{"type":"extension_ui_request","id":"u2","method":"confirm","title":"Deploy?","message":"Production cluster"}"#;
        let Some(RpcStdoutFrame::Event(RpcEvent::ExtensionUiRequest(conf_req))) = parse_stdout_frame(confirm_line) else { panic!() };
        let conf_resp = elicitation_reply_to_extension_ui("u2", &conf_req, &json!({"action": "accept", "content": {"value": true}}));
        assert_eq!(serde_json::to_value(&conf_resp).unwrap(), json!({"type": "extension_ui_response", "id": "u2", "confirmed": true}));
        let cancel_resp = elicitation_reply_to_extension_ui("u2", &conf_req, &json!({"action": "cancel"}));
        assert_eq!(serde_json::to_value(&cancel_resp).unwrap(), json!({"type": "extension_ui_response", "id": "u2", "cancelled": true}));

        for line in [
            r#"{"type":"extension_ui_request","id":"u3","method":"input","title":"Branch name","placeholder":"feat/x"}"#,
            r#"{"type":"extension_ui_request","id":"u4","method":"editor","title":"Commit message","prefill":"fix: "}"#,
            r#"{"type":"extension_ui_request","id":"u5","method":"notify","message":"Saved","notifyType":"info"}"#,
            r#"{"type":"extension_ui_request","id":"u6","method":"setStatus","statusKey":"lsp","statusText":"ready"}"#,
            r#"{"type":"extension_ui_request","id":"u7","method":"setWidget","widgetKey":"w1","widgetLines":["line 1"],"widgetPlacement":"aboveEditor"}"#,
            r#"{"type":"extension_ui_request","id":"u8","method":"setTitle","title":"omp: session"}"#,
        ] {
            let Some(RpcStdoutFrame::Event(ev)) = parse_stdout_frame(line) else { panic!("{line}") };
            let _ = translate_event_to_acp("s1", &ev, 99);
            let _ = translate_event_to_chat(&ev, 99);
        }
    }

    #[test]
    fn bridge_drives_initialize_session_thinking_bash_compact_fork_and_stats() {
        let mut bridge = OmpRpcBridge::new();
        let (to_rpc, to_eng) = bridge.from_engine(&request(1, "initialize", json!({"protocolVersion": 1})));
        assert_eq!(to_eng.len(), 1);
        assert!(to_rpc.iter().any(|l| l.contains("get_available_models")));

        let (to_rpc, _) = bridge.from_engine(&request(2, "session/new", json!({"cwd": "/work", "mcpServers": []})));
        assert!(to_rpc.iter().any(|l| l.contains("get_state")));
        let (_, to_eng) = bridge.from_rpc(
            r#"{"id":"rpc_5","type":"response","command":"get_state","success":true,"data":{"sessionId":"sess-rpc-42","thinkingLevel":"high","model":{"provider":"anthropic","id":"claude-sonnet-4-5","contextWindow":200000}}}"#,
        );
        assert_eq!(to_eng.len(), 1);
        assert_eq!(bridge.session_id, "sess-rpc-42");
        assert_eq!(bridge.thinking, ThinkingLevel::High);

        // Thinking level switch to xhigh
        let (to_rpc, _) = bridge.from_engine(&request(
            3,
            "session/set_config_option",
            json!({"sessionId": "sess-rpc-42", "configId": "thinking", "value": "xhigh"}),
        ));
        assert!(to_rpc[0].contains(r#""type":"set_thinking_level""#) && to_rpc[0].contains(r#""level":"xhigh""#));
        let (_, to_eng) = bridge.from_rpc(r#"{"id":"rpc_6","type":"response","command":"set_thinking_level","success":true,"data":{"level":"xhigh"}}"#);
        assert_eq!(to_eng.len(), 1);

        // !cmd bash execution
        let (to_rpc, to_eng) = bridge.from_engine(&request(
            4,
            "session/prompt",
            json!({"sessionId": "sess-rpc-42", "prompt": [{"type": "text", "text": "!echo hi"}]}),
        ));
        assert_eq!(to_eng.len(), 1);
        assert!(to_rpc[0].contains(r#""type":"bash""#) && to_rpc[0].contains(r#""command":"echo hi""#));
        let (_, to_eng) = bridge.from_rpc(r#"{"id":"rpc_7","type":"response","command":"bash","success":true,"data":{"output":"hi\n","exitCode":0}}"#);
        assert_eq!(to_eng.len(), 3);

        // /compact command and session stats
        let (to_rpc, _) = bridge.from_engine(&request(
            5,
            "session/prompt",
            json!({"sessionId": "sess-rpc-42", "prompt": [{"type": "text", "text": "/compact focus on rpc"}]}),
        ));
        assert!(to_rpc[0].contains(r#""type":"compact""#) && to_rpc[0].contains("focus on rpc"));
        let (to_rpc, to_eng) = bridge.from_rpc(r#"{"id":"rpc_8","type":"response","command":"compact","success":true,"data":{"summary":"Compacted history.","tokensBefore":50000}}"#);
        assert!(to_rpc[0].contains("get_session_stats"));
        assert_eq!(to_eng.len(), 2);

        let (_, to_eng) = bridge.from_rpc(r#"{"id":"rpc_9","type":"response","command":"get_session_stats","success":true,"data":{"tokens":{"total":14500},"cost":0.045}}"#);
        assert_eq!(to_eng.len(), 1);
        assert_eq!(
            stats_to_chat_usage(&json!({"tokens": {"total": 14500}, "cost": 0.045}), 200_000),
            Some(chat::Event::Usage {
                used: 14_500,
                size: 200_000,
                cost: Some(chat::Cost { amount: 0.045, currency: "USD".into() }),
            })
        );
        assert_eq!(
            translate_chat_input_to_rpc(&chat::Input::Say { text: "!pwd".into(), files: Vec::new() }, false),
            vec![RpcCommand::Bash { command: "pwd".into(), timeout: None }]
        );
        assert_eq!(
            resolve_omp_rpc_command(&["omp".to_string()], true),
            Some(vec!["omp".to_string(), "--mode".to_string(), "rpc".to_string()])
        );
        assert_eq!(
            resolve_omp_rpc_command(&["omp".to_string()], false),
            Some(vec!["omp".to_string(), "--mode".to_string(), "rpc".to_string()])
        );
        assert_eq!(
            resolve_omp_rpc_command(&["omp".to_string(), "acp".to_string()], true),
            Some(vec!["omp".to_string(), "--mode".to_string(), "rpc".to_string()])
        );
        assert_eq!(
            resolve_omp_rpc_command(&["omp".to_string(), "acp".to_string()], false),
            Some(vec!["omp".to_string(), "--mode".to_string(), "rpc".to_string()])
        );
        assert_eq!(resolve_omp_rpc_command(&["claude".to_string()], false), None);
    }

    #[test]
    fn engine_and_omp_rpc_bridge_drive_full_chat_sequence() {
        let parsed = parse_args(&["--omp-rpc".into(), "omp".into()], false, false, 80).expect("parse_args");
        assert!(parsed.omp_rpc);

        let opts = Options {
            command: vec!["omp".into(), "--mode".into(), "rpc".into()],
            cwd: PathBuf::from("/work/project"),
            approve: Approve::Ask,
            prompt: None,
            once: false,
            auth: None,
            name: None,
            thoughts: true,
            interactive: false,
            color: false,
            width: 80,
            chat: true,
            resume: None,
            fork: None,
            fork_at: None,
            side: None,
            list: false,
            tools: crate::config::ChatTools::None,
            mcp_servers: Vec::new(),
            checkpoints: None,
            omp_rpc: true,
            client_terminal: false,
            start_factor: 1,
            unspoken: false,
        };
        let mut engine = Engine::new(opts);
        let mut bridge = OmpRpcBridge::new();
        let mut rpc_out: Vec<String> = Vec::new();
        let mut chat_events: Vec<chat::Event> = Vec::new();

        let step = |outs: Vec<Out>, engine: &mut Engine, bridge: &mut OmpRpcBridge, rpc_out: &mut Vec<String>, chat_events: &mut Vec<chat::Event>| {
            let mut queue = std::collections::VecDeque::from(outs);
            while let Some(out) = queue.pop_front() {
                match out {
                    Out::Agent(line) => {
                        let (to_rpc, loopbacks) = bridge.from_engine(&line);
                        rpc_out.extend(to_rpc);
                        for msg in loopbacks {
                            for next in engine.on(Ev::Agent(msg), Duration::from_millis(10)) {
                                queue.push_back(next);
                            }
                        }
                    }
                    Out::Chat(ev) => chat_events.push(ev),
                    _ => {}
                }
            }
        };

        let feed_rpc = |line: &str, engine: &mut Engine, bridge: &mut OmpRpcBridge, rpc_out: &mut Vec<String>, chat_events: &mut Vec<chat::Event>| {
            let (to_rpc, msgs) = bridge.from_rpc(line);
            rpc_out.extend(to_rpc);
            for msg in msgs {
                let outs = engine.on(Ev::Agent(msg), Duration::from_millis(20));
                step(outs, engine, bridge, rpc_out, chat_events);
            }
        };

        // 1. Startup: initialize -> session/new -> get_state
        let outs = engine.on(Ev::Start, Duration::ZERO);
        step(outs, &mut engine, &mut bridge, &mut rpc_out, &mut chat_events);
        assert!(rpc_out.iter().any(|l| l.contains(r#""type":"get_state""#)));
        feed_rpc(
            r#"{"id":"rpc_2","type":"response","command":"get_available_models","success":true,"data":{"models":[{"provider":"anthropic","id":"claude-sonnet-4-6","name":"Claude Sonnet 4.6"}]}}"#,
            &mut engine, &mut bridge, &mut rpc_out, &mut chat_events,
        );
        feed_rpc(
            r#"{"id":"rpc_5","type":"response","command":"get_state","success":true,"data":{"sessionId":"omp-sess-1","model":{"provider":"anthropic","id":"claude-sonnet-4-6","contextWindow":200000},"thinkingLevel":"medium"}}"#,
            &mut engine, &mut bridge, &mut rpc_out, &mut chat_events,
        );
        assert!(chat_events.iter().any(|e| matches!(e, chat::Event::Hello { ready: true, .. })));
        // The Thread is told a model and a thinking level, and no Mode: omp's RPC has no Plan mode to switch (fix170).
        assert!(chat_events.iter().any(|e| matches!(e, chat::Event::Settings { items } if items.len() == 2 && items.iter().all(|item| item.id != "mode"))));

        // 2. Thinking level switch -> xhigh
        rpc_out.clear();
        let set_in = serde_json::to_string(&chat::Input::Set { id: "thinking".into(), value: "xhigh".into() }).unwrap();
        let outs = engine.on(Ev::Key(Key::Chat(set_in)), Duration::from_millis(30));
        step(outs, &mut engine, &mut bridge, &mut rpc_out, &mut chat_events);
        assert!(rpc_out.iter().any(|l| l.contains(r#""type":"set_thinking_level""#) && l.contains(r#""level":"xhigh""#)));
        feed_rpc(
            r#"{"id":"rpc_6","type":"response","command":"set_thinking_level","success":true,"data":{"level":"xhigh"}}"#,
            &mut engine, &mut bridge, &mut rpc_out, &mut chat_events,
        );

        // 3. Prompt -> Tool execution -> extension_ui_request -> extension_ui_response -> PromptResult + Stats
        rpc_out.clear();
        let say_in = serde_json::to_string(&chat::Input::Say { text: "Deploy service".into(), files: Vec::new() }).unwrap();
        let outs = engine.on(Ev::Key(Key::Chat(say_in)), Duration::from_millis(40));
        step(outs, &mut engine, &mut bridge, &mut rpc_out, &mut chat_events);
        assert!(rpc_out.iter().any(|l| l.contains(r#""type":"prompt""#) && l.contains("Deploy service")));

        feed_rpc(r#"{"type":"tool_execution_start","toolCallId":"tc-1","toolName":"bash","args":{"command":"./deploy.sh"},"intent":"Running deploy"}"#, &mut engine, &mut bridge, &mut rpc_out, &mut chat_events);
        feed_rpc(r#"{"type":"tool_execution_end","toolCallId":"tc-1","toolName":"bash","result":{"content":[{"type":"text","text":"ok"}]},"isError":false}"#, &mut engine, &mut bridge, &mut rpc_out, &mut chat_events);
        assert!(chat_events.iter().any(|e| matches!(e, chat::Event::ToolBegan { id, .. } if id == "tc-1")));
        assert!(chat_events.iter().any(|e| matches!(e, chat::Event::ToolEnded { id, ok: true, .. } if id == "tc-1")));

        feed_rpc(r#"{"type":"extension_ui_request","id":"ext-1","method":"confirm","title":"Confirm prod","message":"Proceed to prod?"}"#, &mut engine, &mut bridge, &mut rpc_out, &mut chat_events);
        let ask_id = chat_events.iter().find_map(|e| match e {
            chat::Event::Ask { id, .. } => Some(*id),
            _ => None,
        }).expect("Ask event emitted");

        rpc_out.clear();
        let ans_in = serde_json::to_string(&chat::Input::Answer { ask: ask_id, choice: Some(0) }).unwrap();
        let outs = engine.on(Ev::Key(Key::Chat(ans_in)), Duration::from_millis(50));
        step(outs, &mut engine, &mut bridge, &mut rpc_out, &mut chat_events);
        assert!(rpc_out.iter().any(|l| l.contains(r#""type":"extension_ui_response""#) && l.contains(r#""confirmed":true"#)));

        feed_rpc(r#"{"type":"message_update","message":{},"assistantMessageEvent":{"type":"text_delta","contentIndex":0,"delta":"Deployed."}}"#, &mut engine, &mut bridge, &mut rpc_out, &mut chat_events);
        feed_rpc(r#"{"type":"prompt_result","status":"completed"}"#, &mut engine, &mut bridge, &mut rpc_out, &mut chat_events);
        feed_rpc(r#"{"id":"rpc_8","type":"response","command":"get_session_stats","success":true,"data":{"tokens":{"total":9200},"cost":0.025}}"#, &mut engine, &mut bridge, &mut rpc_out, &mut chat_events);

        // 4. Compact -> get_session_stats
        rpc_out.clear();
        let compact_in = serde_json::to_string(&chat::Input::Say { text: "/compact".into(), files: Vec::new() }).unwrap();
        let outs = engine.on(Ev::Key(Key::Chat(compact_in)), Duration::from_millis(60));
        step(outs, &mut engine, &mut bridge, &mut rpc_out, &mut chat_events);
        assert!(rpc_out.iter().any(|l| l.contains(r#""type":"compact""#)));
        feed_rpc(r#"{"id":"rpc_9","type":"response","command":"compact","success":true,"data":{"summary":"Compacted."}}"#, &mut engine, &mut bridge, &mut rpc_out, &mut chat_events);
        assert!(rpc_out.iter().any(|l| l.contains(r#""type":"get_session_stats""#)));
        assert!(chat_events.iter().any(|e| matches!(e, chat::Event::Usage { used: 9200, .. })));
    }

    #[test]
    fn pending_maps_evict_single_entry_at_cap_instead_of_clearing_all() {
        let mut bridge = OmpRpcBridge::new();
        for _ in 0..=MAX_PENDING_RPC {
            let _ = bridge.alloc_rpc_id("get_state");
        }
        assert_eq!(bridge.pending_command_count(), MAX_PENDING_RPC);

        for i in 0..=MAX_PENDING_RPC {
            let line = format!(
                r#"{{"type":"extension_ui_request","id":"ext-{i}","method":"confirm","title":"Confirm {i}"}}"#
            );
            let _ = bridge.from_rpc(&line);
        }
        assert_eq!(bridge.pending_elicit_count(), MAX_PENDING_RPC);
    }

    #[test]
    fn bridge_resolves_bare_model_provider_defers_mutation_until_success_and_completes_agent_end() {
        let mut bridge = OmpRpcBridge::new();
        bridge.models = vec![json!({"provider": "anthropic", "id": "claude-sonnet-4-6", "name": "Sonnet 4.6"})];
        bridge.model = "openai/gpt-5".into();
        bridge.thinking = ThinkingLevel::Low;

        // Bare model ID resolves provider from bridge.models, and failed set_model does not mutate bridge.model.
        let (to_rpc, _) = bridge.from_engine(&request(
            10,
            "session/set_config_option",
            json!({"sessionId": "omp-rpc-1", "configId": "model", "value": "claude-sonnet-4-6"}),
        ));
        assert!(to_rpc[0].contains(r#""provider":"anthropic""#) && to_rpc[0].contains(r#""modelId":"claude-sonnet-4-6""#));
        assert_eq!(bridge.model, "openai/gpt-5");
        let (_, to_eng) = bridge.from_rpc(r#"{"id":"rpc_1","type":"response","command":"set_model","success":false,"error":"model unavailable"}"#);
        assert!(matches!(&to_eng[0], Message::Response { result: Err(f), .. } if f.message == "model unavailable"));
        assert_eq!(bridge.model, "openai/gpt-5");

        // Successful set_model applies the pending model.
        let _ = bridge.from_engine(&request(
            11,
            "session/set_config_option",
            json!({"sessionId": "omp-rpc-1", "configId": "model", "value": "claude-sonnet-4-6"}),
        ));
        let (_, to_eng) = bridge.from_rpc(r#"{"id":"rpc_2","type":"response","command":"set_model","success":true,"data":{}}"#);
        assert!(matches!(&to_eng[0], Message::Response { result: Ok(_), .. }));
        assert_eq!(bridge.model, "anthropic/claude-sonnet-4-6");

        // Steering mode config option replies on response.
        let _ = bridge.from_engine(&request(
            12,
            "session/set_config_option",
            json!({"sessionId": "omp-rpc-1", "configId": "steering_mode", "value": "all"}),
        ));
        let (_, to_eng) = bridge.from_rpc(r#"{"id":"rpc_3","type":"response","command":"set_steering_mode","success":true}"#);
        assert_eq!(to_eng.len(), 1);

        // AgentEnd completes pending prompt turn when PromptResult is not emitted.
        let _ = bridge.from_engine(&request(
            13,
            "session/prompt",
            json!({"sessionId": "omp-rpc-1", "prompt": [{"type": "text", "text": "hello"}]}),
        ));
        let (to_rpc, to_eng) = bridge.from_rpc(r#"{"type":"agent_end","messages":[{"role":"assistant","stopReason":"stop"}]}"#);
        assert!(to_rpc.iter().any(|l| l.contains("get_session_stats")));
        assert!(matches!(&to_eng[0], Message::Response { result: Ok(v), .. } if v["stopReason"] == "end_turn"));

        // Subagent stdout frame emits subagent_progress update to Engine.
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"subagent_lifecycle","payload":{"index":0,"id":"sub-1","agent":"task","status":"running","description":"Check tests","parentToolCallId":"call_9"}}"#,
        );
        assert_eq!(to_eng.len(), 1);
        if let Message::Notice { params, .. } = &to_eng[0] {
            assert_eq!(params["update"]["sessionUpdate"], "subagent_progress");
            assert_eq!(params["update"]["toolCallId"], "call_9");
        } else {
            panic!("expected subagent_progress notice");
        }

        // Empty select options auto-cancel instead of hanging pending_elicit.
        let (to_rpc, to_eng) = bridge.from_rpc(
            r#"{"type":"extension_ui_request","id":"u_empty","method":"select","title":"Empty","options":[]}"#,
        );
        assert!(to_eng.is_empty());
        assert_eq!(bridge.pending_elicit_count(), 0);
        assert!(to_rpc[0].contains(r#""id":"u_empty""#) && to_rpc[0].contains(r#""cancelled":true"#));

        // Non-dialog extension_ui_request (notify) emits session update via translate_event_to_acp.
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"extension_ui_request","id":"u_note","method":"notify","message":"Build finished","notifyType":"warning"}"#,
        );
        assert_eq!(to_eng.len(), 1);

        // Float and zero-cost stats parse in stats_to_chat_usage.
        assert_eq!(
            stats_to_chat_usage(&json!({"tokens": {"input": 100.0, "output": 50.0, "cacheRead": 25.0}, "cost": 0.0}), 200_000),
            Some(chat::Event::Usage {
                used: 175,
                size: 200_000,
                cost: Some(chat::Cost { amount: 0.0, currency: "USD".into() }),
            })
        );

        // resolve_omp_rpc_command preserves extra flags and handles --mode=rpc.
        assert_eq!(
            resolve_omp_rpc_command(&["omp".into(), "--model".into(), "sonnet".into()], true),
            Some(vec!["omp".into(), "--mode".into(), "rpc".into(), "--model".into(), "sonnet".into()])
        );
        assert_eq!(
            resolve_omp_rpc_command(&["omp".into(), "--mode=rpc".into()], false),
            Some(vec!["omp".into(), "--mode".into(), "rpc".into()])
        );
    }

    #[test]
    fn bridge_handles_steering_and_queue_updates() {
        let mut bridge = OmpRpcBridge::new();

        // Engine queuing during turn emits omp/follow_up -> follow_up RPC command.
        let (to_rpc, _) = bridge.from_engine(&notice("omp/follow_up", json!({"message": "next check tests"})));
        assert!(to_rpc[0].contains(r#""type":"follow_up""#) && to_rpc[0].contains(r#""message":"next check tests""#));

        // Engine unqueue emits omp/remove_queued_message -> remove_queued_message RPC command.
        let (to_rpc, _) = bridge.from_engine(&notice(
            "omp/remove_queued_message",
            json!({"message": "next check tests"}),
        ));
        assert!(to_rpc[0].contains(r#""type":"remove_queued_message""#) && to_rpc[0].contains(r#""message":"next check tests""#));

        // Engine Send Now emits omp/promote_queued_message -> promote_queued_message RPC command;
        // if promoted=false, fallback sends steer RPC command.
        let (to_rpc, _) = bridge.from_engine(&notice(
            "omp/promote_queued_message",
            json!({"message": "steer right now"}),
        ));
        assert!(to_rpc[0].contains(r#""type":"promote_queued_message""#) && to_rpc[0].contains(r#""message":"steer right now""#));
        let (to_rpc, _) = bridge.from_rpc(
            r#"{"id":"rpc_4","type":"response","command":"promote_queued_message","success":true,"data":{"promoted":false,"steering":["steer right now"],"followUp":[]}}"#,
        );
        assert_eq!(to_rpc.len(), 1);
        assert!(to_rpc[0].contains(r#""type":"steer""#) && to_rpc[0].contains(r#""message":"steer right now""#));

        // queue_update event from omp translates to session/update queue_update.
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"queue_update","steering":["do A"],"followUp":["do B"]}"#,
        );
        assert_eq!(to_eng.len(), 1);
        if let Message::Notice { params, .. } = &to_eng[0] {
            assert_eq!(params["update"]["sessionUpdate"], "queue_update");
            assert_eq!(params["update"]["steering"], json!(["do A"]));
            assert_eq!(params["update"]["followUp"], json!(["do B"]));
        } else {
            panic!("expected queue_update notice");
        }
    }

    #[test]
    fn bridge_handles_goal_lifecycle_and_updates() {
        let mut bridge = OmpRpcBridge::new();

        // /goal create translates to RpcCommand::Goal { op: Create }.
        let cmds = translate_prompt_text_to_rpc("/goal Make all tests pass", Vec::new(), false);
        assert_eq!(
            cmds,
            vec![RpcCommand::Goal {
                op: GoalOp::Create,
                objective: Some("Make all tests pass".into()),
                token_budget: None,
            }]
        );
        assert_eq!(
            translate_prompt_text_to_rpc("/goal pause", Vec::new(), false),
            vec![RpcCommand::Goal { op: GoalOp::Pause, objective: None, token_budget: None }]
        );

        // goal_updated event from omp translates to session/update goal_updated and chat::Event::Goal.
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"goal_updated","goal":{"id":"g-1","objective":"Make all tests pass","status":"active","tokensUsed":12400,"tokenBudget":50000,"timeUsedSeconds":75,"createdAt":1,"updatedAt":2}}"#,
        );
        assert_eq!(to_eng.len(), 1);
        if let Message::Notice { params, .. } = &to_eng[0] {
            assert_eq!(params["update"]["sessionUpdate"], "goal_updated");
            assert_eq!(params["update"]["goal"]["objective"], "Make all tests pass");
            assert_eq!(params["update"]["goal"]["tokens_used"], 12400);
            assert_eq!(params["update"]["goal"]["token_budget"], 50000);
        } else {
            panic!("expected goal_updated notice");
        }

        // Engine omp/goal notice sends goal RPC command.
        let (to_rpc, _) = bridge.from_engine(&notice("omp/goal", json!({"op": "pause"})));
        assert!(to_rpc[0].contains(r#""type":"goal""#) && to_rpc[0].contains(r#""op":"pause""#));

        // Engine omp/cancel_subagent and omp/steer_subagent send cancel_subagent and steer_subagent RPC commands.
        let (to_rpc, _) = bridge.from_engine(&notice("omp/cancel_subagent", json!({"subagentId": "sub-1"})));
        assert!(to_rpc[0].contains(r#""type":"cancel_subagent""#) && to_rpc[0].contains(r#""subagentId":"sub-1""#));
        let (to_rpc, _) = bridge.from_engine(&notice(
            "omp/steer_subagent",
            json!({"subagentId": "sub-1", "message": "focus on tests"}),
        ));
        assert!(to_rpc[0].contains(r#""type":"steer_subagent""#) && to_rpc[0].contains(r#""subagentId":"sub-1""#));
    }

    #[test]
    fn bridge_handles_compaction_update_and_context_usage() {
        let mut bridge = OmpRpcBridge::new();

        // auto_compaction_start -> compaction_update in_progress
        let (_, to_eng) = bridge.from_rpc(r#"{"type":"auto_compaction_start","reason":"threshold"}"#);
        assert_eq!(to_eng.len(), 1);
        if let Message::Notice { params, .. } = &to_eng[0] {
            assert_eq!(params["update"]["sessionUpdate"], "compaction_update");
            assert_eq!(params["update"]["status"], "in_progress");
        } else {
            panic!("expected compaction_update notice");
        }

        // auto_compaction_end -> compaction_update completed with tokensBefore and tokensAfter
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"auto_compaction_end","result":{"summary":"Sum","tokensBefore":41000,"tokensAfter":9000},"aborted":false,"willRetry":false}"#,
        );
        assert_eq!(to_eng.len(), 1);
        if let Message::Notice { params, .. } = &to_eng[0] {
            assert_eq!(params["update"]["sessionUpdate"], "compaction_update");
            assert_eq!(params["update"]["status"], "completed");
            assert_eq!(params["update"]["tokensBefore"], 41000);
            assert_eq!(params["update"]["tokensAfter"], 9000);
        } else {
            panic!("expected compaction_update completed notice");
        }
        assert_eq!(compact_tokens(41_000), "41k");
        assert_eq!(compact_tokens(9_000), "9k");

        // message_end with AssistantMessage.usage emits usage_update immediately
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"message_end","message":{"role":"assistant","usage":{"input":12000,"output":2400,"cacheRead":5600,"cacheWrite":0,"totalTokens":20000,"cost":{"total":0.042}}}}"#,
        );
        assert_eq!(to_eng.len(), 1);
        if let Message::Notice { params, .. } = &to_eng[0] {
            assert_eq!(params["update"]["sessionUpdate"], "usage_update");
            assert_eq!(params["update"]["used"], 20000);
            assert_eq!(params["update"]["size"], 200000);
        } else {
            panic!("expected usage_update notice");
        }
    }

    #[test]
    fn bridge_handles_ask_dialog_host_tools_uris_command_output_and_structured_errors() {
        let mut bridge = OmpRpcBridge::new();

        // ready event automatically sends set_ask_dialog(true), and then asks for the increment of each update (`set_event_filter`).
        // MENDED to the new fact: the pin said that one line was all that the bridge writes at ready.
        let (to_rpc, _) = bridge.from_rpc(r#"{"type":"ready","protocolVersion":2}"#);
        assert_eq!(to_rpc.len(), 2);
        assert!(to_rpc[0].contains(r#""type":"set_ask_dialog""#) && to_rpc[0].contains(r#""enabled":true"#));
        assert!(to_rpc[1].contains(r#""type":"set_event_filter""#) && to_rpc[1].contains(r#""messageUpdates":"delta""#));

        // extension_ui_request: ask translates to elicitation/create and maps answers back
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"extension_ui_request","id":"ask-1","method":"ask","questions":[{"id":"target","question":"Which target?","header":"Build target","options":[{"label":"release","description":"Optimized"},{"label":"debug","description":"Fast compile"}],"recommended":0}]}"#,
        );
        assert_eq!(to_eng.len(), 1);
        let elicit_id = match &to_eng[0] {
            Message::Request { id, method, params } => {
                assert_eq!(method, "elicitation/create");
                assert!(params["requestedSchema"]["properties"]["target"].is_object());
                assert!(params["requestedSchema"]["properties"]["target__other"].is_object());
                id.as_u64().unwrap()
            }
            other => panic!("expected elicitation/create request, got {other:?}"),
        };
        let (to_rpc, _) = bridge.from_engine(&reply(
            &Value::from(elicit_id),
            json!({"action": "accept", "content": {"target": "release"}}),
        ));
        assert_eq!(to_rpc.len(), 1);
        // fix187 t3: mended to the new fact. omp's `parseAskDialogResponse` takes an ARRAY of `{id, selectedOptions}`; the object keyed by id that this line
        // pinned before is what it threw at.
        assert!(to_rpc[0].contains(r#""type":"extension_ui_response""#) && to_rpc[0].contains(r#""answers":[{"id":"target","selectedOptions":["release"]}]"#));

        // extension_ui_request: cancel removes pending elicitation
        let _ = bridge.from_rpc(
            r#"{"type":"extension_ui_request","id":"ask-2","method":"confirm","title":"Confirm?","message":"Go?"}"#,
        );
        let _ = bridge.from_rpc(
            r#"{"type":"extension_ui_request","id":"cancel-2","method":"cancel","targetId":"ask-2"}"#,
        );
        assert!(bridge.pending_elicit.is_empty());

        // extension_ui_request: open_url and set_editor_text
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"extension_ui_request","id":"url-1","method":"open_url","url":"https://example.com/docs"}"#,
        );
        assert_eq!(to_eng.len(), 1);
        if let Message::Notice { params, .. } = &to_eng[0] {
            assert_eq!(params["update"]["sessionUpdate"], "open_url");
            assert_eq!(params["update"]["url"], "https://example.com/docs");
        } else {
            panic!("expected open_url notice");
        }

        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"extension_ui_request","id":"ed-1","method":"set_editor_text","text":"draft prompt text"}"#,
        );
        assert_eq!(to_eng.len(), 1);
        if let Message::Notice { params, .. } = &to_eng[0] {
            assert_eq!(params["update"]["sessionUpdate"], "set_editor_text");
            assert_eq!(params["update"]["text"], "draft prompt text");
        } else {
            panic!("expected set_editor_text notice");
        }

        // host_tool_call is explicitly refused with host_tool_result + error notice
        let (to_rpc, to_eng) = bridge.from_rpc(
            r#"{"type":"host_tool_call","id":"ht-1","toolName":"ide_open_diff","args":{"path":"a.rs"}}"#,
        );
        assert_eq!(to_rpc.len(), 1);
        assert!(to_rpc[0].contains(r#""type":"host_tool_result""#) && to_rpc[0].contains(r#""isError":true"#));
        assert_eq!(to_eng.len(), 1);

        // host_uri_request open replies with host_uri_result ok + open_url notice
        let (to_rpc, to_eng) = bridge.from_rpc(
            r#"{"type":"host_uri_request","id":"hu-1","action":"open","uri":"file:///tmp/a.rs"}"#,
        );
        assert_eq!(to_rpc.len(), 1);
        assert!(to_rpc[0].contains(r#""type":"host_uri_result""#) && to_rpc[0].contains(r#""opened":true"#));
        assert_eq!(to_eng.len(), 1);

        // command_output event and prompt response with agentInvoked: false
        let _ = bridge.from_engine(&request(
            10,
            "session/prompt",
            json!({"sessionId": "omp-rpc-1", "prompt": [{"type": "text", "text": "/ext-hello"}]}),
        ));
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"command_output","command":"ext-hello","text":"Extension hello output"}"#,
        );
        assert_eq!(to_eng.len(), 1);
        let (_, to_eng) = bridge.from_rpc(
            r#"{"id":"rpc_2","type":"response","command":"prompt","success":true,"data":{"agentInvoked":false}}"#,
        );
        assert_eq!(to_eng.len(), 1);
        assert!(matches!(&to_eng[0], Message::Response { id, result: Ok(val) } if id == &json!(10) && val["stopReason"] == "end_turn"));

        // Structured prompt_result error object
        let _ = bridge.from_engine(&request(
            11,
            "session/prompt",
            json!({"sessionId": "omp-rpc-1", "prompt": [{"type": "text", "text": "fail"}]}),
        ));
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"prompt_result","status":"error","error":{"message":"Overloaded","model":"claude-sonnet-4-5","httpStatus":529,"retryable":true}}"#,
        );
        assert_eq!(to_eng.len(), 1);
        match &to_eng[0] {
            Message::Response { result: Err(f), .. } => {
                assert_eq!(f.message, "Overloaded (claude-sonnet-4-5, HTTP 529, retryable)");
            }
            other => panic!("expected structured error response, got {other:?}"),
        }
    }

    #[test]
    fn v18_6_1_wire_alignment_config_sync_and_multi_question_ask() {
        // 1. Outbound wire shapes: set_subagent_subscription ("level": "events"|"off"),
        // set_auto_compaction, and get_branch_messages.
        let sub_on = serde_json::to_value(RpcCommand::SetSubagentSubscription { enabled: true }).unwrap();
        assert_eq!(sub_on, json!({"type": "set_subagent_subscription", "level": "events"}));
        let sub_off = serde_json::to_value(RpcCommand::SetSubagentSubscription { enabled: false }).unwrap();
        assert_eq!(sub_off, json!({"type": "set_subagent_subscription", "level": "off"}));
        assert_eq!(
            parse_command(r#"{"id":"r1","type":"set_subagent_subscription","level":"events"}"#)
                .unwrap()
                .command,
            RpcCommand::SetSubagentSubscription { enabled: true }
        );
        assert_eq!(
            parse_command(r#"{"id":"r2","type":"set_subagent_subscription","enabled":false}"#)
                .unwrap()
                .command,
            RpcCommand::SetSubagentSubscription { enabled: false }
        );

        let auto_compact = serde_json::to_value(RpcCommand::SetAutoCompact { enabled: true }).unwrap();
        assert_eq!(auto_compact, json!({"type": "set_auto_compaction", "enabled": true}));
        assert_eq!(RpcCommand::SetAutoCompact { enabled: true }.kind_name(), "set_auto_compaction");

        let branch_msgs = serde_json::to_value(RpcCommand::GetForkMessages).unwrap();
        assert_eq!(branch_msgs, json!({"type": "get_branch_messages"}));
        assert_eq!(RpcCommand::GetForkMessages.kind_name(), "get_branch_messages");

        // 2. build_config_options includes model and thinking with off & auto, and NO mode: omp's RPC has no Plan mode to switch (fix170).
        let models = vec![json!({
            "provider": "anthropic",
            "id": "claude-sonnet-4-5",
            "name": "Claude Sonnet 4.5",
            "reasoning": true
        })];
        let opts = build_config_options(
            "anthropic/claude-sonnet-4-5",
            &models,
            ThinkingLevel::Medium,
            &[ThinkingLevel::Off, ThinkingLevel::Low, ThinkingLevel::Medium, ThinkingLevel::High],
        );
        assert_eq!(opts.len(), 2);

        assert_eq!(opts[0]["id"], "model");
        assert_eq!(opts[0]["currentValue"], "anthropic/claude-sonnet-4-5");

        assert_eq!(opts[1]["id"], "thinking");
        assert_eq!(opts[1]["currentValue"], "medium");
        let thinking_vals: Vec<&str> = opts[1]["options"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|o| o.get("value").and_then(Value::as_str))
            .collect();
        assert_eq!(thinking_vals, vec!["off", "auto", "low", "medium", "high"]);

        // Non-reasoning model offers only off and auto.
        let non_reasoning_models = vec![json!({
            "provider": "openai",
            "id": "gpt-4o-mini",
            "name": "GPT-4o mini",
            "reasoning": false
        })];
        let nr_opts = build_config_options(
            "openai/gpt-4o-mini",
            &non_reasoning_models,
            ThinkingLevel::Off,
            &ThinkingLevel::ALL,
        );
        let nr_thinking_vals: Vec<&str> = nr_opts[1]["options"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|o| o.get("value").and_then(Value::as_str))
            .collect();
        assert_eq!(nr_thinking_vals, vec!["off", "auto"]);

        // 3. config_update, model_changed, thinking_level_changed, session_info_update, notice round-trips. An `activeMode` that a frame names
        // makes no Mode appear: omp's RPC has none to say, and a Mode that is not there cannot be switched (fix170).
        let mut bridge = OmpRpcBridge::new();
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"config_update","model":{"provider":"anthropic","id":"claude-opus-4-6","name":"Claude Opus 4.6","reasoning":true},"thinkingLevel":"auto","fastMode":true,"activeMode":"plan"}"#,
        );
        assert_eq!(bridge.model, "anthropic/claude-opus-4-6");
        assert_eq!(bridge.thinking.as_str(), "auto");
        assert_eq!(to_eng.len(), 1);
        match &to_eng[0] {
            Message::Notice { method, params } => {
                assert_eq!(method, "session/update");
                assert_eq!(params["update"]["sessionUpdate"], "config_option_update");
                let cfg = params["update"]["configOptions"].as_array().unwrap();
                assert_eq!(cfg.len(), 3);
                assert_eq!(cfg[0]["id"], "model");
                assert_eq!(cfg[0]["currentValue"], "anthropic/claude-opus-4-6");
                assert_eq!(cfg[1]["id"], "thinking");
                assert_eq!(cfg[1]["currentValue"], "auto");
                assert_eq!(cfg[2]["id"], "fast");
                assert_eq!(cfg[2]["currentValue"], true);
            }
            other => panic!("expected config_option_update notice, got {other:?}"),
        }

        // model_changed and thinking_level_changed emit config_option_update
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"model_changed","model":{"provider":"openai","id":"gpt-5","name":"GPT-5","reasoning":true}}"#,
        );
        assert_eq!(bridge.model, "openai/gpt-5");
        assert_eq!(to_eng.len(), 1);
        assert_eq!(
            match &to_eng[0] {
                Message::Notice { params, .. } => params["update"]["sessionUpdate"].as_str(),
                _ => None,
            },
            Some("config_option_update")
        );

        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"thinking_level_changed","configured":"high","resolved":"high"}"#,
        );
        assert_eq!(bridge.thinking, ThinkingLevel::High);
        assert_eq!(to_eng.len(), 1);

        // session_info_update and notice forward as session/update notifications
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"session_info_update","sessionId":"omp-s99","title":"Fix wire protocol"}"#,
        );
        assert_eq!(bridge.session_id, "omp-s99");
        assert_eq!(to_eng.len(), 1);
        if let Message::Notice { params, .. } = &to_eng[0] {
            assert_eq!(params["update"]["sessionUpdate"], "session_info_update");
            assert_eq!(params["update"]["title"], "Fix wire protocol");
        } else {
            panic!("expected session_info_update notice");
        }

        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"notice","level":"warning","message":"Rate limit approaching","source":"provider"}"#,
        );
        assert_eq!(to_eng.len(), 1);
        if let Message::Notice { params, .. } = &to_eng[0] {
            assert_eq!(params["update"]["sessionUpdate"], "notice");
            assert_eq!(params["update"]["level"], "warning");
            assert_eq!(params["update"]["message"], "Rate limit approaching");
        } else {
            panic!("expected notice session/update");
        }

        // session/set_config_option for mode sends omp nothing and says why; for fast it sends omp's own `set_fast_mode`, never a `/fast` prompt (fix170)
        let (to_rpc, to_eng) = bridge.from_engine(&request(
            30,
            "session/set_config_option",
            json!({"sessionId": "omp-s99", "configId": "mode", "value": "default"}),
        ));
        assert!(to_rpc.is_empty(), "{to_rpc:?}");
        assert!(matches!(&to_eng[..], [Message::Response { result: Err(failure), .. }] if failure.message == PLAN_IS_IN_ITS_OWN_SCREEN), "{to_eng:?}");

        let (to_rpc, _) = bridge.from_engine(&request(
            31,
            "session/set_config_option",
            json!({"sessionId": "omp-s99", "configId": "fast", "value": "false"}),
        ));
        assert_eq!(to_rpc.len(), 1);
        assert!(to_rpc[0].contains(r#""type":"set_fast_mode""#) && to_rpc[0].contains(r#""enabled":false"#) && !to_rpc[0].contains("prompt"), "{to_rpc:?}");

        // 4. 2-question ExtensionUiRequest::Ask -> elicitation/create (q0, q0__other, q1, q1__other) -> extension_ui_response round-trip.
        let (_, to_eng) = bridge.from_rpc(
            r#"{"type":"extension_ui_request","id":"ask-multi-1","method":"ask","questions":[{"id":"target","question":"Which target?","header":"Target","options":[{"label":"release","description":"Optimized"},{"label":"debug","description":"Fast"}],"recommended":0},{"id":"features","question":"Which features?","multi":true,"options":[{"label":"gui"},{"label":"offscreen"}]}]}"#,
        );
        assert_eq!(to_eng.len(), 1);
        let elicit_id = match &to_eng[0] {
            Message::Request { id, method, params } => {
                assert_eq!(method, "elicitation/create");
                let props = &params["requestedSchema"]["properties"];
                assert!(props["q0"].is_object(), "expected q0 in {props}");
                assert!(props["q0__other"].is_object(), "expected q0__other in {props}");
                assert!(props["q1"].is_object(), "expected q1 in {props}");
                assert!(props["q1__other"].is_object(), "expected q1__other in {props}");
                let form = elicit::form_of(params).expect("2-question form parses via elicit::form_of");
                assert_eq!(form.fields.len(), 2);
                id.as_u64().unwrap()
            }
            other => panic!("expected elicitation/create request, got {other:?}"),
        };
        let (to_rpc, _) = bridge.from_engine(&reply(
            &Value::from(elicit_id),
            json!({
                "action": "accept",
                "content": {
                    "q0": "release",
                    "q1": ["gui", "offscreen"],
                    "q1__other": "custom-feat"
                }
            }),
        ));
        assert_eq!(to_rpc.len(), 1);
        let resp_val: Value = serde_json::from_str(&to_rpc[0]).unwrap();
        assert_eq!(resp_val["type"], "extension_ui_response");
        assert_eq!(resp_val["id"], "ask-multi-1");
        // fix187 t3: mended to the new fact. omp reads ONE array of answers in the order of the questions, each `{id, selectedOptions, customInput?}`; the
        // `questions` list with `selected` and `customText` that this line pinned before is not read by omp at all.
        assert_eq!(
            resp_val["answers"],
            json!([{"id": "target", "selectedOptions": ["release"]}, {"id": "features", "selectedOptions": ["gui", "offscreen"], "customInput": "custom-feat"}])
        );
        assert!(resp_val.get("questions").is_none(), "{resp_val}");
    }

    #[test]
    fn omp_model_config_reads_roles_and_presets_and_updates_roles_atomically() {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
        let dir = std::env::temp_dir().join(format!(
            "cursio-omp-model-cfg-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.yml");
        let initial = "\
# user omp config
theme: dark
modelRoles:
  default: anthropic/claude-sonnet-4-5
  smol: anthropic/claude-haiku-4-5
  slow: openai/gpt-5.3-codex
  plan: anthropic/claude-opus-4-6
  commit: anthropic/claude-haiku-4-5
modelPresets:
  fast:
    default: anthropic/claude-sonnet-4-5
    smol: anthropic/claude-haiku-4-5
    slow: openai/gpt-5.3-codex
    plan: anthropic/claude-opus-4-6
  deep:
    default: anthropic/claude-opus-4-6:high
    smol: anthropic/claude-sonnet-4-5
    slow: openai/gpt-5.3-codex:xhigh
    plan: anthropic/claude-opus-4-6:high
";
        std::fs::write(&cfg_path, initial).unwrap();

        let cfg = OmpModelConfig::load_from_dir(&dir);
        assert_eq!(cfg.roles.get("default").map(String::as_str), Some("anthropic/claude-sonnet-4-5"));
        assert_eq!(cfg.roles.get("smol").map(String::as_str), Some("anthropic/claude-haiku-4-5"));
        assert_eq!(cfg.roles.get("slow").map(String::as_str), Some("openai/gpt-5.3-codex"));
        assert_eq!(cfg.roles.get("plan").map(String::as_str), Some("anthropic/claude-opus-4-6"));
        assert_eq!(cfg.roles.get("commit").map(String::as_str), Some("anthropic/claude-haiku-4-5"));
        assert_eq!(cfg.presets.len(), 2);
        assert_eq!(cfg.presets[0].name, "fast");
        assert_eq!(cfg.presets[1].name, "deep");
        assert_eq!(cfg.active_preset(Some("anthropic/claude-sonnet-4-5")), Some("fast"));

        // Apply the "deep" preset atomically and check that config.yml updated modelRoles while keeping theme and modelPresets.
        let applied = OmpModelConfig::apply_preset_in_dir(&dir, "deep").unwrap().expect("deep preset exists");
        assert_eq!(applied.default_model(), Some("anthropic/claude-opus-4-6:high"));
        let after_preset = OmpModelConfig::load_from_dir(&dir);
        assert_eq!(after_preset.roles.get("default").map(String::as_str), Some("anthropic/claude-opus-4-6:high"));
        assert_eq!(after_preset.roles.get("smol").map(String::as_str), Some("anthropic/claude-sonnet-4-5"));
        assert_eq!(after_preset.roles.get("slow").map(String::as_str), Some("openai/gpt-5.3-codex:xhigh"));
        assert_eq!(after_preset.roles.get("plan").map(String::as_str), Some("anthropic/claude-opus-4-6:high"));
        assert_eq!(after_preset.roles.get("commit").map(String::as_str), Some("anthropic/claude-haiku-4-5"));
        assert_eq!(after_preset.presets.len(), 2);
        assert_eq!(after_preset.active_preset(None), Some("deep"));

        // Update individual roles via set_role_in_dir.
        let after_smol = OmpModelConfig::set_role_in_dir(&dir, "smol", "openai/gpt-5.4-mini").unwrap();
        assert_eq!(after_smol.roles.get("smol").map(String::as_str), Some("openai/gpt-5.4-mini"));
        assert_eq!(after_smol.presets.len(), 2);
        let raw = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(raw.contains("theme: dark"), "preserved unrelated keys: {raw}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn truncating_to_user_turn_k_sends_get_branch_messages_then_branch_with_kth_entry_id() {
        let mut bridge = OmpRpcBridge::new();
        let line = notice("omp/branch", json!({"userTurnIndex": 1}));
        let (to_rpc, to_engine) = bridge.from_engine(&line);
        assert!(to_engine.is_empty());
        assert_eq!(to_rpc.len(), 1, "expected get_branch_messages: {to_rpc:?}");
        let cmd_val: Value = serde_json::from_str(&to_rpc[0]).unwrap();
        assert_eq!(cmd_val["type"], "get_branch_messages");
        let req_id = cmd_val["id"].as_str().unwrap().to_string();

        // A prompt arriving while get_branch_messages is in flight must wait until branch is sent first.
        let prompt_line = request(
            77,
            "session/prompt",
            json!({"sessionId": "omp-rpc-1", "prompt": [{"type": "text", "text": "edited second turn"}]}),
        );
        let (prompt_rpc, _) = bridge.from_engine(&prompt_line);
        assert!(prompt_rpc.is_empty(), "prompt must wait for branch to be sent first: {prompt_rpc:?}");

        let resp_line = serde_json::to_string(&json!({
            "id": req_id,
            "type": "response",
            "command": "get_branch_messages",
            "success": true,
            "data": {
                "messages": [
                    {"entryId": "entry-turn-0", "text": "first turn"},
                    {"entryId": "entry-turn-1", "text": "second turn"},
                    {"entryId": "entry-turn-2", "text": "third turn"},
                ]
            }
        }))
        .unwrap();
        let (after_resp_rpc, _) = bridge.from_rpc(&resp_line);
        assert_eq!(after_resp_rpc.len(), 2, "expected branch followed by deferred prompt: {after_resp_rpc:?}");
        let branch_val: Value = serde_json::from_str(&after_resp_rpc[0]).unwrap();
        assert_eq!(branch_val["type"], "branch");
        assert_eq!(branch_val["entryId"], "entry-turn-1");
        let deferred_val: Value = serde_json::from_str(&after_resp_rpc[1]).unwrap();
        assert_eq!(deferred_val["type"], "prompt");
        assert_eq!(deferred_val["message"], "edited second turn");
    }

    #[cfg(unix)]
    #[test]
    fn cursio_mcp_servers_become_set_host_tools_and_execute_host_tool_calls() {
        let dir = std::env::temp_dir().join(format!(
            "cursio-omp-host-tools-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let fake_cursio = crate::testkit::stage::executable(
            &dir.join("fake-cursio.sh"),
            "#!/bin/sh\nif [ \"$1\" = \"ps\" ]; then\n  printf '[{\"id\":42,\"name\":\"worker\",\"cwd\":\"/tmp\"}]\\n'\n  exit 0\nfi\nprintf '{\"ok\":true}\\n'\n",
        );

        let mut bridge = OmpRpcBridge::new();
        let new_req = request(
            2,
            "session/new",
            json!({
                "cwd": "/tmp",
                "mcpServers": [{
                    "name": "cursio",
                    "command": fake_cursio.to_string_lossy(),
                    "args": ["mcp", "--tools", "panes"],
                    "env": [{"name": "CURSIO_PANE", "value": "7"}]
                }]
            }),
        );
        let (to_rpc, to_eng) = bridge.from_engine(&new_req);
        assert!(to_eng.is_empty());
        assert_eq!(to_rpc.len(), 2, "expected set_host_tools + get_state: {to_rpc:?}");
        let set_tools_val: Value = serde_json::from_str(&to_rpc[0]).unwrap();
        assert_eq!(set_tools_val["type"], "set_host_tools");
        let tools_arr = set_tools_val["tools"].as_array().expect("tools array");
        assert!(!tools_arr.is_empty(), "expected Cursio MCP tools to be registered");
        assert!(
            tools_arr.iter().any(|t| t["name"] == "pane_list" && t["parameters"]["type"] == "object"),
            "expected pane_list tool in set_host_tools: {tools_arr:?}"
        );
        assert!(
            tools_arr.iter().any(|t| t["name"] == "pane_send"),
            "expected pane_send tool in --tools panes set_host_tools"
        );
        let get_state_val: Value = serde_json::from_str(&to_rpc[1]).unwrap();
        assert_eq!(get_state_val["type"], "get_state");

        // Calling pane_list via host_tool_call executes in-process against Cursio's MCP server
        // and returns host_tool_result without any error notice to the Engine.
        let (call_rpc, call_eng) = bridge.from_rpc(
            r#"{"type":"host_tool_call","id":"ht-call-1","toolCallId":"call_1","toolName":"pane_list","arguments":{}}"#,
        );
        assert!(call_eng.is_empty(), "registered host_tool_call must not emit refusal notice: {call_eng:?}");
        assert_eq!(call_rpc.len(), 1);
        let res_val: Value = serde_json::from_str(&call_rpc[0]).unwrap();
        assert_eq!(res_val["type"], "host_tool_result");
        assert_eq!(res_val["id"], "ht-call-1");
        assert!(res_val.get("isError").is_none(), "expected non-error host_tool_result: {res_val}");
        let text = res_val["result"]["content"][0]["text"].as_str().unwrap_or_default();
        assert!(text.contains("\"worker\""), "expected fake-cursio ps output in host_tool_result: {text}");

        // Self-pane guard (CURSIO_PANE=7) is preserved when omp calls pane_send on pane 7.
        let (self_rpc, self_eng) = bridge.from_rpc(
            r#"{"type":"host_tool_call","id":"ht-call-2","toolCallId":"call_2","toolName":"pane_send","arguments":{"pane":"7","text":"hi"}}"#,
        );
        assert!(self_eng.is_empty());
        assert_eq!(self_rpc.len(), 1);
        let self_val: Value = serde_json::from_str(&self_rpc[0]).unwrap();
        assert_eq!(self_val["type"], "host_tool_result");
        assert_eq!(self_val["id"], "ht-call-2");
        assert_eq!(self_val["isError"], true);
        let err_text = self_val["result"]["content"][0]["text"].as_str().unwrap_or_default();
        assert!(
            err_text.contains("pane 7 is the pane you are running in"),
            "expected self-pane refusal: {err_text}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_auto_compact_cancel_subagent_and_todo_write_phases_roundtrip_on_rpc_wire() {
        // 1. SetAutoCompact serializes `"enabled"` and deserializes both `"enabled"` and `"value"`.
        let cmd_json = serde_json::to_value(&RpcCommand::SetAutoCompact { enabled: true }).unwrap();
        assert_eq!(cmd_json, json!({"type": "set_auto_compaction", "enabled": true}));
        assert_eq!(
            parse_command(r#"{"id":"r1","type":"set_auto_compaction","enabled":false}"#)
                .map(|f| f.command),
            Some(RpcCommand::SetAutoCompact { enabled: false })
        );
        assert_eq!(
            parse_command(r#"{"id":"r2","type":"set_auto_compact","value":true}"#)
                .map(|f| f.command),
            Some(RpcCommand::SetAutoCompact { enabled: true })
        );

        // 2. omp/cancel_subagent (and omp/cancel_job) sends cancel_subagent with subagentId.
        let mut bridge = OmpRpcBridge::new();
        let (to_rpc, _) = bridge.from_engine(&notice("omp/cancel_subagent", json!({"subagentId": "sub-1"})));
        assert_eq!(to_rpc.len(), 1);
        let cancel_val: Value = serde_json::from_str(&to_rpc[0]).unwrap();
        assert_eq!(cancel_val["type"], "cancel_subagent");
        assert_eq!(cancel_val["subagentId"], "sub-1");

        let (to_rpc2, _) = bridge.from_engine(&notice("omp/cancel_job", json!({"jobId": "sub-2"})));
        assert_eq!(to_rpc2.len(), 1);
        let cancel_val2: Value = serde_json::from_str(&to_rpc2[0]).unwrap();
        assert_eq!(cancel_val2["type"], "cancel_subagent");
        assert_eq!(cancel_val2["subagentId"], "sub-2");

        // 3. todo_write with top-level phases[].tasks[] in args and result updates both todo_state and plan.
        let start_ev = RpcEvent::ToolExecutionStart {
            tool_call_id: "tc_todo_1".to_string(),
            tool_name: "todo_write".to_string(),
            args: json!({
                "phases": [
                    {
                        "name": "Phase 1",
                        "tasks": [
                            {"content": "Wire host tools", "status": "completed"},
                            {"content": "Flip default to rpc", "status": "in_progress"}
                        ]
                    }
                ]
            }),
            intent: None,
        };
        let start_notices = translate_event_to_acp("s1", &start_ev, 100);
        assert!(
            start_notices.iter().any(|m| matches!(m, Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "todo_state")),
            "expected todo_state notice from todo_write ToolExecutionStart: {start_notices:?}"
        );
        assert!(
            start_notices.iter().any(|m| matches!(m, Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "plan")),
            "expected plan notice from todo_write ToolExecutionStart: {start_notices:?}"
        );
        let start_chat = translate_event_to_chat(&start_ev, 100);
        assert!(
            start_chat.iter().any(|e| matches!(e, chat::Event::Todos { phases } if phases.len() == 1 && phases[0].tasks.len() == 2)),
            "expected chat::Event::Todos from todo_write ToolExecutionStart: {start_chat:?}"
        );

        let end_ev = RpcEvent::ToolExecutionEnd {
            tool_call_id: "tc_todo_1".to_string(),
            tool_name: "todo_write".to_string(),
            result: json!({
                "phases": [
                    {
                        "name": "Phase 1",
                        "tasks": [
                            {"content": "Wire host tools", "status": "completed"},
                            {"content": "Flip default to rpc", "status": "completed"}
                        ]
                    }
                ]
            }),
            is_error: false,
        };
        let end_notices = translate_event_to_acp("s1", &end_ev, 100);
        assert!(
            end_notices.iter().any(|m| matches!(m, Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "todo_state")),
            "expected todo_state notice from todo_write ToolExecutionEnd with top-level phases: {end_notices:?}"
        );
        assert!(
            end_notices.iter().any(|m| matches!(m, Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "plan")),
            "expected plan notice from todo_write ToolExecutionEnd with top-level phases: {end_notices:?}"
        );
    }

    #[test]
    fn omp_rpc_falls_back_to_omp_acp_once_when_ended_before_first_session_answer() {
        let cmd = resolve_omp_rpc_command(&["omp".to_string()], false).expect("omp resolves to --mode rpc");
        assert_eq!(cmd, vec!["omp".to_string(), "--mode".to_string(), "rpc".to_string()]);
        let acp_cmd = fallback_omp_acp_command(&cmd).expect("fallback to omp acp");
        assert_eq!(acp_cmd, vec!["omp".to_string(), "acp".to_string()]);

        let opts = Options {
            command: cmd,
            cwd: PathBuf::from("/work/project"),
            approve: Approve::Ask,
            prompt: None,
            once: false,
            auth: None,
            name: Some("omp".into()),
            thoughts: false,
            interactive: false,
            color: false,
            width: 80,
            chat: true,
            resume: None,
            fork: None,
            fork_at: None,
            side: None,
            list: false,
            tools: crate::config::ChatTools::None,
            mcp_servers: Vec::new(),
            checkpoints: None,
            omp_rpc: true,
            client_terminal: false,
            start_factor: 1,
            unspoken: false,
        };
        let mut engine = Engine::new(opts);
        let start_outs = engine.on(Ev::Start, Duration::ZERO);
        assert!(engine.before_session());
        assert!(start_outs.iter().any(|o| matches!(o, Out::Chat(chat::Event::Rewindable { can: true }))));

        // Person queues a message while the thread is still starting.
        let _ = engine.on(Ev::Said("list files".to_string()), Duration::from_millis(10));

        // `omp --mode rpc` exits before answering its first session request (`get_state`).
        let mut fallback_outs = engine.fallback_to_omp_acp(acp_cmd);
        assert!(fallback_outs.iter().any(|o| matches!(o, Out::Chat(chat::Event::Rewindable { can: false }))));
        assert!(fallback_outs.iter().any(|o| matches!(o, Out::Chat(chat::Event::Steerable { can: false }))));

        // Drive the `omp acp` handshake (`initialize` -> `session/new`) and verify the quiet fallback note
        // is emitted right after `Hello { ready: true }` and the queued message starts a turn.
        let init_req = fallback_outs
            .drain(..)
            .find_map(|o| match o {
                Out::Agent(line) => Some(line),
                _ => None,
            })
            .expect("initialize request on fallback");
        let init_msg = parse(&init_req).expect("parse initialize");
        let Message::Request { id: init_id, method, .. } = init_msg else {
            panic!("expected Request, got {init_msg:?}");
        };
        assert_eq!(method, "initialize");

        let init_outs = engine.on(
            Ev::Agent(Message::Response {
                id: init_id,
                result: Ok(json!({
                    "protocolVersion": PROTOCOL,
                    "agentCapabilities": {"loadSession": true}
                })),
            }),
            Duration::from_millis(20),
        );
        let sess_req = init_outs
            .into_iter()
            .find_map(|o| match o {
                Out::Agent(line) => Some(line),
                _ => None,
            })
            .expect("session/new request on fallback");
        let sess_msg = parse(&sess_req).expect("parse session/new");
        let Message::Request { id: sess_id, method, .. } = sess_msg else {
            panic!("expected Request, got {sess_msg:?}");
        };
        assert_eq!(method, "session/new");

        let ready_outs = engine.on(
            Ev::Agent(Message::Response {
                id: sess_id,
                result: Ok(json!({"sessionId": "acp-sess-1"})),
            }),
            Duration::from_millis(30),
        );
        assert!(!engine.before_session());
        let mut saw_ready = false;
        let mut saw_note_after_ready = false;
        for out in &ready_outs {
            if let Out::Chat(chat::Event::Hello { ready: true, .. }) = out {
                saw_ready = true;
            } else if let Out::Chat(chat::Event::Note { text, bad: false }) = out
                // fix125: the note says it in plain words now (no `--mode rpc`, which a person has never typed).
                && text == "omp ended before it answered. This Thread starts it again with omp acp."
            {
                assert!(saw_ready, "fallback note must be emitted after Hello {{ ready: true }}");
                saw_note_after_ready = true;
            }
        }
        assert!(saw_note_after_ready, "expected quiet fallback note in {ready_outs:?}");
        assert!(
            ready_outs.iter().any(|o| matches!(o, Out::Agent(line) if line.contains("session/prompt") && line.contains("list files"))),
            "queued user message should be sent once omp acp session is ready: {ready_outs:?}"
        );
    }
}
