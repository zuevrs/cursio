//! Vendor specification for Hermes Agent (Nous Research).
//!
//! Two kinds of fact stand in this card, and each cell says which one it stands on. SEEN: Hermes Agent 0.23.2 was run for real on a Mac with no account of
//! anyone's: its own screen, `hermes acp`, `--version` and `--help`, the files that a fresh home made, a turn that answered, a turn that read a file, a
//! `session/list` and hooks that fired over ACP, and the files that came with it: the `config.yaml` that a fresh home made and the source of its shell hooks (`shell_hooks.py`).
//! PAGE: its page on programmatic integration (`hermes acp` serves the Agent Client Protocol on stdio, `--setup` is its terminal sign-in, `--check` verifies its ACP parts), which
//! was read and not run. A value that neither shows is never written, because a wrong word here is a wrong word in every place that reads the card: its cell stays `None`, empty,
//! `Unknown` or `UNKNOWN`, with the line that says what would settle it. The first version of this card was written from the page and one handshake, before the real files were in hand; what
//! the real files changed in it is told where it happened (`terminal_model_flag`, `session`, `asked_sessions`, `mode_look`, `hooks`).
//!
//! SEEN on 0.23.2:
//! - `hermes --version` prints `Hermes Agent v0.23.2 (2026.9.24) · upstream 27ea115f` and the install folder on the next line (`version_args`).
//! - `<home>/.hermes/` (`HERMES_HOME` and `HOME` move it) holds `config.yaml`, `auth.json`, `shell-hooks-allowlist.json`, `state.db` (SQLite: the tables `sessions` and
//!   `messages` among 14 others), `kanban.db`, `projects.db`, `hooks/` (Python hooks of its gateway), `plugins/`, `memories/`, `logs/` and `SOUL.md`.
//! - Its screen has a title with the version, a box of Available Tools and Skills, a model line (`glm-5.3-flash · Nous Research`), the folder, `Session: 7612a726` (eight
//!   hex characters) and the prompt; the FIRST run of a new home asks first whether to share data.
//! - Its start line takes `-m/--model MODEL` (`HERMES_INFERENCE_MODEL`; its help says it "applies to -z/--oneshot and --tui"), `--provider`, `--reasoning LEVEL`, `-t/--toolsets`,
//!   `--resume/-r SESSION` ("ID or title, or 'latest'"), `--continue [NAME]`, `--worktree`, `--accept-hooks`, `--yolo`, `--tui`, `--cli`, `--native`, `-z PROMPT` (a one-shot: it prints
//!   and ends, so it is no first message for a pane) and `--in DIR`.
//! - Over ACP, `initialize` took 0.8 s and `session/new` 2.5 s on a warm home (5 to 12 s and 5 to 13 s on the first runs, and over 120 s for the first `session/new` of a
//!   NEW home); `sessionCapabilities` are `fork`, `list` and `resume`; `session/new` says the modes `default`, `accept_edits` and `dont_ask`, the options
//!   `edit_approval_policy` (category `mode`, `ask`), `model` and `reasoning_effort` (category `thought_level`, `medium`) and the one model `custom:glm-5.3-flash`;
//!   `session/list` answered `{sessions: []}` for a fresh folder; a read is a `tool_call` of kind `read` titled `read_file: NAME` with no permission ask and 19
//!   `agent_thought_chunk`s; the id of a session there is `local-<64 hex>`, and `_meta.hermes.sessionProvenance` holds that same word as `acpSessionId`, `currentHermesSessionId` and
//!   `rootHermesSessionId`.
//! - The `config.yaml` of a fresh home is 2,457 lines, nearly all comments: `# mcp_servers:`, `# hooks:` and `# hooks_auto_accept: false` are commented, so a fresh file has no active key of those names.
//!
//! SEEN on 2026-12-04 (a real 0.23.2 read `notes.txt`, kept whole in `traces/hermes/hermes_read.jsonl` and replayed by `acp/tests/hermes_wire.rs` and `acp::trace_tests`; until then that file was a copy typed from the
//! shapes above, and three words of it differed from the real turn):
//! - the header of the answer of the read tool says `Read notes.txt — 3 total lines` with an EM DASH, where the card and the typed copy said a hyphen;
//! - a BLANK line stands between that header and the numbered fence (`1|alpha line`), which the typed copy did not have, so a row that left the fence out was left with a blank line at its end
//!   (`without_numbered_fences` drops it);
//! - the first `tool_call` of the read has NO `status` (`pending` was typed), and the turn has no `agent_thought_chunk` at all and a reply in eleven pieces, not one; `session/new` offered
//!   `reasoning_effort` at `default`, the first of nine stops, and 14 commands.
//!
//! SEEN on 2026-11-21 (21:03, a private home, `FACTS_2.md` of the run folder `agents_here/hermes`):
//! - `hermes --resume local-<64 hex>` on its own screen goes back to that conversation (`Resumed session ...`, a box `Previous Conversation`); `hermes -z PROMPT --resume ID` exits 1 with `Error: invalid_params`
//!   (a one-shot cannot resume).
//! - The banner's `Session: 68caf3ca` is the first eight hex characters after `local-` of the full id.
//! - ACP `session/list` shows ONLY the sessions that a protocol run began; the ones that its screen began are in `hermes sessions list --source cli` (a table `Title  Workspace  Last Active  ID`), and
//!   `session/load` and `session/resume` of such an id work through ACP and replay the turn.
//! - The hooks of a screen run fire inside a background gateway that every screen and every Thread of one home share: none of the `CURSIO_*` that the pane gave the screen is there, `session_id` is the full
//!   `local-<64 hex>` and `cwd` is Hermes' own install folder. A hook can tell a SESSION and never a PANE; the one link to a pane is the banner's text.
//!
//! SEEN on 2026-11-26 (a real 0.23.2 in a private home and a scratch folder, the model `glm-5.3-flash` through a local router, no account of anyone's):
//! - `hermes sessions list --source acp --limit 6` printed its table with each column as wide as its widest cell (29, 19 and 14 characters that run, not fixed widths), a rule of `─` under the header,
//!   a `—` for a title that is not made yet, the Workspace as the folder's BASENAME, the Last Active in words (`just now`, `3m ago`, `4d ago`), the whole `local-<64 hex>` and a last line
//!   `… more not shown (use --limit 12 to see more)`; the newest session comes first. `hermes_sessions_tests.rs` keeps that table word for word and reads every row of it.
//! - `/compress` over ACP (a slash command that the protocol run answers: `Compressed: 56 → 12 messages` after 45 s, because it asks the model for a summary; with two turns only it says
//!   `No changes from compression: 4 messages` in 0.2 s) leaves the id of the session as it was: `session/list` held one row for the folder before and after, `hermes sessions export` shows no parent
//!   session, and a fresh `hermes acp` answers `session/load` and `session/resume` of that id with the transcript that was kept (12 messages, not 56), `compressionDepth` 0 and no parent.
//!   NOT seen: a compression that Hermes makes by itself at a threshold, and a `/compress` typed on its own screen (that one may split the session into a child).
//! - A Thread's turn, the switch to the screen (`hermes --resume <the id of the Thread's session>`) and back: the screen showed the same turn and the Thread kept its history (a real window, 2026-11-21).
//!   NOT seen: a session that the screen began, carried into a Thread by "Show Thread" (the one link there is the banner's `Session: XXXXXXXX` and `hermes sessions list --source cli`).
//!
//! The hooks, the servers and the sessions that the screen began are built (2026-11-22) and are told at `hooks`, at `mcp_config_rel` and at `session` and `asked_sessions`, each with what no run has seen yet.

use super::draft_frame::{DraftFrame, Edge, Placeholder};
use super::effort_look::{EffortLook, Handle, Hue, Ramp, Show};
use super::hermes_command;
use super::reword::{Earlier, HelperFrame};
use super::settings_sheet::{folder_file, project_file};
use super::{CallWords, CommandResult, Reworded, SaidFailure, SettingsSheet, StoppedCall, VendorAcpQuirks, VendorId, VendorSpec};
use crate::hooks::text;
use serde_json::{Value, json};

/// What Hermes keeps of the seven kinds of the Customize view (`customize.rs`). It has skills, servers, hooks and a plugin folder of its own. Its servers are the `mcp_servers:` mapping of `config.yaml`, and
/// the Customize view lists their NAMES from the lines of that file (`yaml_mcp.rs`; a file that does not read cleanly is a line in words and no count). Its hooks are the `hooks:` mapping of the same
/// file: the view shows what Cursio's own stand at (the card's hooks slice, `hermes_hooks.rs`: set up, not set up, or a file that cannot be read), and does not list the events that a person's own
/// programs are on, because that mapping is YAML and no reader of its entries is built. Its rules are read since 2026-12-01, from the page of its context files (`rules` below), and its skills from their folders
/// with the level of categories that its page puts them in. The three others stay `Unknown` with the reason over each, which is drawn as a line that says Cursio does not read it, never as none.
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, Place, Shape, Spot};
    Customize {
        // hermes-agent.nousresearch.com/docs/user-guide/features/skills, "Skill Directory Structure" and "Project-Local Skills": the skills are in `~/.hermes/skills/` and, in a git checkout, `.hermes/skills/`
        // and `.agents/skills/`. The page puts a skill one level below a CATEGORY folder (`~/.hermes/skills/mlops/axolotl/SKILL.md`, and the bundled and hub-installed skills are all so), so the places are read
        // in the shape that lists that level (`Shape::SkillCategories`: the skills of the place itself and of each folder in it, named as any skill is and never by its category). The page does not say
        // whether a link that leaves `skills/` is followed, so `skills_subdir` stays none: the cell READS and the card gives no skill (`customize_tests.rs` names the cards that read skills and give none).
        // `.agents/skills` is named among the project's folders only, so the home's is not listed. The agent's own folder is offered to the `/` menu of its Thread as well: Hermes advertises 14 commands and no
        // skill, yet "every installed skill is automatically available as a slash command" (the same page), and a skill in a category folder of a private home, typed as `/NAME`, was run by its adapter over ACP
        // (SEEN on 2026-12-06). The project's two folders are not offered: the page says a project's skills load only where the person has trusted the project, which no ACP session tells.
        skills: Cell::Has(Place::of(&[
            Spot::slash(Base::Agent, "skills", Shape::SkillCategories),
            Spot::new(Base::Project, ".hermes/skills", Shape::SkillCategories),
            Spot::new(Base::Project, ".agents/skills", Shape::SkillCategories),
        ])),
        servers: Cell::Has(Place::FROM_CARD),
        // hermes-agent.nousresearch.com/docs/user-guide/features/context-files, "Supported Context Files": `.hermes.md` or `HERMES.md`, `AGENTS.override.md`, the shared rules file and `CLAUDE.md` in the project
        // (one of them is loaded for a session: "first match wins"), and `SOUL.md` of `HERMES_HOME`, "Global personality and tone customization" (`~/.hermes/SOUL.md`, in its section "SOUL.md").
        // Listed are those files at the root of the project (the page also reads a chain of the shared rules file down to the working directory and finds nested ones as the agent goes, which are not listed) and the
        // `SOUL.md`; `.cursorrules` is Cursor's file that Hermes reads when none of the others is there, and is not listed.
        rules: Cell::Has(
            Place::of(&[
                Spot::new(Base::Agent, "SOUL.md", Shape::File),
                Spot::new(Base::Project, ".hermes.md", Shape::File),
                Spot::new(Base::Project, "HERMES.md", Shape::File),
                Spot::new(Base::Project, "AGENTS.override.md", Shape::File),
                Spot::new(Base::Project, "CLAUDE.md", Shape::File),
            ])
            .shared(),
        ),
        // hermes-agent.nousresearch.com/docs/user-guide/cli, "Slash Commands" and "Quick Commands" (read 2026-12-01): its slash commands are built in, come from skills, or are the entries of a mapping
        // `quick_commands:` of `config.yaml`; none of the pages read (the CLI page, skills, context files, plugins) names a folder of command files, and that mapping is YAML whose entries no reader of the
        // view lists (the view reads the NAMES of `mcp_servers` only: `yaml_mcp.rs`).
        commands: Cell::Unknown,
        hooks: Cell::Has(Place::FROM_CARD),
        // Not read: this pass read the pages of skills, rules and commands. Its documentation has a page of delegation (`delegate_task` starts child agents), which nobody has read for a file or a folder of subagents.
        subagents: Cell::Unknown,
        // hermes-agent.nousresearch.com/docs/user-guide/features/plugins: a plugin is a folder with a manifest and Python code, kept in `~/.hermes/plugins/`; none of the shapes of the view reads such a folder
        // (`PluginList` and `PluginCache` are Claude Code's and Cursor Agent's files, `SCRIPTS` is single `.ts` and `.js` files).
        plugins: Cell::Unknown,
        // No reason is said for a kind that is not read: its skills were the one that had it (b4753: the card knew the place and not how to list the level of categories), and they are read now.
        unread: &[],
    }
};

/// What the settings sheet says of Hermes Agent (`agent_sheet`). Its settings are in `config.yaml`, which is YAML, and Cursio has no reader of YAML (none is added for this): the sheet names no settings file and no key, so the page has
/// no row for the file, and what the sheet gives is the door from a Thread to the page, the rule files below for the watch on the files that Hermes loaded, and the NAMES of the servers under `mcp_servers:`, which the
/// Customize view lists from the lines of that file as it did before (`yaml_mcp.rs`; `agent_sheet` reads them by the same lines). The rule files are the ones that the Customize slice above lists. The page says that Hermes
/// loads ONE of the project's files ("first match wins"); no run has shown which one wins, so none is marked as skipped here and a change of any of them is told. Nothing is ever written.
const SHEET: SettingsSheet = SettingsSheet {
    door: tr_const!("Hermes Agent settings"),
    file: None,
    keys: &[],
    counted: &[],
    rules: &[
        folder_file("SOUL.md"),
        project_file(".hermes.md"),
        project_file("HERMES.md"),
        project_file("AGENTS.override.md"),
        project_file("AGENTS.md"),
        project_file("CLAUDE.md"),
    ],
    project_servers: &[],
};

/// What KIND of mode each of its modes is, by the agent's own words for it and by what a real run did (`session/new`, SEEN on 0.23.2, 2026-12-08): the three modes, and the three values of its option
/// `edit_approval_policy` that they are (the option is the one the Thread holds, so the window reads the second list for it, `chat_ui::mode_rows::kind_of`). `default` is "Ask before edits.", and a real turn in
/// it that was asked to run `mkdir probe_dir && rm -rf probe_dir` ran it with no ask at all (the result says `Command was flagged (recursive delete) and auto-approved by smart approval`), so it is no `AsksFirst`:
/// that kind is a lock, which says the agent asks before it runs a command too. No kind says "asks before edits and decides about commands itself", so it is `Other`, which claims nothing and leaves the agent's own
/// words to say it. The other two speak of edits only, so they are a pencil and `dont_ask` is never the open lock that its name might suggest.
const MODE_LOOK: super::mode_look::ModeLook = {
    use super::mode_look::ModeKind::*;
    super::mode_look::ModeLook {
        modes: &[("default", Other), ("accept_edits", EditsOnly), ("dont_ask", EditsOnly)],
        others: &[("edit_approval_policy", "ask", Other), ("edit_approval_policy", "workspace_session", EditsOnly), ("edit_approval_policy", "session", EditsOnly)],
    }
};

/// What the card, the catalogue and every list call it: said once here, so that the catalogue's row (`catalogue::META`) takes the same word and not a second spelling of it.
pub const NAME: &str = "Hermes Agent";

/// How Hermes Agent lists its sessions: Cursio reads no file of Hermes' for the list (its sessions are rows of `state.db`; only the last exchanges of one are read from it, for the preview: `hermes_tail`), and Hermes says what it has when it is asked
/// (ACP `session/list`: its `initialize` has it in `sessionCapabilities`, and a real call answered `{sessions: []}` for a fresh folder), whose answer `asked` keeps. That answer leaves out the sessions that
/// its own screen began (SEEN 2026-11-21), so `asked::refresh` adds the rows of the table of `hermes sessions list --source cli` to it (`hermes_sessions.rs`).
pub struct HermesAsked;

pub static ASKED: HermesAsked = HermesAsked;

impl super::VendorAskedStore for HermesAsked {
    fn sessions(&self, roots: &[std::path::PathBuf], dir: &std::path::Path, reach: crate::sessions::Reach<'_>) -> Vec<crate::sessions::Past> {
        crate::asked::sessions_in(crate::sessions::Product::Hermes, dir, roots, reach)
    }

    fn has_content(&self, dir: &std::path::Path, who: &str, cwd: &std::path::Path, id: &str) -> bool {
        crate::asked::has_content(dir, who, cwd, id)
    }

    /// Hermes keeps no session file; its messages are rows of its database, which `sqlite3` reads (`hermes_tail`), where the computer has the program and Hermes has made the database.
    fn reads_tail(&self) -> bool {
        super::hermes_tail::can_read()
    }

    fn tail(&self, id: &str, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
        super::hermes_tail::rows(id, exchanges)
    }
}

// ---- the numbered fence of a read ------------------------------------------------------------

/// How Hermes Agent words what its read tool gave back (b4737). SEEN of a real turn that read a file: the answer is a header that says what was read and how long it is (`Read notes.txt — 3 total lines`, an em
/// dash), a blank line, then the lines of the file in a fence of their own with the number of each in front (`1|alpha line`). The numbers are the agent's way of citing a line and no part of what a read shows,
/// so a row of the Thread keeps the header and leaves the fence out, with the blank line that only parted the two. What is not that shape is never cut on a guess.
pub struct HermesQuirks;

pub static ACP_QUIRKS: HermesQuirks = HermesQuirks;

impl VendorAcpQuirks for HermesQuirks {
    /// A command that Hermes Agent ran with `background` has a result that says `- **output:** Background process started` and the id of the process in `- **session_id:**` (SEEN on 0.23.2, the real run of a command
    /// in the background); it goes on after a Stop, and its end is told to nobody unless the model asks for it (`background::hermes`).
    fn background_command(&self, call: &StoppedCall<'_>, update: &Value) -> Option<super::background::BackgroundCommand> {
        super::background::hermes(call, update)
    }

    /// Its commands in the background are given up when the next turn begins (SEEN, the real runs of 2026-12-09): the agent says nothing of their end and no look finds their program, so what the Thread can say is what is known, that
    /// no end was told and that the command is not known to run.
    fn background_given_up_note(&self, commands: &[&str]) -> Option<String> {
        match commands {
            [] => None,
            [command] => {
                let words = command.split_whitespace().collect::<Vec<_>>().join(" ");
                Some(format!("Hermes Agent put `{}` in the background and said nothing of its end: it is not known to run.", crate::graphemes::head(&words, 80)))
            }
            many => Some(format!("Hermes Agent put {} commands in the background and said nothing of their end: they are not known to run.", many.len())),
        }
    }

    /// SEEN on Hermes Agent 0.23.2 (`src/acp/tests/captures/hermes-0.23.2-search-run-read-write`): it asks to be let write a file in a call of its own, `Approve edit: PATH`, whose content is the change,
    /// and writes the file in the call `write_file: PATH`, which has one line of words and no change. The change that was approved is the one that the row of the write shows.
    fn asked_change_is_made_by_another_call(&self) -> bool {
        true
    }

    /// SEEN on Hermes Agent (the real run of 2026-12-09, ten turns of 150 words and then `/compress`, which its list of commands has and `/compact` it has not): the command took 69 seconds and the agent sent no frame
    /// of it, then said three sentences of its own. The Thread puts the live line for that time and says the end as one note.
    fn compaction_without_frames(&self) -> Option<&'static str> {
        Some("compress")
    }

    /// SEEN on the same run: its first sentence is `Compressed: 20 → 12 messages`, then a line on the size of the request that came out BIGGER (`Approx request size: ~3,490 → ~4,789 tokens`) and a
    /// note that fewer messages can still raise it. The amount is the first sentence's, in its own words and with its numbers (`20 → 12 messages`); the size of the request is left out, for it says that the context
    /// grew. Words that do not begin so (nothing to compress, a refusal) give none.
    fn compaction_amount(&self, said: &str) -> Option<String> {
        let line = said.lines().map(str::trim).find_map(|line| line.strip_prefix("Compressed:"))?;
        let mut words = line.split_whitespace();
        let (before, arrow, after, unit) = (words.next()?, words.next()?, words.next()?, words.next()?.trim_end_matches(['.', ',', ';']));
        let count = |word: &str| !word.is_empty() && word.len() <= 9 && word.bytes().all(|byte| byte.is_ascii_digit());
        (count(before) && count(after) && matches!(arrow, "\u{2192}" | "->") && matches!(unit, "message" | "messages")).then(|| format!("{before} \u{2192} {after} {unit}"))
    }

    /// The answer of a read without its numbered fence, or `None` where it has none (see `without_numbered_fences`).
    fn read_result_without_numbers(&self, text: &str) -> Option<String> {
        without_numbered_fences(text)
    }

    /// A Hermes that was installed and never set up refuses `session/new` with the code -32603 (`Internal error`) and the details `storage_unavailable`, after 8 to 10 seconds, three runs of three (SEEN
    /// on 0.23.2, its home after the first start and its `config.yaml` with no model section, which is what `hermes acp` finds before `hermes setup`). Its own log says why (`receipt refused:
    /// storage_unavailable at restore_policy`), so the words mislead: nothing is wrong with a storage. What tells it from a real fault is what it listed first: ONE way to sign in, its terminal setup
    /// (`hermes-setup`, kind `terminal`). The same home with the model section kept lists TWO ways (`custom` and `hermes-setup`) and starts. So the three together say "not set up", and the same
    /// words beside another way, under another code, or from another agent's card do not.
    fn start_means_setup(&self, code: i64, data: Option<&serde_json::Value>, ways: &[(&str, bool)]) -> bool {
        code == -32603
            && data.and_then(|data| data.get("details")).and_then(serde_json::Value::as_str) == Some("storage_unavailable")
            && matches!(ways, [("hermes-setup", true)])
    }

    /// Its own sentence for a sign-in that was never made: a Hermes that is up and has no provider says it in its answer to the first message (SEEN on a real run of 2026-12-11, an empty home), and the words of the
    /// failure that follow name nothing (`failure_named_in_answer`). The window's table reads the sign-in from the words that lead with the cause, and so do the terminal's screen and the rail.
    fn says_signed_out(&self, said: &str) -> bool {
        said.contains(NOT_CONNECTED)
    }

    /// SEEN on a real run of 2026-12-11 (the first message to a Hermes in an empty home, up and ready): the agent says `Hermes is not connected to any AI provider yet. Run `hermes model` ...` as its answer and then
    /// fails the prompt as `Internal error` with the details `admitted_turn_failed`, which says nothing of why. The line it said is the cause, so it stands as the failure's words (`says_signed_out` reads it), and the
    /// Thread offers the sign-in with the line behind it. Only that failure, after that line as the first of the answer: the same failure after other words, or other words after that line, are left as they came.
    ///
    /// SEEN on a real run of 2026-12-12 (Hermes Agent 1.0.0, three days in one session, `traces/hermes/hermes_failed_turns.jsonl`: a model that is gone, a key that was refused, a cap that was reached): the same failure under an answer that is the provider's refusal in Hermes' own words, a
    /// few lines with the status of HTTP in them, and Hermes' closing sentence as the last of them (`cause_before_notice`). What stands before that sentence is the cause, and the Thread reads it as it reads every
    /// provider's words (the model to switch, the sign in, the plan limit), where the code's name said nothing and the closing sentence was no reason.
    fn failure_named_in_answer(&self, said: &str, answer: &str) -> Option<String> {
        if !said.contains(TURN_FAILED) {
            return None;
        }
        let line = answer.lines().map(str::trim).find(|line| !line.is_empty())?;
        let begins = line.trim_start_matches(|ch: char| !ch.is_alphanumeric());
        if begins.strip_prefix("Hermes ").is_some_and(|rest| rest.starts_with(NOT_CONNECTED)) {
            return Some(line.to_string());
        }
        cause_before_notice(answer)
    }

    /// A read, a write, a patch and a search of files, the call that looks a tool up (`tool_describe`), and a tool of an MCP server that a client sent in `session/new`. The tool is called by Hermes Agent `mcp__editor_NAME_HASH__tool` (SEEN on 0.23.2, the real call of Cursio's `pane_list`: `mcp__editor_cursio_86ff2559__pane_list`),
    /// so a row said it with the prefix and the hash of the agent's own bookkeeping where the person knows the server by its name. The row is said from the name that was sent (`Ran pane_list in cursio`);
    /// a server of Hermes' own list keeps the name it has, which needs no mending.
    fn reword_call(&self, call: &CallWords<'_>) -> Option<Reworded> {
        // A read is titled `read_file: NAME` (SEEN on 0.23.2, the real read of `notes.txt`: kind `read`, the file in `locations`): the name of the agent's own tool and a colon before the file, so a row said
        // `Read` and plain words that begin with `read_file:` (b5359). It is said as `Read` and the file that the call named, and as the name after the colon where it named none.
        if call.kind == "read"
            && let Some(name) = call.title.trim().strip_prefix("read_file:")
        {
            return Reworded::read(call.file().unwrap_or(name));
        }
        // The tools that write a file, patch one and search for files are titled the same way (SEEN on 0.23.2 and 1.0.0: `write_file: PATH` for a file written, whole path and all, and `patch: big.txt`, kind `edit`, the file in `locations`;
        // `search_files: *`, kind `search`): the name of the agent's own tool and a colon before what it was given, so a row said `Editing write_file: ...` and `Searched search_files: ...` where the person reads
        // the file and the pattern. They are said as the plain verb and the file that the call named (or what it was searched for), as the read is.
        if let Some(said) = file_tool_words(call) {
            return Some(said);
        }
        // The call that looks a tool up is titled `tool_describe: Reading tool details · 1 tool` (SEEN on 0.23.2, the real call before the one of `pane_list`: kind `other`): the name of the agent's own tool, a colon
        // and a space before the agent's own words, as a read has. It is said as the words after them. A title that has only the name, or no words after it, or a line break in them, is left as it came.
        if let Some(words) = call.title.trim().strip_prefix("tool_describe: ").map(str::trim).filter(|words| !words.is_empty() && !words.contains(char::is_control)) {
            return Some(Reworded::titled(words));
        }
        // The call that searches for tools is titled `tool_search: Searching tools · QUERY` (SEEN on 0.23.2, three real calls: kind `other`, the queries in its input): the name of the agent's own tool, then its words and the first
        // query after a middle dot. It is said as the one other agent that has such a call says it (`Search tools: QUERY`, Droid's own title for the same lookup), the query being what the call looked for. A title with no query
        // after the dot, one with a line break in it, and one that only looks like this are left as they came.
        if let Some(query) = call.title.trim().strip_prefix(TOOL_SEARCH).map(str::trim).filter(|query| !query.is_empty() && !query.contains(char::is_control)) {
            return Some(Reworded::titled(format!("Search tools: {query}")));
        }
        // The call that writes the list of tasks is titled `todo_list: planning 3 task(s)`, and `todo_list: updating 3 task(s)` for the next (SEEN on 1.0.0, `hermes-1.0.0-plan`: kind `other`, the list in its input,
        // and the list again in bullets as its result). The plan card draws the list, so the call is said as every agent's call that writes it is (`activity::TODO_UPDATE`) and the Thread gives it no row. A title with no
        // words after the colon, one of another kind and one that only looks like this are left as they came.
        if call.kind == "other" && call.title.trim().strip_prefix("todo_list:").is_some_and(|words| !words.trim().is_empty()) {
            return Some(Reworded::titled(crate::activity::TODO_UPDATE));
        }
        let (server, tool) = call.title.trim().strip_prefix("mcp__")?.split_once("__")?;
        Reworded::mcp(name_sent_by_the_client(server)?, tool)
    }

    /// The `hermes` that a person types is a shell script (`~/.local/bin/hermes`, which `exec`s `~/.hermes/hermes-agent/.hermes/bin/hermes`) and that one `exec`s `python3 -I -c '<a program of 7 KB>' "$@"`
    /// (SEEN on 0.23.6, 2026-12-05): the process in front of a pane that runs Hermes' screen is a Python with the program on its command line, which has no name of its own, so the pane was `python3`, no
    /// agent's, and had neither the way back to the Thread nor the agent's name on its tab. The program imports its own package, `hermes_cli` (`from hermes_cli.main import main`, and the modules of its
    /// update and recovery), which is what names it.
    fn inline_launcher_words(&self) -> &'static [&'static str] {
        &["hermes_cli"]
    }

    /// A call that hands work to helpers (`delegate_task`), and the update that says it was dispatched, worded as every agent's helper call is (`delegation_call`, `dispatch_update`). A call of any other title, and an update
    /// that says anything other than `dispatched`, are left as they came. The first frame of a shell call is read here as well (`terminal_call`), though it is no helper's: its title carries the agent's own count of the
    /// commands that follow the first, and only the command that the same frame holds can say whether that end is the agent's or the person's, which `reword_call` is not given. So is the first frame of a call
    /// that runs Python (`code_call`): the code that names it is in the text of that frame and `reword_call` is not given the text. And so are the two frames of a call that looks at an image (`vision_call`, `vision_end`):
    /// the image that names it is in the text of the first.
    fn helper_frame(&self, update: &Value, earlier: Option<Earlier<'_>>) -> Option<HelperFrame> {
        // The update that says the helpers were dispatched is read only for a call that was told as a delegation (its input holds the goals), so that words that only look like it, in the result of another call, are left as they are.
        let delegated = earlier.is_some_and(|call| call.input.is_some_and(|input| input.get("prompt").is_some()));
        let dispatched = if delegated { dispatch_update(update) } else { None };
        // A dispatch that says the helpers run in the background is the launch of a helper that goes on: the card of the call stays at work and the roster has it (`launched`).
        if let Some(frame) = dispatched.as_ref().and_then(|worded| launched(update, worded.clone())) {
            return Some(frame);
        }
        dispatched
            .or_else(|| delegation_call(update))
            .or_else(|| terminal_call(update))
            .or_else(|| code_call(update))
            .or_else(|| vision_call(update))
            .or_else(|| vision_end(update))
            .map(|update| HelperFrame::Said { update, fact: None })
    }

    /// SEEN on 0.23.6 (the real wire of 2026-12-06, `traces/hermes/hermes_helper.jsonl`, three delegations): the call that hands work to helpers is answered at once as `dispatched` in the `background`, with the ids of the
    /// helpers, and nothing after it names them: their report comes as a message of the agent's own, after its turn is over (`starts_own_turns`), and says nothing of which helper it is. So no frame says that a helper is at work
    /// or that it ended, and the roster keeps a helper at work through the turn that launched it and the turn after it and closes it at the end of that one, as stopped, for nobody said that it ended. A Stop does not
    /// close it: see `stop_leaves_helpers`.
    fn holds_helpers_by_turn(&self) -> bool {
        true
    }

    /// SEEN on a real run of 2026-12-11 (a helper that ran `sleep 70`; the Stop was pressed while it worked and no turn was at work): the roster closed the helper as stopped at once, and its command lived 20 to 45 seconds
    /// more. Nothing says that a Stop ends such a helper, and the agent's own documents say that the Stop of a turn (`session/cancel`) leaves the delegations that it handed to the background running and that its `/stop` ends
    /// them. So the roster keeps the helper at work through a Stop, with a note under the Stop that says so, and the end of the next turn that goes well closes it, as stopped (`holds_helpers_by_turn`): a row that says that
    /// nothing runs while the command lives is a claim that nothing backs.
    fn stop_leaves_helpers(&self) -> bool {
        true
    }

    /// What the Thread says under a Stop that left helpers at work. It names no way to end them: `/stop` is documented to, and was not seen to end a helper over ACP.
    fn stop_leaves_helpers_note(&self, count: usize) -> Option<String> {
        Some(if count == 1 { "The helper goes on.".to_string() } else { format!("{count} helpers go on.") })
    }

    /// A turn that Hermes closed with no reply is told in the sentence of its own failure copy as the end of the answer (`agent/turn_failure_copy.py`, read in `FAILED_TURN_NOTICES`), and the prompt that follows says
    /// `end_turn`, so a turn that failed would end green and Done. The notice is the whole answer or the line that ends it; the words before it, where the turn said some, stay in the Thread as the agent's.
    fn failure_in_answer(&self, answer: &str) -> Option<SaidFailure> {
        failed_turn_notice(answer)
    }

    /// Its replay of a write says `✅ write_file completed for ...` and of a patch `✅ patch completed for ...`, and none of the text that was put in (the question that held it is not asked again); its database keeps the
    /// arguments of the call, and the text is read from them by the call's id (`hermes_written`: a write's `content`, a patch's `old_string` and `new_string`), so a session that is loaded shows the lines of a write as the
    /// live Thread did, and a patch as the line that went and the line that came (the database keeps no more of the file than those two strings, so the lines about them are not there).
    ///
    /// SEEN on a real run of 2026-12-12 (Hermes Agent 1.0.0, a write and a patch of `notes.txt` that were approved, and the session loaded by a second start): the replay told `✅ write_file completed for ...` and
    /// `✅ patch completed for ...` and none of the text, and the database held the arguments of the patch as `{"new_string":"BETA","old_string":"beta","path":"..."}` under the id that the replay told the call by.
    fn replayed_change(&self, session: &str, update: &Value) -> Option<Value> {
        super::hermes_written::told_again(session, update)
    }

    /// The words that say why the writes and the patches of a loaded session are a file's name and no lines where this computer cannot read the database that holds what they put in (`hermes_written::record_missing`).
    fn replayed_record_missing(&self, update: &Value) -> Option<&'static str> {
        super::hermes_written::record_missing(update)
    }

    /// SEEN on 0.23.6 (2026-12-05, its own `gateway.log` beside the Thread's timeline): a start of a Thread took 47.5 s, 6.7 s of them to answer `initialize` and then about 34 s for the gateway that every screen and Thread of one
    /// home shares to start, because none ran (it leaves after ten minutes with no client): its imports, its plugins, then the MCP servers of the person's own Hermes (8.5 s, one of them fetched by `npx`), then its tools. Nothing was downloaded.
    ///
    /// Mended to the new fact (b5660, probes of 2026-12-08 against the harness's 0.23.2, each in a new private data root): a data root that is new, and the first run after an update, sets up the agent's own dependencies before it answers, and that
    /// took minutes (the third start in one new root answered after 151 s at a load of 5 to 9, the two before it ended at 240 s: 10.5 minutes in all; 331 s alone at a load of 10). The Thread tells this line under the count of every start of it
    /// that goes past six seconds, and under the line that says it is getting itself ready.
    fn slow_start_reason(&self) -> Option<&'static str> {
        Some(tr_const!("Hermes starts a background service first. That can take a minute, and longer the first time."))
    }

    /// The same fact in the few words that the line over the rows says after five seconds (the timeline of a window of 2026-12-09: 35 s and 46 s between `session/new` sent and the answer after a long idle, 1.6 s a minute
    /// and a half later, and `initialize` answered in 1.4 s each time, so the wait is the gateway that the session needs and no start of the program).
    fn start_waits_for(&self) -> Option<&'static str> {
        Some(tr_const!("waiting for its background service to start"))
    }

    /// The launcher syncs the dependencies of a data root that has none (a new one, and the first run after `hermes update`) before it answers `initialize`, and says so on its error output: `hermes: preparing dependencies for this
    /// data root...` or `... for this update...`, and `hermes: completing source-update dependencies...` or `hermes: finishing an interrupted source update...` for an update that was left half done (SEEN on 0.23.2: 20 to 26 s on a quiet
    /// Mac and 59 to 82 s at a load of 20; the lines are read in `hermes_cli/venv_sync.py` of 0.23.6). The step itself says `  → Installing Python dependencies…` on the next line, and nothing more until it ends: a start that
    /// is cut there (no network) prints `  ✗ Installing Python dependencies failed; last 10 lines of output:`, which is the end of the step and not its progress, and exits 1 (SEEN on 0.23.2 with its proxy dead).
    fn says_it_is_preparing(&self, line: &str) -> bool {
        const OPENINGS: [&str; 4] = [
            "hermes: preparing dependencies",
            "hermes: completing source-update dependencies",
            "hermes: finishing an interrupted source update",
            "\u{2192} Installing Python dependencies",
        ];
        let line = line.trim_start();
        OPENINGS.iter().any(|opening| line.starts_with(opening))
    }

    /// How long `hermes acp` takes to answer `initialize` after it is spawned: the median of the eight starts of a Thread in real windows (2026-12-09 and 2026-12-12, the timeline's `initialized` minus
    /// `hello`), 1,402 ms, from 0.95 to 1.72 s, so no start paid less than `workspace::warm::SLOW_FROM`. With its background service up, that is most of a Thread that opens in 2.5 s. A held adapter
    /// saves only this: the service that `session/new` waits for when none runs (9 to 44 s, in four of the same starts) is not started ahead.
    fn warm_initialize(&self) -> Option<std::time::Duration> {
        Some(std::time::Duration::from_millis(1400))
    }

    /// SEEN on 0.23.6 (T26, `/loop 1m say ok`, the real wire): Hermes answers the command itself and ends that prompt at once, and from then on each wakeup comes with NO `session/prompt` open: a title, thoughts, the
    /// model's words and a `usage_update`. Taken for a turn of the agent's own, a wakeup is Working with its Stop; taken for nothing, it was words with no row of work, no Stop and a message refused meanwhile.
    fn starts_own_turns(&self, _initialize: &serde_json::Value) -> bool {
        true
    }

    /// SEEN on 2026-12-09 (the real check of a Thread closed with `sleep 301` at work, and of the agent killed outright): its terminal tool starts the command outside what the system shows under the agent, so a Thread
    /// that was closed left it running, and so did the end of the agent's group; its own Stop, `session/cancel`, ends it (`traces/hermes/hermes_question_stop.jsonl`: `[Command interrupted]` a second after the Stop).
    fn commands_end_only_by_cancel(&self) -> bool {
        true
    }

    /// The model is told to end every wakeup of a loop with the bare line `LOOP_COMPLETE`, and the wakeup showed it as the person's text (T26, 0.23.6).
    fn loop_end_word(&self) -> Option<&'static str> {
        Some("LOOP_COMPLETE")
    }

    /// The first title that a wakeup gives the session is its own label, `[/loop wakeup #1, every 1m]` (T26, 0.23.6), and took the tab's name from the person's work. Only the label's opening is read: the number and the
    /// cadence in it change. The title that the agent gives a moment later (`Loop wakeup say ok`) names the work and stays. The other title of its own that names no work is `Session title request`, which its titler gave a
    /// session whose first turn was stopped before it had said anything (SEEN on 0.23.2, `traces/hermes/hermes_question_stop.jsonl`): the tab keeps the name it had, and a title that only begins with those words is a real one.
    /// A session whose turn began with a command of the person's (`/plan`, `/init`) is titled by the command in brackets, with the start of what the command asks for after it (SEEN on 0.23.2: `[/plan — plan mode]`,
    /// `[/init] The user wants you to generate an…`, the real name coming only after the turn): that names no work either, and the wakeup label is one of them.
    fn is_wakeup_label(&self, title: &str) -> bool {
        is_command_in_brackets(title) || title.trim().eq_ignore_ascii_case("Session title request")
    }

    /// Its `initialize` answer has no `mcpCapabilities` (SEEN on 0.23.2, `traces/hermes/hermes_read.jsonl`), and a `session/new` that names a server at an address is taken all the same: the server is
    /// started as a client of that address and its tools are called (SEEN with a stand-in server). So the address is given where the handshake says nothing, and not where it says `http: false`.
    fn takes_an_address_unsaid(&self) -> bool {
        true
    }

    /// The tools of a server are not in its own list: it looks them up with `tool_search` and reads one with `tool_describe` before it calls it (SEEN on 0.23.2, the titles of `traces/hermes/hermes_question.jsonl` and
    /// `hermes_tools.jsonl`). It reads no `instructions` of a server and its `session/new` takes no `systemPrompt` (its `initialize` has none in `sessionCapabilities`), so the words of its Thread's first turn are the one
    /// place that can tell it how Cursio starts an agent (`agent_start`): the session of the 2026-12-09 that was asked for OpenCode had been told that it could "run agents in Cursio's panes" and typed `opencode run` itself.
    fn tool_search(&self) -> Option<&'static str> {
        Some("tool_search")
    }

    /// SEEN on 0.23.2 (the real call of Cursio's `pane_list`, and the `tool_describe` that came before it): the adapter writes the result of a call for its model, as the name that the model knows the tool by and the
    /// word `result` on a first line, and the result after it as a bullet (`mcp__editor_cursio_86ff2559__pane_list result`, then `- **result:** []`): a name with a number in it, and markup of its own, around the
    /// two characters that the tool returned. The row says the result alone (see `result_of`). The answer of `tool_describe` is the schema of a tool in nested bullets, which only the model reads, and its row says
    /// none of it: the title says the call. Only that exact shape is cut; any other text is left as it came.
    fn result_without_marks(&self, update: &Value) -> Option<Value> {
        let blocks = update.get("content")?.as_array()?;
        let searched = text(update, "kind") == Some("search");
        let mut kept = Vec::with_capacity(blocks.len());
        let mut cut = false;
        for block in blocks {
            let words = block.get("content").unwrap_or(block).get("text").and_then(Value::as_str);
            let Some(result) = words.and_then(|words| result_of(words).map(str::to_string).or_else(|| searched.then(|| search_answer(words)).flatten())) else {
                kept.push(block.clone());
                continue;
            };
            cut = true;
            // A block that says nothing now is no block: the row shows no empty line.
            if !result.is_empty() {
                let mut block = block.clone();
                let at = if block.get("content").is_some() { "/content/text" } else { "/text" };
                *block.pointer_mut(at)? = Value::String(result);
                kept.push(block);
            }
        }
        if !cut {
            return None;
        }
        let mut said = update.clone();
        said["content"] = Value::Array(kept);
        Some(said)
    }

    /// SEEN on 0.23.2 and 1.0.0 in every command of its real runs: the result of its terminal tool is written for its model, as the line `terminal result` and a bullet for each field (`- **output:** ...`,
    /// `- **exit_code:** 127`, `- **hint:** ...`), and that of its tool that runs a program as `Exit code: 0` and `Output:`. The row says what the command printed, and a command that failed says its code (`hermes_command`).
    fn command_result(&self, words: &str) -> Option<CommandResult> {
        hermes_command::command_result(words)
    }
}

/// Whether a title is a command in brackets: `[/`, the word of the command (up to a space or the closing bracket), and nothing glued to it. A word that goes on into a path (`[/tmp/x] fix`) and a bracket that holds
/// no command (`[WIP] fix`) are names.
fn is_command_in_brackets(title: &str) -> bool {
    let Some(rest) = title.trim_start().strip_prefix("[/") else {
        return false;
    };
    let word = rest.find(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '-' | '_' | ':' | '.'))).unwrap_or(rest.len());
    word > 0 && rest[word..].chars().next().is_none_or(|ch| ch == ']' || ch.is_whitespace())
}

/// What Hermes Agent says, after its name, when it is up and has no provider to ask (SEEN on a real run of 2026-12-11: `Hermes is not connected to any AI provider yet. Run `hermes model` ...`).
const NOT_CONNECTED: &str = "is not connected to any AI provider yet";

/// What the failure that follows that line says of itself (SEEN on the same run: `Internal error`, with the details `admitted_turn_failed`).
const TURN_FAILED: &str = "admitted_turn_failed";

/// The sentences that Hermes Agent's failure copy closes a turn with when the turn ended without a reply (`agent/turn_failure_copy.py` of 0.22.2: the notice of a turn that failed, of one that failed after some of its
/// actions ran, and of an automated delivery that was cut), as another client of Hermes quotes them. Only the first was SEEN, on three real days of 2026-12-12 (a model that was gone, a key that was refused and a cap
/// that was reached, `acp/tests/hermes_failed_days.rs`); what Hermes closes a turn with on a day of another cause, and the other two sentences, are owed.
const FAILED_TURN_NOTICES: [&str; 3] = [
    "Your request was not processed. Send it again if you still want me to carry it out.",
    "This turn did not complete. Some actions may already have run; verify their effects before resending.",
    "An automated delivery was interrupted and was not run again. Some actions may already have run; verify their effects.",
];

/// The notice of `FAILED_TURN_NOTICES` that `answer`, the whole of what the agent said since its last step, ends with as a line of its own, as a failure with no cause (the words say none). A sentence that stands in
/// the middle of other words, or on the line of other words, is an answer.
fn failed_turn_notice(answer: &str) -> Option<SaidFailure> {
    let said = answer.trim();
    let notice = FAILED_TURN_NOTICES.iter().find(|notice| said.ends_with(**notice))?;
    let before = &said[..said.len() - notice.len()];
    (before.is_empty() || before.ends_with('\n')).then(|| SaidFailure { cause: None, said: (*notice).to_string() })
}

/// The most bytes before the closing sentence that are taken for the cause of a failed turn: what Hermes Agent says of a provider's refusal is a few lines (SEEN on 2026-12-12: 222, 264 and 355 bytes before the sentence), and a
/// longer text is an answer that the failure cut short, which is no account of why.
const MOST_CAUSE: usize = 1_500;

/// The words that stand before the notice of `FAILED_TURN_NOTICES` that `answer` ends with as a line of its own, when they are some and not many (`MOST_CAUSE`). Hermes Agent tells a provider's refusal as its answer, and closes it with the
/// notice, whatever the cause was: its own sentence of what happened, a blank line, the provider's words with their status (`Provider said: HTTP 404: ...`), a blank line and the notice. Nothing is read of the words here: the window's
/// table of causes reads them by their form, as it reads the words of any provider. `None` where the answer does not end with the notice, or the notice is the whole of it (there is no cause then), or there are more words than a
/// refusal is.
fn cause_before_notice(answer: &str) -> Option<String> {
    let said = answer.trim();
    let notice = FAILED_TURN_NOTICES.iter().find(|notice| said.ends_with(**notice))?;
    let before = &said[..said.len() - notice.len()];
    if !before.ends_with('\n') {
        return None;
    }
    let cause = before.trim();
    (!cause.is_empty() && cause.len() <= MOST_CAUSE).then(|| cause.to_string())
}

/// The mark that the adapter puts before the result of a call: a bullet whose key is `result`, and a space.
const RESULT_MARK: &str = "- **result:** ";

/// The tool whose answer is the schema of other tools, and the bullet that its answer opens with (`- **tools:**`, then one nested bullet for each tool).
const DESCRIBE: &str = "tool_describe";
const DESCRIBED: &str = "- **tools:**";

/// The tool that searches the tools there are by words, and the bullet that its answer opens with (`- **queries:**`, then the queries, the count of tools, and the tools that match each query with their
/// descriptions: 20 to 50 lines that are the model's to read).
const SEARCH: &str = "tool_search";
const SEARCHED: &str = "- **queries:**";

/// What a text that the adapter wrote as the result of a call says for a person, where it is written in exactly the shape that the real wire showed: a first line that is one word and ` result`, a line break,
/// and then the mark of a result and what the tool returned, to the end of the text (`[]`; nothing, where the mark has no words after it). The answer of `tool_describe` has a first line of its own name and
/// the bullet `- **tools:**` after it, and that of `tool_search` the bullet `- **queries:**`: both are nothing for a person, the empty string. `None` for a text that has no first line of that shape, has no such
/// second line (a result without its first line, the mark in the middle of words, a first line and nothing else, a tool's name at the start of words that go on), and so for every text that is not the adapter's.
/// A search that answers in the shape of any other result (the mark and its words) is read as one.
fn result_of(words: &str) -> Option<&str> {
    let (first, body) = words.split_once('\n')?;
    let name = first.strip_suffix(" result")?;
    if name.is_empty() || name.contains(char::is_whitespace) {
        return None;
    }
    if name == DESCRIBE {
        return body.starts_with(DESCRIBED).then_some("");
    }
    if name == SEARCH && body.starts_with(SEARCHED) {
        return Some("");
    }
    body.strip_prefix(RESULT_MARK)
}

/// What a search of files says for a person where its answer is the one that says nothing was found or that it could not search. SEEN on 0.23.2 (`captures/hermes-0.23.2-search-run-read-write`): the answer of `search_files`
/// is a JSON object, `{"total_count": 0}` for a search that found nothing, and `{"total_count": 0, "error": "Search failed: rg: regex parse error: ..."}` for one that failed. The first is no words at all, the
/// row says `No results` itself; the second is the message of the error. An answer that has a count above nought (its hits were never seen), another key, a count that is no number or no object at all is no such
/// answer and is left as it came, as is a message with nothing in it.
fn search_answer(words: &str) -> Option<String> {
    let Value::Object(answer) = serde_json::from_str::<Value>(words.trim()).ok()? else {
        return None;
    };
    if answer.get("total_count").and_then(Value::as_u64) != Some(0) || answer.keys().any(|key| key != "total_count" && key != "error") {
        return None;
    }
    match answer.get("error") {
        None => Some(String::new()),
        Some(Value::String(error)) => Some(error.trim().to_string()).filter(|error| !error.is_empty()),
        Some(_) => None,
    }
}

/// The name that a client gave a server, from the name that Hermes Agent calls it by: `editor_`, the name, an underscore and eight lower-case hexadecimal digits (SEEN: `editor_cursio_86ff2559`). `None` for any
/// other name, so that a server from Hermes' own list, and a name that only looks like this one, are said as they are.
fn name_sent_by_the_client(server: &str) -> Option<&str> {
    let (name, hash) = server.strip_prefix("editor_")?.rsplit_once('_')?;
    (!name.is_empty() && hash.len() == 8 && hash.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))).then_some(name)
}

/// Whether a line of a file as Hermes Agent numbers it: digits (after the spaces that pad them), a bar, then the line itself, which may be empty (`12|`).
fn is_numbered(line: &str) -> bool {
    let line = line.trim_start_matches(' ');
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && line.as_bytes().get(digits) == Some(&b'|')
}

/// The text without each fence that opens with three backticks alone on a line and whose lines, up to the line of three backticks alone that closes it (or the end of the text, where it was cut), are numbered, and
/// at least one is. A fence with a language after its backticks, an empty one and one that has a line that is not numbered stay whole, as does every line outside a numbered fence: the lines that are left are joined
/// as they stood. `None` where no fence was left out, so that words of another shape are shown as they were said.
fn without_numbered_fences(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut kept: Vec<&str> = Vec::with_capacity(lines.len());
    let mut left_out = false;
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        if !line.trim_end().starts_with("```") {
            kept.push(line);
            at += 1;
            continue;
        }
        let close = lines[at + 1..].iter().position(|inner| inner.trim_end() == "```").map(|offset| at + 1 + offset);
        let after = close.map_or(lines.len(), |close| close + 1);
        let inside = &lines[at + 1..close.unwrap_or(lines.len())];
        if line.trim_end() == "```" && !inside.is_empty() && inside.iter().all(|inner| is_numbered(inner)) {
            left_out = true;
        } else {
            kept.extend(&lines[at..after]);
        }
        at = after;
    }
    // The blank line that parted the header from the fence goes with it: a result that ends in a line of nothing shows an empty row under the header.
    if left_out {
        while kept.last().is_some_and(|line| line.trim().is_empty()) {
            kept.pop();
        }
    }
    left_out.then(|| kept.join("\n"))
}

// ---- a call that hands work to helpers ----------------------------------------------------------

/// How Hermes Agent words a call that hands work to helpers. SEEN on 0.23.6 (a real turn that handed a read to one helper): the call is a `tool_call` titled `delegate_task: 1 tasks: Read the file README.md in the fold...`
/// (the number of goals, then the first goal cut at forty characters with three dots), kind `execute`, with no `name`, no `_meta` and no input; its content is one text, `Delegating 1 tasks`, a blank line, and the goals,
/// each on a line of its own with its number (`1. Read the file README.md ...`). A tenth of a second later an update completes the call with the one text `{"status": "dispatched", "mode": "background", "count": 1,
/// "delegation_id": "deleg_...", "goals": [...]}`: the helpers go on in the background, and what they found comes as a new message of the agent after the turn is over, which names no delegation. The helper's own calls
/// (`read_file: README.md`) are calls of the Thread's own, with nothing that says whose they are.
///
/// The call is worded as the Thread words the helper call of any agent (`delegate`, kind `subagent`, the goals as the prompt of its input, the first goal as its title), ONE card for the goals of a call, as the call is one
/// and the helpers' words come in one message; the title says how many more goals there are (`... (+1 more)`). The completion that says `background` is also the launch of a helper that goes on after the call, which the card
/// reads as such (`launched`): the call stays at work and the roster has the helper, until the turns close it (`holds_helpers_by_turn`).
const DELEGATION: &str = "delegate_task:";

/// The longest line of a goal that a title keeps.
const MOST_GOAL: usize = 120;

/// The words of the text blocks of a call's content, in the order they came, joined by line breaks. A block is a text (`{type: "text", text}`) or holds one (`{type: "content", content: {type: "text", text}}`).
fn said_in(update: &Value) -> String {
    let blocks = update.get("content").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    blocks.iter().filter_map(|block| block.get("content").unwrap_or(block).get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n")
}

/// A goal without the number that a list put in front of it (`1. `), if it has one.
fn without_number(goal: &str) -> &str {
    let goal = goal.trim();
    let digits = goal.bytes().take_while(u8::is_ascii_digit).count();
    match goal[digits..].strip_prefix(". ") {
        Some(rest) if digits > 0 => rest.trim_start(),
        _ => goal,
    }
}

/// The first line of a text of goals as the title of a card says it: without its number and cut at `MOST_GOAL` characters (the last a `…` where it was cut). `None` where there is no line with words.
fn first_goal(goals: &str) -> Option<String> {
    let line = without_number(goals.lines().map(str::trim).find(|line| !line.is_empty())?);
    if line.chars().count() <= MOST_GOAL {
        return Some(line.to_string());
    }
    Some(format!("{}…", crate::graphemes::head(line, MOST_GOAL - 1)))
}

/// The title of the card of a call that handed `count` goals over, the first of which is `first`: the goal, and how many more there are where there are.
fn delegation_title(first: &str, count: usize) -> String {
    if count > 1 { format!("{first} (+{} more)", count - 1) } else { first.to_string() }
}

/// The frame of a call that hands work to helpers, as the engine reads one from every agent, or `None` for any other: a title that begins `delegate_task:`. The number of goals is the first word after it, and the goals are the
/// lines of the content after its first line (`Delegating N tasks`); the call has no input, so the goals are made one (`prompt`) and the content, which the card's prompt says, is left out, so that it is not shown twice.
fn delegation_call(update: &Value) -> Option<Value> {
    let named = text(update, "title")?.trim().strip_prefix(DELEGATION)?.trim();
    let count = named.split_whitespace().next().and_then(|word| word.parse::<usize>().ok()).unwrap_or(1).max(1);
    let said = said_in(update);
    let goals = said.split_once('\n').map_or("", |(_, goals)| goals.trim());
    let goals = if count == 1 { without_number(goals) } else { goals };
    let first = first_goal(goals).or_else(|| named.split_once(':').map(|(_, goal)| goal.trim().to_string()).filter(|goal| !goal.is_empty()));
    let mut frame = update.as_object()?.clone();
    frame.insert("name".into(), json!("delegate"));
    frame.insert("kind".into(), json!("subagent"));
    if let Some(first) = &first {
        frame.insert("title".into(), json!(delegation_title(first, count)));
    }
    if !goals.is_empty() && !frame.contains_key("rawInput") {
        frame.insert("rawInput".into(), json!({ "prompt": goals }));
    }
    frame.remove("content");
    Some(Value::Object(frame))
}

/// The frame of the update that says the helpers were dispatched, as the engine reads one from every agent, or `None` for any other words: the one text of its content is a JSON object whose `status` is `dispatched`
/// and that has a `delegation_id`. Its words are `dispatched in the background` and not the JSON, and the title is made again from the `goals` it holds, as the call's was, in case the call's was cut.
fn dispatch_update(update: &Value) -> Option<Value> {
    let said = said_in(update);
    let result: Value = serde_json::from_str(said.trim()).ok().filter(Value::is_object)?;
    if text(&result, "status")? != "dispatched" {
        return None;
    }
    text(&result, "delegation_id")?;
    let goals: Vec<&str> = result.get("goals").and_then(Value::as_array).map_or_else(Vec::new, |goals| goals.iter().filter_map(Value::as_str).collect());
    let mut frame = update.as_object()?.clone();
    frame.insert("name".into(), json!("delegate"));
    frame.insert("kind".into(), json!("subagent"));
    if let Some(first) = goals.first().and_then(|goal| first_goal(goal)) {
        frame.insert("title".into(), json!(delegation_title(&first, goals.len())));
    }
    frame.insert("content".into(), json!([{ "type": "content", "content": { "type": "text", "text": tr!("dispatched in the background") } }]));
    Some(Value::Object(frame))
}

/// The update that completes a delegation whose helpers the agent says run `background`, read as the helper at work (`HelperFrame::Launched`): the call stays at work with its words `dispatched in the background` for as
/// long as the helper does, and the roster has the helper running apart from the turn. `worded` is the update as `dispatch_update` words it. The helper is named by the id that Hermes gives its first child (`subagent_ids`,
/// the name its own `delegate_task` takes to stop one), or by the delegation where it names none; a call of several goals is ONE helper, as it is one card and one report (`delegation_title` says how many more
/// there are). Nothing else is made up: the wire names no kind of helper, no state and no end. An update that does not say `background`, one that is not the call's completion, and any other result are left as they came.
fn launched(update: &Value, worded: Value) -> Option<HelperFrame> {
    if text(update, "status")? != "completed" {
        return None;
    }
    let result: Value = serde_json::from_str(said_in(update).trim()).ok().filter(Value::is_object)?;
    if text(&result, "mode")? != "background" {
        return None;
    }
    let first_child = result.get("subagent_ids").and_then(Value::as_array).and_then(|ids| ids.iter().filter_map(Value::as_str).map(str::trim).find(|id| !id.is_empty()));
    let helper = first_child.or_else(|| text(&result, "delegation_id"))?;
    let goals: Vec<&str> = result.get("goals").and_then(Value::as_array).map_or_else(Vec::new, |goals| goals.iter().filter_map(Value::as_str).collect());
    let mut frame = worded;
    frame.as_object_mut()?.insert("status".into(), json!("in_progress"));
    Some(HelperFrame::Launched {
        update: frame,
        helper: helper.to_string(),
        kind: None,
        title: goals.first().and_then(|goal| first_goal(goal)).map(|first| delegation_title(&first, goals.len())),
        task: (!goals.is_empty()).then(|| goals.join("\n")),
    })
}

/// How the title of the call that searches for tools begins: the agent's name for the tool, its own words, and a middle dot before the first query (`tool_search: Searching tools · question`).
const TOOL_SEARCH: &str = "tool_search: Searching tools \u{b7} ";

/// The tools of the agent that write a file, patch one and search for files, as the title of a call begins: the kind of the call, the agent's name for the tool with its colon, and the verb that the Thread says the
/// call with (`file_tool_words`).
const FILE_TOOLS: [(&str, &str, &str); 3] = [("edit", "write_file:", "Write"), ("edit", "patch:", "Edit"), ("search", "search_files:", "Search")];

/// A call of one of the tools of `FILE_TOOLS`, said as its verb and what it was about: the file that the call named for a write and a patch (the name after the colon where it named none), and what was searched for
/// for a search. A title with nothing after the colon or a line break in it, one of another kind and one that only looks like these are none of them.
fn file_tool_words(call: &CallWords<'_>) -> Option<Reworded> {
    let title = call.title.trim();
    let (_, name, verb) = FILE_TOOLS.iter().find(|(kind, name, _)| *kind == call.kind && title.starts_with(name))?;
    let after = title[name.len()..].trim();
    let about = if call.kind == "search" { after } else { call.file().unwrap_or(after) };
    (!about.is_empty() && !about.contains(char::is_control)).then(|| Reworded::titled(format!("{verb} {about}")))
}

/// How the title of a shell call begins: the agent's name for the tool and a space (`terminal: ls -la`). It is no part of a command, and the shell is never asked to run it.
const TERMINAL: &str = "terminal: ";

/// The title of a shell call without the count that the agent adds when the line holds more than one command, and that count where there is one: `ls -la + 2 commands` is `ls -la` and ` + 2 commands`. SEEN on 0.23.2
/// (three real calls and a fourth in a capture): the first command, then ` + 1 command` or ` + N commands` for the others, the noun in the singular for one and in the plural for any other number. Anything else
/// (a number that is not made of digits, nothing before the plus, the wrong noun) is no such count and is not cut.
fn counted_commands(title: &str) -> Option<(&str, &str)> {
    let (head, tail) = title.rsplit_once(" + ")?;
    let (number, noun) = tail.split_once(' ')?;
    let count = number.parse::<u64>().ok().filter(|count| *count > 0 && count.to_string() == number)?;
    let right = if count == 1 { "command" } else { "commands" };
    (noun == right && !head.trim().is_empty()).then(|| (head.trim_end(), &title[head.len()..]))
}

/// The first frame of a shell call, with its title as the Thread says a command: the command alone. Hermes Agent titles it `terminal: ` and the first command, and for a line of several commands ` + N commands`
/// after it (SEEN on 0.23.2: `terminal: which cursio + 2 commands`, the line itself standing in the content after `$ `), which read as a log line and not as what was run. The name of the agent's own tool is cut
/// wherever the call is a shell call. The count is cut only where the line that the same frame carries does not itself end with those words: a command that a person typed to end in ` + 1 command` has no count of the
/// agent's after it, and one whose line is not in the frame cannot be told from one that has, so both keep what they were titled. `None` for any other frame, and for a title with nothing after the name.
fn terminal_call(update: &Value) -> Option<Value> {
    if text(update, "sessionUpdate")? != "tool_call" || text(update, "kind")? != "execute" {
        return None;
    }
    let named = text(update, "title")?.trim().strip_prefix(TERMINAL)?.trim();
    if named.is_empty() || named.contains(char::is_control) {
        return None;
    }
    let line = said_in(update);
    let title = match counted_commands(named) {
        Some((command, count)) if line.strip_prefix("$ ").is_some_and(|typed| !typed.trim_end().ends_with(count)) => command,
        _ => named,
    };
    let mut frame = update.as_object()?.clone();
    frame.insert("title".into(), json!(title));
    Some(Value::Object(frame))
}

/// How the title of a call that runs Python begins: the agent's name for the tool and a space (`execute_code: import os ...`).
const EXECUTE_CODE: &str = "execute_code: ";

/// The first line of the code that the text of a call that runs Python holds: the words `Running Python helper script:` and the code in a fence (SEEN on 0.23.2 and 1.0.0, the real calls of `captures/hermes-0.23.2-execute-code-and-read`
/// and `captures/hermes-1.0.0-edit`). The line is the first of the fence that has anything in it, without the space round it. `None` where no fence is opened or the fence has nothing in it.
fn first_code_line(words: &str) -> Option<&str> {
    let mut lines = words.lines();
    lines.find(|line| line.trim_start().starts_with("```"))?;
    lines.map(str::trim).take_while(|line| !line.starts_with("```")).find(|line| !line.is_empty())
}

/// The first frame of a call that runs Python, with its title as the Thread says a command: the first line of the code. Hermes Agent titles it `execute_code: ` and the whole code as one line, its lines joined by a
/// space and the end cut with `...` (`execute_code: import os, subprocess cwd = "/tmp/work" print("cwd:", ...`), which read as the name of a tool and as code that no line of a file ever was. The first line of the code is in
/// the text of the same frame, in a fence, and is what a row of OpenCode's code tool says as well; where the frame has no such line the title is the agent's own, without the name of the tool. `None` for any other frame, for a
/// call of another kind, and for a title with nothing after the name or a line break in it.
fn code_call(update: &Value) -> Option<Value> {
    if text(update, "sessionUpdate")? != "tool_call" || text(update, "kind")? != "execute" {
        return None;
    }
    let named = text(update, "title")?.trim().strip_prefix(EXECUTE_CODE)?.trim();
    if named.is_empty() || named.contains(char::is_control) {
        return None;
    }
    let said = said_in(update);
    let title = first_code_line(&said).filter(|line| !line.contains(char::is_control)).unwrap_or(named);
    let mut frame = update.as_object()?.clone();
    frame.insert("title".into(), json!(title));
    Some(Value::Object(frame))
}

/// How the title of a call that looks at an image begins: the agent's name for the tool and a colon, then the question that it asked of the image (`vision_analyze: Describe this image in one sentence.`).
const VISION: &str = "vision_analyze:";

/// The words that end a call that looked at an image: a mark, the name of the agent's tool and `completed`. They say what the row says by its end already (SEEN on 1.0.0, `captures/hermes-1.0.0-image`).
const VISION_END: &str = "\u{2705} vision_analyze completed";

/// The first frame of a call that looks at an image, said as the Thread says a read of a file (`Reworded::read`, which is what the card of Antigravity makes of the read of a picture that a person sent): the image
/// is what the row names, in place of the agent's own name for its tool and its question (`Read vision_analyze: Describe this image in one sentence.`). The call has no input; the text of its first frame is the
/// JSON of what it was given, `image_url` and `question` (SEEN on 1.0.0), and the card says the question in place of that JSON. `None` for any other frame, for a call of another kind and for text that is no such JSON.
fn vision_call(update: &Value) -> Option<Value> {
    if text(update, "sessionUpdate")? != "tool_call" || text(update, "kind")? != "read" || !text(update, "title")?.trim().starts_with(VISION) {
        return None;
    }
    let given: Value = serde_json::from_str(said_in(update).trim()).ok().filter(Value::is_object)?;
    let title = Reworded::read(text(&given, "image_url")?)?.title;
    let mut frame = update.as_object()?.clone();
    frame.insert("title".into(), json!(title));
    match text(&given, "question").map(str::trim).filter(|question| !question.is_empty()) {
        Some(question) => frame.insert("content".into(), json!([{ "type": "content", "content": { "type": "text", "text": question } }])),
        None => frame.remove("content"),
    };
    Some(Value::Object(frame))
}

/// The end of a call that looks at an image, when its one block of words is the line that says it is over (`VISION_END`): the telling without its words. A telling that has no `content` leaves the words that the call
/// stood with as they were (the question, `vision_call`), where one that has an empty list takes them away. `None` for any other frame.
fn vision_end(update: &Value) -> Option<Value> {
    if text(update, "sessionUpdate")? != "tool_call_update" {
        return None;
    }
    let [block] = update.get("content")?.as_array()?.as_slice() else {
        return None;
    };
    if block.get("content").unwrap_or(block).get("text").and_then(Value::as_str)?.trim() != VISION_END {
        return None;
    }
    let mut frame = update.as_object()?.clone();
    frame.remove("content");
    Some(Value::Object(frame))
}

/// The box of Hermes Agent 0.23.2, between two rules as wide as the screen (`Edge::Flush`, `draft_frame`). Seen on its real screens (`real_screens_tests`, 110 columns and 70): `❯` and a space at the left
/// edge, then the words; a line that is longer than the screen goes on in the next row from the first column with no indent, because the terminal wraps it at the last column, in the middle of a word if
/// need be (a row that stops short ends a line that the person ended with Return). Under the lower rule stands ONE status row that begins with `☤` (the model, the context, the clock and the folder),
/// which is what says that two rules are Hermes's box: the message that was sent and the answer stand between two rules of forty columns too. The empty box shows an example sentence that is not the same
/// at each start (`Explain this error and how to fix it` at 110 columns, `Set a reminder or schedule a recurring task` at 70) and the screen's text keeps it where words would stand, with the cursor before
/// it: so the card is `ghost` and only the cursor tells the words from the example. At work the upper rule has a title (`── ⠧ Working… · 2s ──`), the box says `type to redirect this turn · Tab queues it for
/// after` and the status row names `enter interrupt` and `ctrl+c stop`, so nothing is read (`agent_sense` does not know these words, `elsewhere` does).
pub const DRAFT_FRAME: DraftFrame = DraftFrame {
    edge: Edge::Flush,
    marks: &["\u{276f}"],
    indent: 0,
    foot: &["\u{2624}"],
    status_row: false,
    foot_rows: 1,
    ghost: true,
    placeholders: &[Placeholder::Line("Explain this error and how to fix it"), Placeholder::Line("type to redirect this turn \u{b7} Tab queues it for after")],
    stands_for: &[],
    elsewhere: &["enter interrupt", "ctrl+c stop", "to navigate", "enter to select", "enter to confirm", "esc to cancel", "(esc)"],
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Hermes,
    key: "hermes",
    display_name: NAME,
    chip_label: "Hermes",
    tui_binary: "hermes",
    binaries: &["hermes"],
    // Its `initialize` names itself `hermes-agent`, and a Thread says that name as its first word.
    aliases: &["hermes-agent"],
    // `hermes acp` is the program itself with a word, not an adapter in front of it, and it is not in the ACP registry: its page names it.
    default_acp_command: Some("hermes acp"),
    // It has a screen of its own (SEEN: the title, the box of tools, the model line and the prompt; `--tui`, `--cli` and `--native` are the flags that choose it) that is
    // worth a pane, so a palette entry of it starts the screen and the Thread is the other way in. NOTE: no window code reads this cell (the doctor's card dump only prints it); what the
    // new tab's page opened for it in a real window was a Thread, as it does for the other new agents, and that is not changed by this card or by its door to the screen.
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    // `--help` of the program (SEEN) names no flag that takes a first message and leaves the screen open: `-z PROMPT` is a one-shot that prints and ends, and `--resume` and
    // `--continue` go back to a session. Whether `hermes [chat]` has a flag of its own for a first message is not known: its own page was not read. So nothing is put on a line.
    initial_prompt_flag: None,
    config_env_var: Some("HERMES_HOME"),
    config_env_vars: &["HERMES_HOME"],
    // SEEN: a real run made `<home>/.hermes/` and put everything there that was listed in the header (`config.yaml`, `auth.json`, `shell-hooks-allowlist.json`, `state.db`,
    // `kanban.db`, `projects.db`, `hooks/`, `plugins/`, `memories/`, `logs/`, `SOUL.md`); `HERMES_HOME` and `HOME` both move it, and the card names `HERMES_HOME` because that is the
    // one that is the program's own. Another program's code that works on real homes finds the same folder.
    default_home_rel: ".hermes",
    // Its sessions are rows of `state.db` (SQLite, SEEN: the tables `sessions` and `messages`), not files that Cursio could read.
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-hermes.svg",
    // SEEN (the `config.yaml` that a fresh home made, 2,457 lines of comments with `# mcp_servers:` as a commented example, so a fresh file has no active key of that name): its servers
    // are the `mcp_servers:` mapping of `<home>/.hermes/config.yaml`, `NAME: {command, args, env}` for a program on stdio and `NAME: {url}` for a remote one, with `sampling`, `keepalive` and
    // `lazy` as options; PAGE: `hermes mcp list|remove|test|configure|login|reauth|catalog|install` are commands of it; SEEN: its `initialize` says no `mcpCapabilities`. BUILT 2026-11-22: the
    // shape is `YamlMcpServers` (Cursio has no YAML reader): the names under `mcp_servers:` are read by the lines of the file (Customize lists them, and a file that does not read cleanly says so in
    // words and shows no count), and Cursio's own entry is written as one block between two marker lines, only where the file has no `mcp_servers:` of its own (else it is refused in words: a
    // person's lines are never moved) and is taken out again byte for byte (`yaml_mcp.rs`, which shares its text editor with the hooks). The library reads and writes none of it. NOT run: a real
    // Hermes reading that block and starting `cursio mcp` from it (the entry is the shape that the template's comment shows, and no run has seen Hermes list it), and `hermes mcp add`, which
    // was never run to see what it writes.
    mcp_config_rel: Some("config.yaml"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(super::McpConfigShape::YamlMcpServers),
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    mcp_cli_setup: None,
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[],
    mcp_has_embedded_projects_table: false,
    // It has skills, and no page of its names the folder: linking one into a guessed folder would write into a person's home.
    skills_subdir: None,
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: false,
    prompt_folders: &[],
    // HOOKS (built 2026-11-22; the pane decision was made first, and it is yes): SEEN on 2026-11-21 in a real run (`FACTS_2.md` points 8 and 9, `agent/shell_hooks.py` of 0.23.2): the hooks
    // of `config.yaml` run inside a background gateway that every screen and every Thread of one home share, so a hook gets NONE of the `CURSIO_*` that the pane gave `hermes` (6 events of 6 had
    // neither `CURSIO_PANE` nor `CURSIO_SOCK`; the sentence that stood here, that a screen's hook is told its pane by them, was FALSE), and what it is told is a SESSION, `session_id` = the full
    // `local-<64 hex>`. The one link to a pane is the banner: `Session: ` and the first eight hex characters of that id, in the pane's own text. So a report finds its pane by reading the
    // text of the panes that could be the screen, through the panes that the server's welcome lists and its `Read` (`hooks::tell_by_screen`), and says nothing when none shows it (a Thread tells Cursio everything over
    // its protocol: a report with `platform` `acp` is told to no pane, and a report is never made a row among the agents outside Cursio). The command is `'<program of this Cursio>' hook hermes`
    // (Hermes splits it and runs it with no shell, so `"$CURSIO_BIN" hook ...` is a program called `$CURSIO_BIN`); it is an absolute path, and when that moves the hook finds no program, Hermes
    // goes on (it fails open) and `status` says the block is not what this Cursio writes until `install` brings it up (`hermes_hooks.rs`, the head of the file). The hooks are one block of
    // `config.yaml` between two marker lines, written only when the file has no active `hooks:` of its own (else refused in words, never a line of the person's rewritten), and the CONSENT is a pair
    // (event, command) in `<home>/shell-hooks-allowlist.json` for each event, added by install and taken out by uninstall, with no `hooks_auto_accept`, no `--accept-hooks` and no `HERMES_ACCEPT_HOOKS`
    // ever set by Cursio. SEEN events: `on_session_open`, `on_session_start`, `pre_llm_call`, `pre_tool_call`, `post_tool_call`, `post_llm_call`, `on_session_end` (it fires after EVERY turn) and, when
    // a screen closed, `on_session_finalize`; NOT seen: `subagent_stop`, `post_compaction` and any event about an approval (map to nothing, and what asks on the screen is read off the screen).
    // Four are set up (`pre_llm_call`, `pre_tool_call`, `post_llm_call`, `on_session_end`: `HERMES_EVENTS`); the session events are not, because `on_session_open` fires before the banner is drawn.
    // NOT seen: the real screen's payloads were not kept (`hooks_seen_screen/` is gone), the ones in `hermes_hooks_tests.rs` are the protocol run's nine with `platform` `cli` as `FACTS_2.md` point 8 says it;
    // and `hermes --tui` shows no banner that was seen, so a TUI session is told to no pane.
    hooks: Some(&super::hermes_hooks::HOOKS),
    // SEEN: its sessions are rows of `<home>/.hermes/state.db` (SQLite: the tables `sessions` and `messages` among 14 others). A reader of that file is a feature of its own and is not
    // built, so no list of its past sessions is read from disk; what it says when asked, and the table that its screen's own program prints, are `asked_sessions` below.
    sessions: None,
    // SEEN of a real read: a `tool_call` of kind `read` titled `read_file: NAME`, no permission ask, and a reply that begins with two newlines, all as the protocol words them, so the card says nothing of
    // those. What it does say is the numbered fence of a file it read (`1|alpha line`): `read_result_without_numbers` (b4737) leaves it out of the row of the call. The replay of that turn is the real
    // wire (`traces/hermes/hermes_read.jsonl`, since 2026-12-04; the head of this file tells how it differs from the copy that stood there before).
    acp_quirks: &ACP_QUIRKS,
    // Its sessions are the ones it says it has when it is asked (`ASKED` above; SEEN: `sessionCapabilities` has `list`, a real call answered `{sessions: []}` for a fresh folder, and on 2026-11-21 a
    // list that had the sessions of protocol runs and NOT the ones that its screen began): the Sessions panel lists them, and with them the screen's own, from the table of `hermes sessions list --source cli`
    // that `asked::refresh` reads (`hermes_sessions.rs`), and a row goes back to one by `session.resume_words`, in its own screen, or as a Thread by `session/load` of the same id (both SEEN to work).
    asked_sessions: Some(&ASKED),
    // The mark of Hermes Agent (`assets/logos/hermes.svg`): `hermesagent.svg` of Lobe Icons (MIT) at commit 9752d967494e48d8f83f2808feb2b0207bf70997, which is the portrait that the
    // project uses as its own icon, with its three paths joined into one (`assets/logos/NOTICE`). The file is in one ink and has no hue of its own, so the card writes no colour for it.
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "Lobe Icons' hermesagent.svg at commit 9752d967494e48d8f83f2808feb2b0207bf70997 (MIT), the portrait that the project uses as its own icon, its three paths joined into one; it has no hue of its own, so none is written",
    },
    // The sheet above: no settings file (it is YAML), the door and the rule files of its Customize slice.
    settings_sheet: Some(&SHEET),
    // Rose, a choice of this table (no icon of Hermes was sampled, see `mark`): a messenger. It plays a show of its own since b2795 (`Show::Courier`: a line of light that races along the track and lays a
    // letter down at the handle), where it played the comet that dsh plays before; the palette and the field of strokes are as they were. Its `session/new` says an option
    // `reasoning_effort` (SEEN: category `thought_level`, current `medium`; `--reasoning LEVEL` is the flag of its start line), but the stops that it offers are not in hand, so no
    // stop has a word of its own and the row waits for the day they are.
    effort_look: EffortLook {
        word: None,
        rainbow: false,
        show: Show::Courier,
        handle: Handle::Disc,
        dark: Hue { base: 0xF43F5E, glow: 0xFFC1CC },
        light: Hue { base: 0xBE123C, glow: 0xE04468 },
        ramp: Ramp::Strokes,
    },
    // ONE word of its start line, SEEN on 2026-11-21 in `hermes --help` of 0.23.2 at 250 columns (the help text only, nothing was run): `--yolo` "Bypass all dangerous command approval prompts
    // (use at your own risk)". A start that has it asks for nothing first, so it is `Full`, and a helper that is started with it holds more than a Manager that asks may give it: the card is refused
    // for it as the others are. The word is only NAMED here so that it can be read; it is never added to a start (the card's own line, `hermes acp`, carries no word of power) and no mode is chosen
    // for the person. `--accept-hooks` stands in the same help, and what it lets the agent do is not said in the lines that were kept, so it is not named. Its permission choice is an option of the
    // session (SEEN: `edit_approval_policy`, category `mode`, current `ask`, beside the modes `default`, `accept_edits` and `dont_ask`), and the descriptions of those modes speak of EDITS only ("Ask
    // before edits."): what it does about a command in each is not said, so no row of `mode_power` is written and the modes read as unknown, as they did. The floor is the lowest rung, which is
    // all that is known of a start with no word: a plain `hermes` asks for nothing of the table, and what it does by itself is not claimed.
    power: super::power::PowerTable {
        floor: super::power::Level::Safe,
        words: &[super::power::PowerWord {
            flags: &["--yolo"],
            value: None,
            level: super::power::Level::Full,
            why: "`hermes --help` of 0.23.2 (read on 2026-11-21, at 250 columns): `--yolo  Bypass all dangerous command approval prompts (use at your own risk)`",
        }],
        mode_power: &[],
        bare: None,
        terminal_only: &[],
    },
    // The latest release of the repository `NousResearch/hermes-agent`: its `releases/latest` answered 302 to `.../releases/tag/v0.23.3` (SEEN, 2026-11-21, while 0.23.2 was installed), which
    // `update_version::from_tag` reads as 0.23.3. It is the one request that the app's own check makes, as Codex's and OpenCode's feeds are.
    update_feed: super::update_feed::Feed::GithubTag("NousResearch/hermes-agent"),
    // Its own `--help` names `update` ("Pull the latest changes from git and reinstall dependencies") and `update --check` ("Check whether an update is available without installing anything"), SEEN,
    // 2026-11-21: the help text only, nothing was run. The line that is typed is `hermes update`; the look asks the release already, so `--check` is not typed.
    update_line: Some("hermes update"),
    update_major: None,
    // It can fork a session (SEEN on 0.23.2, 2026-12-08: `sessionCapabilities` has `fork` and `session/fork` answered with a new id), but none of its modes only reads, which is what a side question asks for. SEEN in the real
    // `session/new`: the option `edit_approval_policy` (`ask`, `workspace_session`, `session`) and the older modes `default` (`Ask before edits.`), `accept_edits` (`Auto-allow workspace and temp-dir edits; still asks for
    // sensitive paths.`) and `dont_ask` (`Auto-allow file edits for this session except sensitive paths.`): all three speak of EDITS only. And in `default` a turn that was asked to run `mkdir probe_dir && rm -rf probe_dir`
    // ran it with no ask at all: the call's own result says `Command was flagged (recursive delete) and auto-approved by smart approval`. So no mode of it holds a side to reading.
    side: super::side::NO_SIDE,
    // SEEN on 2026-11-21: `session/load` and `session/resume` of a session that its screen began went through ACP and replayed the turn. SEEN with a real 1.0.0 on 2026-12-11: a second process went back to the session of an
    // earlier one by `session/load`, and before its answer came the replayed rows (the person's words, the thought, the call of its own memory tool, then the old answer, `OK`), and the next answer held the word that only the
    // first turn had been given (`traces/hermes/hermes_resume.jsonl`, read by `wake_traces_tests`). Hermes also kept that word with its own memory tool, so the go-back is shown by the replayed rows and the next answer together, and
    // not by the word alone. A start of it is 3 s on a warm home and 10 to 25 s on the first runs, which a person waits for again after a sleep.
    wake: super::wake::Wake::Load,
    // Its tools are Cursio's at an address, with the person's own servers beside it as programs. Its real answer to `initialize` has no `mcpCapabilities` at all (`traces/hermes/hermes_read.jsonl`), which for every other
    // agent means "a program". SEEN on 0.23.2, a real `session/new` that named ONE server at an address (type `http`, a name, a url, no headers) was accepted all the same, and a stand-in server saw `initialize`, `tools/list`
    // and `tools/call` from it: its adapter reads every entry that is not a program as an address with its headers and tests no capability (`_mcp_server_config`). So the card says the address
    // (`HermesQuirks::takes_an_address_unsaid`) where its handshake does not, and a handshake that says `http: false` is believed over the card (`Doorway::learn`).
    tools_door: super::ToolsDoor::Http,
    // It has NO question tool of its own (SEEN in a real run of 2026-12-06, the cell X3 C08: it searched its tools twice, `ask user multiple choice question` and `ask_user`, found none among 24 and asked in
    // plain text), and Cursio's own `ask_user_question` is listed only at the address of the Thread (`mcp/ask.rs`: the program of the door `Stdio` has no one to ask). With the address the card says both: the two
    // fields change together (`tools_door_tests`).
    lacks_question_tool: true,
    // The installer at its own address, SEEN 2026-11-21: `https://hermes-agent.nousresearch.com/install.sh` answered 200 with a script of 68 KB, which refuses Windows ("On Windows use
    // install.ps1"). Shown, copied or typed into a tab, never run by Cursio. It is a line for a Unix shell, so a PC is told where its installer is, in words (`windows` below), and is shown
    // no line. The homepage is in the catalogue's `Meta`.
    install: &[super::first_hour::InstallWay { label: "curl", line: "curl -fsSL https://hermes-agent.nousresearch.com/install.sh | bash", note: "" }],
    // `hermes acp --setup` is its sign-in at a terminal. A person whose model comes through a router on their own Mac goes through the same
    // setup and gives the router's address as the provider's: Cursio reads and writes no key and no address of it.
    sign_in: "hermes acp --setup",
    known_bad: &[],
    // With hooks the card is no longer `tells_by_itself` (`welcome/one_source_tests.rs`): what Continue gives it is its hooks (the block of `config.yaml` and the pairs of its allowlist), and a pane of its
    // screen shows the setup pill until they are in. What its hooks say is when it works and when a turn is done: no event about an approval was seen, so a question on the screen is read off the screen
    // (`tells_when_it_asks: false`, as Cursor's and Antigravity's are), and a Thread asks exactly over its protocol. Its folder is its own (`~/.hermes` is made by Hermes), so it says that Hermes
    // is here. (The first run of a new home asks on its screen whether to share data: that question is the person's, and no setup of Cursio's answers it.)
    first_screen: super::first_hour::FirstScreen {
        gives: "Shows when it works and when it is done. When it asks you, Cursio reads that off its screen; as a Thread it asks exactly",
        tells_when_it_asks: false,
        takes_provider_keys: true,
        ..super::first_hour::FirstScreen::STANDARD
    },
    // `unknown`: its `--help` has `-m/--model MODEL` (and the variable `HERMES_INFERENCE_MODEL`) and says that it "applies to -z/--oneshot and --tui". The screen that a pane of it runs is plain
    // `hermes` (SEEN: a title, a box of tools and a prompt), and the help names `--tui`, `--cli` and `--native` as the flags that choose a screen, so that `-m` is read by the screen that plain
    // `hermes` shows is not known: a line with it might be a no-op, and a helper that is started in a terminal with a model is refused in words, as it was. A Thread takes a model by the `--model`
    // of its own line. What plain `hermes` does with `-m` is owed to one run.
    terminal_model_flag: None,
    // `hermes --resume SESSION` (or `-r`) goes back to a session in its own screen "by ID or title", and `--continue [NAME]` to the last one (SEEN in its `--help`). FACTS SEEN on 2026-11-21 (21:03, a real
    // Hermes Agent 0.23.2 in a private home; `FACTS_2.md` points 1 to 7): (a) `hermes --resume local-<64 hex>` on its own screen RESUMES that conversation (`Resumed session ...`, a box `Previous Conversation`),
    // so the words below are right for the id of a Thread's session, which `session/new` gives as that same `local-<64 hex>` (`acpSessionId`, `currentHermesSessionId` and `rootHermesSessionId` of
    // `_meta.hermes.sessionProvenance`); (b) the banner's `Session: 68caf3ca` is the first eight hex characters after `local-` of the full id, so a screen is told apart by the hook's full `session_id` and never by
    // the eight characters (an id that short is no id to go back by, and `hermes_sessions.rs` refuses one); (c) ACP `session/list` shows ONLY the sessions that a protocol run began: a session that the SCREEN
    // began (`hermes sessions list --source cli`) is not in it, so until 2026-11-22 the Sessions panel did not list the sessions that the screen began; (d) `session/load` and `session/resume` of a
    // screen-begun id work through ACP and replay the turn, so a screen's session can be carried into a Thread by that id. WHAT LANDED for (c): `asked::refresh` adds the rows of that table to the answer of
    // `session/list` (`hermes_sessions.rs`: read by the columns of its header, a folder by its NAME, a line that does not read cleanly left out), so such a row opens in the screen by `hermes --resume ID` and as
    // a Thread by `session/load` of the same id. SEEN on 2026-11-25 (a real Hermes Agent 0.23.2 (2026.9.24) in a private home, on glm-5.3-flash): (e) the table of `hermes sessions list --source cli` is real and is the
    // shape that `hermes_sessions.rs` reads: four columns under the header `Title  Workspace  Last Active  ID`, the title (a dash until Hermes has made one), the workspace (the NAME of the folder, not its path), when it was
    // last active in words and the whole id; (f) no flag of its screen forks a session (none is in the part of `--help` that was kept), and its PROTOCOL forks both kinds of session from a fresh `hermes acp`: `session/fork`
    // of a session that a protocol run began (a Thread's) and of one that its own screen began (`hermes chat -q TEXT --oneshot`, listed as `source: cli`, an id `local-<64 hex>`) was ready at once with ANOTHER session,
    // which knew what had been said in the first, and `session/load` of the screen's id in a third fresh process was ready and replayed it. So `fork` is `Acp`: a row of a session that is over offers Fork, as omp's does,
    // and the Thread that it opens asks the agent to fork by the id. NOT seen: a screen's session carried into a Thread by the window's own switch.
    session: super::session_facts::SessionFacts {
        resume_words: &["hermes", "--resume"],
        format: None,
        fork: super::session_facts::ForkOnScreen::Acp,
        // Its skills are typed as `/NAME` in its Thread and are its own there (`chat_offer::skills`); no other Thread lists them (`NativeSource::own_thread_only`).
        native_source: Some(crate::library::NativeSource::Hermes),
        wire: "hermes",
        in_a_thread: super::session_facts::InAThread::Never,
        fork_at_a_message: false,
    },
    // True with the YAML shape above: `cursio mcp install hermes` writes the block of `mcp_servers:` (NOT tried on a real Hermes, see `mcp_config_rel`), and `cursio mcp uninstall hermes` takes it out.
    mcp_install: true,
    extension: None,
    // Its hook is `cursio hook hermes` (the command of `hermes_hooks::command_for`), which Hermes runs with no shell.
    hook_words: super::hook_words::HookWords { runs_hook_command: true, ..super::hook_words::HookWords::NONE },
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    // `unknown`: whether it runs its commands through the client's terminal has not been looked at.
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: Some(&DRAFT_FRAME),
    // SEEN: `hermes --version` prints `Hermes Agent v0.23.2 (2026.9.24) · upstream 27ea115f` and the install folder on the next line. The first line is the answer
    // (`update_check::agents::installed_in` reads `0.23.2` out of it and not the date after it: `hermes_tests/seen.rs`). The readers that ask every program with `--version` when a card
    // says none (the Agents page, the first screen) are unchanged by it; the two that need the card to say it (the look against a feed, the read after an update) ask this card now:
    // it has a feed and an update line.
    version_args: Some(&["--version"]),
    // What a start takes when the Mac is busy, which the field asks for, and 45 is a bound with room over what was timed, not the mean of anything: on the first runs `initialize` took
    // 5 to 12 s (62 plugins load first) and `session/new` 5 to 13 s, 25 s together, and a start that long is a normal one that the default of 20 s would tell as silent. On a warm home
    // they took 0.8 s and 2.5 s, so the number only lengthens the time before a Thread says that the agent has said nothing. The first `session/new` of a NEW home took over 120 s.
    typical_start_secs: 45,
    // That first `session/new` of a new home (above) is given 5 minutes before the Thread says that the agent said nothing (b2793), where every other session is given 2. The probe said
    // `over 120 s` and no more: 300 s is a bound that this card chose with room, and not a time that was measured; it only lengthens the wait, and a Thread whose agent answers does not wait for it.
    first_session_within_secs: Some(300),
    customize: CUSTOMIZE,
    // The model and the level of a Thread are not put on the line of its screen: the model's id is `custom:glm-5.3-flash` in a Thread and `glm-5.3-flash` on the screen's own line, so what
    // `-m` takes is not seen, and `--reasoning LEVEL` is a flag whose levels are not in hand.
    terminal_picks: super::terminal_picks::TerminalPicks::NONE,
    forced_effort: None,
    // SEEN 2026-11-21: its installer for Windows is a script at `https://hermes-agent.nousresearch.com/install.ps1` (94 KB, its first line "Hermes Agent bootstrap"). How that script is run is on no
    // page that was read, so the card says where it is, in words, and shows no line. No page says whether `hermes` runs on Windows by the name it has here, where it puts its program or what it
    // asks of the computer, so nothing else of Windows is written.
    windows: super::windows::OnWindows {
        install_words: Some("Its installer for Windows is the script at https://hermes-agent.nousresearch.com/install.ps1."),
        ..super::windows::OnWindows::UNKNOWN
    },
    // Its `state.db` has a row for each session with the model and the provider it ran through (SEEN on 0.23.2, 2026-12-04, `session_picks_newer`); a pick of its approvals or its level leaves no trace there.
    session_picks: super::session_picks::SessionPicks { record: Some(super::session_picks::Record::HermesStore), mode: None },
    // No reader: nothing of Hermes' own list of what runs has been looked at.
    running: None,
    // The kinds are the agent's own words for its modes (SEEN in `session/new`): `default` is "Ask before edits.", `accept_edits` is "Auto-allow workspace and temp-dir edits; still asks for
    // sensitive paths." and `dont_ask` is "Auto-allow file edits for this session except sensitive paths." The last is no open lock, whatever its name says: it speaks of edits only, as the option
    // `edit_approval_policy` does (`ask`, `workspace_session`, `session`). And `default` is no lock either: a real turn ran a shell command in it with no ask (see `MODE_LOOK`).
    mode_look: MODE_LOOK,
    // Nothing says that its screen can join a session that runs: another Hermes on it is the only way that is known.
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another Hermes Agent on it" },
    air: &[],
    model_list: super::model_list::ModelList::None { why: "its models come in the answer to a new session, so asking for them would leave a session in the person's list" },
    // The commands of Hermes Agent 0.23.2's own screen that its ACP side refuses. Its `/help` lists 119 rows (an alias is a row of its own) and over ACP it advertises 14: a gateway runs the commands that
    // it has reviewed and answers the rest with a note of its own ("/history is not available on the shared gateway yet", with the address of its table of what the gateway has, SEEN for `/history` and
    // `/config`). 27 of the names here are the ones that table marks as refused or unavailable over ACP and that the window does not answer first and the common list does not hold; a Thread says where the screen is
    // and offers it, where it used to send the line to be refused. `stop` was a 28th and is not here any more: its docs say that `/stop` (gateway or CLI) ends the background delegations that the Stop of a
    // turn, which is `session/cancel`, leaves running, so the line goes to the gateway, which runs the lines of its registry over ACP at once (that it ends them there is not seen yet).
    // 25 more names of its screen are not in that table (`snapshot`, `snap`, `egress`, `sessions`, `heartbeat`, `hb`, `proactive`, `subgoal`, `export`, `import`,
    // `codex-runtime`, `battery`, `focus`, `indicator`, `subscription`, `upgrade`, `topup`, `gateway`, `hatch`, `generate-pet`, `reload-mcp`, `reload-skills` and the spellings of three with an underscore): they stay out
    // until one is tried by hand, because several write files or open a page. A name that Hermes advertises, or a skill is called, stays the agent's (`Talk::has`).
    // `yolo` and `approvals` are on the list for the opposite reason: its gateway RUNS them. `/yolo` over ACP answered "YOLO mode ON for this session - all commands auto-approved" (SEEN 2026-12-04, one
    // message chunk and no update of any option), and its table runs `/approvals` as a setting of the session; from then on Hermes asks about nothing, while what a Thread can show of its approvals
    // (the option `edit_approval_policy`, which speaks of edits) stays as it was and nothing tells the Thread that it happened. The one line typed here would take away what the person chose, with
    // nothing to say so, so it is said where it is: on the screen, where Hermes shows its state.
    // Hermes Agent 1.0.0 (READ in its own generated table of what each client does with each of its 91 commands, `gateway-command-parity`, and in its registry; nothing was run) has none of those 25 names: it
    // folded them into `/backup snapshot|export|import`, `/billing topup|upgrade`, `/reload mcp|skills` and `/pet hatch`. Of its four new commands `/backup` is client-local and refused over ACP, so it is the last
    // name below; `/mcp` is refused the same way and is answered by the window first (the common list), so the card does not list it; `/billing` is run by the gateway, and `/mute` is messaging-only and on no screen.
    screen_only: &[
        "redraw", "history", "save", "prompt", "compose", "rewind", "handoff", "worktree", "rollback", "agents", "journey", "learning", "memory-graph", "statusbar", "sb", "timestamps", "ts", "yolo",
        "approvals", "skin", "wake", "palette", "copy", "paste", "image", "pet", "browser", "quit", "exit", "backup",
    ],
    // Its way to sign in is a terminal way of its own (`hermes acp --setup`), which a Thread already runs at the pane's terminal: nothing here changes.
    sign_in_route: super::SignInRoute::InThread,
    // SEEN by a run against a real Hermes 0.23.2 (b3472): its launcher syncs its dependencies into every NEW data root before it answers `initialize` and says so on its error output (`hermes: preparing
    // dependencies for this data root`): 20 to 26 s on a quiet Mac and 59 to 82 s at a load of 20, past the 30 s that a program on the disk is given. A person who runs `hermes update` or points
    // `HERMES_HOME` at a new folder met a dead Thread. 120 s is the bound that a package runner is given (`acp::FETCHING_START_WITHIN`), with room and no measured time.
    // b5660, probes of 2026-12-08 against the harness's Hermes 0.23.2 with no Cursio in the way (`hermes acp` in a NEW private data root, `initialize` and nothing else): the first start did not answer in 240 s, the second in the same root did not
    // either, and the third answered after 151 s (10.5 minutes of wall time, load 4.8 to 9.3); a second run took 331 s alone at a load of 10. Past 120 s, then, and still the number stays: a new data root says that it is getting itself ready before
    // the install begins (`hermes: preparing dependencies for this data root...`, then `→ Installing Python dependencies…`: the stderr of a run whose sync was cut), so the wait follows what the agent says it is doing and not a long bound of the card's
    // own: a start goes on past this number for as long as the launcher says it is preparing or prints a line, to a quarter of an hour (`Engine::start_goes_on`), and one that is silent is given up on here, times the factor of a busy computer.
    // The words of a start that is given up on say what it was doing (`slow_start_words`).
    initialize_within_secs: Some(120),
    own_screen: super::own_screen::NOTHING_KNOWN,
    // Hermes Agent's screen lists `/quit` and `/exit`, two names of the command that ends the program (`chat_offer::droid_hermes_screen_tests` walks its commands word by word); the card types the first.
    exit_line: Some("/quit"),
    delivery: super::delivery::Delivery::first_turn_and_nothing(
        "its hooks run in a gateway that every screen shares, so no start note reaches one screen, and no page of it names a folder of skills",
    ),
    // Real screens and wires of Hermes Agent 0.23.2 (2026-12-04) and real runs of the Thread's cells on 0.23.6 and on 1.0.0 (2026-12-09).
    tested_versions: Some(super::tested_versions::TestedVersions::between("0.23.2", "1.0.0")),
    profile_forms: None,
    restart_words: super::restart_words::HERMES,
};
