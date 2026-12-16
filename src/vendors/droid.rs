//! Vendor specification for Droid (Factory's coding agent, the program `droid`).
//!
//! Two kinds of fact stand here, and each line says which. SEEN is what a real Droid 1.17.0 did when it was run on 2026-11-21 (a private home, no sign-in and no real model of Factory's, nothing
//! of the person's own; the author of this card did not run Droid and read what was kept of that run): `droid --version` prints `1.17.0`; `initialize` over ACP is answered the same on 1.14.0 and on 1.17.0, which a person's Droid reached by updating
//! itself (so a Thread starts it with the two variables of `START_ENV`); the program's own screen begins with a login wall and `session/new` is refused with `-32000`
//! `Authentication required` until someone is signed in; `droid exec -m custom:...` runs a custom model with no sign-in at all; `droid mcp add` writes
//! `<home>/.factory/mcp.json`; hooks run from `<home>/.factory/hooks.json` (six events fired, and their reports are the fixtures of `droid_hooks_tests`: `SessionStart`, `UserPromptSubmit`,
//! `PreToolUse`, `PostToolUse`, `Stop`, `SessionEnd`); and `FACTORY_HOME_OVERRIDE=<dir>` moves the HOME of Droid, so that its folder is `<dir>/.factory` (`HOME_VARIABLE`). PAGES is what only Factory's pages
//! and the registry's entry for Droid say: the fields of a hook's report, how its two files of hooks combine (`Spot`), the settings of a custom model, the flags of `droid exec`.
//! What neither a look nor a page says is `None`, empty or `Unknown` on its own line and is never guessed. Where it keeps its sessions is known now
//! (`~/.factory/sessions/<folder>/<id>.jsonl`, one UUID for each) and Cursio still reads none of those files: it goes back to a session by its id and takes its list from what Droid says
//! when it is asked (`asked_sessions`). SEEN: its `initialize` advertises `session/list` (1.14.0 and 1.17.0, with `resume`, `close` and `fork`); no `session/list` was sent to a real Droid, so the shape of its answer is not seen.
//!
//! One switch of Droid's own is named here for the checks that need no account: with `FACTORY_AIRGAP_ENABLED=true` (the banner then reads `v1.17.0 - Airgap` and the
//! identity is `airgapped-user`) the screen starts with no login wall and a custom model of the private home answers in it and over ACP (`droid exec --output-format
//! acp-daemon`: `initialize` in 0.5 s, `session/new` accepted, the modes `normal`, `spec`, `auto-low`, `auto-medium` and `auto-high`). It is for those checks and for a
//! person who has his own router; it hides the sign-in, so Cursio never sets it for anyone (`START_ENV` has no such word, and a pin says so). With that switch the signed-in screen was
//! seen (a box shut by a rounded frame, with the mode over it and `? for help` under it: `draft_frame`) and so was `droid --resume <id>` opening the conversation that a Thread made (`session`). Not seen
//! yet, and so written as nothing here: what the box holds while words are typed in it and a turn runs, a `Notification` hook, `SubagentStop` and `PreCompact`.
//!
//! What its Stop does was seen too, in a real run of November 2026 (`DroidQuirks`): `session/cancel` is answered with `cancelled` and the process that a command had started stays.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::draft_frame::{DraftFrame, Edge, Placeholder};
use super::droid_helpers;
use super::effort_look::DEFAULT_EFFORT_LOOK;
use super::reword::{Earlier, HelperFrame};
use super::settings_sheet::{Counted, FileFormat, KeyKind, SettingKey, SettingsFile, folder_file, project_file};
use super::{CallWords, CommandResult, Reworded, SettingsSheet, StoppedCall, StoppedTurn, VendorAcpQuirks, VendorHooks, VendorId, VendorSpec};
use crate::hooks::{Told, Verdict, run_for, step, text};
use crate::install::{Done, Hooked, change_keeping_first, hooks_add, hooks_remove, parse_json, pretty, read_for_status, shown, words_of};
use crate::wire::AgentState;

/// What `droid` is started with besides what it inherits, when Cursio runs it for a Thread: the registry's entry for Droid names both variables with
/// the line, and the real `initialize` was answered with both set (1.14.0 and 1.17.0 alike). They stop the program from updating itself in the middle of a session
/// (`acp::cli::agent_env` gives them to the program, and leaves alone a name that the person has set); his Droid did update itself, from 1.14.0 to 1.17.0 on 2026-11-21.
/// `FACTORY_AIRGAP_ENABLED` is not here and is never set by Cursio: it removes the sign-in (see the head of this file).
pub const START_ENV: &[(&str, &str)] = &[("DROID_DISABLE_AUTO_UPDATE", "true"), ("FACTORY_DROID_AUTO_UPDATE_ENABLED", "false")];

/// What Droid keeps of the seven kinds of the Customize view (`customize.rs`). Its MCP servers are seen now: `droid mcp add` writes `<home>/.factory/mcp.json`, and the
/// view reads that file by the card (`mcp_config_rel`). Its hooks are Cursio's own, which the card's hooks slice says the standing of (`HOOKS`); the person's own events are
/// not listed, because `hooks.json` is keyed by the event names themselves and no shape of the view reads that (`HookShape` has the shapes under a `hooks` key only).
/// Its documentation (docs.factory.com, read again on 2026-12-01) names the folders of its skills, rules, commands and custom droids, and each cell below says which page and
/// section it was read from. Its plugins stay `Unknown`: the plugins page says that Droid copies an installed plugin into a cache and does not say where the cache is, and a
/// drawn line says Cursio does not read it, never none.
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, MD, Place, Shape, Spot};
    Customize {
        // docs.factory.com/harness/skills, "Where skills live": `<project>/.factory/skills/<name>/SKILL.md`, `~/.factory/skills/<name>/SKILL.md`, and for compatible tools
        // `.agents/skills` and `.agent/skills` in the project and in the home, which are the four places of `SHARED`. The page says it searches skill folders recursively; the view lists the
        // folders that lie directly in each place, and not the ones below a folder that is no skill, nor those under a deeper directory of the project, a mission, an automation or a plugin.
        // The page does not say whether a link that leaves its `skills/` folder is followed, so the card has no `skills_subdir` and Cursio puts no skill of its own there
        // (`customize_tests.rs` names the cards that read skills and give none).
        skills: Cell::Has(Place::of(&[Spot::new(Base::Agent, "skills", Shape::SkillDirs), Spot::new(Base::Project, ".factory/skills", Shape::SkillDirs)]).shared()),
        servers: Cell::Has(Place::FROM_CARD),
        // docs.factory.com/harness/agents-md, "Discovery and precedence" and "Compatible filenames": at each level from the working directory up to the git root Droid checks
        // the directory itself and its `.factory/`, `.agents/` and `.agent/`, and in the home `~/.factory/`, `~/.agents/` and `~/.agent/`, for the shared rules file and, as a
        // compatible name, `CLAUDE.md`. Listed: the personal one in `~/.factory/`, the project's in `.factory/` and its `CLAUDE.md`, and (shared) the shared rules file of the project;
        // the lower-case and title-case spellings, the other context folders and the nested files of subdirectories are not.
        rules: Cell::Has(
            Place::of(&[
                Spot::new(Base::Agent, "AGENTS.md", Shape::File),
                Spot::new(Base::Project, ".factory/AGENTS.md", Shape::File),
                Spot::new(Base::Project, "CLAUDE.md", Shape::File),
            ])
            .shared(),
        ),
        // docs.factory.com/harness/custom-slash-commands, "Discovery and naming": `<project>/.factory/commands` and `~/.factory/commands`; a file is a command when it ends in
        // `.md` or starts with a `#!` line, and the folders may be nested. Listed: the `.md` files that lie directly in each folder (`MD`); a script and a nested folder are not.
        commands: Cell::Has(Place::of(&[Spot::new(Base::Agent, "commands", MD), Spot::new(Base::Project, ".factory/commands", MD)])),
        hooks: Cell::Has(Place::FROM_CARD),
        // docs.factory.com/harness/subagents, "Where they live": a custom droid is an `.md` file at the top of `<project>/.factory/droids/` or `~/.factory/droids/`. The same
        // page ("Built-in droids") says that a few built-in droids for its missions are written to `~/.factory/droids/`, so that list can name some that the person did not write.
        subagents: Cell::Has(Place::of(&[Spot::new(Base::Agent, "droids", MD), Spot::new(Base::Project, ".factory/droids", MD)])),
        plugins: Cell::Unknown,
        unread: &[],
    }
};

/// What the settings sheet says of Droid (`agent_sheet`). SEEN on a real `~/.factory/settings.json` (its key names only, 2026-12-06): `logoAnimation`, a string, and `trustedFolders`, an object with one
/// entry for each trusted folder, keyed by the folder's path, each entry with a `trustedAt`. The words that `logoAnimation` takes were not seen, so it is read as text and not as a choice, and `trustedFolders`
/// is only counted, never which folders. NOT SEEN on a real file, and so NOT on this sheet: Droid's pages name `permissionRules` (what it allows, what it asks about and what it blocks) and the older
/// `commandAllowlist`, `commandDenylist` and `commandBlocklist`. The kind that counts a card's rules (`KeyKind::PermissionRules`) reads the lists `allow`, `ask` and `deny` of one table, which the pages do not
/// say that `permissionRules` has, and the older three are plain lists that it cannot add up with it, so a count of them could be wrong and they are left out. The rule files are the ones that the Customize slice
/// above lists for Droid, and nothing is ever written.
const SHEET: SettingsSheet = SettingsSheet {
    door: tr_const!("Droid settings"),
    file: Some(SettingsFile { names: &["settings.json"], format: FileFormat::Json }),
    keys: &[SettingKey {
        id: "logo",
        label: "Logo animation",
        about: "How Droid's own screen animates its logo",
        paths: &[&["logoAnimation"]],
        kind: KeyKind::Text,
    }],
    counted: &[Counted { path: &["trustedFolders"], one: tr_const!("trusted folder"), many: tr_const!("trusted folders") }],
    rules: &[project_file("AGENTS.md"), project_file(".factory/AGENTS.md"), project_file("CLAUDE.md"), folder_file("AGENTS.md")],
    project_servers: &[],
};

/// How Droid lists its sessions: it says what it has when it is asked (ACP `session/list`, whose answer `asked` keeps). Its own files are `~/.factory/sessions/<the folder with each / turned into ->/<id>.jsonl`:
/// the list reads none, and the one thing that is read from one is its END, for the preview that a Thread that goes back to the session shows before the program is up (`droid_tail`: SEEN on 2026-12-11), and
/// its settings file for what was picked on its screen (`session_picks_newer`).
pub struct DroidAsked;

pub static ASKED: DroidAsked = DroidAsked;

impl super::VendorAskedStore for DroidAsked {
    fn sessions(&self, roots: &[std::path::PathBuf], dir: &std::path::Path, reach: crate::sessions::Reach<'_>) -> Vec<crate::sessions::Past> {
        crate::asked::sessions_in(crate::sessions::Product::Droid, dir, roots, reach)
    }

    fn has_content(&self, dir: &std::path::Path, who: &str, cwd: &std::path::Path, id: &str) -> bool {
        crate::asked::has_content(dir, who, cwd, id)
    }

    fn reads_tail(&self) -> bool {
        super::droid_tail::can_read()
    }

    fn tail(&self, id: &str, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
        super::droid_tail::tail_rows(id, exchanges)
    }
}

// ---- the folder -----------------------------------------------------------------------------

/// What `FACTORY_HOME_OVERRIDE` names: the HOME that holds the folder, not the folder (SEEN on 1.17.0: with `FACTORY_HOME_OVERRIDE=<dir>` Droid read `<dir>/.factory/settings.json`).
pub const HOME_VARIABLE: super::HomeVariable = super::HomeVariable::Parent;

/// Where Droid keeps its settings, its hooks and its list of servers: `.factory` below the home that `FACTORY_HOME_OVERRIDE` names, else below the person's home.
pub fn droid_folder() -> PathBuf {
    SPEC.home_given(crate::moved_homes::var_os, crate::procinfo::home())
}

// ---- the Stop -------------------------------------------------------------------------------

/// What Droid's Stop does with a command that is running, as a real run of November 2026 saw it: it
/// answers `session/cancel` with `stopReason: cancelled` at once and keeps the process that the command had started, and nothing it says tells the person so. Nothing was tried against that process: no
/// `session/close`, no message that asks Droid to end it. So Cursio does what it does for Codex and dsh, whose Stops leave a command too: the line of the Stop says that the command may still be running, and a moment
/// after it Cursio ends the shells that the turn started (`stop_ends_commands`) and says what it ended; where it found none, the note says that the command goes on. Whether the command stands under the
/// process that the Thread started is not seen either, which is why the note stays for an end that finds nothing.
pub struct DroidQuirks;

pub static ACP_QUIRKS: DroidQuirks = DroidQuirks;

impl VendorAcpQuirks for DroidQuirks {
    /// Its Stop leaves the command that the turn was running (seen in a real run of November 2026): the line that ends the turn says `Stopped, may still be running`.
    fn stop_leaves_commands(&self) -> bool {
        true
    }

    /// What the Thread says under such a Stop where nothing was ended: the same first sentence as the notes of Codex and Claude Code, which a narrow pane shows alone, and then the one way that was not ruled out,
    /// to ask Droid. `or close this Thread`, which Codex's note has, is not said: closing a Thread of Droid was never seen to end what a command started.
    fn stop_leaves_commands_note(&self, turn: &StoppedTurn<'_>) -> Option<&'static str> {
        turn.command_ran.then_some("The command goes on. Ask Droid to end it.")
    }

    /// Its Stop leaves the command (`stop_leaves_commands`), so Cursio ends the shells that the turn started, a moment after the Stop (`engine/tree.rs`), as it does for Codex and dsh. That the command of Droid
    /// is such a shell, under the process that the Thread started, is not seen: an end that finds nothing says nothing of its own and leaves the note above.
    fn stop_ends_commands(&self) -> bool {
        true
    }

    /// A call of a tool of an MCP server is titled by Droid in words of its own (`cursio: Pane list`; SEEN on 1.25.0, the real call of Cursio's `pane_list`), and the first frame of the call says exactly which tool it
    /// is in its `_meta`: `{"factory": {"source": "mcp", "server": "cursio", "tool": "pane_list"}}`. The row is said from those two names, as every agent's tool of a server is (`Ran pane_list in cursio`). A
    /// call of Droid's own tool says another `source`, and a frame with no such `_meta` (the updates that follow) is left to what the first one made of the call.
    fn reword_call(&self, call: &CallWords<'_>) -> Option<Reworded> {
        let factory = call.meta?.get("factory")?;
        if factory.get("source")?.as_str()? != "mcp" {
            return None;
        }
        Reworded::mcp(factory.get("server")?.as_str()?, factory.get("tool")?.as_str()?)
    }

    /// SEEN on the real wire of 2026-12-06 (`vendors/traces/droid/droid_helper`): Droid answers the prompt with `end_turn` while the helper that it started goes on, and the helper's result, the model's thoughts and the answer that
    /// follows come with NO `session/prompt` open. Taken for nothing, they were words that no turn held: no Working, no Stop and no end. Taken for a turn of the agent's own, the part after the helper is Working with
    /// its Stop and ends with its answer, as the first part did.
    fn starts_own_turns(&self, _initialize: &Value) -> bool {
        true
    }

    /// SEEN on the same wire: the `Task` call that starts a helper is answered `in_progress` with `Running in background` and ends later, as one call, with the helper's report (`droid_helpers`). The answer is the helper
    /// at work, so the roster has a row for it and the Manager is told that the agent is done for now and not done while it works, and the end of the call is the helper's end.
    fn helper_frame(&self, update: &Value, earlier: Option<Earlier<'_>>) -> Option<HelperFrame> {
        droid_helpers::launched(update, earlier).or_else(|| droid_helpers::ended(update, earlier))
    }

    /// A helper whose end never came (the report was lost, or Droid was stopped) is closed by the turns, as the card of an agent that says no end does: the window settles the card of such a call at the end of the turn after it
    /// the same way (`vendors::helper_answers_in_own_turn`), and the roster must not say that the helper works for ever.
    fn holds_helpers_by_turn(&self) -> bool {
        true
    }

    /// Droid says in `initialize` that it takes a message that comes while its turn runs: `agentCapabilities._meta.factory.promptWhileRunning` is true (SEEN on a real run, with the other two flags of its
    /// `factory` object). A second `session/prompt` that was sent two seconds after a command began was read at the agent's next step, and both prompts were answered `end_turn` at the same instant at the end of
    /// the turn, so a Thread sends such a message at once as the prompt that it is.
    fn prompt_in_turn_flag(&self) -> Option<&'static str> {
        Some("/agentCapabilities/_meta/factory/promptWhileRunning")
    }

    /// A command that Droid ran with `fireAndForget` ends its call at once with `Background process started (PID: N)` and a line `Command: ...` (SEEN on 1.25.0, the real run of a command in the background); it
    /// goes on after a Stop, and Droid says it is stopped when the Droid process exits (`background::droid`).
    fn background_command(&self, call: &StoppedCall<'_>, update: &Value) -> Option<super::background::BackgroundCommand> {
        super::background::droid(call, update)
    }

    /// SEEN on 1.25.0 and in three recordings of 2026-12-10 and 11, and in the real loaded run of 2026-12-12: the result of a command ends with a line for the model, `[Process exited with code 0]`, after what the
    /// command printed and two blank lines (`done\n\n\n[Process exited with code 0]`), and a command that printed nothing says `Command completed successfully` before it. The row showed that line, and the
    /// filler, as the command's output, and read no code from it. The row says what was printed and the code is the call's (`command_words`).
    fn command_result(&self, words: &str) -> Option<CommandResult> {
        command_words(words)
    }

    /// SEEN on 1.25.0 in the recordings of 2026-12-10 (`droid-2026-12-10-history`, not run again on 2026-12-12): the first frame of a read has only the path of the file as its words, and a session that is loaded
    /// tells that frame as ended: the row said the path as what the read printed, where the live row had the lines. The path is not output (`droid_reads`).
    fn result_without_marks(&self, update: &Value) -> Option<Value> {
        super::droid_reads::without_its_path(update)
    }
}

/// The start of the line that ends the result of a command in Droid, and the words that stand for a command that printed nothing.
const EXITED_WITH: &str = "[Process exited with code ";
const NOTHING_PRINTED: &str = "Command completed successfully";

/// What the words of a command's result say, where their last line is `[Process exited with code N]`: what stands before it, without the blank lines that part it from the line, and N. The words that stand for a
/// command that printed nothing are no output. `None` for words whose last line is any other, and for a line that has more than a whole number between its brackets: the result of a command that only
/// prints that line elsewhere in its output is the command's own.
fn command_words(words: &str) -> Option<CommandResult> {
    let body = words.trim_end();
    let (printed, last) = body.rsplit_once('\n').unwrap_or(("", body));
    let code = last.strip_prefix(EXITED_WITH)?.strip_suffix(']')?.parse::<i32>().ok()?;
    let printed = printed.trim_end();
    Some(CommandResult { printed: if printed == NOTHING_PRINTED { String::new() } else { printed.to_string() }, exit: Some(code) })
}

// ---- the hooks ------------------------------------------------------------------------------

/// What `cursio hook droid` is told by Droid, and what Cursio puts in Droid's folder so that it is told.
pub struct DroidHooks;

pub static HOOKS: DroidHooks = DroidHooks;

/// The events of Droid that Cursio asks to hear, in the order of a turn. Five were SEEN to run on 1.17.0 (`SessionStart`, `UserPromptSubmit`, `PostToolUse`, `Stop`, `SessionEnd`) and
/// `Notification` is from Factory's page: its `notification_type` is `permission_prompt` or `elicitation_dialog` where the person is asked, and `idle_prompt` where the person STOPPED a turn;
/// it was not seen to fire. `PostToolUse` is the one beyond the five that the task of this card named: no other event comes between an answered ask and the end of the turn, so a pane that
/// waited for the person would be told `Waiting` until `Stop`. `PreToolUse` is not asked for (it fires before the ask, and would end the wait too early), though the parser takes it
/// if a person's own settings send it. `PermissionRequest` (Claude Code's) is no event of Droid's and is never written.
pub const DROID_EVENTS: [&str; 6] = ["SessionStart", "UserPromptSubmit", "PostToolUse", "Notification", "Stop", "SessionEnd"];

/// What Droid's hooks are told, on standard input, when something happens: which event, and its particulars. The reports are shaped as Claude Code's are, and the words of the state are
/// the same as the words of Claude's (`droid_hooks_tests` says each event). SEEN on 1.17.0 (the six real reports are the fixtures of that file): every one carries `session_id`,
/// `transcript_path`, `cwd`, `permission_mode` (`auto-low` for a run with no `--auto`) and `hook_event_name`; `UserPromptSubmit` has `message_id`, `prompt` and `has_images`, a tool's reports have
/// `tool_name` and `tool_input` (and `tool_response` as a STRING of JSON after it ran), `Stop` has `stop_hook_active`, `tool_execution_count` and `elapsed_time`. Not seen: `Notification`,
/// `SubagentStop` and `PreCompact`; the first is read as Factory's page words it (`notification_type`, `message`), the other two say nothing here.
pub fn droid(report: &Value) -> Verdict {
    let Some(event) = text(report, "hook_event_name") else {
        return Verdict::Nothing;
    };
    match event {
        // Work begins, with what it was asked.
        "UserPromptSubmit" => Verdict::Say(Told { state: Some(AgentState::Working), task: text(report, "prompt").map(str::to_string), ..Told::default() }),
        // A tool that is done is a step of the work, and the work goes on after the person said yes to it. One that is about to run says no step of its own.
        // SEEN (1.17.0): the report names Droid's own tool (`Create`, with `file_path` and `content`), where Claude Code's name for the same work is `Write`.
        "PreToolUse" | "PostToolUse" => {
            let done = text(report, "tool_name").filter(|_| event == "PostToolUse").and_then(|tool| step(claude_name(tool), report.get("tool_input").unwrap_or(&Value::Null)));
            Verdict::Say(Told { state: Some(AgentState::Working), activity: done, ..Told::default() })
        }
        // `permission_prompt` and `elicitation_dialog` are the person being asked (the page's words: not seen to fire). `idle_prompt` is sent where the person STOPPED a turn, which is
        // the turn's end and no wait. A notice of another kind, or of none, holds no pane at Waiting: no page says that it means a wait.
        "Notification" => match text(report, "notification_type") {
            Some("permission_prompt" | "elicitation_dialog") => Verdict::state(AgentState::Waiting, text(report, "message").map(str::to_string)),
            Some("idle_prompt") => Verdict::state(AgentState::Done, None),
            _ => Verdict::Nothing,
        },
        "Stop" => Verdict::state(AgentState::Done, None),
        "SessionStart" => match text(report, "source") {
            Some("startup" | "resume" | "clear") | None => Verdict::Clear,
            // Compacting happens in the middle of the work.
            Some(_) => Verdict::Nothing,
        },
        "SessionEnd" => Verdict::Clear,
        _ => Verdict::Nothing,
    }
}

/// The name that `hooks::step` knows a tool of Droid's by. A report of Droid always names ITS tool (the page: "Hook input always reports the Droid tool name"), and the page lists the three
/// that Claude Code names differently: `Bash` is `Execute` (its `tool_input` has a `command`: the page's own example reads `.tool_input.command`), `Write` is `Create` (SEEN on 1.17.0, with
/// `file_path` and `content`) and `WebFetch` is `FetchUrl` (the fields of its input are not on the page, and `step` says `Fetched a page` where there is no `url`). `Task` is `Task` in both, and
/// `Read`, `Edit`, `Grep`, `Glob` and `WebSearch` share their names. `ApplyPatch` (no `file_path` in it, the page says) and `LS` have no word of Claude Code's to be given: `step` says `Used ApplyPatch`.
fn claude_name(tool: &str) -> &str {
    match tool {
        "Execute" => "Bash",
        "Create" => "Write",
        "FetchUrl" => "WebFetch",
        other => other,
    }
}

/// The hook that Droid runs for each event: the line that `cursio hook droid` is, as Claude Code's is.
pub fn droid_hook() -> Value {
    json!({ "type": "command", "command": run_for("droid") })
}

/// Which of the two files of Droid's folder that hold hooks the hooks of an event are read from. Factory's page says that `hooks.json` (the file of the hooks, keyed by the event names
/// themselves) and the `hooks` key of `settings.json` (the same map) are both read, and that an event that `hooks.json` has REPLACES the same event of the `settings.json` beside it:
/// it is not added to it. So a hook that Cursio put in `hooks.json` for an event that the person keeps in `settings.json` would take the person's away, and a hook put in `settings.json`
/// for an event that `hooks.json` has would be taken away by it (that is the page's sentence; this card did not try it on a real Droid).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    HooksJson,
    Settings,
}

impl Spot {
    fn file(self) -> &'static str {
        match self {
            Spot::HooksJson => "hooks.json",
            Spot::Settings => "settings.json",
        }
    }
}

/// Droid's two files of hooks, read: `hooks.json` as the map of events that it is, and `settings.json` as the object that it is.
struct Files {
    direct: Map<String, Value>,
    nested: Map<String, Value>,
}

impl Files {
    /// The files as their texts say (none at all is an empty object); what is wrong with one, named by its place.
    fn read(folder: &Path, direct: Option<&str>, nested: Option<&str>) -> Result<Files, String> {
        let one = |spot: Spot, text: Option<&str>| parse_json(text).map_err(|problem| format!("{} {problem}", shown(&folder.join(spot.file()))));
        Ok(Files { direct: one(Spot::HooksJson, direct)?, nested: one(Spot::Settings, nested)? })
    }

    /// The file that Droid reads the hooks of `event` from, and so the file where Cursio's go: `hooks.json`, unless the event is not in it and the person's `settings.json` already has a
    /// `hooks` object (their own hooks live there, so ours go beside theirs and the file stays the one place they look in). A `hooks` key that is no object is left alone.
    fn spot(&self, event: &str) -> Spot {
        let in_settings = self.nested.get("hooks").is_some_and(Value::is_object);
        if in_settings && !self.direct.contains_key(event) { Spot::Settings } else { Spot::HooksJson }
    }

    /// Whether the list of `event` that Droid reads has a hook of Cursio's in it.
    fn has_ours(&self, event: &str) -> bool {
        let list = match self.spot(event) {
            Spot::HooksJson => self.direct.get(event),
            Spot::Settings => self.nested.get("hooks").and_then(|hooks| hooks.get(event)),
        };
        list.and_then(Value::as_array).is_some_and(|groups| {
            groups.iter().any(|group| group.get("hooks").and_then(Value::as_array).is_some_and(|hooks| hooks.iter().any(|hook| crate::install::is_ours(hook, "droid"))))
        })
    }

    /// The events of `DROID_EVENTS` that have a hook of Cursio's where Droid reads them.
    fn have(&self) -> Vec<&'static str> {
        DROID_EVENTS.iter().copied().filter(|event| self.has_ours(event)).collect()
    }

    /// The file to name when one is named: where Cursio's hooks are, `hooks.json` first, else where an install would put the first of them.
    fn place(&self) -> Spot {
        [Spot::HooksJson, Spot::Settings]
            .into_iter()
            .find(|spot| DROID_EVENTS.iter().any(|event| self.spot(event) == *spot && self.has_ours(event)))
            .unwrap_or_else(|| self.spot(DROID_EVENTS[0]))
    }
}

/// A file that is keyed by the event names themselves (`hooks.json`) as the settings that the readers of `install.rs` take: the same map under a `hooks` key.
fn as_settings(text: Option<&str>) -> Result<String, String> {
    let mut root = Map::new();
    root.insert("hooks".to_string(), Value::Object(parse_json(text)?));
    Ok(pretty(root))
}

/// What those made of it, as the file again: the map of the events alone, with whatever else the file held beside the events kept as it was.
fn as_events(settings: &str) -> String {
    let mut root = parse_json(Some(settings)).unwrap_or_default();
    pretty(match root.shift_remove("hooks") {
        Some(Value::Object(events)) => events,
        _ => Map::new(),
    })
}

/// `hooks.json` with Cursio's hook in the lists of `events`; None where it was in all of them.
fn add_to_events(text: Option<&str>, events: &[&'static str]) -> Result<Option<String>, String> {
    Ok(hooks_add(Some(&as_settings(text)?), "droid", events, &droid_hook())?.map(|(settings, _)| as_events(&settings)))
}

/// `hooks.json` without Cursio's hooks; None where there were none.
fn remove_from_events(text: Option<&str>) -> Result<Option<String>, String> {
    Ok(hooks_remove(Some(&as_settings(text)?), "droid")?.map(|(settings, _)| as_events(&settings)))
}

/// How the files in `folder` stand with Cursio's hooks, and the file that says it: whole when every event of `DROID_EVENTS` has a hook of Cursio's where Droid reads it, partly when fewer
/// have. It changes nothing.
pub(crate) fn droid_standing(folder: &Path) -> (Hooked, String) {
    let direct = folder.join(Spot::HooksJson.file());
    let place = shown(&direct);
    if !folder.exists() {
        return (Hooked::NotHere, place);
    }
    let texts = read_for_status(&direct).and_then(|direct| Ok((direct, read_for_status(&folder.join(Spot::Settings.file()))?)));
    let files = match texts {
        Ok((direct, nested)) => Files::read(folder, direct.as_deref(), nested.as_deref()),
        Err(problem) => return (Hooked::Unreadable(problem), place),
    };
    match files {
        Err(problem) => (Hooked::Unreadable(problem), place),
        Ok(files) => {
            let state = match files.have().len() {
                0 => Hooked::No,
                all if all == DROID_EVENTS.len() => Hooked::Yes,
                some => Hooked::Partly(some, DROID_EVENTS.len()),
            };
            (state, shown(&folder.join(files.place().file())))
        }
    }
}

/// The verb in the files of `folder`. Both files are read first, because where Cursio's hooks go depends on both (`Spot`); each is then written whole or not at all, with the copy
/// that stays beside it, and a person's own events and keys are never dropped: Cursio's hooks are found by their line and no other entry is touched.
pub(crate) fn droid_command_at(folder: &Path, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    let direct = folder.join(Spot::HooksJson.file());
    let nested = folder.join(Spot::Settings.file());
    let files = match read_for_status(&direct).and_then(|direct| Ok((direct, read_for_status(&nested)?))) {
        Ok((direct, nested)) => Files::read(folder, direct.as_deref(), nested.as_deref()),
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let files = match files {
        Ok(files) => files,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let (did, nothing) = words_of(verb);
    let mut lines = Vec::new();
    match verb {
        "status" => {
            let have = files.have();
            let place = shown(&folder.join(files.place().file()));
            lines.push(match have.len() {
                0 => format!("no hooks in {place}"),
                all if all == DROID_EVENTS.len() => format!("installed in {place}"),
                _ => format!("only some hooks in {place} ({}); `cursio hooks install droid` adds the rest", have.join(", ")),
            });
        }
        "install" => {
            for spot in [Spot::HooksJson, Spot::Settings] {
                let events: Vec<&'static str> = DROID_EVENTS.iter().copied().filter(|event| files.spot(event) == spot).collect();
                if events.is_empty() {
                    continue;
                }
                let path = folder.join(spot.file());
                let done = match spot {
                    Spot::HooksJson => change_keeping_first(&path, dry, |text| add_to_events(text, &events)),
                    Spot::Settings => change_keeping_first(&path, dry, |text| hooks_add(text, "droid", &events, &droid_hook()).map(|done| done.map(|(text, _)| text))),
                };
                match done {
                    Ok(done) => lines.push(done.says(&path, did, nothing)),
                    Err(problem) => return (lines, Some(problem)),
                }
            }
        }
        _ => {
            let mut told: Vec<(PathBuf, Done)> = Vec::new();
            for spot in [Spot::HooksJson, Spot::Settings] {
                let path = folder.join(spot.file());
                let done = match spot {
                    Spot::HooksJson => change_keeping_first(&path, dry, remove_from_events),
                    Spot::Settings => change_keeping_first(&path, dry, |text| hooks_remove(text, "droid").map(|done| done.map(|(text, _)| text))),
                };
                match done {
                    Ok(done) => told.push((path, done)),
                    Err(problem) => return (told.iter().filter(|(_, done)| !done.nothing()).map(|(path, done)| done.says(path, did, nothing)).collect(), Some(problem)),
                }
            }
            // The files that changed say so; where none did, the file that an install would write says that it has none.
            let changed: Vec<String> = told.iter().filter(|(_, done)| !done.nothing()).map(|(path, done)| done.says(path, did, nothing)).collect();
            lines = if changed.is_empty() { told.iter().take(1).map(|(path, done)| done.says(path, did, nothing)).collect() } else { changed };
        }
    }
    (lines, None)
}

impl VendorHooks for DroidHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        droid(report)
    }

    fn folder(&self) -> PathBuf {
        droid_folder()
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        droid_standing(folder)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        droid_command_at(folder, verb, dry)
    }
}

/// The box of Droid 1.25.0, found by its corners (`Edge::Box`, `draft_frame`). Seen on its real screens (`real_screens_tests`, 110 columns, started with its airgap switch, so
/// the banner says `v1.25.0 - Airgap`): a rounded frame (`╭─╮`, `│ > words │`, `╰─╯`) at the foot, a row over it with the mode and the model, and `? for help` with the state of
/// the IDE under it. The words wrap eight columns short of the frame's right edge, and the rows after the first stand under the first's words. An empty box shows `Try "..."` in
/// it and a box at work shows `Enter to steer · Ctrl+Enter to queue` (both are placeholders, read as an empty box); while a turn streams the screen says `(Press ESC to stop)` and the box is
/// not read at all. Its cursor is hidden and parked under the box, so the card is not `ghost` and the cursor is never the rule: where the agent draws a suggestion after a person's
/// words the reader cannot tell it from them (none was seen on the captures).
pub const DRAFT_FRAME: DraftFrame = DraftFrame {
    edge: Edge::Box,
    marks: &[">"],
    indent: 2,
    foot: &[],
    status_row: false,
    foot_rows: 1,
    ghost: false,
    placeholders: &[Placeholder::Wraps("Try \"", "\""), Placeholder::Line("Enter to steer \u{b7} Ctrl+Enter to queue")],
    stands_for: &[],
    elsewhere: &["to navigate", "enter to select", "enter to confirm", "esc to cancel", "(esc)"],
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Droid,
    key: "droid",
    display_name: "Droid",
    chip_label: "Droid",
    tui_binary: "droid",
    binaries: &["droid"],
    // The id that the registry gives it.
    aliases: &["factory-droid"],
    // The registry's arguments run by the installed program, which is what the real `initialize` was asked of. The registry's own first words
    // (`npx droid@1.14.0`) are not the line: a line that begins with `npx` is the line of an npm adapter that Cursio installs and starts as a
    // script (`adapters`), and Droid is a program that is installed on its own and run as itself. The two variables that go with it are `START_ENV`. SEEN on 1.17.0: `initialize` is answered as
    // on 1.14.0 and `session/new` is refused (`-32000`, `Authentication required`) until the person is signed in, so a Thread of Droid needs his own sign-in or key; `droid exec -m custom:...` runs
    // a custom model with no sign-in at all, which is a one-shot run and not this line. The line stays.
    default_acp_command: Some("droid exec --output-format acp-daemon"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    // SEEN on 1.17.0: the `--help` of the program begins `Usage: droid [options] [command] [prompt...]`, and Factory's page of the command line shows `droid "query"`: the screen takes a first prompt as plain
    // words after the program and no flag, which is `Some("")` and what `agents::first_words_flag` says (`screen_door_tests` hold the two together). `droid exec [prompt]` is the one-shot run and is not the screen.
    initial_prompt_flag: Some(""),
    // SEEN on 1.17.0: `FACTORY_HOME_OVERRIDE=<dir>` makes Droid read `<dir>/.factory/settings.json`, so the variable names the HOME that holds its folder and not the folder
    // (`HOME_VARIABLE` says so, and `VendorSpec::home_given` reads it so). Cursio does not set it for an isolated account profile, which is what `config_env_var` is for, so that stays None.
    config_env_var: None,
    config_env_vars: &["FACTORY_HOME_OVERRIDE"],
    // Its settings are `~/.factory/settings.json` (the page of custom models), its hooks `~/.factory/hooks.json` and its list of servers `~/.factory/mcp.json` (seen).
    default_home_rel: ".factory",
    // Its session files are `~/.factory/sessions/<the folder with each / turned into ->/<id>.jsonl` (the name is the id of the session; its first line is `{"type":"session_start","id":...,"cwd":...}`,
    // and a line for each message follows; seen in the run of a real Droid), and nothing of Cursio reads one: no reader of that file is written. So this stays false, as it must while `sessions` is None.
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-droid.svg",
    // SEEN on 1.17.0: `droid mcp add NAME URL_OR_COMMAND... [--type http|sse|stdio] [--env K=V]... [--header 'K: V']... [--no-oauth]` writes `<home>/.factory/mcp.json`:
    // `{"mcpServers":{"NAME":{"type":"stdio","command":"/bin/echo","args":["hi"],"disabled":false}}}` for a program, and `{"url":...,"oauth":false,"disabled":false,"type":"http"}` for a remote
    // one (`url` is the key of its address, and every entry has a `type`). That is what these facts say, and the Customize view reads the file through them (`servers`). The two commands of
    // `mcp_cli_setup` are from the real `--help` of 1.17.0 (`mcp_help.txt`: `add [options] <name> <urlOrCommand...>` and `remove [name]`) and were RUN (SEEN, 2026-11-22, A1061b item 2, a private home, the program a
    // stand-in that exits 0, the argument `mcp`): `droid mcp add cursio -- PROGRAM mcp` ended 0 in 2.7 s and wrote the entry above with `args` of one word, and `droid mcp remove cursio` ended 0 and left `mcpServers`
    // empty; its `list` CONNECTS to every server to say its status (5.5 s). The words of a level after `mcp` (`--read-only`) were not run behind the `--`. Cursio's own tools reach a Thread of Droid through
    // the `mcpServers` of `session/new`, whatever this file says.
    mcp_config_rel: Some("mcp.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(super::McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    mcp_entry_has_type: true,
    mcp_remote_url_key: "url",
    mcp_cli_setup: Some(super::McpCliSetup { add_prefix: &["mcp", "add", "cursio", "--"], remove_args: &["mcp", "remove", "cursio"], deferred_description: false }),
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[],
    mcp_has_embedded_projects_table: false,
    // It has skills (its own, the person's, a project's and a plugin's), and no saved page names the folder of the person's, so Cursio links none. With no
    // reason either (a reason makes a card an agent of the Library, which lists it with the words), it is not listed there, as Grok is not.
    skills_subdir: None,
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: false,
    prompt_folders: &[],
    // Its hooks are seen: they run from `<home>/.factory/hooks.json`, keyed by the event names themselves (the same map is the `hooks` key of `settings.json`, and an event that
    // `hooks.json` has replaces the same event of the `settings.json` beside it: `HOOKS`, `Spot`). Cursio installs the six events of `DROID_EVENTS` (five were seen to run;
    // `Notification` is from the pages), never `PermissionRequest`, which is no event of Droid's. Its Thread is told what it does over ACP as well; the hooks are for its own screen.
    hooks: Some(&HOOKS),
    // None: Cursio reads no session file of Droid, though where they are is known (`keeps_local_session_files`). What it lists is what Droid says when it is asked
    // (`asked_sessions`): `session/list` is advertised by its `initialize` (`sessionCapabilities` has `close`, `fork`, `list` and `resume`).
    sessions: None,
    // Only what its Stop does (`DroidQuirks`): no saved trace of a turn shows a wording of a tool result that differs from the usual one.
    acp_quirks: &ACP_QUIRKS,
    // Its sessions are the ones it says it has when it is asked (`ASKED` above; its `initialize` advertises `session/list`, SEEN on 1.17.0, and no `session/list` was sent to it): the Sessions panel lists them and a row goes back to one by `session.resume_words`.
    asked_sessions: Some(&ASKED),
    // Factory's own mark, converted (`assets/logos/droid.svg`): the pinwheel of its favicon (https://factory.ai/favicon.svg, fetched on 2026-11-20), without the square it stands
    // on there and with its fill made `currentColor`. It is Factory's trademark and is shown only to name the agent (`assets/logos/NOTICE`). The file is one path in one ink and
    // has no hue of its own, so the card writes no colour for it, and the tile gives it the ink of the row it stands in.
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "Factory's own favicon (https://factory.ai/favicon.svg, fetched 2026-11-20), converted: the pinwheel without the square it stands on and with its fill made currentColor; it has no hue of its own, so none is written",
    },
    // Its settings sheet reads `~/.factory/settings.json` and writes nothing (`SHEET`).
    settings_sheet: Some(&SHEET),
    // Droid has effort levels (`-r`, valid levels depend on the model, the default is per model), and the names are the account's, not a list that a card could hold: `droid exec --help` ends with a block
    // `Model details:` that has one line for each model, `- NAME: supports reasoning: Yes|No; supported: [LEVELS]; default: LEVEL` (SEEN, 2026-11-21, Droid 1.17.0, help text only). With no account
    // (a home with no sign-in) the block shows only `Auto Model: supports reasoning: No; supported: [none]; default: none`, and a signed-in account lists the real models; none was seen, so no level
    // is named here. It has no word of its own for a top stop and no art of its own yet: the look that an agent with no card takes. Owed: a signed-in account's block, from which the names are read.
    effort_look: DEFAULT_EFFORT_LOOK,
    // The start words of `droid exec` and what each lets it do (Factory's page for it): `power::POWER`.
    power: POWER,
    // A page whose body is the version and nothing else: `https://downloads.factory.ai/factory-cli/LATEST` answered 200 with `1.17.1` (SEEN, 2026-11-21, while 1.17.0 was installed), the number that
    // the script of its Windows installer pins too. It is read as Claude Code's page is (`Feed::Text`).
    update_feed: super::update_feed::Feed::Text("https://downloads.factory.ai/factory-cli/LATEST"),
    // Its own `--help` names `update` ("Check for and install Droid updates", SEEN, 2026-11-21: the help text only, nothing was run): the notices' `Update` types it into a new tab, and Return is the person's.
    update_line: Some("droid update"),
    update_major: None,
    // Its read-only mode is `spec` of the option `autonomy_level` (SEEN on 1.25.0, 2026-12-08: the real `session/new` lists `normal`, `spec`, `auto-low`, `auto-medium` and `auto-high` and words `spec` `Build feature
    // specs (read-only)`; the option is changed by `session/set_config_option`, SEEN on 2026-12-06). A turn in it that was asked to run `touch FILE` ran nothing and made no file: the agent said that mutations are blocked
    // until a spec is approved and drew an `Approve Spec` ask (the tool `ExitSpecMode`, kind `switch_mode`) that would LEAVE the mode; the answer `No, keep iterating on spec` kept it in spec and the turn ended
    // `cancelled`. `session/fork` is real too: it answered with a new session id and the same five modes. What a fork of a session at work holds was not read.
    side: Some(super::side::SideWay {
        setting: "autonomy_level",
        value: "spec",
        held: super::side::Held::Refuses,
        words: "Build feature specs (read-only)",
        source: "chat_options.rs, fixtures::droid",
        at_work: super::side::AT_WORK_NOT_SEEN,
        caveat: Some("its read-only mode answers a request to change something with a spec to approve (`Approve Spec`) and not with a bare refusal; a side declines every ask, so it stays in the mode"),
        flags: super::side::NO_FLAGS,
        answers_itself: false,
        seeded: false,
    }),
    // Its `initialize` says `loadSession` and `resume`, and a real run of 2026-12-09 (1.25.0) went back to the session of an earlier process by ACP's `session/load`: the old answer was told again and the next answer held the word
    // that only the first turn had been given (`traces/droid/droid_resume.jsonl`, read by `wake_traces_tests`). Its own screen opens a Thread's session again too (`droid --resume <id>`, see `session`).
    wake: super::wake::Wake::Load,
    tools_door: super::ToolsDoor::Stdio,
    // It has a question tool of its own (`droid.ask_user`); how that arrives over ACP is not seen.
    lacks_question_tool: false,
    // The installer line of Factory's own page for a Mac and Linux. A PC is told its own, in words (`windows` below), and is shown no line.
    install: &[super::first_hour::InstallWay { label: "curl", line: "curl -fsSL https://app.factory.ai/cli | sh", note: "" }],
    // What is typed is the program, whose first screen asks. SEEN on 1.17.0 with no sign-in: a login wall of logo, `v1.17.0`, a hint line, a welcome box and `Please login with your Factory
    // account to continue.` over three rows, `Login`, `Sign in to a Factory Custom Deployment` and `Exit`; and a `FACTORY_API_KEY` that is no key ends it with `Authentication failed.
    // FACTORY_API_KEY is set but appears to be invalid`. The sign-in is the person's own (an account, or a key that Cursio neither reads nor writes): setting up the hooks does not give it.
    sign_in: "droid",
    // No version is known not to work, and none was seen to fail on 1.17.0. One thing is known: Droid's page says that `--disable-builtin-skills` is not supported in ACP mode, so no
    // line that starts it for a Thread carries it (`droid_slices_tests`).
    known_bad: &[],
    // The standard first screen: its hooks are set up (`HOOKS`) and tell when it works, when it waits for the person (`Notification` of `permission_prompt` and `elicitation_dialog`, from
    // the pages: no `Notification` was seen to fire) and when a turn is done. Its folder says it is here, and what says that it is signed in is left out: no saved page and no look
    // names a file that its login leaves, and the key that its page names (`FACTORY_API_KEY`) is the person's own, which Cursio neither reads nor writes (`signed_in` stays NOTHING).
    first_screen: super::first_hour::FirstScreen::STANDARD,
    // None, and SEEN to be right: the line of Droid's own screen has no flag that names a model. `-m` belongs to `droid exec` alone; in the screen the model is changed with `ctrl+N`, which cycles the
    // models (its hint line says so), and its settings (the `customModels` of `settings.json`) say which there are. `--settings FILE` merges one more file of settings for that run, and the card does
    // not use it: a line that carried a model through it would write a file of Cursio's into a person's run.
    terminal_model_flag: None,
    // `droid --resume <id>` (alias `-r`) goes back to a session in its own screen and `droid --fork <id>` forks one: both words, and `--last`, are in the `--help` of 1.17.0 (`help.txt`, SEEN) and on Factory's
    // page of the command line (2026-11-20). The card has no field for `--last` (`SessionFacts` goes back by an id), so no line of Cursio's carries it
    // and what it takes is not written here. In its screen `/sessions` lists and resumes and `/fork` prints a `droid --resume <id>` line. The id is one: the id that `session/new` gives, the id of the pane,
    // the name of the session's file and the `id` on its first line are the same UUID (seen), so the id that a Thread keeps is the one the screen takes. SEEN (a trial window with
    // the airgap switch, 2026-11-21): `droid --resume <id>` of the id of a Thread, typed into the pane, opened the
    // screen on the same conversation (the question and its answer stand above the box). `-r` is `--reasoning-effort` in `droid exec`, so it is not typed anywhere here, and `--skip-permissions-unsafe` is
    // never put in a line.
    session: super::session_facts::SessionFacts {
        resume_words: &["droid", "--resume"],
        format: None,
        fork: super::session_facts::ForkOnScreen::ResumeFlag(&["--fork", "{id}"]),
        native_source: None,
        wire: "droid",
        in_a_thread: super::session_facts::InAThread::Never,
        in_another_folder: super::session_facts::InAnotherFolder::Unchecked,
        fork_at_a_message: false,
    },
    // True, as Devin's is: the two commands of `mcp_cli_setup` were RUN against the real program (SEEN, 2026-11-22, A1061b item 2: `droid mcp add cursio -- PROGRAM mcp` wrote `{"type":"stdio","command":...,
    // "args":["mcp"],"disabled":false}` into `mcp.json`, and `droid mcp remove cursio` took it off), so `cursio mcp install` puts Cursio's tools on the list by Droid's own command and the entry is read back from
    // the file that `mcp_config_rel` names; what is written is Droid's business, not a writer of Cursio's (which would give no `disabled`). Droid's `list` starts every program on the list, so nothing asks it.
    // The words of a level after `mcp` were not run: the page reads the entry back, so a word that Droid dropped shows as another level and not as the one that was asked for.
    mcp_install: true,
    extension: None,
    // `cursio hook droid` is the line that its hooks run (`HOOKS`), and its `SessionStart` is no event that gives the program a word of Cursio's back (`HookWords` has no object to wait for).
    hook_words: super::hook_words::HookWords { runs_hook_command: true, ..super::hook_words::HookWords::NONE },
    // It works in the folder it is started in (`--cwd` sets the folder of a one-shot run).
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: Some(&DRAFT_FRAME),
    // SEEN: `droid --version` prints `1.17.0` and nothing else. Its program is asked for its version, which is how a person's update of it (his Droid went from 1.14.0 to 1.17.0 by itself)
    // is seen by the window, and how the look compares it with the newest that its feed names (`update_feed`).
    version_args: Some(&["--version"]),
    // `initialize` was answered in 14 s on a cold start and 3.6 s on a warm one (1.14.0) and in 0.5 s with the airgap switch (1.17.0): under the 20 s that the others have, so the default stands.
    // `session/new` with a sign-in was not timed (with none it is refused).
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    terminal_picks: super::terminal_picks::TerminalPicks::NONE,
    // No setting that forces a level of effort is named on a saved page.
    forced_effort: None,
    // SEEN 2026-11-21: Factory's own installer for Windows is the script at `https://app.factory.ai/cli/windows`, run in PowerShell as `irm https://app.factory.ai/cli/windows | iex` (the script pins
    // `$version = "1.17.1"`, the number its feed named that day). The words quote that line and the card shows no line: a line of a card is typed into a new tab, and the tab of a PC is not known
    // to be PowerShell's (`irm` and `iex` are its own words, and a `cmd` tab refuses them). The Mac's `curl` line is not for it either. No way, no folder and no need is written.
    windows: super::windows::OnWindows {
        install_words: Some("Its installer for Windows is Factory's own, run in PowerShell: irm https://app.factory.ai/cli/windows | iex"),
        ..super::windows::OnWindows::UNKNOWN
    },
    // What it keeps of a session says what is in force, whichever side picked it (SEEN on 1.25.0, 2026-12-04: a pick over the protocol and Shift+Tab, Ctrl+L and Tab on its screen all wrote the same
    // `<id>.settings.json`; `session_picks_newer`). No flag of its help that takes the mode was read, so the screen begins in the mode that is its own.
    session_picks: super::session_picks::SessionPicks { record: Some(super::session_picks::Record::DroidSettings), mode: None },
    running: None,
    // Five modes were SEEN in the `session/new` of a real 1.17.0 under the airgap switch (2026-11-21): `normal`, `spec`, `auto-low`, `auto-medium` and `auto-high`. The older list of modes of 1.25 and later
    // (`session/new`, 2026-12-10) has the agent's own line for each, and a kind is written only where the agent's words say it (`mode_look.rs`): `normal` "Auto-approves only read operations" asks
    // about the rest, `spec` is "read-only", `auto-low` "Auto-approves file edits and low-risk actions" and `auto-high` "Auto-approves all actions". `auto-medium` "Auto-approves medium-risk actions"
    // stays a quiet dot: no kind says that. Its screen's own words for one (`Auto (Med) · allow reversible commands`) are the screen's, not a mode's description over ACP.
    mode_look: MODE_LOOK,
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another Droid on it" },
    air: &[],
    model_list: super::model_list::ModelList::None { why: "its page says that `droid exec --help` prints the available models, and nobody has run it to see how, so no command is relied on" },
    // The commands of Droid 1.25.0's own screen, from its `/` menu (71 rows, walked with the arrow keys on 2026-12-04, in the order they showed) less the 18 that it advertises over ACP, which are all skills
    // (`init`, `review`, `simplify`, ...), less the names that the window answers first (`/clear`, `/fast`, `/fork`, `/model`, `/new`, `/btw`, `/side`) and the common list
    // (`chat_offer::TERMINAL_ONLY`: `/hooks`, `/login`, `/mcp`, `/resume`, `/settings`, `/status`, `/tree`, `/vim`, ...). Over ACP it runs none of its built-in commands: `/context`, `/help`, `/compact`, `/clear` and
    // `/model` were each sent as a line of a session and each went to the model as words, and the model made up an answer ("`/clear` is a client-side command", "Nothing to compact yet"). `compact` is listed
    // though the window has a command of that name: the window leaves `/compact` to an agent that compacts when it is told (`Talk::compacts`), and Droid does not advertise it. A name that Droid
    // advertises, or a skill is called, stays the agent's (`Talk::has`). `chat_offer::droid_hermes_screen_tests` walks the menu word by word.
    screen_only: &[
        "account", "cd", "cwd", "droids", "skills", "language", "statusline", "terminal-setup", "themes", "commands", "diagnostics", "limits", "context", "stats", "archive", "copy", "compact",
        "compress", "handoff", "favorite", "pin", "rename", "quit", "exit", "rewind-conversation", "sessions", "share", "bug", "create-skill", "help", "ide", "loop", "readiness-report",
        "readiness-fix", "missions", "workstreams",
    ],
    // The agent drives the sign-in (a device pairing it opens a page for): no page of it is known to end in a code that a Thread has no place for.
    sign_in_route: super::SignInRoute::InThread,
    initialize_within_secs: None,
    own_screen: super::own_screen::NOTHING_KNOWN,
    // Droid's menu of commands lists `/quit` and `/exit`, two names of the command that ends the program (`chat_offer::droid_hermes_screen_tests` walks the menu word by word); the card types the first.
    exit_line: Some("/quit"),
    delivery: super::delivery::Delivery::first_turn_and_nothing(
        "no start event of its hooks has been seen to take a note, and no page of it names a folder of skills that Cursio may link into",
    )
    .flag_unknown(
        "its saved page lists `--append-system-prompt` and `--append-system-prompt-file` for `droid exec` and no page lists them for the interactive `droid`, which only its own `droid --help` can settle",
    ),
    // Real screens and wires of Droid 1.25.0 (2026-12-04), on which the whole table of cells ran, and real runs of a few cells on 1.28.0 (2026-12-09: a tool call and a helper that is stopped). A standard build from
    // 1.28.0 refuses the airgap switch that these runs need, so no newer one was run.
    tested_versions: Some(super::tested_versions::TestedVersions::between("1.25.0", "1.28.0")),
    profile_forms: None,
    restart_words: super::restart_words::DROID,
};

/// What the start words of Droid let it do, as Factory's page for `droid exec` words them. Without a flag a run is read only. The ladder of Cursio has
/// no step between "files change without asking" and "nothing asks", so `--auto medium` (local development: installs, builds, tests, `git commit` and
/// `git push`) is read as the higher of the two, and `--auto high` and `--skip-permissions-unsafe` are `Full`: a cap errs towards refusing, and the
/// line that Cursio builds never carries `--skip-permissions-unsafe`. What these words do to the daemon that Cursio starts (`acp-daemon`) is not on a
/// saved page: the table is for the words of a line.
const POWER: super::power::PowerTable = super::power::PowerTable {
    floor: super::power::Level::Safe,
    words: &[
        super::power::PowerWord {
            flags: &["--auto"],
            value: Some("low"),
            level: super::power::Level::Edits,
            why: "Factory's page for `droid exec` (read on 2026-11-18): `--auto low` allows low-risk project file creation and edits, and blocks system changes, package installs and remote writes",
        },
        super::power::PowerWord {
            flags: &["--auto"],
            value: Some("medium"),
            level: super::power::Level::Full,
            why: "Factory's page for `droid exec` (read on 2026-11-18): `--auto medium` adds trusted package installs, builds, tests, `git commit`, `git push` and `gh pr create`; read as Full because the ladder has no step between files and everything",
        },
        super::power::PowerWord {
            flags: &["--auto"],
            value: Some("high"),
            level: super::power::Level::Full,
            why: "Factory's page for `droid exec` (read on 2026-11-18): `--auto high` allows force pushes, other remote writes, deployments and database migrations, under its remaining hard checks",
        },
        super::power::PowerWord {
            flags: &["--skip-permissions-unsafe"],
            value: None,
            level: super::power::Level::Full,
            why: "Factory's page for `droid exec` (read on 2026-11-18): \"Skip all permission prompts (unsafe)\"; its command blocks still apply, and it cannot be combined with `--auto`",
        },
        super::power::PowerWord {
            flags: &["--use-spec"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: starts in spec mode, where the agent plans before it executes (Factory's page for `droid exec`, read on 2026-11-18)",
        },
        super::power::PowerWord {
            flags: &["--disable-builtin-skills"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: it turns off the skills that Factory supplies and nothing else (Factory's page for `droid exec`, read on 2026-11-18)",
        },
    ],
    // A row of this list is written from the agent's own words for a mode: the older list of modes of its `session/new` (1.25 and later, 2026-12-10) has a line for each of the five, and the
    // ladder is the one that `droid exec --auto` above reads: `auto-low` is `--auto low`, `auto-medium` is `--auto medium` (read as the higher step for the same reason) and `auto-high` is
    // `--auto high`. The words of `droid exec --auto` above are the flags of a start line, these rows are the modes of a session.
    mode_power: &[
        super::power::ModePower {
            id: "normal",
            name: "auto off",
            level: super::power::Level::Safe,
            why: "\"Auto-approves only read operations\" (the older list of modes in its recorded `session/new` (2026-12-10)): everything else asks",
        },
        super::power::ModePower {
            id: "spec",
            name: "spec",
            level: super::power::Level::Safe,
            why: "\"Build feature specs (read-only)\" (the older list of modes in its recorded `session/new` (2026-12-10))",
        },
        super::power::ModePower {
            id: "auto-low",
            name: "auto low",
            level: super::power::Level::Edits,
            why: "\"Auto-approves file edits and low-risk actions during the session\" (the older list of modes in its recorded `session/new` (2026-12-10)): as far as `--auto low` above",
        },
        super::power::ModePower {
            id: "auto-medium",
            name: "auto medium",
            level: super::power::Level::Full,
            why: "\"Auto-approves medium-risk actions during the session\" (the older list of modes in its recorded `session/new` (2026-12-10)): `--auto medium` above, which the ladder reads as the higher step because it has none between files and everything",
        },
        super::power::ModePower {
            id: "auto-high",
            name: "auto high",
            level: super::power::Level::Full,
            why: "\"Auto-approves all actions\" (the older list of modes in its recorded `session/new` (2026-12-10))",
        },
    ],
    bare: None,
    terminal_only: &[],
};

/// What kind each of Droid's modes is (`mode_look`), from the agent's own line for each in the older list of modes of its `session/new` (2026-12-10): `normal` "Auto-approves only read operations"
/// asks about everything else, `spec` "Build feature specs (read-only)" plans and changes nothing, `auto-low` "Auto-approves file edits and low-risk actions" edits and asks for the rest, and `auto-high`
/// "Auto-approves all actions" asks about nothing. `auto-medium` "Auto-approves medium-risk actions" has no row: its power row is the higher step (the ladder has none between files and everything),
/// and an open lock would say more than the agent's words do, so it is a quiet dot, which claims nothing.
const MODE_LOOK: super::mode_look::ModeLook = {
    use super::mode_look::ModeKind::*;
    super::mode_look::ModeLook { modes: &[("normal", AsksFirst), ("spec", Plan), ("auto-low", EditsOnly), ("auto-high", FullAccess)], others: &[] }
};
