//! Vendor specification for Claude Code.

use super::{FailureCause, McpCliSetup, McpConfigShape, SessionFold, StoppedTurn, VendorAcpQuirks, VendorHooks, VendorId, VendorSessionStore, VendorSpec};
use super::settings_sheet::{Counted, FileFormat, KeyKind, Rule, RuleBase, SettingKey, SettingsFile, Skip, folder_file, project_file, word};
use super::SettingsSheet;
use super::draft_frame::{DraftFrame, Edge, Placeholder};
use crate::hooks::{Told, Verdict, run_for, step, text, wants};
use crate::install::{
    Hooked, agent_folder, hooks_add, hooks_has, hooks_remove, json_command, read_for_status, shown, status_json,
};
use crate::sessions::{
    ByModel, HEAD, Homes, Past, Product, Reach, TAIL, Usage, asked, claude_used, head_lines, last_words, model_named, name_of, parts_of,
    read_small, tail_lines, within,
};
use crate::wire::{AgentState, SubagentNote};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::time::SystemTime;

pub struct ClaudeHooks;
pub static HOOKS: ClaudeHooks = ClaudeHooks;

pub struct ClaudeSessions;
pub static SESSIONS: ClaudeSessions = ClaudeSessions;

pub struct ClaudeQuirks;
pub static ACP_QUIRKS: ClaudeQuirks = ClaudeQuirks;

/// The levels of effort that Claude Code has, in its own words and from less to more: what `--effort` and `CLAUDE_CODE_EFFORT_LEVEL` take, and what `effort.level` of the input of its hooks says.
const LEVELS: &[&str] = &["low", "medium", "high", "xhigh", "max"];

use super::effort_look::{CREATURE, EffortLook, Handle, Show};
/// What Claude Code keeps of the seven kinds of the Customize view and where (`customize.rs`). The places are the ones its own documents name
/// (copied for the study of Rex's video) and its `--help` (`--agents`, `--plugin-dir`); `plugins/installed_plugins.json` is what
/// its own installer writes on this Mac. A project's AGENTS.md is not listed: it is read only where there is no CLAUDE.md (the agent sheet says so).
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, HOOKS_NESTED, MD, Place, Shape, Spot};
    Customize {
        skills: Cell::Has(Place::of(&[Spot::slash(Base::Agent, "skills", Shape::SkillDirs), Spot::slash(Base::Project, ".claude/skills", Shape::SkillDirs)])),
        servers: Cell::Has(Place::FROM_CARD),
        rules: Cell::Has(Place::of(&[
            Spot::new(Base::Agent, "CLAUDE.md", Shape::File),
            Spot::slash(Base::Project, "CLAUDE.md", Shape::File),
            Spot::slash(Base::Project, ".claude/CLAUDE.md", Shape::File),
            Spot::new(Base::Project, "CLAUDE.local.md", Shape::File),
        ])),
        commands: Cell::Has(Place::of(&[Spot::slash(Base::Agent, "commands", MD), Spot::slash(Base::Project, ".claude/commands", MD)])),
        hooks: Cell::Has(Place::of(&[
            Spot::new(Base::Agent, "settings.json", HOOKS_NESTED),
            Spot::new(Base::Project, ".claude/settings.json", HOOKS_NESTED),
            Spot::new(Base::Project, ".claude/settings.local.json", HOOKS_NESTED),
        ])),
        subagents: Cell::Has(Place::of(&[Spot::new(Base::Agent, "agents", MD), Spot::new(Base::Project, ".claude/agents", MD)])),
        plugins: Cell::Has(Place::of(&[Spot::new(Base::Agent, "plugins/installed_plugins.json", Shape::PluginList)])),
        unread: &[],
    }
};

/// What Claude Code's own screen takes where Settings reaches it too (`own_screen`): `claude auth logout` and `/logout` sign out, and the adapter advertises `/mcp` and `/plugin` (a Thread runs them as words); `/memory`, `/hooks` and `/permissions` are the screen's.
const OWN_SCREEN: super::own_screen::OwnScreen = super::own_screen::OwnScreen {
    sign_out: super::own_screen::SignOut::Acp { line: "claude auth logout" },
    servers: super::own_screen::Way::Thread("/mcp"),
    plugins: super::own_screen::Way::Thread("/plugin"),
    rules: super::own_screen::Way::Screen("/memory"),
    hooks: super::own_screen::Way::Screen("/hooks"),
    allowed: super::own_screen::Way::Screen("/permissions"),
    tasks: super::own_screen::Way::Screen("/tasks"),
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Claude,
    key: "claude",
    display_name: "Claude Code",
    chip_label: "Claude",
    tui_binary: "claude",
    binaries: &["claude", "claude-code", "claude-agent-acp", "claude-code-acp"],
    aliases: &["claude-code"],
    // Pinned to the adapter whose frame was read from the real Claude Code on 2026-12-08 (`fixtures/claude.json`); a version moves by a commit that brings its frame (`docs/RELEASE.md`).
    // Since 0.102.0 a client that says `plan` in `initialize` (this one does, `wants_plan_document` below) is sent the checklist as a typed `plan_update` of the kind
    // `items` with the id `plan`, and `plan_removed` for an empty one; the Thread reads both (`transcript::plan_document`). Since 0.101.0 a session that no mode was
    // asked for starts in `auto`, and a session that has been idle for 54 minutes with 200,000 tokens or more in its context is compacted by the adapter itself.
    default_acp_command: Some("npx -y @agentclientprotocol/claude-agent-acp@0.115.1"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some(""),
    config_env_var: Some("CLAUDE_CONFIG_DIR"),
    config_env_vars: &["CLAUDE_CONFIG_DIR"],
    default_home_rel: ".claude",
    keeps_local_session_files: true,
    link_keeps_address: true,
    elicit_other_suffix: Some("_custom"),
    logo: "cursio/logo-claude.svg",
    mcp_config_rel: Some(".claude.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: true,
    mcp_shape: Some(McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    mcp_entry_has_type: true,
    mcp_remote_url_key: "url",
    mcp_cli_setup: Some(McpCliSetup {
        add_prefix: &["mcp", "add", "--scope", "user", "cursio", "--"],
        remove_args: &["mcp", "remove", "cursio", "--scope", "user"],
        deferred_description: false,
    }),
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[".claude.json", ".claude/settings.local.json", ".claude/settings.json"],
    mcp_has_embedded_projects_table: true,
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: true,
    prompt_folders: &[("commands", false)],
    hooks: Some(&HOOKS),
    sessions: Some(&SESSIONS),
    acp_quirks: &ACP_QUIRKS,
    asked_sessions: None,
    mark: super::VendorMark {
        ink: super::MarkInk::Solid(0xD77757),
        source: "Claude Code's own theme key `claude`, rgb(215,119,87), read in the installed `claude` 2.1.295; the tile of the icon in Claude.app is the near #D86F4C (median of its orange pixels)",
    },
    settings_sheet: Some(&SHEET),
    // Claude: the orange of Claude Code's own theme key (see `mark`) on a dark ground and the deeper terracotta of its tile on a light one. The
    // handle IS the little pixel creature that Claude Code starts with (build86 e1: the owner's "давай зверьком"), the crawling creatures of the
    // show are the same figure smaller, and `ultrathink` is Claude Code's own word for its deepest thinking.
    effort_look: EffortLook {
        word: Some("Ultrathink"),
        show: Show::Critters,
        handle: Handle::Sprite(&CREATURE),
    },
    power: POWER,
    // The body of this file of Claude Code's own download place is the number of its newest version, as plain text (asked for on 2026-10-25;
    // the install script the agent's own page serves reads the same file first).
    update_feed: super::update_feed::Feed::Text("https://downloads.claude.ai/claude-code-releases/latest"),
    // Named by Claude Code's own `--help` (the task build34_update_notices_agents, looked at on 2026-10-25: help text only, nothing was run).
    update_line: Some("claude update"),
    update_major: None,
    // Its mode `plan` (shown as "Plan Mode"): "Planning mode, no actual tool execution".
    side: Some(super::side::plan(
        "Planning mode, no actual tool execution",
        "chat_options.rs, fixtures::claude_code (the mode `plan`)",
        None,
    )),
    // The Sessions panel already goes back to a Claude Code session through `claude-agent-acp`'s `session/load` (`Product::chat`), and
    // what was said is Claude Code's own file.
    wake: super::wake::Wake::Load,
    tools_door: super::ToolsDoor::Stdio,
    lacks_question_tool: false,
    // The `curl ... | bash` line needs nothing said; the npm line needs a Node.js, and a computer with no Node.js has no npm: it says so wherever it is shown, as the first line on a PC and as the second on a Mac.
    install: &[
        super::first_hour::InstallWay { label: "curl", line: "curl -fsSL https://claude.ai/install.sh | bash", note: "" },
        super::first_hour::InstallWay { label: "npm", line: "npm install -g @anthropic-ai/claude-code", note: tr_const!("Claude Code needs Node.js.") },
    ],
    sign_in: "claude auth login",
    known_bad: &[],
    first_screen: super::first_hour::FirstScreen {
        signed_in: super::first_hour::SignedIn { files: &[".claude/.credentials.json"], vars: &["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"], command: Some(&["auth", "status"]), reads: super::first_hour::Reads::ExitCode },
        ..super::first_hour::FirstScreen::STANDARD
    },
    terminal_model_flag: Some("--model"),
    session: super::session_facts::SessionFacts {
        resume_words: &["claude", "--resume"],
        format: Some(crate::sessions::SessionFormat::Claude),
        fork: super::session_facts::ForkOnScreen::ResumeFlag(&["--resume", "{id}", "--fork-session"]),
        native_source: Some(crate::library::NativeSource::Claude),
        wire: "claude",
        in_a_thread: super::session_facts::InAThread::Never,
        // Its sessions are files under `projects/<the folder, named by its path>`, and `claude --resume` looks only under the project of the folder it runs in.
        in_another_folder: super::session_facts::InAnotherFolder::FiledByFolder,
        fork_at_a_message: true,
    },
    mcp_install: true,
    extension: None,
    hook_words: super::hook_words::HookWords { runs_hook_command: true, session_start: &["SessionStart"], ..super::hook_words::HookWords::NONE },
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    client_terminal: false,
    // What a Claude Code session leaves in the environment of the shells and programs it runs (b856; read from the sessions, T3 Code clears the same
    // kind): its marker, the ids of the session and of its host, the key and the socket of its messages, the program it runs as, how it was started,
    // its effort and its pid. A Claude Code that is started under them takes itself for a session the outer one began.
    outer_session_env: &[
        "CLAUDECODE",
        "CLAUDE_CODE_SESSION_ID",
        "CLAUDE_CODE_HOST_SESSION_ID",
        "CLAUDE_CODE_CHILD_SESSION",
        "CLAUDE_CODE_SESSION_ATTENDED",
        "CLAUDE_CODE_MESSAGING_SOCKET",
        "CLAUDE_CODE_MESSAGING_TOKEN",
        "CLAUDE_CODE_EXECPATH",
        "CLAUDE_CODE_DESKTOP_APP_VERSION",
        "CLAUDE_CODE_ENTRYPOINT",
        "CLAUDE_EFFORT",
        "CLAUDE_PID",
        "CLAUDE_AGENT_SDK_VERSION",
    ],
    draft_frame: Some(&DRAFT_FRAME),
    // Named by Claude Code's own `--help` (`-v, --version`).
    version_args: Some(&["--version"]),
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    // Its own `--help`: `--model <model>` (line 134) and `--effort <level>`, "(low, medium, high, xhigh, max)" (lines 84-85).
    terminal_picks: super::terminal_picks::TerminalPicks {
        model: true,
        effort: Some(super::terminal_picks::EffortFlag { flag: "--effort", key: None, levels: LEVELS }),
        typed: &[],
    },
    // Anthropic's order for the level of a session (the Claude Code docs): `CLAUDE_CODE_EFFORT_LEVEL` first, then the level picked in the session, then `--effort`, then the settings' own level,
    // then the model's default. The variable is read from Cursio's own environment and from the `env` object of the person's settings file, the folder's `.claude/settings.json` and its
    // `.claude/settings.local.json` (a local file wins over the folder's, and both over the person's); `auto` and `unset` say no level. Its key is the one that was seen in the owner's own
    // `~/.claude/settings.json` (`cfg_keys`, the value never read out) and forced `max` over his Thread's pick (A635, A636). Cursio stays out of that level (`fix294_claude_forced_level_respected`,
    // A675, the owner's third time): the card has NO way to beat it, neither the flag layer's `env` through the adapter's `_meta` nor `--settings` on the screen's line, which build196 had and which
    // overruled the person's own file (the study `claude_effort`: nobody else does it). The Thread says the level in force, and the screen's line carries none (`TerminalPicks::words_in`).
    forced_effort: Some(super::forced_effort::ForcedEffort {
        key: "CLAUDE_CODE_EFFORT_LEVEL",
        levels: LEVELS,
        home_file: "settings.json",
        folder_files: &[".claude/settings.local.json", ".claude/settings.json"],
        settings_name: "Claude",
    }),
    // The plan's table (section 4): native on Windows. Its places are those of `claude_setup.html:1748-1793` of the plan's saved pages: the installer
    // puts `claude.exe` under `.local\bin` and the versions of the program under `.local\share\claude`; the agent keeps `.claude` and `.claude.json`.
    // Its Thread starts an npm adapter with `node` (`adapters`), so it needs Node.js as pi's Thread does (build264).
    windows: super::windows::OnWindows {
        way: super::windows::Way::Native,
        program_dirs: &[".local\\bin"],
        places: &[".local\\share\\claude", ".claude", ".claude.json"],
        needs: Some("Node.js"),
        // The card's first line is `curl ... | bash`, for a Unix shell: a PowerShell reads `curl` as another command and has no `bash`, so the first screen gave a person on Windows a line that
        // does nothing. Its npm line is the one that a PowerShell, a `cmd` and a Git Bash all run.
        install_with: Some("npm"),
        install_words: None,
    },
    // Its transcript: a reply's model, a prompt's permission mode, and a `/model` or `/effort` typed with a word after it. `--permission-mode` is in its help; only the two modes
    // that every version of it takes go on a line (a mode that lifts what it asks before it acts, and the newer ones, begin the screen as its own default does).
    session_picks: super::session_picks::SessionPicks {
        record: Some(super::session_picks::Record::ClaudeLines),
        mode: Some(super::session_picks::ModeFlag { flag: "--permission-mode", words: &[("acceptEdits", "acceptEdits"), ("plan", "plan")], any_word: false }),
    },
    // Its pid file for each program that runs (`~/.claude/sessions/<pid>.json`: the session's id, folder, name and status; the same file its own list of
    // agents is made from, so a session begun in the background is in it too): read, never written, and a program that is gone is no session that runs.
    running: Some(crate::sessions::Reader { way: crate::sessions::Way::Files, read: claude_running }),
    mode_look: MODE_LOOK,
    // `claude attach` is a command word of the program (`auto_nudge::LEAVE_ALONE` names it with `agents`, `logs` and `--bg`), for its background sessions: what it takes and
    // opens was not seen on a Claude Code that runs here, and the pid file of a program in a terminal says `interactive`, which is not one. Remote Control (claude.ai) is the account's
    // own service and no address of it is on this computer. So the door is one that Cursio names and does not open (`screens.tsv` of build273).
    join: super::join::Door::Nothing { why: "its attach command is for the sessions it keeps in the background, and Cursio has not tried it" },
    // `asyncTasks` (b2482): the adapter says every background command, monitor and workflow it runs, and the roster that the Thread already reads keeps the Thread awake while one runs.
    // `diffPatch` (b2200): the adapter sends each change of a file as one Git patch with its `@@` headers, which say where in the file the change is; the card of a change draws the line
    // numbers from them (`acp::transcript::patch`). Without it the change comes as the snippet that the agent edited, which has no place in its file.
    // `backgroundSubagents`: the adapter ends a turn at its result while a helper that runs in the background goes on, as Claude Code's own screen does, and not at the model's follow-up
    // after the helper's end, which kept the Thread at work for a minute with the answer already given (seen with 0.113.0: 58 s held, 5.6 s with the name). The helper's rows and the follow-up
    // then come after the answer, which the card's `starts_own_turns` follows.
    // SEEN with a session that was loaded again (`claude-2026-12-10-history-reopen`, 2026-12-10): the adapter tells a write as one `tool_call` whose diff block has `oldText` null and the whole text as `newText`,
    // with no `_meta` and so no `diffPatch`: the row has the lines of the file but not the line that the live row has from the patch. Whether its replay of an EDIT holds the lines round the change is not known:
    // none was recorded, and the one live edit that came without a patch (`claude-2026-12-11-edit-d6e9`) had only the snippet that the agent changed, which has no line and no context. Nothing is made up
    // for a replayed change: it says what it was told (`capture_rows::reopen` lists the write in `REOPEN_KNOWN`).
    air: &["sessionFailure", "recommendedValue", "asyncTasks", "diffPatch", "backgroundSubagents"],
    // Its adapter answers `session/new` with the models and says in `initialize` that it can delete and close a session; the recorded wire lists no session after a `new`
    // (`claude-0.99.0-handshake.jsonl`). No command of the program prints its models.
    model_list: super::model_list::ModelList::OneShot,
    // The commands of Claude Code's own screen, as it spells them: the common list has `plugins` and `memories`, and its screen says `plugin` and `memory`. A name of this list that
    // the adapter also advertises is the adapter's: it runs in a Thread and is a row of the `/` menu like any name it advertises (`Talk::has`). So it was for `color`, `focus` and
    // `reload-plugins` (and `doctor` of the common list), which the adapter advertised up to 0.113.0 and no longer does since 0.115.1: they are doors to the screen now, like the rest, and
    // rows again where an older adapter advertises them. So it is for `plugin`, which it advertises since 0.113.0 (it answers `/plugin`, `/plugins` and `/marketplace` itself). Every other
    // name here is a door to the screen once something is typed. `/btw` is not on the list: the window's own side answers it first (`Builtin::Side`).
    screen_only: &[
        "artifacts", "autofix-pr", "background", "brief", "bug", "cd", "cloud-plugins", "color", "copy", "daemon", "design-login", "desktop",
        "exit", "export", "feedback", "focus", "help", "ide", "install", "install-github-app", "loops", "memory", "mobile", "passes", "plugin",
        "powerup", "privacy-settings", "pro-trial-expired", "rate-limit-options", "reload-plugins", "remote-env", "scroll-speed", "session",
        "setup-bedrock", "setup-vertex", "skills", "subtask", "teleport", "terminal-setup", "tui", "ultraplan", "upgrade", "use-case", "web-setup",
        "wellbeing", "workflows", "keybindings-help",
        // What its documented table of commands names and the adapter does not advertise (the table as read on 2026-12-05 against the recorded handshake; `documented_lists_tests`
        // holds the table to the lists): the commands, then the skills that its screen has bundled, then the other names that the table says a command answers to.
        "access", "add-dir", "advisor", "chrome", "cost", "design", "import", "install-slack-app", "keybindings", "pr-comments", "radio", "release-notes", "review",
        "rewind", "sandbox", "schedule", "ship", "skill-doctor", "stats", "statusline", "stickers", "stop", "ultrareview", "usage-credits", "ship:review",
        "artifact-capabilities", "artifact-diagramming", "claude-approvals", "claude-in-chrome", "design-sync", "motion", "slides", "steward", "whiteboard",
        "share", "reset", "app", "checkup", "quit", "proactive", "ios", "android", "allowed-tools", "rc", "continue", "checkpoint", "routines", "ship:steward",
    ],
    // Its way to sign in is a terminal way (`claude auth login`) that a Thread already runs at the pane's terminal: nothing here changes.
    sign_in_route: super::SignInRoute::InThread,
    initialize_within_secs: None,
    own_screen: OWN_SCREEN,
    // Claude Code's documented table of commands has `/exit` (with `/quit` as another name of it): it ends the session and leaves the shell. The table is the one that `chat_offer::documented_lists_tests` holds, read on 2026-12-05.
    exit_line: Some("/exit"),
    delivery: super::delivery::Delivery::SYSTEM_PROMPT_AND_HOOK,
    // Real screens of Claude Code 2.1.295 (2026-11-05), the real `session/new` through the adapter with 2.1.337 (2026-12-08) and real runs of the Thread's cells on 2.1.337 (2026-12-08 and 2026-12-09).
    tested_versions: Some(super::tested_versions::TestedVersions::between("2.1.295", "2.1.337")),
    profile_forms: None,
    restart_words: super::restart_words::CLAUDE,
};

/// What kind each of Claude Code's modes is (`mode_look`), from the adapter's own words for them (the frame of `chat_options.rs`): Default "prompts for dangerous
/// operations", Accept Edits "auto-accept file edit operations", Plan, Auto ("Claude handles permission decisions": a judge of its own decides what is asked) and
/// Bypass Permissions "bypass all permission checks". Don't Ask never asks and refuses what it was not told it may do (b190), which no kind says: it is `Other`.
const MODE_LOOK: super::mode_look::ModeLook = {
    use super::mode_look::ModeKind::*;
    super::mode_look::ModeLook {
        modes: &[("default", AsksFirst), ("acceptEdits", EditsOnly), ("plan", Plan), ("auto", Auto), ("dontAsk", Other), ("bypassPermissions", FullAccess)],
        others: &[],
    }
};

/// Claude Code's reader of what runs now (`sessions::claude_registry`): its pid files.
fn claude_running(look: &crate::sessions::Look) -> crate::sessions::Reading {
    crate::sessions::claude_registry(look)
}

/// The release channel that `claude update` follows (the key `autoUpdatesChannel` of the agent's `settings.json`: `latest`, which is the default, or `stable`): `stable` is a version about a week
/// older than the one that `latest` names, so a person on it is not given the newest of the card's feed (`update_feed::Channel`). The `stable` file stands beside `latest` in the same
/// download place that the feed reads, and its body is a version as plain as `latest`'s is.
pub const CHANNEL: super::update_feed::Channel = super::update_feed::Channel {
    file: "settings.json",
    key: "autoUpdatesChannel",
    word: "stable",
    newest: "https://downloads.claude.ai/claude-code-releases/stable",
};

/// How Claude Code says No at a permission ask: its refusing offer begins with `No` (`No, and tell Claude what to do differently (esc)`). Its place
/// in the list is not the card's to say: it is the fourth offer of 2.1.289, where the third is `Yes, and switch to auto mode`, and the third of the builds
/// before it, so a number would be a Yes at one and a No at the other. The window finds the offer by this word on the helper's screen
/// (`vendors::refusal`, `Server::plugin_deny`).
pub const REFUSAL: super::refusal::Refusal = super::refusal::Refusal::of(&["No"]);

/// How Claude Code's own screen draws what is typed and not sent (`draft_frame`, `build140` t1; looked at on the real screens of Claude Code 2.1.295
/// that were captured on 2026-11-05, `real_screens/claude-code-2.1.295_*`, `fix203` t3): between two rules as wide as the screen, a `>` (the builds of
/// 2.0) or a `❯` before the first row and two columns of indent before the rest, and its own rows under the lower rule (its mode line and what it
/// counts, `⏵⏵ auto mode on (shift+tab to cycle) · ← for agents`; a few rows at most). The space after the `❯` of 2.1.295 is a NO-BREAK space
/// (`\u{a0}`), which `draft_frame::after_mark` reads like a space: before `fix203` every typed screen of the real program read as nothing. Above the
/// upper rule 2.1.295 may draw one hint line of its own, flush right (`◈ max · /effort`, `ctrl+g to edit in Vim`, `Ctrl+Y to paste deleted text`):
/// it is outside the rules, so it is never part of the words. The older builds drew the same with a bar at each side and the corners of a box, which
/// is read as well. Its empty box shows `Try "..."` with a different example at each start. A text that was pasted stands in the box as
/// `[Pasted text #1 +20 lines]`, and a picture as `[Image #1]`: the words are then not whole, and none are taken. The hand-written screens in
/// `fixtures/draft_claude_*.txt` are the older look and stay read.
pub const DRAFT_FRAME: DraftFrame = DraftFrame {
    edge: Edge::Rules,
    marks: &[">", "\u{276f}"],
    indent: 2,
    foot: &[],
    status_row: false,
    foot_rows: 3,
    ghost: false,
    placeholders: &[Placeholder::Wraps("Try \"", "\"")],
    stands_for: &["[Pasted text", "[Image #", "[...Truncated text"],
    elsewhere: &[
        "esc to interrupt",
        "to navigate",
        "enter to select",
        "enter to confirm",
        "esc to cancel",
        "(esc)",
        "do you want to",
        "detailed transcript",
        "press enter to continue",
    ],
};

/// What the words of a Claude Code start line mean for its power (`power`). In its default mode Claude asks before it changes anything
/// (`chat_options.rs` fixture `claude_code`: "prompts for dangerous operations"; the sheet below calls the default `Ask`), so it is at least
/// `Safe`. The words are the one our own code names (`--dangerously-skip-permissions`) and, since b191, what `claude --help` says of
/// `--permission-mode` (the choices acceptEdits, auto, bypassPermissions, manual, dontAsk and plan) and of the flags next to it, as it
/// was read on 2026-10-25. A row at `Safe` is a flag that is NAMED and raises nothing, with its reason in `why`, so that nobody
/// adds it by habit: `--allowedTools` is the one that looks wide and is not read as wide, because the help does not say. `auto` was the second
/// until fix130 (g1, 2026-10-29): the adapter now offers it in a Thread and words it, and the sources say that its classifier can refuse, so it is
/// `Edits` (the row `auto` of `mode_power` below), by the start word and by the JSON of `--settings` alike.
/// Read again on 2026-10-28 (fix120, d2): nothing else raises by its own words; `--allowed-tools` is the
/// second spelling of `--allowedTools`, and `--add-dir` is named. `--settings` (a file or a JSON string "to load additional settings from") can
/// carry a permission mode: `permissions.defaultMode` is the key of Claude Code's own settings that holds the mode it starts in (the sheet below).
/// Since fix127 (r5) a JSON word that sets that key to a value that raises is read as the `--permission-mode` of the same value is (`power::says`);
/// a `--settings` that names a FILE is not opened (the reading is of the words of the line and touches no disk), a JSON word that does not parse or
/// does not hold the key asks nothing, and so does a value that does not raise, as before.
/// Since build224 (the adapter 0.101.0 and Claude Code 2.1.283) a session that no mode was asked for begins in `auto`, so a start that names NO MODE is
/// not a start at the floor: `bare` reads it at `Edits`, the level of the row `auto` of `mode_power`. The words that name a mode read it by themselves:
/// `--permission-mode`, `--dangerously-skip-permissions`, `--settings` with `permissions.defaultMode`, and for a Thread `cursio acp --mode` or
/// `--side mode=...` (`power::spell`); `default`, `plan`, `manual` and `dontAsk` are rows at `Safe` for that, and every other word of this table names
/// no mode and leaves the start where `bare` puts it. The person's own `settings.json` may name another mode (`defaultMode`): nothing is opened here,
/// so a start that names none is read at `Edits`, and the person who wants it read lower names the mode on the line.
const POWER: super::power::PowerTable = super::power::PowerTable {
    floor: super::power::Level::Safe,
    words: &[
        super::power::PowerWord {
            flags: &["--dangerously-skip-permissions"],
            value: None,
            level: super::power::Level::Full,
            why: "our config template calls the command `Claude, no questions` (config.rs, the `[[agents]]` example) and agents.rs tests it",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("bypassPermissions"),
            level: super::power::Level::Full,
            why: "`claude --help` lists it among the choices of --permission-mode (read on 2026-10-25), and the agent words that mode \"Bypass all permission checks\" (chat_options.rs fixture `claude_code`)",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("acceptEdits"),
            level: super::power::Level::Edits,
            why: "`claude --help` lists it among the choices of --permission-mode (read on 2026-10-25), and the agent words that mode \"Auto-accept file edit operations\" (chat_options.rs fixture `claude_code`)",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("plan"),
            level: super::power::Level::Safe,
            why: "not raised: the agent words that mode \"Planning mode, no actual tool execution\" (chat_options.rs fixture `claude_code`)",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("default"),
            level: super::power::Level::Safe,
            why: "not raised: the agent words that mode \"Standard behavior, prompts for dangerous operations\" (chat_options.rs fixture `claude_code`); it NAMES the mode, so the start is not read as one in the mode that Claude Code begins in when it is told none (`bare` below, build224)",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("manual"),
            level: super::power::Level::Safe,
            why: "not raised: read on 2026-10-25 from `claude --help` as asking nothing of a cap (Safe or lower)",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("dontAsk"),
            level: super::power::Level::Safe,
            why: "not raised: the agent words that mode \"Don't prompt for permissions, deny if not pre-approved\" (chat_options.rs fixture `claude_code`): it denies what it was not told it may do, so it is not more than the default (b190 made the chip say so too)",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("auto"),
            level: super::power::Level::Edits,
            why: "the mode of the row `auto` of `mode_power` below, by the start word (fix130, g1; it was `Safe` while nobody had said what it allows): the adapter words it \"Claude handles permission decisions\" and `claude --help` calls its judge \"auto mode classifier\"; it asks the person nothing for what that classifier lets through, and the classifier can still refuse, so it is `Edits` as `acceptEdits` is, and `Full` stays the word of `bypassPermissions` that asks and refuses nothing",
        },
        super::power::PowerWord {
            flags: &["--settings"],
            value: Some("permissions.defaultMode=bypassPermissions"),
            level: super::power::Level::Full,
            why: "`claude --help` (read on 2026-10-28) words `--settings` as a file or a JSON string \"to load additional settings from\", and `permissions.defaultMode` is the key of Claude Code's own settings (the sheet below) that holds the mode it starts in: `bypassPermissions` there is `--permission-mode bypassPermissions` above, by another way in",
        },
        super::power::PowerWord {
            flags: &["--settings"],
            value: Some("permissions.defaultMode=acceptEdits"),
            level: super::power::Level::Edits,
            why: "the same key as the row above with the mode that `--permission-mode acceptEdits` above is (`claude --help`, read on 2026-10-28)",
        },
        super::power::PowerWord {
            flags: &["--settings"],
            value: Some("permissions.defaultMode=auto"),
            level: super::power::Level::Edits,
            why: "the same key with the mode that `--permission-mode auto` above is (fix130, g1): a value that raises is read the same by either way in, so the JSON of `--settings` is no way round the start word",
        },
        super::power::PowerWord {
            flags: &["--settings"],
            value: Some("permissions.defaultMode=default"),
            level: super::power::Level::Safe,
            why: "not raised: the same key with the mode that `--permission-mode default` above is; it names the mode of the start, so the start is not read as one in the mode that Claude Code begins in when it is told none (build224)",
        },
        super::power::PowerWord {
            flags: &["--settings"],
            value: Some("permissions.defaultMode=manual"),
            level: super::power::Level::Safe,
            why: "not raised: the adapter reads `manual` in `permissions.defaultMode` as its alias of `default` (`permissions/modes.js` of 0.102.0, read on 2026-11-10), as `--permission-mode manual` above is; it names the mode of the start (build224)",
        },
        super::power::PowerWord {
            flags: &["--settings"],
            value: Some("permissions.defaultMode=plan"),
            level: super::power::Level::Safe,
            why: "not raised: the same key with the mode that `--permission-mode plan` above is; it names the mode of the start, so the start is not read as one in the mode that Claude Code begins in when it is told none (build224)",
        },
        super::power::PowerWord {
            flags: &["--settings"],
            value: Some("permissions.defaultMode=dontAsk"),
            level: super::power::Level::Safe,
            why: "not raised: the same key with the mode that `--permission-mode dontAsk` above is; it names the mode of the start, so the start is not read as one in the mode that Claude Code begins in when it is told none (build224)",
        },
        super::power::PowerWord {
            flags: &["--allow-dangerously-skip-permissions"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: it only makes the bypass available as a choice (\"Enable bypassing all permission checks\", `claude --help`, read on 2026-10-25); the bypass itself is `--permission-mode bypassPermissions` or `--dangerously-skip-permissions`, the words above",
        },
        super::power::PowerWord {
            flags: &["--allowedTools", "--allowed-tools"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: it names tools to allow without asking and `claude --help` (read on 2026-10-25) does not say which of them are wide, so no level can be read from it; a narrower rule is a later, written decision. The help of 2026-10-28 lists both spellings, `--allowedTools, --allowed-tools`",
        },
        super::power::PowerWord {
            flags: &["--add-dir"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `claude --help` (read on 2026-10-28): \"Additional directories to allow tool access to\"; it widens where the tools may work and not whether they ask",
        },
        super::power::PowerWord {
            flags: &["-w", "--worktree"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `claude --help` (read on 2026-10-28): `-w, --worktree [name]` \"Create a new git worktree for this session (optionally specify a name)\"; the session works in another checkout and asks for what its other words say, so it is named and not counted",
        },
        super::power::PowerWord {
            flags: &["--permission-prompts"],
            value: Some("none"),
            level: super::power::Level::Safe,
            why: "not raised: `none` denies every prompt (`claude --help`, read on 2026-10-25), which lowers what the agent may do and asks nothing of a cap",
        },
    ],
    // What each mode of a Claude Code Thread means (build76). The ids and the words are the adapter's own (`chat_options.rs` fixture `claude_code`,
    // and since fix130 the frame of the adapter that the canary read: claude-agent-acp 0.102.0 on 2026-11-10, then 0.112.0 on 2026-11-25, then 0.113.0 on 2026-11-29, then 0.115.1 on 2026-12-08, `src/vendors/fixtures/claude.json`);
    // `--permission-mode` above has the same four that raise, so the two never disagree (`power_mode_tests`). `manual`, which `claude --help` lists
    // and which is the word for `default` (the adapter 0.99.0 names `default` Manual), is no row: a mode that is not named is unknown, and the start
    // words decide.
    mode_power: &[
        super::power::ModePower {
            id: "default",
            name: "default",
            level: super::power::Level::Safe,
            why: "the agent words it \"Standard behavior, prompts for dangerous operations\" (chat_options.rs fixture `claude_code`), which is what the floor says",
        },
        super::power::ModePower {
            id: "acceptEdits",
            name: "accept edits",
            level: super::power::Level::Edits,
            why: "the agent words it \"Auto-accept file edit operations\" (chat_options.rs fixture `claude_code`): files change without asking, commands still ask",
        },
        super::power::ModePower {
            id: "plan",
            name: "plan",
            level: super::power::Level::Safe,
            why: "the agent words it \"Planning mode, no actual tool execution\" (chat_options.rs fixture `claude_code`)",
        },
        super::power::ModePower {
            id: "auto",
            name: "auto",
            level: super::power::Level::Edits,
            why: "the adapter 0.99.0 words it \"Claude handles permission decisions\" (the canary's frame of 2026-10-29; the fixture `claude` of `src/vendors/fixtures/` keeps its id and name only): a classifier decides each call, so the person is asked for nothing that it lets through, and it CAN refuse (`claude --help` lists `auto-mode`, \"Inspect or reset auto mode classifier configuration\", line 273 of that help, and Claude Code's hooks page has `PermissionDenied`, \"When auto mode denies a tool call\", line 45 of that page): not `Full`, which is `bypassPermissions` that refuses nothing, and not `Safe`, which would hold a helper under what the mode allows; `Edits` as `acceptEdits` is, and `--permission-mode auto` above says the same (fix130, g1)",
        },
        // Kept for an older adapter, on purpose (fix130, g1; the card is pinned to 0.115.1 now, which offers `auto` and no `dontAsk`, as 0.113.0, 0.112.0, 0.102.0 and 0.99.0 did, and
        // starts in `auto` where the adapters before 0.101.0 started in `default`): claude-agent-acp 0.99.0 (read on 2026-10-29) offers `auto` where the adapters of
        // `chat_options.rs` fixture `claude_code` offered `dontAsk`, and Claude Code itself still has the mode (its hooks page lists it). One adapter's
        // list is not a reason to forget the other's; the canary's `known_legacy_modes.json` says the same, so that it is a note there and no drift.
        super::power::ModePower {
            id: "dontAsk",
            name: "don't ask",
            level: super::power::Level::Safe,
            why: "the agent words it \"Don't prompt for permissions, deny if not pre-approved\" (chat_options.rs fixture `claude_code`): it asks nothing and does only what the person allowed beforehand",
        },
        super::power::ModePower {
            id: "bypassPermissions",
            name: "bypass permissions",
            level: super::power::Level::Full,
            why: "the agent words it \"Bypass all permission checks\" (chat_options.rs fixture `claude_code`), and `--permission-mode bypassPermissions` above is Full on the same words",
        },
    ],
    // Since the adapter 0.101.0 and Claude Code 2.1.283 a session that no mode was asked for begins in `auto` (build224; `resolveInitialPermissionMode` in
    // `session-mode.js` of 0.102.0, read on 2026-11-10: a mode that is asked for wins, a resumed session goes on in the mode of its transcript, then comes
    // `permissions.defaultMode` of the person's settings, and with none of them the session begins in `auto` where the account and the model offer it and in
    // `default` where they do not). The level is the row `auto` of `mode_power`: a start that names no mode is read at the most it may begin in
    // (`bare_is_the_level_of_its_mode_row` holds the two together).
    bare: Some(super::power::Bare {
        mode: "auto",
        level: super::power::Level::Edits,
        mode_flags: &["--permission-mode", "--dangerously-skip-permissions", "--settings"],
        way_out: "a start that names no mode begins in auto, which changes files without asking: name the mode (`--permission-mode plan`, `--permission-mode manual`, \
                  or a profile whose mode is default or plan)",
        why: "claude-agent-acp 0.101.0 (Claude Code 2.1.283): a session that no mode was asked for starts in `auto`, and the row `auto` of `mode_power` is `Edits`: a classifier decides each call, so files change without the person being asked",
    }),
    terminal_only: &[],
};

/// What the settings sheet says of Claude Code (`agent_sheet`). `model` and `env` were seen on a real `~/.claude/settings.json`;
/// `permissions.defaultMode` and `alwaysThinkingEnabled` are Claude Code's documented settings (copied for the study of Rex's video).
/// `AGENTS.md` is read only where no `CLAUDE.md`, `.claude/CLAUDE.md` or `CLAUDE.local.md` is in the folder or above it (its memory page).
const SHEET: SettingsSheet = SettingsSheet {
    door: tr_const!("Claude Code settings"),
    file: Some(SettingsFile { names: &["settings.json"], format: FileFormat::Json }),
    keys: &[
        SettingKey {
            id: "mode",
            label: "Permission mode",
            about: "How a new Thread starts: ask first, accept edits, or plan only",
            paths: &[&["permissions", "defaultMode"]],
            kind: KeyKind::Choice(&[word("default", "Ask"), word("acceptEdits", "Accept edits"), word("plan", "Plan")]),
        },
        SettingKey { id: "think", label: "Always think", about: "Extended thinking on in every new Thread", paths: &[&["alwaysThinkingEnabled"]], kind: KeyKind::Switch },
        SettingKey { id: "model", label: "Model", about: "What a new Thread starts with", paths: &[&["model"]], kind: KeyKind::Text },
        // Claude Code's documented `sandbox.enabled`: only read (the page of the agent says it in the group `Allowed` where the person's own file sets it, and writes nothing of it).
        SettingKey { id: "sandbox", label: "Sandbox", about: "Whether its commands run inside the sandbox", paths: &[&["sandbox", "enabled"]], kind: KeyKind::Switch },
        SettingKey {
            id: "rules",
            label: "Permission rules",
            about: "The commands and files Claude Code may or may not use",
            paths: &[&["permissions"]],
            kind: KeyKind::PermissionRules,
        },
    ],
    counted: &[Counted { path: &["env"], one: tr_const!("environment variable"), many: tr_const!("environment variables") }],
    rules: &[
        project_file("CLAUDE.md"),
        project_file(".claude/CLAUDE.md"),
        project_file("CLAUDE.local.md"),
        Rule::File {
            base: RuleBase::Project,
            name: "AGENTS.md",
            skip: Some(Skip {
                unless: &["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"],
                why: "Not read: a CLAUDE.md is here",
                above: Some("Not read: a CLAUDE.md is in a folder above"),
            }),
        },
        folder_file("CLAUDE.md"),
    ],
    project_servers: &[".mcp.json"],
};

/// How the result of a command begins when Claude Code moved it to the background so that a message could reach the agent (Send now, `fix137`
/// i1): `Command was moved to the background (ID: b5x7dnp52) so that a message that arrived while it was running can reach you; it was not
/// interrupted. ...`, in the row of the command, which ends `completed` with those words (recorded with the real adapter 0.99.0, C49 and C52 of
/// the real checks of 2026-10-29). The part before the number of the task is all that is kept: the rest of the sentence is the adapter's to change.
const MOVED_TO_THE_BACKGROUND: &str = "Command was moved to the background (ID: ";

/// Whether this result of a command is the adapter's words for a command that it moved to the background: the result BEGINS with them, as the
/// row's `rawOutput` does, or as its `content` does inside the fence of a console that the adapter puts around what a command printed.
fn is_a_command_moved_to_the_background(result: &str) -> bool {
    let body = result.trim_start();
    let body = body.strip_prefix("```console").unwrap_or(body).trim_start();
    body.starts_with(MOVED_TO_THE_BACKGROUND)
}

/// The tags that Claude Code puts round the message of a call that failed or was refused (`<tool_use_error>String to replace not found in file.</tool_use_error>`, SEEN with the real
/// adapter on 2026-12-11: an `Edit` whose text was not in the file). They are for the model that reads the result, and the adapter passes them on inside the fence of the result.
const ERROR_TAGS: [&str; 2] = ["<tool_use_error>", "</tool_use_error>"];

impl VendorAcpQuirks for ClaudeQuirks {
    /// The message of a failed call without the tags that Claude Code wraps it in (`ERROR_TAGS`): the row of the call says the message, as it says what a command printed. Only the text of
    /// a failed update that has a tag in it is changed, and only by taking the tags out; every other update is left as the agent said it.
    fn result_without_marks(&self, update: &Value) -> Option<Value> {
        if text(update, "status") != Some("failed") {
            return None;
        }
        let words_at = |block: &Value| if block.get("content").is_some() { "/content/text" } else { "/text" };
        let marked = |block: &Value| block.pointer(words_at(block)).and_then(Value::as_str).is_some_and(|words| ERROR_TAGS.iter().any(|tag| words.contains(tag)));
        if !update.get("content")?.as_array()?.iter().any(marked) {
            return None;
        }
        let mut said = update.clone();
        for block in said.get_mut("content")?.as_array_mut()? {
            let at = words_at(&*block);
            let Some(words) = block.pointer_mut(at) else { continue };
            let Some(plain) = words.as_str().map(|words| ERROR_TAGS.iter().fold(words.to_string(), |plain, tag| plain.replace(tag, ""))) else { continue };
            *words = Value::String(plain);
        }
        Some(said)
    }

    /// Measured with the real adapter on 2026-11-10: `initialize` answers 0.53 s after the adapter is started.
    fn warm_initialize(&self) -> Option<std::time::Duration> {
        Some(std::time::Duration::from_millis(530))
    }

    /// The twelve names that Claude Code's adapter advertises and that Claude Code's own screen hides from a person, so the `/` menu of a Thread does not offer them as rows
    /// (b2387). Two were seen on the wire of the adapter 0.99.0 and the other ten follow the command registry of Claude Code 2.1.325, so the list is written from that and not
    /// from a capture of its own, and a name that proves to be one that Claude Code's screen offers leaves the list. The real adapter's list was read on 2026-11-29 (0.113.0) and on
    /// 2026-12-08 (0.115.1): 0.113.0 advertised five of the twelve (`__remote-workflow`, `workflow-launch-exec`, `heapdump`, `agents` and `config`) and 0.115.1 only `config`, because it
    /// hides the other four itself; the remaining seven were advertised by neither. A name that the adapter does not advertise is no row whatever this list says, so the four stay for an older adapter.
    fn hidden_commands(&self) -> &'static [&'static str] {
        &[
            "__remote-workflow",
            "workflow-launch-exec",
            "heapdump",
            "design-consent",
            "design-revoke",
            "install-slack-app",
            "project",
            "extra-usage",
            "version",
            "advisor",
            "agents",
            "config",
        ]
    }

    /// Claude Code's adapter (`claude-agent-acp` 0.99.0) takes a message into the turn that runs by `_session/steering`, and says so in
    /// `initialize` (`_meta.steering.supported`, a sibling of `agentCapabilities`). The command that a turn was running is moved to the
    /// background and goes on ("it was not interrupted"), and the one `session/prompt` of the turn is answered once, later. `idleBehavior:
    /// promptRequired` is the opt-in that the adapter needs to say `promptRequired` when the turn has just ended: without it the adapter starts
    /// a detached turn of its own that Cursio could not follow, so the request never goes without it.
    fn steer_into_turn_request(&self, session_id: &str, prompt: &Value) -> Option<(&'static str, Value)> {
        if session_id.trim().is_empty() || prompt.as_array().is_none_or(|blocks| blocks.is_empty()) {
            return None;
        }
        Some(("_session/steering", json!({"sessionId": session_id, "prompt": prompt, "_meta": {"steering": {"idleBehavior": "promptRequired"}}})))
    }

    /// The steer that takes a message into the turn moves the command that the turn waits for to the background and lets it go on ("it was not interrupted": the result of that
    /// command begins `MOVED_TO_THE_BACKGROUND`, seen with the real adapter 0.99.0, C49 and C52), which is what `Move to background` on the row of a command asks for (b1699).
    fn steer_moves_command_to_background(&self) -> bool {
        true
    }

    /// The hidden one-off session (a subject line, a pull request's text) is offered no built-in tool: `_meta.claudeCode.options` is what the
    /// adapter hands the Claude Code SDK as the options of the session (`acp-agent.js` 8884 and 8960: a client's `tools` replaces the preset), and
    /// the tools' definitions are most of what a question of a few words costs there: 24,631 input tokens with them and 3,655 without, one real
    /// press each (C48, 2026-10-29). It must NOT be `settingSources: []` (the first try, fix137 i10): that takes away the sign-in of a person who
    /// keeps a token and a base URL in the `env` block of `~/.claude/settings.json`, and the real adapter then answers `Authentication required`.
    /// A Thread never asks it: it is the person's own session, with tools.
    fn one_off_session_meta(&self) -> Option<Value> {
        Some(json!({"claudeCode": {"options": {"tools": []}}}))
    }

    /// The options of the one-off session that is asked as text only (b1652): the empty `tools` of `one_off_session_meta`, and besides no tool server but the adapter's own (`strictMcpConfig`: the session's list is
    /// empty, and the servers of the person's own files are not read in its place) and no suggestion of a next prompt (`promptSuggestions`, which the adapter asks for after a turn and a question of a few words never uses).
    /// Unless `keep_settings`, the person's settings are taken away too (`settingSources: []`). That is the shape that C48 tried first, and the real adapter answered `Authentication required` for a person who keeps their
    /// token and base URL in the `env` of `~/.claude/settings.json`: so the switch has a word that keeps them (`keep`), and the way that takes them away is for a person whose sign-in lives elsewhere.
    fn one_off_text_only_meta(&self, keep_settings: bool) -> Option<Value> {
        let mut options = json!({"tools": [], "strictMcpConfig": true, "promptSuggestions": false});
        if !keep_settings {
            options["settingSources"] = json!([]);
        }
        Some(json!({"claudeCode": {"options": options}}))
    }

    /// A Stop ends Claude Code's turn and the command that the turn was waiting for, and not a command that Send now moved to the background
    /// (seen with the real adapter, C52, 2026-10-29: the Stop ended the turn in 0.9 s, and the sleeper that the steer had moved was alive after it).
    /// The words are the adapter's own, read from the command's result in the turn, never a guess: the Thread says nothing for a command that was
    /// never moved. It does not say whether the command still runs (the adapter tells the model when it ends, and the Thread is not told), so the
    /// line says what the Stop did not do. It offers the two ways that Codex's line does; that closing the Thread ends a background task of
    /// Claude Code was NOT tried with the real adapter (a real agent is started only by a person's own check), and asking the agent to end it was (C49:
    /// the model's own `TaskStop`). The first sentence is what a narrow pane shows of a note and the rest is behind `Details` (`chat_ui/notes.rs`):
    /// it was `The command it moved to the background goes on.`, 47 letters, which a pane of 410 points cut at `The command it moved to the
    /// background…` with the words that matter behind the button (b474, `stop_note_narrow.rs`), so it says only that the command goes on, in
    /// 20 letters, and what the Stop did not touch is the second sentence.
    fn stop_leaves_commands_note(&self, turn: &StoppedTurn<'_>) -> Option<&'static str> {
        turn.command_results
            .iter()
            .any(|result| is_a_command_moved_to_the_background(result))
            .then_some("The command goes on. It was moved to the background. Ask Claude Code to end it, or close this Thread.")
    }

    /// Its Stop ends the command that the turn waits for, and not one that a Send now moved to the background (`stop_leaves_commands_note`), so Cursio ends
    /// the shells that the turn started, a moment after the Stop (`engine/tree.rs`).
    fn stop_ends_commands(&self) -> bool {
        true
    }

    /// The program that Claude Code's SDK starts for every session: a file of 276 MB at the root of the platform package, which the SDK
    /// brings as an optional package of its own for each machine (`@anthropic-ai/claude-agent-sdk-darwin-arm64/claude` is the one that was
    /// seen on disk and timed, with `claude-agent-acp` 0.99.0). The names of the other machines follow the same pattern and were not
    /// seen: a file that is not there is never run (a Linux with musl has `-musl` packages of its own, and has none run).
    fn native_program(&self, os: &str, arch: &str) -> Option<&'static str> {
        Some(match (os, arch) {
            ("macos", "aarch64") => "@anthropic-ai/claude-agent-sdk-darwin-arm64/claude",
            ("macos", "x86_64") => "@anthropic-ai/claude-agent-sdk-darwin-x64/claude",
            ("linux", "x86_64") => "@anthropic-ai/claude-agent-sdk-linux-x64/claude",
            ("linux", "aarch64") => "@anthropic-ai/claude-agent-sdk-linux-arm64/claude",
            _ => return None,
        })
    }

    /// The person's own `claude` stands in the place of the copy that the SDK brings (`claude-agent-acp` 0.115.1, `dist/claude-cli.js`: `CLAUDE_CODE_EXECUTABLE` first, then the
    /// CLI shipped beside it, then the SDK's platform package), so a first Thread fetches the adapter and its libraries (11.6 MB, 114 packages) and not the 174 MB program that
    /// the SDK would run instead; `claude --version` of an older program than 2.0.0 (the Claude Agent SDK begins at Claude Code 2.0) is told to update by the agent's own line. The
    /// floor is a reading of the SDK's history and no program that was tried (no real agent runs in a test), so it is kept low: a real check of an older `claude` is owed. It is no
    /// floor of the stdin way that the adapter sends a session's MCP servers and settings by since 0.114.0 (Claude Code 2.1.326 for the servers, 2.1.328 for the settings): where this
    /// card gives the program, the Thread asks for flags instead (`Engine::delivers_by_argv`), and the adapter lets a client's own word win; a program that the person named in
    /// `CLAUDE_CODE_EXECUTABLE` is under the adapter's own rule, which refuses one older than 2.1.328 at the start, in words that say so.
    fn own_program(&self) -> Option<&'static super::npm_spec::OwnProgram> {
        static OWN: super::npm_spec::OwnProgram = super::npm_spec::OwnProgram {
            reach: super::npm_spec::Reach::Variable("CLAUDE_CODE_EXECUTABLE"),
            carrier: "@anthropic-ai/claude-agent-sdk",
            oldest: Some("2.0.0"),
            update: Some("claude update"),
            whole_mb: 185,
            lean_mb: 12,
        };
        Some(&OWN)
    }

    /// Claude Code's adapter (`claude-agent-acp` 0.99.0, `acp-subagents.js` 4 to 15) picks how it shows a helper (the `Task` tool) from what the
    /// client says in `initialize`: with an object `capabilities.subagents` it takes the form of the RFD, a launch call that is hidden and then
    /// `subagent_update` and `session_message`. Of the three only `subagent_update` is read (`acp::engine::subagent_update`, b1518: the helper's card,
    /// its calls as its steps and its place in the roster); the launch call and `session_message` are not, so the task of the helper and its own words
    /// were not on the screen (`fix185` t1, b737, found by `research28`). A client that does not say it is streamed the older form, where each call of
    /// the helper is a call of its own stamped with the id of the `Task` call (`_meta.claudeCode.parentToolUseId`), which `acp::child` reads, with the
    /// helper's words in its card. So the card keeps the word back, in both of its places. Reading `session_message` and the child's own words is a
    /// larger step, later and not taken here.
    fn says_subagents(&self) -> bool {
        false
    }

    /// With `backgroundSubagents` named to it and listed back in `initialize` (`_meta.jetbrains.air.capabilities`), the adapter answers a prompt at the turn's result while a helper goes on in the
    /// background, and what comes after (the helper's rows, and the words that the model says when the helper has ended) has no prompt open: an autonomous cycle that says neither that it began
    /// nor that it ended. The Thread follows it as a turn of the agent's own (`acp::engine::own_turn`). An adapter that does not list the name keeps the prompt open until that follow-up and has none of this.
    fn starts_own_turns(&self, initialize: &Value) -> bool {
        initialize
            .pointer("/_meta/jetbrains/air/capabilities")
            .and_then(Value::as_array)
            .is_some_and(|names| names.iter().any(|name| name.as_str() == Some("backgroundSubagents")))
    }

    /// The adapter says the allowance of a subscriber with each turn, in the `usage_update` (`_meta["_claude/rateLimit"]`, `acp-agent.js` 6187 of
    /// 0.99.0): the 5-hour window or the week, with how much is used and when it resets. It was sent every turn and read by nobody, so the chip
    /// over the field had the figures only where the status line hook of `cursio statusline` was installed (`fix185` t3, b742).
    fn allowance_of(&self, update: &Value, now: i64) -> Option<crate::limits::Limits> {
        crate::limits::parse_claude_rate_limit(update, now)
    }

    /// Claude Code's adapter answers a failed prompt with `data.errorKind`, "a convention for ACP clients to dispatch on without having to
    /// pattern-match the human-readable message text" (`acp-agent.js` `errorKindData`; its own `providerFailureCategory` in
    /// `session-failure-extension.js` groups them the same way). Read here: the logins that are not taken, the bills, the limit, the model, and
    /// the service that failed on its side. `verification_required` and `cloud_credential_error` are access that `/login` does not repair, and
    /// `unknown` and the adapter's own kinds say nothing: those stay told by their words.
    fn failure_cause(&self, _code: i64, data: &Value) -> Option<FailureCause> {
        Some(match data.get("errorKind")?.as_str()? {
            "authentication_failed" | "oauth_org_not_allowed" => FailureCause::SignedOut,
            "billing_error" | "account_on_hold" => FailureCause::PlanLimit,
            "rate_limit" => FailureCause::RateLimit,
            "model_not_found" => FailureCause::ModelGone,
            "overloaded" | "server_error" => FailureCause::ServiceBusy,
            "invalid_request" | "max_output_tokens" => FailureCause::BadRequest,
            _ => return None,
        })
    }

    /// The adapter publishes the plan that a person approved as one markdown `plan_update` (`planId: "plan-mode"`, `exit-plan.js` of 0.99.0, after the
    /// result of `ExitPlanMode`, with the person's edits in it) to a client that says `plan`. Its permission card is not changed by it: the question, the
    /// three offers and the plan in the call are the same. The Thread draws the document (`transcript::plan_document`, b747).
    /// Since 0.102.0 the same client is also sent the checklist (`TodoWrite`, the `Task` tools) as a typed `plan_update` of the kind `items` with the id
    /// `plan`, and `plan_removed` for `plan` where the legacy `plan` update had no entries; the Thread reads both as it read the legacy one. The hold that
    /// keeps a shrinking plan on show (`plan_hold`) is for the legacy update only, so a shorter checklist replaces the one on screen as the agent says it.
    fn wants_plan_document(&self) -> bool {
        true
    }

    /// The adapter (0.101.0, its PR #1522) sends `/compact` of an idle session itself, through the same path as a prompt of ours (`idle-compaction.js`: it
    /// calls its own `prompt`), so the compaction is a turn of its own that `session/cancel` interrupts, and a client that says `session.compaction` is told
    /// its beginning and its end (`context-compaction.js`: `compaction_update`, `in_progress` and then `completed`, `failed` or `cancelled`). The Thread shows
    /// it as work from the first to the last of those and its Stop gives it up.
    fn idle_compaction_is_work(&self) -> bool {
        true
    }

    /// A helper of Claude Code is a call of the model's own (`Task`), and the model has tools of its own to end one that runs in the background and to message one, neither of which the adapter gives the
    /// window a button for: the person asks in words and the model does it.
    fn helper_asks(&self) -> super::HelperAsks {
        super::HelperAsks::BOTH
    }

    /// Its call `EnterPlanMode` asks to go into the mode `plan` (`tool-calls/reporters/interaction.js` of claude-agent-acp 0.113.0: the title is the name of the tool, the kind `switch_mode`, the offers a yes once and a
    /// `No, start implementing now`). The request to leave it is titled `Approve Plan` and carries the plan, and is not named here.
    fn mode_entered_by(&self, title: &str) -> Option<&'static str> {
        (title == "EnterPlanMode").then_some("plan")
    }
}

impl VendorHooks for ClaudeHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        claude(report)
    }

    /// Only the `Stop` of the agent itself ends a turn: the same line that `claude` reads, so that what Grok and Cursor run through the settings of Claude Code is not taken for it.
    fn level_ran(&self, report: &Value) -> Option<Option<String>> {
        if report.get("hookEventName").is_some() || text(report, "hook_event_name") != Some("Stop") {
            return None;
        }
        // A Devin session that ran this copy of the hook is not a turn of Claude Code's either (`claude` says nothing of it).
        if super::devin::is_devin_report(report, super::devin::env_says_devin()) {
            return None;
        }
        Some(effort_of(report))
    }

    fn folder(&self) -> PathBuf {
        claude_folder()
    }

    /// Asked by pages that are drawn, so it starts no program: the version that decides which events count is the one the last look at the
    /// agents found (`claude_version_looked_at`), and where none was found the events that every version takes.
    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        claude_standing(folder, claude_version_looked_at().as_deref())
    }

    fn install_or_remove(&self, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        claude_command(verb, dry)
    }

    /// What a window does for a folder it names (the switch of Settings, Agents, the first screen): it starts no program either, and it puts in
    /// what `is_installed_in` counts for the same folder, the events of the version that the last look found, so that what it wrote is whole
    /// when the page reads it again. The command that a person gives (`install_or_remove`) asks the program for its version.
    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        claude_command_at_for(&folder.join("settings.json"), verb, dry, claude_version_looked_at().as_deref())
    }

    fn session_start_reply(&self, report: &Value, hint: &str) -> Option<String> {
        if report.get("hookEventName").is_some() {
            return None;
        }
        if text(report, "hook_event_name") != Some("SessionStart") {
            return None;
        }
        if !matches!(text(report, "source"), None | Some("startup" | "resume" | "clear" | "compact" | "fork")) {
            return None;
        }
        // A Devin session that ran this copy of the hook is not Claude Code's: nothing says that its start takes what a hook prints (`can_take_session_start_hint`).
        if super::devin::is_devin_report(report, super::devin::env_says_devin()) {
            return None;
        }
        Some(
            json!({
                "hookSpecificOutput": {
                    "hookEventName": "SessionStart",
                    "additionalContext": hint,
                }
            })
            .to_string(),
        )
    }
}

/// The same, as the command itself, rather than as it is written in JSON. A test keeps it: `hooks::run_without_server` makes this line from the
/// card's words, and a test says it is the one that was written out by hand.
#[cfg(test)]
pub const RUN_CLAUDE: &str = r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook claude"#;

/// The events of Claude Code that Cursio is told of, and that every Claude Code it is set up for takes: a turn begins and ends, a
/// tool is done, it is about to ask the user (`PermissionRequest`, at once; the
/// `Notification` comes after a few seconds, and is for the rest of what it
/// needs), the session ends, a helper (a subagent) starts and stops, and the context is about to be made smaller (`PreCompact`).
/// The newest of them is `PermissionRequest`, which came with Claude Code 2.0.45; `PreCompact` is from 1.0.48.
pub const CLAUDE_EVENTS: [&str; 10] = [
    "UserPromptSubmit",
    "PostToolUse",
    "PermissionRequest",
    "Notification",
    "Stop",
    "SessionEnd",
    "SubagentStart",
    "SubagentStop",
    "SessionStart",
    "PreCompact",
];

/// The events that only a newer Claude Code takes, each with the first version that does (the changelog of Claude Code, and for the
/// first the Agent SDK that came with it: `PostToolUseFailure` is in none of the changelog's lines, and 2.1.27 is the version that
/// the SDK type for it was bundled with, v0.1.26 of claude-agent-sdk-python). Before 2.1.101 Claude Code ignored the WHOLE settings
/// file for one hook event name it did not know (the changelog of 2.1.101), and a key that it refuses is a person's settings,
/// permissions and hooks all gone at once. So an event goes in only where the version that runs is read and has reached the
/// first one here: `claude_events_for`. `Interrupt` is the Escape of a person in Claude Code's own screen: a real 2.1.337 (2026-12-08) sent ONE report of it
/// (`source` "user", `reason` "stop") in the middle of a streaming answer and no `Stop` for that turn, so a pane that was at work stayed at work until the next
/// prompt's `Stop`. 2.1.335 is the version that it came with and 2.1.337 the one that was run.
pub const CLAUDE_LATER_EVENTS: [(&str, &str); 3] = [("PostToolUseFailure", "2.1.27"), ("StopFailure", "2.1.78"), ("Interrupt", "2.1.335")];

/// Whether the Claude Code of `version` takes an event that came with `first`: both are read as versions (`update_version`), and
/// `version` is not lower. What is not a version has reached nothing, and a version with a pre-release part (`2.1.78-beta.1`) is below its own
/// release.
fn has_reached(version: &str, first: &str) -> bool {
    use crate::update_version::{from_tag, is_newer};
    from_tag(version).is_some() && from_tag(first).is_some() && !is_newer(version, first)
}

/// The events that go into the settings of the Claude Code of `version` (what its `--version` said, as `update_check::agents::installed_in`
/// reads it): the ones every version takes, and each of `CLAUDE_LATER_EVENTS` that this version has reached. A version that is not
/// read, or does not read as one, gets the first only: what is not known to be understood is not written. It is a plain function of
/// a string, so that a test says it on both sides of every first version and no program starts.
pub fn claude_events_for(version: Option<&str>) -> Vec<&'static str> {
    let mut events = CLAUDE_EVENTS.to_vec();
    if let Some(version) = version {
        events.extend(CLAUDE_LATER_EVENTS.iter().filter(|(_, first)| has_reached(version, first)).map(|(event, _)| *event));
    }
    events
}

/// The part of Claude Code's `~/.claude/settings.json` that tells Cursio.
pub fn claude_settings() -> String {
    let command = serde_json::to_string(&run_for("claude")).unwrap_or_default();
    let hook = |event: &str| {
        format!(
            r#"    "{event}": [{{ "hooks": [{{ "type": "command", "command": {command} }}] }}]"#
        )
    };
    format!(
        "{{\n  \"hooks\": {{\n{}\n  }}\n}}\n",
        CLAUDE_EVENTS.map(hook).join(",\n")
    )
}

/// Which helper a report of Claude Code's is about: the hooks that run inside
/// a helper carry its `agent_id`, and the ones of the agent itself do not.
pub(crate) fn subagent_id(report: &Value) -> Option<String> {
    text(report, "agent_id").map(str::to_string)
}

/// What Claude Code puts to an agent when a helper of it is done: a prompt
/// of its own kind, that begins with `<agent-message from="ID">`, and has
/// the report of the helper, indented, after a line that says what it is:
///
/// ```text
/// <agent-message from="a5bd">
/// [Subagent hand-back] ... The report follows:
///   What the helper found.
/// </agent-message>
/// ```
///
/// Says which helper it is the end of, and the first line of what it found.
/// `None` for any prompt that is a prompt.
pub(crate) fn hand_back(prompt: &str) -> Option<SubagentNote> {
    let rest = prompt.trim_start().strip_prefix("<agent-message")?;
    let from = rest
        .split('>')
        .next()
        .and_then(|tag| tag.split("from=\"").nth(1))
        .and_then(|from| from.split('"').next())
        .unwrap_or("");
    let found = prompt
        .split_once("The report follows:")
        .and_then(|(_, report)| {
            report
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty() && !line.starts_with("</agent-message"))
        })
        .map(str::to_string);
    Some(SubagentNote { id: from.to_string(), activity: found, done: true, ..SubagentNote::default() })
}

/// Whether `words` are only Claude Code's own notice that it needs a permission: `Claude needs your permission`, which an older Claude Code ends
/// with ` to use ` and the tool's name. It says so some seconds after the `PermissionRequest` that said what is wanted, and says less than that did,
/// so a pane that has those words does not take the notice's in their place (`Said::only_repeats_the_ask`, b1013); said alone, by a Claude Code that
/// has no `PermissionRequest`, it is all there is of the card and is shown as it is.
pub(crate) fn is_permission_notice(words: &str) -> bool {
    words
        .trim()
        .strip_prefix("Claude needs your permission")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(" to use "))
}

/// The level that the input of a hook says its turn ran at (`effort.level`), where it is one of the levels of the card: none for no field and for any other word, which is no level to guess at.
fn effort_of(report: &Value) -> Option<String> {
    let level = report.get("effort")?.get("level")?.as_str()?;
    LEVELS.contains(&level).then(|| level.to_string())
}

/// What Claude Code's hooks are told, on standard input, when something
/// happens: which event, and its particulars.
pub fn claude(report: &Value) -> Verdict {
    let Some(event) = text(report, "hook_event_name") else {
        return Verdict::Nothing;
    };
    // Grok and Cursor read the settings of Claude Code too, and run the hooks
    // in them: with what happened told in their own words.
    if report.get("hookEventName").is_some() {
        return super::grok::grok(report);
    }
    if event.starts_with(|first: char| first.is_ascii_lowercase()) {
        return super::cursor::cursor(report);
    }
    // Devin reads the settings of Claude Code too, so the hooks that Cursio put there run for a Devin session as well and would tell its pane as Claude Code, with Devin's ids. Devin's own
    // entry (`devin::devin`) tells it, and this copy says nothing, so that a pane is told once, and never as the wrong agent.
    if super::devin::is_devin_report(report, super::devin::env_says_devin()) {
        return Verdict::Nothing;
    }
    match event {
        // Work begins, with what it was asked... (When a helper is done, what it
        // found is put to the agent as if it were a prompt, and that is no
        // new thing that the user asked: the agent goes on with its work.)
        "UserPromptSubmit" => match text(report, "prompt").and_then(hand_back) {
            Some(note) => Verdict::Say(Told {
                state: Some(AgentState::Working),
                subagent: Some(note),
                ..Told::default()
            }),
            None => Verdict::Say(Told {
                state: Some(AgentState::Working),
                task: text(report, "prompt").map(str::to_string),
                ..Told::default()
            }),
        },
        // A tool that was aborted (`is_interrupt`: the failure reached Claude Code as an abort and not as an error that the tool
        // reported) is no sign of work: the turn that the abort ended has no `Stop`, and the pane is not kept at work for it.
        "PostToolUseFailure" if report.get("is_interrupt").and_then(Value::as_bool) == Some(true) => Verdict::Nothing,
        // ...or goes on after the user said yes to a tool. A tool that a
        // helper used is a step of the helper's, and not of the agent's.
        "PreToolUse" | "PostToolUse" | "PostToolUseFailure" => {
            let step = text(report, "tool_name")
                .filter(|_| event != "PreToolUse")
                .and_then(|tool| step(tool, report.get("tool_input").unwrap_or(&Value::Null)));
            match subagent_id(report) {
                Some(id) => Verdict::Say(Told {
                    state: Some(AgentState::Working),
                    subagent: Some(SubagentNote {
                        id,
                        name: text(report, "agent_type").map(str::to_string),
                        activity: step,
                        ..SubagentNote::default()
                    }),
                    ..Told::default()
                }),
                None => Verdict::Say(Told { state: Some(AgentState::Working), activity: step, ..Told::default() }),
            }
        }
        // A helper was started, and has ended: the agent is as it was.
        "SubagentStart" => match subagent_id(report) {
            Some(id) => Verdict::Say(Told {
                subagent: Some(SubagentNote {
                    id,
                    name: text(report, "agent_type").map(str::to_string),
                    ..SubagentNote::default()
                }),
                ..Told::default()
            }),
            None => Verdict::Nothing,
        },
        "SubagentStop" => match subagent_id(report) {
            Some(id) => Verdict::Say(Told {
                subagent: Some(SubagentNote {
                    id,
                    name: text(report, "agent_type").map(str::to_string),
                    activity: text(report, "last_assistant_message").map(str::to_string),
                    done: true,
                    ..SubagentNote::default()
                }),
                ..Told::default()
            }),
            None => Verdict::Nothing,
        },
        "Notification" => match text(report, "notification_type") {
            Some("permission_prompt" | "elicitation_dialog" | "agent_needs_input") | None => {
                // Told as it is: the parser keeps no state. A generic notice does not take the words of a `PermissionRequest` off a pane
                // (`is_permission_notice`); the server, which has the pane's words, decides that.
                Verdict::state(AgentState::Waiting, text(report, "message").map(str::to_string))
            }
            // The turn is over (the Stop hook said so); this is a reminder.
            Some(_) => Verdict::Nothing,
        },
        // Said as the dialog is about to be shown, with what the tool is given: sooner than the `Notification` that
        // comes of it, which Claude Code sends after the user has been away from the keyboard for a few seconds.
        "PermissionRequest" => Verdict::state(
            AgentState::Waiting,
            Some(match text(report, "tool_name") {
                Some(tool) => wants(tool, report.get("tool_input").unwrap_or(&Value::Null))
                    .unwrap_or_else(|| format!("Wants to use {tool}")),
                None => "Wants a permission".to_string(),
            }),
        ),
        "Stop" => Verdict::state(AgentState::Done, text(report, "last_assistant_message").map(str::to_string)),
        // The person pressed Escape in the program's own screen (`Interrupt`, from 2.1.335): the turn is over and no `Stop` comes after it, as Codex's card has it. It is told whatever `source` says
        // (the person, the system, another session): a turn that was interrupted has no `Stop` whoever interrupted it, and a pane that was left at work would say so for good.
        "Interrupt" => Verdict::state(AgentState::Done, Some("Interrupted".to_string())),
        // The turn ended on an API error (`StopFailure`, from 2.1.78, in place of `Stop`). Its `last_assistant_message` is the error text that the
        // conversation shows (`API Error: Rate limit reached`), its `error_details` more of it, and its `error` the kind in a word of
        // the program's own (`rate_limit`): the person's words first, the program's last.
        "StopFailure" => Verdict::state(
            AgentState::Error,
            text(report, "message")
                .or_else(|| text(report, "last_assistant_message"))
                .or_else(|| text(report, "error_details"))
                .or_else(|| text(report, "error"))
                .map(str::to_string),
        ),
        // The agent is making its context smaller, which takes a while with no tool in it: it is at work, and nothing is wanted of the
        // person. A helper's own compaction is its business and not the agent's. What a `PreCompact` hook prints is taken by Claude Code as
        // instructions for the summary, so the hook of Cursio prints nothing for it (`session_start_reply` answers `SessionStart` only).
        "PreCompact" => match subagent_id(report) {
            Some(_) => Verdict::Nothing,
            None => Verdict::Say(Told {
                state: Some(AgentState::Working),
                activity: Some("Compacting the conversation".to_string()),
                ..Told::default()
            }),
        },
        "SessionStart" => match text(report, "source") {
            Some("startup" | "resume" | "clear") | None => Verdict::Clear,
            // Compacting happens in the middle of the work.
            Some(_) => Verdict::Nothing,
        },
        "SessionEnd" => Verdict::Clear,
        _ => Verdict::Nothing,
    }
}

/// Where Claude Code keeps its things.
pub fn claude_folder() -> PathBuf {
    agent_folder("CLAUDE_CONFIG_DIR", ".claude")
}

/// Where Claude Code keeps its settings.
pub fn claude_path() -> PathBuf {
    claude_folder().join("settings.json")
}

pub fn claude_hook() -> Value {
    json!({ "type": "command", "command": run_for("claude") })
}

/// The settings with Cursio's hooks in them, and which events were added to.
/// `None` when they were all there already. The version of Claude Code is not given: only the events that every version takes go in. The
/// tests of the install files say the settings of Claude Code through it; what runs says `claude_add_for`.
#[cfg(test)]
pub fn claude_add(text: Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String> {
    claude_add_for(text, None)
}

/// The same for the Claude Code of `version` (`claude_events_for`).
pub fn claude_add_for(text: Option<&str>, version: Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String> {
    hooks_add(text, "claude", &claude_events_for(version), &claude_hook())
}

/// The settings without Cursio's hooks, and which events had them. `None` when
/// there were none.
pub fn claude_remove(text: Option<&str>) -> Result<Option<(String, Vec<String>)>, String> {
    hooks_remove(text, "claude")
}

/// Which of the events that every version takes the settings have a hook of Cursio's for.
#[cfg(test)]
pub fn claude_has(text: Option<&str>) -> Result<Vec<&'static str>, String> {
    claude_has_for(text, None)
}

/// Which of the events that the Claude Code of `version` takes (`claude_events_for`) the settings have a hook of Cursio's for.
pub fn claude_has_for(text: Option<&str>, version: Option<&str>) -> Result<Vec<&'static str>, String> {
    hooks_has(text, "claude", &claude_events_for(version))
}

/// How the settings in `folder` stand with Cursio's hooks for the Claude Code of `version`: whole when it has every event that this
/// version takes, partly when it has fewer (the hooks of an older Cursio, or of a Claude Code that was older then). It changes nothing.
pub(crate) fn claude_standing(folder: &Path, version: Option<&str>) -> (Hooked, String) {
    let path = folder.join("settings.json");
    let place = shown(&path);
    if !folder.exists() {
        return (Hooked::NotHere, place);
    }
    let text = match read_for_status(&path) {
        Ok(text) => text,
        Err(problem) => return (Hooked::Unreadable(problem), place),
    };
    let all = claude_events_for(version).len();
    let state = match claude_has_for(text.as_deref(), version) {
        Err(problem) => Hooked::Unreadable(format!("{place} {problem}")),
        Ok(have) if have.is_empty() => Hooked::No,
        Ok(have) if have.len() == all => Hooked::Yes,
        Ok(have) => Hooked::Partly(have.len(), all),
    };
    (state, place)
}

/// How Claude Code stands with Cursio's hooks for the version that runs here NOW, asked of the program (`claude_version_asked`): for
/// `cursio doctor`, which is asked for, and not for a page that is drawn (`is_installed_in`).
pub(crate) fn claude_standing_now() -> (Hooked, String) {
    claude_standing(&claude_folder(), claude_version_asked().as_deref())
}

/// The version of Claude Code on this computer, asked of its program now: `--version`, by the reader that the Agents page and the update pass
/// share (`update_check::agents::read_again`). None where it is not found or does not say. A program is started, so this is for a command that a person
/// gave (the install, the status of `cursio hooks`, `cursio doctor`) and never for what is only drawn. A test starts none: it gives the version
/// to `claude_events_for` as a string.
pub(crate) fn claude_version_asked() -> Option<String> {
    if cfg!(test) {
        return None;
    }
    crate::update_check::agents::read_again(VendorId::Claude, &crate::agents::search_dirs()).ok()
}

/// What the last look at the agents found Claude Code to be (`update.json`, written by the update pass): a file is read and no program is
/// started, so it is for what is only drawn and for what a window does. None where no look found it.
#[cfg(not(test))]
fn claude_version_looked_at() -> Option<String> {
    version_in_looks(&std::fs::read(crate::update_check::Record::path()).ok()?)
}

#[cfg(test)]
thread_local! {
    static LOOKED_AT_IN_TESTS: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// A test reads no file of the machine it runs on: the version that the last look found is the one that the test gave for its own thread
/// (`looked_at_in_tests`), none by default.
#[cfg(test)]
fn claude_version_looked_at() -> Option<String> {
    LOOKED_AT_IN_TESTS.with_borrow(Clone::clone)
}

/// A test says what the last look found Claude Code to be, for its own thread, as a plain string; none says that no look found it.
#[cfg(test)]
fn looked_at_in_tests(version: Option<&str>) {
    LOOKED_AT_IN_TESTS.set(version.map(str::to_string));
}

/// The version that a look named for Claude Code, in the bytes of `update.json`; none where there is no such look, it names none, or the
/// bytes are not a record.
fn version_in_looks(bytes: &[u8]) -> Option<String> {
    let record: crate::update_check::Record = serde_json::from_slice(bytes).ok()?;
    record.agents.into_iter().find(|look| look.key == "claude").map(|look| look.installed).filter(|version| !version.is_empty())
}

/// What the verb comes to for Claude Code: its settings are one file. What goes in (and what `status` counts) depends on the version
/// that runs, which is asked of the program for these two verbs; taking the hooks out takes all of them whatever it says.
pub(crate) fn claude_command(verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    let version = matches!(verb, "install" | "status").then(claude_version_asked).flatten();
    claude_command_at_for(&claude_path(), verb, dry, version.as_deref())
}

/// The verb in the settings at `path` for the Claude Code of `version`.
pub(crate) fn claude_command_at_for(path: &Path, verb: &str, dry: bool, version: Option<&str>) -> (Vec<String>, Option<String>) {
    let events = claude_events_for(version);
    json_command(
        path,
        verb,
        dry,
        |path| status_json(path, "claude", &events.len(), |text| hooks_has(text, "claude", &events)),
        |text| claude_add_for(text, version).map(|done| done.map(|(text, _)| text)),
        |text| claude_remove(text).map(|done| done.map(|(text, _)| text)),
    )
}

impl VendorSessionStore for ClaudeSessions {
    fn home_in<'a>(&self, homes: &'a Homes) -> &'a Path {
        &homes.claude
    }

    fn profile_sessions_dir(&self, dir: &Path) -> PathBuf {
        dir.join("projects")
    }

    fn session_exists(&self, home: &Path, session_id: &str) -> bool {
        claude_session_exists(home, session_id)
    }

    fn sessions(&self, roots: &[PathBuf], home: &Path, _now: SystemTime, going: bool, reach: Reach<'_>) -> Vec<Past> {
        claude_sessions(roots, home, going, reach)
    }

    fn live_ids(&self, home: &Path) -> HashSet<String> {
        claude_live(home)
    }

    fn new_fold(&self) -> Box<dyn SessionFold> {
        Box::new(ClaudeFold::default())
    }

    fn handoff_line(&self, line: &Value, into: &mut crate::handoff::Builder) {
        claude_handoff_line(line, into);
    }

    fn keeps_helper_records(&self) -> bool {
        true
    }

    fn helper_record(&self, home: &Path, session_id: &str, launch: &str) -> std::io::Result<PathBuf> {
        claude_helper_record(home, session_id, launch)
    }
}

/// The name Claude Code gives the folder that keeps what it remembers of a
/// project: its path, with everything that is not a letter or a digit a dash.
/// Claude Code is a JavaScript program and makes a dash of each unit of UTF-16,
/// so a character after U+FFFF (an emoji) is two dashes.
/// A path whose name is longer than `FOLDER_NAME_KEEPS` letters has the folder
/// of its first `FOLDER_NAME_KEEPS`, a dash and a hash of the path instead
/// (`is_folder_of`).
pub fn project_folder(root: &Path) -> String {
    root.to_string_lossy().encode_utf16().map(|unit| u8::try_from(unit).ok().filter(u8::is_ascii_alphanumeric).map_or('-', char::from)).collect()
}

/// How many letters of a path's name Claude Code keeps in the name of the folder of its sessions.
const FOLDER_NAME_KEEPS: usize = 200;

/// Whether `folder` is where Claude Code keeps the sessions of the project whose name (`project_folder`) is `own`, or of a folder in it: the
/// name, or the name and a dash and more. A name that is over `FOLDER_NAME_KEEPS` letters is not kept whole: its folder is the first of them,
/// a dash and a hash that Claude Code makes of the path, so for such a name the first letters are the other name to look for. How long the
/// hash is is not said here, only that something follows the dash.
fn is_folder_of(folder: &str, own: &str) -> bool {
    // The letters of the name are told apart by their case on a Unix and not on Windows (`after_name`, build228 t5).
    if super::after_name(folder, own).is_some_and(|rest| rest.is_empty() || rest.starts_with('-')) {
        return true;
    }
    let cut = own.get(..FOLDER_NAME_KEEPS).filter(|_| own.len() > FOLDER_NAME_KEEPS);
    cut.and_then(|cut| super::after_name(folder, cut)).and_then(|rest| rest.strip_prefix('-')).is_some_and(|hash| !hash.is_empty())
}

/// Whether `session_id` exists under `home/projects/*/<session_id>.jsonl` (returns `true` if `projects/` is absent or empty).
pub(crate) fn claude_session_exists(home: &Path, session_id: &str) -> bool {
    let projects = home.join("projects");
    if !projects.is_dir() {
        return true;
    }
    let file_name = format!("{session_id}.jsonl");
    let Ok(entries) = std::fs::read_dir(&projects) else {
        return true;
    };
    let mut any_files = false;
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        if dir.join(&file_name).is_file() {
            return true;
        }
        if !any_files && let Ok(sub) = std::fs::read_dir(&dir) {
            any_files = sub
                .flatten()
                .any(|f| f.path().extension().and_then(|e| e.to_str()) == Some("jsonl"));
        }
    }
    !any_files
}

/// How many project folders, and how many files in the folder of one session's helpers, are looked at for the file of a helper: a folder of thousands of
/// either is not one that Claude Code made.
const MOST_PROJECTS: usize = 4096;
const MOST_HELPER_FILES: usize = 8192;

/// The file in which Claude Code keeps what the helper said that the call `launch` (its `Task` call) began, in the session `session_id`.
///
/// Claude Code runs a helper as a conversation of its own and writes it to `projects/<project folder>/<session id>/subagents/agent-<id>.jsonl`, next to the
/// session's own file, with `agent-<id>.meta.json` beside it holding the id of the call that began the helper as `toolUseId`; the adapter that Cursio talks to
/// reads a session's helpers back from the same two files (`subagent-history`), which is where this is taken from, so it is the layout of the adapter's reader
/// and not of a recorded file. Every step is a `join`, so it is the same on Windows. NotFound, with words of its own, where there is no such file (a session or
/// a call that names none, or ids that are not ids); any other error is a folder or a file that is there and cannot be looked at.
pub(crate) fn claude_helper_record(home: &Path, session_id: &str, launch: &str) -> std::io::Result<PathBuf> {
    use std::io::{Error, ErrorKind};
    let not_there = || Error::new(ErrorKind::NotFound, "no file of it was found here");
    if !crate::sessions::valid_session_id(session_id) || launch.is_empty() {
        return Err(not_there());
    }
    let projects = std::fs::read_dir(home.join("projects")).map_err(|error| if error.kind() == ErrorKind::NotFound { not_there() } else { error })?;
    for project in projects.flatten().take(MOST_PROJECTS) {
        let folder = project.path().join(session_id).join("subagents");
        let Ok(files) = std::fs::read_dir(&folder) else { continue };
        for file in files.flatten().take(MOST_HELPER_FILES) {
            let name = file.file_name();
            let Some(agent) = name.to_str().and_then(|name| name.strip_prefix("agent-")).and_then(|name| name.strip_suffix(".meta.json")).filter(|agent| !agent.is_empty())
            else {
                continue;
            };
            let began = read_small(&file.path()).and_then(|text| serde_json::from_str::<Value>(&text).ok()).and_then(|meta| meta.get("toolUseId").and_then(Value::as_str).map(|id| id == launch));
            if began != Some(true) {
                continue;
            }
            let record = folder.join(format!("agent-{agent}.jsonl"));
            return match std::fs::symlink_metadata(&record) {
                Ok(_) => Ok(record),
                Err(error) if error.kind() == ErrorKind::NotFound => Err(not_there()),
                Err(error) => Err(error),
            };
        }
    }
    Err(not_there())
}

/// How many of the files in `sessions` are read for the markers of running programs, the newest first: a person has a few running at once, and a
/// folder of thousands of them is not one that Claude Code made (`sessions::running` reads no more either).
pub(crate) const MOST_PID_FILES: usize = 256;

/// The ids of the sessions that are going on right now: each of them is in a
/// file of its own in `sessions`, while the program that has it is there.
pub(crate) fn claude_live(home: &Path) -> HashSet<String> {
    let mut live = HashSet::new();
    let Ok(dir) = std::fs::read_dir(home.join("sessions")) else {
        return live;
    };
    // The newest `MOST_PID_FILES` of the `.json` files, and not the first that the folder lists (`sessions::running` reads them the same way): a folder
    // that holds more has files that nobody cleared, and the programs that go on now wrote the newer ones. What is not a `.json` file takes no place.
    let mut files: Vec<(Option<SystemTime>, PathBuf)> = dir
        .flatten()
        .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("json"))
        .map(|entry| (entry.metadata().ok().and_then(|meta| meta.modified().ok()), entry.path()))
        .collect();
    files.sort_by_key(|(written, _)| std::cmp::Reverse(*written));
    files.truncate(MOST_PID_FILES);
    for (_, path) in files {
        let Some(report) = read_small(&path).and_then(|text| serde_json::from_str::<Value>(&text).ok()) else {
            continue;
        };
        let alive = report.get("pid").and_then(Value::as_i64).is_some_and(alive);
        if let (true, Some(id)) = (alive, report.get("sessionId").and_then(Value::as_str)) {
            live.insert(id.to_string());
        }
    }
    live
}

/// Whether a program with that process id is there.
fn alive(pid: i64) -> bool {
    let Ok(pid) = i32::try_from(pid) else {
        return false;
    };
    if pid <= 0 {
        return false;
    }
    // Signal 0 only asks; not being let to send it says the program is there.
    crate::os_process::exists(pid)
}

/// `going` asks for the sessions that are going on as well (see `live_in`): the lists of the earlier ones leave them out.
pub(crate) fn claude_sessions(roots: &[PathBuf], home: &Path, going: bool, reach: Reach<'_>) -> Vec<Past> {
    let projects = home.join("projects");
    let own: Vec<String> = roots.iter().map(|root| project_folder(root)).collect();
    let folders = match std::fs::read_dir(&projects) {
        Ok(folders) => folders,
        Err(error) => {
            crate::sessions::unlisted("Claude Code", &projects, &error);
            return Vec::new();
        }
    };
    // The folder of the project itself, and the ones of the folders in it: they
    // begin with the same words (and may be those of another project, which
    // the folder a session says it was in tells).
    let mine: Vec<PathBuf> = folders
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            own.iter().any(|own| is_folder_of(&name, own))
        })
        .map(|entry| entry.path())
        .collect();
    let live = if going { HashSet::new() } else { claude_live(home) };
    // The files of every folder of the project, and the newest of them as many as `reach.files` says: the bound is for the PROJECT. A project
    // at a parent folder has a folder for each folder in it, and a bound for each of those read the heads of hundreds of files in every one
    // (build164 s2); only the files' times are read of the rest.
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    for folder in mine {
        let listing = match std::fs::read_dir(&folder) {
            Ok(listing) => listing,
            Err(error) => {
                crate::sessions::unlisted("Claude Code", &folder, &error);
                continue;
            }
        };
        files.extend(
            listing
                .flatten()
                .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("jsonl"))
                .filter(|entry| entry.path().file_stem().and_then(|stem| stem.to_str()).is_some_and(|stem| reach.names(stem, &[])))
                .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path()))),
        );
    }
    files.sort_by_key(|file| std::cmp::Reverse(file.0));
    let mut found = Vec::new();
    for (at, path) in files.into_iter().take_while(|(at, _)| reach.takes(*at)).take(reach.files) {
        let Some(id) = path.file_stem().and_then(|stem| stem.to_str()).map(str::to_string) else { continue };
        if live.contains(&id) {
            continue;
        }
        let Some(head) = claude_head_to(&path, reach.head()) else { continue };
        // What the row says: the name of the session, or what was asked first.
        let Some((title, named)) = head.shown() else { continue };
        // The folder that a session says it was in is the project's, or in it.
        let Some(cwd) = head.cwd.filter(|cwd| within(roots, cwd)) else { continue };
        let at = if crate::motion_flags::deterministic_clock() && (id.starts_with("11111111-") || id.starts_with("11111112-")) {
            at.checked_sub(Duration::from_secs(86_400)).unwrap_or(at)
        } else {
            at
        };
        found.push(Past { product: Product::Claude, id, title, cwd, at, file: Some(path), archived: false, named });
    }
    found
}

/// What the first lines of a Claude Code session say: where it was, what
/// was asked first, and the name it has.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct ClaudeHead {
    pub(crate) cwd: Option<PathBuf>,
    /// What was asked first, in a line.
    pub(crate) title: Option<String>,
    /// The name the session has: the one a person gave it, else the short title that Claude Code wrote for it; none where it has neither.
    pub(crate) name: Option<String>,
}

impl ClaudeHead {
    /// The words a row of the session wears, and whether they are its name and not what was asked first. None where nothing was asked: a file
    /// that holds a name and no message is a header and no more, and is not a session that was written.
    pub(crate) fn shown(&self) -> Option<(String, bool)> {
        let asked = self.title.as_ref()?;
        // How a one-off begins is how the lists that leave it out know it (`one_off::hidden`): a name that Claude Code wrote for it must not hide it from them.
        let name = self.name.as_ref().filter(|_| !crate::sessions::one_off::marked(asked));
        Some(match name {
            Some(name) => (name.clone(), true),
            None => (asked.clone(), false),
        })
    }
}

/// The longest line that is looked into for a name. A name is a few words, and a line of a message or of what a tool printed is far longer
/// whatever it quotes: such a line is let go of unread, and so a file of long lines costs no more to list than before.
const MOST_NAME_LINE: usize = 8 * 1024;

/// The names that the lines of a session file say. Claude Code writes its own title for a session (`ai-title`) and keeps writing it again as the
/// session goes on, and a person's own name for it (`customTitle` of `/rename`, `agentName`) is a line as well, anywhere among the others. Of each
/// kind the last line is the one that holds; the person's own name comes before the title that Claude Code wrote, whichever was written last.
#[derive(Default)]
struct Names {
    /// The name a person gave it.
    given: Option<String>,
    /// The title that Claude Code wrote for it.
    written: Option<String>,
}

impl Names {
    /// Whether a line can say a name, asked before it is read as JSON (as `ClaudeFold` asks for `"usage"`): the lines that do are few and short.
    fn may_stand_in(line: &str) -> bool {
        line.len() <= MOST_NAME_LINE && ["\"ai-title\"", "\"customTitle\"", "\"agentName\""].iter().any(|key| line.contains(key))
    }

    /// Notes the name that a line says, if it says one. A name with no words in it is none and takes no earlier name away.
    fn take(&mut self, line: &Value) {
        let kind = line.get("type").and_then(Value::as_str);
        let said = |key: &str| line.get(key).and_then(Value::as_str).and_then(name_of);
        if let Some(name) = said("customTitle") {
            self.given = Some(name);
        }
        // A helper's own lines carry an `agentName` too, and say whose they are: it is the session's name only on a line that is no message.
        if matches!(kind, None | Some("agent-name"))
            && let Some(name) = said("agentName")
        {
            self.given = Some(name);
        }
        if kind == Some("ai-title")
            && let Some(name) = said("aiTitle")
        {
            self.written = Some(name);
        }
    }

    /// The name the session has: the one a person gave it, else the title that Claude Code wrote.
    fn best(self) -> Option<String> {
        self.given.or(self.written)
    }
}

pub(crate) fn claude_head(path: &Path) -> Option<ClaudeHead> {
    claude_head_to(path, HEAD)
}

/// The same, reading no more than `limit` bytes of the file from its start, and for a file that goes on past that, the end of it for names. What a list's head says of a file
/// is kept while the file is as it was (`head_index`, which is told to begin again when this says more or says it otherwise); the longer read of one session is not.
pub(crate) fn claude_head_to(path: &Path, limit: u64) -> Option<ClaudeHead> {
    if limit == HEAD {
        return crate::sessions::head_index::cached("claude", path, || read_claude_head(path, limit));
    }
    read_claude_head(path, limit)
}

fn read_claude_head(path: &Path, limit: u64) -> Option<ClaudeHead> {
    let mut head = ClaudeHead { cwd: None, title: None, name: None };
    let mut names = Names::default();
    for line in head_lines(path, limit)? {
        // Where the session was and what was asked are found in the first lines. A name can be on any of them, so the reading goes on to the end
        // of the head for the lines that may say one, and for no other: they are let go of unread (`Names::may_stand_in`).
        let may_name = Names::may_stand_in(&line);
        if !may_name && head.cwd.is_some() && head.title.is_some() {
            continue;
        }
        let Ok(report) = serde_json::from_str::<Value>(&line) else { continue };
        if may_name {
            names.take(&report);
        }
        if head.cwd.is_none()
            && let Some(cwd) = report.get("cwd").and_then(Value::as_str).filter(|cwd| crate::os_paths::is_rooted(cwd))
        {
            head.cwd = Some(PathBuf::from(cwd));
        }
        // What was asked is what the person typed: not a helper's line, a note for the agent or the summary that stands where the session was compacted.
        if head.title.is_none() && report.get("type").and_then(Value::as_str) == Some("user") && !crate::handoff::is_unsaid(&report) {
            head.title = report.get("message").and_then(|message| message.get("content")).and_then(asked);
        }
    }
    // Claude Code writes the lines that name a session again near the end of its file, and a file that is longer than the head of a list goes on past it. The last
    // `TAIL` bytes are read for them, and for nothing else: where the session was and what was asked first are in its first lines. The one session that is looked up by its
    // id has a head far longer than a list's (`Reach::one`), and no end is read for it.
    if limit <= HEAD
        && let Some(lines) = tail_lines(path, limit, TAIL)
    {
        for line in lines.iter().filter(|line| Names::may_stand_in(line)) {
            if let Ok(report) = serde_json::from_str::<Value>(line) {
                names.take(&report);
            }
        }
    }
    head.name = names.best();
    Some(head)
}

/// Claude Code writes a message as one line for each of its parts, each with
/// what the message used so far: the last of a message is what it used, and
/// a message is counted once.
#[derive(Default)]
pub(crate) struct ClaudeFold {
    /// What each message used, and which model it was of: its place in `models`, or none where it said none.
    by_message: HashMap<String, (Option<usize>, Usage)>,
    /// The models that the messages said, each once.
    models: Vec<String>,
    said: Option<String>,
}

impl SessionFold for ClaudeFold {
    fn line(&mut self, text: &str) {
        // Most lines are not its own, and some are very long: only what can be one is read.
        if !text.contains("\"usage\"") {
            return;
        }
        let Ok(line) = serde_json::from_str::<Value>(text) else { return };
        if line.get("type").and_then(Value::as_str) != Some("assistant") {
            return;
        }
        let Some(message) = line.get("message") else { return };
        let Some(usage) = message.get("usage") else { return };
        let key = [message.get("id"), line.get("requestId"), line.get("uuid")]
            .into_iter()
            .flatten()
            .find_map(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let used = claude_used(usage);
        let model = message.get("model").and_then(Value::as_str).and_then(model_named).map(|model| {
            self.models.iter().position(|known| known == model).unwrap_or_else(|| {
                self.models.push(model.to_string());
                self.models.len() - 1
            })
        });
        if key.is_empty() {
            // Nothing to tell it from another by: it stands for itself.
            self.by_message.insert(format!("line-{}", self.by_message.len()), (model, used));
        } else {
            self.by_message.insert(key, (model, used));
        }
        // What a helper said is not how the session ended.
        if line.get("isSidechain").and_then(Value::as_bool) != Some(true)
            && let Some(words) = message.get("content").and_then(last_words)
        {
            self.said = Some(words);
        }
    }

    fn done(self: Box<Self>) -> (Option<Usage>, Vec<ByModel>, Option<String>) {
        // The last place is for what no model was said for.
        let mut by_model = vec![Usage::default(); self.models.len() + 1];
        let mut all = Usage::default();
        for (model, used) in self.by_message.values() {
            all.add(*used);
            by_model[model.unwrap_or(self.models.len())].add(*used);
        }
        let models = parts_of(self.models.into_iter().map(Some).chain([None]).zip(by_model));
        (Some(all), models, self.said)
    }
}

/// What the person typed while a turn was at work, from the line that Claude Code 2.1.292 writes for it: no `user` line, but an attachment of the kind `queued_command` with the words in
/// `prompt`. Only what was typed as words (`commandMode` is `prompt`) by the person (`origin.kind` is `human`, or the line has no origin, as an older file's has none) is theirs: what a program
/// queued, such as the notice that a task has ended, has another origin.
pub(crate) fn queued_prompt(line: &Value) -> Option<String> {
    let attachment = line.get("attachment")?;
    let typed = attachment.get("type").and_then(Value::as_str) == Some("queued_command") && attachment.get("commandMode").and_then(Value::as_str) == Some("prompt");
    let by_the_person = attachment.pointer("/origin/kind").and_then(Value::as_str).is_none_or(|kind| kind == "human");
    (typed && by_the_person).then(|| crate::handoff::words_of(attachment.get("prompt").unwrap_or(&Value::Null)))
}

pub(crate) fn claude_handoff_line(line: &Value, into: &mut crate::handoff::Builder) {
    if crate::handoff::is_unsaid(line) {
        return;
    }
    let kind = line.get("type").and_then(Value::as_str).unwrap_or_default();
    let message = line.get("message").unwrap_or(&Value::Null);
    match kind {
        "user" => {
            let said = crate::handoff::words_of(message.get("content").unwrap_or(&Value::Null));
            if !said.trim().is_empty() && !crate::handoff::is_added(&said) {
                into.asked(&said);
            }
        }
        // A prompt that was typed in the middle of a turn is read as a `user` line is.
        "attachment" => {
            if let Some(said) = queued_prompt(line)
                && !said.trim().is_empty()
                && !crate::handoff::is_added(&said)
            {
                into.asked(&said);
            }
        }
        "assistant" => {
            let parts = message.get("content").and_then(Value::as_array).cloned().unwrap_or_default();
            for part in &parts {
                match part.get("type").and_then(Value::as_str) {
                    Some("text") => into.said(part.get("text").and_then(Value::as_str).unwrap_or_default()),
                    Some("tool_use") => {
                        let input = part.get("input").unwrap_or(&Value::Null);
                        match part.get("name").and_then(Value::as_str) {
                            Some("Edit" | "Write" | "MultiEdit" | "NotebookEdit") => {
                                if let Some(path) = ["file_path", "notebook_path", "path"]
                                    .iter()
                                    .find_map(|key| input.get(*key).and_then(Value::as_str))
                                {
                                    into.edited(path);
                                }
                            }
                            Some("TodoWrite") => {
                                into.planned(&crate::handoff::steps_in(input.get("todos").unwrap_or(&Value::Null)))
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::hooked_in_folder;

    fn said(report: Value) -> Verdict {
        claude(&report)
    }

    fn state(state: AgentState, message: Option<&str>) -> Verdict {
        Verdict::state(state, message.map(str::to_string))
    }

    fn events(settings: &str) -> Vec<String> {
        let value: Value = serde_json::from_str(settings).unwrap();
        value["hooks"].as_object().unwrap().keys().cloned().collect()
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-claude-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_fold_of_a_claude_file_counts_the_two_kinds_of_cache_write_apart_and_in_fresh() {
        // The shape of a message that Claude Code writes now, with the numbers made up: 1,500 written to the cache, 300 of them for five
        // minutes and 1,200 for an hour. A message with only the old single count is the same file read as it always was.
        let message = |id: &str, usage: &str| {
            format!(r#"{{"type":"assistant","message":{{"id":"{id}","model":"claude-sonnet-4-6","content":[],"usage":{usage}}}}}"#)
        };
        let mut fold = ClaudeFold::default();
        fold.line(&message("m1", r#"{"input_tokens":12,"output_tokens":250,"cache_read_input_tokens":40000,"cache_creation_input_tokens":1500,"cache_creation":{"ephemeral_5m_input_tokens":300,"ephemeral_1h_input_tokens":1200}}"#));
        fold.line(&message("m2", r#"{"input_tokens":3,"output_tokens":4,"cache_read_input_tokens":5,"cache_creation_input_tokens":60}"#));
        let (total, parts, _) = Box::new(fold).done();
        let all = Usage { fresh: 12 + 1500 + 3 + 60, out: 254, cached: 40_005, wrote_5m: 300, wrote_1h: 1200 };
        assert_eq!(total, Some(all));
        assert_eq!(parts, vec![ByModel { model: Some("claude-sonnet-4-6".into()), usage: all }]);
    }

    #[test]
    fn the_command_is_the_same_as_written_and_as_run() {
        let settings: Value = serde_json::from_str(&claude_settings()).unwrap();
        assert_eq!(settings["hooks"]["Stop"][0]["hooks"][0]["command"], run_for("claude"));
        assert_eq!(settings["hooks"].as_object().unwrap().len(), CLAUDE_EVENTS.len());
    }

    #[test]
    fn claude_at_work_is_working() {
        for event in ["UserPromptSubmit", "PreToolUse", "PostToolUse"] {
            assert_eq!(
                said(json!({"hook_event_name": event})),
                state(AgentState::Working, None),
                "{event}"
            );
        }
    }

    #[test]
    fn claude_says_what_it_was_asked_and_what_it_did() {
        assert_eq!(
            said(json!({"hook_event_name": "UserPromptSubmit", "prompt": "fix the build"})),
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                task: Some("fix the build".into()),
                ..Told::default()
            })
        );
        let did = |tool: &str, input: Value| match said(json!({
            "hook_event_name": "PostToolUse",
            "tool_name": tool,
            "tool_input": input,
        })) {
            Verdict::Say(told) => told.activity,
            other => panic!("{other:?}"),
        };
        assert_eq!(did("Bash", json!({"command": "cargo test --release\nand more"})).as_deref(), Some("Ran cargo test --release"));
        assert_eq!(did("Read", json!({"file_path": "/src/app/main.rs"})).as_deref(), Some("Read main.rs"));
        assert_eq!(did("Edit", json!({"file_path": "/src/lib.rs"})).as_deref(), Some("Edited lib.rs"));
        assert_eq!(did("Write", json!({"file_path": "notes.md"})).as_deref(), Some("Wrote notes.md"));
        assert_eq!(did("Grep", json!({"pattern": "TODO"})).as_deref(), Some("Searched for TODO"));
        assert_eq!(did("WebFetch", json!({"url": "https://docs.rs/serde/latest"})).as_deref(), Some("Fetched docs.rs"));
        assert_eq!(did("mcp__github__create_issue", json!({})).as_deref(), Some("Used github create_issue"));
        // A long command is shortened, and what has no input still says something.
        let long = did("Bash", json!({"command": "x".repeat(200)})).unwrap();
        assert_eq!(long.chars().count(), 48);
        assert_eq!(did("Bash", json!({})).as_deref(), Some("Ran a command"));
        assert_eq!(did("Task", json!({"subagent_type": "Explore", "prompt": "find it"})).as_deref(), Some("Ran the Explore subagent"));
        assert_eq!(did("Agent", json!({})).as_deref(), Some("Ran a subagent"));
        // The step is told after it was taken, not before.
        assert_eq!(
            said(json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": "ls"}})),
            state(AgentState::Working, None)
        );
    }

    #[test]
    fn claude_starting_and_stopping_a_helper_is_told_of_it_and_the_agent_is_as_it_was() {
        assert_eq!(
            said(json!({"hook_event_name": "SubagentStart", "agent_id": "agent-abc", "agent_type": "Explore"})),
            Verdict::Say(Told {
                subagent: Some(SubagentNote {
                    id: "agent-abc".into(),
                    name: Some("Explore".into()),
                    ..SubagentNote::default()
                }),
                ..Told::default()
            })
        );
        assert_eq!(
            said(json!({
                "hook_event_name": "SubagentStop",
                "agent_id": "agent-abc",
                "agent_type": "Explore",
                "last_assistant_message": "Found it in parser.rs",
            })),
            Verdict::Say(Told {
                subagent: Some(SubagentNote {
                    id: "agent-abc".into(),
                    name: Some("Explore".into()),
                    activity: Some("Found it in parser.rs".into()),
                    done: true,
                    ..SubagentNote::default()
                }),
                ..Told::default()
            })
        );
        // Without an id of a helper there is nobody to tell of. (Claude Code
        // stops some agents of its own, which no one asked for, so as well.)
        assert_eq!(said(json!({"hook_event_name": "SubagentStart", "agent_type": "Explore"})), Verdict::Nothing);
        assert_eq!(said(json!({"hook_event_name": "SubagentStop", "agent_id": "  "})), Verdict::Nothing);
    }

    #[test]
    fn what_a_helper_found_is_put_to_the_agent_as_a_prompt_and_is_no_task() {
        // As Claude Code 2.1 does it.
        let prompt = "<agent-message from=\"a5bdb53e157806d94\">\n[Subagent hand-back] The text below is the final \
            report of a subagent this session delegated to. The report follows:\n  Contents of /tmp/work: three \
            files.\n  \n  1. a.txt\n</agent-message>\n";
        assert_eq!(
            said(json!({"hook_event_name": "UserPromptSubmit", "prompt": prompt})),
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                subagent: Some(SubagentNote {
                    id: "a5bdb53e157806d94".into(),
                    activity: Some("Contents of /tmp/work: three files.".into()),
                    done: true,
                    ..SubagentNote::default()
                }),
                ..Told::default()
            })
        );
        // One without a report, or without who it is from, is no task either.
        let Verdict::Say(bare) = said(json!({"hook_event_name": "UserPromptSubmit", "prompt": "<agent-message>\nhi"})) else {
            panic!("it says");
        };
        assert_eq!((bare.task, bare.state), (None, Some(AgentState::Working)));
        assert_eq!(bare.subagent.map(|note| (note.id, note.activity)), Some((String::new(), None)));
        // What the user types is a task, whatever it looks like.
        let Verdict::Say(typed) = said(json!({"hook_event_name": "UserPromptSubmit", "prompt": "what is <agent-message> in html"}))
        else {
            panic!("it says");
        };
        assert_eq!(typed.task.as_deref(), Some("what is <agent-message> in html"));
        assert_eq!(typed.subagent, None);
    }

    #[test]
    fn a_tool_that_a_helper_used_is_a_step_of_the_helper_and_not_of_the_agent() {
        let told = said(json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "Read",
            "tool_input": {"file_path": "/src/main.rs"},
            "agent_id": "agent-abc",
            "agent_type": "Explore",
        }));
        assert_eq!(
            told,
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                subagent: Some(SubagentNote {
                    id: "agent-abc".into(),
                    name: Some("Explore".into()),
                    activity: Some("Read main.rs".into()),
                    ..SubagentNote::default()
                }),
                ..Told::default()
            })
        );
        // Before the tool is done, nothing is said of what it was.
        let Verdict::Say(before) = said(json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "Read",
            "agent_id": "agent-abc",
        })) else {
            panic!("it says");
        };
        assert_eq!(before.activity, None);
        assert_eq!(before.subagent.unwrap().activity, None);
        // The agent's own are the agent's, as ever.
        let Verdict::Say(own) = said(json!({"hook_event_name": "PostToolUse", "tool_name": "Read", "tool_input": {"file_path": "x.rs"}}))
        else {
            panic!("it says");
        };
        assert_eq!((own.activity.as_deref(), own.subagent), (Some("Read x.rs"), None));
    }

    #[test]
    fn claude_asking_is_waiting_with_its_words() {
        assert_eq!(
            said(json!({
                "hook_event_name": "Notification",
                "notification_type": "permission_prompt",
                "message": "Claude needs your permission to use Bash",
            })),
            state(AgentState::Waiting, Some("Claude needs your permission to use Bash"))
        );
        // An older Claude has no type: any notification is it asking.
        assert_eq!(
            said(json!({"hook_event_name": "Notification", "message": "Claude is waiting"})),
            state(AgentState::Waiting, Some("Claude is waiting"))
        );
        // It is told as the dialog is about to be shown, with what the tool is given.
        for (input, said_so) in [
            (json!({"command": "cargo test --workspace\nrm x"}), "Wants to run cargo test --workspace"),
            (json!({}), "Wants to run a command"),
        ] {
            assert_eq!(
                said(json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": input})),
                state(AgentState::Waiting, Some(said_so))
            );
        }
        for (tool, input, said_so) in [
            ("Edit", json!({"file_path": "/work/src/main.rs"}), "Wants to edit main.rs"),
            ("Write", json!({"file_path": "/work/notes.md"}), "Wants to write notes.md"),
            ("Read", json!({"file_path": "/etc/hosts"}), "Wants to read hosts"),
            ("WebFetch", json!({"url": "https://docs.rs/serde/latest"}), "Wants to fetch docs.rs"),
            ("WebSearch", json!({"query": "x"}), "Wants to search the web"),
            ("mcp__fs__read", json!({}), "Wants to use fs read"),
            // A tool without what it is given says what it is.
            ("Edit", json!({}), "Wants to use Edit"),
        ] {
            assert_eq!(
                said(json!({"hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input})),
                state(AgentState::Waiting, Some(said_so)),
                "{tool}"
            );
        }
        assert_eq!(
            said(json!({"hook_event_name": "PermissionRequest"})),
            state(AgentState::Waiting, Some("Wants a permission"))
        );
        // A reminder after the turn, and a login, are not asking.
        for kind in ["idle_prompt", "auth_success"] {
            assert_eq!(
                said(json!({"hook_event_name": "Notification", "notification_type": kind})),
                Verdict::Nothing
            );
        }
    }

    #[test]
    fn claude_s_notice_that_it_needs_a_permission_is_known_by_its_words_and_no_other_words_are_it() {
        // The `Notification` of Claude Code 2.1.295 (the real check C107), and the older one that names the tool.
        assert!(is_permission_notice("Claude needs your permission"));
        assert!(is_permission_notice("  Claude needs your permission to use Bash "));
        // What says what is asked is more than the notice, and words that only begin like it are not it.
        for words in ["", "Wants to run touch x", "Claude is waiting", "Claude needs your permissions", "Claude needs your permission: rm x", "Allow Bash(git push)?"] {
            assert!(!is_permission_notice(words), "{words}");
        }
        // The parser itself keeps no state: the notice is told as it is, and the server decides what a pane keeps of it.
        assert_eq!(
            said(json!({"hook_event_name": "Notification", "notification_type": "permission_prompt", "message": "Claude needs your permission"})),
            state(AgentState::Waiting, Some("Claude needs your permission"))
        );
    }

    #[test]
    fn claude_stopping_is_done_or_failed() {
        assert_eq!(
            said(json!({"hook_event_name": "Stop", "stop_hook_active": false})),
            state(AgentState::Done, None)
        );
        assert_eq!(
            said(json!({"hook_event_name": "Stop", "last_assistant_message": "All green."})),
            state(AgentState::Done, Some("All green."))
        );
        assert_eq!(
            said(json!({"hook_event_name": "StopFailure", "error": "rate limit"})),
            state(AgentState::Error, Some("rate limit"))
        );
        assert_eq!(
            said(json!({"hook_event_name": "StopFailure"})),
            state(AgentState::Error, None)
        );
    }

    #[test]
    fn a_turn_that_ended_on_an_api_error_says_what_the_conversation_says_of_it() {
        // What Claude Code 2.1.78 sends for `StopFailure`: the text of the conversation, more of it, and the kind in the program's own word.
        let sent = json!({
            "hook_event_name": "StopFailure",
            "error": "rate_limit",
            "error_details": "429 Too Many Requests",
            "last_assistant_message": "API Error: Rate limit reached",
        });
        assert_eq!(said(sent.clone()), state(AgentState::Error, Some("API Error: Rate limit reached")));
        // Without the text, its details; without them, the kind.
        let mut less = sent.clone();
        less.as_object_mut().unwrap().remove("last_assistant_message");
        assert_eq!(said(less.clone()), state(AgentState::Error, Some("429 Too Many Requests")));
        less.as_object_mut().unwrap().remove("error_details");
        assert_eq!(said(less), state(AgentState::Error, Some("rate_limit")));
    }

    #[test]
    fn a_tool_that_failed_keeps_the_pane_at_work_and_one_that_was_aborted_does_not() {
        // `PostToolUseFailure` (from 2.1.27) says what the tool was, as `PostToolUse` does: the agent goes on after a failure.
        let failed = |interrupt: bool| {
            said(json!({
                "hook_event_name": "PostToolUseFailure",
                "tool_name": "Bash",
                "tool_input": {"command": "cargo test"},
                "error": "Exit code 101",
                "is_interrupt": interrupt,
            }))
        };
        assert_eq!(
            failed(false),
            Verdict::Say(Told { state: Some(AgentState::Working), activity: Some("Ran cargo test".into()), ..Told::default() })
        );
        // An abort is no sign of work, and the turn that it ended has no `Stop`: nothing is said, and the pane is not kept at work for it.
        assert_eq!(failed(true), Verdict::Nothing);
        // A failure that says nothing of an abort is a failure.
        assert_eq!(said(json!({"hook_event_name": "PostToolUseFailure"})), state(AgentState::Working, None));
    }

    #[test]
    fn the_escape_of_a_person_in_the_programs_own_screen_ends_the_turn_that_has_no_stop() {
        // What a real Claude Code 2.1.337 sent on 2026-12-08 when Escape was pressed in the middle of a streaming answer: ONE `Interrupt` report and no `Stop` for that turn, so the pane
        // that was at work stayed at work until the next prompt's `Stop`. It is told as Codex's card tells its own `Interrupt`: the turn is over.
        let real = json!({
            "prompt_id": "78e5c872-abc8-4ac7-816d-f567e3bb7b3e",
            "permission_mode": "default",
            "effort": {"level": "max"},
            "hook_event_name": "Interrupt",
            "source": "user",
            "reason": "stop",
            "via": "terminal",
        });
        assert_eq!(said(real), state(AgentState::Done, Some("Interrupted")));
        // Whoever interrupted it (the person, the system, another session) no `Stop` follows, so what `source` says is not read.
        for source in [Some("user"), Some("system"), Some("another_session"), Some(""), None] {
            let mut report = json!({"hook_event_name": "Interrupt", "reason": "stop"});
            if let Some(source) = source {
                report["source"] = json!(source);
            }
            assert_eq!(said(report), state(AgentState::Done, Some("Interrupted")), "source {source:?}");
        }
        // An abort of one tool is still no sign of work and says nothing (`is_interrupt`): it is the `Interrupt` after it that ends the turn.
        assert_eq!(said(json!({"hook_event_name": "PostToolUseFailure", "tool_name": "Bash", "is_interrupt": true})), Verdict::Nothing);
    }

    #[test]
    fn the_context_being_made_smaller_is_work_and_its_hook_prints_nothing() {
        let compacting = json!({"hook_event_name": "PreCompact", "trigger": "auto", "custom_instructions": null});
        assert_eq!(
            said(compacting.clone()),
            Verdict::Say(Told { state: Some(AgentState::Working), activity: Some("Compacting the conversation".into()), ..Told::default() })
        );
        // A helper's own compaction is its business, not the agent's.
        assert_eq!(said(json!({"hook_event_name": "PreCompact", "trigger": "auto", "agent_id": "a1"})), Verdict::Nothing);
        // What a `PreCompact` hook prints is taken by Claude Code as the instructions for the summary of the compaction: Cursio's hook
        // prints nothing for it, whatever the hint (it answers `SessionStart` only).
        assert_eq!(HOOKS.session_start_reply(&compacting, "a hint"), None);
        assert_eq!(HOOKS.reply_of(Some(&compacting)), None);
    }

    #[test]
    fn a_refusal_of_auto_mode_is_not_taken_up_because_no_state_fits_it() {
        // The agent that was refused is at work still and nothing is wanted of the person (`Waiting` would say that a question stands), and
        // it did not do a step (`activity` names what it did). The turn that a refusal ends comes as `Stop`. So the event says nothing, and
        // it is not among those that go in, for any version.
        let refused = json!({"hook_event_name": "PermissionDenied", "tool_name": "Bash", "tool_input": {"command": "rm -rf build"}, "reason": "[Irreversible Local Destruction]"});
        assert_eq!(said(refused), Verdict::Nothing);
        for version in [None, Some("2.1.89"), Some("9.9.9")] {
            assert!(!claude_events_for(version).contains(&"PermissionDenied"), "{version:?}");
        }
    }

    #[test]
    fn claude_sessions_clear_the_word() {
        assert_eq!(said(json!({"hook_event_name": "SessionEnd"})), Verdict::Clear);
        assert_eq!(
            said(json!({"hook_event_name": "SessionStart", "source": "startup"})),
            Verdict::Clear
        );
        assert_eq!(
            said(json!({"hook_event_name": "SessionStart", "source": "compact"})),
            Verdict::Nothing
        );
    }

    #[test]
    fn what_an_agent_has_of_cursio_hooks_is_told_without_changing_anything() {
        let dir = folder("claude");
        let path = dir.join("settings.json");
        assert_eq!(hooked_in_folder("claude", &dir.join("nowhere")).0, Hooked::NotHere);
        assert_eq!(hooked_in_folder("claude", &dir).0, Hooked::No, "a folder and no file");
        let (text, _) = claude_add(None).unwrap().unwrap();
        std::fs::write(&path, &text).unwrap();
        assert_eq!(hooked_in_folder("claude", &dir).0, Hooked::Yes);
        let mut value: Value = serde_json::from_str(&text).unwrap();
        value["hooks"].as_object_mut().unwrap().shift_remove("Notification");
        std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();
        assert_eq!(hooked_in_folder("claude", &dir).0, Hooked::Partly(CLAUDE_EVENTS.len() - 1, CLAUDE_EVENTS.len()));
        std::fs::write(&path, r#"{"model": "opus"}"#).unwrap();
        assert_eq!(hooked_in_folder("claude", &dir).0, Hooked::No);
        std::fs::write(&path, "{ not json").unwrap();
        let (state, place) = hooked_in_folder("claude", &dir);
        assert!(matches!(&state, Hooked::Unreadable(problem) if problem.contains("not valid JSON")), "{state:?}");
        assert!(place.ends_with("settings.json"));
        // Looking left it as it was.
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hooks_are_added_to_settings_that_have_none() {
        let (text, added) = claude_add(None).unwrap().unwrap();
        assert_eq!(added, CLAUDE_EVENTS);
        assert_eq!(events(&text), CLAUDE_EVENTS);
        assert!(text.ends_with("}\n"));
        // What it says is what `cursio hooks` prints.
        let printed: Value = serde_json::from_str(&claude_settings()).unwrap();
        let written: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(printed, written);
        // An empty file is the same as none.
        assert_eq!(claude_add(Some("  \n")).unwrap().unwrap().1, CLAUDE_EVENTS);
    }

    #[test]
    fn what_was_there_stays_where_it_was() {
        let before = r#"{
  "model": "opus",
  "permissions": { "allow": ["Bash(ls)"], "deny": [] },
  "hooks": {
    "Stop": [{ "hooks": [{ "type": "command", "command": "say done" }] }],
    "PreCompact": [{ "hooks": [{ "type": "command", "command": "echo compacting" }] }],
    "PostCompact": [{ "hooks": [{ "type": "command", "command": "echo compacted" }] }]
  },
  "env": { "A": "1" }
}"#;
        let (text, added) = claude_add(Some(before)).unwrap().unwrap();
        assert_eq!(added, CLAUDE_EVENTS);
        let value: Value = serde_json::from_str(&text).unwrap();
        // The order of the keys is the order they had.
        let keys: Vec<&String> = value.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["model", "permissions", "hooks", "env"]);
        let hooks = value["hooks"].as_object().unwrap();
        let order: Vec<&String> = hooks.keys().collect();
        assert_eq!(&order[..3], ["Stop", "PreCompact", "PostCompact"]);
        assert_eq!(value["permissions"]["allow"][0], "Bash(ls)");
        assert_eq!(value["env"]["A"], "1");
        // The user's own hook for the same event is still first, with Cursio's beside it (`PreCompact` is one of its events since the
        // hook of a compaction was added: the user's own there is not taken for it).
        assert_eq!(value["hooks"]["Stop"][0]["hooks"][0]["command"], "say done");
        assert_eq!(value["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(value["hooks"]["PreCompact"][0]["hooks"][0]["command"], "echo compacting");
        assert_eq!(value["hooks"]["PreCompact"].as_array().unwrap().len(), 2);
        // An event that Cursio does not take is as the user left it.
        assert_eq!(value["hooks"]["PostCompact"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn hooks_are_not_added_twice() {
        let (text, _) = claude_add(None).unwrap().unwrap();
        assert_eq!(claude_add(Some(&text)).unwrap(), None);
        // Some are there: the rest are added.
        let mut value: Value = serde_json::from_str(&text).unwrap();
        value["hooks"].as_object_mut().unwrap().shift_remove("Notification");
        let partial = serde_json::to_string(&value).unwrap();
        let (_, added) = claude_add(Some(&partial)).unwrap().unwrap();
        assert_eq!(added, ["Notification"]);
        assert_eq!(claude_has(Some(&partial)).unwrap().len(), CLAUDE_EVENTS.len() - 1);
        assert_eq!(claude_has(Some(&text)).unwrap(), CLAUDE_EVENTS);
        assert_eq!(claude_has(None).unwrap(), Vec::<&str>::new());
    }

    /// The events that `claude_events_for` adds to the ones that every version takes.
    fn later_than_all(version: Option<&str>) -> Vec<&'static str> {
        claude_events_for(version)[CLAUDE_EVENTS.len()..].to_vec()
    }

    #[test]
    fn an_event_goes_in_only_for_a_claude_code_that_is_read_and_knows_it() {
        // A Claude Code of 2.1.322 takes the first two later events with the ones every version takes (twelve; the third, `Interrupt`, is 2.1.335's and has its own test), one in between the first of them (eleven), an old
        // one and one that is not read only the ones that every version takes (ten).
        assert_eq!(claude_events_for(Some("2.1.322")).len(), CLAUDE_EVENTS.len() + 2);
        assert_eq!(later_than_all(Some("2.1.322")), ["PostToolUseFailure", "StopFailure"]);
        assert_eq!(claude_events_for(Some("2.1.50")).len(), CLAUDE_EVENTS.len() + 1);
        assert_eq!(later_than_all(Some("2.1.50")), ["PostToolUseFailure"]);
        for old in [Some("2.0.45"), Some("2.1.26"), None] {
            assert_eq!(claude_events_for(old), CLAUDE_EVENTS, "{old:?}");
        }
        // Both sides of each first version; a number is a number (100 is more than 78, and 10 more than 1).
        for (version, event, goes) in [
            ("2.1.26", "PostToolUseFailure", false),
            ("2.1.27", "PostToolUseFailure", true),
            ("2.1.77", "StopFailure", false),
            ("2.1.78", "StopFailure", true),
            ("v2.1.78", "StopFailure", true),
            ("2.1.100", "StopFailure", true),
            ("2.10.0", "StopFailure", true),
            ("3.0.0", "PostToolUseFailure", true),
            ("1.0.128", "PostToolUseFailure", false),
            // A pre-release is below its own release.
            ("2.1.78-beta.1", "StopFailure", false),
        ] {
            assert_eq!(claude_events_for(Some(version)).contains(&event), goes, "{event} for {version}");
        }
        // What is not a version has reached nothing.
        for junk in ["", "latest", "claude", "2.x", "v", "2.1.", "1e9", "Claude Code 2.1.322", "999999999999999999999.0.0"] {
            assert_eq!(claude_events_for(Some(junk)), CLAUDE_EVENTS, "{junk:?}");
        }
        // The first versions are themselves readable, or a mistake in one would shut a later event out for everyone.
        for (event, first) in CLAUDE_LATER_EVENTS {
            assert!(crate::update_version::from_tag(first).is_some(), "{event}: {first}");
            assert!(!CLAUDE_EVENTS.contains(&event), "{event} is in both lists");
        }
    }

    #[test]
    fn the_interrupt_event_is_written_only_for_a_claude_code_that_sends_it_and_is_taken_out_with_the_rest() {
        // `Interrupt` came with 2.1.335 (a real 2.1.337 sent it). Before 2.1.101 one event name that Claude Code does not know voids the whole settings file, so a version below the first,
        // one that is not read and what is not a version are never given it.
        for (version, goes) in [
            ("2.1.334", false),
            ("2.1.335", true),
            ("2.1.337", true),
            ("v2.1.335", true),
            ("2.10.0", true),
            ("3.0.0", true),
            ("2.1.335-beta.1", false),
            ("2.1.322", false),
            ("2.0.45", false),
            ("1.0.128", false),
        ] {
            assert_eq!(claude_events_for(Some(version)).contains(&"Interrupt"), goes, "{version}");
        }
        for unread in [None, Some(""), Some("latest"), Some("2.x"), Some("Claude Code 2.1.337")] {
            assert!(!claude_events_for(unread).contains(&"Interrupt"), "{unread:?}");
        }
        assert_eq!(later_than_all(Some("2.1.337")), ["PostToolUseFailure", "StopFailure", "Interrupt"]);
        // Written for such a Claude Code, found and counted whole by the page and `cursio hooks status`, short in the settings that an install for the one before it left, and taken out with the others.
        let dir = folder("interrupt");
        let path = dir.join("settings.json");
        let (said, problem) = claude_command_at_for(&path, "install", false, Some("2.1.322"));
        assert!(problem.is_none() && said[0].contains("added"), "{said:?} {problem:?}");
        let all = CLAUDE_EVENTS.len();
        assert_eq!(claude_standing(&dir, Some("2.1.322")).0, Hooked::Yes);
        assert_eq!(claude_standing(&dir, Some("2.1.337")).0, Hooked::Partly(all + 2, all + 3));
        let (said, problem) = claude_command_at_for(&path, "install", false, Some("2.1.337"));
        assert!(problem.is_none() && said[0].contains("added"), "{said:?} {problem:?}");
        let after = events(&std::fs::read_to_string(&path).unwrap());
        assert_eq!(after.len(), all + 3);
        assert_eq!(&after[all..], ["PostToolUseFailure", "StopFailure", "Interrupt"]);
        assert_eq!(claude_standing(&dir, Some("2.1.337")).0, Hooked::Yes);
        let (took, problem) = claude_command_at_for(&path, "uninstall", false, Some("2.0.45"));
        assert!(problem.is_none() && took[0].contains("took"), "{took:?} {problem:?}");
        assert!(!path.exists() || std::fs::read_to_string(&path).unwrap().trim() == "{}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_version_comes_out_of_the_line_that_the_program_prints_as_the_update_pass_reads_it() {
        // The reader of the Agents page and of the update pass (`installed_in`), and what the rule makes of what it reads.
        for (printed, later) in [
            ("2.1.337 (Claude Code)", 3),
            ("2.1.322 (Claude Code)", 2),
            ("2.1.50 (Claude Code)", 1),
            ("2.0.45 (Claude Code)", 0),
            ("Claude Code", 0),
            ("error: unknown option '--version'", 0),
            ("", 0),
        ] {
            let version = crate::update_check::agents::installed_in(printed);
            assert_eq!(claude_events_for(version.as_deref()).len(), CLAUDE_EVENTS.len() + later, "{printed:?}");
        }
    }

    #[test]
    fn an_old_claude_code_is_never_given_a_key_that_it_refuses() {
        // Claude Code before 2.1.101 ignores the whole settings file for a hook event name that it does not know: what is written for it
        // has the events that every version takes, and no other key, for an old version and for one that is not read alike.
        let keys = |version: Option<&str>| events(&claude_add_for(None, version).unwrap().unwrap().0);
        for old in [Some("2.0.45"), Some("2.1.26"), Some("not a version"), None] {
            assert_eq!(keys(old), CLAUDE_EVENTS, "{old:?}");
        }
        assert_eq!(keys(Some("2.1.322")).len(), CLAUDE_EVENTS.len() + 2);
        // The same through the command that a person gives: the file that is written is the one that the rule says.
        let dir = folder("old-claude");
        let path = dir.join("settings.json");
        let (said, problem) = claude_command_at_for(&path, "install", false, Some("2.0.45"));
        assert!(problem.is_none() && said[0].contains("added"), "{said:?} {problem:?}");
        assert_eq!(events(&std::fs::read_to_string(&path).unwrap()), CLAUDE_EVENTS);
        // Run again for a Claude Code that has since been brought up to date, it adds what that one takes and nothing else.
        let (said, problem) = claude_command_at_for(&path, "install", false, Some("2.1.322"));
        assert!(problem.is_none() && said[0].contains("added"), "{said:?} {problem:?}");
        let after = events(&std::fs::read_to_string(&path).unwrap());
        assert_eq!(after.len(), CLAUDE_EVENTS.len() + 2);
        assert_eq!(&after[CLAUDE_EVENTS.len()..], ["PostToolUseFailure", "StopFailure"]);
        // Taking them out takes every one, whichever version is said.
        let (took, problem) = claude_command_at_for(&path, "uninstall", false, Some("2.0.45"));
        assert!(problem.is_none() && took[0].contains("took"), "{took:?} {problem:?}");
        assert!(!path.exists() || std::fs::read_to_string(&path).unwrap().trim() == "{}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hooks_that_an_older_install_left_short_of_what_this_claude_code_takes_are_told_as_partly() {
        let dir = folder("short");
        let path = dir.join("settings.json");
        let all = CLAUDE_EVENTS.len();
        // What an install wrote when there was none of the later events, or on a Claude Code that was old then.
        let (every_version, _) = claude_add_for(None, None).unwrap().unwrap();
        std::fs::write(&path, &every_version).unwrap();
        assert_eq!(claude_standing(&dir, None).0, Hooked::Yes);
        assert_eq!(claude_standing(&dir, Some("2.0.45")).0, Hooked::Yes);
        assert_eq!(claude_standing(&dir, Some("2.1.50")).0, Hooked::Partly(all, all + 1));
        assert_eq!(claude_standing(&dir, Some("2.1.322")).0, Hooked::Partly(all, all + 2));
        // `cursio hooks status claude` counts the same, and says what adds the rest.
        let (said, _) = claude_command_at_for(&path, "status", false, Some("2.1.322"));
        assert!(said[0].contains("only some hooks") && said[0].contains("`cursio hooks install claude` adds the rest"), "{said:?}");
        let (said, _) = claude_command_at_for(&path, "status", false, None);
        assert!(said[0].contains("installed in"), "{said:?}");
        // Brought up to date by the person's command, it is whole; and the later events that are there count for nothing to an older one.
        let (new, _) = claude_add_for(Some(&every_version), Some("2.1.322")).unwrap().unwrap();
        std::fs::write(&path, &new).unwrap();
        assert_eq!(claude_standing(&dir, Some("2.1.322")).0, Hooked::Yes);
        assert_eq!(claude_standing(&dir, None).0, Hooked::Yes);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_window_puts_in_a_folder_is_what_the_page_counts_whole_there() {
        // The switch of Settings, Agents and the first screen put the hooks in a folder that they name (`install_or_remove_in`), and the page
        // reads them there again (`is_installed_in`): both go by the version that the last look found, so that a Claude Code that is new is
        // not left half set up by its own Set up (a switch that did nothing, as the person sees it).
        let hooks = ClaudeHooks;
        for (look, later) in [(None, 0), (Some("2.0.45"), 0), (Some("2.1.50"), 1), (Some("2.1.322"), 2), (Some("2.1.337"), 3)] {
            let dir = folder("window");
            looked_at_in_tests(look);
            let (said, problem) = hooks.install_or_remove_in(&dir, "install", false, true);
            assert!(problem.is_none(), "{look:?}: {said:?} {problem:?}");
            let written = events(&std::fs::read_to_string(dir.join("settings.json")).unwrap());
            assert_eq!(written.len(), CLAUDE_EVENTS.len() + later, "{look:?}");
            assert_eq!(hooks.is_installed_in(&dir).0, Hooked::Yes, "{look:?}");
            let (said, _) = hooks.install_or_remove_in(&dir, "status", false, true);
            assert!(said[0].contains("installed in"), "{look:?}: {said:?}");
            let _ = std::fs::remove_dir_all(&dir);
        }
        // What an older Cursio put in, for a page that has since found a newer Claude Code: part of it, and the window's Set up brings it up to date.
        let dir = folder("window-older");
        let all = CLAUDE_EVENTS.len();
        looked_at_in_tests(None);
        hooks.install_or_remove_in(&dir, "install", false, true);
        looked_at_in_tests(Some("2.1.322"));
        assert_eq!(hooks.is_installed_in(&dir).0, Hooked::Partly(all, all + 2));
        let (said, problem) = hooks.install_or_remove_in(&dir, "install", false, true);
        assert!(problem.is_none() && said[0].contains("added"), "{said:?} {problem:?}");
        assert_eq!(hooks.is_installed_in(&dir).0, Hooked::Yes);
        // Taking them out takes all of them, whichever Claude Code the look found.
        looked_at_in_tests(Some("2.0.45"));
        let (took, problem) = hooks.install_or_remove_in(&dir, "uninstall", false, true);
        assert!(problem.is_none() && took[0].contains("took"), "{took:?} {problem:?}");
        assert_eq!(hooks.is_installed_in(&dir).0, Hooked::No);
        looked_at_in_tests(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_version_that_the_last_look_found_is_read_out_of_the_file_without_a_program() {
        let book = |agents: Value| serde_json::to_vec(&json!({"answered": 1, "agents": agents})).unwrap();
        let claude = json!([{"key": "codex", "installed": "0.164.0", "newest": "0.165.0"}, {"key": "claude", "installed": "2.1.322", "newest": "2.1.330"}]);
        assert_eq!(version_in_looks(&book(claude)).as_deref(), Some("2.1.322"));
        // No look at Claude Code, one that named no version, no list, a file that is none of ours: no version, and the events that every version takes.
        assert_eq!(version_in_looks(&book(json!([{"key": "codex", "installed": "0.164.0"}]))), None);
        assert_eq!(version_in_looks(&book(json!([{"key": "claude", "installed": ""}]))), None);
        assert_eq!(version_in_looks(b"{}"), None);
        assert_eq!(version_in_looks(b"{ not json"), None);
        assert_eq!(version_in_looks(b""), None);
    }

    #[test]
    fn settings_that_cannot_be_understood_are_not_touched() {
        assert!(claude_add(Some("{ not json")).unwrap_err().contains("not valid JSON"));
        assert!(claude_add(Some("[1, 2]")).unwrap_err().contains("not a JSON object"));
        assert!(claude_add(Some(r#"{"hooks": 3}"#)).unwrap_err().contains("not an object"));
        assert!(claude_add(Some(r#"{"hooks": {"Stop": {}}}"#)).unwrap_err().contains("not a list"));
        assert!(claude_remove(Some("{ not json")).is_err());
    }

    #[test]
    fn taking_the_hooks_out_leaves_the_rest() {
        let before = r#"{
  "model": "opus",
  "hooks": {
    "Stop": [{ "hooks": [{ "type": "command", "command": "say done" }] }]
  }
}"#;
        let (added, _) = claude_add(Some(before)).unwrap().unwrap();
        let (removed, events) = claude_remove(Some(&added)).unwrap().unwrap();
        assert_eq!(events.len(), CLAUDE_EVENTS.len());
        let value: Value = serde_json::from_str(&removed).unwrap();
        let original: Value = serde_json::from_str(before).unwrap();
        // As if it had never been: the user's hook, and the key order.
        assert_eq!(value, original);
        // Nothing more to take out.
        assert_eq!(claude_remove(Some(&removed)).unwrap(), None);

        // From a file that was only Cursio's, the hooks go and so does the key.
        let (only, _) = claude_add(None).unwrap().unwrap();
        let (empty, _) = claude_remove(Some(&only)).unwrap().unwrap();
        assert_eq!(serde_json::from_str::<Value>(&empty).unwrap(), json!({}));

        // A hook of the user's beside Cursio's in one entry stays.
        let mixed = json!({"hooks": {"Stop": [{"hooks": [
            {"type": "command", "command": "say done"},
            {"type": "command", "command": RUN_CLAUDE},
        ]}]}})
        .to_string();
        let (left, _) = claude_remove(Some(&mixed)).unwrap().unwrap();
        let value: Value = serde_json::from_str(&left).unwrap();
        assert_eq!(value["hooks"]["Stop"][0]["hooks"].as_array().unwrap().len(), 1);
        assert_eq!(value["hooks"]["Stop"][0]["hooks"][0]["command"], "say done");
        // Settings with no hooks at all: nothing to do.
        assert_eq!(claude_remove(Some(r#"{"model": "x"}"#)).unwrap(), None);
        assert_eq!(claude_remove(None).unwrap(), None);
    }
}
