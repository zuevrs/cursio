//! Vendor specification for OpenCode.

use super::draft_frame::{DraftFrame, Edge, Placeholder};
use super::{CallWords, FailureCause, McpConfigShape, Reworded, SaidFailure, TerminalStop, VendorAcpQuirks, VendorAskedStore, VendorHooks, VendorId, VendorSpec};
use super::own_log::{OwnLog, Shape};
use super::reword::{Earlier, HelperFrame};
use super::settings_sheet::{FileFormat, KeyKind, Rule, RuleBase, SettingKey, SettingsFile, Skip, folder_file, project_file};
use super::SettingsSheet;
use crate::acp::plan;
use crate::hooks::{Verdict, warp};
use crate::install::Hooked;
use crate::plugins::{self, Which};
use crate::sessions::{Past, Product, Reach};
use crate::update_version;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str()
}

fn some(words: Option<&str>) -> Option<&str> {
    words.filter(|words| !words.trim().is_empty())
}

pub struct OpenCodeHooks;
pub static HOOKS: OpenCodeHooks = OpenCodeHooks;
pub struct OpenCodeSessions;
pub static SESSIONS: OpenCodeSessions = OpenCodeSessions;

pub struct OpenCodeQuirks;
pub static QUIRKS: OpenCodeQuirks = OpenCodeQuirks;

use super::effort_look::{EffortLook, Handle, Hue, Ramp, Show};
/// What OpenCode keeps of the seven kinds of the Customize view and where (`customize.rs`): skills from its own folders (`opencode_skills.txt`, with
/// the older singular `skill`), `.agents/skills` and Claude Code's; rules as the agent sheet names them; commands in `command` and `commands`;
/// plugins as `plugins/*.{ts,js}` (`opencode_plugins.txt`). It has agents (`opencode agent`), with no folder that was read.
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, Place, Shape, Spot, MD, SCRIPTS};
    Customize {
        skills: Cell::Has(
            Place::of(&[
                Spot::slash(Base::Agent, "skills", Shape::SkillDirs),
                Spot::slash(Base::Agent, "skill", Shape::SkillDirs),
                Spot::slash(Base::Project, ".opencode/skills", Shape::SkillDirs),
                Spot::slash(Base::Project, ".opencode/skill", Shape::SkillDirs),
            ])
            .also(&[VendorId::Claude])
            .shared(),
        ),
        servers: Cell::Has(Place::FROM_CARD),
        rules: Cell::Has(Place::of(&[Spot::new(Base::Project, "CLAUDE.md", Shape::File), Spot::new(Base::Agent, "AGENTS.md", Shape::File)]).shared()),
        commands: Cell::Has(Place::of(&[Spot::new(Base::Agent, "command", MD), Spot::new(Base::Agent, "commands", MD)])),
        hooks: Cell::Has(Place::FROM_CARD),
        subagents: Cell::Unknown,
        plugins: Cell::Has(Place::of(&[Spot::new(Base::Agent, "plugins", SCRIPTS), Spot::new(Base::Project, ".opencode/plugins", SCRIPTS)])),
        unread: &[],
    }
};

/// What OpenCode's own screen takes where Settings reaches it too (`own_screen`): `opencode auth logout` signs out, and `/mcps` turns its servers on and off.
const OWN_SCREEN: super::own_screen::OwnScreen = super::own_screen::OwnScreen {
    sign_out: super::own_screen::SignOut::Line("opencode auth logout"),
    servers: super::own_screen::Way::Screen("/mcps"),
    plugins: super::own_screen::Way::Unknown,
    rules: super::own_screen::Way::Unknown,
    hooks: super::own_screen::Way::Unknown,
    allowed: super::own_screen::Way::Unknown,
    tasks: super::own_screen::Way::Unknown,
};

/// How OpenCode's own screen draws what is typed and not sent (`draft_frame`, `Edge::Bar`, b4734; read on the six real screens of OpenCode 1.19.0 captured on 2026-11-05,
/// `real_screens/opencode-1.19.0_110x34_*`): no mark and no rule, but a column of bars at the left after a margin (two columns in a Thread, eighteen on the start screen, where the box
/// stands in the middle of the screen with its hint row under it and its status row nine rows lower), the words after two spaces, a blank bar row over and under them, the row of
/// the mode and the model inside the bars (`Build \u{b7} glm-5.3-flash router`), and under that an edge of `\u{2580}` that begins with `\u{2579}`. The cursor is not hidden and stands where the
/// words end, so the card is not `ghost`: the text alone is read as well as the text with the cursor. The empty box of a start screen shows `Ask anything\u{2026} "Fix a TODO in the codebase"`
/// (the example is another at each start); the shell mode's `Run a command\u{2026} "..."` is named from OpenCode's own words, not seen. A paste or a picture stands in the field as
/// `[Pasted ~N lines]` and `[Image N]` (from OpenCode's own words, not seen on a screen); no word of the foot says the screen is at something else that `agent_sense` does not already know.
pub const DRAFT_FRAME: DraftFrame = DraftFrame {
    edge: Edge::Bar,
    marks: &[],
    indent: 0,
    foot: &[],
    status_row: false,
    foot_rows: 4,
    ghost: false,
    placeholders: &[Placeholder::Wraps("Ask anything\u{2026} \"", "\""), Placeholder::Wraps("Run a command\u{2026} \"", "\"")],
    stands_for: &["[Pasted ~", "[Image"],
    elsewhere: &[],
};

/// The plugin file of OpenCode 1 and the server part of the folder of OpenCode 2 are the same text: one `const` read twice by the card (a `static`)
/// is one copy in the program.
const PLUGIN_JS: &str = include_str!("../../extensions/opencode.js");

/// The variable of OpenCode's own that moves its database (read in the program's own text, 2.4.5: no word is `opencode.db` in its data folder, `:memory:` is a database that no file holds, and any other word
/// is the file, below the data folder where it is not from the root). The reads of the sessions follow it (`session_picks_read::database_in`), and the login shell is asked for it as it is for a folder
/// (`moved_homes::HOMES`), so that a window that was opened from the Dock reads the database that the person's own terminal writes.
pub(crate) const DATABASE_VARIABLE: &str = "OPENCODE_DB";

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::OpenCode,
    key: "opencode",
    display_name: "OpenCode",
    chip_label: "OpenCode",
    tui_binary: "opencode",
    binaries: &["opencode", "opencode-acp"],
    aliases: &["open-code", "open code"],
    default_acp_command: Some("opencode acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some("--prompt "),
    config_env_var: Some("OPENCODE_CONFIG_DIR"),
    config_env_vars: &["OPENCODE_CONFIG_DIR"],
    default_home_rel: ".config/opencode",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-opencode.svg",
    mcp_config_rel: Some("opencode.json"),
    mcp_config_alt_rels: &["opencode.json", "opencode.jsonc"],
    mcp_config_in_home_root: false,
    mcp_shape: Some(McpConfigShape::OpenCodeMcp),
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    mcp_cli_setup: None,
    mcp_project_discovery_rels: &["opencode.json"],
    mcp_home_discovery_rels: &[".config/opencode/opencode.json"],
    mcp_has_embedded_projects_table: false,
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: false,
    prompt_folders: &[("command", false), ("commands", false)],
    hooks: Some(&HOOKS),
    sessions: None,
    acp_quirks: &QUIRKS,
    asked_sessions: Some(&SESSIONS),
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "the favicon inside the opencode binary of the opencode-ai package: #131010, greys and white, no hue",
    },
    settings_sheet: Some(&SHEET),
    // OpenCode: terminal green, a choice of this table (its mark has no hue, see `mark`); a block that sweeps the track, as a cursor does.
    effort_look: EffortLook {
        word: None,
        rainbow: false,
        show: Show::Scan,
        handle: Handle::Square,
        dark: Hue { base: 0x3FCF8E, glow: 0xC6FFE3 },
        light: Hue { base: 0x0B7448, glow: 0x2BAA70 },
        ramp: Ramp::Blocks,
    },
    // The words of a start line that raise it, and what it is at least: `POWER` below (b191).
    power: POWER,
    // The latest release of OpenCode's own repository, which is where its 2 line is released: the `latest` of the npm package `opencode-ai` stays on the
    // 1 line (1.19.5 on 2026-11-14), so a feed that asked npm could never tell a person on 2.2.7 that 2.3.0 is out. The tag is `v2.3.0`. The name is the one that
    // the 1.19.5 program carries itself (`anomalyco/opencode`, in its address for bug reports, its container image and its tap); GitHub sends the old
    // `sst/opencode` on to it, and the check takes a redirect to another name for no answer at all.
    update_feed: super::update_feed::Feed::GithubTag("anomalyco/opencode"),
    // OpenCode's own words: "Run /update in the TUI or `opencode upgrade`" (its docs; the task build34_update_notices_agents, 2026-10-25).
    update_line: Some("opencode upgrade"),
    // `opencode upgrade` never leaves the 1 line: the jump to 2 is `opencode upgrade --major` (the line of the 2 install script says so for an existing 1), which in OpenCode's own words is
    // "upgrade to OpenCode 2 and remove OpenCode 1" (read on 2026-12-04). The row types it and never runs it.
    update_major: Some(super::update_feed::Major { line: "opencode upgrade --major", words: "upgrade to OpenCode 2 and remove OpenCode 1" }),
    // Its mode `plan`: "Plan mode with edit tools disabled".
    side: Some(super::side::plan(
        "Plan mode with edit tools disabled",
        "chat_options.rs, fixtures::opencode (the mode `plan`)",
        None,
    )),
    // The recorded handshake of `opencode acp` says `loadSession: true` (`traces/opencode`), and its `session/list` is what the card
    // reads.
    wake: super::wake::Wake::Load,
    // OpenCode is given Cursio's tools at an address and starts programs all the same (`refuses_programs` stays false, so the person's Library programs go beside the address). The
    // address is the one way in that leads back to the Thread, and the question tool is only there. This line and the one under it are one change (`tools_door_tests`, b4733): if a real
    // OpenCode ever refuses the address in `session/new`, both go back to `Stdio` and `false` together. Its recorded handshake (`traces/opencode`, 1.2.15) says nothing of
    // `mcpCapabilities`, and an OpenCode that says it takes no address is given the program as it ever was while the Thread says once that it cannot ask with a card
    // (`Engine::say_no_address`); a real OpenCode has not been asked yet which of the two it is.
    tools_door: super::ToolsDoor::Http,
    // `opencode acp` is started with its own question tool switched off (`acp/cli.rs`, `OPENCODE_ENABLE_QUESTION_TOOL`: ACP cannot answer one, and the agent would wait for
    // ever), so a Thread of it had no way to put a question to the person except in words. Cursio gives it its own, as it does dsh, Codex and Cursor Agent. That is the 1 line's fact: the
    // 2 line asks with the protocol's own question and says which line it is in `initialize`, so a Thread of it is given none of ours (`asks_by_itself`).
    lacks_question_tool: true,
    // The 2 line's installer is first: it is what the vendor's own pages give a person who comes new (`opencode.ai/v2/install`, read on 2026-12-04). The old installer refuses 2 in its own words (it
    // `only installs OpenCode 1`) and is the second line, with npm's `opencode-ai`, which has stayed on 1.19.6: those two are the 1 line's. A PC is shown the npm line only (`install_with` below), which is the
    // 1 line's still: how a PC gets 2 was not read. The `curl ... | bash` lines need nothing said; the npm line needs a Node.js, and a computer with no Node.js has no npm: it says so wherever it is shown, as the
    // first line on a PC and as the third on a Mac.
    install: &[
        super::first_hour::InstallWay { label: "curl", line: "curl -fsSL https://opencode.ai/v2/install | bash", note: "" },
        super::first_hour::InstallWay { label: "curl", line: "curl -fsSL https://opencode.ai/install | bash", note: "" },
        super::first_hour::InstallWay { label: "npm", line: "npm install -g opencode-ai", note: tr_const!("OpenCode needs Node.js.") },
    ],
    sign_in: "opencode auth login",
    known_bad: &[],
    first_screen: super::first_hour::FirstScreen {
        signed_in: super::first_hour::SignedIn { files: &[".local/share/opencode/auth.json"], ..super::first_hour::SignedIn::NOTHING },
        takes_provider_keys: true,
        ..super::first_hour::FirstScreen::STANDARD
    },
    // The 1 line's. OpenCode 2's own screen has no `--model` (nor `--agent`: both are flags of `opencode run`), so a line that begins a screen asks `screen_words_on` and
    // `terminal_model_flag_read`, which set this and the mode flag below aside wherever the program is not READ as the 1 line (`here.rs`).
    terminal_model_flag: Some("--model"),
    session: super::session_facts::SessionFacts {
        // OpenCode's screen takes `--session` for the id of the session to go on with (it is in its help).
        resume_words: &["opencode", "--session"],
        format: None,
        fork: super::session_facts::ForkOnScreen::No,
        native_source: Some(crate::library::NativeSource::OpenCode),
        wire: "open_code",
        in_a_thread: super::session_facts::InAThread::Never,
        fork_at_a_message: false,
    },
    mcp_install: true,
    extension: Some(super::extension::Extension {
        source: PLUGIN_JS,
        folder_var: Some("OPENCODE_CONFIG_DIR"),
        xdg_subdir: Some("opencode"),
        home_rel: &[".config", "opencode"],
        file_rel: &["plugins", "cursio.js"],
        noun: "plugins",
        when_read: "an OpenCode that is running reads its plugins when it starts",
        // OpenCode 2 reads the part of a plugin that runs in its own screen (the one with the terminal of the pane) only from a folder that has the part for its server, `index.js`,
        // beside it. The server part is the file of the 1 line as it stands (it carries the shape that each line reads), so the folder holds that text and the part for the screen.
        folder_form: Some(super::extension::FolderForm {
            folder_rel: &["plugins", "cursio"],
            files: &[("index.js", PLUGIN_JS), ("tui.js", include_str!("../../extensions/opencode_tui.js"))],
        }),
    }),
    hook_words: super::hook_words::HookWords::NONE,
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[".local/share/opencode"],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    client_terminal: false,
    outer_session_env: &[],
    // A box of bars, read by its shape alone (`Edge::Bar`, `DRAFT_FRAME`, b4734); it was refused until the kind was written, for a wrong word in a Thread's field is worse than none.
    draft_frame: Some(&DRAFT_FRAME),
    // Named by OpenCode's own `--help` (`-v, --version`).
    version_args: Some(&["--version"]),
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    // Its own `--help`: `-m, --model` (line 46). It names no flag for how much the model thinks.
    terminal_picks: super::terminal_picks::TerminalPicks { model: true, effort: None, typed: &[] },
    forced_effort: None,
    // Native on Windows: the npm registry of 2026-11-10 lists `opencode-windows-x64`, `opencode-windows-arm64` and a baseline build for `opencode-ai` (the saved page that
    // said WSL2 only, which the plan's table had from it, was old). Its first line is for a Unix shell (`curl ... | bash`), so Windows is given the npm one, which a PowerShell,
    // a `cmd` and a Git Bash all run. No folder of its own under the profile was read, so none is written (`.config/opencode` is the card's home, as on every system).
    windows: super::windows::OnWindows { install_with: Some("npm"), ..super::windows::OnWindows::NATIVE },
    // The newest user message of the session in its database and `model.json` of its state folder say the model, the variant and the agent in force.
    // Its modes are the names of its agents and `--agent` takes a name (its own help): the first of them is the one it begins with.
    session_picks: super::session_picks::SessionPicks {
        record: Some(super::session_picks::Record::OpenCodeStore),
        mode: Some(super::session_picks::ModeFlag { flag: "--agent", words: &[], any_word: true }),
    },
    // No reader (build272): its list of sessions that run is `GET /session/status` of a server (`opencode serve`) whose address only the person's own
    // command line knows, and its sessions are rows of a database that Cursio has no reader for. Asking it would mean starting it.
    running: None,
    mode_look: MODE_LOOK,
    // `opencode attach URL --session ID` is a screen onto a server that runs (`serve`, `web`, or a screen begun with `--port`): both read and type, any number of screens. The address is said by
    // the start line alone, and Cursio keeps none yet, so no session of OpenCode is listed and nothing is joined until the start of a server is remembered (`sessions::join::remembered`).
    // A server that was begun with a password asks for it in `OPENCODE_SERVER_PASSWORD`, which a screen reads from its own environment.
    // The 1 line's: the 2 line has no `attach`, a second screen there being `--server URL --session ID` (`here::JOIN_TWO`, which `join_here` gives where the program is of the 2 line).
    join: super::join::Door::Server { attach: &["attach", "{address}", "--session", "{id}"], password: Some("OPENCODE_SERVER_PASSWORD") },
    air: &[],
    // `opencode models` prints one `provider/model` on each line (its own `--help`) and starts no session. No one-shot: it keeps its sessions where only it can read them
    // and no wire of it is recorded.
    model_list: super::model_list::ModelList::Command { argv: &["models"], parse: super::model_list::Parse::Slugs },
    // The commands of OpenCode's own screen, but `/thinking`, which the window's own command answers first (`chat_offer::cannot`). OpenCode's ACP ends the turn with no answer
    // for a `/name` that it does not advertise (`compact` apart), so a line typed with one of these showed as sent and nothing came back. `agents` is the window's `/mode` where the
    // Thread has a mode to change (`Builtin::alias_in`, b2397), and stays here for the Thread that has none. `highlights` is one more of its screen's commands that no Thread answers.
    // `usage` (its limits: the Go allowance and the budgets of its Console workspace, `usage.show`, "View usage") and `stats` (`stats.open`, "Usage statistics") are the two that say what a
    // person has used: the build of 2.4.x registers both under these slashes in its screen, and its ACP carries neither the limits (`usage_update` has `used`, `size` and `cost`) nor a
    // command of either name.
    screen_only: &[
        "agents", "connect", "copy", "debug", "editor", "exit", "export", "help", "highlights", "mcps", "move", "org", "redo", "rename", "sessions", "skills", "stats",
        "themes", "timeline", "timestamps", "usage", "variants", "warp", "workspaces",
    ],
    // Its way to sign in is a terminal way of its own (`opencode auth login`), which a Thread already runs at the pane's terminal: nothing here changes.
    sign_in_route: super::SignInRoute::InThread,
    initialize_within_secs: None,
    own_screen: OWN_SCREEN,
    // OpenCode's list of commands has `/exit` (`screen_only` above; `chat_offer::screen_lists_tests` holds the list, read on 2026-12-05): it ends the program and leaves the shell.
    exit_line: Some("/exit"),
    delivery: super::delivery::Delivery::FIRST_TURN_AND_SKILL
        .flag_unknown(
            "its saved help page lists no flag that adds words to its system prompt (`--agent` picks a persona and `--prompt` is the first message), and its `instructions` are a key of the person's own config, which Cursio never edits",
        )
        .extension_unknown(
            "the saved page of its plugins shows no hook that adds words to the system prompt of a session (the hooks it shows are `event`, `tool.execute.before`, `shell.env`, `tool` and `experimental.session.compacting`, which adds to the summary of a compaction alone)",
        ),
    // Real screens of OpenCode 1.19.0 (2026-11-05), real runs of the Thread's cells on 1.19.5 (2026-11-25) and on 2.4.5, the 2 line (2026-12-05 to 2026-12-09).
    tested_versions: Some(super::tested_versions::TestedVersions::between("1.19.0", "2.4.5")),
    profile_forms: None,
    restart_words: super::restart_words::OPENCODE,
};

/// What kind each of OpenCode's agents is when it is shown as a mode (`mode_look`): `plan` has the edit tools off and plans; `build` is its own agent, which no frame says
/// anything about asking for, so it is `Other`.
const MODE_LOOK: super::mode_look::ModeLook = {
    use super::mode_look::ModeKind::*;
    super::mode_look::ModeLook { modes: &[("build", Other), ("plan", Plan)], others: &[] }
};

/// What the words of an OpenCode start line mean for its power (`power`). It is at least `Safe`: its plan agent has the edit tools off
/// ("Plan mode with edit tools disabled", `chat_options.rs` fixture `opencode`), however wide its `build` agent is ("Default agent with all
/// tools enabled"). The one word is from `opencode --help` and `opencode run --help` as they were read on 2026-10-25 (b191);
/// before that this card said nothing and every start of it was unknown. Read again on 2026-10-28 (fix120, d2,
/// the help of `opencode` itself, not of `opencode run`): `--auto` is still the one word. `--pure` ("run without external plugins") only lowers,
/// and `--port`, `--hostname`, `--mdns` and `--cors` say where its server listens, which is no step of this ladder.
const POWER: super::power::PowerTable = super::power::PowerTable {
    floor: super::power::Level::Safe,
    words: &[super::power::PowerWord {
        flags: &["--auto"],
        value: None,
        level: super::power::Level::Full,
        why: "`opencode --help` and `opencode run --help` (read on 2026-10-25): \"auto-approve permissions that are not explicitly denied (dangerous!)\"",
    }],
    // What each mode of an OpenCode Thread means (build76): its `Session Mode`, in its own words (`chat_options.rs` fixture `opencode`). The plan
    // agent has the edit tools off. The build agent is wide and says nothing of asking, so it is no statement, and the start word (`--auto`) decides.
    mode_power: &[
        super::power::ModePower {
            id: "build",
            name: "build",
            level: super::power::Level::Unknown,
            why: "no statement: \"Default agent with all tools enabled\" (chat_options.rs fixture `opencode`) says what it can use and not whether it asks first, so the start words decide",
        },
        super::power::ModePower {
            id: "plan",
            name: "plan",
            level: super::power::Level::Safe,
            why: "the agent words it \"Plan mode with edit tools disabled\" (chat_options.rs fixture `opencode`)",
        },
    ],
    bare: None,
    terminal_only: &[],
};

/// How a Stop is typed into OpenCode's own screen: TWO Escapes, 0.4 s apart, each a write of its own. The first Escape only arms it (its
/// footer goes on saying `esc interrupt` and the turn goes on); the second, a moment later, stops it. Found with a real OpenCode 1.19.0
/// on 2026-10-22 (a shell command of 91 s was running): one Escape left the command running for good, two Escapes 0.4 s apart ended it
/// in 1.0 s. Claude Code, omp, Cursor Agent and pi stop on one. 0.4 s is the one gap measured with the real agent; the 70 ms that a
/// person's keys are spaced by in `press_keys` was never tried against it. Read through `VendorSpec::terminal_stop`.
pub const TERMINAL_STOP: TerminalStop = TerminalStop { presses: 2, gap_ms: 400 };

/// How OpenCode says No at a permission ask: its answers are three buttons side by side, `Allow once`, `Allow always` and `Reject`, and the refusing one
/// is `Reject`. It is found by that word on the helper's screen (`vendors::refusal`, `Server::plugin_deny`).
pub const REFUSAL: super::refusal::Refusal = super::refusal::Refusal::of(&["Reject"]);

/// What the settings sheet says of OpenCode (`agent_sheet`). `model` and `small_model` are keys of its documented config schema,
/// from memory; its file may be `opencode.jsonc` with comments, which the sheet reads and never writes. Its Claude Code fallback,
/// `CLAUDE.md`, is read only where there is no `AGENTS.md` (its rules page).
const SHEET: SettingsSheet = SettingsSheet {
    door: tr_const!("OpenCode settings"),
    file: Some(SettingsFile { names: &["opencode.json", "opencode.jsonc"], format: FileFormat::Jsonc }),
    keys: &[
        SettingKey { id: "model", label: "Model", about: "What a new Thread starts with", paths: &[&["model"]], kind: KeyKind::Text },
        SettingKey { id: "small", label: "Small model", about: "For titles and other small jobs", paths: &[&["small_model"]], kind: KeyKind::Text },
    ],
    counted: &[],
    rules: &[
        project_file("AGENTS.md"),
        Rule::File {
            base: RuleBase::Project,
            name: "CLAUDE.md",
            skip: Some(Skip { unless: &["AGENTS.md"], why: "Not read: AGENTS.md comes first", above: None }),
        },
        folder_file("AGENTS.md"),
    ],
    project_servers: &["opencode.json"],
};

/// What OpenCode says, as the whole of its answer to a turn that it ends well, when the model it was asked for is not an id of its catalog (b2375: a Thread's footer said `DeepSeek V4 Flash
/// worked for 3s` under it). It is the refusal of a model that is not to be had.
const MODEL_ID_REFUSAL: &str = "OpenCode models use provider/model ids. Wait for the catalog to load, then pick a model.";

/// The line of OpenCode that its answer to `initialize` says it is (`agentInfo.version`): the 1 line where it says nothing a person could read as a version.
fn line_said(initialize: &Value) -> Line {
    Line::of(initialize.get("agentInfo").and_then(|info| text(info, "version")))
}

impl VendorAcpQuirks for OpenCodeQuirks {
    /// Measured with the real agent on 2026-11-10 (version 1.19.0): `opencode acp` answers `initialize` 2.5 s after it is started.
    fn warm_initialize(&self) -> Option<std::time::Duration> {
        Some(std::time::Duration::from_millis(2500))
    }

    /// Held from the moment its screen is up (fix471, his A986b): on his own trip `initialize` took 3.65 s after the press back to the Thread, and the screen was not quiet
    /// for the two seconds that the rule of a quiet screen asks.
    fn warm_on_screen(&self) -> bool {
        true
    }

    /// OpenCode 2 takes a message into the turn that runs (PR #54394; `service.ts` and `turn.ts` of its `packages/cli/src/acp`, read at 2.2.7): `_session/steering`
    /// with the session and the prompt answers `injected`, or `promptRequired` with the reason `noRunningTurn` when no turn is at work, and it needs no opt-in to say
    /// that, so the request has no `_meta` (Claude Code's adapter wants one). It says so at the top of its `initialize` answer (`_meta.steering.supported`) and the
    /// engine asks only an agent that did, so OpenCode 1.19.0, which says nothing, keeps stopping the turn and sending the message. Seen with a real 2.4.4 on 2026-12-04: it answered
    /// `{"outcome": "injected"}` while a turn was at work, and `promptRequired` (`noRunningTurn`) when none was. The message is read at the next step of the turn, so while a shell command
    /// runs it waits for the command (the same recording: acted on after a `sleep 12`; a real 2.4.5 with a command of 91 s said nothing of it for a minute) and the engine stops the
    /// turn instead (`Engine::steer_in_agent`: this card does not move the command to the background).
    fn steer_into_turn_request(&self, session_id: &str, prompt: &Value) -> Option<(&'static str, Value)> {
        if session_id.trim().is_empty() || prompt.as_array().is_none_or(|blocks| blocks.is_empty()) {
            return None;
        }
        Some(("_session/steering", serde_json::json!({"sessionId": session_id, "prompt": prompt})))
    }

    /// OpenCode 2 answers the report of a helper that ended in the background with a turn of its own: its words and calls come with no prompt open, and nothing says that the turn began or ended
    /// (seen with 2.4.4: a command that was declined while a helper ran in the background, and the helper's report). Its 1 line never did.
    fn starts_own_turns(&self, initialize: &Value) -> bool {
        line_said(initialize).is_two()
    }

    /// OpenCode 2 needs no switch for its question tool and asks with `elicitation/create` (2.4.4), which the Thread shows as the card that every agent's questions are.
    fn asks_by_itself(&self, initialize: &Value) -> bool {
        line_said(initialize).is_two()
    }

    fn extract_task_subagent(&self, update: &Value, raw: Option<&Value>) -> Option<Vec<plan::Subagent>> {
        subagent_from_task(update, raw)
    }

    /// OpenCode 2's call that launches a helper is answered at once with the status `completed`, the helper's session and its own status (`metadata.status`, `running`), and a note that says that a report will come as a
    /// message of its own (SEEN on 2.4.4 and 2.4.5, `traces/opencode/opencode_helpers.jsonl`): the helper is at work, and the call is no more than its start. Read as the end of the call it said Done at launch with that
    /// note as its output. The frame is read as the call still at work with no output, and what ends it is the helper's end (`holds_helpers_by_turn`). A result that says another status, none or a `metadata` that
    /// is no object, a call that failed, one that names no agent or no session, and every other frame are left as they came.
    fn helper_frame(&self, update: &Value, _earlier: Option<Earlier<'_>>) -> Option<HelperFrame> {
        if text(update, "sessionUpdate")? != "tool_call_update" || text(update, "status")? != "completed" {
            return None;
        }
        if !subagent_from_task(update, update.get("rawOutput"))?.iter().any(|helper| helper.detached) {
            return None;
        }
        let mut frame = update.as_object()?.clone();
        frame.insert("status".into(), serde_json::json!("in_progress"));
        frame.remove("content");
        Some(HelperFrame::Said { update: Value::Object(frame), fact: None })
    }

    /// OpenCode 2 reports the end of a helper that ran in the background as a turn of its own, in a message that quotes the helper's result, and says it in no frame that names the helper: the roster keeps it at
    /// work for the turn that follows the one that launched it (`Engine::close_held_helpers`).
    fn holds_helpers_by_turn(&self) -> bool {
        true
    }

    /// OpenCode 2 titles a call that a helper made by the helper's own title, a colon and the tool (`Read README.md first line: read`, SEEN on 2.4.5; `_meta["opencode/child-session"].title` is the helper's
    /// title), so each row of a helper said what the helper was for and none said what the step did. The row is said as the agent's own calls are: a read by its file, any other call by the name of its tool.
    /// A call that no helper made, and a title that is not the helper's title and the tool, are left as the agent said them. A call of the tool that runs code (Code Mode, whose title is the tool's bare name) is
    /// named by the first line of its code, as a command is named by its own: a helper's call of it too (`code_mode`).
    fn reword_call(&self, call: &CallWords<'_>) -> Option<Reworded> {
        if let Some(code) = code_mode::first_line(call) {
            return Some(Reworded::titled(code));
        }
        let helper = call.meta?.get("opencode/child-session")?.get("title")?.as_str()?;
        let tool = call.title.strip_prefix(helper)?.strip_prefix(": ")?.trim();
        if tool.is_empty() {
            return None;
        }
        let read = if call.kind == "read" { call.file().and_then(Reworded::read) } else { None };
        Some(read.unwrap_or_else(|| Reworded::titled(tool)))
    }

    /// OpenCode 2's answer of a read is a header with the path and the lines that were read, then each line of the file after its number (`1: alpha one`, 2.4.4): the row of the call has the path already, so it
    /// keeps the lines of the file (`read_words`). The 1 line's answer is another shape and is shown as it was said.
    fn read_result_without_numbers(&self, text: &str) -> Option<String> {
        read_words::without_header_and_numbers(text)
    }

    /// OpenCode 1 words a command that printed nothing as `(no output)` and ends the words of one that its tool stopped at the time limit with a note for the model between tags (`<shell_metadata>`, 1.19.5): the
    /// row shows what the command printed, and the sentence of the note without its tags (`shell_words`). The 2 line says what a command printed as it is, and a result that is not of those shapes is left as it was said.
    fn normalize_shell_output(&self, content: &[Value], raw: &Value, _input: Option<&Value>, _status: &str) -> Option<(Vec<Value>, Option<i32>)> {
        shell_words::shown(content, raw)
    }

    /// OpenCode 2 retries a request that its provider refused ten times before it fails the turn, and says each wait in `session_info_update` (`_meta["opencode/retry"]`, 2.4.4): the window
    /// says it, so that the minute and a half of a provider that is down is not a silence (`provider_retry`).
    fn provider_retry(&self, update: &Value, now: i64) -> Option<Option<crate::acp::omp_rpc::RetryNotice>> {
        provider_retry::wait_of(update, now)
    }

    /// Found with a real OpenCode on 2026-10-22: with a config that names no provider it says nothing at all to a Thread, not even an error,
    /// and with one it starts at once. The Thread says it while it waits, and the engine says it when its wait ends in the failure to start
    /// (`fix193`, b819), where it said a question about the protocol. The words name the command that sets a provider up, which is the line of the card's own `sign_in` (b4751): a person who is sent to
    /// its Terminal knows what to type there.
    fn silent_start_note(&self) -> Option<&'static str> {
        Some("OpenCode says nothing until a provider is set up. Set one up in its Terminal with opencode auth login.")
    }

    /// Found with a real OpenCode on 2026-11-03 (`fix182`, b721): at the usage limit of its free model the agent says nothing at all on the
    /// wire, and the error stands only in its own log.
    fn own_log(&self) -> Option<&'static OwnLog> {
        Some(&OWN_LOG)
    }

    /// SEEN with a real OpenCode 2.4.5 on 2026-12-11 (`acp/tests/real_signed_out/opencode-2.4.5.json`): with no provider set up it opens a Thread and takes the first message, and when the allowance of its free model is used
    /// up it says so on the wire now, as the error -32603 `Internal error: Free usage limit reached. Connect a provider or subscribe to OpenCode Go to keep going, or switch models.` with `data` `{service: session, errorName:
    /// provider.free-limit, status: 429, retryAfterMs: 15535000}`. That is the refusal that its log used to be the only place of (`own_log`): the sentence is the agent's own and says what to do, so it is given as it stands,
    /// without the name of the code that the protocol puts in front. Any other `errorName` is none that was seen, and is read as every failure is.
    fn provider_refusal(&self, data: &Value, said: &str) -> Option<String> {
        if data.get("errorName").and_then(Value::as_str) != Some("provider.free-limit") {
            return None;
        }
        let words = said.trim();
        let words = words.strip_prefix("Internal error:").unwrap_or(words).trim();
        (!words.is_empty()).then(|| words.to_string())
    }

    /// Found with a real OpenCode on 2026-12-09: `opencode-pty`, the manager of the terminals of its commands (`own_programs`), which it starts when a command first goes to the background and keeps to the end of the session.
    fn own_programs(&self) -> &'static [&'static str] {
        &["opencode-pty"]
    }

    /// The refusal of a model that is not an id (`MODEL_ID_REFUSAL`), when it is the whole answer, is the failure of a model that is not to be had: the window words it as its own line with
    /// the press that picks another model, and the turn does not end in a green `Done` under the agent's sentence (b2375). The sentence stays as the agent said it. The same words among
    /// others are an answer, and so is any cut piece of them.
    fn failure_in_answer(&self, answer: &str) -> Option<SaidFailure> {
        let said = answer.trim();
        (said.trim_end_matches('.') == MODEL_ID_REFUSAL.trim_end_matches('.')).then(|| SaidFailure { cause: Some(FailureCause::ModelGone), said: said.to_string() })
    }
}

/// OpenCode's log, in the two shapes that its versions write (one `<timestamp>.log` for each run in 1.2, one rolling `opencode.log` in
/// 1.19, in the data folder `XDG_DATA_HOME` moves). The failure of a request to the provider is an `ERROR` line that says `stream error`,
/// names the session (`session.id=ses_x`; older files `sessionID=`) and has the provider's words in `error.error`:
///  - 1.19.0, copied from the file `opencode.log` of the owner's Mac on 2026-11-04 (`fix192`, b813; the lines are in
///    `src/acp/tests/own_log.rs`): `timestamp=2026-11-04T05:13:43.396Z level=ERROR run=031ae05a message="stream error" providerID=opencode
///    modelID=big-pickle session.id=ses_x small=false agent=build mode=primary error.error="AI_APICallError: <the provider's words>"`. The
///    agent asks the small model for a title in the same turn and logs ITS failure the same way, with `small=true agent=title` and the AI
///    SDK's `AI_RetryError: Failed after 3 attempts.` in front of the same words: it is no failure of the person's request (`not_this`).
///  - 1.2.20, the HEAD of a line copied from the files of a Mac mini (`INFO  2026-09-17T17:49:20 +240ms service=default ...`; none of those
///    files has an `ERROR` line): the rest, `ERROR 2026-11-03T14:17:05 +12ms service=llm session.id=ses_x stream error error.error=
///    AI_APICallError: <the words>`, is FROM MEMORY and was never seen in a real file.
///
/// The facts are read by `acp::engine::own_log`; what the reading may and may not do is said there.
static OWN_LOG: OwnLog = OwnLog {
    folder: ".local/share/opencode/log",
    moved_by: Some(("XDG_DATA_HOME", "opencode/log")),
    ends: ".log",
    shapes: &[Shape::Keyed { level: "level", time: "timestamp" }, Shape::Bare { time_word: 1 }],
    read_from: "OpenCode 1.19.0 and 1.2.20",
    level: "ERROR",
    says: &["stream error"],
    not_this: &["small=true"],
    session_keys: &["session.id", "sessionID", "sessionId"],
    words_keys: &["error.error=", "error.message=", "error="],
};

/// OpenCode `task` tool calls carry a single subagent in `rawInput` (`subagent_type`, `description`, `prompt`)
/// and `rawOutput.metadata.sessionId`. The 2 line's `subagent` tool says `agent` in the input and `sessionID` in the result, and a `sessionID`
/// is a helper's only where the input names an agent: another tool's result may carry one. The result also says the helper's own `status`, `running`, since the call only
/// starts the helper: such a helper is told as one that runs apart and is at work, and nothing says when it ends (`holds_helpers_by_turn`; `acp::child::helper_began_by`, `Transcript::filled_in`).
pub(crate) fn subagent_from_task(update: &Value, raw: Option<&Value>) -> Option<Vec<plan::Subagent>> {
    let input = update.get("rawInput");
    let named_agent = input.and_then(|inp| some(text(inp, "agent")));
    let session_id = raw
        .and_then(|r| r.get("metadata"))
        .and_then(|m| some(text(m, "sessionId")).or_else(|| named_agent.and_then(|_| some(text(m, "sessionID")))))?;
    let agent = input
        .and_then(|inp| some(text(inp, "subagent_type")).or_else(|| some(text(inp, "subagentType"))).or(named_agent))
        .unwrap_or("subagent")
        .to_string();
    let description = input
        .and_then(|inp| some(text(inp, "description")))
        .or_else(|| some(text(update, "title")))
        .unwrap_or(agent.as_str())
        .to_string();
    let task = input
        .and_then(|inp| some(text(inp, "prompt")))
        .unwrap_or(description.as_str())
        .to_string();
    // The 2 line's launch call is over at once, and its result says the helper's own status: `running` is a helper at work, and it runs apart from the turn that launched it.
    let running = named_agent.is_some() && launched_and_running(update, raw);
    let status = match text(update, "status") {
        _ if running => plan::AgentStatus::Running,
        Some("completed") => plan::AgentStatus::Completed,
        Some("in_progress" | "pending") => plan::AgentStatus::Running,
        _ => plan::AgentStatus::Completed,
    };
    Some(vec![plan::Subagent {
        id: session_id.to_string(),
        index: 0,
        agent,
        source: "opencode".to_string(),
        description,
        status,
        task,
        assignment: String::new(),
        session_file: Some(session_id.to_string()),
        parent_call: some(text(update, "toolCallId")).map(str::to_string),
        detached: running,
        glance: None,
        can_stop: false,
        task_type: None,
        stopping: false,
        output_file: None,
        wakes_nobody: false,
    }])
}

/// Whether the result of a call says that the helper that it launched is at work: `metadata.status` is `running` (the 2 line's `subagent` tool), and the call did not fail. A status of another word, none, and a `metadata`
/// that is no object say nothing of the kind.
fn launched_and_running(update: &Value, raw: Option<&Value>) -> bool {
    raw.and_then(|raw| raw.get("metadata")).and_then(|metadata| text(metadata, "status")) == Some("running") && text(update, "status") != Some("failed")
}

impl VendorAskedStore for OpenCodeSessions {
    fn sessions(&self, roots: &[PathBuf], dir: &Path, reach: Reach<'_>) -> Vec<Past> {
        crate::asked::sessions_in(Product::OpenCode, dir, roots, reach)
    }

    fn has_content(&self, dir: &Path, who: &str, cwd: &Path, id: &str) -> bool {
        crate::asked::has_content(dir, who, cwd, id)
    }

    /// Found with a real OpenCode 1.19.5 on 2026-11-15: `session/new` makes a session at once and titles it `New session - 2026-11-14T20:21:03.817Z` (the time
    /// it was made, in ISO form, with or without milliseconds) until a first prompt names it; `session/load` of such a session replays nothing, as it has nothing.
    fn is_placeholder(&self, title: &str) -> bool {
        is_new_session_title(title)
    }

    /// OpenCode keeps no session file; its messages are in its database, which `sqlite3` reads (`sessions::opencode_tail`).
    fn reads_tail(&self) -> bool {
        crate::sessions::opencode_tail::can_read()
    }

    fn tail(&self, id: &str, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
        crate::sessions::opencode_tail::rows(id, exchanges)
    }
}

/// OpenCode's own title for a session that nobody has written in: `New session - ` and then an ISO time (`YYYY-MM-DDTHH:MM:SS`, `.fff` and `Z`), and nothing
/// after it, so that a title that a person's first words made is never taken for it.
fn is_new_session_title(title: &str) -> bool {
    let Some(time) = title.trim().strip_prefix("New session - ") else { return false };
    let time = time.strip_suffix('Z').unwrap_or(time);
    let (seconds, fraction) = match time.split_once('.') {
        Some((seconds, fraction)) => (seconds, Some(fraction)),
        None => (time, None),
    };
    // `YYYY-MM-DDTHH:MM:SS` as bytes: a digit where the mask says `9`, the very sign where it says a sign (never a slice of the text: it may be any).
    let shaped = seconds.len() == 19 && seconds.bytes().zip(b"9999-99-99T99:99:99").all(|(byte, mask)| if *mask == b'9' { byte.is_ascii_digit() } else { byte == *mask });
    shaped && fraction.is_none_or(|fraction| !fraction.is_empty() && fraction.bytes().all(|byte| byte.is_ascii_digit()))
}

/// The two forms in which OpenCode takes a plugin, by the line of its versions. The file that Cursio puts in the `plugins` folder
/// (`extensions/opencode.js`) carries BOTH, so that each line reads it whole: a default export that has an `id`, the `server(input)` of the 1
/// line and the `setup(context)` of the 2 line, with the named export that an OpenCode older than 1.4 takes for the plugin itself. What the
/// two lines read was read in their own source (a 1 line takes a default object with a `server`, or else every export as a function; a 2 line
/// decodes the default as `{id, effect|setup}` and ignores the named ones), and the shape was run against both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PluginForm {
    /// A function: what the 1 line reads, and what the oldest OpenCode reads by name.
    Function,
    /// An object with an `id` and a `setup`: what the 2 line reads, and what the file also is.
    Object,
}

/// The line of OpenCode that a program is of. The 2 line speaks the same protocol as the 1 line and words much of it otherwise (it has no `--model` or
/// `--agent` on its own screen, a helper runs apart from the turn that began it, the agent may begin a turn of its own), so every place that has to tell
/// them apart asks `Line::of` and none reads a number of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    /// Up to 1.99: what Cursio was made for, and what `Line::of` and `Line::here` take a program for that cannot be asked or does not say a version. The words that only this line
    /// takes go on a screen's line only where the program is READ as this line (`Line::known_here`), never where it is taken for it.
    One,
    /// From 2.0.0.
    Two,
}

impl Line {
    /// The line that `version` (what the program's `--version` said, the whole of its first line as the program prints it (`opencode v2.4.5`) or the version read
    /// out of it, or what its `initialize` answered in `agentInfo.version`) is of: the 2 line from 2.0.0, the 1 line before. A version that is not read, or does not read
    /// as one, is taken for the 1 line, which is what the plugin file has always been put in for; an OpenCode that Cursio cannot ask is not told anything it does not
    /// know. The window keeps and asks the first line as it is (`here`), and a name in front of the number is no reason to read none: the first word that reads as a version
    /// is the version (`update_check::agents::installed_in`). It is a plain function of a string, so that a test says it on both sides of the line and no program starts.
    pub(crate) fn of(version: Option<&str>) -> Line {
        Line::read(version).unwrap_or(Line::One)
    }

    /// The line that `version` is read as, and none where it does not read as a version at all: no answer, an empty one, a word, or the first row of the help page that a
    /// program prints for a flag it does not know. `of` is this with the 1 line for what is not read; a flag that only the 1 line takes is put on no line for what is not
    /// read (`here::flags_go_on_the_line`).
    pub(crate) fn read(version: Option<&str>) -> Option<Line> {
        let major = version
            .and_then(|said| crate::update_check::agents::installed_in(said).or_else(|| update_version::from_tag(said)))
            .and_then(|version| version.split(|sign: char| !sign.is_ascii_digit()).next().and_then(|major| major.parse::<u32>().ok()))?;
        Some(if major >= 2 { Line::Two } else { Line::One })
    }

    /// Whether it is the 2 line.
    pub(crate) fn is_two(self) -> bool {
        self == Line::Two
    }
}

/// The form of plugin that the OpenCode of `version` reads: the line says it (`Line::of`).
fn plugin_form_of(version: Option<&str>) -> PluginForm {
    if Line::of(version).is_two() { PluginForm::Object } else { PluginForm::Function }
}

/// What a person is told after the other lines of `cursio hooks install` and `status` when their OpenCode is of the 2 line. The plugin is put in
/// there as a folder (`extension_in_a_folder`), whose part for OpenCode's own screen tells the pane; nothing is wrong, but that screen has less to tell
/// of a turn than OpenCode 1's plugin has, and a person whose rail looks quieter than a colleague's should know why rather than think it was not put in.
fn two_line_note(version: &str) -> String {
    format!(
        "(OpenCode {version} is of the 2 line: the plugin is put in as a folder, which its own screen reads, and the rail hears when a turn begins, ends or \
         fails and when a permission is asked; it does not hear the words of the prompt, or each tool as it is used)"
    )
}

/// Whether what a person's command came to (`said`, as `plugins::command` gave it) is told with the line of OpenCode it is for: the command that
/// puts the file in and the one that says how it stands, when neither went wrong. Taking the file out has nothing to do with it, and a command
/// that failed has words of its own; neither asks the program for its version.
fn tells_the_form(verb: &str, said: &(Vec<String>, Option<String>)) -> bool {
    matches!(verb, "install" | "status") && said.1.is_none()
}

/// `said`, and after its lines the note of `two_line_note` when the OpenCode of `version` is of the 2 line. `version` is given as a string, so
/// that a test says it on both sides of the line.
fn with_the_two_line_note(said: (Vec<String>, Option<String>), version: Option<&str>) -> (Vec<String>, Option<String>) {
    let (mut lines, problem) = said;
    if plugin_form_of(version) == PluginForm::Object && let Some(version) = version {
        lines.push(two_line_note(version));
    }
    (lines, problem)
}

/// What `what` says, asked up to twice: the second time only when the first gave none. A busy computer (a load of thirty and more was seen) can keep a program
/// past the time that the reader waits for it, and a second ask finds it warm; a version taken for unread on the first ask would put the plugin in the form of the
/// 1 line, which OpenCode 2 reads none of.
fn asked_up_to_twice(mut what: impl FnMut() -> Option<String>) -> Option<String> {
    what().or_else(what)
}

/// The version of the OpenCode on this computer, asked of its program now (`--version`, by the reader that the Agents page and the update pass
/// share, `update_check::agents::read_again`, up to twice: `asked_up_to_twice`). None where it is not found or does not say. A program is started, so
/// this is for a command that a person gave (`cursio hooks install`, `status`) and never for a page that is only drawn. A test starts none: it gives the
/// version to `plugin_form_of` as a string.
fn opencode_version_asked() -> Option<String> {
    if cfg!(test) {
        return None;
    }
    let dirs = crate::agents::search_dirs();
    asked_up_to_twice(|| crate::update_check::agents::read_again(VendorId::OpenCode, &dirs).ok())
}

/// Whether the program of OpenCode is on this computer. A test starts nothing and looks at nothing: it says so to `with_the_unread_note`.
fn opencode_is_here() -> bool {
    !cfg!(test) && crate::agents::find(SPEC.tui_binary, &crate::agents::search_dirs()).is_some()
}

/// What a person is told after the other lines of `cursio hooks install` and `status` when the program is here and its version could not be read, though it
/// was asked twice: a version that is not read is taken for the 1 line, so what was put in (or is looked at) is its one file, which OpenCode 2 reads none of.
/// Nothing is wrong with the file; the program only did not say, and the next command asks again.
fn unread_note() -> &'static str {
    "(OpenCode's version could not be read, so the plugin is the one file that OpenCode 1 reads and not the folder that OpenCode 2 reads; \
     run `cursio hooks install opencode` again when `opencode --version` answers)"
}

/// `said`, and after its lines the note of `unread_note` when the program is `here` and `version` is none. Both are given, so that a test says them.
fn with_the_unread_note(said: (Vec<String>, Option<String>), version: Option<&str>, here: bool) -> (Vec<String>, Option<String>) {
    let (mut lines, problem) = said;
    if here && version.is_none() {
        lines.push(unread_note().to_string());
    }
    (lines, problem)
}

impl VendorHooks for OpenCodeHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        warp(report)
    }

    fn folder(&self) -> PathBuf {
        Which::OpenCode.folder()
    }

    fn is_installed(&self) -> (Hooked, String) {
        plugins::hooked(Which::OpenCode)
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        plugins::hooked_in(Which::OpenCode, folder)
    }

    /// OpenCode 2 reads a plugin's part for its own screen only from a folder; the 1 line reads one file. What a window asks does not wait for the program: the line is
    /// what is known of it now (`Line::here`).
    fn extension_in_a_folder(&self) -> bool {
        Line::here().is_two()
    }

    /// The person's own command: it asks the program for its version, so that a person whose OpenCode is of the 2 line is told what that line
    /// tells less of. What a window does for a folder it names (`install_or_remove_in`) starts no program and says nothing of it.
    fn install_or_remove(&self, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        // Taking the plugin out takes out both of its forms and asks no program; the other two commands are done in the form that this OpenCode reads.
        if !matches!(verb, "install" | "status") {
            return plugins::command(verb, Which::OpenCode, dry);
        }
        let version = opencode_version_asked();
        let said = plugins::command_in_form(verb, Which::OpenCode, &Which::OpenCode.folder(), dry, Line::of(version.as_deref()).is_two());
        if !tells_the_form(verb, &said) {
            return said;
        }
        let said = with_the_two_line_note(said, version.as_deref());
        with_the_unread_note(said, version.as_deref(), opencode_is_here())
    }

    /// The same as in the agent's own folder: a file there that is not Cursio's own is somebody's, and is neither written over nor taken away.
    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        plugins::command_in(verb, Which::OpenCode, folder, dry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn opencode_task_tool_call_extracts_subagent() {
        let update = json!({
            "toolCallId": "call-42",
            "status": "in_progress",
            "rawInput": {
                "subagent_type": "explore",
                "description": "Find ACP quirks",
                "prompt": "Inspect src/vendors"
            },
            "rawOutput": {
                "metadata": {
                    "sessionId": "ses_abc123"
                }
            }
        });
        let agents = QUIRKS.extract_task_subagent(&update, update.get("rawOutput")).unwrap();
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0].id, "ses_abc123");
        assert_eq!(agents[0].agent, "explore");
        assert_eq!(agents[0].source, "opencode");
        assert_eq!(agents[0].description, "Find ACP quirks");
        assert_eq!(agents[0].task, "Inspect src/vendors");
        assert_eq!(agents[0].status, plan::AgentStatus::Running);
        assert_eq!(agents[0].parent_call.as_deref(), Some("call-42"));
    }

    /// OpenCode 2 is released on GitHub and not under the npm name that the card used to ask, so its newest version is the latest release of its own
    /// repository, read as the check reads any such feed. The stand-in is the head that GitHub sends for that address; no network is asked.
    #[test]
    fn the_newest_version_is_the_latest_github_release_of_opencodes_own_repository() {
        use crate::update_check::{read_head, valid_repo, Answer};
        use crate::vendors::update_feed::Feed;
        let Feed::GithubTag(repo) = SPEC.update_feed else { panic!("the 2 line is not on npm under `opencode-ai`: {:?}", SPEC.update_feed) };
        assert!(valid_repo(repo) && repo == "anomalyco/opencode", "the name that the program itself carries: {repo}");
        let head = |status: &str, to: &str| format!("HTTP/2 {status} \r\nserver: GitHub.com\r\nlocation: {to}\r\ncontent-length: 0\r\n\r\n");
        let tag = |tag: &str| head("302", &format!("https://github.com/{repo}/releases/tag/{tag}"));
        assert_eq!(read_head(&tag("v2.3.0"), repo), Answer::Newest("2.3.0".to_string()));
        assert_eq!(read_head(&tag("v2.2.7"), repo), Answer::Newest("2.2.7".to_string()));
        // A person on 2.2.7 is told of 2.3.0, and one on the last 1 release is told that the 2 line is out.
        assert!(crate::update_version::is_newer("2.2.7", "2.3.0") && crate::update_version::is_newer("1.19.5", "2.3.0"));
        // The old name of the repository is sent on to the new one, and that is an answer about another repository: nothing is read from it.
        let moved = head("301", "https://github.com/anomalyco/opencode/releases/latest");
        assert_eq!(read_head(&moved, "sst/opencode"), Answer::Nothing);
        assert_eq!(read_head(&tag("v2.3.0"), "sst/opencode"), Answer::Nothing);
    }
}

#[cfg(test)]
mod plugin_tests;

mod code_mode;
mod here;
mod provider_retry;
mod read_words;
mod shell_words;
#[cfg(test)]
pub(crate) use here::forced;
// What the line of OpenCode is read from for a thread that may wait: the copy of the program that `Line::asked` finds (`agents::copies_tests` says which one that is, and it is a test of Unix alone).
#[cfg(all(test, unix))]
pub(crate) use here::program as program_here;
#[cfg(test)]
mod tui_tests;
#[cfg(test)]
mod two_line_tests;
#[cfg(test)]
mod screen_line_tests;
