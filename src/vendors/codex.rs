//! Vendor specification for Codex.

use super::{CallReview, FailureCause, McpCliSetup, McpConfigShape, Review, SaidFailure, SessionFold, StoppedTurn, VendorAcpQuirks, VendorHooks, VendorId, VendorSessionStore, VendorSpec};
use super::settings_sheet::{FileFormat, KeyKind, Pick, Rule, RuleBase, SettingKey, SettingsFile, Skip, folder_file, project_file, word};
use super::SettingsSheet;
use super::draft_frame::{DraftFrame, Edge, Placeholder};
use crate::codex_hooks;
use crate::hooks::{Told, Verdict, run_for, text};
use crate::install::{
    ADDED, HAS, HAS_NONE, Hooked, TOOK, agent_folder, change_keeping_first, ours, read_for_status, shown,
};
use crate::sessions::{ByModel, Homes, Past, Reach, Usage, add_part, codex as codex_store, count, model_named, parts_of};
use crate::wire::AgentState;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub struct CodexHooks;
pub static HOOKS: CodexHooks = CodexHooks;

pub struct CodexSessions;
pub static SESSIONS: CodexSessions = CodexSessions;

pub struct CodexQuirks;
pub static ACP_QUIRKS: CodexQuirks = CodexQuirks;

use super::effort_look::{EffortLook, Handle, Show};
/// What Codex keeps of the seven kinds of the Customize view and where (`customize.rs`). Skills: its own document (`codex_skills.txt`: `.agents/skills`
/// from the working folder up to the repository root and in the home folder) and the `~/.codex/skills` that Cursio has always read; rules: the agent
/// sheet's files; commands are its custom prompts. Its custom agents are TOML files, one agent each, in `agents` of its folder and in `.codex/agents` of a project (the page of its
/// subagents, read on 2026-12-05); its plugins are named in its documents and `--help`, with no folder that was read.
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, HOOKS_NESTED, MD, Place, Shape, Spot, TOML};
    Customize {
        skills: Cell::Has(Place::of(&[Spot::slash(Base::Agent, "skills", Shape::SkillDirs), Spot::slash(Base::Project, ".codex/skills", Shape::SkillDirs)]).shared()),
        servers: Cell::Has(Place::FROM_CARD),
        rules: Cell::Has(
            Place::of(&[
                Spot::new(Base::Agent, "AGENTS.override.md", Shape::File),
                Spot::new(Base::Agent, "AGENTS.md", Shape::File),
                Spot::new(Base::Project, "AGENTS.override.md", Shape::File),
            ])
            .shared(),
        ),
        commands: Cell::Has(Place::of(&[Spot::new(Base::Agent, "prompts", MD)])),
        hooks: Cell::Has(Place::of(&[Spot::new(Base::Agent, "hooks.json", HOOKS_NESTED)])),
        // The agent is called by the `name` in its file, which the page calls the source of truth, and the file's own name is only a convention (`customize::toml_agent`).
        subagents: Cell::Has(Place::of(&[Spot::new(Base::Agent, "agents", TOML), Spot::new(Base::Project, ".codex/agents", TOML)])),
        plugins: Cell::Unknown,
        unread: &[],
    }
};

/// What Codex's own screen takes where Settings reaches it too (`own_screen`): `codex logout`, and its adapter advertises `/logout` and `/mcp`; `/plugins` and `/hooks` are the screen's.
const OWN_SCREEN: super::own_screen::OwnScreen = super::own_screen::OwnScreen {
    sign_out: super::own_screen::SignOut::Acp { line: "codex logout" },
    servers: super::own_screen::Way::Thread("/mcp"),
    plugins: super::own_screen::Way::Screen("/plugins"),
    rules: super::own_screen::Way::Unknown,
    hooks: super::own_screen::Way::Screen("/hooks"),
    allowed: super::own_screen::Way::Unknown,
    tasks: super::own_screen::Way::Screen("/ps"),
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Codex,
    key: "codex",
    display_name: "Codex",
    chip_label: "Codex",
    tui_binary: "codex",
    binaries: &["codex", "codex-acp"],
    aliases: &[],
    // Pinned to the adapter whose frame was read from the real Codex on 2026-11-29 (`fixtures/codex.json`); a version moves by a commit that brings its frame (`docs/RELEASE.md`).
    // Its `initialize` has one session capability more since 2.6.0, `title`, which nothing here reads (a title that an agent sends is read from its `session_info_update`).
    default_acp_command: Some("npx -y @agentclientprotocol/codex-acp@2.13.0"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some(""),
    config_env_var: Some("CODEX_HOME"),
    config_env_vars: &["CODEX_HOME"],
    default_home_rel: ".codex",
    keeps_local_session_files: true,
    link_keeps_address: true,
    elicit_other_suffix: Some("_note"),
    logo: "cursio/logo-codex.svg",
    mcp_config_rel: Some("config.toml"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(McpConfigShape::CodexToml),
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    mcp_cli_setup: Some(McpCliSetup {
        add_prefix: &["mcp", "add", "cursio", "--"],
        remove_args: &["mcp", "remove", "cursio"],
        deferred_description: false,
    }),
    mcp_project_discovery_rels: &[".codex/config.toml"],
    mcp_home_discovery_rels: &[".codex/config.toml"],
    mcp_has_embedded_projects_table: false,
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: true,
    prompt_folders: &[("prompts", false)],
    hooks: Some(&HOOKS),
    sessions: Some(&SESSIONS),
    acp_quirks: &ACP_QUIRKS,
    asked_sessions: None,
    mark: super::VendorMark {
        ink: super::MarkInk::Gradient(&[0xB6B1FA, 0x7089F7, 0x3731F5]),
        source: "the cloud of ChatGPT.app's icon-codex-dark-color.png and icon-codex-light.png (the same in both): the mean colour of its pixels at 10 %, 50 % and 90 % of its height",
    },
    settings_sheet: Some(&SHEET),
    // Codex: violet, taken from the lilac end of the cloud of its mark; waves, as a cloud has them. It names no word of its own for its top level.
    effort_look: EffortLook {
        word: None,
        show: Show::Wave,
        handle: Handle::Disc,
    },
    power: POWER,
    // The latest release of openai/codex is a tag such as `rust-v0.164.0` (asked for on 2026-10-25); `update_version::from_tag` reads it.
    update_feed: super::update_feed::Feed::GithubTag("openai/codex"),
    // Named by Codex's own `--help` (the task build34_update_notices_agents, looked at on 2026-10-25: help text only, nothing was run).
    update_line: Some("codex update"),
    update_major: None,
    // Its preset `read-only` still ASKS before an edit or a command (it does not refuse them), so a side of Codex is held by the refusal of every ask.
    side: Some(super::side::SideWay {
        setting: "mode",
        value: "read-only",
        held: super::side::Held::AsksFirst,
        words: "Codex can read files, but asks before edits or commands",
        source: "chat_options.rs, fixtures::codex (and fixtures::codex_new, adapter 2.2.2: \"Requires approval to edit files and access the internet.\")",
        at_work: super::side::AT_WORK_NOT_SEEN,
        flags: super::side::NO_FLAGS,
        answers_itself: false,
        seeded: false,
        caveat: Some("its read-only preset asks before it changes anything instead of refusing, so a side of it is held by the refusal of every ask"),
    }),
    // The Sessions panel already goes back to a Codex session through the adapter (`thread/resume`; `codex_bridge` is built for that
    // path). Right after a let-go the daemon may hold the session for about a minute: the wake waits it out as any resume does
    // (`held_by_another`).
    wake: super::wake::Wake::Load,
    // The adapter says `mcpCapabilities.http` (`http yes, sse no`: read with 2.3.0 on 2026-10-29 08:47 and said the same by 2.6.0, by 2.12.1 and by the 2.13.0 that is pinned now): it takes a tool
    // server at an address, and it starts programs all the same (`refuses_programs` stays false, so the person's Library programs go beside the
    // address). The address is the one way in that leads back to the Thread, and the question tool is only there.
    // What the address lists is read when Codex starts the server for a session, and not again: Codex takes `notifications/tools/list_changed` only with its own flag `mcp_tool_list_changed`, which is off
    // (read from its source on 2026-12-19), the door answers each POST with one JSON answer and opens no stream to push one on, and `/mcp reconnect` keeps a connected server whose settings are the same (the
    // adapter's `McpCommand`). The adapter reloads the servers of an idle session on a repeated `session/resume` only from 2.16.0 (its #900), and this pin is older. So a tool that a Thread's server lists
    // later (the window of a share) does not reach a Codex that is already running: it works that window by the command that its briefing names, and a pin that moves to 2.16.0 or later is where a refresh of the door is built.
    tools_door: super::ToolsDoor::Http,
    // Codex has a tool that asks the person in its PLAN collaboration mode only (`request_user_input`, which the adapter passes on as a card: C67
    // of 2026-11-03); in its DEFAULT mode the model has none, and its turn ends with no question asked (row 13 of the real checks). So Cursio gives
    // it its own `ask_user_question`. Its words used to send a model to its own tool first, and a Codex in Default mode, told `use your question tool`,
    // took them for a tool that is not there and wrote the question in a paragraph (`fix193`, b817): they say now, from `question_tool_in_one_mode`
    // below, that `request_user_input` is the Plan mode's and that this tool is the one in every other mode (`mcp::ask::listed_for`). One real turn is the
    // proof of this flip (`Use your question tool to ask me one thing with two options`): the commit that made it is the one to revert if that turn fails.
    lacks_question_tool: true,
    install: &[super::first_hour::InstallWay { label: "npm", line: "npm install -g @openai/codex", note: tr_const!("Codex needs Node.js.") }],
    sign_in: "codex login",
    known_bad: &[],
    first_screen: super::first_hour::FirstScreen {
        gives: "Shows when it works, waits for you or asks. Cursio tells it to trust the setup",
        signed_in: super::first_hour::SignedIn { files: &[".codex/auth.json"], vars: &["OPENAI_API_KEY"], command: Some(&["login", "status"]), reads: super::first_hour::Reads::ExitCode },
        ..super::first_hour::FirstScreen::STANDARD
    },
    terminal_model_flag: Some("--model"),
    session: super::session_facts::SessionFacts {
        resume_words: &["codex", "resume"],
        format: Some(crate::sessions::SessionFormat::Codex),
        fork: super::session_facts::ForkOnScreen::Subcommand(&["fork", "{id}"]),
        native_source: Some(crate::library::NativeSource::Codex),
        wire: "codex",
        in_a_thread: super::session_facts::InAThread::Never,
        // Its rollouts are filed by date and not by folder, and its bridge hands the folder it is asked for to the thread that it resumes (read in the pinned bridge: not yet seen on a real Codex).
        in_another_folder: super::session_facts::InAnotherFolder::Follows,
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
    outer_session_env: &[],
    draft_frame: Some(&DRAFT_FRAME),
    // Named by Codex's own `--help` (`-V, --version`).
    version_args: Some(&["--version"]),
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    // Its own `--help`: `-m, --model <MODEL>` (line 76) for the model. For how much it thinks it names the general `-c, --config <key=value>`
    // (line 46: the value is parsed as TOML and, if that fails, taken as the raw string), and `model_reasoning_effort` is the key of its own config file that the settings sheet below
    // reads (`SHEET`, `effort`) (fix255): the screen begins at the Thread's level and not at the one in the person's `config.toml`. The levels are the stops that its Thread offers
    // (`fixtures/codex.json`: `reasoning_effort`).
    // `typed`: what a person types by hand to widen, narrow or move Codex, as its help words each (`-C, --cd <DIR>`, `--add-dir <DIR>`: "additional directories that should be writable", `-p, --profile <NAME>`:
    // "layer `$CODEX_HOME/<name>.config.toml`", `--enable` and `--disable <FEATURE>`, `--local-provider <OSS_PROVIDER>`, and the switches `--search`, `--oss`, `--strict-config`, `--no-daemon`,
    // `--no-alt-screen`). NOT listed: `-c` for anything but the level (a general `key=value` that may carry a secret), `--remote*`, `--image`, `--worktree` (it would make a second worktree on every
    // restart) and the sandbox and approval flags, which the card's `power` says in their own words.
    terminal_picks: super::terminal_picks::TerminalPicks {
        model: true,
        effort: Some(super::terminal_picks::EffortFlag { flag: "-c", key: Some("model_reasoning_effort"), levels: &["low", "medium", "high", "xhigh", "max", "ultra"] }),
        typed: &[
            super::terminal_picks::valued("--add-dir"),
            super::terminal_picks::valued("--cd"),
            super::terminal_picks::valued("-C"),
            super::terminal_picks::valued("--profile"),
            super::terminal_picks::valued("-p"),
            super::terminal_picks::valued("--enable"),
            super::terminal_picks::valued("--disable"),
            super::terminal_picks::valued("--local-provider"),
            super::terminal_picks::switch("--search"),
            super::terminal_picks::switch("--oss"),
            super::terminal_picks::switch("--strict-config"),
            super::terminal_picks::switch("--no-daemon"),
            super::terminal_picks::switch("--no-alt-screen"),
        ],
    },
    // No setting of Codex's own was seen to force a level over a session's pick: Seen, not mended.
    forced_effort: None,
    // Native on Windows: the npm registry of 2026-11-10 lists `@openai/codex-win32-x64` and `@openai/codex-win32-arm64` for `@openai/codex` (the saved page that said
    // WSL2 only, which the plan's table had from it, was old). Its one line is npm's, which a PowerShell, a `cmd` and a Git Bash all run. No folder of its own
    // under the profile was read, so none is written (`.codex` is the card's home, as on every system).
    // Its Thread starts an npm adapter with `node` (`adapters`), and its npm line needs Node.js too (build264).
    windows: super::windows::OnWindows { install_with: Some("npm"), needs: Some("Node.js"), ..super::windows::OnWindows::NATIVE },
    // Its rollout: the model and the level of each turn (`turn_context`) and of each change that took effect (`thread_settings_applied`).
    session_picks: super::session_picks::SessionPicks { record: Some(super::session_picks::Record::CodexLines), mode: None },
    // Its rollout is written as the session goes, so a file written to a moment ago is a session that is going on. Its own list of agents (`codex agents`) is
    // the shared server's, asked by a client of its app-server protocol that Cursio has not got for this and that no check here could try against a real
    // server: not read (build272).
    running: Some(crate::sessions::Reader { way: crate::sessions::Way::Files, read: codex_running }),
    mode_look: MODE_LOOK,
    // Since 0.157 every `codex` screen is a client of one shared server, which holds a thread while a screen has it: `codex resume ID` on a thread that the server holds
    // rejoins it, and on one that it does not hold begins a program of its own. So the door is asked first (`codex_bridge::shared_server_holds`, which starts nothing).
    join: super::join::Door::Held(super::join::Holder::SharedServer),
    // `asyncTasks` (b2482): the adapter says every command that goes on in the background of its app server, and the roster that the Thread already reads keeps the Thread awake while one runs.
    // `diffPatch` (b2200): the adapter sends each change of a file as one Git patch with its `@@` headers, which say where in the file the change is; the card of a change draws the line
    // numbers from them (`acp::transcript::patch`). Without it the change comes as the snippet that the agent edited, which has no place in its file.
    air: &["sessionFailure", "recommendedValue", "asyncTasks", "diffPatch"],
    // Its adapter answers `session/new` with the models and says in `initialize` that it can delete and close a session; the recorded wire lists no session after a `new`
    // (`codex-2.3.0-handshake.jsonl`).
    model_list: super::model_list::ModelList::OneShot,
    // The commands of Codex's own screen that its adapter does not answer: the entries of its `SlashCommand` enum less the ones that the adapter advertises, and less `/side` and
    // `/btw`, which the window's own side answers first (`Builtin::Side`).
    screen_only: &[
        "presets", "daybreak", "ide", "keymap", "setup-default-sandbox", "experimental", "approve", "import", "archive", "delete", "worktree", "app",
        "init", "agents", "copy", "export", "raw", "tui", "mention", "daemon", "warnings", "cd", "pwd", "usage",
        "debug-config", "title", "statusline", "pets", "apps", "quit", "exit", "feedback", "ps", "stop", "subagents",
        // What its documented pages name and the adapter does not advertise (read on 2026-12-05; `documented_lists_tests` holds the pages to the lists): the commands of the desktop
        // composer that choose where the chat runs, and the other names that a page says a command answers to (`/clean` for `/stop`, `/cwd` for `/pwd`, `/pet` for `/pets`).
        "reasoning", "cloud", "cloud-environment", "ide-context", "local", "project", "clean", "cwd", "pet",
    ],
    // The agent drives the browser and a page of its own that comes back to a port of this Mac: nothing is pasted, so a Thread signs in by `authenticate` as it did.
    sign_in_route: super::SignInRoute::InThread,
    initialize_within_secs: None,
    own_screen: OWN_SCREEN,
    // Codex's documented table of commands has `/quit` and `/exit`, two names of the command that ends the program and leaves the shell (the table is the one that `chat_offer::documented_lists_tests` holds, read
    // on 2026-12-05); the card types the first of them.
    exit_line: Some("/quit"),
    delivery: super::delivery::Delivery::SYSTEM_PROMPT_AND_HOOK,
    // Real screens of Codex 0.166.0 (2026-11-05), the real `session/new` through the adapter with codex-cli 0.174.0 (2026-12-08) and real runs of the Thread's cells on 0.175.0 (2026-12-09).
    tested_versions: Some(super::tested_versions::TestedVersions::between("0.166.0", "0.175.0")),
    profile_forms: None,
    restart_words: super::restart_words::CODEX,
};

/// What kind each of Codex's modes is (`mode_look`), from the words of its own presets (the adapter's options in `chat_options.rs`): Read-only, Workspace access "edit
/// workspace files; ask before writing outside the workspace or accessing the network" (the older adapter called that preset `auto`), Auto review `agent` "only ask for
/// actions detected as potentially unsafe" (a judge of its own) and Full access "unrestricted access to the internet and any file on your computer" (`full-access` in the
/// older adapter). Its collaboration mode `plan` is a plan, and the words of `-s` in the recorded `codex --help` name the three levels of a sandbox that a person may have as
/// a setting of its own.
const MODE_LOOK: super::mode_look::ModeLook = {
    use super::mode_look::ModeKind::*;
    super::mode_look::ModeLook {
        modes: &[
            ("read-only", ReadOnly),
            ("workspace-write", EditsOnly),
            ("auto", EditsOnly),
            ("agent", Auto),
            ("full-access", FullAccess),
            ("agent-full-access", FullAccess),
        ],
        others: &[
            ("collaboration_mode", "plan", Plan),
            ("sandbox", "read-only", ReadOnly),
            ("sandbox", "workspace-write", EditsOnly),
            ("sandbox", "danger-full-access", FullAccess),
            ("approval", "on-request", AsksFirst),
        ],
    }
};

/// Codex's reader of what runs now: the clock of its rollout files (`sessions::write_clock`).
fn codex_running(look: &crate::sessions::Look) -> crate::sessions::Reading {
    crate::sessions::write_clock(crate::sessions::Product::Codex, look)
}

/// How Codex says No at a permission ask: its refusing offer is the last of three and begins with `No` (`No, and tell Codex what to do differently
/// (esc)`); it is found by that word on the helper's screen and not by its number (`vendors::refusal`, `Server::plugin_deny`).
pub const REFUSAL: super::refusal::Refusal = super::refusal::Refusal::of(&["No"]);

/// How Codex's own screen draws what is typed and not sent (`draft_frame`, `build140` t1; mended on the real screens of Codex 0.166.0 that were
/// captured on 2026-11-05, `real_screens/codex-0.166.0_*`, `fix203` t2): no rule, a mark before the first row and two columns of indent before the
/// rest, ONE blank row, and under it the agent's own rows, three at most. The live box begins with `»` (`\u{bb}`); the start screen (nothing typed yet)
/// and a message that was sent and stays in the transcript begin with `›` (`\u{203a}`), and the older builds drew `▌`, so all three are read. The
/// first of the rows under the box is a STATUS row (the model, its effort, the folder, and after a turn ` · ` and the title of the Thread:
/// `GPT-6.1-Sol ultra · /work/app · Reply with PONG`), which has none of the words below, so it is known by its shape (`status_row`, `draft_frame::plain`
/// says how and why a row of the transcript cannot be taken for it). The second is the hint row, which only an empty box has (`← for agents · ? for
/// shortcuts`: the old word `for shortcuts` is in it already, and `for agents` is NOT a word of this card, because Claude Code's own foot says
/// `· ← for agents` too). The older builds drew `? for shortcuts`, `⏎ send ...` and how much of the context is left there, and are read as before.
/// The last row, from Codex 0.172.0, is the NOTICE row: while Codex has a warning to show it draws `(a warning sign) 1 warning · f2 to view` at the right
/// of the screen under the other rows (`draft_check.py codex` met it on 2026-11-27, and `explain` said there was no prompt, for the last row was no foot
/// row of the card and so no box was found), so it is known by its words `f2 to view` and is the third row that a box may have under it.
/// Its empty box shows one of a few lines of its own (`Explain this codebase`, `Ask Codex to do anything`), which are never the person's words. A text
/// that was pasted stands in the box as `[Pasted Content 1200 chars]`: the words are then not whole, and none are taken. The hand-written screens in
/// `fixtures/draft_codex_*.txt` are the look of the builds before 0.166.0, which a Computer over ssh may still run, and stay read.
pub const DRAFT_FRAME: DraftFrame = DraftFrame {
    edge: Edge::Plain,
    marks: &["\u{203a}", "\u{bb}", "\u{258c}"],
    indent: 2,
    foot: &["context left", "for shortcuts", "\u{23ce} send", "again to quit", "to edit previous", "f2 to view"],
    status_row: true,
    foot_rows: 3,
    ghost: false,
    placeholders: &[
        Placeholder::Line("Explain this codebase"),
        Placeholder::Line("Summarize recent commits"),
        Placeholder::Line("Implement {feature}"),
        Placeholder::Line("Find and fix a bug in @filename"),
        Placeholder::Line("Write tests for @filename"),
        Placeholder::Line("Improve documentation in @filename"),
        Placeholder::Line("Run /review on my current changes"),
        Placeholder::Line("Use /skills to list available skills"),
        Placeholder::Line("Ask Codex to do anything"),
    ],
    stands_for: &["[Pasted Content", "[Image #", "[image"],
    elsewhere: &[
        "esc to interrupt",
        "to navigate",
        "to scroll",
        "enter to select",
        "enter to confirm",
        "esc to cancel",
        "esc to go back",
        "(esc)",
        "would you like",
    ],
};

/// What the words of a Codex start line mean for its power (`power`). Codex is at least `Safe`: its `read-only` mode "asks before edits or
/// commands" (`chat_options.rs` fixture `codex`), however wide its default is. The words are those our code names: the sandbox values are
/// the sheet's own below (`Project`, `Full access`), and `-s` is `--sandbox` (`sessions.rs`). Since b191 the card also holds what `codex --help`
/// says of `-a` / `--ask-for-approval` and `--approve-for-me`, as it was read on 2026-10-25; a row at `Safe` is a flag that is
/// NAMED and raises nothing, with its reason in `why`. There is no `--yolo` in this Codex, and none is named here. `-a never` beside
/// `-s danger-full-access` is Full by the sandbox word above (the highest word wins); beside `-s read-only` it still counts as Edits, because no
/// word lowers another: for a Manager that reads one step too high, and for a helper one too strict.
///
/// Since fix120 (d2) the card also reads the same two keys through `-c` / `--config`, which `codex --help` (read
/// on 2026-10-28) words as an override of "a configuration value that would otherwise be loaded from `~/.codex/config.toml`": without those
/// rows a helper started with `-c sandbox_mode=danger-full-access` was read as asking for nothing, which was a way round `-s`. The value is the
/// SETTING, `key=value`, and since fix127 (r5) a word is read the way Codex's own reader reads a `-c` word (`power::says`): spaces round the `=` and
/// quotes round the value are no part of it, so `-c 'sandbox_mode = "danger-full-access"'` and `-c "sandbox_mode = 'danger-full-access'"` are the row
/// of `sandbox_mode=danger-full-access` too. The rows with the TOML quotes kept (`sandbox_mode="danger-full-access"`) are therefore read twice by this
/// reader; they stay because `chat_ui/side/line.rs` still compares a row's value word for word when it takes a raising word out of the line of a side.
/// What no row names is read as asking for nothing.
const POWER: super::power::PowerTable = super::power::PowerTable {
    floor: super::power::Level::Safe,
    words: &[
        super::power::PowerWord {
            flags: &["--dangerously-bypass-approvals-and-sandbox"],
            value: None,
            level: super::power::Level::Full,
            why: "its own name says it, no approvals and no sandbox; sessions.rs names it among the options of the agent that are never typed as a session id",
        },
        super::power::PowerWord {
            flags: &["-s", "--sandbox"],
            value: Some("danger-full-access"),
            level: super::power::Level::Full,
            why: "the sheet below words this sandbox value `Full access`; sessions.rs says `-s` is `--sandbox`",
        },
        super::power::PowerWord {
            flags: &["--full-auto"],
            value: None,
            level: super::power::Level::Edits,
            why: "sessions.rs names it among the options a resumed session keeps; the window reads the words `full auto` as edits without asking (chat_ui/cards.rs `risk_of`)",
        },
        super::power::PowerWord {
            flags: &["-s", "--sandbox"],
            value: Some("workspace-write"),
            level: super::power::Level::Edits,
            why: "the sheet below words this sandbox value `Project`: what a new Thread may change; the window reads `workspace write` as edits (chat_ui/cards.rs `risk_of`)",
        },
        super::power::PowerWord {
            flags: &["-a", "--ask-for-approval"],
            value: Some("never"),
            level: super::power::Level::Edits,
            why: "`codex --help` (read on 2026-10-25): \"Never ask for user approval. Execution failures are immediately returned to the model\"; it works inside the sandbox, which stays workspace-write unless `-s` says wider, and `-s danger-full-access` is the Full word above",
        },
        super::power::PowerWord {
            flags: &["-a", "--ask-for-approval"],
            value: Some("on-request"),
            level: super::power::Level::Safe,
            why: "not raised: `codex --help` (read on 2026-10-25) lists it among the approval policies and it asks nothing of a cap; only `never` is a word that raises",
        },
        super::power::PowerWord {
            flags: &["--approve-for-me"],
            value: None,
            level: super::power::Level::Edits,
            why: "`codex --help` (read on 2026-10-25): \"Route approval requests through automatic review using the workspace-write sandbox\", so it goes as far as that sandbox, the `Edits` word above",
        },
        super::power::PowerWord {
            flags: &["--dangerously-bypass-hook-trust"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `codex --help` (read on 2026-10-25) says it is about the trust of hooks, and raises nothing for what the tools may do without asking",
        },
        super::power::PowerWord {
            flags: &["-c", "--config"],
            value: Some("sandbox_mode=danger-full-access"),
            level: super::power::Level::Full,
            why: "`codex --help` (read on 2026-10-28) words `-c` as an override of a value of `~/.codex/config.toml`, and `sandbox_mode` with `danger-full-access` is the key and value of this card's sheet below that it words `Full access`: the same as `-s danger-full-access` above, by another way",
        },
        super::power::PowerWord {
            flags: &["-c", "--config"],
            value: Some("sandbox_mode=\"danger-full-access\""),
            level: super::power::Level::Full,
            why: "the same override with the quotes of the TOML string kept, as `-c 'sandbox_mode=\"danger-full-access\"'` hands it over (`codex --help`, read on 2026-10-28)",
        },
        super::power::PowerWord {
            flags: &["-c", "--config"],
            value: Some("sandbox_mode=workspace-write"),
            level: super::power::Level::Edits,
            why: "`codex --help` (read on 2026-10-28) words `-c` as an override of a value of `~/.codex/config.toml`, and `sandbox_mode` with `workspace-write` is the sandbox that `-s workspace-write` above is, worded `Project` by the sheet below",
        },
        super::power::PowerWord {
            flags: &["-c", "--config"],
            value: Some("sandbox_mode=\"workspace-write\""),
            level: super::power::Level::Edits,
            why: "the same override with the quotes of the TOML string kept (`codex --help`, read on 2026-10-28)",
        },
        super::power::PowerWord {
            flags: &["-c", "--config"],
            value: Some("approval_policy=never"),
            level: super::power::Level::Edits,
            why: "`codex --help` (read on 2026-10-28) words `-c` as an override of a value of `~/.codex/config.toml`, and `approval_policy` with `never` is the policy that `-a never` above is: it works inside the sandbox, which stays workspace-write unless `sandbox_mode` says wider",
        },
        super::power::PowerWord {
            flags: &["-c", "--config"],
            value: Some("approval_policy=\"never\""),
            level: super::power::Level::Edits,
            why: "the same override with the quotes of the TOML string kept (`codex --help`, read on 2026-10-28)",
        },
        super::power::PowerWord {
            flags: &["--add-dir"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `codex --help` (read on 2026-10-28): \"Additional directories that should be writable alongside the primary workspace\"; it widens where the sandbox lets the agent write and not whether it asks, and what that sandbox is stays the word of `-s` above",
        },
        super::power::PowerWord {
            flags: &["--worktree"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `codex --help` (read on 2026-10-28): `--worktree` \"Run the session in a new managed Git worktree\"; the session works in another checkout and what its sandbox lets it do stays the word of `-s` above, so it is named and not counted",
        },
        super::power::PowerWord {
            flags: &["--search"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `codex --help` (read on 2026-10-28): the live web search \"is available to the model (no per-call approval)\"; a search changes no file and runs no command, which is what the steps of the ladder are about, so it is named and not counted",
        },
    ],
    // What each mode of a Codex Thread means (build76): the `Approval Preset` of the two adapters we have frames of (`chat_options.rs` fixtures `codex`
    // and `codex_new`; the second names the same presets with new ids, and keeps `plan` in a SEPARATE setting, `collaboration_mode`, which is no
    // mode of power and is not read). Each level is the one that the start word of the same preset has above.
    mode_power: &[
        super::power::ModePower {
            id: "read-only",
            name: "read only",
            level: super::power::Level::Safe,
            why: "\"Codex can read files, but asks before edits or commands\" (chat_options.rs fixture `codex`), and \"Requires approval to edit files and access the internet.\" (fixture `codex_new`)",
        },
        super::power::ModePower {
            id: "auto",
            name: "default",
            level: super::power::Level::Edits,
            why: "\"Codex can read and edit files and run commands in the workspace\" (chat_options.rs fixture `codex`, where the agent calls it Default): as far as `--full-auto` above, which is the same sandbox",
        },
        super::power::ModePower {
            id: "full-access",
            name: "full access",
            level: super::power::Level::Full,
            why: "\"Codex can edit files and run commands without asking\" (chat_options.rs fixture `codex`)",
        },
        super::power::ModePower {
            id: "workspace-write",
            name: "workspace access",
            level: super::power::Level::Edits,
            why: "\"Edit workspace files; ask before writing outside the workspace or accessing the network.\" (chat_options.rs fixture `codex_new`): the sandbox that `-s workspace-write` above is",
        },
        super::power::ModePower {
            id: "agent",
            name: "auto review",
            level: super::power::Level::Edits,
            why: "\"Only ask for actions detected as potentially unsafe\" (chat_options.rs fixture `codex_new`, where it is the mode a Thread begins in): the automatic review that `--approve-for-me` above is, as far as the workspace-write sandbox",
        },
        super::power::ModePower {
            id: "agent-full-access",
            name: "full access",
            level: super::power::Level::Full,
            why: "\"Unrestricted access to the internet and any file on your computer\" (chat_options.rs fixture `codex_new`): the sandbox that `-s danger-full-access` above is",
        },
    ],
    bare: None,
    terminal_only: &[],
};

/// What the settings sheet says of Codex (`agent_sheet`), and the one card whose page also WRITES its file (`agent_sheet::write`: `Pick` and `Toggle`).
/// A word is written only where it was seen in Codex's own words: `-a` names `on-request` and `never` and `-s` names `read-only`, `workspace-write`
/// and `danger-full-access` in the recorded `codex --help`, and the adapter's recorded options name the five levels of `reasoning_effort`; `untrusted`
/// and `on-failure` were on this card from memory, are not in that help, and are only NAMED (shown when a file has one, never offered). `model` and
/// `model_reasoning_effort` were seen on a real `~/.codex/config.toml`; `sandbox_workspace_write.network_access` is from Codex's own documentation,
/// and a third party's recorded one lists it among that table's keys. `model_reasoning_summary` and `model_verbosity` appear in no recorded option
/// of Codex's, so their words are not known here and they are not written: the page names them as lines that open the file. A Thread's Mode chip
/// stands against `approval_policy` and `sandbox_mode` while it runs, and its `reasoning_effort` chip against the level (`Pick::thread`). In its folder and in
/// a project Codex reads `AGENTS.override.md` before `AGENTS.md`.
const SHEET: SettingsSheet = SettingsSheet {
    door: tr_const!("Codex settings"),
    file: Some(SettingsFile { names: &["config.toml"], format: FileFormat::Toml }),
    keys: &[
        SettingKey {
            id: "approval",
            label: "Approval",
            about: "When a new Thread asks before it runs a command",
            paths: &[&["approval_policy"]],
            kind: KeyKind::Pick(&Pick {
                words: &[word("on-request", "On request"), word("never", "Never")],
                named: &[word("untrusted", "Untrusted"), word("on-failure", "On failure")],
                thread: Some("mode"),
            }),
        },
        SettingKey {
            id: "sandbox",
            label: "Sandbox",
            about: "What a new Thread may change",
            paths: &[&["sandbox_mode"]],
            kind: KeyKind::Pick(&Pick {
                words: &[word("read-only", "Read only"), word("workspace-write", "Project"), word("danger-full-access", "Full access")],
                named: &[],
                thread: Some("mode"),
            }),
        },
        SettingKey {
            id: "network",
            label: "Network",
            about: "Whether commands may reach the network when the sandbox is Project",
            paths: &[&["sandbox_workspace_write", "network_access"]],
            kind: KeyKind::Toggle,
        },
        SettingKey {
            id: "effort",
            label: "Reasoning",
            about: "How long a new Thread thinks",
            paths: &[&["model_reasoning_effort"]],
            kind: KeyKind::Pick(&Pick {
                words: &[word("minimal", "Minimal"), word("low", "Low"), word("medium", "Medium"), word("high", "High"), word("xhigh", "Extra high")],
                named: &[],
                thread: Some("thought_level"),
            }),
        },
        SettingKey { id: "model", label: "Model", about: "What a new Thread starts with", paths: &[&["model"]], kind: KeyKind::Text },
        // The last two are shown when the file sets them and named in the page's one line when it does not: no word of theirs is written from here.
        SettingKey { id: "summary", label: "Reasoning summary", about: "How much of its thinking a new Thread says", paths: &[&["model_reasoning_summary"]], kind: KeyKind::Text },
        SettingKey { id: "verbosity", label: "Verbosity", about: "How long the answers of a new Thread are", paths: &[&["model_verbosity"]], kind: KeyKind::Text },
    ],
    counted: &[],
    rules: &[
        folder_file("AGENTS.override.md"),
        Rule::File {
            base: RuleBase::AgentFolder,
            name: "AGENTS.md",
            skip: Some(Skip { unless: &["AGENTS.override.md"], why: "Not read: AGENTS.override.md comes first", above: None }),
        },
        project_file("AGENTS.override.md"),
        Rule::File {
            base: RuleBase::Project,
            name: "AGENTS.md",
            skip: Some(Skip { unless: &["AGENTS.override.md"], why: "Not read: AGENTS.override.md comes first", above: None }),
        },
    ],
    project_servers: &[".codex/config.toml"],
};

/// The name of Codex's `/recap`, a command of its own screen that its adapter neither lists nor answers.
const RECAP: &str = "recap";

/// What the menu says of `/recap`. The Thread's own entry is told from the adapter's by these words: a later adapter that lists a `/recap` says its own.
const RECAP_ABOUT: &str = "Recap this session in a few lines";

/// What the model is asked for a `/recap`: the screen's own command makes a short account of the session, and the Thread asks for the same in words.
const RECAP_WORDS: &str = "Recap this session so far in a few short lines: what we set out to do, what has been done, and what comes next. Answer in words only and run no tool.";

impl VendorAcpQuirks for CodexQuirks {
    // The later approval presets name the workspace sandbox explicitly. Its on-request policy is no wider than auto.
    fn task_edit_alias(&self, mode: &str) -> Option<&'static str> {
        (mode == "auto").then_some("workspace-write")
    }

    /// Told that the client takes the output of a command as it is printed. SEEN on `codex-acp` 2.12.1 and 2.13.0 (the adapter run alone, one `echo`): told only the AIR extensions it sends the command's `tool_call`
    /// and its `tool_call_update` with `terminal_exit` and no output anywhere; told `_meta.terminal_output_delta` as well, the same update carries `terminal_output_delta {data, terminal_id}`.
    fn says_terminal_output_delta(&self) -> bool {
        true
    }

    /// The `/recap` of Codex's screen is offered in the menu of a Thread and asked of the model in words (`typed_as_words`), where the adapter has no command of the name.
    fn learn_vendor_commands(&self, items: &mut Vec<crate::chat::Command>) {
        if !items.is_empty() && !items.iter().any(|command| command.name == RECAP) {
            items.push(crate::chat::Command { name: RECAP.to_string(), about: RECAP_ABOUT.to_string(), hint: None });
        }
    }

    /// The line `/recap`, alone, where the Thread's own entry is the one that is listed.
    fn typed_as_words(&self, line: &str, commands: &[crate::chat::Command]) -> Option<&'static str> {
        let ours = commands.iter().any(|command| command.name == RECAP && command.about == RECAP_ABOUT);
        (ours && line.trim() == "/recap").then_some(RECAP_WORDS)
    }

    /// The rule of `waits_for_an_answer`. The titles that the thoughts had in the two runs of the raw wire of 2026-11-03 (C63) were `Waiting for
    /// your response`, `Waiting for your answer`, `Waiting for user input` and `Waiting for user response`; a later run said `Waiting for async
    /// answer` (b822), and a list of phrases was one run behind each time.
    fn waits_for_person(&self, title: &str) -> bool {
        waits_for_an_answer(title)
    }

    /// `request_user_input` is in Codex's PLAN collaboration mode only: the adapter passes it on as a card there (C67 of 2026-11-03), and in the
    /// Default mode the model has none (row 13 of the real checks). The words of Cursio's own question tool say so (`mcp::ask::listed_for`), so that
    /// a model in the Default mode that is told `use your question tool` uses ours and does not write the question in a paragraph (b817).
    fn question_tool_in_one_mode(&self) -> Option<crate::mcp::ask::OneModeTool> {
        Some(crate::mcp::ask::OneModeTool { tool: "request_user_input", mode: "Plan" })
    }

    /// The refusal of the provider that Codex's client says as its answer (b823): see `provider_refusal`.
    fn failure_in_answer(&self, answer: &str) -> Option<SaidFailure> {
        provider_refusal(answer)
    }

    fn steer_turn_request(&self, session_id: &str, expected_turn_id: &str, text: &str) -> Option<(&'static str, Value)> {
        if session_id.trim().is_empty() || expected_turn_id.trim().is_empty() || text.trim().is_empty() {
            return None;
        }
        Some((
            "turn/steer",
            json!({
                "threadId": session_id,
                "expectedTurnId": expected_turn_id,
                "input": [{
                    "type": "text",
                    "text": text,
                    "text_elements": [],
                }],
            }),
        ))
    }

    /// Codex's Stop ends the turn and not the shell command it started: that goes on as a background terminal of the Thread's own Codex
    /// (seen live on 2026-10-22: 26 s and more after the Stop). Closing the Thread ended it at once, and so did asking Codex to end it
    /// (9 s). Codex's `/stop` in a Terminal is another Codex's and does not reach it, so the note does not send the person there.
    /// The first sentence is what the Thread shows on the line of the note (the rest stands behind `Details`), so it is short: as
    /// `The command it started goes on.`, 31 letters, it was cut to `The command it started…` in a pane of 300 points, with nothing on the
    /// line that said that the command goes on (b474, as Claude Code's note was cut at 410).
    fn stop_leaves_commands_note(&self, turn: &StoppedTurn<'_>) -> Option<&'static str> {
        turn.command_ran.then_some("The command goes on. Ask Codex to end it, or close this Thread.")
    }

    /// The `codex` that Codex's adapter starts: `@openai/codex` is a small script that finds it in the platform package of the machine
    /// (`PLATFORM_PACKAGE_BY_TARGET` in its own `bin/codex.js`, read from the real 2.5.0 install: all four rows below are its words), under
    /// `vendor/TARGET/bin/`. `codex-voice-host` and `codex-code-mode-host` stand in the same folder and are hosts that are never asked anything.
    fn native_program(&self, os: &str, arch: &str) -> Option<&'static str> {
        Some(match (os, arch) {
            ("macos", "aarch64") => "@openai/codex-darwin-arm64/vendor/aarch64-apple-darwin/bin/codex",
            ("macos", "x86_64") => "@openai/codex-darwin-x64/vendor/x86_64-apple-darwin/bin/codex",
            ("linux", "x86_64") => "@openai/codex-linux-x64/vendor/x86_64-unknown-linux-musl/bin/codex",
            ("linux", "aarch64") => "@openai/codex-linux-arm64/vendor/aarch64-unknown-linux-musl/bin/codex",
            _ => return None,
        })
    }

    /// Codex's adapter is started with `CODEX_PATH` naming Cursio's own relay (`cursio app-server`, which runs the person's `codex`: `acp::cli::agent_command`), so the `codex` that the
    /// package brings as an optional dependency of `@openai/codex` (a 160 MB download, 400 MB on disk) is never run, whether the person has Codex or not; the first Thread fetches the adapter and
    /// its libraries (2.6 MB, 24 packages). Where the relay is not Cursio's own file (a test, a build that is not named `cursio`) the adapter runs its own program and the package is fetched whole.
    fn own_program(&self) -> Option<&'static super::npm_spec::OwnProgram> {
        static OWN: super::npm_spec::OwnProgram = super::npm_spec::OwnProgram {
            reach: super::npm_spec::Reach::Relay,
            carrier: "@openai/codex",
            oldest: None,
            update: None,
            whole_mb: 165,
            lean_mb: 3,
        };
        Some(&OWN)
    }

    /// Codex's adapter passes the app-server's own `CodexErrorInfo` as `data.codexErrorInfo` (the protocol's enum, camel case: a bare name for
    /// most of them, `"usageLimitExceeded"`, and an object that holds the name for the few that carry a status, `{"httpConnectionFailed":
    /// {"httpStatusCode": 502}}`). The name is read in either form and in either case, and a name that is not here (`other`, `sandboxError`,
    /// what a later Codex adds) leaves the failure to its words. The shapes are the protocol's own (`index.js` 36322 to 36331 of the adapter, as
    /// the research of 2026-11-03 read them): the tree keeps no copy of the adapter, so `acp::tests::failures_told` builds them so and no real
    /// Codex was asked.
    fn failure_cause(&self, _code: i64, data: &Value) -> Option<FailureCause> {
        let info = data.get("codexErrorInfo")?;
        let name = info.as_str().or_else(|| info.as_object().and_then(|held| held.keys().next().map(String::as_str)))?;
        let name: String = name.chars().filter(|ch| !matches!(ch, '_' | '-')).flat_map(char::to_lowercase).collect();
        Some(match name.as_str() {
            "unauthorized" => FailureCause::SignedOut,
            "usagelimitexceeded" => FailureCause::PlanLimit,
            "serveroverloaded" | "internalservererror" => FailureCause::ServiceBusy,
            "httpconnectionfailed" | "responsestreamconnectionfailed" | "responsestreamdisconnected" => FailureCause::ConnectionLost,
            "contextwindowexceeded" | "badrequest" => FailureCause::BadRequest,
            _ => return None,
        })
    }

    /// Codex says its plan as a message (`messageId: "<turn>-plan"`, the wire of 2026-11-03) and then asks `Implement this plan?`; its SDK sends the plan
    /// as one markdown `plan_update` to a client that says `plan` (`research28`, gap 10). The Thread draws the document as the same message and the card
    /// does not set it twice (`transcript::plan_document`, b747); what Codex sends with `plan` said is looked at by `features_real.py codex plan`.
    fn wants_plan_document(&self) -> bool {
        true
    }

    fn stop_leaves_commands(&self) -> bool {
        true
    }

    /// Its Stop leaves the command (`stop_leaves_commands`), so Cursio ends the shells that the turn started, a moment after the Stop (`engine/tree.rs`).
    fn stop_ends_commands(&self) -> bool {
        true
    }

    /// The model of Codex has tools of its own to close one of its helpers and to send one a message; the adapter gives the window no button for either, so the person asks in words and the model does it.
    fn helper_asks(&self) -> super::HelperAsks {
        super::HelperAsks::BOTH
    }

    /// The review that `Auto review` (its default mode) makes of each command, which the adapter says as a call of its own: see `review_call`.
    fn review_of(&self, call: &CallReview<'_>) -> Review {
        review_call(call)
    }

    /// `closeAgent`, which the model calls to let a helper go, is the end of the helper's card once the adapter says in `agentsStates` that the helper it closed had `completed` (SEEN on 2.13.0, which never ends
    /// `spawnAgent`: the turn ended with the helper's card at work and the Thread stopped it, though the helper had answered). A close that says any other state, or none, says nothing of the helper's work, and its
    /// card is left to the end of the turn as it was. `wait` is no end: the model may send a helper that has answered something more to do.
    fn helper_over_by(&self, title: &str, input: Option<&Value>) -> bool {
        let states = input.and_then(|input| input.get("agentsStates")).and_then(Value::as_object);
        title.trim() == "closeAgent"
            && states.is_some_and(|states| !states.is_empty() && states.values().all(|state| state.get("status").and_then(Value::as_str) == Some("completed")))
    }

    /// A command that a helper put in the background is told by a bare word of its call and by the roster, and its end is told by the roster only (SEEN on 2.13.0, `async_task_state_update`): the end of the job is the end of the call.
    fn task_end_ends_its_call(&self) -> bool {
        true
    }
}

/// The start of the id that Codex's adapter gives the call of a review of a command, then the review's own id: `guardian_assessment:a6eacad6-46be-4e02-9d89-356ce344c1a6` (SEEN on the adapter 2.13.0 on
/// 2026-12-08, `acp::tests::codex_guardian`).
const REVIEW_CALL: &str = "guardian_assessment:";

/// How the review that `call` is of stands, by what the adapter says in it (SEEN on 2.13.0: the first frame is a call `in_progress` with `rawInput.review.status` `inProgress`, the last an update
/// `completed` with `rawOutput.review.status` `approved`). The word that says the verdict is read where the call gave it back, and where it gave nothing yet, where it was given. `approved` is
/// the one word that says no row is wanted, and `inProgress` on a call that is not over says that the verdict is awaited; every other word (the protocol's `denied`, `timedOut` and `aborted` were never
/// seen in a real run), a review that says none, one that is over with no verdict and one that `failed` is a review that did not approve, which the Thread shows.
fn review_call(call: &CallReview<'_>) -> Review {
    if !call.id.starts_with(REVIEW_CALL) {
        return Review::NotOne;
    }
    if call.status == "failed" {
        return Review::NotApproved;
    }
    let over = call.status == "completed";
    match super::call_review::review_status(call.output).or_else(|| super::call_review::review_status(call.input)).as_deref() {
        Some("approved") => Review::Approved,
        Some("inprogress") if !over => Review::Awaiting,
        _ => Review::NotApproved,
    }
}

/// The small words that may stand between `waiting for` and the word for what a person gives: `Waiting for an async answer`, `Waiting for your
/// response`, `Waiting for user input`. At most two of them: a title with more is somebody else's sentence.
const SMALL_WORDS: [&str; 6] = ["a", "an", "the", "your", "async", "user"];

/// The words for what a person gives to a question that was put to them.
const WHAT_A_PERSON_GIVES: [&str; 4] = ["answer", "response", "input", "reply"];

/// Whether the title of a thought of Codex says that it waits for the person (b822): it begins with `waiting for`, then come at most two small words
/// (`SMALL_WORDS`), then a word for what a person gives (`WHAT_A_PERSON_GIVES`), in any case and with any marks around the words. What follows is not
/// read, except that a source that is not the person (`from the server`, `from the build`) says that it is something else that is waited for: the title
/// `Waiting for the answer from the server` is the agent waiting for a program. The titles that were seen are all of this shape (`Waiting for your
/// response`, `Waiting for your answer`, `Waiting for user input`, `Waiting for user response`, `Waiting for async answer`, `Waiting for answer`,
/// `Waiting for an answer`), and `Waiting for tests`, `Waiting for the build` and `Waiting for async job` are not.
fn waits_for_an_answer(title: &str) -> bool {
    let lowered = title.to_lowercase();
    let mut words = lowered.split_whitespace().map(|word| word.trim_matches(|ch: char| !ch.is_alphanumeric()));
    if words.next() != Some("waiting") || words.next() != Some("for") {
        return false;
    }
    let mut small = 0;
    let given = loop {
        match words.next() {
            Some(word) if small < 2 && SMALL_WORDS.contains(&word) => small += 1,
            Some(word) => break word,
            None => return false,
        }
    };
    if !WHAT_A_PERSON_GIVES.contains(&given) {
        return false;
    }
    match (words.next(), words.next(), words.next()) {
        (Some("from"), Some("you" | "user"), _) | (Some("from"), Some("the"), Some("user")) => true,
        (Some("from"), _, _) => false,
        _ => true,
    }
}

/// How much of the provider's own sentence is told: a gateway may answer with a page, and a failure of a Thread is a line.
const MOST_BODY: usize = 300;
/// The reason that follows a status (`Too Many Requests`, `<unknown status code>`) is a few words of the standard's; a longer one is a sentence of
/// somebody's.
const MOST_REASON_WORDS: usize = 6;
const MOST_REASON_CHARS: usize = 40;
/// The words of a 403 that says that the account has nothing left to spend, in English and in Chinese (`额度` is the quota and `余额` the balance; the
/// providers that Codex is pointed at by a person's own `base_url` are of both kinds). A 403 that has none of them is a refusal like any other and is told whole.
const SPENT_WORDS: [&str; 6] = ["quota", "credit", "balance", "billing", "额度", "余额"];

/// Whether the body of a refusal says that the account has nothing left to spend: one of `SPENT_WORDS`, in any case.
fn says_spent(body: &str) -> bool {
    let lowered = body.to_lowercase();
    SPENT_WORDS.iter().any(|word| lowered.contains(word))
}

/// Whether `answer`, the whole of what the agent said since its last step, is the refusal of its provider as Codex's client words it (b823): ONE line,
/// `unexpected status <NNN> <reason>: <body>, url: <address>`, that its adapter sends as an agent message before it ends the turn well (the real run of
/// 2026-11-04 11:30, the provider's balance spent: a green `Done` under a refusal). The tail that the client may add after the address (`, cf-ray: X`,
/// `, request id: Y`) is part of the line. What is not the line whole, with words before or after it, a second line, or a status, a reason or an address
/// that is not what they are, is an answer. The cause is the one that the status means by itself (401 not signed in, 402 plan, 429 rate limit,
/// 500 to 504 busy) or, for a 403, the one that its body says (`SPENT_WORDS`: the plan); every other status has none, and no cause is guessed from it.
/// The body is cut at a whole letter at `MOST_BODY` and the rest of the line, with the address, is kept whole. Nothing is added to it: the line is the
/// agent's words, and no key, token or request number is put in.
fn provider_refusal(answer: &str) -> Option<SaidFailure> {
    let line = answer.trim();
    if line.contains('\n') {
        return None;
    }
    let (status, rest) = line.strip_prefix("unexpected status ")?.split_once(' ')?;
    if status.len() != 3 || !status.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let status: u16 = status.parse().ok().filter(|status| (100..=599).contains(status))?;
    let (reason, from_body) = rest.split_once(": ")?;
    if reason.is_empty() || reason.split_whitespace().count() > MOST_REASON_WORDS || reason.chars().count() > MOST_REASON_CHARS {
        return None;
    }
    // What the client adds after the address, if it does: the last of each, in the order that it says them, with one word for a value.
    let mut held = from_body;
    for key in [", request id: ", ", cf-ray: "] {
        if let Some(at) = held.rfind(key) {
            let value = &held[at + key.len()..];
            if !value.is_empty() && !value.contains(char::is_whitespace) {
                held = &held[..at];
            }
        }
    }
    const URL: &str = ", url: ";
    let at = held.rfind(URL)?;
    let (body, address) = (&held[..at], &held[at + URL.len()..]);
    let host = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"))?;
    if host.is_empty() || address.contains(char::is_whitespace) {
        return None;
    }
    let cause = match status {
        401 => Some(FailureCause::SignedOut),
        402 => Some(FailureCause::PlanLimit),
        403 if says_spent(body) => Some(FailureCause::PlanLimit),
        429 => Some(FailureCause::RateLimit),
        500..=504 => Some(FailureCause::ServiceBusy),
        _ => None,
    };
    let shown = crate::graphemes::head(body, MOST_BODY);
    let said = if shown.len() < body.len() {
        let front = &line[..line.len() - from_body.len()];
        format!("{front}{shown}\u{2026}{}", &line[front.len() + body.len()..])
    } else {
        line.to_string()
    };
    Some(SaidFailure { cause, said })
}

impl VendorHooks for CodexHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        codex(report)
    }

    fn folder(&self) -> PathBuf {
        codex_folder()
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        let hooks = folder.join("hooks.json");
        let config = folder.join("config.toml");
        let place = shown(&hooks);
        if !folder.exists() {
            return (Hooked::NotHere, place);
        }
        let (hooks_text, config_text) = match (read_for_status(&hooks), read_for_status(&config)) {
            (Ok(hooks_text), Ok(config_text)) => (hooks_text, config_text),
            (Err(problem), _) | (_, Err(problem)) => return (Hooked::Unreadable(problem), place),
        };
        let state = match codex_hooks::standing(&hooks, hooks_text.as_deref(), &config, config_text.as_deref()) {
            Err(problem) => Hooked::Unreadable(problem),
            Ok(standing) if standing.present == 0 => Hooked::No,
            Ok(standing) if standing.present < CODEX_EVENTS.len() => Hooked::Partly(standing.present, CODEX_EVENTS.len()),
            Ok(standing) if standing.trusted < standing.hooks => Hooked::Untrusted(standing.hooks - standing.trusted),
            Ok(_) => Hooked::Yes,
        };
        (state, place)
    }

    fn install_or_remove(&self, verb: &str, dry: bool, trust: bool) -> (Vec<String>, Option<String>) {
        codex_command(verb, dry, trust)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, trust: bool) -> (Vec<String>, Option<String>) {
        codex_command_at(&folder.join("hooks.json"), &folder.join("config.toml"), verb, dry, trust)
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
        Some(hint.to_string())
    }
}

/// What Codex is set to run: the same, for Codex (kept by a test, see `RUN_CLAUDE`).
#[cfg(test)]
pub const RUN_CODEX: &str = r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook codex"#;

/// The events of Codex that Cursio is told of: a session begins and ends, a turn
/// starts and ends (or is stopped by the user, which `Stop` is not told of), a
/// tool is done, and the user is asked. A Codex that does not know one of them
/// goes by without it.
pub const CODEX_EVENTS: [&str; 7] =
    ["SessionStart", "UserPromptSubmit", "PermissionRequest", "PostToolUse", "Stop", "Interrupt", "SessionEnd"];

/// How many seconds Codex lets one of Cursio's hooks take. Each one tells a
/// socket and is done; a hook that hangs would hang the agent with it. Three
/// is the most that Codex gives the hooks of `SessionEnd` (it would say so, and
/// use three, for any more), and the same for all is simplest.
pub const CODEX_TIMEOUT: u64 = 3;

/// One of Cursio's hooks, as it stands in Codex's `~/.codex/hooks.json`.
pub fn codex_hook() -> Value {
    json!({ "type": "command", "command": run_for("codex"), "timeout": CODEX_TIMEOUT })
}

/// Codex's `~/.codex/hooks.json`, with only what tells Cursio in it.
pub fn codex_settings() -> String {
    let hooks: serde_json::Map<String, Value> = CODEX_EVENTS
        .into_iter()
        .map(|event| (event.to_string(), json!([{ "hooks": [codex_hook()] }])))
        .collect();
    let mut text = serde_json::to_string_pretty(&json!({ "hooks": hooks })).unwrap_or_default();
    text.push('\n');
    text
}

/// What Codex tells, in either of the two ways it can. A hook (`hooks.json`)
/// is told what happened on standard input, the way Claude Code's are, and
/// says more; `notify` runs a program with one argument, once a turn is over.
pub fn codex(report: &Value) -> Verdict {
    if let Some(event) = text(report, "hook_event_name") {
        return match event {
            // What it wants to do, in the words it gives when it gives some.
            "PermissionRequest" => {
                let why = report.get("tool_input").and_then(|input| text(input, "description"));
                Verdict::state(
                    AgentState::Waiting,
                    Some(match (why, text(report, "tool_name")) {
                        (Some(why), _) => why.to_string(),
                        (None, Some(tool)) => format!("Wants to use {tool}"),
                        (None, None) => "Wants a permission".to_string(),
                    }),
                )
            }
            // The user stopped the turn (Escape): there is no `Stop` after that,
            // and what is asked of it is done, as far as it will go.
            "Interrupt" => Verdict::state(AgentState::Done, Some("Interrupted".to_string())),
            // The rest are told the way Claude Code tells them.
            _ => super::claude::claude(report),
        };
    }
    match text(report, "type") {
        Some("agent-turn-complete") => Verdict::Say(Told {
            state: Some(AgentState::Done),
            message: text(report, "last-assistant-message").map(str::to_string),
            // What it was asked is the last of what it was given.
            task: report
                .get("input-messages")
                .and_then(Value::as_array)
                .and_then(|messages| messages.iter().rev().find_map(Value::as_str))
                .filter(|text| !text.trim().is_empty())
                .map(str::to_string),
            activity: None,
            agent: None,
            subagent: None,
            session: None,
            act: None,
            background: None,
        }),
        Some(other) if other.contains("approval") || other.contains("input") => {
            Verdict::state(AgentState::Waiting, text(report, "message").map(str::to_string))
        }
        _ => Verdict::Nothing,
    }
}

/// Where Codex keeps its things, hooks included, by the name Codex knows it
/// by. Given in `CODEX_HOME`, Codex has followed the links in it (on a Mac
/// `/tmp` is `/private/tmp`) and made it absolute before it names a file in
/// it, and it names a hook by where its file is; the default `~/.codex` it
/// takes as it is, a link or not.
pub fn codex_folder() -> PathBuf {
    let given = crate::moved_homes::var_os("CODEX_HOME").is_some_and(|path| !path.is_empty());
    named_folder(agent_folder("CODEX_HOME", ".codex"), given)
}

pub(crate) fn named_folder(folder: PathBuf, given: bool) -> PathBuf {
    if given { crate::os_fs::canonical(&folder).unwrap_or(folder) } else { folder }
}

/// Where Codex keeps its settings.
pub fn codex_path() -> PathBuf {
    codex_folder().join("config.toml")
}

fn parse_codex(text: &str) -> Result<toml::Table, String> {
    toml::from_str::<toml::Table>(text).map_err(|error| format!("is not valid TOML ({})", error.message()))
}

/// Whether the `notify` of a Codex config is Cursio's: an earlier Cursio put one
/// there, before Codex had hooks. Cursio takes that out again, and adds no more.
pub(crate) fn notify_is_ours(table: &toml::Table) -> Option<bool> {
    let notify = table.get("notify")?;
    let words: Vec<&str> = notify
        .as_array()
        .map(|words| words.iter().filter_map(toml::Value::as_str).collect())
        .unwrap_or_default();
    Some(words.iter().any(|word| ours(word, "codex")))
}

/// The settings without Cursio's `notify` line. `None` when there was none.
pub fn codex_remove(text: Option<&str>) -> Result<Option<String>, String> {
    let text = text.unwrap_or("");
    let before = parse_codex(text)?;
    if notify_is_ours(&before) != Some(true) {
        return Ok(None);
    }
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let line = line.trim_start();
            !(line.starts_with("notify") && ours(line, "codex"))
        })
        .collect();
    let mut changed = kept.join("\n");
    if !changed.is_empty() {
        changed.push('\n');
    }
    let after = parse_codex(&changed).map_err(|error| format!("would not be valid after the change ({error})"))?;
    let mut expected = before;
    expected.remove("notify");
    if after != expected {
        // A `notify` that is written over several lines: not Cursio's to cut.
        return Err("has a `notify` of Cursio's that is written in a way Cursio does not cut out; remove it by hand".into());
    }
    Ok(Some(changed))
}

/// What the verb comes to for Codex: its hooks are one file and what it was
/// told to trust another.
pub(crate) fn codex_command(verb: &str, dry: bool, trust: bool) -> (Vec<String>, Option<String>) {
    let hooks = codex_hooks::hooks_path();
    let config = codex_path();
    codex_command_at(&hooks, &config, verb, dry, trust)
}

pub(crate) fn codex_command_at(hooks: &Path, config: &Path, verb: &str, dry: bool, trust: bool) -> (Vec<String>, Option<String>) {
    match verb {
        "status" => match status_codex(hooks, config) {
            Ok(text) => (vec![text], None),
            Err(problem) => (Vec::new(), Some(problem)),
        },
        "install" => codex_install(hooks, config, dry, trust),
        _ => codex_uninstall(hooks, config, dry),
    }
}

pub(crate) fn codex_install(hooks: &Path, config: &Path, dry: bool, trust: bool) -> (Vec<String>, Option<String>) {
    let mut lines = Vec::new();
    // What `hooks.json` comes to with Cursio's hooks in it: what Codex has to
    // be told to trust.
    let mut after = None;
    // The copy beside each of Codex's two files is the file as the person had it before Cursio first changed it, and stays through the uninstall and the install after it, as the copy of every
    // other agent's hooks does (`change_keeping_first`): `change` made it again at every change, and what the uninstall left was the file with Cursio's hooks in it (b4549's sweep).
    let first = change_keeping_first(hooks, dry, |text| {
        let added = codex_hooks::add(text)?;
        after = Some(match &added {
            Some((changed, _)) => changed.clone(),
            None => text.unwrap_or("").to_string(),
        });
        Ok(added.map(|(changed, _)| changed))
    });
    let first = match first {
        Ok(first) => first,
        Err(problem) => return (lines, Some(problem)),
    };
    lines.push(first.says(hooks, ADDED, HAS));
    if !trust {
        lines.push(
            "Codex runs a hook only once it was told to trust it: look at Cursio's in its /hooks, \
             or run `cursio hooks install codex` without --no-trust"
                .to_string(),
        );
        return (lines, None);
    }
    let hooks_of_ours = match codex_hooks::mine(hooks, after.as_deref()) {
        Ok(found) => found,
        Err(problem) => return (lines, Some(format!("{} {problem}", hooks.display()))),
    };
    match change_keeping_first(config, dry, |text| codex_hooks::trust(text, &hooks_of_ours)) {
        Ok(done) => lines.push(done.says(config, "recorded that Codex trusts Cursio's hooks in", "already has Cursio's hooks trusted")),
        Err(problem) => {
            lines.push(
                "the hooks are in, but Codex was not told to trust them; it skips them until it is \
                 (look at them in its /hooks)"
                    .to_string(),
            );
            return (lines, Some(problem));
        }
    }
    if !dry && !first.nothing() {
        lines.push("(a Codex that is running reads its hooks when it starts: they count from its next session)".to_string());
    }
    (lines, None)
}

pub(crate) fn codex_uninstall(hooks: &Path, config: &Path, dry: bool) -> (Vec<String>, Option<String>) {
    let mut lines = Vec::new();
    // What Codex was told of the hooks is kept under the name of each one;
    // the names are read off `hooks.json` before the hooks are gone from it.
    let keys = match read_for_status(hooks)
        .and_then(|text| codex_hooks::mine(hooks, text.as_deref()).map_err(|problem| format!("{} {problem}", hooks.display())))
    {
        Ok(found) => found.into_iter().map(|one| one.key).collect::<Vec<_>>(),
        Err(problem) => return (lines, Some(problem)),
    };
    match change_keeping_first(hooks, dry, |text| codex_hooks::remove(text).map(|done| done.map(|(changed, _)| changed))) {
        Ok(done) => lines.push(done.says(hooks, TOOK, HAS_NONE)),
        Err(problem) => return (lines, Some(problem)),
    }
    match change_keeping_first(config, dry, |text| codex_hooks::forget(text, &keys)) {
        Ok(done) if done.nothing() => {}
        Ok(done) => lines.push(done.says(config, "took what Codex was told about Cursio's hooks out of", "")),
        Err(problem) => return (lines, Some(problem)),
    }
    (lines, None)
}

/// What a press of Trust did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trusted {
    /// How many hooks Codex was told to trust.
    pub told: usize,
    /// How many of the ones asked for were not as they had been shown (the file was changed, or Codex was told in between): they were left alone.
    pub gone: usize,
}

/// Tells Codex to trust the hooks of `hooks.json` that a person looked at and pressed Trust on: each is asked for by its key and the hash it had when it was shown. Both files are read
/// again here, and a hook that is not among the skipped ones as they stand now, or that is not what it was, is left alone and counted in `gone`: what is trusted is what the person saw. Only
/// the lines of Codex's own `hooks.state` for those hooks are written (`codex_hooks::trust`, which checks that nothing else of the config changed), and the copy of the config that Cursio
/// keeps beside it is made the first time (`change_keeping_first`).
pub(crate) fn codex_trust_hooks(hooks: &Path, config: &Path, asked: &[(String, String)]) -> Result<Trusted, String> {
    let hooks_text = read_for_status(hooks)?;
    let config_text = read_for_status(config)?;
    let now = codex_hooks::skipped_hooks(hooks, hooks_text.as_deref(), config_text.as_deref()).map_err(|problem| format!("{} or {} {problem}", hooks.display(), config.display()))?;
    let mut wanted = Vec::new();
    let mut gone = 0;
    for (key, hash) in asked {
        match now.iter().find(|one| one.key == *key && one.hash == *hash) {
            Some(one) => wanted.push(codex_hooks::Mine { event: one.event.clone(), key: one.key.clone(), hash: one.hash.clone() }),
            None => gone += 1,
        }
    }
    if !wanted.is_empty() {
        change_keeping_first(config, false, |text| codex_hooks::trust(text, &wanted))?;
    }
    Ok(Trusted { told: wanted.len(), gone })
}

pub(crate) fn status_codex(hooks: &Path, config: &Path) -> Result<String, String> {
    let hooks_text = read_for_status(hooks)?;
    let config_text = read_for_status(config)?;
    let standing = codex_hooks::standing(hooks, hooks_text.as_deref(), config, config_text.as_deref())?;
    let old = if standing.notify {
        format!(" (and a `notify` line of Cursio's from before there were hooks in {}; uninstall takes it out)", shown(config))
    } else {
        String::new()
    };
    Ok(if standing.present == 0 {
        format!("no hooks in {}{old}", shown(hooks))
    } else if standing.present < CODEX_EVENTS.len() {
        format!(
            "only some hooks in {} ({} of {}); `cursio hooks install codex` adds the rest{old}",
            shown(hooks),
            standing.present,
            CODEX_EVENTS.len()
        )
    } else if standing.trusted < standing.hooks {
        format!(
            "installed in {}, but Codex skips {} of them until it is told to trust them: \
             `cursio hooks install codex` records that (or look at them in Codex's /hooks){old}",
            shown(hooks),
            standing.hooks - standing.trusted
        )
    } else {
        format!("installed in {}, and Codex trusts them{old}", shown(hooks))
    })
}

impl VendorSessionStore for CodexSessions {
    fn home_in<'a>(&self, homes: &'a Homes) -> &'a Path {
        &homes.codex
    }

    fn profile_sessions_dir(&self, dir: &Path) -> PathBuf {
        dir.join("sessions")
    }

    fn session_exists(&self, home: &Path, session_id: &str) -> bool {
        codex_session_exists(home, session_id)
    }

    fn sessions(&self, roots: &[PathBuf], home: &Path, now: SystemTime, going: bool, reach: Reach<'_>) -> Vec<Past> {
        codex_sessions(roots, home, now, going, reach)
    }

    fn new_fold(&self) -> Box<dyn SessionFold> {
        Box::new(CodexFold::default())
    }

    fn handoff_line(&self, line: &Value, into: &mut crate::handoff::Builder) {
        codex_handoff_line(line, into);
    }

    fn thread_store(&self) -> Option<&'static super::session_facts::ThreadStore> {
        Some(&THREAD_STORE)
    }
}

/// Codex's thread store, which `codex migrate-rollouts` fills from the legacy rollouts ("Inspect or migrate legacy local sessions to paginated thread
/// history": its own `--help`) and whose SQLite databases `migrate-nfs-db` names. The files watched are its state database, `state_<n>.sqlite` (the one
/// whose table `threads` `sessions::codex` already reads for the names of Codex Desktop's threads), and the `-wal` file that a database in the
/// write-ahead mode has beside it, directly in its home. What is NOT KNOWN is whether the paginated history is kept in that very file: no home that has
/// the store was at hand to look at the names of. A name that does not exist makes the canary silent and never wrong, so the first look at a real home
/// with the store (`cursio doctor --session codex ID` for a session that Codex has just made) is what shows whether this is the file, and the names
/// here are the one place to mend if it is not.
pub const THREAD_STORE: super::session_facts::ThreadStore = super::session_facts::ThreadStore {
    files: &[
        super::session_facts::NameShape { begins: "state_", ends: ".sqlite" },
        super::session_facts::NameShape { begins: "state_", ends: ".sqlite-wal" },
    ],
    slack_secs: 60,
    source: "codex --help (migrate-rollouts, migrate-nfs-db) and sessions::codex (state_<n>.sqlite); not seen on a home that has the paginated store",
};

/// Whether `session_id` exists under `home/sessions/**/*.jsonl`, or `*.jsonl.zst` where Codex packed it (returns `true` if `sessions/` is absent or empty).
pub(crate) fn codex_session_exists(home: &Path, session_id: &str) -> bool {
    let sessions = home.join("sessions");
    if !sessions.is_dir() {
        return true;
    }
    fn walk_codex(dir: &Path, session: &str, depth: usize, any_files: &mut bool) -> bool {
        if depth > 4 {
            return false;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return false;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if walk_codex(&path, session, depth + 1, any_files) {
                    return true;
                }
            } else if path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".jsonl") || n.ends_with(".jsonl.zst")) {
                *any_files = true;
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.contains(session))
                {
                    return true;
                }
            }
        }
        false
    }
    let mut any_files = false;
    let found = walk_codex(&sessions, session_id, 0, &mut any_files);
    found || !any_files
}

/// The sessions of Codex of a project (see `codex` for what is read, and what Codex Desktop says of them).
pub(crate) fn codex_sessions(roots: &[PathBuf], home: &Path, now: SystemTime, going: bool, reach: Reach<'_>) -> Vec<Past> {
    codex_store::sessions(home, codex_store::Ask { roots: Some(roots), going, archived: false, within: None, reach }, now)
}

/// Every session of Codex that is over, in whatever folder it was in, the newest first, at most `most` of them and only the ones
/// written to within `within` (any, when none). Where `earlier` lists a project's, this is for everything done with Codex.
pub fn all_codex(home: &Path, most: usize, within: Option<Duration>, now: SystemTime) -> Vec<Past> {
    codex_store::all(home, most, within, now, false)
}

/// The same, with the sessions that Codex has put away among them (`Past::archived` tells which).
pub fn all_codex_archived(home: &Path, most: usize, within: Option<Duration>, now: SystemTime) -> Vec<Past> {
    codex_store::all(home, most, within, now, true)
}

/// Codex says how much it used so far, again and again: the last is all of it. What each turn added to it is what the model of that
/// turn used (`turn_context` says which model a turn runs on, and a total that is said after it is of it).
#[derive(Default)]
pub(crate) struct CodexFold {
    /// The last total that was said.
    total: Option<Usage>,
    /// The model of the turn that is on, if it said one.
    model: Option<String>,
    /// What each model added to the total, which add up to it (none: what was added before any turn said its model).
    parts: Vec<ByModel>,
    said: Option<String>,
}

impl SessionFold for CodexFold {
    fn line(&mut self, text: &str) {
        if text.contains("\"total_token_usage\"") {
            self.counted(text);
        } else if text.contains("\"agent_message\"")
            && let Ok(line) = serde_json::from_str::<Value>(text)
            && let Some(payload) = line.get("payload")
            && payload.get("type").and_then(Value::as_str) == Some("agent_message")
            && let Some(words) = payload.get("message").and_then(Value::as_str).filter(|words| !words.trim().is_empty())
        {
            self.said = Some(words.to_string());
        } else if text.contains("\"turn_context\"")
            && let Ok(line) = serde_json::from_str::<Value>(text)
            && line.get("type").and_then(Value::as_str) == Some("turn_context")
        {
            // A turn that says no model is not the one before it.
            self.model = line
                .get("payload")
                .and_then(|payload| payload.get("model"))
                .and_then(Value::as_str)
                .and_then(model_named)
                .map(str::to_string);
        }
    }

    fn done(self: Box<Self>) -> (Option<Usage>, Vec<ByModel>, Option<String>) {
        let models = parts_of(self.parts.into_iter().map(|part| (part.model, part.usage)));
        (self.total, models, self.said)
    }
}

impl CodexFold {
    /// A line with a total in it: what it adds to the one before is what the model of the turn used.
    fn counted(&mut self, text: &str) {
        let Ok(line) = serde_json::from_str::<Value>(text) else { return };
        let Some(total) = line.get("payload").and_then(|payload| payload.get("info")).and_then(|info| info.get("total_token_usage")) else {
            return;
        };
        let cached = count(total, "cached_input_tokens");
        let now = Usage { fresh: count(total, "input_tokens").saturating_sub(cached), out: count(total, "output_tokens"), cached, ..Default::default() };
        let before = self.total.unwrap_or_default();
        // Totals only grow. One that is less than the one before is a count that began again: what is in it is all of the session
        // that there is, as it always was, and what was told before it is not in it.
        let grew = now.fresh >= before.fresh && now.out >= before.out && now.cached >= before.cached;
        let added = if grew {
            Usage { fresh: now.fresh - before.fresh, out: now.out - before.out, cached: now.cached - before.cached, ..Default::default() }
        } else {
            self.parts.clear();
            now
        };
        self.total = Some(now);
        if added.total() > 0 || added.cached > 0 {
            add_part(&mut self.parts, self.model.clone(), added);
        }
    }
}

pub(crate) fn codex_handoff_line(line: &Value, into: &mut crate::handoff::Builder) {
    let kind = line.get("type").and_then(Value::as_str).unwrap_or_default();
    if kind != "response_item" {
        return;
    }
    let payload = line.get("payload").unwrap_or(&Value::Null);
    match payload.get("type").and_then(Value::as_str) {
        Some("message") => {
            let said = crate::handoff::words_of(payload.get("content").unwrap_or(&Value::Null));
            match payload.get("role").and_then(Value::as_str) {
                Some("user") if !said.trim().is_empty() && !crate::handoff::is_added(&said) => into.asked(&said),
                Some("assistant") => into.said(&said),
                _ => {}
            }
        }
        Some("function_call" | "custom_tool_call") => {
            let name = payload.get("name").and_then(Value::as_str).unwrap_or_default();
            let given = payload
                .get("arguments")
                .or_else(|| payload.get("input"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            if name == "update_plan" {
                if let Ok(arguments) = serde_json::from_str::<Value>(given) {
                    into.planned(&crate::handoff::steps_in(arguments.get("plan").unwrap_or(&Value::Null)));
                }
            } else {
                // A patch is the text of the call itself (a custom tool, `apply_patch`), or a string inside its JSON
                // arguments (a shell call that runs it): its lines say which files it touches.
                crate::handoff::patched_files(given, into);
                if let Ok(arguments) = serde_json::from_str::<Value>(given) {
                    let mut texts = Vec::new();
                    crate::handoff::strings_in(&arguments, &mut texts);
                    for text in texts.into_iter().take(20) {
                        crate::handoff::patched_files(text, into);
                    }
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::{backup_path, hooked_in_folder};

    fn state(state: AgentState, message: Option<&str>) -> Verdict {
        Verdict::state(state, message.map(str::to_string))
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-codex-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    // What Codex 0.160 really sent a hook, from a run of it: the same
    // fields as Claude Code's, and its own names for what it uses.
    fn real(event: &str) -> Value {
        let mut report = json!({
            "session_id": "01a116de-20ee-7c10-acd5-216bcb088237",
            "transcript_path": "/tmp/codex/sessions/rollout.jsonl",
            "cwd": "/private/tmp/work",
            "model": "gpt-6.1-sol",
            "permission_mode": "default",
        });
        // Only what happens in a turn says which turn.
        if !matches!(event, "SessionStart" | "SessionEnd") {
            report["turn_id"] = json!("01a116de-215e-7bc0-960c-ebfae1ca6082");
        }
        let extra = match event {
            "SessionStart" => json!({ "hook_event_name": event, "source": "startup" }),
            "UserPromptSubmit" => json!({
                "hook_event_name": event,
                "prompt": "Run the shell command: echo hello. Then reply with exactly: done",
            }),
            "PostToolUse" => json!({
                "hook_event_name": event,
                "tool_name": "Bash",
                "tool_input": { "command": "echo hello" },
                "tool_response": "hello\n",
                "tool_use_id": "exec-193ab019-8524-4d52-b8e5-3150f829adea",
            }),
            "ApplyPatch" => json!({
                "hook_event_name": "PostToolUse",
                "tool_name": "apply_patch",
                "tool_input": {
                    "command": "*** Begin Patch\n*** Add File: /private/tmp/work/note.txt\n+hi\n*** End Patch",
                },
                "tool_response": "Exit code: 0\nOutput:\nSuccess. Updated the following files:\nA /private/tmp/work/note.txt\n",
            }),
            "Stop" => json!({ "hook_event_name": event, "stop_hook_active": false, "last_assistant_message": "done" }),
            "SessionEnd" => json!({ "hook_event_name": event, "reason": "other" }),
            other => panic!("{other}"),
        };
        for (key, value) in extra.as_object().unwrap() {
            report[key] = value.clone();
        }
        report
    }

    #[test]
    fn codex_turn_complete_is_done_with_what_it_said() {
        assert_eq!(
            codex(&json!({
                "type": "agent-turn-complete",
                "thread-id": "abc",
                "turn-id": "1",
                "cwd": "/tmp",
                "input-messages": ["fix it"],
                "last-assistant-message": "Fixed the test.",
            })),
            Verdict::Say(Told {
                state: Some(AgentState::Done),
                message: Some("Fixed the test.".into()),
                task: Some("fix it".into()),
                activity: None,
                agent: None,
                subagent: None,
                session: None,
                act: None,
                background: None,
            })
        );
        assert_eq!(
            codex(&json!({"type": "agent-turn-complete"})),
            state(AgentState::Done, None)
        );
    }

    #[test]
    fn codex_hooks_say_what_claudes_say() {
        assert_eq!(codex(&real("SessionStart")), Verdict::Clear);
        assert_eq!(codex(&real("SessionEnd")), Verdict::Clear);
        assert_eq!(
            codex(&real("UserPromptSubmit")),
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                task: Some("Run the shell command: echo hello. Then reply with exactly: done".into()),
                ..Told::default()
            })
        );
        assert_eq!(
            codex(&real("PostToolUse")),
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                activity: Some("Ran echo hello".into()),
                ..Told::default()
            })
        );
        assert_eq!(codex(&real("Stop")), state(AgentState::Done, Some("done")));
        // Escape in the middle of a turn: no `Stop` comes, `Interrupt` does.
        assert_eq!(
            codex(&json!({ "hook_event_name": "Interrupt", "session_id": "x", "turn_id": "y" })),
            state(AgentState::Done, Some("Interrupted"))
        );
    }

    #[test]
    fn codex_patches_are_told_by_the_files() {
        let did = |patch: &str| match codex(&json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "apply_patch",
            "tool_input": { "command": patch },
        })) {
            Verdict::Say(told) => told.activity,
            other => panic!("{other:?}"),
        };
        assert_eq!(did("*** Begin Patch\n*** Add File: /a/b/note.txt\n+hi\n*** End Patch").as_deref(), Some("Wrote note.txt"));
        assert_eq!(did("*** Begin Patch\n*** Update File: src/lib.rs\n@@\n-a\n+b\n*** End Patch").as_deref(), Some("Edited lib.rs"));
        assert_eq!(did("*** Begin Patch\n*** Delete File: old.rs\n*** End Patch").as_deref(), Some("Deleted old.rs"));
        assert_eq!(
            did("*** Begin Patch\n*** Update File: a.rs\n*** Add File: b.rs\n*** Delete File: c.rs\n*** End Patch").as_deref(),
            Some("Edited 3 files")
        );
        assert_eq!(did("not a patch").as_deref(), Some("Edited files"));
        assert_eq!(real("ApplyPatch")["tool_name"], "apply_patch");
        assert_eq!(
            codex(&real("ApplyPatch")),
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                activity: Some("Wrote note.txt".into()),
                ..Told::default()
            })
        );
    }

    #[test]
    fn codex_asking_is_waiting_with_its_reason_or_the_tool() {
        assert_eq!(
            codex(&json!({
                "hook_event_name": "PermissionRequest",
                "tool_name": "Bash",
                "tool_input": { "command": "touch /etc/x", "description": "Do you want to allow writing outside the workspace?" },
            })),
            state(AgentState::Waiting, Some("Do you want to allow writing outside the workspace?"))
        );
        assert_eq!(
            codex(&json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}})),
            state(AgentState::Waiting, Some("Wants to use Bash"))
        );
        assert_eq!(
            codex(&json!({"hook_event_name": "PermissionRequest", "tool_name": "mcp__fs__read", "tool_input": {"description": " "}})),
            state(AgentState::Waiting, Some("Wants to use mcp__fs__read"))
        );
        assert_eq!(
            codex(&json!({"hook_event_name": "PermissionRequest"})),
            state(AgentState::Waiting, Some("Wants a permission"))
        );
        // What a Codex of the future has, and this does not know, is left.
        assert_eq!(codex(&json!({"hook_event_name": "SomethingNew"})), Verdict::Nothing);
        assert_eq!(codex(&json!({"hook_event_name": "SubagentStop"})), Verdict::Nothing);
    }

    #[cfg(unix)]
    #[test]
    fn the_folder_is_named_the_way_codex_names_it() {
        let dir = std::env::temp_dir().join(format!("cursio-named-{}", std::process::id()));
        let real = dir.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let link = dir.join("link");
        crate::os_fs::symlink(&real, &link).unwrap();
        let resolved = crate::os_fs::canonical(&real).unwrap();
        // Given in CODEX_HOME: followed to where it is.
        assert_eq!(named_folder(link.clone(), true), resolved);
        assert_eq!(named_folder(real.clone(), true), resolved);
        // The default is taken as it is, a link or not.
        assert_eq!(named_folder(link.clone(), false), link);
        // A folder that is not there yet is named as it was given.
        assert_eq!(named_folder(dir.join("nowhere"), true), dir.join("nowhere"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn codex_has_cursio_hooks_trusted_or_not_or_none() {
        let dir = folder("codex");
        let hooks = dir.join("hooks.json");
        let config = dir.join("config.toml");
        assert_eq!(hooked_in_folder("codex", &dir.join("nowhere")).0, Hooked::NotHere);
        assert_eq!(hooked_in_folder("codex", &dir).0, Hooked::No, "a folder and no files");
        std::fs::write(&config, "model = \"o3\"\n").unwrap();
        assert_eq!(hooked_in_folder("codex", &dir).0, Hooked::No);

        // In hooks.json, and Codex has not been told to trust them.
        let text = codex_hooks::add(None).unwrap().unwrap().0;
        std::fs::write(&hooks, &text).unwrap();
        let (state, place) = hooked_in_folder("codex", &dir);
        assert_eq!(state, Hooked::Untrusted(CODEX_EVENTS.len()));
        assert!(place.ends_with("hooks.json"), "{place}");

        // Told.
        let told = codex_hooks::trust(Some("model = \"o3\"\n"), &codex_hooks::mine(&hooks, Some(&text)).unwrap())
            .unwrap()
            .unwrap();
        std::fs::write(&config, &told).unwrap();
        assert_eq!(hooked_in_folder("codex", &dir).0, Hooked::Yes);

        // Some of them: the others are what is missing.
        let mut value: Value = serde_json::from_str(&text).unwrap();
        value["hooks"].as_object_mut().unwrap().shift_remove("Stop");
        std::fs::write(&hooks, serde_json::to_string(&value).unwrap()).unwrap();
        assert_eq!(hooked_in_folder("codex", &dir).0, Hooked::Partly(CODEX_EVENTS.len() - 1, CODEX_EVENTS.len()));

        // What cannot be read is said, and left as it was.
        std::fs::write(&hooks, "{ not json").unwrap();
        assert!(matches!(hooked_in_folder("codex", &dir).0, Hooked::Unreadable(problem) if problem.contains("not valid JSON")));
        std::fs::write(&hooks, &text).unwrap();
        std::fs::write(&config, "= broken").unwrap();
        assert!(matches!(hooked_in_folder("codex", &dir).0, Hooked::Unreadable(problem) if problem.contains("not valid TOML")));
        assert_eq!(std::fs::read_to_string(&config).unwrap(), "= broken");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What an earlier Cursio put in Codex's config, before Codex had hooks.
    const OLD_NOTIFY: &str = r#"notify = ["sh", "-c", "[ -z \"$CURSIO_BIN\" ] || \"$CURSIO_BIN\" hook codex \"$1\"", "cursio"]"#;

    #[test]
    fn the_notify_line_of_an_earlier_cursio_is_noticed_and_given_back() {
        let before = "# my settings\nmodel = \"o3\"\n\n[profiles.fast]\nmodel = \"mini\"\n";
        let with = format!("# my settings\nmodel = \"o3\"\n{OLD_NOTIFY}\n\n[profiles.fast]\nmodel = \"mini\"\n");
        assert_eq!(notify_is_ours(&toml::from_str(&with).unwrap()), Some(true));
        let removed = codex_remove(Some(&with)).unwrap().unwrap();
        let table: toml::Table = toml::from_str(&removed).unwrap();
        let original: toml::Table = toml::from_str(before).unwrap();
        assert_eq!(table, original);
        assert!(removed.starts_with("# my settings\nmodel"));
        assert_eq!(codex_remove(Some(&removed)).unwrap(), None);
        assert_eq!(codex_remove(None).unwrap(), None);
    }

    #[test]
    fn a_notify_of_somebody_elses_is_left_alone() {
        let before = "notify = [\"python3\", \"/home/me/notify.py\"]\n";
        assert_eq!(notify_is_ours(&toml::from_str(before).unwrap()), Some(false));
        assert_eq!(codex_remove(Some(before)).unwrap(), None);
        assert_eq!(notify_is_ours(&toml::from_str("model = \"o3\"").unwrap()), None);
        // A notify in a section is a different key.
        let nested = format!("[tui]\n{OLD_NOTIFY}\n");
        assert_eq!(codex_remove(Some(&nested)).unwrap(), None);
        // One that is written over several lines is not Cursio's to cut.
        let several = "notify = [\n  \"sh\", \"-c\",\n  \"[ -z $CURSIO_BIN ] || $CURSIO_BIN hook codex\",\n]\n";
        let error = codex_remove(Some(several)).unwrap_err();
        assert!(error.contains("remove it by hand"), "{error}");
        assert!(codex_remove(Some("model = ")).unwrap_err().contains("not valid TOML"));
    }

    #[test]
    fn codex_gets_its_hooks_and_the_trust_for_them_and_gives_both_back() {
        let dir = folder("codex-flow");
        let hooks = dir.join("hooks.json");
        let config = dir.join("config.toml");
        let mine = r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "say done"}]}]}}"#;
        std::fs::write(&hooks, mine).unwrap();
        std::fs::write(&config, "model = \"o3\"\n").unwrap();

        // Saying what would be done changes nothing.
        let (lines, problem) = codex_install(&hooks, &config, true, true);
        assert_eq!(problem, None);
        assert!(lines.len() == 2 && lines.iter().all(|line| line.starts_with("would change")), "{lines:?}");
        assert_eq!(read(&hooks), mine);
        assert_eq!(read(&config), "model = \"o3\"\n");
        assert!(!backup_path(&hooks).exists());

        // For real: both files, each kept as it was.
        let (lines, problem) = codex_install(&hooks, &config, false, true);
        assert_eq!(problem, None);
        assert!(lines[0].starts_with("added Cursio's hooks to") && lines[0].contains("is kept in"), "{lines:?}");
        assert!(lines[1].starts_with("recorded that Codex trusts Cursio's hooks in"), "{lines:?}");
        assert!(lines[2].contains("from its next session"), "{lines:?}");
        assert_eq!(read(&backup_path(&hooks)), mine);
        assert_eq!(read(&backup_path(&config)), "model = \"o3\"\n");
        assert_eq!(hooked_in_folder("codex", &dir).0, Hooked::Yes);
        let value: Value = serde_json::from_str(&read(&hooks)).unwrap();
        assert_eq!(value["hooks"]["Stop"][0]["hooks"][0]["command"], "say done", "the user's own is first");
        assert_eq!(value["hooks"]["Stop"].as_array().unwrap().len(), 2);
        let status = status_codex(&hooks, &config).unwrap();
        assert!(status.contains("installed in") && status.contains("Codex trusts them"), "{status}");

        // Again: nothing is left to do.
        let (lines, problem) = codex_install(&hooks, &config, false, true);
        assert_eq!(problem, None);
        assert!(lines[0].contains("already has Cursio's hooks"), "{lines:?}");
        assert!(lines[1].contains("already has Cursio's hooks trusted"), "{lines:?}");
        assert_eq!(lines.len(), 2, "{lines:?}");

        // Taking them out: both files are as they were, but for what they are.
        let (lines, problem) = codex_uninstall(&hooks, &config, false);
        assert_eq!(problem, None);
        assert!(lines[0].starts_with("took Cursio's hooks out of"), "{lines:?}");
        assert!(lines[1].starts_with("took what Codex was told about Cursio's hooks out of"), "{lines:?}");
        assert_eq!(serde_json::from_str::<Value>(&read(&hooks)).unwrap(), serde_json::from_str::<Value>(mine).unwrap());
        assert_eq!(read(&config), "model = \"o3\"\n");
        assert_eq!(hooked_in_folder("codex", &dir).0, Hooked::No);
        // And again: there is nothing, and the config is not even mentioned.
        let (lines, problem) = codex_uninstall(&hooks, &config, false);
        assert_eq!(problem, None);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("has none of Cursio's hooks"), "{lines:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn codex_can_be_given_the_hooks_and_left_to_trust_them_itself() {
        let dir = folder("codex-notrust");
        let hooks = dir.join("hooks.json");
        let config = dir.join("config.toml");
        std::fs::write(&config, "model = \"o3\"\n").unwrap();
        let (lines, problem) = codex_install(&hooks, &config, false, false);
        assert_eq!(problem, None);
        assert!(lines[0].starts_with("added Cursio's hooks to") && lines[0].contains("a new file"), "{lines:?}");
        assert!(lines[1].contains("/hooks"), "{lines:?}");
        assert_eq!(read(&config), "model = \"o3\"\n", "the config is not touched");
        assert!(!backup_path(&config).exists());
        assert_eq!(hooked_in_folder("codex", &dir).0, Hooked::Untrusted(CODEX_EVENTS.len()));
        let status = status_codex(&hooks, &config).unwrap();
        assert!(status.contains(&format!("skips {} of them until it is told to trust them", CODEX_EVENTS.len())), "{status}");
        assert!(status.contains("cursio hooks install codex"), "{status}");
        // Later, with the trust: the hooks are there already, the trust is new.
        let (lines, problem) = codex_install(&hooks, &config, false, true);
        assert_eq!(problem, None);
        assert!(lines[0].contains("already has Cursio's hooks"), "{lines:?}");
        assert!(lines[1].starts_with("recorded that Codex trusts"), "{lines:?}");
        assert_eq!(hooked_in_folder("codex", &dir).0, Hooked::Yes);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_config_codex_cannot_be_told_in_leaves_the_hooks_in_and_says_so() {
        let dir = folder("codex-broken");
        let hooks = dir.join("hooks.json");
        let config = dir.join("config.toml");
        std::fs::write(&config, "model = ").unwrap();
        let (lines, problem) = codex_install(&hooks, &config, false, true);
        assert!(problem.is_some_and(|problem| problem.contains("not valid TOML")));
        assert!(lines[0].starts_with("added Cursio's hooks to"), "{lines:?}");
        assert!(lines[1].contains("was not told to trust them"), "{lines:?}");
        assert_eq!(read(&config), "model = ", "left as it was");
        // A hooks.json that cannot be read is where it stops.
        std::fs::write(&hooks, "{ nope").unwrap();
        let (lines, problem) = codex_install(&hooks, &config, false, true);
        assert!(lines.is_empty());
        assert!(problem.is_some_and(|problem| problem.contains("not valid JSON")));
        assert_eq!(read(&hooks), "{ nope");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_an_earlier_cursio_left_in_the_config_goes_when_the_hooks_do() {
        let dir = folder("codex-old");
        let hooks = dir.join("hooks.json");
        let config = dir.join("config.toml");
        std::fs::write(&config, format!("model = \"o3\"\n{OLD_NOTIFY}\n")).unwrap();
        let status = status_codex(&hooks, &config).unwrap();
        assert!(status.starts_with("no hooks in") && status.contains("`notify` line of Cursio's"), "{status}");
        codex_install(&hooks, &config, false, true);
        assert!(read(&config).contains("notify"), "installing adds, and takes nothing out");
        codex_uninstall(&hooks, &config, false);
        let after = read(&config);
        assert!(!after.contains("notify") && !after.contains("hooks.state"), "{after}");
        assert!(after.contains("model = \"o3\""));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
