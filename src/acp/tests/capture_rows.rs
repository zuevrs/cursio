//! The tool rows of every agent, made from what the agent really sent (`src/acp/tests/captures/`).
//!
//! A recording is the lines that went between a window and an agent's own program, kept as `{t, d, line}` (`d` is `>` for what the
//! window said and `<` for what the agent said), cut to the calls it is about and scrubbed with `tools/wires/scrub.py`. Each one is
//! run through the engine that the Thread lives on, with the person's moves made again from the lines that the window sent (the words
//! of a prompt, a Stop, the offer that was taken) and the ids of the answers put right; what the window would have been told is folded
//! into a `ChatLog` as the window folds it. The rows that come out are then held against what the wire itself says of each call:
//! every call of the kinds that a person reads as work has a row, the row ends as the wire ends the call, says what was run or
//! read, shows what the call printed and the change it made, and no row is there twice.
//!
//! What a wire cannot say of itself is in the table: the calls that an agent never ends (a command it put apart, a turn that was
//! stopped), and the faults that a recording shows today. A line of `known` is a fault of the Thread to be mended, and leaves the table
//! with the mend.

use super::wires_guard::{python, wire_problems};
use super::*;
use crate::vendors::VendorId;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

// The second start of a recording (`NAME-reopen.jsonl` beside `NAME.jsonl`): the pair that the table runs as a Thread that goes back to its session.
mod reopen;
// What the window shows of the calls that an agent never ends, once their turn is over. It reads the Thread through the window's own tree of calls (`ChatLog::tree`), which the build with no window does not have.
#[cfg(feature = "gui")]
mod left_at_work;
// What the Thread says of a file that an agent wrote, changed or deleted, and what the window holds of the lines of it.
mod edits_told;

/// The folder of the recordings.
fn folder() -> PathBuf {
    crate::testkit::tree::root().join("src/acp/tests/captures")
}

/// The kinds of call that a person reads as work on a file or a program: each has a row, and the row says what was done.
const CORE: [&str; 7] = ["read", "edit", "delete", "move", "execute", "search", "fetch"];

/// One recording, with what its wire cannot say of itself.
struct Case {
    /// The file, without `.jsonl`.
    name: &'static str,
    vendor: VendorId,
    /// Calls of the wire that the card keeps out of the Thread on purpose: they have no row of their own.
    no_row: &'static [&'static str],
    /// Calls that the agent never ends, and why. Their rows may stand at work after the last line.
    at_work: &'static [(&'static str, &'static str)],
    /// What the Thread gets wrong on this recording today: the call, the rule it breaks (the codes of `problems_of`) and what is wrong. The code `history` says that a call's
    /// row is not the same in a session that is loaded again, for a reason that the replay cannot take away.
    known: &'static [(&'static str, &'static str, &'static str)],
}

const CASES: &[Case] = &[
    Case { name: "antigravity-1.5.14-background-command-cancel", vendor: VendorId::Antigravity, no_row: &[], at_work: &[], known: &[] },
    Case { name: "antigravity-1.5.14-command-permission-second-prompt", vendor: VendorId::Antigravity, no_row: &[], at_work: &[
        ("T1", "left at work on purpose: this agent ends its turns while a long command goes on and says the end later or at a Stop (`antigravity-1.5.14-background-command-cancel`: `failed` 0.3 s after `end_turn`), and this recording ends 12 s before the `sleep 25` could"),
    ], known: &[] },
    Case { name: "antigravity-1.5.14-invoke-subagent", vendor: VendorId::Antigravity, no_row: &[], at_work: &[], known: &[
        ("T1", "state", "by design: the wire's `completed` is only the launch of a helper that works apart, so the card is held at work for the helper's own word and the turn after ends it as stopped, never as done (`hermes_antigravity_helpers_held`)"),
        ("T2", "state", "by design, as T1: the helper that the last turn launched is still held at work when the recording ends"),
        ("T2", "history", "live, the card of the last turn's helper is at work, as the helper may still run; a session that is loaded has no helper left to wait for and says stopped"),
    ] },
    // T1 is the write of the plan into the agent's own folder: the card says it is the plan (`plan_in_file`), and the plan is drawn in its place.
    Case { name: "antigravity-1.5.14-plan-file", vendor: VendorId::Antigravity, no_row: &["T1"], at_work: &[], known: &[] },
    Case { name: "antigravity-1.5.14-run-and-read-files", vendor: VendorId::Antigravity, no_row: &[], at_work: &[], known: &[] },
    Case { name: "antigravity-1.5.14-run-and-schedule", vendor: VendorId::Antigravity, no_row: &[], at_work: &[
        ("T2", "a schedule put apart, left at work on purpose like the command above: the recording ends with the turn, 4 s after the call began, so it does not say whether the agent ever ends it (a real run is owed)"),
    ], known: &[] },
    Case { name: "antigravity-2026-12-10-history", vendor: VendorId::Antigravity, no_row: &[], at_work: &[], known: &[] },
    Case { name: "antigravity-2026-12-10-image", vendor: VendorId::Antigravity, no_row: &[], at_work: &[], known: &[] },
    Case { name: "antigravity-2026-12-10-image-8302", vendor: VendorId::Antigravity, no_row: &[], at_work: &[], known: &[] },
    Case { name: "antigravity-2026-12-11-edit", vendor: VendorId::Antigravity, no_row: &[], at_work: &[], known: &[] },
    Case { name: "claude-2026-12-10-history", vendor: VendorId::Claude, no_row: &[], at_work: &[], known: &[] },
    Case { name: "claude-2026-12-10-image", vendor: VendorId::Claude, no_row: &[], at_work: &[], known: &[] },
    Case { name: "claude-2026-12-10-permission", vendor: VendorId::Claude, no_row: &[], at_work: &[], known: &[] },
    Case { name: "claude-2026-12-10-plan", vendor: VendorId::Claude, no_row: &[], at_work: &[], known: &[] },
    Case { name: "claude-2026-12-11-edit", vendor: VendorId::Claude, no_row: &[], at_work: &[], known: &[] },
    Case { name: "claude-2026-12-11-edit-d6e9", vendor: VendorId::Claude, no_row: &[], at_work: &[], known: &[] },
    Case { name: "claude-background-command", vendor: VendorId::Claude, no_row: &[], at_work: &[], known: &[] },
    Case { name: "codex-2.13.0-background-command", vendor: VendorId::Codex, no_row: &[], at_work: &[], known: &[] },
    Case { name: "codex-2.13.0-command-stopped", vendor: VendorId::Codex, no_row: &[], at_work: &[], known: &[
        ("T1", "history", "live, the row says stopped: the person stopped the turn while the command ran; a session that is loaded has only the agent's own record of it, which says failed with exit 143"),
    ] },
    Case { name: "codex-2.13.0-command-stopped-helper", vendor: VendorId::Codex, no_row: &[], at_work: &[], known: &[
        ("T1", "history", "as `codex-2.13.0-command-stopped`: the person's Stop is in the live row and not in the agent's record of the command"),
    ] },
    Case { name: "codex-2.13.0-helper-running-stop", vendor: VendorId::Codex, no_row: &[], at_work: &[
        ("T1", "the turn was stopped while it ran and the agent never said how it ended: the Thread ends such a call with its turn (`ChatLog::settle_tools`), and only a helper that the roster says runs apart is kept"),
        ("T2", "a shell that the helper put in the background, told by a bare word and by the roster only (`async_task_spawned`, `async_task_state_update`): the agent says the job's end in the roster, never on the call, and nothing ends the call's row: a fault, left turning (see `left_at_work`)"),
    ], known: &[] },
    Case { name: "codex-2.13.0-helper-spawn-wait-close", vendor: VendorId::Codex, no_row: &[], at_work: &[
        ("T1", "the call that began a helper: this agent tells the helper's end in the calls that follow (`wait`, `closeAgent`), not on this one, and the Thread ends the call at the end of its turn (`ChatLog::settle_children`)"),
    ], known: &[] },
    Case { name: "codex-2026-12-10-history", vendor: VendorId::Codex, no_row: &[], at_work: &[], known: &[] },
    Case { name: "codex-2026-12-10-image", vendor: VendorId::Codex, no_row: &[], at_work: &[], known: &[] },
    Case { name: "codex-2026-12-10-read", vendor: VendorId::Codex, no_row: &[], at_work: &[], known: &[] },
    Case { name: "codex-2026-12-10-search", vendor: VendorId::Codex, no_row: &[], at_work: &[], known: &[] },
    Case { name: "codex-2026-12-11-edit", vendor: VendorId::Codex, no_row: &[], at_work: &[], known: &[] },
    Case { name: "codex-2026-12-11-edit-2e74", vendor: VendorId::Codex, no_row: &[], at_work: &[], known: &[] },
    Case { name: "codex-2026-12-11-edit-45c9", vendor: VendorId::Codex, no_row: &[], at_work: &[], known: &[] },
    Case { name: "cursor-2026-11-25-background-command", vendor: VendorId::Cursor, no_row: &[], at_work: &[], known: &[] },
    Case { name: "cursor-2026-11-25-long-command", vendor: VendorId::Cursor, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-edit", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-edit-8384", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-edit-f909", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-history", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-image", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-image-1a9c", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-plan", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-plan-mode-approve", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-plan-mode-approve-8e18", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-plan-mode-reject", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-question", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-question-8759", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-2026-12-11-search", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-3000.14-background-command-cancel", vendor: VendorId::Devin, no_row: &[], at_work: &[
        ("T1", "a command that this agent leaves running after its turn and after a Stop (`vendors::background`): the roster keeps the job, the call's row is over with its turn (the window reads it stopped), and a late word of the agent still ends it"),
    ], known: &[] },
    Case { name: "devin-3000.14-background-sleep-and-read-shell", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-3000.14-goal-complete", vendor: VendorId::Devin, no_row: &[], at_work: &[], known: &[] },
    Case { name: "devin-3000.14-helper-read", vendor: VendorId::Devin, no_row: &[], at_work: &[
        ("T3", "a read that the agent never ends (a step of its helper): the Thread closes it together with the helper's card, so that it reads done once the turn is over"),
    ], known: &[] },
    Case { name: "droid-1.25.0-ask-user-and-read", vendor: VendorId::Droid, no_row: &[], at_work: &[], known: &[] },
    Case { name: "droid-1.25.0-background-command-cancel", vendor: VendorId::Droid, no_row: &[], at_work: &[], known: &[] },
    Case { name: "droid-1.25.0-command-permission-second-prompt", vendor: VendorId::Droid, no_row: &[], at_work: &[], known: &[] },
    Case { name: "droid-1.25.0-helper-task", vendor: VendorId::Droid, no_row: &[], at_work: &[], known: &[] },
    Case { name: "droid-2026-12-10-edit", vendor: VendorId::Droid, no_row: &[], at_work: &[], known: &[] },
    Case { name: "droid-2026-12-10-history", vendor: VendorId::Droid, no_row: &[], at_work: &[], known: &[] },
    Case { name: "droid-2026-12-10-plan", vendor: VendorId::Droid, no_row: &[], at_work: &[], known: &[] },
    Case { name: "droid-2026-12-11-edit", vendor: VendorId::Droid, no_row: &[], at_work: &[], known: &[] },
    Case { name: "droid-2026-12-11-edit-898b", vendor: VendorId::Droid, no_row: &[], at_work: &[], known: &[] },
    Case { name: "dsh-0.0.1-command", vendor: VendorId::Dsh, no_row: &[], at_work: &[], known: &[] },
    Case { name: "dsh-0.0.1-edit", vendor: VendorId::Dsh, no_row: &[], at_work: &[], known: &[] },
    Case { name: "dsh-0.0.1-edit-3bc8", vendor: VendorId::Dsh, no_row: &[], at_work: &[], known: &[] },
    Case { name: "dsh-0.0.1-edit-d461", vendor: VendorId::Dsh, no_row: &[], at_work: &[], known: &[] },
    Case { name: "dsh-0.0.1-four-tools", vendor: VendorId::Dsh, no_row: &[], at_work: &[], known: &[] },
    Case { name: "dsh-0.0.1-history", vendor: VendorId::Dsh, no_row: &[], at_work: &[], known: &[] },
    Case { name: "dsh-0.0.1-plan", vendor: VendorId::Dsh, no_row: &[], at_work: &[], known: &[] },
    Case { name: "dsh-0.0.1-read", vendor: VendorId::Dsh, no_row: &[], at_work: &[], known: &[] },
    Case { name: "dsh-0.0.1-search", vendor: VendorId::Dsh, no_row: &[], at_work: &[], known: &[] },
    Case { name: "dsh-0.0.1-two-tools", vendor: VendorId::Dsh, no_row: &[], at_work: &[], known: &[] },
    Case { name: "gemini-0.68.0-background-command-cancel", vendor: VendorId::Gemini, no_row: &[], at_work: &[], known: &[] },
    Case { name: "gemini-0.68.0-edit-permission", vendor: VendorId::Gemini, no_row: &[], at_work: &[], known: &[] },
    Case { name: "gemini-0.68.0-read-and-denied-helper", vendor: VendorId::Gemini, no_row: &[], at_work: &[], known: &[] },
    Case { name: "gemini-0.68.0-read-permission-cancel", vendor: VendorId::Gemini, no_row: &[], at_work: &[], known: &[
        ("T2", "state", "the recording holds a second connection (the program was begun again after the Stop) that the replay does not make, so the end that the second connection told is told to a session that the engine does not have"),
    ] },
    Case { name: "gemini-2026-12-11-edit", vendor: VendorId::Gemini, no_row: &[], at_work: &[], known: &[] },
    Case { name: "gemini-2026-12-11-history", vendor: VendorId::Gemini, no_row: &[], at_work: &[], known: &[] },
    Case { name: "gemini-2026-12-11-image", vendor: VendorId::Gemini, no_row: &[], at_work: &[], known: &[] },
    Case { name: "gemini-2026-12-11-image-e974", vendor: VendorId::Gemini, no_row: &[], at_work: &[], known: &[] },
    Case { name: "gemini-2026-12-11-plan", vendor: VendorId::Gemini, no_row: &[], at_work: &[], known: &[] },
    Case { name: "gemini-2026-12-11-search", vendor: VendorId::Gemini, no_row: &[], at_work: &[], known: &[] },
    Case { name: "grok-1206-background-command-cancel", vendor: VendorId::Grok, no_row: &[], at_work: &[], known: &[] },
    Case { name: "grok-1206-helper-and-read", vendor: VendorId::Grok, no_row: &[], at_work: &[], known: &[] },
    Case { name: "grok-1206-list-write-read-plan-run", vendor: VendorId::Grok, no_row: &[], at_work: &[], known: &[] },
    Case { name: "grok-1206-question-list-run", vendor: VendorId::Grok, no_row: &[], at_work: &[], known: &[] },
    Case { name: "grok-1206-run-search-edit-read", vendor: VendorId::Grok, no_row: &[], at_work: &[], known: &[
        // T1 and T4 are calls of the goal helper's own session (S4, not the Thread's): the Thread draws a row for each, and the agent's `completed` word for them never ends it.
        ("T1", "state", "a fault: a call of the goal helper's session is drawn as a row of the Thread, and the agent's `completed` word for it does not end it; the row stays at work"),
        ("T1", "output", "the same fault: what the command printed is told with the `completed` word that does not reach the row"),
        ("T4", "state", "the same fault as T1: the edit's row stays at work after the agent said it was done"),
        ("T4", "diff", "the same fault as T1: the change is told with the `completed` word that does not reach the row"),
    ] },
    Case { name: "grok-1206-sleep-second-prompt", vendor: VendorId::Grok, no_row: &[], at_work: &[], known: &[] },
    Case { name: "grok-2026-12-11-edit", vendor: VendorId::Grok, no_row: &[], at_work: &[], known: &[] },
    Case { name: "grok-2026-12-11-history", vendor: VendorId::Grok, no_row: &[], at_work: &[], known: &[] },
    Case { name: "grok-2026-12-11-image", vendor: VendorId::Grok, no_row: &[], at_work: &[], known: &[] },
    Case { name: "hermes-0.23.2-background-command-cancel", vendor: VendorId::Hermes, no_row: &[], at_work: &[], known: &[] },
    Case { name: "hermes-0.23.2-delegate-task", vendor: VendorId::Hermes, no_row: &[], at_work: &[], known: &[
        // The wire's `completed` of `delegate_task` is only the receipt of the launch (`"status": "dispatched", "mode": "background"`: the result comes later as a message of its own), and the card holds such a call for its helper by the turn (`holds_helpers_by_turn`).
        ("T1", "state", "by design: the card is held at work for the helper's own word, and the turn after ends it as stopped, never as done"),
        ("T1", "output", "by design: the words of the call are the receipt of the launch, which the card of a helper does not show"),
        ("T2", "state", "by design, as T1 (a call that hands work to two helpers)"),
        ("T2", "output", "by design, as T1"),
        ("T3", "state", "by design, as T1"),
        ("T3", "output", "by design, as T1"),
    ] },
    Case { name: "hermes-0.23.2-execute-code-and-read", vendor: VendorId::Hermes, no_row: &[], at_work: &[], known: &[] },
    Case { name: "hermes-0.23.2-failed-commands", vendor: VendorId::Hermes, no_row: &[], at_work: &[], known: &[
        ("T4", "output", "the person stopped the turn while the command ran: the row says stopped at once, and the words of the agent's `failed` word that come after it ([Command interrupted], exit 130) are not added"),
        ("T4", "history", "live, the row says stopped, as the person stopped the turn; a session that is loaded has only the agent's record of the command, which says failed with its words"),
    ] },
    Case { name: "hermes-0.23.2-search-run-read-write", vendor: VendorId::Hermes, no_row: &[], at_work: &[], known: &[
        ("T5", "history", "its row shows the change that the person was asked about while the Thread is live; a session that is loaded has no question to take it from"),
        ("T6", "history", "the question about the write of the protected file: its row, with the change, is the live Thread's own; a session that is loaded is told only the bare end of the call"),
        ("T7", "history", "the same for the question that the agent words about the protected file"),
    ] },
    Case { name: "hermes-0.23.2-sleep-second-prompt", vendor: VendorId::Hermes, no_row: &[], at_work: &[], known: &[] },
    Case { name: "hermes-0.23.2-tool-search", vendor: VendorId::Hermes, no_row: &[], at_work: &[], known: &[] },
    Case { name: "hermes-1.0.0-edit", vendor: VendorId::Hermes, no_row: &[], at_work: &[], known: &[
        ("T4", "history", "its row shows the change that the person was asked about (T5) while the Thread is live, though the write names the file by a short path and the question by a whole one; a session that is loaded has no question to take it from"),
        ("T6", "history", "the same for the patch (asked about in T7)"),
        ("T5", "history", "the question about the write: its row, with the whole file as the change, is the live Thread's own; a session that is loaded is told only the bare end of the call"),
        ("T7", "history", "the same for the question about the patch"),
    ] },
    Case { name: "hermes-1.0.0-history", vendor: VendorId::Hermes, no_row: &[], at_work: &[], known: &[
        ("T3", "history", "its row shows the change that the person was asked about (T4) while the Thread is live; a session that is loaded has no question to take it from"),
        ("T4", "history", "the question about the write: its row, with the whole file as the change, is the live Thread's own; a session that is loaded is told only the bare end of the call"),
    ] },
    Case { name: "hermes-1.0.0-image", vendor: VendorId::Hermes, no_row: &[], at_work: &[], known: &[] },
    Case { name: "hermes-1.0.0-plan", vendor: VendorId::Hermes, no_row: &[], at_work: &[], known: &[] },
    Case { name: "opencode-1.19.5-background-command", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[] },
    Case { name: "opencode-1.19.5-long-command", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[] },
    Case { name: "opencode-2.x-think-read-other", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[
        ("T1", "state", "by design: the wire's `completed` is only the launch of a helper that works apart, so the card is held at work for the helper's own word and the turn after ends it as stopped (`holds_helpers_by_turn`)"),
        ("T2", "state", "by design, as T1"),
        ("T5", "state", "by design, as T1: the helper that the last turn launched is still held at work when the recording ends"),
        ("T5", "history", "live, the card of the last turn's helper is at work, as the helper may still run; a session that is loaded has no helper left to wait for and says stopped"),
    ] },
    Case { name: "opencode-2.x-think-stop", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[
        ("T1", "state", "by design: a helper that was running when the turn was stopped is held at work for the helper's own word (`holds_helpers_by_turn`)"),
        ("T1", "history", "live, the card is at work, as the helper may still run; a session that is loaded has no helper left to wait for and says stopped"),
    ] },
    Case { name: "opencode-2026-12-11-edit", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[] },
    Case { name: "opencode-2026-12-11-edit-6a8f", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[] },
    Case { name: "opencode-2026-12-11-edit-d7d0", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[] },
    Case { name: "opencode-2026-12-11-history", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[] },
    Case { name: "opencode-2026-12-11-image", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[] },
    Case { name: "opencode-2026-12-11-image-55db", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[] },
    Case { name: "opencode-2026-12-11-question", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[] },
    Case { name: "opencode-2026-12-11-question-36d0", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[] },
    Case { name: "opencode-2026-12-11-question-ebd1", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[] },
    Case { name: "opencode-2026-12-11-search", vendor: VendorId::OpenCode, no_row: &[], at_work: &[], known: &[] },
];

// ---- the recording

/// One line of a recording: when, which way, what.
struct Rec {
    at: f64,
    way: char,
    line: Value,
}

fn read(name: &str) -> Vec<Rec> {
    let path = folder().join(format!("{name}.jsonl"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{name}: {} is not read: {error}", path.display()));
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .enumerate()
        .map(|(number, line)| {
            let record: Value = serde_json::from_str(line).unwrap_or_else(|error| panic!("{name} line {}: {error}", number + 1));
            let way = record["d"].as_str().and_then(|way| way.chars().next()).unwrap_or('?');
            let line = record["line"].as_str().and_then(|text| serde_json::from_str(text).ok()).unwrap_or(Value::Null);
            Rec { at: record["t"].as_f64().unwrap_or(0.0), way, line }
        })
        .collect()
}

/// What happens in a replay, in order.
enum Step {
    /// A message or a request of the agent's.
    Agent(Value),
    /// The agent's answer to the request that the window made: the `nth` request of this method. Its id is the engine's own.
    Reply { method: String, nth: usize, body: Value },
    /// The person says this.
    Say(String),
    /// The person stops the turn.
    Stop,
    /// The person takes the offer `option` of the agent's request `request`.
    Answer { request: Value, option: String },
    /// A silence of the recording, in seconds.
    Wait(f64),
}

/// The words of a prompt that the window sent.
fn words_of(prompt: &Value) -> String {
    let blocks = prompt["params"]["prompt"].as_array().cloned().unwrap_or_default();
    let said: Vec<&str> = blocks.iter().filter(|block| block["type"] == "text").filter_map(|block| block["text"].as_str()).collect();
    said.join("\n")
}

fn steps_of(recs: &[Rec]) -> Vec<Step> {
    let mut steps = Vec::new();
    // How many requests of each method the window made so far, and the method and number of each by its id.
    let mut made: HashMap<String, usize> = HashMap::new();
    let mut asked: HashMap<String, (String, usize)> = HashMap::new();
    let mut last = 0.0_f64;
    for rec in recs {
        let gap = rec.at - last;
        last = rec.at;
        if gap >= 0.5 && matches!(rec.way, '<' | '>') {
            steps.push(Step::Wait(gap));
        }
        let line = &rec.line;
        let method = line["method"].as_str().unwrap_or_default();
        match rec.way {
            '>' if !method.is_empty() => {
                if let Some(id) = line.get("id").filter(|id| !id.is_null()) {
                    let count = made.entry(method.to_string()).or_insert(0);
                    asked.insert(id.to_string(), (method.to_string(), *count));
                    *count += 1;
                }
                match method {
                    "session/prompt" => steps.push(Step::Say(words_of(line))),
                    "session/cancel" => steps.push(Step::Stop),
                    _ => {}
                }
            }
            '>' => {
                if let Some(option) = line["result"]["outcome"]["optionId"].as_str() {
                    steps.push(Step::Answer { request: line["id"].clone(), option: option.to_string() });
                }
            }
            '<' if method.is_empty() => {
                if let Some((method, nth)) = line.get("id").and_then(|id| asked.get(&id.to_string())) {
                    steps.push(Step::Reply { method: method.clone(), nth: *nth, body: line.clone() });
                }
            }
            '<' => steps.push(Step::Agent(line.clone())),
            _ => {}
        }
    }
    steps
}

/// The session that the recording began: the one the agent named in its answer to `session/new`.
fn main_session(steps: &[Step]) -> String {
    let began = steps.iter().find_map(|step| match step {
        Step::Reply { method, body, .. } if matches!(method.as_str(), "session/new" | "session/load" | "session/fork") => {
            body["result"]["sessionId"].as_str().map(str::to_string)
        }
        _ => None,
    });
    began
        .or_else(|| {
            steps.iter().find_map(|step| match step {
                Step::Agent(line) if line["method"] == "session/update" => line["params"]["sessionId"].as_str().map(str::to_string),
                _ => None,
            })
        })
        .unwrap_or_default()
}

// ---- the replay

/// A Thread that is run on a recording: the engine, and the log that the window makes of what the engine tells it.
struct Rig {
    talk: Talk,
    clock: Duration,
    log: chat::ChatLog,
    /// The asks that the window was told of since the last message of the agent, the newest last.
    fresh: Vec<u64>,
    /// The asks that a request of the agent made: the request's id, the ask's number, and the ids of its offers in the order they were told.
    asks: Vec<(Value, u64, Vec<String>)>,
    /// What the replay could not do, in words.
    left_out: Vec<String>,
}

impl Rig {
    fn new(vendor: VendorId, resume: Option<String>) -> Rig {
        let spec = vendor.spec();
        let mut opts = parse_args(&[spec.tui_binary.to_string()], true, false, 80).unwrap_or_else(|error| panic!("{} parse_args failed: {error}", spec.key));
        opts.cwd = PathBuf::from("/tmp/work");
        opts.chat = true;
        opts.approve = Approve::Ask;
        opts.prompt = None;
        opts.once = false;
        opts.resume = resume;
        let mut rig = Rig { talk: Talk::new(opts), clock: Duration::from_secs(1), log: chat::ChatLog::default(), fresh: Vec::new(), asks: Vec::new(), left_out: Vec::new() };
        rig.feed(Ev::Start);
        rig
    }

    /// One event goes to the engine at the moment of the replay's clock, and what the engine tells the window goes into the log.
    fn feed(&mut self, ev: Ev) {
        // `Talk::ev` moves its own clock on by 50 ms before the event: it is set that far back.
        self.talk.now = self.clock.saturating_sub(Duration::from_millis(50));
        self.talk.ev(ev);
        for event in self.talk.heard() {
            if let chat::Event::Ask { id, .. } = &event {
                self.fresh.push(*id);
            }
            self.log.apply(event);
        }
    }

    /// A silence: the time goes on a second at a time, and the engine is ticked at each, as the program ticks it while a Thread waits.
    fn wait(&mut self, by: Duration) {
        let mut left = by;
        while !left.is_zero() {
            let step = left.min(Duration::from_secs(1));
            self.clock += step;
            left -= step;
            self.feed(Ev::Tick);
        }
    }

    fn input(&mut self, input: chat::Input) {
        self.feed(Ev::Key(Key::Chat(chat::input_json(&input))));
    }

    fn agent(&mut self, line: Value) {
        let Some(message) = parse(&line.to_string()) else {
            self.left_out.push(format!("a line that is no message: {line}"));
            return;
        };
        let request: Option<(Value, Vec<String>)> = (line["method"] == "session/request_permission").then(|| {
            let offers = line["params"]["options"].as_array().cloned().unwrap_or_default();
            let ids = offers.iter().filter_map(|offer| offer["optionId"].as_str().map(str::to_string)).collect();
            (line["id"].clone(), ids)
        });
        self.fresh.clear();
        self.feed(Ev::Agent(message));
        if let Some((request, ids)) = request
            && let Some(&ask) = self.fresh.last()
        {
            self.asks.push((request, ask, ids));
        }
    }

    fn answer(&mut self, request: &Value, option: &str) {
        let Some((_, ask, ids)) = self.asks.iter().find(|(wire, _, _)| wire == request).cloned() else {
            self.left_out.push(format!("an answer to the request {request}, which the Thread never asked"));
            return;
        };
        let Some(choice) = ids.iter().position(|id| id == option) else {
            self.left_out.push(format!("an answer {option} that the request {request} did not offer"));
            return;
        };
        self.input(chat::Input::Answer { ask, choice: Some(choice) });
    }

    /// The id that the engine gave the `nth` request of `method` that it sent.
    fn engine_id(&self, method: &str, nth: usize) -> Option<u64> {
        self.talk.sent.iter().filter(|frame| frame["method"] == method).nth(nth).and_then(|frame| frame["id"].as_u64())
    }

    fn run(&mut self, steps: &[Step]) {
        for step in steps {
            match step {
                Step::Wait(secs) => self.wait(Duration::from_secs_f64(*secs)),
                Step::Say(text) => self.input(chat::Input::Say { text: text.clone(), files: Vec::new() }),
                Step::Stop => self.input(chat::Input::Cancel),
                Step::Answer { request, option } => self.answer(request, option),
                Step::Reply { method, nth, body } => match self.engine_id(method, *nth) {
                    Some(id) => {
                        let mut line = body.clone();
                        line["id"] = json!(id);
                        self.agent(line);
                    }
                    None => self.left_out.push(format!("an answer to {method} number {nth}, which the engine never sent")),
                },
                Step::Agent(line) => self.agent(line.clone()),
            }
        }
        // The window stays open after the last line of a recording: a turn that the agent began by itself ends when it has been quiet.
        self.wait(Duration::from_secs(15));
    }
}

fn rows_of(log: &chat::ChatLog) -> Vec<&chat::Tool> {
    log.items.iter().filter_map(|item| if let chat::Item::Tool(tool) = item { Some(tool) } else { None }).collect()
}

// ---- what the wire says of each call

/// A call of the agent's, as its frames say it all together.
#[derive(Default, Clone, Debug)]
struct WireCall {
    id: String,
    kind: String,
    title: String,
    /// The last status that the wire gave; one that ended the call stays.
    status: String,
    /// A frame of it came in the session of the Thread (the frames of a helper's own session are the helper's).
    ours: bool,
    /// The agent asked to be let make it.
    asked: bool,
    /// Its updates printed words that a row can show.
    words: bool,
    /// Its updates carry the change that it makes.
    diff: bool,
    /// The agent's request to be let make it carries the change.
    asked_diff: bool,
    /// The files it names.
    paths: Vec<String>,
    command: String,
}

fn ended(status: &str) -> bool {
    matches!(status, "completed" | "failed")
}

fn blank(value: &Value) -> bool {
    value.as_str().is_none_or(|text| text.trim().is_empty())
}

/// Whether the frame of a call says words that a row shows: text in its content, a result that is a text or has one of the keys that the engine reads
/// (`dialect::output_of`), or output that streams (`_meta.terminal_output_delta`).
fn prints_words(call: &Value) -> bool {
    let in_content = call["content"]
        .as_array()
        .is_some_and(|blocks| blocks.iter().any(|block| block["type"] == "content" && block["content"]["type"] == "text" && !blank(&block["content"]["text"])));
    let raw = &call["rawOutput"];
    let in_raw = match raw {
        Value::String(text) => !text.trim().is_empty(),
        Value::Object(_) => ["output_for_prompt", "output", "content", "error"].iter().any(|key| !blank(&raw[*key])) || !blank(&raw["Content"]["content"]),
        _ => false,
    };
    let streamed = ["terminal_output_delta", "terminal_output", "mcp_output_delta"].iter().any(|key| {
        let said = &call["_meta"][*key];
        !blank(said) || !blank(&said["data"])
    });
    in_content || in_raw || streamed
}

fn has_diff(call: &Value) -> bool {
    call["content"].as_array().is_some_and(|blocks| blocks.iter().any(|block| block["type"] == "diff"))
}

fn paths_of(call: &Value, into: &mut Vec<String>) {
    let mut add = |path: &Value| {
        if let Some(path) = path.as_str().filter(|path| !path.is_empty())
            && !into.iter().any(|known| known == path)
        {
            into.push(path.to_string());
        }
    };
    for place in call["locations"].as_array().into_iter().flatten() {
        add(&place["path"]);
    }
    for block in call["content"].as_array().into_iter().flatten() {
        if block["type"] == "diff" {
            add(&block["path"]);
        }
    }
    for key in ["path", "file_path", "filePath", "Path", "absolute_path", "target_file", "AbsolutePath", "TargetFile"] {
        add(&call["rawInput"][key]);
    }
}

/// The command of a call: the string it was given, or the last word of a list that a shell is run with (`["bash", "-lc", "sleep 3"]`).
fn command_of(call: &Value) -> String {
    let input = &call["rawInput"];
    let text = ["command", "cmd", "CommandLine", "command_line"].iter().find_map(|key| input[*key].as_str().map(str::to_string));
    text.or_else(|| ["command", "cmd"].iter().find_map(|key| input[*key].as_array().and_then(|parts| parts.last()).and_then(Value::as_str).map(str::to_string))).unwrap_or_default()
}

fn wire_calls(steps: &[Step]) -> Vec<WireCall> {
    let session = main_session(steps);
    let mut order: Vec<String> = Vec::new();
    let mut calls: HashMap<String, WireCall> = HashMap::new();
    for step in steps {
        let Step::Agent(line) = step else { continue };
        let (call, ours, asked) = match line["method"].as_str() {
            Some("session/update") => {
                let update = &line["params"]["update"];
                if !matches!(update["sessionUpdate"].as_str(), Some("tool_call" | "tool_call_update")) {
                    continue;
                }
                (update, line["params"]["sessionId"] == session.as_str(), false)
            }
            Some("session/request_permission") => (&line["params"]["toolCall"], true, true),
            _ => continue,
        };
        let Some(id) = call["toolCallId"].as_str() else { continue };
        if !calls.contains_key(id) {
            order.push(id.to_string());
        }
        let entry = calls.entry(id.to_string()).or_insert_with(|| WireCall { id: id.to_string(), ..WireCall::default() });
        entry.ours |= ours;
        entry.asked |= asked;
        if let Some(kind) = call["kind"].as_str().filter(|kind| !kind.is_empty()) {
            entry.kind = kind.to_string();
        }
        if let Some(title) = call["title"].as_str().filter(|title| !title.is_empty()) {
            entry.title = title.to_string();
        }
        if let Some(status) = call["status"].as_str().filter(|status| !status.is_empty())
            && (!ended(&entry.status) || ended(status))
        {
            entry.status = status.to_string();
        }
        if asked {
            entry.asked_diff |= has_diff(call);
        } else {
            entry.words |= prints_words(call);
            entry.diff |= has_diff(call);
        }
        paths_of(call, &mut entry.paths);
        if entry.command.is_empty() {
            entry.command = command_of(call);
        }
    }
    order.into_iter().filter_map(|id| calls.remove(&id)).filter(|call| call.ours).collect()
}

// ---- what the rows must be

/// Everything a row says, in lower case, for a test that asks whether it says a word.
fn row_words(row: &chat::Tool) -> String {
    let mut words = vec![row.title.clone()];
    words.extend(row.args.clone());
    words.extend(row.purpose.clone());
    for detail in row.details.iter().chain(row.whole.iter()) {
        if let chat::Detail::Output(line) | chat::Detail::File(line) = detail {
            words.push(line.clone());
        }
    }
    words.join("\n").to_lowercase()
}

/// The words of the call that its row must say at least one of: a word of the command that was run, the name of the file that was read or changed.
fn needles_of(call: &WireCall) -> Vec<String> {
    match call.kind.as_str() {
        "execute" => call
            .command
            .split_whitespace()
            .map(|word| word.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | ';' | '(' | ')')))
            .filter(|word| word.len() >= 2 && word.chars().any(char::is_alphanumeric))
            .take(3)
            .map(str::to_lowercase)
            .collect(),
        "read" | "edit" | "delete" | "move" => call
            .paths
            .first()
            .and_then(|path| path.rsplit('/').find(|part| !part.is_empty()))
            .filter(|name| name.len() >= 2)
            .map(|name| vec![name.to_lowercase()])
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn row_for<'a>(rows: &[&'a chat::Tool], id: &str) -> Option<&'a chat::Tool> {
    let child = format!(":{id}");
    rows.iter().copied().find(|row| row.id == id).or_else(|| rows.iter().copied().find(|row| row.id.ends_with(&child)))
}

fn has_file(row: &chat::Tool) -> bool {
    row.details.iter().chain(row.whole.iter()).any(|detail| matches!(detail, chat::Detail::File(_)))
}

fn sheet(row: &chat::Tool) -> String {
    format!(
        "row {} kind={} {:?} title={:?} details={} whole={} args={:?} purpose={:?}",
        row.id,
        row.kind,
        row.state,
        row.title,
        row.details.len(),
        row.whole.len(),
        row.args,
        row.purpose
    )
}

/// What is wrong with the rows that the Thread made of a recording: the call, the rule it breaks and what is wrong. The rules:
/// `no-row` (a call of a core kind has no row), `twice` (two rows have one id), `open` (the agent never ends a call and the case does not say so),
/// `state` (the row ends otherwise than the wire ends the call), `title` (a core row has no words of its own), `output` (the call printed words and the
/// row shows none), `diff` (the call carries a change and the row shows none), `diff-lost` (an edit that was asked about with its change is made by
/// a call that has none, and its row shows none), `shown` (the row says neither the command that was run nor the file that was read or changed).
fn problems_of(wire: &[WireCall], log: &chat::ChatLog, case: &Case) -> Vec<(String, &'static str, String)> {
    let rows = rows_of(log);
    let mut found: Vec<(String, &'static str, String)> = Vec::new();
    for call in wire {
        let mut say = |rule: &'static str, words: String| found.push((call.id.clone(), rule, words));
        let core = CORE.contains(&call.kind.as_str());
        let times = rows.iter().filter(|row| row.id == call.id).count();
        if times > 1 {
            say("twice", format!("{times} rows have this id"));
        }
        if !ended(&call.status) && !case.at_work.iter().any(|(id, _)| *id == call.id) {
            say("open", format!("the agent never ends this call ({}, status {:?}) and the case does not say so", call.kind, call.status));
        }
        let Some(row) = row_for(&rows, &call.id) else {
            if core && !case.no_row.contains(&call.id.as_str()) {
                say("no-row", format!("a {} call that is named {:?} has no row", call.kind, call.title));
            }
            continue;
        };
        if call.status == "completed" && !matches!(row.state, chat::ToolState::Done) {
            say("state", format!("the wire says completed: {}", sheet(row)));
        }
        if call.status == "failed" && !matches!(row.state, chat::ToolState::Failed | chat::ToolState::Stopped) {
            say("state", format!("the wire says failed: {}", sheet(row)));
        }
        if core && (row.title.trim().is_empty() || row.title.trim() == "tool call") {
            say("title", format!("a {} row with no words of its own: {}", call.kind, sheet(row)));
        }
        if core && ended(&call.status) && call.words && row.details.is_empty() && row.whole.is_empty() {
            say("output", format!("the call printed words and the row shows none: {}", sheet(row)));
        }
        if call.status == "completed" && call.diff && !has_file(row) {
            say("diff", format!("the call carries its change and the row shows none: {}", sheet(row)));
        }
        if call.status == "completed" && call.kind == "edit" && !call.diff && !has_file(row) {
            let asked_with_its_change = wire.iter().find(|other| {
                other.id != call.id && other.asked_diff && other.kind == "edit" && other.paths.iter().any(|path| call.paths.contains(path))
            });
            if let Some(other) = asked_with_its_change {
                say("diff-lost", format!("the change was asked about under {} and the call that made it shows none: {}", other.id, sheet(row)));
            }
        }
        if core {
            let needles = needles_of(call);
            let said = row_words(row);
            if !needles.is_empty() && !needles.iter().any(|needle| said.contains(needle.as_str())) {
                say("shown", format!("the row says none of {needles:?}: {}", sheet(row)));
            }
        }
    }
    found
}

/// The problems of a case that its table does not know of, as lines for a failure; and the lines of the table that no longer hold.
fn unknown_of(case: &Case, found: &[(String, &'static str, String)]) -> Vec<String> {
    found
        .iter()
        .filter(|(call, rule, _)| !case.known.iter().any(|(known_call, known_rule, _)| known_call == call && known_rule == rule))
        .map(|(call, rule, words)| format!("{} {call} [{rule}] {words}", case.name))
        .collect()
}

fn mended_of(case: &Case, found: &[(String, &'static str, String)]) -> Vec<String> {
    case.known
        .iter()
        .filter(|(_, rule, _)| *rule != "history")
        .filter(|(call, rule, _)| !found.iter().any(|(found_call, found_rule, _)| found_call == call && found_rule == rule))
        .map(|(call, rule, what)| format!("{} {call} [{rule}] is mended ({what}): take it out of `known`", case.name))
        .collect()
}

/// Runs every recording and says what is wrong with its rows.
fn rows_problems() -> (Vec<String>, Vec<String>) {
    rows_problems_of(CASES, |case| steps_of(&read(case.name)))
}

/// Runs the cases that `steps` makes the moves of, and says what is wrong with their rows.
fn rows_problems_of(cases: &[Case], steps: impl Fn(&Case) -> Vec<Step>) -> (Vec<String>, Vec<String>) {
    let mut wrong = Vec::new();
    let mut mended = Vec::new();
    for case in cases {
        let steps = steps(case);
        let wire = wire_calls(&steps);
        let mut rig = Rig::new(case.vendor, None);
        rig.run(&steps);
        let found = problems_of(&wire, &rig.log, case);
        wrong.extend(unknown_of(case, &found));
        mended.extend(mended_of(case, &found));
    }
    (wrong, mended)
}

#[test]
fn every_call_of_every_recording_is_a_row_that_says_what_the_agent_said_of_it() {
    let (wrong, mended) = rows_problems();
    for line in &mended {
        println!("{line}");
    }
    assert!(wrong.is_empty(), "{} things are wrong with the rows that the recordings make:\n{}", wrong.len(), wrong.join("\n"));
}

// ---- the same frames, told as history

/// The frames of a recording as an agent tells them when its session is loaded again: what it said, in its order, with no request of its own and no move
/// of the person, then the answer to the load.
fn as_history(steps: &[Step]) -> Vec<Step> {
    let mut told = Vec::new();
    let mut answer = None;
    for step in steps {
        match step {
            Step::Reply { method, nth: 0, body } if method == "initialize" => {
                let mut body = body.clone();
                body["result"]["agentCapabilities"]["loadSession"] = json!(true);
                told.push(Step::Reply { method: method.clone(), nth: 0, body });
            }
            Step::Reply { method, nth: 0, body } if method == "session/new" => answer = Some(body.clone()),
            // Every notice of the agent, and none of its requests: a request is of the person's turn, and a notice is what the agent says of the session.
            Step::Agent(line) if line["method"].is_string() && line.get("id").is_none_or(Value::is_null) => told.push(Step::Agent(line.clone())),
            _ => {}
        }
    }
    if let Some(body) = answer {
        told.push(Step::Reply { method: "session/load".to_string(), nth: 0, body });
    }
    told
}

/// What a row is, before what it says: which call, of which kind, and how it stands.
fn head_of(row: &chat::Tool) -> String {
    format!("{} {} {:?}", row.id, row.kind, row.state)
}

/// What a row says, to be held against the same row in another Thread: its title, what it printed and what it was given.
fn body_of(row: &chat::Tool) -> String {
    format!("{:?} {:?} {:?} {:?} {:?}", row.title, row.details, row.whole, row.args, row.parent)
}

fn history_problems() -> Vec<String> {
    history_problems_of(CASES, |case| steps_of(&read(case.name)))
}

/// What is not the same in a Thread that is loaded again as in the one that was live, for the cases that `steps` makes the moves of.
fn history_problems_of(cases: &[Case], steps: impl Fn(&Case) -> Vec<Step>) -> Vec<String> {
    let mut wrong = Vec::new();
    for case in cases {
        let steps = steps(case);
        let wire = wire_calls(&steps);
        let mut live = Rig::new(case.vendor, None);
        live.run(&steps);
        let mut back = Rig::new(case.vendor, Some(main_session(&steps)));
        back.run(&as_history(&steps));
        let (live_rows, back_rows) = (rows_of(&live.log), rows_of(&back.log));
        for call in wire.iter().filter(|call| ended(&call.status)) {
            if case.known.iter().any(|(known_call, rule, _)| *known_call == call.id && *rule == "history") {
                continue;
            }
            let (Some(told), Some(loaded)) = (row_for(&live_rows, &call.id), row_for(&back_rows, &call.id)) else {
                // The approval that a call is asked by is not told again by an agent that loads a session: the row of an approval is the live Thread's own.
                if row_for(&live_rows, &call.id).is_some() && !call.asked {
                    wrong.push(format!("{} {} has a row live and none in the history", case.name, call.id));
                }
                continue;
            };
            // What a person was asked about is shown with the question while it is live (the change, the plan): after the load the row says what the agent says of it.
            let same = head_of(told) == head_of(loaded) && (call.asked || body_of(told) == body_of(loaded));
            if !same {
                wrong.push(format!("{} {}: live {}\n    history {}", case.name, call.id, sheet(told), sheet(loaded)));
            }
        }
    }
    wrong
}

#[test]
fn a_session_that_is_loaded_again_shows_the_rows_it_showed_live() {
    let wrong = history_problems();
    assert!(wrong.is_empty(), "{} rows are not the same live and in history:\n{}", wrong.len(), wrong.join("\n"));
}

// ---- the files

fn recordings() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder())
        .expect("the folder of the recordings")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| name.ends_with(".jsonl"))
        .map(|name| name.trim_end_matches(".jsonl").to_string())
        .collect();
    names.sort();
    names
}

/// What is wrong between the table and the folder; a second start (`NAME-reopen`) has no case of its own, the case of `NAME` runs it (`reopen.rs`).
fn missing_cases() -> Vec<String> {
    let mut named: Vec<String> = CASES.iter().map(|case| case.name.to_string()).collect();
    named.sort();
    reopen::missing_of(&named, &recordings())
}

#[test]
fn every_recording_has_a_case_and_every_case_its_recording() {
    let wrong = missing_cases();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The recordings that hold a line of the wire whose value the recorder left as `<removed>` between no quotes, and that are owed the scrub that the older ones have (`null` in its place): the replay drops such a
/// line without a word and with `initialize` gone the engine is never started, so their rows prove nothing yet, and their first run of the table is owed with it (what it finds is the case's `known`). A recording that is
/// not named here and has such a line fails the two tests below.
const UNSCRUBBED: &[&str] = &[
    "antigravity-2026-12-10-history",
    "antigravity-2026-12-10-image-8302",
    "antigravity-2026-12-10-image",
    "antigravity-2026-12-11-edit",
    "claude-2026-12-10-history",
    "claude-2026-12-10-image",
    "claude-2026-12-10-permission",
    "claude-2026-12-10-plan",
    "claude-2026-12-11-edit-d6e9",
    "claude-2026-12-11-edit",
    "codex-2026-12-10-history",
    "codex-2026-12-10-image",
    "codex-2026-12-10-read",
    "codex-2026-12-10-search",
    "codex-2026-12-11-edit-2e74",
    "codex-2026-12-11-edit-45c9",
    "codex-2026-12-11-edit",
    "devin-2026-12-11-edit-8384",
    "devin-2026-12-11-edit-f909",
    "devin-2026-12-11-edit",
    "devin-2026-12-11-history",
    "devin-2026-12-11-image-1a9c",
    "devin-2026-12-11-image",
    "devin-2026-12-11-plan-mode-approve-8e18",
    "devin-2026-12-11-plan-mode-approve",
    "devin-2026-12-11-plan-mode-reject",
    "devin-2026-12-11-plan",
    "devin-2026-12-11-question-8759",
    "devin-2026-12-11-question",
    "devin-2026-12-11-search",
    "droid-2026-12-10-edit",
    "droid-2026-12-10-history",
    "droid-2026-12-10-plan",
    "droid-2026-12-11-edit-898b",
    "droid-2026-12-11-edit",
    "dsh-0.0.1-command",
    "dsh-0.0.1-edit-3bc8",
    "dsh-0.0.1-edit-d461",
    "dsh-0.0.1-edit",
    "dsh-0.0.1-history",
    "dsh-0.0.1-plan",
    "dsh-0.0.1-read",
    "dsh-0.0.1-search",
    "gemini-2026-12-11-edit",
    "gemini-2026-12-11-history",
    "gemini-2026-12-11-image-e974",
    "gemini-2026-12-11-image",
    "gemini-2026-12-11-plan",
    "gemini-2026-12-11-search",
    "grok-2026-12-11-edit",
    "grok-2026-12-11-history",
    "grok-2026-12-11-image",
    "hermes-1.0.0-edit",
    "hermes-1.0.0-history",
    "hermes-1.0.0-image",
    "hermes-1.0.0-plan",
    "opencode-2026-12-11-edit-6a8f",
    "opencode-2026-12-11-edit-d7d0",
    "opencode-2026-12-11-edit",
    "opencode-2026-12-11-history",
    "opencode-2026-12-11-image-55db",
    "opencode-2026-12-11-image",
    "opencode-2026-12-11-question-36d0",
    "opencode-2026-12-11-question-ebd1",
    "opencode-2026-12-11-question",
    "opencode-2026-12-11-search",
];

/// Every line that a recording has of the wire is JSON: a line that the replay cannot read is dropped without a word, and with the first lines gone the engine is never started (its `initialize` was never
/// answered), so the rows that it makes are no rows of a Thread that works. The recorder took a value out where its key looked like a secret and left `<removed>` in its place.
#[test]
fn every_line_that_a_recording_has_of_the_wire_is_json() {
    let mut wrong = Vec::new();
    for name in recordings().into_iter().filter(|name| !UNSCRUBBED.contains(&name.as_str())) {
        let text = std::fs::read_to_string(folder().join(format!("{name}.jsonl"))).expect("the recording");
        for (number, line) in text.lines().filter(|line| !line.trim().is_empty()).enumerate() {
            let record: Value = serde_json::from_str(line).unwrap_or_else(|error| panic!("{name} line {}: {error}", number + 1));
            let of_the_wire = matches!(record["d"].as_str(), Some("<") | Some(">"));
            if of_the_wire && record["line"].as_str().and_then(|text| serde_json::from_str::<Value>(text).ok()).is_none() {
                wrong.push(format!("{name} line {}: the line of the wire is no JSON (scrub `<removed>` to `null` in the file, or name the recording in UNSCRUBBED)", number + 1));
            }
        }
    }
    assert!(wrong.is_empty(), "{} lines are dropped by the replay:\n{}", wrong.len(), wrong.join("\n"));
}

/// An answer that a replay leaves out on purpose: the answer to a setting that the person changed (the replay makes no move of the person's but a message, a Stop and an answer), and the answers of the
/// second connection of the one recording whose program was begun again after a Stop (the replay does not end the first).
fn is_left_out_on_purpose(case: &str, left: &str) -> bool {
    left.starts_with("an answer to session/set_")
        || (case == "gemini-0.68.0-read-permission-cancel" && (left.starts_with("an answer to initialize number 1,") || left.starts_with("an answer to session/new number 1,")))
}

/// The replay answers what the engine asks, in the order the recording has it: an answer to a request that the engine never sent is left out, and a Thread whose handshake did not happen has rows
/// that say nothing of a Thread that works.
#[test]
fn a_replay_leaves_out_no_answer_to_a_request_of_the_recording() {
    let mut wrong = Vec::new();
    for case in CASES.iter().filter(|case| !UNSCRUBBED.contains(&case.name)) {
        let steps = steps_of(&read(case.name));
        let mut live = Rig::new(case.vendor, None);
        live.run(&steps);
        let mut back = Rig::new(case.vendor, Some(main_session(&steps)));
        back.run(&as_history(&steps));
        for (way, rig) in [("live", &live), ("history", &back)] {
            wrong.extend(
                rig.left_out
                    .iter()
                    .filter(|left| left.starts_with("an answer to ") && !is_left_out_on_purpose(case.name, left))
                    .map(|left| format!("{} ({way}): {left}", case.name)),
            );
        }
    }
    assert!(wrong.is_empty(), "{} answers are left out:\n{}", wrong.len(), wrong.join("\n"));
}

/// The agents that are switched on for the Thread and have no recording here.
fn agents_without_recordings() -> Vec<&'static str> {
    let wanted = [
        VendorId::Antigravity,
        VendorId::Claude,
        VendorId::Codex,
        VendorId::Cursor,
        VendorId::Devin,
        VendorId::Droid,
        VendorId::Dsh,
        VendorId::Gemini,
        VendorId::Grok,
        VendorId::Hermes,
        VendorId::OpenCode,
    ];
    wanted.iter().filter(|vendor| !CASES.iter().any(|case| case.vendor == **vendor)).map(|vendor| vendor.spec().key).collect()
}

#[test]
fn every_agent_that_is_switched_on_for_the_thread_has_recordings_here() {
    let without = agents_without_recordings();
    assert!(without.is_empty(), "no recording of {without:?}: its rows are not held against its own wire");
}

fn leaks_of_the_files() -> Vec<String> {
    let mut problems = Vec::new();
    for name in recordings() {
        let text = std::fs::read_to_string(folder().join(format!("{name}.jsonl"))).unwrap_or_else(|error| panic!("{name} is not read: {error}"));
        problems.extend(wire_problems(&name, &text));
    }
    problems
}

#[test]
fn the_recordings_hold_nothing_of_a_person() {
    let problems = leaks_of_the_files();
    assert!(problems.is_empty(), "a recording holds what is of a person; scrub it (tools/wires/scrub.py) before it is committed:\n{}", problems.join("\n"));
}

/// What the scrub of the recordings says of them, where python can be run: its words when it would still change one.
fn scrub_problems() -> Option<String> {
    let files: Vec<String> = recordings().iter().map(|name| folder().join(format!("{name}.jsonl")).to_string_lossy().to_string()).collect();
    let script = crate::testkit::tree::root().join("tools/wires/scrub.py").to_string_lossy().to_string();
    let mut args = vec![script.as_str(), "--check"];
    args.extend(files.iter().map(String::as_str));
    match python(&args) {
        Some((false, said)) => Some(said),
        _ => None,
    }
}

#[test]
fn the_recordings_are_their_own_scrub() {
    let said = scrub_problems();
    assert!(said.is_none(), "a recording is not what its own scrub is (an id, a folder or a name that the scrub would still change):\n{}", said.unwrap_or_default());
}

// ---- a write that was approved in a call of its own

/// What is wrong with the row of the file that Hermes Agent wrote after it was approved: the change that it was asked about is on the row of the write.
fn hermes_write_problems() -> Vec<String> {
    let steps = steps_of(&read("hermes-0.23.2-search-run-read-write"));
    let Some(file) = wire_calls(&steps).into_iter().find(|call| call.id == "T5").and_then(|call| call.paths.first().cloned()) else {
        return vec!["the recording has no write under the id T5".to_string()];
    };
    let name = file.rsplit('/').next().unwrap_or(&file).to_string();
    let mut rig = Rig::new(VendorId::Hermes, None);
    rig.run(&steps);
    let rows = rows_of(&rig.log);
    let Some(write) = rows.iter().find(|row| row.id == "T5") else {
        return vec!["the write that was approved has no row".to_string()];
    };
    let mut wrong = Vec::new();
    if !write.details.iter().any(|detail| matches!(detail, chat::Detail::File(shown) if shown.ends_with(&name))) {
        wrong.push(format!("the file that was changed ({name}) is not on the row: {}", sheet(write)));
    }
    if !write.details.iter().any(|detail| matches!(detail, chat::Detail::Added(_))) {
        wrong.push(format!("the lines that were added are not on the row: {}", sheet(write)));
    }
    wrong
}

#[test]
fn the_write_that_hermes_was_approved_shows_the_change_it_was_asked_with() {
    let wrong = hermes_write_problems();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// ---- what the rows of a call that nothing knows say

/// The rows that a Thread makes of the frames that its agent says of one session, as a window folds them, after the turn they are in has ended.
fn rows_of_frames(frames: &[Value]) -> Vec<chat::Tool> {
    let mut talk = thread();
    for frame in frames {
        talk.update(frame.clone());
    }
    let prompt = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn"}}));
    let log = crate::testkit::small::log_of(talk.heard());
    rows_of(&log).into_iter().cloned().collect()
}

fn invented(id: &str, kind: &str, title: &str) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": id, "kind": kind, "title": title, "status": "in_progress", "rawInput": {"flux": 3, "mode": "fast"}})
}

/// A call that was given nothing: no input at all.
fn bare(id: &str, kind: &str, title: &str) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": id, "kind": kind, "title": title, "status": "in_progress"})
}

fn ended_with(id: &str, more: Value) -> Value {
    let mut frame = json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed"});
    if let (Some(into), Some(from)) = (frame.as_object_mut(), more.as_object()) {
        into.extend(from.clone());
    }
    frame
}

/// The lines of what a row printed, as one text; none where the row is not there.
fn said_by(rows: &[chat::Tool], id: &str) -> Option<String> {
    let row = rows.iter().find(|row| row.id == id)?;
    let lines: Vec<&str> = row.details.iter().filter_map(|detail| if let chat::Detail::Output(line) = detail { Some(line.as_str()) } else { None }).collect();
    Some(lines.join("\n"))
}

/// What is wrong with the rows of four calls of a kind that no card knows: a plain row for each, with the agent's own kind and title, the words it printed, or else what it
/// gave back as text, or else what it was asked as text; and no words for a call that was given nothing and gave back nothing.
fn unknown_kind_problems() -> Vec<String> {
    let mut wrong = Vec::new();
    let rows = rows_of_frames(&[
        invented("z1", "zork", "Zork the flux"),
        ended_with("z1", json!({"content": [{"type": "content", "content": {"type": "text", "text": "zorked 3 fluxes"}}]})),
        invented("z2", "zork", "Zork the flux again"),
        ended_with("z2", json!({"rawOutput": {"zorked": 3, "fast": true}})),
        invented("z3", "zork", "Zork nothing"),
        ended_with("z3", json!({})),
        bare("z4", "zork", "Zork bare"),
        ended_with("z4", json!({})),
    ]);
    if rows.len() != 4 {
        wrong.push(format!("a call of a kind that nothing knows has a row, and one only: {} rows in {rows:?}", rows.len()));
        return wrong;
    }
    for row in &rows {
        if row.kind != "zork" {
            wrong.push(format!("the kind that the agent said is kept: {}", sheet(row)));
        }
        if !matches!(row.state, chat::ToolState::Done) {
            wrong.push(format!("the call ended well: {}", sheet(row)));
        }
        if !row.title.to_lowercase().contains("zork") {
            wrong.push(format!("the title is the agent's: {}", sheet(row)));
        }
    }
    if said_by(&rows, "z1").as_deref() != Some("zorked 3 fluxes") {
        wrong.push(format!("what the call printed is what its row shows: {:?}", said_by(&rows, "z1")));
    }
    match said_by(&rows, "z2") {
        Some(raw) if raw.contains("zorked") && raw.contains('3') && raw.contains("fast") => {}
        other => wrong.push(format!("what a call gave back is shown as text where it printed none: {other:?}")),
    }
    match said_by(&rows, "z3") {
        Some(asked) if asked.contains("flux") && asked.contains("mode") => {}
        other => wrong.push(format!("a call that gave back nothing shows what it was asked: {other:?}")),
    }
    if said_by(&rows, "z4").is_none_or(|said| !said.is_empty()) {
        wrong.push("a call that was given nothing and gave back nothing has a row and no words to show".to_string());
    }
    wrong
}

#[test]
fn a_call_of_a_kind_that_nothing_knows_is_a_plain_row_that_says_what_it_gave_back_or_was_asked() {
    let wrong = unknown_kind_problems();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What is wrong with the row of a call of a kind that the Thread knows and that gave back only a structure: it is shown as it was before, with no text made of it.
fn known_kind_problems() -> Vec<String> {
    let rows = rows_of_frames(&[invented("k1", "other", "Check the flux"), ended_with("k1", json!({"rawOutput": {"checked": {"count": 2}}}))]);
    match said_by(&rows, "k1") {
        Some(said) if said.is_empty() => Vec::new(),
        other => vec![format!("a call of the kind `other` that gave back a structure has no text made of it: {other:?} in {rows:?}")],
    }
}

#[test]
fn a_call_of_a_known_kind_that_gave_back_only_a_structure_stays_as_it_was() {
    let wrong = known_kind_problems();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// ---- the corpus traces of omp and pi

// omp and pi have no recording in `captures/`: what is kept of them is the corpus of `src/vendors/traces/` (README, groups 2 and 3), which is replayed there for its events (`trace_tests`, `trace_cells_tests`).
// Here the same traces are held against the rules above, so that a call of theirs is a row, ends once, and is the same row in a session that is loaded again. A trace has the agent's lines and, where a person was
// at the window, the person's moves (`{"person": ...}`) and the silences (`{"pause": ...}`); a trace with no move of the person's was recorded with the first message given at the start, which is said here as
// the one message of the replay.

/// The corpus traces that are run here: the card that reads each, and the same table of what the wire cannot say of itself (`Case`).
const TRACE_CASES: &[Case] = &[
    Case { name: "omp/omp_subagent", vendor: VendorId::Omp, no_row: &[], at_work: &[], known: &[] },
    Case { name: "pi/pi_todo", vendor: VendorId::Pi, no_row: &[], at_work: &[
        ("pi-s1", "a sub-agent that the trace shows at work (`in_progress`) and never ends: the trace stops with the turn, and a window that is shown a call of a turn that has a footer shows it as stopped (`Tree::state`)"),
    ], known: &[] },
];

/// The corpus traces of omp and pi that hold no call at all (the five commands of Pi's own that a person types): nothing in them is a row, so they have no case.
const TRACES_WITHOUT_CALLS: &[&str] = &["pi/pi_first"];

/// The folder of the corpus.
fn traces_folder() -> PathBuf {
    crate::testkit::tree::root().join("src/vendors/traces")
}

/// The message that a trace with none of the person's own is replayed with.
const TRACE_MESSAGE: &str = "Run what was recorded.";

/// The moves of a corpus trace: the agent's lines as they stand, the window's requests numbered as the README says (`initialize` is 1, `session/new` is 2, then one `session/prompt` for each message of the person),
/// the person's moves, and the silences.
fn steps_of_trace(name: &str) -> Vec<Step> {
    let path = traces_folder().join(format!("{name}.jsonl"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{name}: {} is not read: {error}", path.display()));
    let mut steps = Vec::new();
    // A trace that has no message of the person's was recorded with the first one given at the start: it is said as soon as the session is there.
    let says_itself = !text.contains("\"person\"");
    // The agent's last request for a leave, with the ids of what it offered: an `answer` of the person is the offer of that number.
    let mut offered: Option<(Value, Vec<String>)> = None;
    for (number, line) in text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty()) {
        let record: Value = serde_json::from_str(line).unwrap_or_else(|error| panic!("{name} line {}: {error}", number + 1));
        if let Some(secs) = record["pause"].as_f64() {
            steps.push(Step::Wait(secs));
        } else if record.get("cut").is_some() {
            // Pieces of a stream of thoughts that the recording leaves out: nothing to replay.
        } else if let Some(move_) = record["person"].as_str() {
            match move_ {
                "say" => steps.push(Step::Say(record["text"].as_str().unwrap_or_default().to_string())),
                "stop" => steps.push(Step::Stop),
                "answer" => {
                    let choice = usize::try_from(record["choice"].as_u64().unwrap_or_default()).unwrap_or_default();
                    let Some((request, ids)) = offered.clone() else { panic!("{name} line {}: an answer with no request of the agent's before it", number + 1) };
                    let Some(option) = ids.get(choice) else { panic!("{name} line {}: the request offered no choice {choice}", number + 1) };
                    steps.push(Step::Answer { request, option: option.clone() });
                }
                other => panic!("{name} line {}: a move of the person that nothing knows: {other}", number + 1),
            }
        } else if record["method"].is_string() {
            if record["method"] == "session/request_permission" {
                let ids = record["params"]["options"].as_array().into_iter().flatten().filter_map(|offer| offer["optionId"].as_str().map(str::to_string)).collect();
                offered = Some((record["id"].clone(), ids));
            }
            steps.push(Step::Agent(record));
        } else if let Some(id) = record["id"].as_u64() {
            let (method, nth) = match id {
                1 => ("initialize", 0),
                2 => ("session/new", 0),
                later => ("session/prompt", usize::try_from(later.saturating_sub(3)).unwrap_or_default()),
            };
            let began = method == "session/new";
            steps.push(Step::Reply { method: method.to_string(), nth, body: record });
            if began && says_itself {
                steps.push(Step::Say(TRACE_MESSAGE.to_string()));
            }
        }
    }
    steps
}

#[test]
fn every_call_of_the_corpus_traces_of_omp_and_pi_is_a_row_that_says_what_the_agent_said_of_it() {
    let (wrong, mended) = rows_problems_of(TRACE_CASES, |case| steps_of_trace(case.name));
    for line in &mended {
        println!("{line}");
    }
    assert!(wrong.is_empty(), "{} things are wrong with the rows that the corpus traces make:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_session_of_omp_or_pi_that_is_loaded_again_shows_the_rows_it_showed_live() {
    let wrong = history_problems_of(TRACE_CASES, |case| steps_of_trace(case.name));
    assert!(wrong.is_empty(), "{} rows of the corpus traces are not the same live and in history:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_wire_trace_of_omp_and_pi_in_the_corpus_has_a_case_or_holds_no_call_and_every_case_its_file() {
    let mut without_case = Vec::new();
    for folder in ["omp", "pi"] {
        for entry in std::fs::read_dir(traces_folder().join(folder)).expect("the folder of the corpus").flatten() {
            let file = entry.file_name().to_string_lossy().to_string();
            // `session.jsonl` is the agent's own file on disk (README, group 1), read by another table.
            let Some(stem) = file.strip_suffix(".jsonl").filter(|stem| *stem != "session") else { continue };
            let name = format!("{folder}/{stem}");
            if TRACE_CASES.iter().any(|case| case.name == name) {
                continue;
            }
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            if !TRACES_WITHOUT_CALLS.contains(&name.as_str()) || text.contains("toolCallId") {
                without_case.push(name);
            }
        }
    }
    without_case.sort();
    assert!(without_case.is_empty(), "a wire trace of omp or pi that holds a call and has no case is never run here: {}", without_case.join(", "));
    let nothing: Vec<&str> = TRACE_CASES.iter().map(|case| case.name).filter(|name| !traces_folder().join(format!("{name}.jsonl")).exists()).collect();
    assert!(nothing.is_empty(), "a case with no file in the corpus reads nothing: {}", nothing.join(", "));
}
