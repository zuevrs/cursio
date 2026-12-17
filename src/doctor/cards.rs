//! `cursio doctor --agents`: what the CARD of each agent says, as data (`fix126_agent_canary`, c1), and `cursio doctor --session`: what the
//! window would preview from one session file (c5).
//!
//! Everything Cursio knows of an agent is written in its card (`src/vendors/*.rs`) and is proved against a stand-in that was written from the
//! agent's documents or from one look. When the agent updates, the stand-in still passes and the real one has changed. The canary
//! (a check that is run by hand, outside the tests) asks each real agent the questions that cost no tokens and sets the answers beside this document, so what it
//! compares with must come out of the binary, never from a copy that goes stale.
//!
//! Both are read only and print no path of the person's, no key and nothing of the environment. The document of the cards is the same on
//! every computer that runs the same build; `--session` prints counts of rows and no text of them. What is of THIS computer (how each agent stands here) is
//! `health.rs`, laid beside the document and never in it.

use crate::sessions::{Product, tail};
use crate::vendors::effort_look::{Handle, Show};
use crate::vendors::own_log::OwnLog;
use crate::vendors::power::Level;
use crate::vendors::side::Held;
use crate::vendors::wake::Wake;
use crate::vendors::{AgentRoute, ToolsDoor, VendorId, VendorSpec};
use serde_json::{Value, json};
use std::path::PathBuf;

/// The version of the shape of the document: a key that goes, or changes what it means, is a new number.
pub const SCHEMA: u32 = 1;

/// What a press of Send now on a message that waits does with the setting as it begins (`queue_send_now = "interrupt"`, Stop and send): the turn is stopped and the message goes
/// first, whichever agent it is, because the stop is Cursio's own and no card is asked. The card's way is only what the other choice, `Steer`, does.
const SEND_NOW_PRESS: &str = "stops the turn and sends the message";

/// The methods of `VendorAcpQuirks` that each card overrides, which is what "its quirks are on" means: the trait has a default for each
/// method and no way to ask which ones a card replaced. `cards_tests` reads the source of every card and fails when a card overrides a
/// method that is not named here, or the other way round, so this table cannot go stale unseen.
const QUIRKS: [(VendorId, &[&str]); 13] = [
    // Mended to the new fact (build226): `warm_initialize` is how long the adapter takes to answer `initialize`, written only on the cards whose
    // adapters are slow enough to be held ahead of a switch to a Thread (Claude Code here, OpenCode, Cursor Agent and Hermes Agent below).
    // Mended to the new fact (b2387): `hidden_commands` names the twelve commands that Claude Code's adapter advertises and its own screen hides; the `/` menu leaves them out.
    (
        VendorId::Claude,
        &[
            "steer_into_turn_request",
            "steer_moves_command_to_background",
            "one_off_session_meta",
            // Mended to the new fact: `one_off_text_only_meta` is what the same one-off session asks of Claude Code's adapter when it is asked as text only (no tool server, and no settings unless they are kept); it is asked only behind a switch that is off.
            "one_off_text_only_meta",
            "stop_leaves_commands_note",
            "stop_ends_commands",
            "native_program",
            "says_subagents",
            "allowance_of",
            "failure_cause",
            "wants_plan_document",
            "idle_compaction_is_work",
            "warm_initialize",
            "hidden_commands",
            // Mended to the new fact: `starts_own_turns` says that the adapter, which names `backgroundSubagents` back, answers the prompt at the turn's result while a helper goes on in the
            // background, and follows what it says after with a turn of its own.
            "starts_own_turns",
            // Mended to the new fact (`pack_adapter_first_start_offline_1203`): the card says whether the person's own program stands in the place of the adapter's copy and how the adapter is told.
            "own_program",
            // Mended to the new fact: `helper_asks` says which asks in words (stop, steer) the panel of one of its helpers offers; the card is the one place that says so.
            "helper_asks",
            // Mended to the new fact: `result_without_marks` takes the tags that Claude Code wraps the message of a failed call in out of the words of the row.
            "result_without_marks",
            // Mended to the new fact: `mode_entered_by` says which call asks to go INTO a mode (`EnterPlanMode`, into `plan`), the one the Thread may answer for the person where they said so.
            "mode_entered_by",
        ],
    ),
    (VendorId::Codex, &["steer_turn_request", "stop_leaves_commands_note", "native_program", "waits_for_person", "question_tool_in_one_mode", "failure_cause", "wants_plan_document", "stop_leaves_commands", "stop_ends_commands", "failure_in_answer", "own_program", "learn_vendor_commands", "typed_as_words", "helper_asks", "review_of", "says_terminal_output_delta", "helper_over_by", "task_end_ends_its_call"]),
    (
        VendorId::Omp,
        &[
            "is_signed_out_error",
            "failure_cause",
            "normalize_shell_output",
            "learn_vendor_settings",
            "learn_vendor_commands",
            "change_vendor_setting",
            "try_slash_command",
            "promote_queued_notice",
            "follow_up_notice",
            "default_mode_note",
            "effort_levels_note",
            "unworded_events",
            "text_only_failure_words",
            "old_value_in_change_answer",
        ],
    ),
    (
        VendorId::Pi,
        // `silent_start_note` left this list when pi's words became a row of its card's `known_bad` (fix164, A3): the quirk said them for every pi.
        &["permission_ask_shape", "pre_turn_notify", "should_retry_without_mcp_servers", "modes_repeat_thinking", "adapter_line", "startup_info"],
    ),
    // Mended to the new fact (fix471): `warm_on_screen` says that the adapter is held from the moment the agent's own screen is up; OpenCode and Cursor Agent say it.
    // Mended to the new fact (the measurement of 2026-11-25): Cursor Agent's card now gives `warm_initialize` too (1.31 s), the time that makes holding its adapter worth it.
    // Mended to the new fact: `result_without_marks` is the unified program's `<subagent_meta>` and `<subagent_result>` blocks after a helper's answer, which the card of the call leaves out.
    // Mended to the new fact: `model_windows` and `context_reading` are how the unified program's context is shown, since it says no `usage_update`: the window of each model from `session/new`, and the tokens of the answer that ends a turn.
    // Mended to the new fact: `asks_by_itself` says that the unified program asks its own questions (its card of a question is read by `handle_custom_rpc`), so a Thread of it is given none of Cursio's, and
    // `compaction_without_frames` says that its `/compact` is a turn that sends no word of what it does, so the Thread puts the live line and says the end as one note.
    // Mended to the new fact: `live_user_words_are_ours_only`, `scheduled_task_note` and `is_scheduled_turn` say that a fire of the unified program's `/loop` reads as Grok's does (its words in the voice of the person
    // are one quiet note, and the helper that runs a fire has no row), and `handle_custom_rpc` also reads the notice of a fire.
    // `starts_own_turns` says that the unified program wakes the agent with a turn of its own when a helper that went on by itself has ended (its notice says `will_wake`), and the Thread follows that turn.
    // `reword_call`, `read_result_without_numbers` and the second half of `result_without_marks` say that the unified program words a call of a tool of a server, a read and the end of such a call as Grok's does.
    (VendorId::Cursor, &["handle_custom_rpc", "failure_in_answer", "start_failed_for_services", "kindless_title_words", "warm_on_screen", "warm_initialize", "extract_task_subagent", "result_without_marks", "model_windows", "context_reading", "helper_stop", "helper_asks", "asks_by_itself", "compaction_without_frames", "live_user_words_are_ours_only", "scheduled_task_note", "is_scheduled_turn", "starts_own_turns", "reword_call", "read_result_without_numbers"]),
    // Mended to the new fact: `starts_own_turns` says that the 2 line begins turns of its own that no prompt of ours opened (a helper's report, a queued message) and the Thread follows them.
    // Mended to the new fact: `asks_by_itself` says that the 2 line puts its questions with `elicitation/create`, which the Thread shows as its card, so it is given no question tool of ours.
    // Mended to the new fact: `read_result_without_numbers` is OpenCode 2's header and numbered lines of a read (`1: alpha`), of which the row of the call keeps the lines of the file.
    // Mended to the new fact: `provider_retry` is OpenCode 2's own wait before it asks its provider again, which the working line says.
    // Mended to the new fact: `reword_call` says a step that a helper made by what it did (`Read README.md first line: read` becomes the file it read), where OpenCode titles it by the helper's own title.
    // Mended to the new fact (the real wire of `opencode_helpers`): `helper_frame` holds the call that launches a helper at work while the helper runs, and `holds_helpers_by_turn` says that the roster keeps that helper at work through the turn after the one that launched it.
    // Mended to the new fact: `own_programs` names `opencode-pty`, the manager of the terminals of OpenCode's commands, as the agent's own machinery and no leaving of a command (SEEN on a real run).
    // Mended to the new fact: the card gives the sentence of its provider's free-limit refusal as it stands (`provider_refusal`).
    // Mended to the new fact: `normalize_shell_output` is the 1 line's `(no output)` and the note in `<shell_metadata>` tags that its shell tool puts after a command that it stopped at the limit, which the row says as what the command printed.
    (VendorId::OpenCode, &["steer_into_turn_request", "starts_own_turns", "asks_by_itself", "read_result_without_numbers", "provider_retry", "extract_task_subagent", "reword_call", "silent_start_note", "own_log", "own_programs", "warm_initialize", "warm_on_screen", "failure_in_answer", "helper_frame", "holds_helpers_by_turn", "provider_refusal", "normalize_shell_output"]),
    // Gemini CLI's card says the two words that it writes in the replay of a saved session and nobody typed (b4736, moved here from the transcript): its own context and the placeholder of the answer of a tool.
    // Mended to the new fact (b5380): Gemini CLI words a tool of a server as `TOOL (SERVER MCP Server)`, and the card says it the way the window reads it (`reword_call`).
    // Gemini CLI tells a change of its mode as a message of its own (`[MODE_UPDATE] plan`) and no `current_mode_update`: the card says the one word of it, and the engine says the mode where a mode is said.
    // Mended to the new fact: `helper_frame` names a call by the tool that its id says where the frame has no title, and the call that hands work to a helper (`invoke_agent`) as that tool.
    // Mended to the new fact: `is_own_question_call` says of the id of a call that it is Gemini CLI's ask to be let call Cursio's own question tool, which the Thread lets go once with no card of its own.
    // Mended to the new fact: `result_without_marks` is the wrapper (`MCP tool 'NAME' reported tool error ... with response: [...]`) that Gemini CLI puts round the error of a tool of a server, of which the row says the one line that the error holds.
    // Mended to the new fact: `background_command` says that a result that begins `Command moved to background (PID: N)` is a command that goes on after its call, and the Thread keeps it as a task of the session.
    // Mended to the new fact (the real run of 2026-12-09 in plan mode): `plan_file_of_approval` names the file that Gemini CLI's `exit_plan_mode` asks about in its title, and the Thread draws the plan that the session wrote there.
    // Mended to the new fact: `replayed_call` gives the call that a loaded session tells by its tool's display name alone (`ReadFile`, `Shell`, `WriteFile`) the file, the command and the printed words that the chat file of the session keeps for it, so the loaded row is the live one.
    // Mended to the new fact: `plain_link_address` says that Gemini CLI opens the address of an attached file as the path after `file://` as it stands, so the address it is given is the path and not the escaped spelling.
    (VendorId::Gemini, &["is_replay_preamble", "is_replay_tool_answer", "reword_call", "mode_said_in_words", "helper_frame", "is_own_question_call", "result_without_marks", "background_command", "plan_file_of_approval", "replayed_call", "plain_link_address"]),
    // Grok calls a tool of a server through its own `use_tool` and the card says it the way the window reads it (b5380); a read gives back the number of its first line, which the card leaves out (b5361).
    // Mended to the new fact: Grok asks its questions with a request of its own (`_x.ai/ask_user_question`), which the card reads as a form (`handle_custom_rpc`) and whose answer it words the way Grok reads it (`form_reply`).
    // Grok tells its own prompts as the person's message (the plan writer of `/goal`, the fires of `/loop`, a helper's prompt): the card says that only what this window sent is the person's in a live session, and words the fire of a scheduled task as one note.
    // Mended to the new fact: `helper_frame` takes the line of bookkeeping that Grok puts under a helper's words out of the end of the helper's call.
    // Mended to the new fact (T26, 1.0.89): `starts_own_turns` says that a fire of its `/loop` comes with no prompt of ours open, and the Thread follows it as a turn of its own, Working with its Stop.
    // Mended to the new fact: `result_without_marks` says the result of a call of a tool of a server where Grok keeps it (`rawOutput.output.OkayOutput`), as the content that every agent's result is, so the row says it and not nothing,
    // and the message of a call of `use_tool` that failed without the line `Tool `NAME` failed via `use_tool`:` that Grok puts before it.
    // Mended to the new fact (1.0.89): `handle_custom_rpc` also reads the notice of a fire of its schedule, and `is_scheduled_turn` says that the helper whose description begins `loop: ` is that fire's own turn, so the Thread draws no helper row for it.
    // Mended to the new fact: `background_command` says that a result of the type `BackgroundTaskStarted` is a command that goes on after its call, and `handle_custom_rpc` also reads the notices that begin and end such a task
    // (`_x.ai/task_backgrounded`, `_x.ai/task_completed`), so the Thread keeps the command as a task of the session until Grok says its end.
    // Mended to the new fact: `compaction_without_frames` says that Grok's `/compact` is a turn that sends no word of what it does (a `checkpoint` and nothing else), so the Thread puts the live line and says the end as one note.
    // Mended to the new fact: `flags_an_older_program_lacks` names `--no-leader`, the one flag of the Thread's line that an older Grok does not know, so a start that ends naming it is begun once more without it.
    (VendorId::Grok, &["read_result_without_numbers", "reword_call", "handle_custom_rpc", "form_reply", "live_user_words_are_ours_only", "scheduled_task_note", "helper_frame", "starts_own_turns", "result_without_marks", "is_scheduled_turn", "background_command", "compaction_without_frames", "flags_an_older_program_lacks"]),
    // The card of Droid overrides the three methods of a Stop that leaves a command (a real run of November 2026: `session/cancel` answered `cancelled` and the process kept); a saved trace of how it words a tool result has not been looked at.
    // Mended to the new fact (b5380): the first frame of a call of a tool of a server names the server and the tool in its `_meta`, and the card says the call the way the window reads it (`reword_call`).
    // Mended to the new fact: `prompt_in_turn_flag` is where Droid's `initialize` says that it takes a second prompt into the turn that runs, so a message that is sent into a turn goes at once as a prompt.
    // Mended to the new fact (the real wire of 2026-12-06): `starts_own_turns` says that the part of a turn that follows a helper comes with no prompt of ours open (it answers `end_turn` while the helper goes on), and the Thread follows it as a turn of its own.
    // Mended to the new fact: `background_command` says that a result that begins `Background process started (PID: N)` is a command that goes on after its call, and the Thread keeps it as a task of the session.
    // Mended to the new fact: `helper_frame` says that the answer `Running in background` of a `Task` call is a helper at work and that the end of the call is its end, and `holds_helpers_by_turn` that a helper whose report never came is closed by the turns.
    // Mended to the new fact: `command_result` says that the line `[Process exited with code N]` that ends the result of a command is the command's code and no output, so its row says what was printed and a command that failed says so.
    // Mended to the new fact: `result_without_marks` says that the path which is the only words of a read that a loaded session tells as ended is no output of the read (`droid_reads`).
    (VendorId::Droid, &["stop_leaves_commands_note", "stop_leaves_commands", "stop_ends_commands", "reword_call", "prompt_in_turn_flag", "starts_own_turns", "helper_frame", "holds_helpers_by_turn", "background_command", "command_result", "result_without_marks"]),
    // Mended to the new fact: `jobs_kept` is what a Stop in a later turn knows of a job that an earlier turn began (`stop_left_jobs` reads it).
    // Mended to the new fact (r259): `is_spelling_of_another` says that a model whose description begins `Same route as` is another spelling of a row
    // the list has (the window draws it in the quietest ink; nothing is hidden).
    // Mended to the new fact: `sdk_route` says that dsh has a second way in, its own SDK (`dsh --profile sdk`), which a bridge in this program turns into ACP, and names the flag and the two values of it;
    // `prompt_in_turn_flag` is where the answer to `initialize` of that bridge says that a message goes into the turn that runs (the ACP of dsh says nothing of it, so on ACP the turn is stopped and the message sent).
    // Mended to the new fact: `starts_own_turns` is where that answer says that the agent begins turns of its own (the rounds of a goal, a reminder's fire), which the Thread follows as turns; ACP's says nothing of it.
    // Mended to the new fact (the real wire of `dsh_first`): `reword_call` says its two calls about helpers, `wait_agent` and `list_agents`, which carried the bare name of the tool, in the Thread's words for them, and `result_without_marks`
    // says what the wait gave back (`{"timedOut":false}`, a bool of the tool's own bookkeeping) as a sentence.
    // Mended to the new fact (the same wire): `helper_frame` holds the call `subagent`, which is answered at once with `started subagent NAME` while the helper runs on, as a card at work with the helper in the roster, and reads a list
    // of the agents or a wait that ended as the end of the helpers it says are over; `holds_helpers_by_turn` closes a helper that no answer ended at the end of the turn after the one that launched it.
    // Mended to the new fact: `says_signed_out` reads dsh's own sentence for a first message from a home that has no key (`no API key for provider route`) as a sign-in that was never made, since its error is the JSON-RPC internal
    // error with no field that names a cause.
    // Mended to the new fact: `stop_leaves_helpers` and `stop_leaves_helpers_note` say that a Stop of dsh over ACP ends the turn and leaves its helper at work (SEEN on a real run), and the words that the Thread says under such a Stop.
    // Mended to the new fact (b5936): `replays_local_history` says that the Thread tells a session that dsh only resumes from dsh's own log, so the preview that was read from that log stands until the replay takes its place.
    (VendorId::Dsh, &["local_history", "says_signed_out", "stop_leaves_helpers", "stop_leaves_helpers_note", "stop_leaves_commands", "stop_left_jobs", "jobs_kept", "stop_ends_commands", "is_spelling_of_another", "prompt_in_turn_flag", "sdk_route", "starts_own_turns", "helper_asks", "reword_call", "result_without_marks", "read_result_without_numbers", "helper_frame", "holds_helpers_by_turn", "replays_local_history"]),
    // Hermes Agent has one: the answer of its read tool is a header and then the lines of the file in a fence, each numbered (`1|one`), which the row of the call leaves out (b4737). No other recorded turn of it differs from the default words.
    // Mended to the new fact: `start_means_setup` reads the refusal that a Hermes with no provider makes of a new session (`Internal error`, `storage_unavailable`, beside its one way, the terminal setup) as a want of sign-in.
    // Mended to the new fact (b5380): the server that a client sent is called `editor_NAME_HASH` by Hermes Agent, and the card says the call of its tool with the name that was sent (`reword_call`).
    // Mended to the new fact: `inline_launcher_words` names Hermes Agent's launcher, a Python program that is given on the command line of its process (0.23.6), so that the pane that runs its screen is called `hermes`.
    // Mended to the new fact: `slow_start_reason` says why a start of it is long whenever it is (its own background gateway, most of it), and `says_it_is_preparing` reads the lines that its launcher prints while it syncs dependencies (a new data root, the first run after an update) so that the Thread counts those seconds.
    // Mended to the new fact: `helper_frame` words the call that Hermes Agent makes to delegate work as one helper card with its goals.
    // Mended to the new fact (T26, 0.23.6): `starts_own_turns` says that each wakeup of its `/loop` comes with no prompt of ours open and is followed as a turn of its own; `loop_end_word` is the line `LOOP_COMPLETE` that its model
    // ends every wakeup with, which is no part of what the person reads; `is_wakeup_label` is the title `[/loop wakeup #1, every 1m]` that the session is given while one runs (and `Session title request`, which its titler gives after a stopped first turn), which the tab does not take for a name.
    // Mended to the new fact: `takes_an_address_unsaid` says that its `session/new` takes a tool server at an address although its `initialize` has no `mcpCapabilities`, so its card says `tools: http`.
    // Mended to the new fact: `result_without_marks` is the first line (`NAME result`) and the bullet (`- **result:**`) that its adapter writes round a result for its model, which the row of the call leaves out.
    // Mended to the new fact: `reword_call` also says the title of its call that looks a tool up (`tool_describe: Reading tool details · 1 tool`) as the words after the name of the tool, as it says a read.
    (
        VendorId::Hermes,
        &[
            "read_result_without_numbers",
            "start_means_setup",
            "reword_call",
            "inline_launcher_words",
            "slow_start_reason",
            "says_it_is_preparing",
            "helper_frame",
            "starts_own_turns",
            "loop_end_word",
            "is_wakeup_label",
            "takes_an_address_unsaid",
            "result_without_marks",
            // Mended to the new fact: `background_command` says that the bullet `- **output:** Background process started` is a command that goes on after its call, and the Thread keeps it as a task of the session.
            "background_command",
            // Mended to the new fact: `commands_end_only_by_cancel` says that its terminal tool runs a command outside the agent's tree, so a Thread that is closed with a turn at work says `session/cancel` first.
            "commands_end_only_by_cancel",
            // Mended to the new fact: `holds_helpers_by_turn` says that the answer `dispatched` in the `background` of a delegation is a helper at work that nothing later ends, so the turns close it (`helper_frame` reads the launch).
            "holds_helpers_by_turn",
            // Mended to the new fact (a real run of 2026-12-11): `stop_leaves_helpers` and its note say that a Stop leaves a helper at work, as the agent's own documents say, so the roster does not close it as stopped while its command lives.
            "stop_leaves_helpers",
            "stop_leaves_helpers_note",
            // Mended to the new fact (a real run of 2026-12-11, a first message in a home with no provider): `says_signed_out` reads the agent's own sentence about no provider as a sign-in that was never made, and `failure_named_in_answer` puts that line in the place of the failure's words, which name nothing.
            "says_signed_out",
            "failure_named_in_answer",
            // Mended to the new fact: `tool_search` names the tool through which it looks up the tools of a server (it keeps them out of its own list and reads no `instructions`), so the words of its Thread say how to find the one that starts an agent.
            "tool_search",
            // Mended to the new fact (the real runs of 2026-12-09): `background_given_up_note` says that a command that its terminal tool put in the background, whose end nothing says and whose program no look finds, is given up when the next turn begins, as stopped, with a note that it is not known to run.
            "background_given_up_note",
            // Mended to the new fact (the real run of 2026-12-09): `compaction_without_frames` names `/compress`, which takes 69 seconds with no frame, and `compaction_amount` reads the amount of its first sentence for the note that ends it.
            "compaction_without_frames",
            "compaction_amount",
            // Mended to the new fact (the timeline of a window of 2026-12-09): `start_waits_for` says in a few words what a start of it that goes past five seconds waits for (the gateway that its session needs), for the line over the rows of a Thread.
            "start_waits_for",
            // Mended to the new fact (its recorded write of a file): `asked_change_is_made_by_another_call` says that the change it asks about is held by the call `Approve edit: PATH` and the file is written by `write_file`, whose row is given that change.
            "asked_change_is_made_by_another_call",
            // Mended to the new fact: `failure_in_answer` reads the three sentences of its failure copy that close a turn with no reply as a failed turn.
            "failure_in_answer",
            // Mended to the new fact: `replayed_change` gives the end of a write that a loaded session tells with words only the text that its database keeps for the call, so the loaded row has the lines of the live one.
            "replayed_change",
            // Mended to the new fact: `replayed_record_missing` says once, where this computer cannot read the database that keeps what a write put in, why the writes and the patches of a loaded session are a file's name and no lines.
            "replayed_record_missing",
            // Mended to the new fact (the real runs of 2026-12-06 to 2026-12-12): `command_result` says that the result of its terminal tool (`terminal result`, then a bullet for the output, the code and its own notes) and of its tool that runs a program (`Exit code: N`, `Output:`) is what the command printed and its code, so the row says those and a command that failed says so.
            "command_result",
            // Mended to the new fact (the starts of real windows, 2026-12-09 to 2026-12-12): Hermes Agent's card now gives `warm_initialize` (1.40 s, the median of eight starts), the time that makes holding its adapter for its next Thread worth it.
            "warm_initialize",
        ],
    ),
    // Mended to the new fact (b5380): a call of a tool of Cursio's own server is titled `Run mcp_cursio_NAME`, and the card says it the way the window reads it (`reword_call`).
    // Mended to the new fact: `helper_frame` words the call that hands work to a helper as a card named by the helper's role.
    // Mended to the new fact: its `plan` mode saves the plan as a file (`write_file` into `brain/ID/` with `RequestFeedback` true) and asks nothing, so `plan_in_file` reads that one write and the Thread draws the plan and asks to go on with it.
    // Mended to the new fact (the real wire of 2026-12-06): `starts_own_turns` says that the words that follow a helper come with no prompt of ours open (it answers `end_turn` while the helper goes on), and the Thread follows them as a turn of its own.
    // Mended to the new fact: `holds_helpers_by_turn` says that the completed call that starts a helper is a helper at work that nothing later ends, so the turns close it (`helper_frame` reads the launch).
    // Mended to the new fact (the real run of 2026-12-09): `compaction_without_frames` names `/compact`, which takes 13 seconds and says nothing, so the Thread puts the live line and the note itself.
    // Mended to the new fact (the real runs of 2026-12-06 to 2026-12-12): `normalize_shell_output` takes the header that it writes before what a command printed (its two times and `Command exited with code N.`) out of the row, and keeps the code.
    (VendorId::Antigravity, &["reword_call", "helper_frame", "plan_in_file", "starts_own_turns", "holds_helpers_by_turn", "compaction_without_frames", "normalize_shell_output", "failure_in_answer"]),
    // Mended to the new fact (b5377): a read is titled `Read file`, which names no file, and the card says it from the file that the call named (`reword_call`).
    // Mended to the new fact: `prompt_in_turn_flag` is where Devin's `initialize` says that it takes a second prompt into the turn that runs (`cognition.ai/midTurnPrompts`), as Droid's does.
    // Mended to the new fact: `helper_frame` words the life of a helper (that it began, and that it is over) that Devin tells as updates of an id that no call began.
    // Mended to the new fact: `background_command` reads `cognition.ai/background` in the `_meta` of a call that is still open as a command that goes on after the call, and the Thread keeps it as a task of the session.
    // Mended to the new fact (the real wire of 3000.14): `command_result` leaves the two blocks of words that end a command of the background that printed nothing (`Exited with code N and no output`, `Exit code: N`) out of the row, and keeps the code.
    (VendorId::Devin, &["reword_call", "prompt_in_turn_flag", "helper_frame", "background_command", "command_result"]),
];

/// The quirks that this agent's card turns on, by the name of the method.
fn quirks_of(id: VendorId) -> &'static [&'static str] {
    QUIRKS.iter().find(|(card, _)| *card == id).map_or(&[], |(_, names)| *names)
}

fn level_word(level: Level) -> &'static str {
    match level {
        Level::Unknown => "unknown",
        Level::Safe => "safe",
        Level::Edits => "edits",
        Level::Full => "full",
    }
}

fn show_word(show: Show) -> &'static str {
    match show {
        Show::Comet => "comet",
        Show::Critters => "critters",
        Show::Starfall => "starfall",
        Show::Wave => "wave",
        Show::Orbit => "orbit",
        Show::Glyphs => "glyphs",
        Show::Pulse => "pulse",
        Show::Scan => "scan",
        Show::Bars => "bars",
        Show::Courier => "courier",
    }
}

fn handle_word(handle: Handle) -> &'static str {
    match handle {
        Handle::Disc => "disc",
        Handle::Square => "square",
        Handle::Sprite(_) => "sprite",
    }
}

fn door_word(door: ToolsDoor) -> &'static str {
    match door {
        ToolsDoor::Stdio => "stdio",
        ToolsDoor::Http => "http",
        ToolsDoor::File => "file",
    }
}

/// How the agent is told that Cursio is there: through its hooks, through an extension of Cursio's that it loads (pi, OpenCode), by Warp's
/// protocol that it speaks itself (omp, with nothing to install), or not at all.
fn hooks_kind(spec: &VendorSpec) -> &'static str {
    if crate::plugins::Which::all().iter().any(|which| which.word() == spec.tui_binary) {
        "extension"
    } else if spec.hooks.is_some() {
        "hooks"
    } else if spec.id == VendorId::Omp {
        "warp"
    } else {
        "none"
    }
}

fn wake_of(wake: Wake) -> Value {
    match wake {
        Wake::Load => json!({"way": "load"}),
        Wake::Resume => json!({"way": "resume"}),
        Wake::Never(why) => json!({"way": "never", "why": why}),
    }
}

/// How Cursio reaches the agent, for this build: by ACP, which every card speaks, and by the agent's own SDK where the card has a second way in (`VendorAcpQuirks::sdk_route`). `on` is the route that a Thread
/// begins on where nothing chose another (`AgentRoute::default`), which is ACP: the second way ships off. What a person chose for this computer (`[agent_route]`, the environment's word) is of this computer and
/// is not in a document that is the same on every computer that runs the same build. `send_now` says what Send now does on each route, as the card's own methods say it.
fn route_of(spec: &VendorSpec) -> Value {
    let (acp, sdk) = (AgentRoute::Acp.key(), AgentRoute::Sdk.key());
    let on = AgentRoute::default().key();
    let Some(route) = spec.acp_quirks.sdk_route() else {
        return json!({"on": on, "ways": [acp]});
    };
    let send_now = |way: AgentRoute| json!({"way": spec.send_now_on(way).key(), "words": spec.send_now_on(way).words()});
    json!({
        "on": on,
        "ways": [acp, sdk],
        "flag": route.flag,
        "values": {acp: route.acp, sdk: route.sdk},
        "setting": "agent_route",
        "env": crate::config::route_word(spec.key),
        "send_now": {acp: send_now(AgentRoute::Acp), sdk: send_now(AgentRoute::Sdk)},
    })
}

fn side_of(spec: &VendorSpec) -> Value {
    match spec.side {
        Some(side) => json!({
            "setting": side.setting,
            "value": side.value,
            "held": match side.held {
                Held::Refuses => "refuses",
                Held::AsksFirst => "asks_first",
            },
        }),
        None => Value::Null,
    }
}

/// One agent's card, with the facts that an agent can be asked about over the protocol and the ones that tell how it is started.
fn card(spec: &VendorSpec, adapters: &[crate::adapters::Adapter]) -> Value {
    let look = spec.effort_look;
    let quirks = quirks_of(spec.id);
    let adapter = adapters.iter().find(|adapter| adapter.name == spec.key);
    json!({
        "key": spec.key,
        "display_name": spec.display_name,
        "chip_label": spec.chip_label,
        "tui_binary": spec.tui_binary,
        "binaries": spec.binaries,
        "default_acp_command": spec.default_acp_command,
        "acp_argv": spec.default_acp_command.map(|line| line.split_whitespace().collect::<Vec<_>>()),
        // `version` is the one the card pins (fix153 t1), null where a line names none: what `cursio adapters` installs and nothing newer.
        "adapter": adapter.map(|adapter| json!({"name": adapter.name, "package": adapter.package, "version": adapter.pin})),
        // The palette reads the cell for the entry of the agent (`agents::starts_as_chat_unless_told`); here it is only printed, and no other code reads it.
        "starts_as_thread": spec.starts_as_thread,
        "requires_base_binary_on_path": spec.requires_base_binary_on_path,
        "tools_door": door_word(spec.tools_door),
        "lacks_question_tool": spec.lacks_question_tool,
        "refuses_programs": spec.refuses_programs,
        "client_terminal": spec.client_terminal,
        "keeps_local_session_files": spec.keeps_local_session_files,
        "asked_sessions": spec.asked_sessions.is_some(),
        "wake": wake_of(spec.wake),
        "side": side_of(spec),
        "acp_quirks": {"own": !quirks.is_empty(), "on": quirks},
        // What Send now does with a message that waits. A press does `press` for every agent while `queue_send_now` says nothing; the card's own
        // way, read from its methods (`VendorSpec::send_now`) as a key and as words, is what `Steer` does. Claude Code takes it into the turn only where
        // the agent says it can (`_meta.steering.supported` in `initialize`), so the canary compares that answer of the real agent with `way`.
        "send_now": {"way": spec.send_now().key(), "words": spec.send_now().words(), "press": SEND_NOW_PRESS},
        "route": route_of(spec),
        "effort": {
            "top_word": look.word,
            "show": show_word(look.show),
            "handle": handle_word(look.handle),
        },
        "power": {
            "known": spec.power.is_known(),
            "floor": level_word(spec.power.floor),
            "words": spec.power.words.iter().map(|word| json!({"flags": word.flags, "value": word.value, "level": level_word(word.level)})).collect::<Vec<_>>(),
            "modes": spec.power.mode_power.iter().map(|mode| json!({"id": mode.id, "name": mode.name, "level": level_word(mode.level)})).collect::<Vec<_>>(),
            // What a start that names no mode begins in (null for an agent whose plain start asks for nothing): the canary compares it with the
            // mode that the real agent's `session/new` says it began in.
            "bare": spec.power.bare.map(|bare| json!({"mode": bare.mode, "level": level_word(bare.level)})),
        },
        "hooks": {"kind": hooks_kind(spec)},
        "roads": roads_of(spec),
    })
}

/// The roads that a Thread of an agent can take, for the one agent that has more than one (pi: the adapter, and its own protocol that Cursio drives): the road that a Thread takes where
/// nothing says another, where a person says which (the config's setting and the environment word), and what each road does with Send now, with Stop and with a line that waits, in the words
/// of the road's own card. Null for an agent with one road. These are the facts of the build; which road is ON, on this computer, is `health.rs`'s.
fn roads_of(spec: &VendorSpec) -> Value {
    use crate::vendors::pi::{DEFAULT_ROUTE, ROUTE_ENV, Route};
    if spec.id != VendorId::Pi {
        return Value::Null;
    }
    json!({
        "default": DEFAULT_ROUTE.key(),
        "setting": "route in [agent_start.pi]",
        "env": ROUTE_ENV,
        "ways": Route::ALL
            .iter()
            .map(|route| {
                let words = route.words();
                json!({
                    "key": route.key(),
                    "send_now": {"way": words.send_now.key(), "words": words.send_now.words()},
                    "stop": words.stop,
                    "queued": words.queued,
                })
            })
            .collect::<Vec<_>>(),
    })
}

/// The whole document: the build that says it, the protocol version the engine speaks, and one card for each of the agents Cursio knows, in the
/// order of the Settings Agents page.
pub fn document() -> Value {
    let adapters = crate::adapters::known();
    json!({
        "schema": SCHEMA,
        "cursio": {"version": env!("CARGO_PKG_VERSION"), "build": crate::build_stamp::build()},
        "acp_protocol": crate::acp::PROTOCOL,
        "agents": VendorId::ALL.iter().map(|id| card(id.spec(), &adapters)).collect::<Vec<_>>(),
    })
}

fn yes_no(value: &Value) -> &'static str {
    if value.as_bool().unwrap_or(false) { "yes" } else { "no" }
}

/// The same facts in a few lines for each agent, read from the document so that the two cannot disagree. The key column is as wide as the longest key
/// (`antigravity`), so that the second line of each agent stands under its name.
pub fn text(document: &Value) -> String {
    let mut out = String::new();
    for agent in document["agents"].as_array().map(Vec::as_slice).unwrap_or_default() {
        let word = |key: &str| agent[key].as_str().unwrap_or("-").to_string();
        out.push_str(&format!("{:<11} {:<13} acp: {}\n", word("key"), word("display_name"), agent["default_acp_command"].as_str().unwrap_or("none")));
        let quirks = agent["acp_quirks"]["on"].as_array().map_or(0, Vec::len);
        out.push_str(&format!(
            "            tools: {} | starts as a Thread: {} | session files read: {} | sessions asked for: {} | wake: {} | quirks: {} | power floor: {} | hooks: {}{} | send now: {}\n",
            word("tools_door"),
            yes_no(&agent["starts_as_thread"]),
            yes_no(&agent["keeps_local_session_files"]),
            yes_no(&agent["asked_sessions"]),
            agent["wake"]["way"].as_str().unwrap_or("-"),
            quirks,
            agent["power"]["floor"].as_str().unwrap_or("-"),
            agent["hooks"]["kind"].as_str().unwrap_or("-"),
            route_line(&agent["route"]),
            send_now_line(&send_now_of(agent)),
        ));
    }
    out
}

/// The route that the build begins a Thread on, and what the second way does that the first does not, for a card that has a second way in: nothing for the others, whose line is as it was.
fn route_line(route: &Value) -> String {
    let ways = route["ways"].as_array().map_or(0, Vec::len);
    if ways < 2 {
        return String::new();
    }
    let sdk = AgentRoute::Sdk.key();
    format!(" | route: {} ({sdk}: {})", route["on"].as_str().unwrap_or("-"), route["send_now"][sdk]["words"].as_str().unwrap_or("-"))
}

/// What Send now does for an agent, as the text says it. An agent with more than one road (pi) says it by the road that a Thread begins on, because the card's own `send_now` is the adapter's (its start line is the
/// adapter's, and the road is chosen when the Thread starts) and a person who reads the line would be told that Steer stops the turn where pi's own protocol steers the message into it. Every other agent says its card's own.
fn send_now_of(agent: &Value) -> Value {
    let begun = agent["roads"]["default"].as_str();
    let road = agent["roads"]["ways"].as_array().and_then(|ways| ways.iter().find(|way| way["key"].as_str() == begun));
    match road {
        Some(road) => json!({"way": road["send_now"]["way"], "words": road["send_now"]["words"], "press": agent["send_now"]["press"]}),
        None => agent["send_now"].clone(),
    }
}

/// What a press of Send now does, and in brackets what `Steer` does where it is another thing: the press comes first because it is what a person who has chosen nothing gets.
fn send_now_line(send_now: &Value) -> String {
    let press = send_now["press"].as_str().unwrap_or("-");
    if send_now["way"] == "stops_and_sends" {
        format!("{press} (Steer does the same)")
    } else {
        format!("{press} (Steer: {})", send_now["words"].as_str().unwrap_or("-"))
    }
}

/// How many runs of the person's rows and how many of the agent's there are, where a row that follows one of the same speaker is the same run.
/// A replay tells the words of a message in pieces and no piece says where the message ends, so this, and not the number of rows, is what a
/// replay can be counted against.
fn runs(rows: &[crate::chat::PreviewRow]) -> (usize, usize) {
    let (mut user, mut agent, mut last) = (0, 0, None);
    for row in rows {
        if last != Some(row.user) {
            if row.user {
                user += 1;
            } else {
                agent += 1;
            }
        }
        last = Some(row.user);
    }
    (user, agent)
}

/// What the preview of a session holds, in counts: the rows that the window would show at once, by who said them, and the runs of them. `reader`
/// is false for an agent whose record Cursio does not read (OpenCode, Hermes Agent and Devin have none where they have made no database or the computer has no `sqlite3`
/// (their cards read their databases), and Gemini CLI, Grok, Droid, Antigravity and Cursor Agent none where the computer has no folder of their sessions), and then there are no rows.
pub fn preview_counts(product: Product, rows: &[crate::chat::PreviewRow]) -> Value {
    let user = rows.iter().filter(|row| row.user).count();
    let (user_runs, agent_runs) = runs(rows);
    json!({
        "schema": SCHEMA,
        "product": product.spec().key,
        "reader": tail::has_preview(product),
        "exchanges": tail::EXCHANGES,
        "rows": rows.len(),
        "user": user,
        "agent": rows.len() - user,
        "runs": {"user": user_runs, "agent": agent_runs},
    })
}

/// What the end of an agent's own log looks like to Cursio, for an agent whose card reads one (`OwnLog`, so far OpenCode's): counts as data and one
/// plain line, never a word of the log. The engine ends a Thread's turn from a failure line of that log, and an agent that is updated may write
/// the log another way: nothing then says the card has rotted, a refused provider only looks like a turn that does not end (OpenCode 1.19.0 wrote
/// its lines in a new shape and no Thread ended for it, `fix192`, b813). A newest log that has lines and none of a shape the card knows is how
/// that is seen from outside, so the line says it first. `folders` is where the log is looked for (`folders_here`, a test gives its own).
pub fn own_log_state(facts: &OwnLog, key: &str, folders: &[PathBuf]) -> (Value, String) {
    let Some(seen) = crate::acp::lines_seen(facts, folders) else {
        let said = format!("{key}: no log of its own was found, so a failure of its provider cannot be read from it");
        return (json!({"file": false, "lines": 0, "known": 0}), said);
    };
    let counts = json!({"file": true, "lines": seen.total, "known": seen.known});
    let said = if seen.total == 0 {
        format!("{key}: its newest log has no lines yet")
    } else if seen.known == 0 {
        format!(
            "{key}: its newest log has {} lines and none is of a shape the card knows ({}). It may write its log another way now, so a failure of its provider is not told",
            seen.total, facts.read_from
        )
    } else {
        format!("{key}: its newest log is read, {} of its {} lines are of a shape the card knows", seen.known, seen.total)
    };
    (counts, said)
}

/// The counts of `preview_counts` and, for an agent whose card reads a log of its own, the key `own_log` with the state of that log and the plain
/// line that tells it; no line for any other agent. `folders` says where the card's log is (`folders_here` for the person's own computer).
pub(super) fn session_counts(product: Product, rows: &[crate::chat::PreviewRow], folders: impl Fn(&OwnLog) -> Vec<PathBuf>) -> (Value, Option<String>) {
    let mut counts = preview_counts(product, rows);
    let spec = product.spec();
    let Some(facts) = spec.acp_quirks.own_log() else {
        return (counts, None);
    };
    let (state, said) = own_log_state(facts, spec.key, &folders(facts));
    counts["own_log"] = state;
    (counts, Some(said))
}

const SESSION_USAGE: &str = "usage: cursio doctor --session AGENT ID [--cwd DIR] [--json]\n       cursio doctor --session AGENT --file FILE [--json]\n";

fn refuse(words: &str) -> i32 {
    eprintln!("cursio: doctor: --session: {words}\n{SESSION_USAGE}");
    2
}

/// `cursio doctor --session AGENT ID [--cwd DIR]` reads the session `ID` the way the window does when a Thread goes back to it (the place of
/// the agent's files, then the last exchanges of the file), and `--file FILE` reads one file. Either prints how many rows there are and who
/// said them, never the words, so that a replay that the agent itself tells can be counted against what Cursio reads from the same file. An
/// agent whose card reads a log of its own gets a second line and a key `own_log` (`own_log_state`): how many lines of its newest log the card knows. A
/// session that has lines which the agent said to its own program and the Thread kept out of its rows (`chat::quiet`) has them printed too, and in the key `quiet`.
pub fn session(args: &[String]) -> i32 {
    let (mut json, mut cwd, mut file) = (false, None::<PathBuf>, None::<PathBuf>);
    let mut words: Vec<&String> = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--cwd" => match rest.next() {
                Some(dir) => cwd = Some(PathBuf::from(dir)),
                None => return refuse("--cwd wants a folder"),
            },
            "--file" => match rest.next() {
                Some(path) => file = Some(PathBuf::from(path)),
                None => return refuse("--file wants a file"),
            },
            other if other.starts_with("--") => return refuse(&format!("{other}?")),
            _ => words.push(arg),
        }
    }
    let Some(product) = words.first().and_then(|word| crate::accounts::product_named(word)) else {
        return refuse("which agent? (claude, codex, omp, pi, cursor, opencode, gemini, dsh)");
    };
    let mut store = None;
    let rows = match (file, words.get(1)) {
        (Some(file), None) => tail::last_exchanges(product, &file, tail::EXCHANGES),
        (None, Some(id)) => {
            let cwd = cwd.or_else(|| std::env::current_dir().ok()).unwrap_or_default();
            store = store_here(product, &cwd, id);
            tail::preview_here(product, &cwd, id)
        }
        _ => return refuse("give the id of a session, or --file with the file of one, and not both"),
    };
    let (mut counts, log) = session_counts(product, &rows, crate::acp::folders_here);
    if let Some((state, _)) = &store {
        counts["thread_store"] = state.clone();
    }
    // What the agent said to its own program and the Thread did not show is kept in a file of the session (`chat::quiet`): the lines are the agent's own
    // words with the secrets taken out, and the person who asks for the session reads them here.
    let quiet = words.get(1).and_then(|id| crate::chat::quiet::kept(id, QUIET_SHOWN));
    if let Some((lines, newest)) = &quiet {
        counts["quiet"] = json!({"lines": lines, "newest": newest});
    }
    if json {
        println!("{counts}");
    } else if counts["reader"] == false {
        println!("{}: no preview is read for this agent", product.spec().key);
    } else {
        println!(
            "{}: {} rows ({} from the person, {} from the agent; {} and {} runs) in the last {} exchanges",
            product.spec().key,
            counts["rows"],
            counts["user"],
            counts["agent"],
            counts["runs"]["user"],
            counts["runs"]["agent"],
            tail::EXCHANGES
        );
    }
    if let (false, Some(said)) = (json, &log) {
        println!("{said}");
    }
    if let (false, Some((_, Some(said)))) = (json, &store) {
        println!("{said}");
    }
    if let (false, Some((lines, newest))) = (json, &quiet) {
        println!("{lines} lines that the agent said to its own program were kept out of the Thread, the newest {} of them, oldest first:", newest.len());
        for line in newest {
            println!("  {line}");
        }
    }
    0
}

/// How many of the lines kept out of a Thread (`chat::quiet`) `cursio doctor --session` prints: the newest.
const QUIET_SHOWN: usize = 20;

/// What the store of an agent whose card names one says of the session `id` that the agent says exists (`ThreadStore::behind`): counts as data, and
/// the one line where the files that are read are behind the store. None for every agent whose card names no store, and for a computer that has no home
/// for the agent to look into. Nothing is read out of the store, only the names and the times of the files.
fn store_here(product: Product, cwd: &std::path::Path, id: &str) -> Option<(Value, Option<String>)> {
    let sessions = product.spec().sessions?;
    let store = sessions.thread_store()?;
    let homes = crate::sessions::homes_here()?;
    let file = crate::sessions::past_here(product, cwd, id).and_then(|past| past.file);
    Some(store_state(store, product.spec().key, sessions.home_in(&homes), file.as_deref()))
}

/// The counts and the line of the check of `store` in `home` for a session whose file is `file`: `present` is whether the home has the store at all.
pub(super) fn store_state(store: &crate::vendors::session_facts::ThreadStore, key: &str, home: &std::path::Path, file: Option<&std::path::Path>) -> (Value, Option<String>) {
    let said = store.behind(key, home, file);
    (json!({"present": store.newest(home).is_some(), "behind": said.is_some()}), said)
}
