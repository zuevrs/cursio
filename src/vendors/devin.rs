//! Vendor specification for Devin CLI, the coding agent of Cognition (the program `devin`).
//!
//! Devin speaks the Agent Client Protocol itself: `devin acp` is a server over standard input and output, and no adapter stands between it and
//! Cursio. The cells below hold three kinds of fact, and the comment over a cell says which it is:
//! - SEEN: what the real program, version 3000.14.30821, did when it was run on 2026-11-21 in a home of its own, through a local router and with
//!   no account of anybody's: its own screens, its `--help`, `initialize`, `session/new` and a turn that read a file over ACP, the six hooks that a
//!   run of it made, the files it wrote (`config.json`, `mcp_config.json`, what `devin mcp add` and `devin mcp remove` did to the second), and
//!   what a window of Cursio showed of it (a Thread that answered a turn, the way to its own screen and back with the same conversation);
//! - ITS DOCS: the documentation that the program carries with it (`share/devin/docs`, of the very build, read on 2026-11-21). What a page of it
//!   says that no run showed is called "its docs" over the cell, and a page is not a run;
//! - THE PAGES': what the same documentation on the web and its entry in the ACP registry said when they were read on 2026-11-18, and nothing ran.
//!
//! `initialize` was seen on the build of 2026-11-18 and on this one alike (the same capabilities), so the words of its answer are both builds'.
//! A real turn needs an account, or a stand-in for the model's server that stands outside this repository; with neither, what the card says of a
//! turn (how its tools are worded, what it asks) is what the wires of a run showed and no more. A cell that none of the three says is `Unknown`,
//! `None` or empty, with the reason over the line, and is never a guess.

use super::draft_frame::{DraftFrame, Edge, Placeholder};
use super::effort_look::{EffortLook, Handle, Hue, Ramp, Show};
use super::reword::{Earlier, HelperFrame};
use super::settings_sheet::{FileFormat, KeyKind, Rule, SettingKey, SettingsFile, folder_file, project_file};
use super::{CallWords, Reworded, SettingsSheet, StoppedCall, VendorAcpQuirks, VendorHooks, VendorId, VendorSpec};
use crate::hooks::{Told, Verdict, normal, other_step, run_for, text, wants};
use crate::install::{Hooked, hooks_add, hooks_has, hooks_remove, json_command, read_for_status, shown, status_json};
use crate::wire::AgentState;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// What Devin keeps of the seven kinds of the Customize view (`customize.rs`). Two kinds are read, from what the real program showed (SEEN, 2026-11-21): its servers, which
/// `devin mcp add` writes to the file that the card's `mcp_*` facts name, and the hooks of its `config.json`, in the nested shape that its page gives (a project file
/// `.devin/hooks.v1.json` has the object for its whole file with no `hooks` key above it, a shape that no reader of the view has, so it is not read). Its skills, rules
/// and custom subagents are read too since 2026-12-01, from the folders that its documentation (docs.devin.ai) names, and each cell says which page. Its commands and plugins stay
/// `Unknown`, which is drawn as a line that says Cursio does not read it, never as none: its help lists commands that PRINT where skills, rules and plugins are kept
/// (`devin skills paths`, `devin rules paths`, `devin plugins`), and no run of them has been read.
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, HOOKS_NESTED, MD, Place, Shape, Spot};
    Customize {
        // docs.devin.ai/cli/extensibility/skills/overview, "Where Skills Live": `.devin/skills/<name>/SKILL.md` and `.agents/skills/<name>/SKILL.md` in a project, `~/.config/devin/skills/` (its
        // own folder, `%APPDATA%\devin\skills\` on a PC) and `~/.agents/skills/` in the home. The same table names `.windsurf/skills`, `.kiro/skills` and `~/.codeium/<channel>/skills`, and
        // the page says it also reads the skills that other tools keep in their own folders (`.claude/skills`, `.codex/skills`, `.github/skills`): none of those is listed, since they are
        // other products' places and a thing found there is theirs. Not the whole `SHARED` set: the page names `.agents/skills` and not `.agent/skills`. The page does not say whether a link
        // that leaves its `skills/` folder is followed, so the card has no `skills_subdir` and Cursio puts no skill of its own there (`customize_tests.rs` names the cards that read skills and give none).
        skills: Cell::Has(Place::of(&[
            Spot::new(Base::Agent, "skills", Shape::SkillDirs),
            Spot::new(Base::Project, ".devin/skills", Shape::SkillDirs),
            Spot::new(Base::Home, ".agents/skills", Shape::SkillDirs),
            Spot::new(Base::Project, ".agents/skills", Shape::SkillDirs),
        ])),
        servers: Cell::Has(Place::FROM_CARD),
        // docs.devin.ai/cli/extensibility/rules: the shared rules file at the project's root and, as "Global Rules", one of the same name in the user config folder (`~/.config/devin/`, `%APPDATA%\devin\` on a PC),
        // `CLAUDE.md` of a project as a compatible name ("Supported File Names"), and "Rules in the .devin Directory": one rule per `.md` file of `.devin/rules/`, in the project and in `~/.devin/rules/`.
        // Not listed: `AGENTS.local.md`, `.windsurfrules`, the single `.devin/global_rules.md`, the same folders of Windsurf, and the global `~/.claude/CLAUDE.md` that the page says it reads.
        rules: Cell::Has(
            Place::of(&[
                Spot::new(Base::Agent, "AGENTS.md", Shape::File),
                Spot::new(Base::Project, "CLAUDE.md", Shape::File),
                Spot::new(Base::Project, ".devin/rules", MD),
                Spot::new(Base::Home, ".devin/rules", MD),
            ])
            .shared(),
        ),
        // No page names a folder of commands of its own: its skills are what a person types as `/name` (docs.devin.ai/cli/extensibility/skills/overview), and the table of the import of other tools
        // (the extensibility overview, "Configuration Import") says that the `.claude/` directory brings in "Commands", which would make them another tool's files and no folder of Devin's.
        // That is not settled by any page, so it stays `Unknown`.
        commands: Cell::Unknown,
        hooks: Cell::Has(Place::of(&[Spot::new(Base::Agent, SETTINGS_FILE, HOOKS_NESTED)])),
        // docs.devin.ai/cli/subagents, "Creating a Custom Subagent": a flat `agents/<name>.md` in `.devin/agents/` or `.agents/agents/` of a project and in `~/.config/devin/agents/` (`%APPDATA%\devin\agents\`
        // on a PC); the page also allows a folder `agents/<name>/AGENT.md`, which the `.md` files listed here do not include.
        subagents: Cell::Has(Place::of(&[
            Spot::new(Base::Agent, "agents", MD),
            Spot::new(Base::Project, ".devin/agents", MD),
            Spot::new(Base::Project, ".agents/agents", MD),
        ])),
        plugins: Cell::Unknown,
        unread: &[],
    }
};

/// How Devin lists its sessions: the list reads no file of Devin's (they are in `~/.local/share/devin/cli/sessions.db`, SQLite, SEEN; only the picks of a session on its screen are read from it, `session_picks_newer`, and the last exchanges of one for the preview that a Thread that goes back to it shows, `devin_tail`), and Devin says what it has when it is asked (ACP `session/list`, which
/// its `initialize` advertises (SEEN on devin 3000.14.30821, 2026-11-21: `list` stands with `additionalDirectories`, `close` and `delete` among its session capabilities), which was not sent to a real Devin, and whose answer `asked` keeps).
pub struct DevinAsked;

pub static ASKED: DevinAsked = DevinAsked;

impl super::VendorAskedStore for DevinAsked {
    fn sessions(&self, roots: &[std::path::PathBuf], dir: &std::path::Path, reach: crate::sessions::Reach<'_>) -> Vec<crate::sessions::Past> {
        crate::asked::sessions_in(crate::sessions::Product::Devin, dir, roots, reach)
    }

    fn has_content(&self, dir: &std::path::Path, who: &str, cwd: &std::path::Path, id: &str) -> bool {
        crate::asked::has_content(dir, who, cwd, id)
    }

    fn reads_tail(&self) -> bool {
        super::devin_tail::can_read()
    }

    fn tail(&self, id: &str, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
        super::devin_tail::rows(id, exchanges)
    }
}

/// Where Devin keeps its settings in the person's home, as the real program put them (SEEN, 2026-11-21, on macOS): `config.json` and `mcp_config.json` here, the sign-in in
/// `~/.local/share/devin/credentials.toml`, its sessions in `~/.local/share/devin/cli/sessions.db` (SQLite) and its logs under `~/.local/share/devin/cli/logs`. `HOME` moves
/// all of it (a run in a home of its own put every file there) and no variable of Devin's moves this folder alone (`--config PATH` moves its settings file only). The XDG
/// variables were NOT tried, so a person who sets `XDG_CONFIG_HOME` may have the folder somewhere else and Cursio does not look there (its docs call `~/.config/devin` the "XDG
/// path"). On Windows its docs name `%APPDATA%\devin` for `config.json` and for `mcp_config.json`, which is `AppData\Roaming\devin` below the profile, so that is the folder on a PC (a
/// roaming folder that was moved elsewhere is not asked). That is the docs' word and not a run's: no PC has run Devin. The Windows slice of the card says the same place (`places`), and the
/// card, the slice and what reads them are one thing (`devin_windows_tests`).
const HOME_REL: &str = if cfg!(windows) { "AppData/Roaming/devin" } else { ".config/devin" };

/// The list of its servers from the home (`mcp_config.json` in the folder above, `mcp_home_discovery_rels`): the same place as `HOME_REL`, written whole because a place that is a slice of a card
/// is a constant of its own.
const MCP_FILE_FROM_HOME: &str = if cfg!(windows) { "AppData/Roaming/devin/mcp_config.json" } else { ".config/devin/mcp_config.json" };

/// The file of Devin's own settings in that folder. It holds the person's keys (`version`, `shell`, `theme_mode` ...) and, under `hooks`, their hooks. Its docs say it is JSON "with
/// comment support"; a file that has a comment in it is not plain JSON, and what Cursio cannot read whole it does not write (`devin_command_at`).
const SETTINGS_FILE: &str = "config.json";

/// Where Devin keeps its settings now: `HOME_REL` below the home of the person who runs this.
pub fn devin_folder() -> PathBuf {
    crate::os_paths::below(&crate::procinfo::home().unwrap_or_default(), HOME_REL)
}

/// What the settings sheet says of Devin (`agent_sheet`). SEEN on a real `config.json` (its key names only, 2026-12-06): `version`, a number; `shell.setup_complete`, a switch; `theme_mode`, a string of a few characters
/// whose words were not seen, so it is read as text and not as a choice; and `devin.org_id`, which names the person's organization and is NEVER read here: no key and no count of this sheet has its path, so nothing of it
/// can reach a page. Its hooks are in the same file and are the business of the hooks slice of the card. The rule files are the ones that the Customize slice above lists, except the folder `~/.devin/rules`, which a sheet has
/// no word for (the project's own `.devin/rules` is read). A card with a sheet reads a project's lists of servers from the sheet, so they are the two files that `mcp_project_discovery_rels` names. Nothing is ever written.
const SHEET: SettingsSheet = SettingsSheet {
    door: tr_const!("Devin settings"),
    file: Some(SettingsFile { names: &[SETTINGS_FILE], format: FileFormat::Json }),
    keys: &[
        SettingKey { id: "theme", label: "Theme", about: "The colors of Devin's own screen", paths: &[&["theme_mode"]], kind: KeyKind::Text },
        SettingKey { id: "shell_setup", label: "Shell setup", about: "Whether Devin marks the setup of its shell as complete", paths: &[&["shell", "setup_complete"]], kind: KeyKind::Switch },
    ],
    counted: &[],
    rules: &[project_file("AGENTS.md"), folder_file("AGENTS.md"), project_file("CLAUDE.md"), Rule::Folder { dir: ".devin/rules" }],
    project_servers: &[".devin/mcp_config.json", ".devin/mcp_config.local.json"],
};

/// The events of Devin that Cursio is told of: a session begins and ends, a turn begins and ends, a tool is done, and it asks to be allowed.
/// SEEN on a real run (2026-11-21, through ACP, with a project file `.devin/hooks.v1.json` that dumped what each hook was given): `SessionStart`, `UserPromptSubmit`, `PreToolUse`,
/// `PostToolUse`, `Stop` and `SessionEnd`. NOT seen: `PermissionRequest`, which its docs name as the event for a decision about a permission (the run asked for none), so what Cursio
/// reads of it is the shape of Claude Code's and is the one event of this list that was never run. `PreToolUse` is seen and not set up: a tool that is done says the agent is at work
/// again, as it does for Claude Code, and each event is one more program started on every tool. `PostCompaction` was not seen and tells nothing a pane shows. What was run read the
/// PROJECT file; the user-level `hooks` key that these are written to is the other place its docs list (`~/.config/devin/config.json`), and no run of that key was made (owed).
pub const DEVIN_EVENTS: [&str; 6] = ["SessionStart", "UserPromptSubmit", "PostToolUse", "PermissionRequest", "Stop", "SessionEnd"];

/// One of Cursio's hooks, as it stands in Devin's `config.json` (its docs give `{"matcher", "hooks": [{"type": "command", "command", "timeout"}]}`, as Claude Code's does). The entry
/// carries no `matcher` (its docs: an omitted matcher matches every tool) and no `timeout` (its docs: optional, in seconds), and a hook that answers at once never needs one. An entry of
/// this shape was never given to the real program (the run used a project file that has a `command` and nothing else beside the type, owed to a run of the user file).
pub fn devin_hook() -> Value {
    json!({ "type": "command", "command": run_for("devin") })
}

/// The settings with Cursio's hooks in them, and which events were added to; `None` when they were all there already. The person's other keys and hooks stay where they were, in
/// their order (`hooks_add` keeps what it does not name).
pub fn devin_add(text: Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String> {
    hooks_add(text, "devin", &DEVIN_EVENTS, &devin_hook())
}

/// The settings without Cursio's hooks, and which events had them: what a hook of the person's own has beside Cursio's stays.
pub fn devin_remove(text: Option<&str>) -> Result<Option<(String, Vec<String>)>, String> {
    hooks_remove(text, "devin")
}

/// Which of the events the settings have a hook of Cursio's for.
pub fn devin_has(text: Option<&str>) -> Result<Vec<&'static str>, String> {
    hooks_has(text, "devin", &DEVIN_EVENTS)
}

/// What `install`, `uninstall` and `status` come to for the file `path`, which is Devin's own `config.json` and so is never taken away, whatever is left in it: only what Cursio put
/// there goes. Cursio does not MAKE the file: Devin makes it itself the first time it runs (it is there, with the person's keys in it, after any run), and what Devin does with a file
/// that has only `hooks` in it, with no `version`, was never tried, so a Devin that has not run yet is told to be started once and nothing is written for it. Its docs call the file JSON
/// "with comment support", and Cursio reads plain JSON: a file with a comment in it is told as not readable and left as it is, since what cannot be read whole is not rewritten.
pub(crate) fn devin_command_at(path: &Path, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    if verb == "install" && !path.exists() {
        return (Vec::new(), Some(format!("{} is not there yet: Devin makes it when it first runs, so start it once and set it up again", shown(path))));
    }
    json_command(
        path,
        verb,
        dry,
        |path| status_json(path, "devin", &DEVIN_EVENTS.len(), devin_has),
        |text| devin_add(text).map(|done| done.map(|(text, _)| text)),
        |text| devin_remove(text).map(|done| done.map(|(text, _)| text)),
    )
}

/// What Devin's hooks are told, on standard input, when something happens: Claude Code's shape, in `snake_case` (SEEN, 2026-11-21, six events of a run through ACP; `devin_hooks_tests`
/// keeps them as they were dumped). `UserPromptSubmit` has `prompt`, `prompt_id` and `source` (`user`); `PreToolUse` has `tool_name`, `tool_input` and `tool_use_id`; `PostToolUse` has the
/// same and a `tool_response` of `{success, output, error}` (`error` was `null`); `Stop` has `last_assistant_message`, `prompt_id` and `stop_hook_active`; `SessionStart` has `source`
/// (`startup` seen) and no `prompt_id`; `SessionEnd` has `reason` (`other` seen). None has a folder (`cwd`). Its `session_id` is two words (`innate-mind`), never a UUID. A
/// `PermissionRequest` was never seen, and is read like Claude Code's. The tool that was seen is `read` (`file_path`); the other names are its docs': its shell is `exec`, whose input is
/// `{command, shell_id}`, and the rest are told in the words that every agent's tool is (`hooks::normal`).
pub fn devin(report: &Value) -> Verdict {
    let Some(event) = text(report, "hook_event_name") else {
        return Verdict::Nothing;
    };
    let input = || report.get("tool_input").unwrap_or(&Value::Null);
    match event {
        "UserPromptSubmit" => Verdict::Say(Told {
            state: Some(AgentState::Working),
            task: text(report, "prompt").map(str::to_string),
            ..Told::default()
        }),
        // A tool that is done is a step; one that is about to run says the agent is at work and no more, as for Claude Code.
        "PreToolUse" | "PostToolUse" => {
            let step = text(report, "tool_name").filter(|_| event != "PreToolUse").and_then(|tool| other_step(shell_as_bash(tool), input()));
            Verdict::Say(Told { state: Some(AgentState::Working), activity: step, ..Told::default() })
        }
        "PermissionRequest" => Verdict::state(
            AgentState::Waiting,
            Some(match text(report, "tool_name") {
                Some(tool) => {
                    let (name, shaped) = normal(shell_as_bash(tool), input());
                    wants(&name, &shaped).unwrap_or_else(|| format!("Wants to use {tool}"))
                }
                None => "Wants a permission".to_string(),
            }),
        ),
        "Stop" => Verdict::state(AgentState::Done, text(report, "last_assistant_message").map(str::to_string)),
        "SessionStart" => match text(report, "source") {
            Some("startup" | "resume" | "clear") | None => Verdict::Clear,
            // The middle of a session that went on after its context was made smaller.
            Some(_) => Verdict::Nothing,
        },
        "SessionEnd" => Verdict::Clear,
        _ => Verdict::Nothing,
    }
}

/// Devin's shell tool, `exec` (its docs: "Tool names you can match"; the input has `command`), under the name that `hooks::normal` knows a shell by, so that a command is told as
/// `Ran cargo test` and asked about as `Wants to run cargo test`. Every other name goes through as it came.
fn shell_as_bash(tool: &str) -> &str {
    if tool == "exec" { "bash" } else { tool }
}

/// Whether a report that reached `cursio hook` under ANOTHER agent's name is Devin's. With `read_config_from.claude` on, which is the default (its page, `config/read-config-from`), Devin runs the
/// hooks that Cursio put in Claude Code's settings (`~/.claude/settings.json`, `.claude/settings.json`, `~/.claude.json`) for its own sessions too, so one Devin session reaches a pane twice: through
/// its own entry (`cursio hook devin`) and through that copy (`cursio hook claude`), where it would be told as Claude Code with Devin's ids. Two marks say whose it is. Its `session_id` is two
/// words of lower-case letters joined by a dash (`innate-mind`, SEEN), and Claude Code's is a UUID; and the environment of a hook that Devin runs has `DEVIN_PROJECT_DIR` (SEEN, beside
/// `CLAUDE_PROJECT_DIR`, which is only there for the compatibility), which says it where the id has some other look, unless the id is a UUID (a Claude Code that was started from a shell that Devin
/// started has the variable and its own kind of id). `devin_env` is what the environment says.
pub(crate) fn is_devin_report(report: &Value, devin_env: bool) -> bool {
    let id = text(report, "session_id");
    id.is_some_and(is_two_words) || (devin_env && !id.is_some_and(is_uuid))
}

/// Whether this process is a hook that Devin runs: its environment has `DEVIN_PROJECT_DIR`. A test never reads the environment of the machine it runs on (it gives `is_devin_report` the
/// fact), so a test run from inside Devin's own shell is the same as one run anywhere.
pub(crate) fn env_says_devin() -> bool {
    !cfg!(test) && std::env::var_os("DEVIN_PROJECT_DIR").is_some_and(|dir| !dir.is_empty())
}

/// Two words of lower-case letters, two to fourteen of them each, with one dash between: the look of a session id of Devin's that was seen (`innate-mind`, `juvenile-foxglove`,
/// `carnelian-dumpling`, `ablaze-aluminum`: the longest word was nine letters).
fn is_two_words(id: &str) -> bool {
    let mut words = id.split('-');
    let (Some(first), Some(second), None) = (words.next(), words.next(), words.next()) else { return false };
    [first, second].iter().all(|word| (2..=14).contains(&word.len()) && word.bytes().all(|letter| letter.is_ascii_lowercase()))
}

/// A UUID as Claude Code writes its session ids: 36 characters, a dash after the eighth, thirteenth, eighteenth and twenty-third, and hexadecimal digits between.
fn is_uuid(id: &str) -> bool {
    id.len() == 36 && id.bytes().enumerate().all(|(at, byte)| if matches!(at, 8 | 13 | 18 | 23) { byte == b'-' } else { byte.is_ascii_hexdigit() })
}

/// How Cursio is told what Devin does in a pane of its own screen: the hooks of its `config.json` (user level), so that they hold for every folder and every pane, as they do for the
/// other agents that Cursio sets up once for a person. The project file of its page, `.devin/hooks.v1.json`, is one folder's and is a file a team commits, so it is not Cursio's to write.
pub struct DevinHooks;

pub static HOOKS: DevinHooks = DevinHooks;

/// How Devin words a call that the Thread says in a shape of its own: a read, and a call that hands work to a helper. SEEN on 3000.14.30821 (the real read of `notes.txt`): the call is titled `Read file`, a title that names
/// no file, and the file is in `locations` and in `rawInput.file_path`, so a row said as `Read` and a link to a file called `file`, which is none.
///
/// SEEN on 3000.14.30821 (a real turn that handed a read to a helper): the call is named only in `_meta["cognition.ai/inferenceToolName"]` (`run_subagent`), titled `Ran explore subagent TITLE` with no kind, and its input is
/// `{profile: "subagent_explore", task, title}`; the helper's own life is then told as updates of an id that no call began, the helper's (eight hexadecimal digits: `39614bb8`): one that says it began (`_meta["cognition.ai/subagent_started"]`:
/// `agentId`, `title`, `task` that repeats the call's, `profile`, `model`), and one that says it is over (`subagent_completed`: `agentId`, `success`, `summary`). Each call that the helper makes says whose it is in
/// `_meta["cognition.ai/subagent_context"].parentAgentId`. The call itself ends last, with the helper's last words as its content.
pub struct DevinQuirks;

pub static ACP_QUIRKS: DevinQuirks = DevinQuirks;

/// The `_meta` keys under which Devin tells the life of a helper (see `DevinQuirks`).
const HELPER_STARTED: &str = "cognition.ai/subagent_started";
const HELPER_COMPLETED: &str = "cognition.ai/subagent_completed";
const HELPER_CONTEXT: &str = "cognition.ai/subagent_context";

/// The longest id of a helper that is kept: the eight digits of a real one are far from it.
const MOST_HELPER_ID: usize = 200;

/// The name of the tool that a frame says it is of, which Devin tells in `_meta["cognition.ai/inferenceToolName"]` (the call that hands work to a helper is `run_subagent`).
const TOOL_NAME: &str = "cognition.ai/inferenceToolName";

/// What a call that hands work to a helper is called, from its input (`{profile: "subagent_KIND", task, title}`): its `title`, which is a line of what the helper was sent to do, where Devin's own title of the call is
/// `Ran KIND subagent TITLE`. An input of another shape, a frame that names another tool (a tool's input may have a `title` and a `task` too), and a title that is empty or has a control character in it (a line break
/// would end the title in the middle), say nothing.
fn helper_title(call: &CallWords<'_>) -> Option<String> {
    if call.meta.and_then(|meta| text(meta, TOOL_NAME)).is_some_and(|named| named != "run_subagent") {
        return None;
    }
    let input = call.input?;
    text(input, "profile").filter(|profile| profile.starts_with("subagent_"))?;
    text(input, "task")?;
    let title = text(input, "title")?.trim();
    (!title.contains(char::is_control)).then(|| title.to_string())
}

/// The id of a helper as a frame says it: one word, not too long.
fn helper_id(said: &Value) -> Option<String> {
    text(said, "agentId").map(str::trim).filter(|id| id.chars().count() <= MOST_HELPER_ID).map(str::to_string)
}

/// The `_meta` key under which Devin lists the programs that a command runs (`["ls"]`).
const COMMAND_NAMES: &str = "cognition.ai/commandNames";

/// The most programs that a title of a command names.
const MOST_NAMED: usize = 3;

/// A command that Devin words as what it did and not as what ran: SEEN on 3000.14 (`ls -la` is titled `Listed ./`, the command only in a preview block of its first frame), where the title of
/// every other command is `Ran` and the names of its programs (`Ran ls, test, echo`). The row says the names too, so that it says what ran. A title that begins `Ran`, one that holds a word of
/// the command, and a call that has no command, are left as they were said.
fn ran_title(call: &CallWords<'_>) -> Option<String> {
    let command = text(call.input?, "command")?;
    let said = call.title.trim().to_lowercase();
    if said.is_empty() || said.starts_with("ran ") || command.split_whitespace().take(3).any(|word| word.chars().count() >= 2 && said.contains(&word.to_lowercase())) {
        return None;
    }
    let mut names: Vec<String> = call
        .meta
        .and_then(|meta| meta.get(COMMAND_NAMES))
        .and_then(Value::as_array)
        .map(|listed| listed.iter().filter_map(Value::as_str).map(str::trim).filter(|name| !name.is_empty() && !name.contains(char::is_control)).take(MOST_NAMED).map(str::to_string).collect())
        .unwrap_or_default();
    if names.is_empty() {
        let program = crate::os_paths::last_part(command.split_whitespace().next()?);
        if program.is_empty() || program.contains(char::is_control) {
            return None;
        }
        names.push(program.to_string());
    }
    Some(format!("Ran {}", names.join(", ")))
}

impl VendorAcpQuirks for DevinQuirks {
    /// A command that Devin ran in the background says it in the `_meta` of a telling of its call, which stays `in_progress`: `cognition.ai/background` is true, with the shell's id and the command (SEEN on the real run of
    /// a command in the background); it goes on after a Stop (`background::devin`).
    fn background_command(&self, call: &StoppedCall<'_>, update: &Value) -> Option<super::background::BackgroundCommand> {
        super::background::devin(call, update)
    }

    /// A read whose title names no file (`Read file`, `file`, none at all) is said from the file that the call named, as `Read` and its path, so that the row names the file and says its folder quietly and a press
    /// opens it. A title that names one, a call of another kind and a read that named no file are left as they were said. A call that hands work to a helper is said by the `title` of its input, in every frame of it: the
    /// title that Devin gives the call says the kind of helper and then the same words, and the chip of the card has the kind already. A command that Devin titles by what it did (`Listed ./`) is said by the names
    /// of its programs, as its other commands are (`ran_title`).
    fn reword_call(&self, call: &CallWords<'_>) -> Option<Reworded> {
        if let Some(title) = helper_title(call) {
            return Some(Reworded::titled(title));
        }
        if call.kind == "execute" {
            return ran_title(call).map(Reworded::titled);
        }
        if call.kind != "read" || !matches!(call.title.trim().to_ascii_lowercase().as_str(), "" | "file" | "read file") {
            return None;
        }
        Reworded::read(call.file()?)
    }

    /// SEEN on 3000.14 (`captures/devin-3000.14-background-sleep-and-read-shell`): the end of a command that ran in the background and printed nothing is two blocks of words for the model, `Exited with code N
    /// and no output` and `\nExit code: N`. The row says that it printed nothing, and the code where it is not zero, and none of those words (`devin_exit`).
    fn command_result(&self, words: &str) -> Option<super::CommandResult> {
        super::devin_exit::result(words)
    }

    /// Devin says in `initialize` that it takes a message that comes while its turn runs: `agentCapabilities._meta["cognition.ai/midTurnPrompts"]` is true (SEEN on a real run). A second `session/prompt` that was
    /// sent two seconds after a command began was read at the agent's next step, and both prompts were answered `end_turn` at the same instant at the end of the turn (the same `cognition.ai/userMessageId` on
    /// both), so a Thread sends such a message at once as the prompt that it is. The `/` of the key is `~1` in a JSON pointer.
    fn prompt_in_turn_flag(&self) -> Option<&'static str> {
        Some("/agentCapabilities/_meta/cognition.ai~1midTurnPrompts")
    }

    /// The words of a helper's life, which Devin tells as updates of an id that no call began (`DevinQuirks`): that it began, with the task that the call sent, and that it is over, with how it went and a summary. And a call
    /// that the helper made, which says whose it is. An update of an id that a call began is the call's own, whatever it carries; any other update is left as it came.
    fn helper_frame(&self, update: &Value, earlier: Option<Earlier<'_>>) -> Option<HelperFrame> {
        let meta = update.get("_meta")?;
        if earlier.is_none() {
            if let Some(started) = meta.get(HELPER_STARTED) {
                let task = text(started, "task")?;
                let said = |key: &str| text(started, key).map(|words| words.trim().to_string());
                // The kind of helper is `Explore` here and `subagent_explore` in the input of the call, and the card says the plain one, in the plain case: `explore`.
                return Some(HelperFrame::Began {
                    helper: helper_id(started)?,
                    task: task.to_string(),
                    kind: said("profile").map(|kind| kind.to_lowercase()),
                    title: said("title"),
                    model: said("model"),
                });
            }
            if let Some(over) = meta.get(HELPER_COMPLETED) {
                let ok = over.get("success").and_then(Value::as_bool).unwrap_or(true);
                return Some(HelperFrame::Over { helper: helper_id(over)?, ok, words: text(over, "summary").unwrap_or_default().to_string() });
            }
        }
        let whose = text(meta.get(HELPER_CONTEXT)?, "parentAgentId")?.trim();
        (!whose.is_empty() && whose.chars().count() <= MOST_HELPER_ID).then(|| HelperFrame::Step(whose.to_string()))
    }
}

impl VendorHooks for DevinHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        devin(report)
    }

    fn folder(&self) -> PathBuf {
        devin_folder()
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        let path = folder.join(SETTINGS_FILE);
        let place = shown(&path);
        if !folder.exists() {
            return (Hooked::NotHere, place);
        }
        let text = match read_for_status(&path) {
            Ok(text) => text,
            Err(problem) => return (Hooked::Unreadable(problem), place),
        };
        let state = match devin_has(text.as_deref()) {
            Err(problem) => Hooked::Unreadable(format!("{place} {problem}")),
            Ok(have) if have.is_empty() => Hooked::No,
            Ok(have) if have.len() == DEVIN_EVENTS.len() => Hooked::Yes,
            Ok(have) => Hooked::Partly(have.len(), DEVIN_EVENTS.len()),
        };
        (state, place)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        devin_command_at(&folder.join(SETTINGS_FILE), verb, dry)
    }
}

/// What kind each of Devin's modes is (`mode_look`), from the agent's own line for each one in its `session/new` (SEEN 2026-12-11): Code `accept-edits` "Write and edit code" (its CLI page says it
/// auto-approves the edits of the workspace and a command still asks, which is how its row of `mode_power` reads it), Smart "Auto-approve actions the model judges safe" (a judge of its own, as
/// Claude Code's `auto` is), Ask "Answer questions without code changes", Plan "Plan changes before implementing" and Bypass Permissions "Auto-approve all tool calls unless your organization's
/// policy requires approval". Each kind is the one that the same row of `mode_power` allows (`mode_look_tests.rs`).
const MODE_LOOK: super::mode_look::ModeLook = {
    use super::mode_look::ModeKind::*;
    super::mode_look::ModeLook { modes: &[("accept-edits", EditsOnly), ("smart", Auto), ("ask", ReadOnly), ("plan", Plan), ("bypass", FullAccess)], others: &[] }
};

/// What Devin's own screen takes where Settings reaches it too (`own_screen`): its screen has `/hooks`. It lists `/logout` and `/mcp` over its protocol and RUNS them as words in a Thread
/// (SEEN on a real run of 2026-12-12: `/mcp` answered `No MCP servers are configured.`, and `/logout` made it send `_cognition.ai/agent_stopped` with the cause `shutdown` and say `Logged out.
/// Use /login to authenticate again.`, the turn ending `end_turn` in both), so those two are the Thread's and not doors to its screen. What the Thread says after `/logout` is `acp/engine/logout_note.rs`.
const OWN_SCREEN: super::own_screen::OwnScreen = super::own_screen::OwnScreen {
    sign_out: super::own_screen::SignOut::Thread("/logout"),
    servers: super::own_screen::Way::Thread("/mcp"),
    plugins: super::own_screen::Way::Unknown,
    rules: super::own_screen::Way::Unknown,
    hooks: super::own_screen::Way::Screen("/hooks"),
    allowed: super::own_screen::Way::Unknown,
    tasks: super::own_screen::Way::Unknown,
};

/// The box of Devin CLI 3000.14.30821, between two rules (`Edge::Spanning`, `draft_frame`). Seen on its real screens (`real_screens_tests`, 110 columns): the mark `❭` and a space at the left edge, with no frame
/// round it, between a rule as wide as the screen and another, and under them the model (`SWE-1.6 Fast`) and a hint row (`Press Ctrl+L to clear the screen, ...`). An empty box shows
/// `Ask Devin to build features, fix bugs, or work on your code`. While a turn runs the upper rule has a title (the sent message cut short: `── Reply with the single word PONG and not… ─`, which the
/// reader allows as long as the rule is whole), the box says `Guide Devin while it works` (a placeholder) and the spinner row over it names `esc twice to interrupt`, which `agent_sense` reads, so nothing
/// is read. The cursor stands where the words end and nothing is added after them, so the card is not `ghost`.
pub const DRAFT_FRAME: DraftFrame = DraftFrame {
    edge: Edge::Spanning,
    marks: &["\u{276d}"],
    indent: 2,
    foot: &[],
    status_row: false,
    foot_rows: 1,
    ghost: false,
    placeholders: &[Placeholder::Line("Ask Devin to build features, fix bugs, or work on your code"), Placeholder::Line("Guide Devin while it works")],
    stands_for: &[],
    elsewhere: &["to navigate", "enter to select", "enter to confirm", "esc to cancel", "(esc)"],
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Devin,
    key: "devin",
    display_name: "Devin",
    chip_label: "Devin",
    tui_binary: "devin",
    binaries: &["devin"],
    // The Homebrew cask is called `devin-cli`, and so is the repository.
    aliases: &["devin-cli"],
    default_acp_command: Some("devin acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    // SEEN, 2026-11-21, in its help: `devin [OPTIONS] [PATH]... [-- <PROMPT>...] [COMMAND]`. A word that stands alone is a PATH (`Open Devin Desktop on the given path(s)`), and only the words after
    // `--` are the prompt ("use -- before the prompt"), so the first message is typed after a `--`, never bare as this card had it (a bare word would have been read as a path). `--prompt-file FILE`
    // is the other way, and a start that has the prompt in its line has no use for it.
    initial_prompt_flag: Some("-- "),
    // No variable of Devin's moves its folder (SEEN, 2026-11-21: `HOME` moves everything it keeps, and `--config PATH` moves its settings file alone). `DEVIN_MODEL`, `DEVIN_PERMISSION_MODE` and
    // `DEVIN_SANDBOX` are settings of a start. The XDG variables were NOT tried, so the card does not say that they are ignored: it only does not follow them (`HOME_REL`).
    config_env_var: None,
    config_env_vars: &[],
    // SEEN, 2026-11-21: `<home>/.config/devin` (`HOME_REL`). The folder that this said before, `.devin`, was a guess made from the PROJECT folder of its hooks and servers
    // (`.devin/hooks.v1.json`, `.devin/mcp_config.json`), which is a folder of a project and not of the person.
    default_home_rel: HOME_REL,
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-devin.svg",
    // SEEN, 2026-11-21: `devin mcp add -s user NAME -- COMMAND ARGS` writes `<home>/.config/devin/mcp_config.json`, in Devin's own folder, as `{"mcpServers": {NAME: {"command": ..., "args":
    // [...], "transport": "stdio"}}}`. The other two scopes of its page are project files, `.devin/mcp_config.json` and `.devin/mcp_config.local.json` (listed in its help, not run).
    mcp_config_rel: Some("mcp_config.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(super::McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    // The word that tells a program from a remote server in an entry is `transport` (`"stdio"`), not `type`: Cursio writes no entry of its own here (`mcp_cli_setup` has Devin's own
    // command write it), so this is only what a reader of an entry is told, and `type` is not what the real file has.
    mcp_entry_has_type: false,
    // A remote server is `devin mcp add NAME URL`, and was not run. Its docs (`mcp/configuration.mdx`) give the entry as `{"url": ..., "transport": "http"}`, so `url` is the key that holds its
    // address by its docs, and not a thing that a run showed.
    mcp_remote_url_key: "url",
    // The two commands that put Cursio's tools on the list that is for every folder and take them off. Both were RUN against the real program (SEEN, 2026-11-21): `devin mcp add -s user NAME --
    // COMMAND ARGS` wrote the entry above and printed `Added MCP server 'NAME' to user config`, and `devin mcp remove NAME -s user` took it off again. This card said `--scope user` for the second
    // (its page's long flag, never typed): the short flag after the name is what ran. Under the team settings of an organization that turns servers off, `add` printed that line too and
    // ALSO `MCP servers are disabled by your organization: the server has been added but will not be usable until allowed`: the entry IS written, and the line is Devin's own
    // (`devin auth status` says `MCP servers: disabled`). What the settings tell of it depends on how `add` ended, which was not seen: `mcp_setup::run` tells nothing of a program that
    // exited 0 (the person is told that Cursio's tools are on its list, and the warning is not shown), and of one that did not, the first line of what it wrote to stderr, else to stdout,
    // after its name (`Devin: ...`, so the settings do not call it a fault of Cursio's). What `remove` says of a name that is not there was not seen either.
    mcp_cli_setup: Some(super::McpCliSetup {
        add_prefix: &["mcp", "add", "-s", "user", "cursio", "--"],
        remove_args: &["mcp", "remove", "cursio", "-s", "user"],
        deferred_description: false,
    }),
    mcp_project_discovery_rels: &[".devin/mcp_config.json", ".devin/mcp_config.local.json"],
    mcp_home_discovery_rels: &[MCP_FILE_FROM_HOME],
    mcp_has_embedded_projects_table: false,
    skills_subdir: None,
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: false,
    prompt_folders: &[],
    // SEEN, 2026-11-21: it runs the hooks of its `config.json` (`hooks` key, Claude Code's shape) and six events of a run were caught, so Cursio sets them up there (`DevinHooks`, which says why
    // the user file and not the project's) and a pane of its own screen is told how it is by them. A Thread is told by the Thread itself and needs none.
    hooks: Some(&HOOKS),
    sessions: None,
    // What a `read` looked like on the wire (SEEN, 2026-11-21, two turns through ACP, and one through the engine of a Thread: its row said `Read file`, kind `read`, and `2 lines` for the result): a
    // `tool_call` of kind `read` titled `Read file` with the file in `locations`, then three `tool_call_update` (`in_progress` twice, `completed` with a text content `1 lines`), and no permission
    // ask. Nothing in it asks for a way to read its results, but the title of the read names no file, so the card says the read from the file that the call named (`DevinQuirks`, b5377):
    // `acp/tests/devin_read_turn.rs` gives the engine those frames as the program sent them (the record cut each at 300 characters, so the `rawInput` of the call is not in the test) and pins that one row
    // begins and ends and nobody is asked. How a COMMAND's result is worded was not in that turn.
    // SEEN again on 3000.14.30821 (`devin-2026-12-11-history` and `-reopen`, 2026-12-11): the live read ends with a text content `2 lines`, the count that the agent gives of the file it read; the same call told
    // again by `session/load` ends with no content at all (the file in `locations` and nothing else). The count is in no frame of the loaded wire, and the file may have changed since, so the loaded row says
    // nothing where the live one says `2 lines`, and no count is made up for it (the hold of `capture_rows::reopen` lists this call in `REOPEN_KNOWN`).
    acp_quirks: &ACP_QUIRKS,
    // Its sessions are the ones it says it has when it is asked (`ASKED` above; its `initialize` advertises `session/list`, SEEN on 3000.14.30821, and no `session/list` was sent to it): the Sessions panel lists them and a row goes back to one by `session.resume_words`.
    asked_sessions: Some(&ASKED),
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "no Devin icon is on this Mac: its colour was not sampled, and none is invented",
    },
    // The sheet above: Devin's own `config.json` and the rule files of its Customize slice.
    settings_sheet: Some(&SHEET),
    // Devin names no flag or setting for how much a model thinks (its global flags are `--model`, `--permission-mode`, `--sandbox` and the like), so
    // its effort card has nothing to draw until a session offers levels. Its docs (docs.devin.ai/cli/models, read 2026-12-05) say that SOME models have configurable levels and that its own screen cycles
    // them with `Alt+T` (`/model` opens the picker, `/fast` switches to the fast variant of the family): the levels are not in every model, and a word in a model's name (`SWE-2 Flash Medium`,
    // `SWE-1.6 Slow`, which Cursio recorded from the owner's session on 2026-12-05) is no option that a session offers. The footer draws the card from a `thought_level` option for every agent alike
    // (`chat_options::devin_levels_tests` types one for Devin). It takes the calm comet of an agent with no row of its own, as dsh does, in
    // a magenta that no other card has (the nearest bases are Codex's violet and Pi's pink, about 75 apart on each ground), so that its colours are apart
    // from every other card's, and not the red of a fault.
    effort_look: EffortLook {
        word: None,
        rainbow: false,
        show: Show::Comet,
        handle: Handle::Disc,
        dark: Hue { base: 0xCA3DF5, glow: 0xF0BFFF },
        light: Hue { base: 0x7E0DA0, glow: 0xB44AD6 },
        ramp: Ramp::Dots,
    },
    // The values of `--permission-mode` and the sandbox. Four values are in the REAL `--help` (SEEN, 2026-11-21, 3000.14.30821): `"auto" auto-approves read-only tools, "accept-edits" also
    // auto-approves workspace edits, "smart" additionally auto-runs actions a fast model judges safe, "dangerous" auto-approves all tools. Defaults to `permission_mode` from the config
    // file, then "auto"`, and `--sandbox` runs the exec tool's processes in the system's sandbox. The other four words (`normal`, `yolo`, `bypass`, `autonomous`) are its DOCS' and are not in
    // that help (`config/config-file.mdx`, `essential-commands.mdx`, `permissions.mdx`): they stay, since a line that names one is read as the docs say and not as nothing. Where it
    // begins when no mode is named differs by door: its help says `auto`, and its own FRESH screen showed no mode in its foot (the screen that was resumed from a Thread showed `accept edits`,
    // which was the Thread's), while `session/new` over ACP began in `accept-edits` in a home with no `permission_mode`. This table reads START LINES, so the floor is `Safe` and `bare` stays
    // unset, and the mode of a Thread is read from the mode that it says it is in (`mode_power`).
    power: super::power::PowerTable {
        floor: super::power::Level::Safe,
        words: &[
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("auto"),
                level: super::power::Level::Safe,
                why: "not raised: its help (seen on the real program, 2026-11-21) says auto auto-approves read-only tools, so every other action still asks, and that it is the mode when neither the flag nor the config file names one",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("normal"),
                level: super::power::Level::Safe,
                why: "not raised: its docs (the program's own pages, 2026-11-21) call this the default mode that keeps the normal permission checks; its help does not list the word, and calls that mode auto",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("accept-edits"),
                level: super::power::Level::Edits,
                why: "its help (seen on the real program, 2026-11-21) says accept-edits also auto-approves workspace edits (it adds them to what auto approves), and its docs say a shell command still asks",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("smart"),
                level: super::power::Level::Edits,
                why: "its help (seen on the real program, 2026-11-21) says smart additionally auto-runs actions a fast model judges safe, and its docs say it approves workspace edits like accept-edits and asks as usual when the model does not judge an action clearly safe: read as Claude Code's auto, files change without asking",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("dangerous"),
                level: super::power::Level::Full,
                why: "its help (seen on the real program, 2026-11-21) says dangerous auto-approves all tools, so nothing asks",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("yolo"),
                level: super::power::Level::Full,
                why: "its docs (2026-11-21) name /yolo and /dangerous as aliases of Bypass for the slash command; the help does not list the word for the flag, and a line that has it is read as the mode it stands for, which asks for nothing",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("bypass"),
                level: super::power::Level::Full,
                why: "its docs (`devin --permission-mode bypass`, 2026-11-21) say Bypass auto-approves every tool call; the help lists the same mode as dangerous, and the mode of its screen that is called Bypass is this one",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("autonomous"),
                level: super::power::Level::Full,
                why: "its docs (`devin --sandbox --permission-mode autonomous`, 2026-11-21) say autonomous runs shell commands and network fetches without asking, held in by the operating system's sandbox, while a direct file edit still asks; its help does not list the word. Commands run without asking, which Edits does not allow, and a file edit still asks, which Full does not, so it is read at the higher of the two, Full, and a helper that has it is never given more than its Manager has; it needs --sandbox, which native Windows cannot run (its docs say to use WSL 2)",
            },
            super::power::PowerWord {
                flags: &["--sandbox"],
                value: None,
                level: super::power::Level::Safe,
                why: "not raised: its help (seen on the real program, 2026-11-21) says --sandbox lets commands write only within the workspace and the scopes granted, which limits it; the mode autonomous is the word that asks for more",
            },
        ],
        // The modes that `session/new` of the real program offered (SEEN, 2026-11-21, three runs and a window): `accept-edits` (its menu calls it Code, and a new session began in it), `smart`, `ask`,
        // `plan` and `bypass` (its menu calls it `Bypass Pe...`, a name that the record cut: the card keeps the word that is certain). `normal`, `dangerous` and `autonomous` were not among them, so
        // a Thread that is in a mode that none of these names is read by the words it began with. What each lets it do without asking is its docs': the ids and names were seen, and a mode's
        // effect was not run.
        mode_power: &[
            super::power::ModePower {
                id: "accept-edits",
                name: "code",
                level: super::power::Level::Edits,
                why: "its CLI commands page (read on 2026-11-21, the copy that the program carries) says Accept Edits auto-approves the edits of the workspace and a command still asks; the program's menu calls this mode Code, and a new session of the real program began in it (`session/new`, 2026-11-21)",
            },
            super::power::ModePower {
                id: "smart",
                name: "smart",
                level: super::power::Level::Edits,
                why: "its CLI commands page (read on 2026-11-21, the copy that the program carries) says Smart approves workspace edits like Accept Edits and lets a fast model judge whether other actions are safe, asking as usual when it does not: read as Claude Code's auto, files change without asking; the id and the name were seen in a `session/new` of the real program (2026-11-21)",
            },
            super::power::ModePower {
                id: "ask",
                name: "ask",
                level: super::power::Level::Safe,
                why: "its CLI commands page (read on 2026-11-21, the copy that the program carries) says the `ask` profile answers questions with read-only tools (grep, glob, read, todo, ask_user_question); the id and the name were seen in a `session/new` of the real program (2026-11-21)",
            },
            super::power::ModePower {
                id: "plan",
                name: "plan",
                level: super::power::Level::Safe,
                why: "its CLI commands page (read on 2026-11-21, the copy that the program carries) says Plan proposes changes with read-only tools and changes nothing; the id and the name were seen in a `session/new` of the real program (2026-11-21)",
            },
            super::power::ModePower {
                id: "bypass",
                name: "bypass",
                level: super::power::Level::Full,
                why: "its CLI commands page (read on 2026-11-21, the copy that the program carries) says Bypass auto-approves every tool call, destructive commands among them; the id was seen in a `session/new` of the real program (2026-11-21), and its name there begins `Bypass Pe` (the record cut the rest)",
            },
        ],
        bare: None,
        terminal_only: &[],
    },
    // A JSON file whose top-level `version` is the newest (SEEN, 2026-11-21): `https://static.devin.ai/cli/current/manifest.json` answered 200 with `{"version":"3000.14.30821","platforms":{...}}`, about 2 KB, the
    // number that was installed. It is read as every manifest is (`Feed::Manifest`); the registry's listing of the same number is not a feed.
    update_feed: super::update_feed::Feed::Manifest("https://static.devin.ai/cli/current/manifest.json"),
    // Its own `--help` names `update` ("Check for updates and optionally install them", SEEN, 2026-11-21: the help text only, nothing was run): the notices' `Update` types it into a new tab, and Return is the person's.
    update_line: Some("devin update"),
    update_major: None,
    // Its mode `ask`, in the words of its own `session/new` ("Answer questions without code changes", `chat_options.rs`, `fixtures::devin`): its CLI commands page (read on 2026-11-21, the copy that
    // the program carries) says the `ask` profile answers questions with read-only tools (grep, glob, read, todo, ask_user_question), the same page that `power.mode_power` reads it by, so the mode
    // is the guard. Its `initialize` says no `fork` (`sessionCapabilities` are `list`, `delete`, `additionalDirectories` and `close`: `traces/devin`), so a side is a new session with a brief, as
    // the unified Cursor Agent's is. A side was run against a real 3000.14.30821 (2026-12-09, a private home): started in `ask` with a brief it knew the brief, was asked to write a file and run a command, said that Ask mode forbids both and left the folder empty; a Devin that does not take `ask` for its `mode` ends the side with the reason before anything is sent to it.
    side: Some(super::side::SideWay {
        setting: "mode",
        value: "ask",
        held: super::side::Held::Refuses,
        words: "Answer questions without code changes",
        source: "chat_options.rs, fixtures::devin (the mode `ask`)",
        at_work: super::side::AT_WORK_NOT_SEEN,
        flags: super::side::NO_FLAGS,
        answers_itself: false,
        seeded: true,
        caveat: None,
    }),
    // SEEN with a real 3000.14.30821 on 2026-12-11: a second process went back to the session of an earlier one by `session/load`, and the next answer held the word that only the first turn had been given
    // (`traces/devin/devin_resume.jsonl`, read by `wake_traces_tests`). Its `initialize` says `loadSession` and lists no `session/resume`, so the load is its only way back. Its replay of the old rows (the person's words and the
    // old answer, `OK`) comes BEFORE its answer to the load, and that answer has no `models` key.
    wake: super::wake::Wake::Load,
    // SEEN twice (2026-12-04, a real 3000.14.30821 through a private home, the saved exchange `devin_tools`): `session/new` with one `cursio` entry as a program was answered with a session and no error,
    // and the agent's own `mcp_list_servers` then said `No servers found` and `mcp_list_tools` `Server cursio not found in configuration`: the program was never started and the turn ended with
    // `no cursio MCP server is configured`. Its `initialize` names where its list is (`_meta.mcpConfigPath`, `<home>/.config/devin/mcp_config.json`, the file of `mcp_config_rel`). So a Thread's own
    // list does not reach it, and its tools come by that file (`mcp_install` below: `devin mcp add`). Its handshake also says `mcpCapabilities.http` and `sse`; whether it takes an ADDRESS in
    // `session/new` was NOT tried (a real run), so the card does not say `Http`.
    tools_door: super::ToolsDoor::File,
    // `ask_user_question` is one of the tools of its profiles.
    lacks_question_tool: false,
    // The installer script of its page (it ends by asking for a login) and the Homebrew cask of its entry in the registry; both are for a Unix shell, so a PC is shown
    // where to look (`windows.install_words`) and no line.
    install: &[
        super::first_hour::InstallWay { label: "curl", line: "curl -fsSL https://cli.devin.ai/install.sh | bash", note: "" },
        super::first_hour::InstallWay { label: "brew", line: "brew install --cask devin-cli", note: "" },
    ],
    // What a person types into a terminal to sign in (a browser opens). Over ssh, where none can, its page gives `devin auth login --force-manual-token-flow`: a card has one line,
    // so that one is said in the words of the row on the Agents page.
    sign_in: "devin auth login",
    // No build is known to be bad: one (3000.14.30821) was run, and it did what the cells here say.
    known_bad: &[],
    // The first screen is the standard one now that Devin has hooks to set up: the words are `STANDARD`'s (`Shows when it works, waits for you or asks`) and it does NOT tell Cursio how it is by
    // itself in a pane (that was the card's reading while it had no hooks, and a Thread's own telling is no help to a pane of its screen). `tells_when_it_asks` is `STANDARD`'s `true` on the
    // word of its page alone: `PermissionRequest` is the event that says it, and no run has made one (SEEN, 2026-11-21: the six events of a run did not include it), so it is the one thing here that
    // was not seen. The folder `~/.config/devin` is Devin's alone now (SEEN), but a folder is left behind by a program that is gone, so its program still has to be here
    // (`needs_its_program`). Two things say it is signed in and nothing says it is signed out: `devin acp` reads `WINDSURF_API_KEY` when it is set (its page), and the file
    // `~/.local/share/devin/credentials.toml` (SEEN, 2026-11-21: with the keys `windsurf_api_key` and the addresses of the servers in it, `devin auth status` printed `Logged in (via Devin)`;
    // the file is not opened here, as the others' are not). The exit code of that command was not kept, so the card does not ask it.
    //
    // The screens that the real program drew with no account of anybody's (SEEN, 2026-11-21, 3000.14.30821, the words of each in `devin_screens_tests`):
    // - the WALL, until it is signed in: the title `Devin CLI` over `v3000.14.30821`, then `How would you like to log in?` with `Log in with browser` (`Recommended for most users`),
    //   `Paste a token manually` (`For SSH or remote sessions without browser access`), `Log in with Windsurf for Enterprise` (`For enterprise customers only`) and `esc cancel`;
    // - what comes right after a login: `Logged in.` and a line that says to restart the shell or `source` its profile, then the TRUST question of the folder: `Do you trust the authors of
    //   this directory?` (`For security, devin should not be run in directories with untrusted content.`, the folder, `1 Yes, trust`, `2 No, exit`, `↑↓ select · ↵ confirm · esc cancel`);
    //   in a window of Cursio (2026-11-21) its own screen asked two first-run questions before it was READY: the theme (`Detected light theme but configured for dark. Switch?` with four
    //   answers) and the trust, which for a home folder begins `Devin CLI works best when run in a project directory, not your home directory.`;
    // - the READY screen: the braille mark and `Devin CLI` over `v3000.14.30821`, a line for a message (`Ask Devin to build features, fix bugs, or work on your code`, with the prompt
    //   sign `❭`), a rule that carries the last prompt, and a foot with the model's name (`SWE-1.6 Fast` was seen, with ` · accept edits` after it in a session that had that mode) and
    //   `Use Shift+Tab to cycle permission modes, and /plan and /ask to switch profiles`.
    first_screen: super::first_hour::FirstScreen {
        needs_its_program: true,
        // `devin auth status` is in its command reference ("Check authentication status"); it ends 0 either way, so its words are read (`sign_in_status::devin`). The file is where `devin auth login`
        // keeps the login (its enterprise page names `credentials.toml` under `~/.local/share/devin`), and is only looked for, never opened.
        signed_in: super::first_hour::SignedIn { files: &[".local/share/devin/credentials.toml"], vars: &["WINDSURF_API_KEY"], command: Some(&["auth", "status"]), reads: super::first_hour::Reads::Devin },
        ..super::first_hour::FirstScreen::STANDARD
    },
    // SEEN in `devin --help`, 2026-11-21: `--model MODEL` (the variable `DEVIN_MODEL` says the same; given with `-c` or `-r` it switches the model of the conversation that is resumed), and
    // `devin acp --model` for the server. The screen takes the model on its start line, so the card names the flag and the tab's pick is typed with it.
    terminal_model_flag: Some("--model"),
    // SEEN in `devin --help`, 2026-11-21: `-r` / `--resume [SESSION_ID]` goes back to a session in its own screen, `-c` / `--continue` to the last one, `-p` / `--print [PROMPT]` runs one turn
    // and prints it, and `--prompt-file`; the first message of a screen is the words after a `--` (`devin [OPTIONS] [PATH]... [-- <PROMPT>...]`, `initial_prompt_flag`). The card types the long flag.
    // Sessions that run in the cloud (`--cloud`) are not Cursio's. SEEN in a window of Cursio (2026-11-21): the id that a Thread's `session/new` gave is a name of two words (`ablaze-aluminum`),
    // and `devin --resume ablaze-aluminum`, which is what the door from the Thread to its screen typed, opened Devin's own screen with the SAME conversation, and the door back showed it in the
    // Thread again. No words fork a session in its screen: its `initialize` lists `close`, `delete` and `list` among its session capabilities (and, SEEN, `loadSession`) and no `fork`.
    session: super::session_facts::SessionFacts {
        resume_words: &["devin", "--resume"],
        format: None,
        fork: super::session_facts::ForkOnScreen::No,
        native_source: None,
        wire: "devin",
        in_a_thread: super::session_facts::InAThread::Never,
        fork_at_a_message: false,
    },
    // True: `devin mcp add -s user` was run and wrote the file and the entry that `mcp_config_rel` and `mcp_shape` name (SEEN, 2026-11-21), and `cursio mcp install` puts Cursio's tools on
    // that list by that command, as it does for Claude Code and Codex, so what is written is Devin's own business and the entry is read back from the file it names.
    mcp_install: true,
    extension: None,
    // Its settings run `cursio hook devin`. It has no event that is the start of a session for the five-line hint (`can_take_session_start_hint` is false: nothing says its `SessionStart`
    // takes what a hook prints), so it names none.
    hook_words: super::hook_words::HookWords { runs_hook_command: true, ..super::hook_words::HookWords::NONE },
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    // False, as in every card, and Devin is the one card that wants it on: its page says it runs its commands through the CLIENT's terminals and sends the shell source of a
    // command in `command` with no `args` (read 2026-11-18), which the engine of a Thread reads as a line for a shell and runs (`acp::engine::client_terminal`, `devin_terminals`).
    // It is turned on after one real turn has shown what a command of Devin really carries and that Stop ends it (the checks owed for the card).
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: Some(&DRAFT_FRAME),
    // SEEN, 2026-11-21: `devin --version` (and `-V`, and the subcommand `devin version`) printed `devin 3000.14.30821 (a09cd7f323ee)`. The flag is the one that is run.
    version_args: Some(&["--version"]),
    // MEASURED, 2026-11-21, through a local router: `initialize` 0.1 to 0.3 s and the first answer 7 s. That is faster than the 20 s that a start of any agent is allowed before a Thread tells that
    // it has said nothing, and the field is a bound for a start that is SLOW (omp and Hermes Agent say 45), so the card keeps the default; a test pins it for every card but those two.
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    terminal_picks: super::terminal_picks::TerminalPicks { model: true, effort: None, typed: &[] },
    forced_effort: None,
    // The list of Agent Client Protocol programs gives it a zip for each processor of Windows, with the program at `bin\devin.exe` and the word `acp` after it (read 2026-11-18); that
    // is all it says of the program, so no folder of it and no need is written. Its own docs name `%APPDATA%\devin` for the settings and the list of servers, which is the one place that
    // is written, and the folder that `HOME_REL` is on a PC (not run: no PC has run Devin). Both of its lines are for a Unix shell, so a PC is told where its installer is and shown no line. SEEN
    // 2026-11-21: that installer is the text at `https://cli.devin.ai/install.ps1`; the form that runs it (`irm URL | iex` is the usual one) is on no page that was read, so none is written.
    windows: super::windows::OnWindows {
        places: &[r"AppData\Roaming\devin"],
        install_words: Some("Its installer for Windows is the script at https://cli.devin.ai/install.ps1."),
        ..super::windows::OnWindows::NATIVE
    },
    // Its `sessions.db` has a row for each session with the model and the mode (SEEN on 3000.14.30821, 2026-12-04; `session_picks_newer`). No flag of its help that takes the mode was read for the screen's start.
    session_picks: super::session_picks::SessionPicks { record: Some(super::session_picks::Record::DevinStore), mode: None },
    running: None,
    mode_look: MODE_LOOK,
    join: super::join::Door::Nothing { why: "no command of Devin CLI that was read opens a second screen onto a session that runs" },
    air: &[],
    model_list: super::model_list::ModelList::None { why: "`devin models list` exists and its output was never seen, so nothing reads it" },
    // The commands of Devin's own screen, from the slash commands of its page of commands and flags (a copy saved on 2026-11-18, in the page's order), but the ones that the window answers first
    // (`/btw`, `/clear`, `/fast`, `/fork`, `/mode`, `/model`, `/new`, `/plan`, `/revert`) and the names of the common list (`chat_offer::TERMINAL_ONLY`: `/hooks`, `/mcp`, `/config`, `/resume`, ...).
    // `/ask` is on it: the window's own `/ask` switches an ask mode that a Thread has to switch (`chat_offer::has_ask_mode`), and Devin's card names none, so the name is its screen's, which asks
    // one question there; where a Thread's footer lists an ask mode the window's own answers first, as it does for Cursor Agent. A name that the agent says it has stays the agent's all the same
    // (`Talk::has`), and `chat_offer::four_pages_tests` walks the page word by word.
    screen_only: &[
        "normal", "code", "accept-edits", "smart", "ask", "bypass", "yolo", "dangerous", "autonomous", "fusion", "continue", "steps", "ls", "list-sessions", "rename",
        "title", "rename-session", "recap", "rm-session", "export", "exit", "quit", "workspace", "workspaces", "add-dir", "undo-add-dir", "remove-dir", "help",
        "shortcuts", "bug", "upgrade", "login-status", "org", "copy", "feedback", "mouse", "context", "usage", "session-stats", "stats", "compact", "confetti", "cloud",
        "handoff", "repo", "platform", "open", "ssh", "pickup", "archive",
    ],
    // Devin's page gives a one-time code that a person pasted into a Thread and the agent never saw (the owner's words, 2026-11-21): `Sign in` runs `devin auth login` at the terminal
    // of the pane, whose screen has a way to paste a token. The one way that its handshake lists is the browser's.
    sign_in_route: super::SignInRoute::AtTerminal(&["devin-browser"]),
    initialize_within_secs: None,
    own_screen: OWN_SCREEN,
    // Devin's page of commands lists `/exit` and `/quit`, two names of the command that ends the program (`chat_offer::four_pages_tests` walks the page word by word); the card types the first.
    exit_line: Some("/exit"),
    delivery: super::delivery::Delivery::first_turn_and_nothing(
        "nothing says its SessionStart takes what a hook prints, and it has no folder of skills that Cursio links into",
    ),
    // Real screens and wires of Devin 3000.14.30821 (2026-12-04) and real runs of the Thread's cells on it (2026-12-09). Its 3000.16.16 answered a signed-out start the same way and nothing more was run on it.
    tested_versions: Some(super::tested_versions::TestedVersions::between("3000.14.30821", "3000.14.30821")),
    profile_forms: None,
    restart_words: super::restart_words::DEVIN,
};
