//! Vendor specification for Cursor Agent.

use super::{McpConfigShape, VendorAcpQuirks, VendorAskedStore, VendorHooks, VendorId, VendorSpec};
use super::settings_sheet::{FileFormat, KeyKind, Rule, SettingKey, SettingsFile, project_file, word};
use super::SettingsSheet;
use crate::hooks::{Told, Verdict, first_text, other_step, pretty_json, run_for, step, text};
use crate::install::{Hooked, is_ours, json_command, parse_json, pretty, read_for_status, shown, status_json};
use crate::procinfo;
use crate::sessions::{Past, Product, Reach};
use crate::wire::{AgentState, SubagentNote};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub struct CursorHooks;
pub static HOOKS: CursorHooks = CursorHooks;
pub struct CursorSessions;
pub static SESSIONS: CursorSessions = CursorSessions;

pub struct CursorQuirks;
pub static QUIRKS: CursorQuirks = CursorQuirks;

pub mod kind;

use super::effort_look::{EffortLook, Handle, Hue, Ramp, Show};
/// What Cursor Agent keeps of the seven kinds of the Customize view and where (`customize.rs`): skills from its own folders, `.agents/skills`, and, for
/// compatibility, those of Claude Code and Codex (`cursor_skills.md`); `skills-cursor` is what its own installer fills. Its plugins are the ones it
/// caches (`plugins/cache/<marketplace>/<plugin>`). It has subagents (`/create-subagent`, `cursor_skills.md`), with no folder that was read.
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, HOOKS_FLAT, MD, MD_MDC, Place, Shape, Spot};
    Customize {
        skills: Cell::Has(
            Place::of(&[
                Spot::slash(Base::Agent, "skills", Shape::SkillDirs),
                Spot::slash(Base::Project, ".cursor/skills", Shape::SkillDirs),
                Spot::new(Base::BuiltIn, "skills-cursor", Shape::SkillDirs),
            ])
            .also(&[VendorId::Claude, VendorId::Codex])
            .shared(),
        ),
        servers: Cell::Has(Place::FROM_CARD),
        rules: Cell::Has(Place::of(&[Spot::slash(Base::Project, ".cursor/rules", MD_MDC)]).shared()),
        commands: Cell::Has(Place::of(&[Spot::new(Base::Agent, "commands", MD), Spot::slash(Base::Project, ".cursor/commands", MD)])),
        hooks: Cell::Has(Place::of(&[Spot::new(Base::Agent, "hooks.json", HOOKS_FLAT), Spot::new(Base::Project, ".cursor/hooks.json", HOOKS_FLAT)])),
        subagents: Cell::Unknown,
        plugins: Cell::Has(Place::of(&[Spot::new(Base::Agent, "plugins/cache", Shape::PluginCache)])),
        unread: &[],
    }
};

/// What Cursor Agent's own screen takes where Settings reaches it too (`own_screen`): its screen has `/logout`, `/mcp`, `/plugin` and `/rule`.
const OWN_SCREEN: super::own_screen::OwnScreen = super::own_screen::OwnScreen {
    sign_out: super::own_screen::SignOut::Screen("/logout"),
    servers: super::own_screen::Way::Screen("/mcp"),
    plugins: super::own_screen::Way::Screen("/plugin"),
    rules: super::own_screen::Way::Screen("/rule"),
    hooks: super::own_screen::Way::Unknown,
    allowed: super::own_screen::Way::Unknown,
    tasks: super::own_screen::Way::Screen("/jobs"),
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Cursor,
    key: "cursor",
    display_name: "Cursor Agent",
    chip_label: "Cursor",
    tui_binary: "cursor-agent",
    binaries: &["cursor-agent", "cursor-acp"],
    aliases: &[],
    default_acp_command: Some("cursor-agent acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some(""),
    config_env_var: Some("CURSOR_CONFIG_DIR"),
    config_env_vars: &["CURSOR_CONFIG_DIR"],
    default_home_rel: ".cursor",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-cursor.svg",
    mcp_config_rel: Some("mcp.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    mcp_cli_setup: None,
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[".cursor/mcp.json"],
    mcp_has_embedded_projects_table: false,
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: true,
    prompt_folders: &[("commands", false)],
    hooks: Some(&HOOKS),
    sessions: None,
    acp_quirks: &QUIRKS,
    asked_sessions: Some(&SESSIONS),
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "Cursor.app's Cursor.icns: a #14110A tile with a cube of white and greys and no hue, so the mark is drawn in the text's colour",
    },
    settings_sheet: Some(&SHEET),
    // Cursor: graphite and white, as its mark has no hue (see `mark`); rings of light, as a cube has no front.
    effort_look: EffortLook {
        word: None,
        rainbow: false,
        show: Show::Pulse,
        handle: Handle::Square,
        dark: Hue { base: 0xB8B8B8, glow: 0xFFFFFF },
        light: Hue { base: 0x3A3A3A, glow: 0x8A8A8A },
        ramp: Ramp::Dots,
    },
    // The words of a start line that raise it, and what it is at least: `POWER` below (b191). `approvalMode` is a key of its settings file and
    // not a word of a start line.
    power: POWER,
    // The newest Cursor Agent is a date and a hash (`2026.11.13-eacade1`) written into the address that its install script downloads from, so
    // the feed is that script: one plain GET of `https://cursor.com/install`, the line that has the marker in it, the text after the marker up to
    // the next `/`. Two such builds are told by their day (`update_version::is_newer`: the same day with another hash is not newer).
    update_feed: super::update_feed::Feed::Script { url: "https://cursor.com/install", marker: "https://downloads.cursor.com/lab/" },
    // Named by `cursor-agent --help` (the task build34_update_notices_agents, looked at on 2026-10-25). The row of a newer build has this line as
    // its button.
    update_line: Some("cursor-agent update"),
    update_major: None,
    // Its mode `ask` ("Q&A mode - no edits or command execution"), the one of its two read-only modes that is made for a question; `plan` is for
    // designing before an implementation.
    side: Some(super::side::SideWay {
        setting: "mode",
        value: "ask",
        held: super::side::Held::Refuses,
        words: "Q&A mode - no edits or command execution",
        source: "chat_options.rs, fixtures::cursor_select (the mode `ask`)",
        at_work: super::side::AT_WORK_NOT_SEEN,
        flags: super::side::NO_FLAGS,
        answers_itself: false,
        // The unified program says no `fork` among its `sessionCapabilities` (`list`, `resume`, `close`: `acp_frames.jsonl` of the 2.0.9 recording), so its side is a new session with a brief.
        seeded: true,
        caveat: None,
    }),
    // The recorded handshake of `cursor-agent acp` says `loadSession: true` (`traces/cursor`), and its `session/list` is what the card
    // reads.
    wake: super::wake::Wake::Load,
    // The real Cursor Agent says `mcpCapabilities` `{"http": true, "sse": true}` in `initialize` (read on 2026-11-19 with no sign-in): it takes a tool
    // server at an address, and it starts programs all the same (`refuses_programs` stays false, so the person's Library programs go beside the
    // address). The address is the one way in that leads back to the Thread, and the question tool is only there. This line and the one under it
    // are one change (`tools_door_tests`): if a real Cursor ever refuses the address in `session/new`, both go back to `Stdio` and `false` together.
    tools_door: super::ToolsDoor::Http,
    // Cursor's own older program: four real turns of 2026-11-19 (in its default mode and in `plan`, with Cursio's tools off and on) asked it for a question
    // with three ticks and a line of the person's own: in every mode it said that `AskQuestion` "isn't available in this session (not in the cursor toolset)"
    // and asked in a paragraph of its reply, never with a card, and where Cursio's tools were on its model looked for Cursio's `ask_user_question` and the call was
    // "not found", because this card gave it none. So it has no question tool in ANY mode (`question_tool_in_one_mode` stays `None`: the words of
    // Cursio's tool name no mode) and Cursio gives it its own, as for dsh and Codex. The unified program has its own (the real run of 2026-12-11), and the
    // quirk `asks_by_itself` says so for the computer that has it, so that its model hears of ONE question tool: this flag is for the program that has none.
    // The path of its own `cursor/ask_question` (`handle_custom_rpc` below) is the program's way of asking and has its cards.
    lacks_question_tool: true,
    install: &[super::first_hour::InstallWay { label: "curl", line: "curl https://cursor.com/install -fsS | bash", note: "" }],
    sign_in: "cursor-agent login",
    known_bad: &[],
    first_screen: super::first_hour::FirstScreen {
        gives: "Shows when it works and when it is done. When it asks you, Cursio reads that off its screen; as a Thread it asks exactly",
        tells_when_it_asks: false,
        needs_its_program: true,
        // Its login lives in the system keychain, which is never asked, so no file says it: its own `status` (its reference: "View authentication status", alias `whoami`) does. It ends 0
        // whether the person is signed in or not, so its words are read (`sign_in_status::cursor`).
        signed_in: super::first_hour::SignedIn { vars: &["CURSOR_API_KEY"], command: Some(&["status"]), reads: super::first_hour::Reads::Cursor, ..super::first_hour::SignedIn::NOTHING },
        ..super::first_hour::FirstScreen::STANDARD
    },
    terminal_model_flag: Some("--model"),
    session: super::session_facts::SessionFacts {
        // Cursor Agent's `--resume` takes the id of the chat, which is the session its ACP server lists.
        resume_words: &["cursor-agent", "--resume"],
        format: None,
        // Cursor's own program has no word that forks on its screen. The unified one has `--fork-session` beside `--resume` (its help), which is `kind::UNIFIED`'s, and the route of a fork asks the
        // kind that is on the computer (`VendorSpec::fork_for`), so this stays what the older program says.
        fork: super::session_facts::ForkOnScreen::No,
        native_source: Some(crate::library::NativeSource::Cursor),
        wire: "cursor",
        in_a_thread: super::session_facts::InAThread::Never,
        fork_at_a_message: false,
    },
    mcp_install: true,
    extension: None,
    hook_words: super::hook_words::HookWords { runs_hook_command: true, session_start: &["sessionStart", "SessionStart"], ..super::hook_words::HookWords::NONE },
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    client_terminal: false,
    outer_session_env: &[],
    // No frame, on purpose, for Cursor's own program: Cursor Agent 2026.11.05's mark `→` stands after a margin of two columns, the two rows under its box have no word to know them
    // by, and its cursor is hidden and parked at the left of a row under the box (`real_screens_tests::CURSOR_WHY`, looked at on the captures of 2026-11-05). The unified program's screen is Grok's,
    // and Grok's frame reads it (`kind::UNIFIED`): a place that reads the box asks the kind that is on the computer (`VendorSpec::draft_frame_for`), so this stays what the older program says.
    draft_frame: None,
    // Named by Cursor Agent's own `--help` (`-v, --version`). It prints the build as `2026.11.05-86047df`, which the check reads for the row.
    // Cursor's own program prints a build named by its day (`2026.12.02-5c6ebdc`); on a computer that Grok Build's updater has run on the name `cursor-agent` is the unified Grok CLI, one program with `agent` and
    // `grok`, and prints `grok 2.0.9 (a43f92cc35ed, public 1.0.100) [unified]`. The Grok card (`grok.rs`) reads the same line, and `kind::ProgramKind::of_line` is the one reader of what it says.
    version_args: Some(&["--version"]),
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    // Its own `--help`: `--model <model>` (line 34). It names no flag for how much the model thinks (a thinking model is another model id).
    terminal_picks: super::terminal_picks::TerminalPicks { model: true, effort: None, typed: &[] },
    forced_effort: None,
    // The plan's table (section 4): native on Windows. No page that was kept names its own files, so none is written, and none says how the program is put
    // there either: its card has a line for a Unix shell only (`curl ... | bash`), so a PC is shown where its page is, with the word that says to look there,
    // and no line (build264). The address is the homepage of the Agents page (`first_hour_words_tests` keeps that).
    // The folder of its program was seen on a real PC (2026-11-14): its installer puts `cursor-agent.cmd`, `cursor-agent.ps1` and `versions` in
    // `AppData\Local\cursor-agent` under the profile and that folder on the person's PATH, which a window that began before the install does not have.
    windows: super::windows::OnWindows {
        program_dirs: &["AppData\\Local\\cursor-agent"],
        install_words: Some("Look at https://cursor.com/cli for how to install it on Windows."),
        ..super::windows::OnWindows::NATIVE
    },
    // The flag that starts its screen in the Thread's mode is Cursor's own program's (`kind::LEGACY`, `--mode <plan|ask>`); the unified program that `cursor-agent` can be now has another
    // (`kind::UNIFIED`), and a Terminal pane's line asks for the one that is on the computer (`VendorSpec::mode_words_for`). Its screen keeps what a person sets in a chat's folder: the mode and the
    // model of the last message in the chat's store, and the model picked in its menu, with the model's parameters, in its config the moment the pick is made (`session_picks_cursor`; the key the
    // store's row holds is never read). The unified program keeps neither folder: its Thread and its screen share `~/.grok/agent-host/sessions/<id>/`, and the model and the level it thinks at are two small
    // files there (`session_picks_unified`; `sessions::cursor_live::one_store` leaves the bridge between the two stores alone for it).
    session_picks: super::session_picks::SessionPicks { record: Some(super::session_picks::Record::CursorStore), mode: Some(kind::LEGACY.mode) },
    // Its persistent sessions (`cursor-agent persist`) are tmux sessions on a server of their own: its `persist list` is `tmux list-sessions` on that
    // server, which Cursio asks the same way and which starts nothing when the server is not there (`persistent_sessions`, once a minute at most).
    running: Some(crate::sessions::Reader { way: crate::sessions::Way::Command, read: cursor_running }),
    mode_look: MODE_LOOK,
    // `persist attach NAME` attaches a terminal to the tmux session that holds the chat (any number at once, each reads and types); Cursor Agent itself refuses a second
    // program on a chat that runs and says to use it. The name is not the chat's id, so it is found again in the list at the press (`sessions::join`).
    join: super::join::Door::Held(super::join::Holder::Tmux),
    air: &[],
    // Cursor's own program lists the models with `--list-models` (`kind::LEGACY`); the unified program has a subcommand `models` that nothing reads (`kind::UNIFIED`), and the plan of a read
    // asks the kind that is on the computer (`VendorSpec::model_list_here`).
    model_list: kind::LEGACY.model_list,
    // The commands of Cursor Agent's own screen, but `/ask`, which the window's own command answers first (it switches the ask mode, `chat_offer::ask_switch`), and `/btw`, which the
    // window's own side answers first (`Builtin::Side`). Cursor's own program advertises `copy-request-id` and no other, so a Thread of it has none of these. `compact` is one of them though its screen has no
    // command of that name: it looks a typed name up by a command's id or by the other names the command answers to, and `summarize` answers to `compress` and `compact`, so
    // `/compact` runs the summary there and is no words for its model (its Thread has nothing that compacts). The unified program lists `compact` and `context` among the 75 commands that it advertises, and a
    // name that the agent says it has is the agent's (`Talk::has`), so on that program the entry is shadowed: `/compact` goes to it as words and the Thread says the compaction itself
    // (`compaction_without_frames`). The entry stays for the older program, which says nothing of it.
    // The other names that these answer to on its screen (`boostedAlts` of its bundle: the registry finds a command by its id or by any of them, so `/whoami` and
    // `/compress` are commands there and, typed as words, went to the model: b2598) are listed after them, under `The aliases`.
    screen_only: &[
        "add-dir", "save-workspace", "load-workspace", "goal", "detach", "run-everything", "auto-review", "debug", "logs", "max-mode",
        "rename", "summarize", "rewind", "zen-mode", "line-numbers", "show-thinking", "status-indicators", "shell", "about", "setup-terminal", "help",
        "feedback", "open", "cursor", "open-in-prompt-quality", "team", "quit", "exit", "plugin", "copy", "sandbox", "bedrock", "pq", "rule",
        "command", "skills", "static-indicator", "full-conversation", "sync-theme", "context", "usage", "compact",
        // The aliases.
        "whoami", "account", "smart-auto", "new-chat", "newchat", "commands", "preferences", "cli-config", "clipboard", "paste", "duplicate", "clone", "continue", "recent", "history",
        "restore", "auto-run", "sh", "run", "compress", "zen", "name", "title", "lines", "numbers", "thoughts", "thinking-blocks",
        // The unified program's own commands (2.0.9; its two tables of commands, read from its pages): its screen has them and its protocol advertises none of the 31, so a Thread sent each
        // to its model as words, a turn that is billed. Twenty-four are commands and seven are short names of others; the tables do not say which seven, so they are not told apart here.
        // The page of plan mode names two more aliases of `view-plan` (`show-plan` and `plan-view`: read on 2026-12-08) that the tables do not, so they close the list and make it 33.
        // `shell` stays in the first list: the unified program has `!` for its shell and no `/shell`, so for that program the name should be the window's own, but the card cannot tell the
        // two programs apart yet (`card_screen_only` takes this one list whichever is on the computer).
        "agents", "changelog", "compact-mode", "config-agents", "connectors", "dashboard", "density", "export", "find", "home", "import-claude", "m", "marketplace", "mcps", "mem", "ml",
        "multiline", "personas", "privacy", "queue", "release-notes", "remember", "sessions", "share", "t", "terminal-setup", "timestamps", "transcript", "view-plan", "vim-mode", "workflows",
        "show-plan", "plan-view",
    ],
    // Its sign-in is its own `cursor-agent login` or the agent's browser page, and no page of it is known to end in a code that a Thread has no place for.
    sign_in_route: super::SignInRoute::InThread,
    initialize_within_secs: None,
    own_screen: OWN_SCREEN,
    // The commands that Cursor Agent's pages list have `/quit` with `/exit` beside it (`chat_offer::screen_lists_tests` holds the lists, read on 2026-12-05); the card types the first.
    exit_line: Some("/quit"),
    delivery: super::delivery::Delivery::FIRST_TURN_AND_HOOK,
    // Real screens and a real turn of the Cursor Agent build 2026.11.05-86047df (2026-11-05 and 2026-11-10); nothing newer was run. The range is the old program's: a build named by its day has no order against
    // the numbers of the unified program (`kind`: `grok 2.0.9 [unified]`), so that program has no standing here and nothing is said of it.
    tested_versions: Some(super::tested_versions::TestedVersions::between("2026.11.05-86047df", "2026.11.05-86047df")),
    profile_forms: None,
    restart_words: super::restart_words::CURSOR,
};

/// What kind each of Cursor Agent's modes is (`mode_look`): `plan` plans, `ask` only reads (its own Plan and Ask modes are read only, `POWER` below), and the Agent mode is the mode
/// of its approval setting, which no frame says anything about, so it is `Other`. Cursor's own program names that mode `agent` and the unified program (2.0.9) names it `default`,
/// with the name Agent (read from its `session/new`, 2026-12-04): a mode that the card did not name leaves the chip with the look it had, so going back from Plan to Agent kept the
/// Plan look.
const MODE_LOOK: super::mode_look::ModeLook = {
    use super::mode_look::ModeKind::*;
    super::mode_look::ModeLook { modes: &[("agent", Other), ("default", Other), ("plan", Plan), ("ask", ReadOnly)], others: &[] }
};

/// Cursor Agent's reader of what runs now: its persistent sessions, asked of tmux (`sessions::cursor_persistent`). It runs off the window's thread, about once a minute, so it is also where the
/// kind of the program is read again (`kind::refresh`): a program that the updater replaced while the window stayed open is found within a few minutes, with nothing run on the window's own thread.
fn cursor_running(look: &crate::sessions::Look) -> crate::sessions::Reading {
    kind::refresh();
    crate::sessions::cursor_persistent(look)
}

/// What the words of a Cursor Agent start line mean for its power (`power`). It is at least `Safe`: its Plan and Ask modes are read only
/// ("Read-only mode for planning and designing before implementation", "Q&A mode - no edits or command execution", `chat_options.rs` fixture
/// `cursor_select`), however wide its Agent mode is ("Full agent capabilities with tool access"). The words are from `cursor-agent --help`
/// as it was read on 2026-10-25 (b191); before that this card said nothing and every start of it was unknown. A row at `Safe`
/// is a flag that is NAMED and raises nothing, with its reason in `why`. Read again on 2026-10-28 (fix120, d2): the
/// help had grown `--auto-review` (Edits, below), and names `-p` and `--add-dir`, which are named and raise nothing.
///
/// The table holds the words of BOTH programs that `cursor-agent` can be (`kind`): Cursor's own (the rows above the line that says so) and the unified Grok CLI (the rows after it, from its
/// `--help` of 2.0.9, and from its page of flags read on 2026-12-08 for the Claude Code names that it accepts as aliases). A word of the one that the other program does not know is no start (the program refuses a flag it does not have), so reading it as raising costs nothing, and a table that
/// dropped the legacy words on a computer with the unified program would read `cursor-agent --force` as nothing. What the table does with a word it does not hold is to ignore it (the line is read at
/// the floor, `Safe`): it is not read as full power. So a word of the unified program whose help does not say what it does is held here at `Full` (`--permission-mode dontAsk`, `--no-plan`), the reading
/// that can refuse a helper that did not need refusing and never lets one start with more than its Manager.
const POWER: super::power::PowerTable = super::power::PowerTable {
    floor: super::power::Level::Safe,
    words: &[
        super::power::PowerWord {
            flags: &["-f", "--force"],
            value: None,
            level: super::power::Level::Full,
            why: "`cursor-agent --help` (read on 2026-10-25): \"Force allow commands unless explicitly denied\"",
        },
        super::power::PowerWord {
            flags: &["--yolo"],
            value: None,
            level: super::power::Level::Full,
            why: "`cursor-agent --help` (read on 2026-10-25): \"Alias for --force\"",
        },
        super::power::PowerWord {
            flags: &["--sandbox"],
            value: Some("disabled"),
            level: super::power::Level::Full,
            why: "`cursor-agent --help` (read on 2026-10-25): \"Explicitly enable or disable sandbox mode (overrides config)\", choices enabled and disabled; the sandbox off is what Full means (vendors/power.rs)",
        },
        super::power::PowerWord {
            flags: &["--sandbox"],
            value: Some("enabled"),
            level: super::power::Level::Safe,
            why: "not raised: the sandbox on (`cursor-agent --help`, read on 2026-10-25) asks nothing of a cap",
        },
        super::power::PowerWord {
            flags: &["--approve-mcps"],
            value: None,
            level: super::power::Level::Edits,
            why: "`cursor-agent --help` (read on 2026-10-25): \"Automatically approve all MCP servers\"",
        },
        super::power::PowerWord {
            flags: &["--mode"],
            value: Some("plan"),
            level: super::power::Level::Safe,
            why: "not raised: read only (\"Read-only mode for planning and designing before implementation\", chat_options.rs fixture `cursor_select`)",
        },
        super::power::PowerWord {
            flags: &["--mode"],
            value: Some("ask"),
            level: super::power::Level::Safe,
            why: "not raised: read only (\"Q&A mode - no edits or command execution\", chat_options.rs fixture `cursor_select`)",
        },
        super::power::PowerWord {
            flags: &["--plan"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: read only, as `--mode plan` is (`cursor-agent --help`, read on 2026-10-25)",
        },
        super::power::PowerWord {
            flags: &["--trust"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: it trusts the workspace and raises nothing for what the tools may do without asking (`cursor-agent --help`, read on 2026-10-25)",
        },
        super::power::PowerWord {
            flags: &["--auto-review"],
            value: None,
            level: super::power::Level::Edits,
            why: "`cursor-agent --help` (read on 2026-10-28): \"Use Auto-review (Smart Auto): a server classifier auto-runs safe tool calls and prompts for the rest\"; it asks less than the default and still asks for the rest, so it is the middle step, as `--approve-mcps` is, and not Full; the help does not say which calls the classifier calls safe",
        },
        super::power::PowerWord {
            flags: &["-p", "--print"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `cursor-agent --help` (read on 2026-10-28) says it \"Has access to all tools, including write and shell\", which says what it can use and not that nothing asks; the flag that the help words as allowing commands is `--force`, the word above",
        },
        super::power::PowerWord {
            flags: &["--add-dir"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `cursor-agent --help` (read on 2026-10-28): \"Add an additional workspace root directory\"; it widens where the agent works and not whether it asks",
        },
        super::power::PowerWord {
            flags: &["-w", "--worktree"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `cursor-agent --help` (read on 2026-10-28): `-w, --worktree [name]` \"Start in an isolated git worktree\"; the agent works in another checkout and asks for what its other words say, so it is named and not counted",
        },
        // ---- The unified Grok CLI, which `cursor-agent` is on a computer that Grok Build's updater has run on (`kind::UNIFIED`): its own `--help` of 2.0.9, for the words that Cursor's own program does not have.
        super::power::PowerWord {
            flags: &["--always-approve"],
            value: None,
            level: super::power::Level::Full,
            why: "the unified program's help (2.0.9): `--always-approve` auto-approves tool executions, the word of Grok's card that is Full (`grok.rs`), and the one that replaces `--force`",
        },
        super::power::PowerWord {
            flags: &["--dangerously-skip-permissions"],
            value: None,
            level: super::power::Level::Full,
            why: "the unified program's page of flags (read on 2026-12-08): \"Claude Code flag names are accepted as aliases where they overlap\", and `--dangerously-skip-permissions` is the one of them that skips every ask, as `--always-approve` does; held at the floor it let a helper start above its Manager",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("bypassPermissions"),
            level: super::power::Level::Full,
            why: "the unified program's help (2.0.9) lists `--permission-mode <default|acceptEdits|auto|dontAsk|bypassPermissions|plan>`; `bypassPermissions` is always-approve (Grok's card, `grok.rs`)",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("acceptEdits"),
            level: super::power::Level::Edits,
            why: "the unified program's help (2.0.9) lists `acceptEdits`; file edits run without a prompt (Grok's card, `grok.rs`)",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("auto"),
            level: super::power::Level::Edits,
            why: "the unified program's help (2.0.9) lists `auto`; it checks many tool calls before they run and routine local work often proceeds, read as Edits, the step between asking and files (Grok's card, `grok.rs`)",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("dontAsk"),
            level: super::power::Level::Full,
            why: "the unified program's help (2.0.9) lists `dontAsk` and says nothing of what it does here; Claude Code's word of the same name refuses what it was not told it may do (`claude.rs`), but this program's own was not read, so it is held at the top until it is: a helper that asks for it is refused unless its Manager is Full",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("plan"),
            level: super::power::Level::Safe,
            why: "not raised: read only, as `--mode plan` is for Cursor's own program (the unified program's help, 2.0.9, lists `plan`)",
        },
        super::power::PowerWord {
            flags: &["--permission-mode"],
            value: Some("default"),
            level: super::power::Level::Safe,
            why: "not raised: the program's own default (the unified program's help, 2.0.9, lists `default`): it asks as it always does",
        },
        super::power::PowerWord {
            flags: &["--no-plan"],
            value: None,
            level: super::power::Level::Full,
            why: "the unified program's help (2.0.9) lists `--no-plan` in the place that Cursor's own `--plan` was, and the words after it were not read: whether it only skips a plan or also skips the approval that a plan waits for is not known, so it is held at the top until it is",
        },
        super::power::PowerWord {
            flags: &["--allow", "--allowedTools", "--allowed-tools"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: the unified program's help (2.0.9) names `--allow <RULE>`, and how wide a rule is cannot be read from the word (it may allow one command or every tool); nothing is refused for what is not understood (Grok's card, `grok.rs`, says the same of its own)",
        },
        super::power::PowerWord {
            flags: &["--deny"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: the unified program's help (2.0.9) names `--deny <RULE>`; a rule that denies narrows what the agent may do",
        },
        super::power::PowerWord {
            flags: &["--single"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: the unified program's one-shot form (`-p, --single [PROMPT]`, help 2.0.9), the word that `-p, --print` is for Cursor's own program: what it may use is what its other words say",
        },
        super::power::PowerWord {
            flags: &["--output-format"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: how a one-shot run prints its answer (the unified program's help, 2.0.9, and Cursor's own help name it too); it asks nothing of a cap",
        },
    ],
    // What each mode of a Cursor Agent Thread means (build76): the three modes of its ACP, in its own words (`chat_options.rs` fixture
    // `cursor_select`; `cursor_boolean` offers the same three). Plan and Ask are read only. Agent is wide and says nothing of asking, so it is
    // no statement, and the start words (`--force`) decide, as they did before there were rows.
    mode_power: &[
        super::power::ModePower {
            id: "agent",
            name: "agent",
            level: super::power::Level::Unknown,
            why: "no statement: \"Full agent capabilities with tool access\" (chat_options.rs fixture `cursor_select`) says what it can use and not whether it asks first, so the start words decide",
        },
        super::power::ModePower {
            id: "plan",
            name: "plan",
            level: super::power::Level::Safe,
            why: "the agent words it \"Read-only mode for planning and designing before implementation\" (chat_options.rs fixture `cursor_select`)",
        },
        super::power::ModePower {
            id: "ask",
            name: "ask",
            level: super::power::Level::Safe,
            why: "the agent words it \"Q&A mode - no edits or command execution\" (chat_options.rs fixture `cursor_select`)",
        },
        // The modes that a Thread of the unified program lists, and the ids it lists them under, were not read (`?`): a Thread in a mode that is no row here is read by the words of its start, as
        // the table has always read an id that it does not hold, and never as more than they say.
    ],
    bare: None,
    terminal_only: &[],
};

/// What the settings sheet says of Cursor Agent (`agent_sheet`). `approvalMode`, `editor.vimMode`, `display.showThinkingBlocks` and `permissions` are the keys of its own
/// `cli-config.json` as its CLI's documentation names them (`study_native_threads`) and as its own settings screen of 2026.12.04 words them; the file also holds account details (`authInfo`) and
/// caches, which the sheet never reads. The page changes three of them by a press, the switches `editor.vimMode`, `display.showThinkingBlocks` and `display.showLineNumbers`, all off in the agent's
/// own defaults (the first two as its default configuration says, read on 2026-12-06; the third from the configuration guide that Cursor ships with its CLI, which explains `cli-config.json` key by
/// key and gives `false` for it, read on 2026-12-08), and takes a rule out of the two lists of `permissions`. `approvalMode` is how freely it acts, and is only ever read, as is everything else that
/// guide lists (the sandbox, the network, the attribution of commits, the model and its max mode): none of it is a thing that only changes how its own screen looks.
const SHEET: SettingsSheet = SettingsSheet {
    door: tr_const!("Cursor Agent settings"),
    file: Some(SettingsFile { names: &["cli-config.json"], format: FileFormat::Json }),
    keys: &[
        SettingKey {
            id: "approval",
            label: "Approval",
            about: "Which commands run without asking",
            paths: &[&["approvalMode"]],
            kind: KeyKind::Choice(&[word("allowlist", "Allow list"), word("unrestricted", "Run everything")]),
        },
        SettingKey { id: "vim", label: "Vim keys", about: "In Cursor Agent's own screen", paths: &[&["editor", "vimMode"]], kind: KeyKind::Toggle },
        SettingKey { id: "thinking", label: "Show thinking", about: "What the model thinks, in Cursor Agent's own screen", paths: &[&["display", "showThinkingBlocks"]], kind: KeyKind::Toggle },
        SettingKey { id: "line_numbers", label: "Line numbers", about: "On the code in Cursor Agent's own screen", paths: &[&["display", "showLineNumbers"]], kind: KeyKind::Toggle },
        SettingKey {
            id: "rules",
            label: "Permission rules",
            about: "The commands and files Cursor Agent may or may not use",
            paths: &[&["permissions"]],
            kind: KeyKind::PermissionRules,
        },
    ],
    counted: &[],
    rules: &[Rule::Folder { dir: ".cursor/rules" }, project_file("AGENTS.md")],
    project_servers: &[".cursor/mcp.json"],
};

impl VendorAskedStore for CursorSessions {
    fn sessions(&self, roots: &[PathBuf], dir: &Path, reach: Reach<'_>) -> Vec<Past> {
        crate::asked::sessions_in(Product::Cursor, dir, roots, reach)
    }

    fn has_content(&self, dir: &Path, who: &str, cwd: &Path, id: &str) -> bool {
        crate::asked::has_content(dir, who, cwd, id)
    }

    /// The unified program keeps the words of each session as a file of lines (`unified_tail`: SEEN on 2026-12-12), and the preview of a Thread that goes back to one is read from its end. Cursor's own older program
    /// keeps its words in a store that nothing here opens, so on a computer that has only that one the folder is not there, and the Thread shows what it showed before.
    fn reads_tail(&self) -> bool {
        super::unified_tail::can_read()
    }

    fn tail(&self, id: &str, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
        super::unified_tail::tail_rows(id, exchanges)
    }
}

impl VendorHooks for CursorHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        cursor(report)
    }

    /// Cursor Agent writes its version into every report, also the one that it hands the command of Claude Code (seen in Cursor's own log of its hooks).
    fn report_marks(&self) -> &'static [&'static str] {
        &["cursor_version"]
    }

    fn folder(&self) -> PathBuf {
        cursor_folder()
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        let path = folder.join("hooks.json");
        let place = shown(&path);
        if !folder.exists() {
            return (Hooked::NotHere, place);
        }
        let text = match read_for_status(&path) {
            Ok(text) => text,
            Err(problem) => return (Hooked::Unreadable(problem), place),
        };
        let state = match cursor_has(text.as_deref()) {
            Err(problem) => Hooked::Unreadable(format!("{place} {problem}")),
            Ok(have) if have.is_empty() => Hooked::No,
            Ok(have) if have.len() == CURSOR_EVENTS.len() => Hooked::Yes,
            Ok(have) => Hooked::Partly(have.len(), CURSOR_EVENTS.len()),
        };
        (state, place)
    }

    fn install_or_remove(&self, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        cursor_command(verb, dry)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        cursor_command_at(&folder.join("hooks.json"), verb, dry)
    }

    fn reply_of(&self, report: Option<&Value>) -> Option<&'static str> {
        Some(match report.and_then(|report| text(report, "hook_event_name")) {
            Some("beforeSubmitPrompt") => r#"{"continue":true}"#,
            Some("subagentStart") => r#"{"permission":"allow"}"#,
            _ => "{}",
        })
    }

    fn session_start_reply(&self, report: &Value, hint: &str) -> Option<String> {
        if report.get("hookEventName").is_some() {
            return None;
        }
        if !matches!(text(report, "hook_event_name"), Some("sessionStart" | "SessionStart")) {
            return None;
        }
        if !matches!(text(report, "source"), None | Some("startup" | "resume" | "clear" | "compact" | "fork")) {
            return None;
        }
        Some(
            json!({
                "additional_context": hint,
            })
            .to_string(),
        )
    }
}

/// What Cursor Agent is set to run: nothing at all outside a Cursio pane (kept by a test, see `RUN_CLAUDE`).
#[cfg(test)]
pub const RUN_CURSOR: &str = r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook cursor"#;

/// The events of Cursor Agent that Cursio is told of: a session begins and
/// ends, a prompt is sent, a tool or a command or an edit is done (or failed),
/// a helper starts and stops, the context is made smaller, and the turn ends.
/// Cursor has no event for waiting on a
/// permission (`beforeShellExecution` and `beforeMCPExecution` fire before the
/// action and answer allow, deny or ask, so a hook there decides and does not
/// tell), so that is read off the screen. Nothing that can allow or
/// refuse an action is among them: what Cursio is told is what has happened.
///
/// The CLI of 2026.11.11 sends all 21 of Cursor's events (a step waits for the hooks that are run for it). The ten that are left out: `preToolUse`,
/// `beforeShellExecution`, `beforeMCPExecution` and `beforeReadFile` answer allow or deny; `afterMCPExecution` says what `postToolUse` says
/// of the same call; `beforeTabFileRead` and `afterTabFileEdit` are of Tab and `workspaceOpen` of the app, none of a session; `afterAgentThought`
/// would start a process at every block of thought, which the agent waits for, to keep a mark that every tool already keeps; and
/// `afterAgentResponse` brings the tokens of a turn, for which a hook has no place yet (`Told` has no field for them).
pub const CURSOR_EVENTS: [&str; 11] = [
    "sessionStart",
    "beforeSubmitPrompt",
    "postToolUse",
    "afterShellExecution",
    "afterFileEdit",
    "subagentStart",
    "subagentStop",
    "stop",
    "sessionEnd",
    "postToolUseFailure",
    "preCompact",
];

/// How many seconds Cursor lets one of Cursio's hooks take.
pub const CURSOR_TIMEOUT: u64 = 5;

/// One of Cursio's hooks, as it stands in Cursor's `~/.cursor/hooks.json`.
pub fn cursor_hook() -> Value {
    json!({ "command": run_for("cursor"), "timeout": CURSOR_TIMEOUT })
}

/// Cursor's `~/.cursor/hooks.json`, with only what tells Cursio in it.
pub fn cursor_settings() -> String {
    let hooks: Map<String, Value> =
        CURSOR_EVENTS.into_iter().map(|event| (event.to_string(), json!([cursor_hook()]))).collect();
    pretty_json(&json!({ "version": 1, "hooks": hooks }))
}

/// What Cursor Agent's hooks are told, by the names of its own events
/// (`beforeSubmitPrompt`, `stop`). It has none for asking the user, which its
/// screen says.
pub fn cursor(report: &Value) -> Verdict {
    // Grok reads Cursor's hooks too, and tells them in its words.
    if report.get("hookEventName").is_some() {
        return super::grok::grok(report);
    }
    let Some(event) = text(report, "hook_event_name") else {
        return Verdict::Nothing;
    };
    let working = |activity: Option<String>| {
        Verdict::Say(Told { state: Some(AgentState::Working), activity, ..Told::default() })
    };
    let input = report.get("tool_input").unwrap_or(&Value::Null);
    match event {
        "beforeSubmitPrompt" => Verdict::Say(Told {
            state: Some(AgentState::Working),
            task: text(report, "prompt").map(str::to_string),
            ..Told::default()
        }),
        "preToolUse" | "beforeShellExecution" | "beforeMCPExecution" | "afterAgentThought" => working(None),
        // A tool that the user cancelled (`is_interrupt`) is no sign of work: the `stop` that comes with it, `aborted`, ends the turn.
        "postToolUseFailure" if report.get("is_interrupt").and_then(Value::as_bool) == Some(true) => Verdict::Nothing,
        // One that a permission refused did not run: the agent goes on, and no step is said of it.
        "postToolUseFailure" if text(report, "failure_type") == Some("permission_denied") => working(None),
        "postToolUse" | "postToolUseFailure" => working(text(report, "tool_name").and_then(|tool| other_step(tool, input))),
        // The context is made smaller, which takes a while with no tool in it: at work, and nothing is wanted of the person.
        "preCompact" => working(Some("Compacting the conversation".to_string())),
        "afterMCPExecution" => working(text(report, "tool_name").and_then(|tool| other_step(&format!("MCP:{tool}"), &Value::Null))),
        "afterShellExecution" => working(
            text(report, "command").and_then(|command| step("Bash", &json!({ "command": command }))),
        ),
        "afterFileEdit" => working(
            text(report, "file_path").and_then(|path| step("Edit", &json!({ "file_path": path }))),
        ),
        // A helper: what it was asked is what it is known by, for the end of
        // it does not say which helper it is.
        "subagentStart" | "subagentStop" => {
            let id = first_text(report, &["task", "subagent_id", "subagent_type"]).unwrap_or("helper");
            let ended = event == "subagentStop";
            Verdict::Say(Told {
                subagent: Some(SubagentNote {
                    id: id.to_string(),
                    name: text(report, "subagent_type").map(str::to_string),
                    task: text(report, "task").map(str::to_string),
                    activity: if ended { text(report, "summary").map(str::to_string) } else { None },
                    done: ended,
                }),
                ..Told::default()
            })
        }
        "stop" => match text(report, "status") {
            Some("error") => Verdict::state(AgentState::Error, None),
            Some("aborted") => Verdict::state(AgentState::Done, Some("Interrupted".to_string())),
            _ => Verdict::state(AgentState::Done, None),
        },
        "sessionStart" | "sessionEnd" => Verdict::Clear,
        _ => Verdict::Nothing,
    }
}

/// Where Cursor keeps its things, the hooks it runs for the user among them.
pub fn cursor_folder() -> PathBuf {
    procinfo::home().unwrap_or_default().join(".cursor")
}

/// Where Cursor keeps the hooks of the user.
pub fn cursor_path() -> PathBuf {
    cursor_folder().join("hooks.json")
}

/// The settings with Cursio's hooks in them, and which events were added to.
pub fn cursor_add(text: Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String> {
    let mut settings = parse_json(text)?;
    settings.entry("version").or_insert_with(|| json!(1));
    let hooks = settings
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or("has a \"hooks\" that is not an object")?;
    let mut added = Vec::new();
    for &event in &CURSOR_EVENTS {
        let entries = hooks
            .entry(event)
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| format!("has hooks for {event} that are not a list"))?;
        if let Some(old) = entries.iter_mut().find(|hook| is_ours(hook, "cursor")) {
            // Cursio's hook is there. One that an earlier build wrote may say less than this one's does (it did not reach an agent that
            // runs outside a pane), as it may for the other agents, whose settings bring it up to date: it counts as added to.
            let current = cursor_hook();
            if *old != current {
                *old = current;
                added.push(event);
            }
            continue;
        }
        entries.push(cursor_hook());
        added.push(event);
    }
    Ok((!added.is_empty()).then(|| (pretty(settings), added)))
}

/// The settings without Cursio's hooks, and which events had them. `None` when
/// there were none.
pub fn cursor_remove(text: Option<&str>) -> Result<Option<(String, Vec<String>)>, String> {
    let mut settings = parse_json(text)?;
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    let mut removed = Vec::new();
    for (event, entries) in hooks.iter_mut() {
        let Some(entries) = entries.as_array_mut() else {
            continue;
        };
        let before = entries.len();
        entries.retain(|hook| !is_ours(hook, "cursor"));
        if entries.len() != before {
            removed.push(event.clone());
        }
    }
    for event in &removed {
        if hooks.get(event).and_then(Value::as_array).is_some_and(Vec::is_empty) {
            hooks.shift_remove(event);
        }
    }
    if hooks.is_empty() && !removed.is_empty() {
        settings.shift_remove("hooks");
    }
    Ok((!removed.is_empty()).then(|| (pretty(settings), removed)))
}

/// Which of the events the settings have a hook of Cursio's for.
pub fn cursor_has(text: Option<&str>) -> Result<Vec<&'static str>, String> {
    let settings = parse_json(text)?;
    Ok(CURSOR_EVENTS
        .iter()
        .copied()
        .filter(|event| {
            settings
                .get("hooks")
                .and_then(|hooks| hooks.get(*event))
                .and_then(Value::as_array)
                .is_some_and(|entries| entries.iter().any(|hook| is_ours(hook, "cursor")))
        })
        .collect())
}

/// The same for Cursor Agent: the hooks of the user are one file.
pub(crate) fn cursor_command(verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    cursor_command_at(&cursor_path(), verb, dry)
}

pub(crate) fn cursor_command_at(path: &Path, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    json_command(
        path,
        verb,
        dry,
        |path| status_json(path, "cursor", &CURSOR_EVENTS.len(), cursor_has),
        |text| cursor_add(text).map(|done| done.map(|(text, _)| text)),
        |text| cursor_remove(text).map(|done| done.map(|(text, _)| text)),
    )
}

// ---- the models that Cursor Agent lists twice

/// What Cursor Agent puts at the end of a model's id for the same model with thinking on (`claude-4.5-sonnet` and
/// `claude-4.5-sonnet-thinking`) when it lists its models as variants. Cursio asks it for the other way (`parameterizedModelPicker`, in
/// `acp/engine/session.rs`): one model and an option of its own for how much it thinks. An agent that answers in the old way anyway, or an
/// older one, is what this is for.
const THINKING_WORD: &str = "-thinking";

/// The id that a model has with thinking on, when `model` is the id of one with it off: the one place that knows how Cursor Agent names
/// the two. None for an id that already has thinking on, and for an empty one. Whether the agent lists such a model is for its own list to
/// say, so a caller looks for the id in it and gives no control to a model that has no twin there.
pub fn thinking_twin(model: &str) -> Option<String> {
    let model = model.trim();
    (!model.is_empty() && !model.ends_with(THINKING_WORD)).then(|| format!("{model}{THINKING_WORD}"))
}

// ---- Cursor ACP quirks (`cursor/ask_question`, `cursor/create_plan`, `cursor/update_todos`, `cursor/task`, `cursor/generate_image`)

use super::{FailureCause, HelperStop, SaidFailure, VendorRpcAction};
use crate::acp::{Detail, Step, StepStatus, plan};
use crate::chat;

const MOST_STEPS: usize = 1000;
const MOST_STEP: usize = 2000;

fn json_text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str()
}

fn cut(line: &str, most: usize) -> String {
    let line = line.trim_end();
    if line.chars().count() <= most {
        return line.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(line, most.saturating_sub(1)))
}

impl VendorAcpQuirks for CursorQuirks {
    /// Held from the moment its screen is up, as OpenCode's is, once `warm_initialize` gives a time for it (fix471, his A986b). It gives one now: 1.31 s, measured with the real
    /// adapter, so the adapter is started when a pane goes to Cursor Agent's own screen and the Thread that comes back takes it.
    fn warm_on_screen(&self) -> bool {
        true
    }

    /// How long `cursor-agent acp` takes to answer `initialize`: the median of five starts of the real adapter in a private home with no model call, 1,309 ms, and 1,235 ms with a
    /// proxy that never answers, so it does not wait for the network. It is long enough to be worth holding (more than `workspace::warm::SLOW_FROM`).
    fn warm_initialize(&self) -> Option<std::time::Duration> {
        Some(std::time::Duration::from_millis(1310))
    }

    fn handle_custom_rpc(
        &self,
        method: &str,
        id: Option<&Value>,
        params: &Value,
    ) -> Option<VendorRpcAction> {
        // The fire of a task of the program's own schedule is told as Grok's program tells it, which this one is (`scheduled`).
        if let Some(fire) = super::scheduled::fired(method, id, params) {
            return Some(fire);
        }
        let is_request = id.is_some();
        match method {
            "cursor/ask_question" if is_request => {
                let queries = queries_of(params);
                let call = json_text(params, "toolCallId").unwrap_or_default().to_string();
                Some(VendorRpcAction::AskQuestions {
                    call,
                    queries,
                    empty_reply: json!({"outcome": {"outcome": "skipped", "reason": "there was nothing to choose from"}}),
                    nobody_reply: json!({"outcome": {"outcome": "skipped", "reason": "nobody is there to ask"}}),
                })
            }
            "cursor/create_plan" if is_request => {
                let name = json_text(params, "name").unwrap_or("The plan").to_string();
                let overview = json_text(params, "overview")
                    .filter(|overview| !overview.trim().is_empty())
                    .map(str::to_string);
                let plan_text = json_text(params, "plan").unwrap_or_default().to_string();
                let mut chat_body = format!("**Plan: {name}**");
                for part in [json_text(params, "overview"), json_text(params, "plan")].into_iter().flatten() {
                    if !part.trim().is_empty() {
                        chat_body.push_str("\n\n");
                        chat_body.push_str(part.trim_end());
                    }
                }
                let steps = steps_of(params);
                let call = json_text(params, "toolCallId").unwrap_or_default().to_string();
                let offers = vec!["Accept the plan".to_string(), "Not this plan".to_string()];
                let nobody_reply = json!({"outcome": {"outcome": "rejected", "reason": "nobody is there to accept it"}});
                Some(VendorRpcAction::CreatePlan {
                    call,
                    name,
                    overview,
                    plan_text,
                    chat_body,
                    steps,
                    offers,
                    nobody_reply,
                })
            }
            "cursor/update_todos" => {
                let merge = params.get("merge").and_then(Value::as_bool) == Some(true);
                let steps = steps_of(params);
                let reply = is_request.then(|| {
                    let todos = params.get("todos").cloned().unwrap_or_else(|| json!([]));
                    json!({"outcome": {"outcome": "accepted", "todos": todos}})
                });
                Some(VendorRpcAction::UpdateTodos { merge, steps, reply })
            }
            "cursor/task" => {
                let what = json_text(params, "description").unwrap_or("a task");
                let kind = match params.get("subagentType") {
                    Some(Value::String(kind)) => kind.replace('_', " "),
                    Some(other) => json_text(other, "custom").unwrap_or("subagent").to_string(),
                    None => "subagent".to_string(),
                };
                let title = format!("{kind}: {what}");
                let took_ms = params.get("durationMs").and_then(Value::as_u64);
                let call = json_text(params, "toolCallId").unwrap_or(what).to_string();
                let subagent = crate::wire::SubagentNote {
                    id: call.clone(),
                    name: Some(kind),
                    task: Some(what.to_string()),
                    activity: None,
                    done: took_ms.is_some(),
                };
                let reply = is_request.then(|| json!({"outcome": {"outcome": "completed"}}));
                Some(VendorRpcAction::HelperTask { call, title, took_ms, subagent, reply })
            }
            "cursor/generate_image" => {
                let what = json_text(params, "description").unwrap_or("a picture");
                let title = format!("picture: {what}");
                let file_path = json_text(params, "filePath").map(str::to_string);
                let mut details = Vec::new();
                if let Some(path) = &file_path {
                    details.push(Detail::File(path.clone()));
                }
                let call = json_text(params, "toolCallId").unwrap_or(what).to_string();
                let reply = is_request
                    .then(|| json!({"outcome": {"outcome": "rejected", "reason": "this client makes no pictures"}}));
                Some(VendorRpcAction::GenerateImage { call, title, file_path, details, reply })
            }
            // The unified program's own notices (a notice has no `id`): of the many that it sends only the two of a helper (`helper_notice`) and the end of a turn (`scheduled::turn_over`) are read.
            "_x.ai/session_notification" if !is_request => helper_notice(params).or_else(|| super::scheduled::turn_over(method, id, params)),
            _ => None,
        }
    }

    fn failure_in_answer(&self, answer: &str) -> Option<SaidFailure> {
        failure_said_as_answer(answer)
    }

    fn start_failed_for_services(&self, said: &str) -> bool {
        let said = said.to_lowercase();
        SERVICES_FAILED_WORDS.iter().all(|words| said.contains(words))
    }

    /// The helper that the unified program (2.0.9) ends: its `spawn_subagent` call's last update says who the helper was and what it cost (`unified_helper`), so that the roster has the row
    /// and the call's card says its numbers.
    fn extract_task_subagent(&self, update: &Value, raw: Option<&Value>) -> Option<Vec<plan::Subagent>> {
        unified_helper(update, raw?)
    }

    /// The words of a helper's answer that the unified program ends with blocks for the model (`without_helper_blocks`), left out of what the card of the call shows. The program is Grok's, so the end of a
    /// call is read first as Grok's card reads it where it is the unified one (`GrokQuirks::result_without_marks`): the words of a tool of a server, which that program says in `rawOutput` and not in
    /// `content`, and the message of a refused call without the line that names it. SEEN on Grok Build 1.0.89; what Cursor Agent says of a call of a tool of a server was not recorded (a real run of it is owed).
    fn result_without_marks(&self, update: &Value) -> Option<Value> {
        let program = kind::asked().is_unified().then(|| super::grok::GrokQuirks.result_without_marks(update)).flatten();
        without_helper_blocks_in(program.as_ref().unwrap_or(update)).or(program)
    }

    /// A call of a tool of a server through `use_tool`, and a read whose title has the file in code marks, are worded as Grok's card words them (`Ran pane_list in cursio`, `Read notes.txt`) where the program is
    /// the unified one, which is Grok's. SEEN on Grok Build 1.0.89; Cursor Agent's own run of either was not recorded (a real run of it is owed). Each reading holds to the one shape that was seen and leaves any
    /// other call with the words that the agent gave it, so a program that says them otherwise is drawn as it was. Cursor's own older program is left as it was.
    fn reword_call(&self, call: &super::CallWords<'_>) -> Option<super::Reworded> {
        kind::asked().is_unified().then(|| super::grok::GrokQuirks.reword_call(call)).flatten()
    }

    /// The answer of a read without the number and the arrow that Grok's program puts before the first line of the file, and before every tenth, where the program is the unified one (`GrokQuirks`).
    /// SEEN on Grok Build 1.0.89; Cursor Agent's own read was not recorded (a real run of it is owed). Only a text that begins with a number and an arrow is touched.
    fn read_result_without_numbers(&self, text: &str) -> Option<String> {
        kind::asked().is_unified().then(|| super::grok::GrokQuirks.read_result_without_numbers(text)).flatten()
    }

    /// The window of each model that `session/new` lists: `models.availableModels[]` carry `modelId` and `_meta.totalContextTokens` (recorded on 2026-12-04: 256,000 for `default` and `grok-4.7`,
    /// 200,000 for `composer-2.5`). A model that says none, or a size of nothing, is left out.
    fn model_windows(&self, said: &Value) -> Vec<(String, u64)> {
        let listed = said.get("models").and_then(|models| models.get("availableModels")).and_then(Value::as_array);
        listed
            .into_iter()
            .flatten()
            .filter_map(|model| {
                let size = model.get("_meta")?.get("totalContextTokens")?.as_u64().filter(|size| *size > 0)?;
                Some((trimmed_word(Some(model), "modelId")?.to_string(), size))
            })
            .collect()
    }

    /// How full the context is after a turn. The unified program says no `usage_update` at all (recorded on 2026-12-04); the answer that ends a turn has `_meta.totalTokens`, and the window is what
    /// `session/new` gave the model that ran the turn (`_meta.modelId` of the answer, or else the model that the Thread chose). `totalTokens` is READ as the context in use after the turn: the
    /// recorded turn of four model calls says 20,912 beside an `inputTokens` of 60,739, so it is no sum over the turn's calls. It was not compared with the figure that the program's own screen
    /// shows, so it is a reading and not a measure. No cost is said: the answer has none that reads as one. A count of nothing is no reading: the answer that ends `/compact` says 0 because the program
    /// knows no size for that turn (the real run read 28292 and then 0), and the ring keeps the last true reading until a later turn says one.
    fn context_reading(&self, answer: &Value, windows: &[(String, u64)], model: Option<&str>) -> Option<Value> {
        let meta = answer.get("_meta")?;
        let used = meta.get("totalTokens")?.as_u64().filter(|used| *used > 0)?;
        let ran = trimmed_word(Some(meta), "modelId").or(model.map(str::trim).filter(|chosen| !chosen.is_empty()))?;
        let size = windows.iter().find(|(id, _)| id.as_str() == ran).map(|(_, size)| *size)?;
        (used <= size).then(|| json!({"sessionUpdate": "usage_update", "used": used, "size": size}))
    }

    /// SEEN on the unified program (the real run of 2026-12-11, `--tools all`): its model has a question tool of its own, which the program puts to the person as a request that this card reads
    /// (`handle_custom_rpc`: a card with its rows and a free line, and the answer reached the agent), and Cursio's own `ask_user_question` was offered beside it, so the model heard of two. Where the program on
    /// this computer is the unified one (`kind::asked`) the Thread is given none of ours (`thread_asker`, the briefing and the note of an agent that asks in words), as for OpenCode 2. Cursor's own older program
    /// had none in any mode (`lacks_question_tool`) and is given ours as it was. Nothing of the answer to `initialize` tells the two apart that was recorded, so it is the kind that decides. A Thread asks
    /// for the line at its start, on the computer that runs it, where none is kept yet (the first Thread on a computer, or after the program was updated), and does not take the older program for the
    /// answer of a question that is still on its way; a program that says nothing in time is read as the older one, which is the way that works as it did.
    fn asks_by_itself(&self, _initialize: &Value) -> bool {
        kind::asked().is_unified()
    }

    /// SEEN on the unified program (the real run of 2026-12-11, `/compact` sent as a prompt after a chain of 121 rows): the turn took 20 seconds and the program sent a `checkpoint` and no word, no status
    /// and no figure of what it did, and the next prompt went on with the context as it was told. It lists the command among its 75 (`compact`), so the Thread tells it the words; the Thread puts the live
    /// line for that time and says the end as one note, without an amount (the answer says none: its `totalTokens` reads 0). Cursor's own older program has no such command over its protocol, and its screen
    /// takes the typed name (`screen_only`), so no prompt of the name reaches it.
    fn compaction_without_frames(&self) -> Option<&'static str> {
        Some("compact")
    }

    /// A Stop of one helper of the unified program: its own screen stops a helper with Ctrl+C, and the helper is a session of its own on the connection, so ACP's `session/cancel` for that session is the
    /// way that the protocol gives. It was not tried against the program (a real Cursor Agent run is the person's word); a helper that does not end is given back its Stop with a line that says so.
    fn helper_stop(&self) -> Option<HelperStop> {
        Some(HelperStop::Cancel)
    }

    /// The last update of a sub-task's call carries its title again with `unspecified:` in front (the real Cursor Agent, `fix185`: `Task: Count files
    /// in current folder` ended as `unspecified: Count files in current folder`). `other` and `unknown` were not seen: they are the same sort of word
    /// (the protocol's own `other` kind, and a tool with no name) and are taken the same way, as the task that asked for this fact says.
    fn kindless_title_words(&self) -> &'static [&'static str] {
        &["unspecified", "other", "unknown"]
    }

    /// The unified program's model has tools of its own for its helpers (`spawn_subagent`, which takes `resume_from` to go on with an earlier one, and `kill_command_or_subagent`), and nothing in the protocol
    /// carries a word to a helper that runs: the person asks in words and the model does it. The ask to stop is shown only where the window has no Stop of its own for the helper (`helper_stop`), which is
    /// the better way. It was not tried against the program (a real Cursor Agent run is the person's word).
    fn helper_asks(&self) -> super::HelperAsks {
        super::HelperAsks::BOTH
    }

    /// The unified program tells its own prompts as the person's message, as Grok's does (it is Grok's program, `scheduled`): the fires of its `/loop` arrive with no prompt of ours open, as words that begin
    /// `<system-reminder>`. SEEN on Grok Build 1.0.89; what Cursor Agent says for a fire of its own `/loop` was not recorded (a real run of it is owed). Where the program on this computer is the unified one, the
    /// person's words in a live Thread are what this window sent and a fire is one quiet note (`scheduled_task_note`). Cursor's own older program is left as it was, as is a program that is not known yet.
    fn live_user_words_are_ours_only(&self) -> bool {
        kind::asked().is_unified()
    }

    /// The fire of a scheduled task as one quiet note, read as Grok's card reads it (`scheduled::note`), where the program is the unified one.
    fn scheduled_task_note(&self, text: &str) -> Option<String> {
        super::scheduled::note(text).filter(|_| kind::asked().is_unified())
    }

    /// The helper that a fire of the schedule runs is the loop's own turn and no work of the person's (`scheduled::is_turn`), where the program is the unified one. The engine asks only about a helper that
    /// came right after a fire that was told on its session.
    fn is_scheduled_turn(&self, description: &str) -> bool {
        super::scheduled::is_turn(description) && kind::asked().is_unified()
    }

    /// The unified program begins turns of its own, as Grok's does (it is Grok's program): when a helper ends and its notice says `will_wake`, the agent goes on in the parent's session with its thoughts
    /// and words and no `session/prompt` open, and the fire of a `/loop` comes the same way. SEEN on Grok Build 1.0.89 (the real wire of `traces/grok/grok_loop_fire.jsonl`: the notice, then the parent's frames
    /// under a prompt named `subagent-completed-` and the helper's id); the same frames of Cursor Agent's own build were not recorded (a real run of it is owed). Taken for no turn they are words with no
    /// Working, no Stop and no Done, and a message said meanwhile is refused as the agent's `Session already has an active ACP prompt`. Cursor's own older program never does it, and a program that is not
    /// known yet is read as that one.
    fn starts_own_turns(&self, _initialize: &Value) -> bool {
        kind::asked().is_unified()
    }
}

/// The update with the helper's blocks left out of the words of its content (`without_helper_blocks`), or `None` where it has none of them.
fn without_helper_blocks_in(update: &Value) -> Option<Value> {
    let content = update.get("content")?.as_array()?;
    let marked = |entry: &Value| entry.get("content").and_then(|block| json_text(block, "text")).is_some_and(|words| without_helper_blocks(words) != words);
    if !content.iter().any(marked) {
        return None;
    }
    let mut cleaned = update.clone();
    for entry in cleaned.get_mut("content")?.as_array_mut()? {
        let Some(block) = entry.get_mut("content") else { continue };
        if let Some(words) = json_text(block, "text").map(without_helper_blocks) {
            block["text"] = Value::String(words);
        }
    }
    Some(cleaned)
}

/// A word of `from` that is there and not empty, trimmed.
fn trimmed_word<'a>(from: Option<&'a Value>, key: &str) -> Option<&'a str> {
    from.and_then(|from| json_text(from, key)).map(str::trim).filter(|words| !words.is_empty())
}

/// The helper of the unified `cursor-agent` (2.0.9, recorded on 2026-12-04 from a real helper turn, `tests/cursor_unified_helper.rs`). Its call is `spawn_subagent`: the input has the
/// `description` and the `prompt`, and the update that completes it says in `rawOutput` `{"type": "SubagentCompleted", subagent_id, subagent_type, output, tool_calls, turns, duration_ms}`.
/// The same numbers come once more as the program's own notice `subagent_finished` with `will_wake`, beside the `subagent_spawned` that opened the helper: `helper_notice` reads those two
/// (`_x.ai/session_notification`) under the same id, so a helper that the call waited for is ONE roster entry however the three come. A helper that runs in the background
/// (`run_in_background`) was not recorded, and what its call says is not known: the two notices are all that the Thread is told of it.
pub(crate) fn unified_helper(update: &Value, raw: &Value) -> Option<Vec<plan::Subagent>> {
    if json_text(raw, "type") != Some("SubagentCompleted") {
        return None;
    }
    let id = trimmed_word(Some(raw), "subagent_id")?;
    let input = update.get("rawInput");
    let agent = trimmed_word(Some(raw), "subagent_type").unwrap_or("subagent");
    // An end that names neither what the helper is for nor what it was sent to do (Grok Build's, SEEN on 2026-12-06: the update of the call's end has no `rawInput` and no title, and its `subagent_spawned`
    // notice had said both) says nothing of them, so what the roster already holds stands (`Subagent::absorb` takes only words that are there). The kind is no description of the work.
    let described = trimmed_word(input, "description").or_else(|| trimmed_word(Some(update), "title"));
    let description = described.unwrap_or_default();
    let task = trimmed_word(input, "prompt").unwrap_or(description);
    let number = |key: &str| raw.get(key).and_then(Value::as_u64).unwrap_or(0);
    Some(vec![plan::Subagent {
        id: id.to_string(),
        index: 0,
        agent: agent.to_string(),
        source: "cursor".to_string(),
        description: description.to_string(),
        status: plan::AgentStatus::Completed,
        task: task.to_string(),
        parent_call: trimmed_word(Some(update), "toolCallId").map(str::to_string),
        glance: Some(plan::Glance { tool_count: number("tool_calls"), millis: number("duration_ms"), ..plan::Glance::default() }),
        ..plan::Subagent::default()
    }])
}

/// What the unified program says of one of its helpers in a notice of its own (`_x.ai/session_notification`; the two frames were recorded on 2026-12-04, `tests/cursor_unified_helper.rs`):
/// `subagent_spawned` {subagent_id, child_session_id, subagent_type, description, model} when the helper starts, `subagent_finished` {subagent_id, status, tool_calls, turns, duration_ms,
/// tokens_used, output, will_wake} when it ends. A helper that runs in the background (the call's `run_in_background` is true unless it says otherwise) is told by nothing else: its call ends
/// at once. The helper is running at its start and, at its end, over with the two numbers that `unified_helper` reads and the first line of what it answered. Every other `sessionUpdate`
/// of the notice (`hook_execution`, `interaction_resolved`, `session_summary_generated`, `subagent_progress`) is not read.
///
/// A helper goes on by itself, and its own end is what the notice says: the roster holds it as running apart from the turn that began it (`detached`), so that a parent turn that ends while it
/// works (a helper in the background, or one that a Stop left, SEEN in the real run of 2026-12-11: the parent's Stop ended the parent at once and the helper's command went on for 80 more seconds)
/// does not mark it stopped, and says "done for now". `will_wake` is the program's word that the agent wakes with a turn of its own when the helper's result is in (SEEN on the same program in
/// Grok Build 1.0.89: `subagent_finished` with `will_wake` true, and right after it the words of the parent's turn with no prompt open, `starts_own_turns`).
fn helper_notice(params: &Value) -> Option<VendorRpcAction> {
    let update = params.get("update")?;
    let ended = match json_text(update, "sessionUpdate")? {
        "subagent_spawned" => false,
        "subagent_finished" => true,
        _ => return None,
    };
    // The helper's row is named by its session (`child_session_id`): that is what its own frames carry and what a Stop of it names. The recorded notices carry the same word twice.
    let id = trimmed_word(Some(update), "child_session_id").or_else(|| trimmed_word(Some(update), "subagent_id"))?.to_string();
    if !ended {
        let agent = trimmed_word(Some(update), "subagent_type").unwrap_or("subagent");
        let description = trimmed_word(Some(update), "description").unwrap_or(agent);
        return Some(VendorRpcAction::HelperNotice {
            helper: Box::new(plan::Subagent {
                id: id.clone(),
                agent: agent.to_string(),
                source: "cursor".to_string(),
                description: description.to_string(),
                status: plan::AgentStatus::Running,
                task: description.to_string(),
                detached: true,
                ..plan::Subagent::default()
            }),
            subagent: SubagentNote { id, name: Some(agent.to_string()), task: Some(description.to_string()), activity: None, done: false },
            wakes: false,
        });
    }
    let status = helper_end(json_text(update, "status").unwrap_or_default())?;
    let number = |key: &str| update.get(key).and_then(Value::as_u64).unwrap_or(0);
    let answer = json_text(update, "output").map(without_helper_blocks).unwrap_or_default();
    let activity = answer.lines().map(str::trim).find(|line| !line.is_empty()).map(|line| cut(line, 200));
    // What the roster already holds of the helper (its kind, what it is for) is left as it is: the end names neither.
    Some(VendorRpcAction::HelperNotice {
        helper: Box::new(plan::Subagent {
            id: id.clone(),
            source: "cursor".to_string(),
            status,
            glance: Some(plan::Glance { tool_count: number("tool_calls"), millis: number("duration_ms"), ..plan::Glance::default() }),
            ..plan::Subagent::default()
        }),
        subagent: SubagentNote { id, name: None, task: None, activity, done: true },
        wakes: update.get("will_wake").and_then(Value::as_bool) == Some(true),
    })
}

/// How a helper ended, by the word of `subagent_finished`'s `status`: `completed` and `success` are done, `failed` and `error` failed, and any other word of an end (`cancelled`, `killed`,
/// `stopped`, one that was not seen) is stopped, since nobody said that it completed. `pending` and `running` are no end: none.
fn helper_end(word: &str) -> Option<plan::AgentStatus> {
    Some(match word.trim().to_ascii_lowercase().as_str() {
        "pending" | "running" => return None,
        "completed" | "success" => plan::AgentStatus::Completed,
        "failed" | "error" => plan::AgentStatus::Failed,
        _ => plan::AgentStatus::Aborted,
    })
}

/// A helper's answer without the two blocks that the unified program writes after it for the model: `<subagent_meta>` (its id and numbers) and `<subagent_result>` (how to go on with it).
/// The program writes them AFTER the answer, on lines of their own, one of each kind (the meta block, then the result block, in the recorded runs; either order is read), so only a block that ends the
/// text goes: the text, trimmed, closes with the block's closing tag, and the last opening of that tag stands at the start of a line with no closing tag between. A block in the middle of the
/// answer, or one that words follow, is the helper's own (asked what the program writes, it quotes it), and so is a second block of a kind that was taken. What is left is trimmed; an answer that held
/// nothing else is nothing, and a text with no such block at its end is given back as it was.
fn without_helper_blocks(words: &str) -> String {
    const TAGS: [&str; 2] = ["subagent_meta", "subagent_result"];
    let mut body = words.trim_end();
    let mut taken = [false; 2];
    loop {
        let ending = TAGS.iter().enumerate().find_map(|(at, tag)| {
            if taken[at] {
                return None;
            }
            let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
            let before_close = body.strip_suffix(close.as_str())?;
            let start = before_close.rfind(open.as_str())?;
            let (before, inner) = (&before_close[..start], &before_close[start + open.len()..]);
            let on_a_line_of_its_own = before.is_empty() || before.ends_with('\n');
            if !on_a_line_of_its_own || inner.contains(close.as_str()) {
                return None;
            }
            Some((at, before.trim_end()))
        });
        let Some((at, rest)) = ending else { break };
        taken[at] = true;
        body = rest;
    }
    if taken.contains(&true) { body.trim().to_string() } else { words.to_string() }
}

/// The sentences that Cursor Agent's prompt sends as an agent message when it fails, and what each is (`failure_said_as_answer`). They are
/// the whole of the answer and nothing else: the text is the agent's, and so is the full stop that it leaves out.
const FAILURE_SENTENCES: [(&str, Option<FailureCause>); 4] = [
    ("Please sign in to continue", Some(FailureCause::SignedOut)),
    ("Upgrade your plan to continue", Some(FailureCause::PlanLimit)),
    ("Add a payment method to continue", Some(FailureCause::PlanLimit)),
    ("Check your settings to continue", None),
];

/// The words in which Cursor Agent says that the services it starts for a session did not start. Its whole sentence is `Failed to initialize session
/// services` (`Internal error` with that as the reason). The retry asks for its two ends, `failed` and `session services`, and not for the whole sentence: the
/// word between them is one that `words_insiders_tests` keeps out of a string a person may read, and a row that lets it in is the owner's to give. A failure that
/// says only one of the two (a sandbox that failed, services of a session that are busy) is not this one. What the real agent puts in its fields could not be read
/// here, so the retry keys on what the Thread has always said of it and on nothing else.
const SERVICES_FAILED_WORDS: [&str; 2] = ["failed", "session services"];

/// The longest `Error: ...` that is taken as the agent's failure: the adapter says the error's one message, and a model's answer that happens to
/// begin with the same word runs on, in paragraphs.
const MOST_ERROR_LINE: usize = 1000;

/// Whether `answer`, the whole of what the agent said since its last step, is one of the failures that Cursor Agent's prompt says as a reply
/// (b738): one of `FAILURE_SENTENCES`, or `Error: ` and a message. An answer that holds a sentence among other words is an answer, and so is
/// the one that begins with `Error:` in the lower case, has a paragraph after the first, or runs on past one error's length.
pub(crate) fn failure_said_as_answer(answer: &str) -> Option<SaidFailure> {
    let said = answer.trim();
    let bare = said.trim_end_matches('.');
    if let Some((_, cause)) = FAILURE_SENTENCES.iter().find(|(sentence, _)| *sentence == bare) {
        return Some(SaidFailure { cause: *cause, said: said.to_string() });
    }
    let message = said.strip_prefix("Error: ")?.trim();
    (!message.is_empty() && !said.contains("\n\n") && said.chars().count() <= MOST_ERROR_LINE)
        .then(|| SaidFailure { cause: None, said: said.to_string() })
}

/// One of the questions that Cursor's agent asks: what it asks, and the
/// answers that it gives to choose from (their ids, and their words).
#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    pub(crate) id: String,
    pub(crate) prompt: String,
    pub(crate) options: Vec<(String, String)>,
    pub(crate) multi: bool,
    pub(crate) title: Option<String>,
}

/// What the person gave to one question of a set: the rows they chose, in the order they gave them, the words of their own that went with
/// them, and the files that were attached to the answer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kept {
    pub(crate) chosen: Vec<usize>,
    pub(crate) text: Option<String>,
    /// The paths of the files that were attached to this question (`Input::Attach`): they end the words that the agent gets, once, as lines
    /// `Attached file: PATH` (`answer_files::fold`), and the window is given them again when the question is come back to. Files alone are
    /// kept for the question but are no answer (`is_answer`).
    pub(crate) files: Vec<String>,
    /// A question of several that was sent with none of its rows ticked and no words: the answer is the empty list, and it is an answer (`Query::nothing`), not a
    /// question that was gone by.
    pub(crate) none: bool,
}

impl Kept {
    /// Whether rows or words were given (or none of the rows of a question of several, said so): files alone are kept for a question that was left, and the
    /// question is still to be answered.
    pub(crate) fn is_answer(&self) -> bool {
        !self.chosen.is_empty() || self.text.is_some() || self.none
    }
}

impl Query {
    /// What came of rows and words that were given to this question: the rows it has, each once, and the words trimmed. Nothing when
    /// there is neither, which is no answer.
    pub(crate) fn given(&self, chosen: &[usize], text: Option<&str>) -> Option<Kept> {
        let mut rows: Vec<usize> = Vec::new();
        for &row in chosen {
            if row < self.options.len() && !rows.contains(&row) {
                rows.push(row);
            }
        }
        let text = text.map(str::trim).filter(|words| !words.is_empty()).map(str::to_string);
        (!rows.is_empty() || text.is_some()).then_some(Kept { chosen: rows, text, files: Vec::new(), none: false })
    }

    /// What a question of several is given when it is sent with nothing ticked and no words: the empty list, as an answer. Nothing for a question of one, which
    /// with no pick is gone by (`given` says none, and the set lets it go).
    pub(crate) fn nothing(&self) -> Option<Kept> {
        self.multi.then(|| Kept { none: true, ..Kept::default() })
    }

    /// What a question keeps of what was given when the person goes from it to another of the set: the answer, if there is one, with the files
    /// that were attached to it, or the files alone. Nothing when there is neither.
    pub(crate) fn held(&self, chosen: &[usize], text: Option<&str>, files: Vec<String>) -> Option<Kept> {
        match self.given(chosen, text) {
            Some(kept) => Some(Kept { files, ..kept }),
            None => (!files.is_empty()).then(|| Kept { files, ..Kept::default() }),
        }
    }

    /// What the agent is told of it: the ids of the rows, and the words of the person's own as `freeformText`, which end with the files.
    pub(crate) fn answer(&self, kept: &Kept) -> Value {
        let ids: Vec<&String> = kept.chosen.iter().map(|&row| &self.options[row].0).collect();
        let mut entry = json!({"questionId": self.id, "selectedOptionIds": ids});
        if let Some(words) = crate::answer_files::fold(kept.text.as_deref(), &kept.files) {
            entry["freeformText"] = json!(words);
        }
        entry
    }

    /// What is said of it, to the window and on the screen: the words of the rows, then the words of the person's own, then how many files
    /// went with them (never where).
    pub(crate) fn said(&self, kept: &Kept) -> String {
        let mut parts: Vec<&str> = kept.chosen.iter().map(|&row| self.options[row].1.as_str()).collect();
        parts.extend(kept.text.as_deref());
        let words = if parts.is_empty() && kept.none { tr!("None of these").to_string() } else { parts.join(", ") };
        crate::answer_files::said(&words, kept.files.len())
    }
}

/// Builds the window offer labels and [`chat::Shape`] for question `at` of a `cursor/ask_question` set.
pub(crate) fn question_window_shape(
    queries: &[Query],
    at: usize,
    kept: &[Option<Kept>],
    head: Option<String>,
    pictures: Vec<chat::AskPicture>,
) -> (Vec<String>, chat::Shape) {
    let query = &queries[at];
    let offers: Vec<String> = query.options.iter().map(|(_, words)| words.clone()).collect();
    let paged = queries.len() > 1;
    let given = kept.get(at).cloned().flatten().unwrap_or_default();
    let shape = chat::Shape {
        head,
        multi: query.multi,
        step: paged.then_some((at, queries.len())),
        // Every question has the row for words of the user's own, as Cursor's has: what is written goes as `freeformText`
        // (`settle_questions_pick`).
        free: Some("Other".to_string()),
        pictures,
        // What was given to a question is kept for it: a pick may carry words, and a set of more than one pages (a question that is
        // asked alone has no `step`, and so no pager).
        kept: true,
        picked: given.chosen,
        typed: given.text,
        // The files that were attached to it when it was left: the window shows them on the card again, and says them again with the answer.
        files: given.files,
        ..chat::Shape::default()
    };
    (offers, shape)
}

/// The questions that a `cursor/ask_question` asks. One that has nothing to
/// choose from is no question.
pub(crate) fn queries_of(params: &Value) -> Vec<Query> {
    let Some(list) = params.get("questions").and_then(Value::as_array) else {
        return Vec::new();
    };
    let title = json_text(params, "title").map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
    list.iter()
        .filter_map(|question| {
            let options: Vec<(String, String)> = question
                .get("options")?
                .as_array()?
                .iter()
                .filter_map(|option| {
                    let id = json_text(option, "id")?;
                    Some((id.to_string(), json_text(option, "label").unwrap_or(id).to_string()))
                })
                .collect();
            let multi = question.get("allowMultiple").and_then(Value::as_bool).unwrap_or(false);
            (!options.is_empty()).then(|| Query {
                id: json_text(question, "id").unwrap_or_default().to_string(),
                prompt: json_text(question, "prompt").unwrap_or("?").to_string(),
                options,
                multi,
                title: title.clone(),
            })
        })
        .collect()
}

/// The steps that Cursor's todos are: what is cancelled is done with.
pub(crate) fn steps_of(params: &Value) -> Vec<Step> {
    params
        .get("todos")
        .and_then(Value::as_array)
        .map(|todos| {
            todos
                .iter()
                .take(MOST_STEPS)
                .filter_map(|todo| {
                    let what = cut(json_text(todo, "content")?, MOST_STEP);
                    Some(match json_text(todo, "status") {
                        Some("completed") => Step { what, status: StepStatus::Done },
                        Some("cancelled") => Step { what: format!("{what} (canceled)"), status: StepStatus::Done },
                        Some("in_progress") => Step { what, status: StepStatus::Doing },
                        _ => Step { what, status: StepStatus::Pending },
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Converts structured todo phases into [`Step`] items for the transcript plan.
pub(crate) fn steps_from_phases(phases: &[plan::Phase]) -> Vec<Step> {
    phases
        .iter()
        .flat_map(|p| &p.tasks)
        .take(MOST_STEPS)
        .map(|t| Step {
            what: cut(&t.content, MOST_STEP),
            status: match t.status {
                plan::TodoStatus::Completed => StepStatus::Done,
                plan::TodoStatus::Abandoned => StepStatus::Done,
                plan::TodoStatus::InProgress => StepStatus::Doing,
                plan::TodoStatus::Pending | plan::TodoStatus::Blocked => StepStatus::Pending,
            },
        })
        .collect()
}

/// Merges `cursor/update_todos` with `merge: true` into existing phases by matching task content.
pub(crate) fn merge_todo_phases(current: &[plan::Phase], incoming: Vec<plan::Phase>) -> Vec<plan::Phase> {
    if current.is_empty() {
        return incoming;
    }
    let mut base: Vec<plan::Phase> = current.to_vec();
    for phase in incoming {
        let target_idx = base
            .iter()
            .position(|p| p.name == phase.name)
            .unwrap_or(0);
        if base.is_empty() {
            base.push(phase);
            continue;
        }
        let target = &mut base[target_idx];
        for task in phase.tasks {
            if let Some(existing) = target.tasks.iter_mut().find(|t| t.content == task.content) {
                existing.status = task.status;
                if !task.notes.is_empty() {
                    existing.notes = task.notes;
                }
            } else {
                target.tasks.push(task);
            }
        }
    }
    base
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::with_session;

    fn state(state: AgentState, message: Option<&str>) -> Verdict {
        Verdict::state(state, message.map(str::to_string))
    }

    fn working_at(activity: &str) -> Verdict {
        Verdict::Say(Told { state: Some(AgentState::Working), activity: Some(activity.into()), ..Told::default() })
    }

    #[test]
    fn the_session_that_cursor_agent_is_in_reaches_the_pane_with_what_it_does_and_is_the_one_to_go_back_to() {
        let id = "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44";
        // What the installed Cursor Agent puts in every report: the common fields, with `session_id` the conversation's.
        let report = |event: &str| {
            json!({
                "conversation_id": id, "session_id": id, "generation_id": "g-1", "model": "composer", "hook_event_name": event,
                "cursor_version": "2026.10.01", "workspace_roots": ["/w/app"], "user_email": null, "transcript_path": null,
                "prompt": "fix it", "command": "ls", "file_path": "/w/app/a.rs", "tool_name": "Shell", "status": "completed",
            })
        };
        for event in ["beforeSubmitPrompt", "postToolUse", "afterShellExecution", "afterFileEdit", "stop"] {
            let report = report(event);
            let Verdict::Say(told) = with_session(cursor(&report), &report) else { panic!("{event} says something") };
            assert_eq!(told.session.as_deref(), Some(id), "{event}");
            // The way a report is run when it goes through Claude Code's settings, which Cursor reads too.
            let Verdict::Say(through) = with_session(super::super::claude::claude(&report), &report) else { panic!("{event} says something") };
            assert_eq!(through, told, "{event}");
        }
        // An older Cursor Agent tells the conversation alone, and that is the session as well.
        let older = json!({"hook_event_name": "beforeSubmitPrompt", "conversation_id": "c-1_x", "prompt": "go"});
        let Verdict::Say(told) = with_session(cursor(&older), &older) else { panic!("it says") };
        assert_eq!((told.session.as_deref(), told.state), (Some("c-1_x"), Some(AgentState::Working)));
        // When it says both, the session is the one it calls so.
        let both = json!({"hook_event_name": "stop", "conversation_id": "c-2", "session_id": "s-2", "status": "completed"});
        let Verdict::Say(told) = with_session(cursor(&both), &both) else { panic!("it says") };
        assert_eq!(told.session.as_deref(), Some("s-2"));
        // A helper's report is not the agent's: it may be a session of its own.
        let helper = json!({"hook_event_name": "subagentStart", "conversation_id": "c-1", "session_id": "c-1", "subagent_id": "a1", "task": "look"});
        let Verdict::Say(told) = with_session(cursor(&helper), &helper) else { panic!("it says") };
        assert_eq!(told.session, None);
        // What is not an id is not typed into a shell to go back to it, from either field.
        for bad in ["a b", "x;rm -rf ~", "", "$(id)", "a/b"] {
            for key in ["session_id", "conversation_id"] {
                let mut report = json!({"hook_event_name": "stop", "status": "completed"});
                report[key] = json!(bad);
                let Verdict::Say(told) = with_session(cursor(&report), &report) else { panic!("it says") };
                assert_eq!(told.session, None, "{key} {bad:?}");
            }
        }
        // Where the session ends or begins there is nothing to say, as for the others.
        let begins = report("sessionStart");
        assert_eq!(with_session(cursor(&begins), &begins), Verdict::Clear);
    }

    #[test]
    fn cursor_works_and_is_done_and_says_what_it_did() {
        let said = |report: Value| cursor(&report);
        assert_eq!(
            said(json!({"hook_event_name": "beforeSubmitPrompt", "prompt": "fix it", "attachments": []})),
            Verdict::Say(Told { state: Some(AgentState::Working), task: Some("fix it".into()), ..Told::default() })
        );
        assert_eq!(
            said(json!({"hook_event_name": "postToolUse", "tool_name": "Shell", "tool_input": {"command": "npm test"}})),
            working_at("Ran npm test")
        );
        assert_eq!(
            said(json!({"hook_event_name": "postToolUse", "tool_name": "Read", "tool_input": {"path": "/a/b.rs"}})),
            working_at("Read b.rs")
        );
        assert_eq!(
            said(json!({"hook_event_name": "postToolUse", "tool_name": "Delete", "tool_input": {"path": "/a/old.rs"}})),
            working_at("Deleted old.rs")
        );
        assert_eq!(
            said(json!({"hook_event_name": "postToolUse", "tool_name": "MCP:linear_list"})),
            working_at("Used linear_list")
        );
        assert_eq!(said(json!({"hook_event_name": "afterShellExecution", "command": "ls -la", "output": "x"})), working_at("Ran ls -la"));
        assert_eq!(said(json!({"hook_event_name": "afterFileEdit", "file_path": "/p/q.rs", "edits": []})), working_at("Edited q.rs"));
        assert_eq!(said(json!({"hook_event_name": "stop", "status": "completed", "loop_count": 0})), state(AgentState::Done, None));
        assert_eq!(
            said(json!({"hook_event_name": "stop", "status": "aborted"})),
            state(AgentState::Done, Some("Interrupted"))
        );
        assert_eq!(
            said(json!({"hook_event_name": "stop", "status": "error"})),
            state(AgentState::Error, None)
        );
        assert_eq!(said(json!({"hook_event_name": "sessionStart", "session_id": "s"})), Verdict::Clear);
        assert_eq!(said(json!({"hook_event_name": "sessionEnd", "reason": "completed"})), Verdict::Clear);
        // What is not told of, and what is not Cursor's: an event that is left out of `CURSOR_EVENTS` says nothing of a state.
        assert_eq!(said(json!({"hook_event_name": "workspaceOpen"})), Verdict::Nothing);
        assert_eq!(said(json!({"hook_event_name": "afterAgentResponse", "text": "done"})), Verdict::Nothing);
        assert_eq!(said(json!({"hook_event_name": "Stop"})), Verdict::Nothing);
    }

    #[test]
    fn a_tool_that_failed_and_a_compaction_are_told_and_the_events_that_say_nothing_new_are_left_out() {
        let said = |report: Value| cursor(&report);
        // What the CLI of 2026.11.11 sends for a command that ran out of time.
        let failed = |kind: &str, interrupt: bool| {
            said(json!({
                "hook_event_name": "postToolUseFailure",
                "tool_name": "Shell",
                "tool_input": {"command": "npm test"},
                "error_message": "Command timed out after 30s",
                "failure_type": kind,
                "duration": 30000,
                "is_interrupt": interrupt,
            }))
        };
        assert_eq!(failed("timeout", false), working_at("Ran npm test"));
        assert_eq!(failed("error", false), working_at("Ran npm test"));
        // One that a permission refused did not run, and the agent goes on: at work, with no step to say.
        assert_eq!(failed("permission_denied", false), state(AgentState::Working, None));
        // One that the user cancelled is no sign of work: the `stop` that follows, `aborted`, says the turn is over.
        assert_eq!(failed("error", true), Verdict::Nothing);
        // The context is made smaller (what the CLI sends: how full it was and how much is to be summarised).
        let compacting = json!({
            "hook_event_name": "preCompact",
            "trigger": "auto",
            "context_usage_percent": 85,
            "context_tokens": 120000,
            "context_window_size": 128000,
            "message_count": 45,
            "messages_to_compact": 30,
            "is_first_compaction": true,
        });
        assert_eq!(said(compacting.clone()), working_at("Compacting the conversation"));
        // Both go into the hooks, and none of the ten that are left out does.
        let (_, added) = cursor_add(None).unwrap().unwrap();
        assert!(added.contains(&"postToolUseFailure") && added.contains(&"preCompact"), "{added:?}");
        for left_out in [
            "preToolUse",
            "beforeShellExecution",
            "beforeMCPExecution",
            "beforeReadFile",
            "afterMCPExecution",
            "beforeTabFileRead",
            "afterTabFileEdit",
            "afterAgentThought",
            "afterAgentResponse",
            "workspaceOpen",
        ] {
            assert!(!CURSOR_EVENTS.contains(&left_out), "{left_out}");
        }
        // What the hook answers a compaction with is no message to the person: `{}`.
        assert_eq!(HOOKS.reply_of(Some(&compacting)), Some("{}"));
    }

    #[test]
    fn cursor_says_which_helper_by_what_it_was_asked() {
        let started = cursor(&json!({
            "hook_event_name": "subagentStart", "subagent_id": "abc", "subagent_type": "explore",
            "task": "Look at the auth flow"
        }));
        let ended = cursor(&json!({
            "hook_event_name": "subagentStop", "status": "completed", "subagent_type": "explore",
            "task": "Look at the auth flow", "summary": "It is in auth.rs"
        }));
        let (Verdict::Say(started), Verdict::Say(ended)) = (started, ended) else { panic!() };
        let (started, ended) = (started.subagent.unwrap(), ended.subagent.unwrap());
        assert_eq!(started.id, ended.id, "the end has no number of its own: the task is what it is known by");
        assert_eq!(started.name.as_deref(), Some("explore"));
        assert!(!started.done && ended.done);
        assert_eq!(ended.activity.as_deref(), Some("It is in auth.rs"));
    }

    #[test]
    fn a_helper_of_cursors_alone_leaves_the_agent_as_it_was() {
        for event in ["subagentStart", "subagentStop"] {
            let Verdict::Say(told) = cursor(&json!({"hook_event_name": event, "task": "t", "subagent_type": "explore"})) else {
                panic!("{event}")
            };
            assert_eq!(told.state, None, "{event}");
        }
    }

    #[test]
    fn cursor_gets_its_hooks_as_they_are_listed_and_the_version_of_the_file() {
        let (text, added) = cursor_add(None).unwrap().unwrap();
        assert_eq!(added, CURSOR_EVENTS);
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(value["hooks"]["stop"][0]["command"], run_for("cursor"));
        // What is his stays where it was, whatever the version he gave.
        let before = r#"{"version": 2, "hooks": {"stop": [{"command": "./audit.sh", "loop_limit": 3}], "preToolUse": [{"command": "./guard.sh"}]}}"#;
        let (after, _) = cursor_add(Some(before)).unwrap().unwrap();
        let value: Value = serde_json::from_str(&after).unwrap();
        assert_eq!(value["version"], 2);
        let stop = value["hooks"]["stop"].as_array().unwrap();
        assert_eq!((stop.len(), stop[0]["command"].as_str(), stop[0]["loop_limit"].as_u64()), (2, Some("./audit.sh"), Some(3)));
        assert_eq!(value["hooks"]["preToolUse"].as_array().unwrap().len(), 1, "what Cursio does not listen to is not touched");
        assert!(cursor_add(Some(&after)).unwrap().is_none(), "not added twice");
        assert_eq!(cursor_has(Some(&after)).unwrap().len(), CURSOR_EVENTS.len());
        // Taken out, his are left.
        let (gone, removed) = cursor_remove(Some(&after)).unwrap().unwrap();
        assert_eq!(removed.len(), CURSOR_EVENTS.len());
        let value: Value = serde_json::from_str(&gone).unwrap();
        assert_eq!(value["hooks"]["stop"].as_array().unwrap().len(), 1);
        assert_eq!(value["hooks"].as_object().unwrap().len(), 2, "his two events, and no more");
        assert!(cursor_remove(Some(&gone)).unwrap().is_none());
        // What cannot be understood is not touched.
        assert!(cursor_add(Some(r#"{"hooks": []}"#)).unwrap_err().contains("not an object"));
        assert!(cursor_add(Some(r#"{"hooks": {"stop": {}}}"#)).unwrap_err().contains("not a list"));
        assert!(cursor_add(Some("[1]")).is_err());
    }

    #[test]
    fn cursor_acp_queries_steps_and_todo_phase_merging() {
        let params = json!({
            "title": "Pick mode",
            "questions": [
                {
                    "id": "q1",
                    "prompt": "Which approach?",
                    "allowMultiple": true,
                    "options": [{"id": "a", "label": "Fast"}, {"id": "b", "label": "Thorough"}]
                }
            ]
        });
        let queries = queries_of(&params);
        assert_eq!(queries.len(), 1);
        assert_eq!(queries[0].id, "q1");
        assert!(queries[0].multi);
        assert_eq!(queries[0].title.as_deref(), Some("Pick mode"));
        let kept = queries[0].given(&[0, 1], Some("custom")).unwrap();
        assert_eq!(queries[0].said(&kept), "Fast, Thorough, custom");
        assert_eq!(queries[0].answer(&kept), json!({"questionId": "q1", "selectedOptionIds": ["a", "b"], "freeformText": "custom"}));

        let todos = json!({
            "todos": [
                {"content": "Step 1", "status": "completed"},
                {"content": "Step 2", "status": "in_progress"}
            ]
        });
        assert_eq!(
            steps_of(&todos),
            vec![
                Step { what: "Step 1".into(), status: StepStatus::Done },
                Step { what: "Step 2".into(), status: StepStatus::Doing },
            ]
        );
    }

    #[test]
    fn a_question_keeps_the_files_that_were_attached_to_it_and_files_alone_are_no_answer() {
        let params = json!({"questions": [{"id": "q1", "prompt": "Which shot?", "options": [{"id": "a", "label": "Left"}, {"id": "b", "label": "Right"}]}]});
        let queries = queries_of(&params);
        let query = &queries[0];
        let files = vec!["/w/a.png".to_string(), "/w/b.log".to_string()];
        // A pick with two files: the label says how many and never where, and the words that the agent gets end with them, once.
        let kept = query.held(&[1], None, files.clone()).unwrap();
        assert!(kept.is_answer());
        assert_eq!(query.said(&kept), "Right \u{b7} 2 files");
        assert_eq!(
            query.answer(&kept),
            json!({"questionId": "q1", "selectedOptionIds": ["b"], "freeformText": "Attached file: /w/a.png\nAttached file: /w/b.log"})
        );
        // With words of the person's own they come first, and one file is said in the singular.
        let kept = query.held(&[0], Some(" this one "), files[..1].to_vec()).unwrap();
        assert_eq!(query.said(&kept), "Left, this one \u{b7} 1 file");
        assert_eq!(query.answer(&kept)["freeformText"], json!("this one\n\nAttached file: /w/a.png"));
        // No files: what it was, byte for byte.
        let plain = query.held(&[0], None, Vec::new()).unwrap();
        assert_eq!((query.said(&plain), query.answer(&plain)), ("Left".to_string(), json!({"questionId": "q1", "selectedOptionIds": ["a"]})));
        // Files alone are kept for the question that was left and are no answer; nothing at all is nothing.
        let only = query.held(&[], Some("  "), files.clone()).unwrap();
        assert!(!only.is_answer() && only.files == files, "{only:?}");
        assert_eq!(query.held(&[], Some("  "), Vec::new()), None);
        // The window is told them back with the question when it is come back to, and a question that kept none has none.
        let (_, shape) = question_window_shape(&queries, 0, &[Some(only)], None, Vec::new());
        assert!(shape.files == files && shape.picked.is_empty() && shape.typed.is_none(), "{shape:?}");
        let (_, shape) = question_window_shape(&queries, 0, &[None], None, Vec::new());
        assert!(shape.files.is_empty());
    }
}
