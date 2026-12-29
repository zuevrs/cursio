//! Vendor specification for pi.

use super::draft_frame::{DraftFrame, Edge};
use super::{AdapterLine, McpCliSetup, McpConfigShape, SessionFold, VendorAcpQuirks, VendorHooks, VendorId, VendorSessionStore, VendorSpec};
use super::settings_sheet::{FileFormat, KeyKind, Pick, Rule, RuleBase, SettingKey, SettingsFile, Skip, folder_file, project_file, word};
use super::SettingsSheet;
use crate::hooks::{Verdict, warp};
use crate::install::Hooked;
use crate::plugins::{self, Which};
use crate::sessions::{Homes, Past, Product, Reach};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct PiHooks;
pub static HOOKS: PiHooks = PiHooks;

pub struct PiSessions;
pub static SESSIONS: PiSessions = PiSessions;

pub struct PiQuirks;
pub static QUIRKS: PiQuirks = PiQuirks;

/// Whether the file that says pi is signed in stands in pi's own folder, which `PI_CODING_AGENT_DIR` moves (`VendorSpec::sign_in_is_in_its_folder`): a person who moved pi has the file there, and
/// what the default folder still holds is what a pi that was run before the move left, which the pi that they run now does not read.
pub const SIGN_IN_IN_ITS_FOLDER: bool = true;

use super::effort_look::{EffortLook, Handle, Show};
/// What pi keeps of the seven kinds of the Customize view and where (`customize.rs`): skills from its own folders and from `.agents/skills` (its
/// document `pi_skills.md`), rules as the agent sheet names them, prompts as its commands, extensions (`pi_extensions.md`: `~/.pi/agent/extensions/*.ts`, and `.pi/extensions` of a project, which
/// `docs/extensions.md` of pi 1.5.2 lists under "Extension Locations" as the same layouts) as its plugins, counted and never written: a script that lies directly in the folder is one, and an extension that
/// is a folder with an `index.ts` in it (the page's other two layouts) is not counted, as omp's and OpenCode's are not. It has no subagents on purpose (`pi_readme.md`, line 19: it "skips features like
/// sub-agents and plan mode").
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, Place, Shape, Spot, MD, SCRIPTS};
    Customize {
        skills: Cell::Has(Place::of(&[Spot::slash(Base::Agent, "skills", Shape::SkillDirs), Spot::slash(Base::Project, ".pi/skills", Shape::SkillDirs)]).shared()),
        servers: Cell::Has(Place::FROM_CARD),
        rules: Cell::Has(
            Place::of(&[
                Spot::new(Base::Project, "CLAUDE.md", Shape::File),
                Spot::new(Base::Project, ".pi/SYSTEM.md", Shape::File),
                Spot::new(Base::Agent, "AGENTS.md", Shape::File),
            ])
            .shared(),
        ),
        commands: Cell::Has(Place::of(&[Spot::new(Base::Agent, "prompts", MD)])),
        hooks: Cell::Has(Place::FROM_CARD),
        subagents: Cell::Not("it has no subagents, on purpose"),
        plugins: Cell::Has(Place::of(&[Spot::new(Base::Agent, "extensions", SCRIPTS), Spot::new(Base::Project, ".pi/extensions", SCRIPTS)])),
        unread: &[],
    }
};

/// What pi's own screen takes where Settings reaches it too (`own_screen`): `/logout` removes the provider's sign-in.
const OWN_SCREEN: super::own_screen::OwnScreen = super::own_screen::OwnScreen {
    sign_out: super::own_screen::SignOut::Screen("/logout"),
    servers: super::own_screen::Way::Unknown,
    plugins: super::own_screen::Way::Unknown,
    rules: super::own_screen::Way::Unknown,
    hooks: super::own_screen::Way::Unknown,
    allowed: super::own_screen::Way::Unknown,
    tasks: super::own_screen::Way::Unknown,
};

/// The box of pi 1.7.0, known by its shape alone: pi draws no mark (`Edge::Rules` with no `marks`, `draft_frame`). Seen on its real screens (`real_screens_tests`, 110 columns and 70): the words stand
/// on rows of their own from the first column between a rule as wide as the screen and another, and under them come the folder and a row of figures with the model (`0.0%/128k (auto)  glm-5.3-flash`).
/// Nothing in the box says that it is the box, and pi draws other things between two such rules (its `Update Available` notice, its answers), so the box is read only where the cursor stands in it (the
/// card is `ghost`: the terminal's cursor is hidden but stands where the words end), where the row of figures stands under it (`foot`, `%/`), and where no row of it begins with a space or with a rule
/// glyph (a title, a spinner such as `── ⠹ Working ──`, or a list is pi's own). A selector drawn between the same rules, with the same rows under it and the cursor in it, whose rows begin at the
/// first column, was never captured and would be read as words. The words that stand for a long paste are the ones that omp's card names from pi's own editor; no paste was captured.
pub const DRAFT_FRAME: DraftFrame = DraftFrame {
    edge: Edge::Rules,
    marks: &[],
    indent: 0,
    foot: &["%/"],
    status_row: false,
    foot_rows: 3,
    ghost: true,
    placeholders: &[],
    stands_for: &["[paste #", "[Image #"],
    elsewhere: &["to navigate", "enter to select", "enter to confirm", "esc to cancel", "(esc)"],
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Pi,
    key: "pi",
    display_name: "pi",
    chip_label: "pi",
    tui_binary: "pi",
    binaries: &["pi", "pi-acp"],
    aliases: &[],
    // Pinned to the adapter whose frame was read from the real pi on 2026-12-08 (`fixtures/pi.json`); a version moves by a commit that brings its frame (`docs/RELEASE.md`).
    default_acp_command: Some("npx -y pi-acp@0.0.35"),
    starts_as_thread: false,
    requires_base_binary_on_path: true,
    initial_prompt_flag: Some(""),
    // The variable that names the folder of an account (`accounts::env_var`, which the Accounts page asks before it offers `Sign out` or `Sign in again`): the one pi's own docs name for its folder
    // (`docs/environment-variables.md` line 81 and `docs/configuration.md` line 9 of pi 1.5.2), the same that omp, its fork, has, and the one the list below holds for the fence. Giving it moves
    // what `src/vendors/pi_account_tests.rs` pins: pi is one of the agents the store lists (`accounts::PRODUCTS`), so its accounts have `Sign in again` and `Sign out` on the Accounts page.
    config_env_var: Some("PI_CODING_AGENT_DIR"),
    config_env_vars: &["PI_CODING_AGENT_DIR"],
    default_home_rel: ".pi/agent",
    keeps_local_session_files: true,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-pi.svg",
    mcp_config_rel: Some("mcp.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    mcp_cli_setup: Some(McpCliSetup {
        add_prefix: &["mcp", "add", "cursio", "--exposure", "deferred", "--description"],
        remove_args: &["mcp", "remove", "cursio"],
        deferred_description: true,
    }),
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[".pi/agent/mcp.json", ".pi/mcp.json"],
    mcp_has_embedded_projects_table: false,
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: true,
    can_take_session_start_hint: false,
    prompt_folders: &[("prompts", false)],
    hooks: Some(&HOOKS),
    sessions: Some(&SESSIONS),
    acp_quirks: &QUIRKS,
    asked_sessions: None,
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "no icon of pi's is on this Mac; its press-kit badge is black and white (assets/logos/NOTICE)",
    },
    settings_sheet: Some(&SHEET),
    // pi: rose, a choice of this table (its mark is black and white, see `mark`); strokes with a pi among them, as the name says.
    effort_look: EffortLook {
        word: None,
        show: Show::Glyphs,
        handle: Handle::Square,
    },
    power: POWER,
    // The package that replaced `@mariozechner/pi-coding-agent` (the same one that `install_line` names).
    update_feed: super::update_feed::Feed::Npm("@earendil-works/pi-coding-agent"),
    // Named by pi's own `--help` for pi itself (the task build34_update_notices_agents, looked at on 2026-10-25: help text only).
    update_line: Some("pi update --self"),
    update_major: None,
    // Its `modes` repeat the thinking levels and it has no approval step at all (`power`: its floor is `Full`), so no mode of its own reads only. What does is the start of its own protocol with
    // the allowlist of the tools that only look (`--tools read,grep,find,ls`, the read-only start of its own help), which the bridge tells the engine as the one mode there is (`pi_rpc.rs`,
    // `reads_only`); a side whose start is any other is refused by the engine, in words (`hold_for_side`).
    side: Some(
        super::side::plan(
            "Read-only: pi has only the tools that read (read, grep, find, ls), so it answers and changes nothing",
            "chat_options.rs, fixtures::pi_reading (the bridge's own answer to a start with the tools that read: pi's own start lists no mode)",
            Some("It is held by the tools it is started with, which only a real pi shows are all it has: a tool that an extension of the person's adds is one that this start has not been seen to leave out."),
        )
        .with_flags(&["--tools", "read,grep,find,ls"]),
    ),
    // Not with certainty: its `initialize` says `loadSession: true` (pi-acp 0.0.34 in the trace `pi/pi_first`, and 0.0.35 in the free probe of 2026-12-08; the older trace `pi/pi_todo` says `false`), and its source reads a session back
    // (`loadSession` and `restoreSession`), but no Thread of pi was seen to come back with what was said in it, and `pi --resume` was never tried on a real pi.
    wake: super::wake::Wake::Never("pi-acp says `loadSession: true` (traces/pi, 0.0.35), but no Thread of pi was seen to come back with what was said in it, and `pi --resume` was never tried on a real pi"),
    // This card is the adapter's, which takes no tool server at all. The road that Cursio drives itself (`pi --mode rpc`) takes the address of the Thread instead and has its own card for that (`pi_rpc::SPEC`).
    tools_door: super::ToolsDoor::Stdio,
    lacks_question_tool: false,
    install: &[super::first_hour::InstallWay { label: "npm", line: "npm install -g @earendil-works/pi-coding-agent", note: tr_const!("pi needs Node.js 22.19 or newer.") }],
    // The bare program and not `pi auth login`. Since pi 1.5.1 `pi auth login <provider> [--api-key] [--no-browser]` signs in from the shell and ends, but the
    // provider is not optional (read in the source of pi 1.5.2 on 2026-11-14, never run: `dist/cli/auth-login.js` prints `Usage: pi auth login <provider>
    // [--api-key] [--no-browser]` and ends with 1 when none is given, and an unknown one prints the providers it knows; the help of `pi auth` in
    // `dist/cli/auth-command.js` says the same), and a card cannot name the provider of a person. The first screen runs this line in a tab and comes back
    // when its program ends, so a line that needs a word that the card has not would end at once with its usage and leave the person as signed out as
    // before. `pi` asks on its own screen (`/login` lists every provider), and both write the one file that `first_screen` reads below (`auth.json` in
    // its agent folder, `dist/config.js`).
    sign_in: "pi",
    // Found with a real pi on 2026-10-22: pi 0.73.1 under pi-acp 0.0.34 never answers `initialize` and says nothing at all, while pi 1.3.0 under the
    // same adapter starts at once. The adapter expects the newer pi. The old pi is the npm package `@mariozechner/pi-coding-agent` (npm calls it
    // deprecated) and the new one is `@earendil-works/pi-coding-agent`; both own the one `pi` command, so npm refuses the second with EEXIST (tried
    // 2026-10-22 in a scratch prefix): the old one goes first. The window ends at the major version between the two that were seen, which is a guess
    // that a pi of 0.9x or 1.0.x would check (a real check of it is owed). These words were `silent_start_note` of this card and were said for
    // EVERY pi that stayed silent; now they are said only for a pi whose own `--version` is in the window.
    known_bad: &[super::first_hour::KnownBad {
        from: "0.0.0",
        before: "1.0.0",
        words: "This pi may be too old to start. Replace it: npm uninstall -g @mariozechner/pi-coding-agent, then npm install -g @earendil-works/pi-coding-agent.",
        // The two steps of the words on one line, for the Update of the Agents page to type: the person presses Return, and `&&` keeps the new pi from
        // being put on when the old one could not be taken off.
        fix_line: "npm uninstall -g @mariozechner/pi-coding-agent && npm install -g @earendil-works/pi-coding-agent",
    }],
    first_screen: super::first_hour::FirstScreen {
        signed_in: super::first_hour::SignedIn { files: &[".pi/agent/auth.json"], ..super::first_hour::SignedIn::NOTHING },
        takes_provider_keys: true,
        ..super::first_hour::FirstScreen::STANDARD
    },
    terminal_model_flag: Some("--model"),
    session: super::session_facts::SessionFacts {
        // pi's `--session <id>` accepts a partial or full session UUID or file path (verified in Pi 0.73.1). It writes the lines that omp writes
        // (pi is where omp comes from).
        resume_words: &["pi", "--session"],
        format: Some(crate::sessions::SessionFormat::Omp),
        // `pi --fork <path|id>` makes a session of the one that is named and goes on in it (`pi --help`), and a Thread of it forks over its own protocol: the bridge answers `session/fork` with
        // pi's `clone` (`acp::pi_rpc`), or with its `fork` where the request names the answer to fork at, so the row of a session that is over has a Fork on its screen and a Thread has one where
        // it says it can.
        fork: super::session_facts::ForkOnScreen::ResumeFlag(&["--fork", "{id}"]),
        native_source: Some(crate::library::NativeSource::Pi),
        wire: "pi",
        in_a_thread: super::session_facts::InAThread::Never,
        // Its sessions are files under `sessions/--<the folder>--/` (`sessions::pi_sessions`).
        in_another_folder: super::session_facts::InAnotherFolder::FiledByFolder,
        // Seen on a real pi (2026-12-12): its RPC `get_fork_messages` lists the messages of the PERSON on the branch, each with an 8-digit `entryId` and its exact words, and `fork` at one of them
        // makes a NEW session (a new id and file; the one it left is kept as it was) of what was said BEFORE that message: a turn in it does not know a word of what came after. So the bridge finds
        // the answer that the Thread names in what was said and forks before the message of the person that follows it (`acp::pi_rpc`, `place`), and where none follows it keeps the whole branch.
        fork_at_a_message: true,
    },
    mcp_install: true,
    extension: Some(super::extension::Extension {
        source: include_str!("../../../extensions/pi.ts"),
        folder_var: Some("PI_CODING_AGENT_DIR"),
        xdg_subdir: None,
        home_rel: &[".pi", "agent"],
        file_rel: &["extensions", "cursio.ts"],
        noun: "extensions",
        when_read: "a pi that is running reads its extensions when it starts, or at /reload",
        folder_form: None,
    }),
    hook_words: super::hook_words::HookWords::NONE,
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: Some(&DRAFT_FRAME),
    // Named by pi's own `--help` (`--version, -v`).
    version_args: Some(&["--version"]),
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    // Its own `--help`: `--model <pattern>` (line 17) and `--thinking <level>`, "off, minimal, low, medium, high, xhigh" (line 35).
    // `typed`: the restriction and resource flags that a person types by hand, each as its help words it (`--provider`, line 16; `--session-dir`, 27; `--no-tools` and `--no-builtin-tools`, 31-32;
    // `--tools`, 33; `--extension`, 36; `--no-extensions`, 37; `--skill`, 38; `--no-skills`, 39; `--prompt-template`, 40; `--no-prompt-templates`, 41; `--theme`, 42; `--no-themes`, 43;
    // `--no-context-files`, 44; `--offline`, 48) and `--agent-dir <dir>`, which its changelog of 1.7.0 adds as the line form of `PI_CODING_AGENT_DIR`. Its own resume line repeats the same
    // flags "as typed", for the reason this list is here: a screen that comes back without them has other tools, other extensions or another home than it had. NOT listed: `--api-key`, the
    // prompts (`--system-prompt`, `--append-system-prompt`: free text that may hold anything), the session's own flags and what ends a screen (`--print`, `--mode`, `--export`).
    terminal_picks: super::terminal_picks::TerminalPicks {
        model: true,
        effort: Some(super::terminal_picks::EffortFlag { flag: "--thinking", key: None, levels: &["off", "minimal", "low", "medium", "high", "xhigh"] }),
        typed: &[
            super::terminal_picks::valued("--provider"),
            super::terminal_picks::valued("--session-dir"),
            super::terminal_picks::valued("--agent-dir"),
            super::terminal_picks::switch("--no-tools"),
            super::terminal_picks::switch("-nt"),
            super::terminal_picks::switch("--no-builtin-tools"),
            super::terminal_picks::switch("-nbt"),
            super::terminal_picks::valued("--tools"),
            super::terminal_picks::valued("-t"),
            super::terminal_picks::valued("--extension"),
            super::terminal_picks::valued("-e"),
            super::terminal_picks::switch("--no-extensions"),
            super::terminal_picks::switch("-ne"),
            super::terminal_picks::valued("--skill"),
            super::terminal_picks::switch("--no-skills"),
            super::terminal_picks::switch("-ns"),
            super::terminal_picks::valued("--prompt-template"),
            super::terminal_picks::switch("--no-prompt-templates"),
            super::terminal_picks::switch("-np"),
            super::terminal_picks::valued("--theme"),
            super::terminal_picks::switch("--no-themes"),
            super::terminal_picks::switch("--no-context-files"),
            super::terminal_picks::switch("-nc"),
            super::terminal_picks::switch("--offline"),
        ],
    },
    forced_effort: None,
    // The plan's table (section 4): native on Windows, with Node 22.19. No page that was kept names its folders, so none is written.
    windows: super::windows::OnWindows { needs: Some("Node.js 22.19 or newer"), ..super::windows::OnWindows::NATIVE },
    // `model_change` (`provider`, `modelId`) and `thinking_level_change` lines of its session file say the model and the level in force.
    session_picks: super::session_picks::SessionPicks { record: Some(super::session_picks::Record::PiLines), mode: None },
    // Its session file is written as the session goes, as omp's is (and in the same folder when both are told to keep their sessions in one: then they are omp's).
    running: Some(crate::sessions::Reader { way: crate::sessions::Way::Files, read: pi_running }),
    // pi has no mode row: the `modes` of its ACP repeat its thinking levels (see `POWER` below), so there is no mode to draw.
    mode_look: super::mode_look::NO_MODE_LOOK,
    // The same kind of agent as omp: a session file that is written as it goes, and no command that opens a second screen onto it.
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another pi on it" },
    air: &[],
    // `pi --list-models` prints a table of provider, model and four more columns, and starts no session (its own `--help`). The one recorded wire is the signed-out refusal, so
    // what a signed-in `session/new` leaves behind is not known and no one-shot is made.
    model_list: super::model_list::ModelList::Command { argv: &["--list-models"], parse: super::model_list::Parse::PiTable },
    // The commands of pi's own screen (its `slash-commands.js`) that pi-acp does not answer and that are not on the common list; `debug` and `llama` are two more of its screen's that no Thread answers.
    screen_only: &["scoped-models", "import", "share", "bug", "copy", "clone", "trust", "quit", "debug", "llama"],
    // Its way to sign in is a terminal way that a Thread already runs at the pane's terminal; no page of it is known to end in a code that a Thread has no place for.
    sign_in_route: super::SignInRoute::InThread,
    initialize_within_secs: None,
    // The start line that Cursio makes takes the briefing as a file on the flag that `pi --help` lists as adding "text or file contents to the system prompt". The extension of Cursio adds the
    // same words from `before_agent_start` (the page of pi's extensions: a returned `systemPrompt` is the prompt of the run), so a start typed by hand in a pane of Cursio is told as well, and
    // it leaves a prompt that the flag already filled as it is.
    own_screen: OWN_SCREEN,
    // None: the one word that pi's screen lists for leaving is `/quit` (`screen_only` above), and a real pi 1.7.0 that was sent `/quit` at its prompt did not end, so no line is known to end it, and a pi in a
    // terminal is never let go of.
    exit_line: None,
    delivery: super::delivery::Delivery::FIRST_TURN_AND_SKILL.with_extension().with_flag(
        "--append-system-prompt",
        "A start typed by hand has no flag, so pi has the skill that Set up links into its folder of skills and the extension that Cursio puts in its folder",
    ),
    // Real screens of pi 1.7.0 (2026-12-04) and real runs of the Thread's cells on its RPC road with 1.8.0 (2026-12-07 and 2026-12-09).
    tested_versions: Some(super::tested_versions::TestedVersions::between("1.7.0", "1.8.0")),
    profile_forms: None,
    restart_words: super::restart_words::PI,
};

/// pi's reader of what runs now: the clock of its session files (`sessions::write_clock`).
fn pi_running(look: &crate::sessions::Look) -> crate::sessions::Reading {
    crate::sessions::write_clock(crate::sessions::Product::Pi, look)
}

/// pi "has no approval step: it runs a tool call without asking" (the note of the card's own sheet below), so it is `Full` whatever it is
/// given and whatever mode the person picks; there is no word to turn off. A helper that is a pi asks for nothing in its start line, so the
/// cap never refuses it; a pi as a Manager can start anything. It has no mode row (build76): the `modes` of its ACP repeat its thinking levels
/// (`chat_options.rs` fixture `pi`; a Thread drops them, `modes_repeat_thinking`), so there is no mode of power to read. Read again on 2026-10-28
/// (fix120, d2): its help names no flag that raises; `--tools`, `--no-tools` and `--no-builtin-tools` only take
/// tools away, and a word never lowers.
const POWER: super::power::PowerTable = super::power::PowerTable { floor: super::power::Level::Full, words: &[], mode_power: &[], bare: None, terminal_only: &[] };

/// What the settings sheet says of pi (`agent_sheet`). NOT SEEN on a real file (pi is not on the Mac this was built on): `defaultThinkingLevel`
/// is also a key of omp, its fork, and `defaultModel` is from pi's documentation, from memory; that pi
/// reads `AGENTS.md` or else `CLAUDE.md` in one folder, and `.pi/SYSTEM.md`, is from memory too. `theme` (`system`, `dark`, `light`, or a name of a person's own, default `system`) and
/// `hideThinkingBlock` (a boolean, default off) were read in pi 1.5.2's own `docs/settings.md` and `docs/themes.md`, and the page changes the two by a press (the file is `FileFormat::Json`: the
/// writer takes strict JSON only and leaves a file with a comment or a trailing comma in it as it is); `defaultThinkingLevel` is not written from here, for the Effort row gives the level with
/// a start. pi has no approval step (it runs a tool call without asking), so the sheet has no key for one.
const SHEET: SettingsSheet = SettingsSheet {
    door: tr_const!("pi settings"),
    file: Some(SettingsFile { names: &["settings.json"], format: FileFormat::Json }),
    keys: &[
        SettingKey {
            id: "level",
            label: "Thinking",
            about: "How much a new Thread reasons",
            paths: &[&["defaultThinkingLevel"]],
            kind: KeyKind::Choice(&[
                word("off", "Off"),
                word("minimal", "Minimal"),
                word("low", "Low"),
                word("medium", "Medium"),
                word("high", "High"),
                word("xhigh", "Extra high"),
            ]),
        },
        SettingKey {
            id: "theme",
            label: "Theme",
            about: "The colors of pi's own screen",
            paths: &[&["theme"]],
            kind: KeyKind::Pick(&Pick { words: &[word("system", "System"), word("dark", "Dark"), word("light", "Light")], named: &[], thread: None }),
        },
        SettingKey { id: "hide_thinking", label: "Hide thinking", about: "Whether pi's own screen leaves out what the model thinks", paths: &[&["hideThinkingBlock"]], kind: KeyKind::Toggle },
        SettingKey { id: "model", label: "Model", about: "What a new Thread starts with", paths: &[&["defaultModel"]], kind: KeyKind::Text },
    ],
    counted: &[],
    rules: &[
        project_file("AGENTS.md"),
        Rule::File {
            base: RuleBase::Project,
            name: "CLAUDE.md",
            skip: Some(Skip { unless: &["AGENTS.md"], why: "Not read: AGENTS.md comes first", above: None }),
        },
        project_file(".pi/SYSTEM.md"),
        folder_file("AGENTS.md"),
    ],
    project_servers: &[],
};

impl VendorSessionStore for PiSessions {
    fn home_in<'a>(&self, homes: &'a Homes) -> &'a Path {
        &homes.pi
    }

    fn profile_sessions_dir(&self, dir: &Path) -> PathBuf {
        dir.join("sessions")
    }

    fn session_exists(&self, home: &Path, session_id: &str) -> bool {
        super::omp::omp_session_exists(home, session_id)
    }

    fn sessions(&self, roots: &[PathBuf], home: &Path, now: SystemTime, going: bool, reach: Reach<'_>) -> Vec<Past> {
        super::omp::omp_sessions(Product::Pi, roots, home, now, going, reach)
    }

    fn new_fold(&self) -> Box<dyn SessionFold> {
        Box::new(super::omp::OmpFold::default())
    }

    fn handoff_line(&self, line: &Value, into: &mut crate::handoff::Builder) {
        super::omp::omp_handoff_line(line, into);
    }
}

impl VendorHooks for PiHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        warp(report)
    }

    fn folder(&self) -> PathBuf {
        Which::Pi.folder()
    }

    fn is_installed(&self) -> (Hooked, String) {
        plugins::hooked(Which::Pi)
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        plugins::hooked_in(Which::Pi, folder)
    }

    fn install_or_remove(&self, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        plugins::command(verb, Which::Pi, dry)
    }

    /// The same as in the agent's own folder: a file there that is not Cursio's own is somebody's, and is neither written over nor taken away.
    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        plugins::command_in(verb, Which::Pi, folder, dry)
    }
}

/// What pi-acp 0.0.34 says in the agent's own voice when the model fails and pi tries again (`auto_retry_start` and `auto_retry_end` in its
/// `dist/index.js`): the first with the count and the wait, or bare where pi gave neither, and the last always, whether the tries won or not.
const RETRY_BEGINS_BARE: &str = "Retrying...";
const RETRY_ENDS: &str = "Retry finished, resuming.";

/// Whether a line is `Retrying (attempt N/M, waiting Ss)...` with a number in each of the three places, as pi-acp words it and as nothing the
/// model says does by chance.
fn retry_begins(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("Retrying (attempt ").and_then(|rest| rest.strip_suffix("s)...")) else {
        return false;
    };
    let Some((tries, wait)) = rest.split_once(", waiting ") else {
        return false;
    };
    let Some((attempt, of)) = tries.split_once('/') else {
        return false;
    };
    [attempt, of, wait].iter().all(|number| !number.is_empty() && number.chars().all(|ch| ch.is_ascii_digit()))
}

impl VendorAcpQuirks for PiQuirks {
    fn permission_ask_shape(
        &self,
        call: &str,
        offer_names: &[String],
        allow_once_count: usize,
    ) -> Option<(Vec<String>, crate::chat::Shape)> {
        if call.starts_with("pi-ui-") && allow_once_count > 1 {
            let shape = crate::chat::Shape { head: Some("Extension UI".to_string()), ..crate::chat::Shape::default() };
            Some((offer_names.to_vec(), shape))
        } else {
            None
        }
    }

    fn pre_turn_notify(&self, update: &Value) -> Option<Option<(String, bool)>> {
        let notify = update.pointer("/_meta/piAcp/notify")?;
        // The level is a word in the notice of an older adapter and `{level}` in pi-acp 0.0.34 (`_meta.piAcp.notify` is an object there, and
        // `level` is the type that the extension gave, `info` where it gave none): a notice with no level is a notice all the same.
        let level = notify.as_str().or_else(|| notify.get("level").and_then(Value::as_str));
        let note_text = update
            .get("content")
            .and_then(|c| c.get("text"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let Some(note_text) = note_text else {
            return Some(None);
        };
        // Red is for what failed: a warning is a note like the others.
        let bad = matches!(level, Some("error" | "fatal"));
        Some(Some((note_text.to_string(), bad)))
    }

    fn should_retry_without_mcp_servers(&self, err_message: &str, err_data: Option<&Value>) -> bool {
        let data = err_data.map(Value::to_string).unwrap_or_default();
        let said = format!("{err_message} {data}").to_lowercase();
        ["mcpservers", "mcp_servers", "mcp servers"].iter().any(|words| said.contains(words))
    }

    fn modes_repeat_thinking(&self, modes: &[crate::chat::Choose], thinking: Option<&crate::chat::Setting>) -> bool {
        let Some(thinking) = thinking else {
            return false;
        };
        !modes.is_empty()
            && !thinking.choices.is_empty()
            && modes.iter().all(|mode| {
                thinking
                    .choices
                    .iter()
                    .any(|choice| choice.value.eq_ignore_ascii_case(&mode.value))
            })
    }

    fn adapter_line(&self, chunk: &str) -> Option<AdapterLine> {
        let line = chunk.trim();
        if line == RETRY_ENDS {
            return Some(AdapterLine::TriesOver(line.to_string()));
        }
        (line == RETRY_BEGINS_BARE || retry_begins(line)).then(|| AdapterLine::Note(line.to_string()))
    }

    /// pi-acp 0.0.34 puts what it loaded at the start in `_meta.piAcp.startupInfo` of its answer to `session/new` (a `null` where there is none,
    /// as in its answer to a load), and says the same text again as one plain chunk of the answer on the next turn of its event loop.
    fn startup_info(&self, session: &Value) -> Option<String> {
        let lines = session.pointer("/_meta/piAcp/startupInfo")?.as_str()?.trim();
        (!lines.is_empty()).then(|| lines.to_string())
    }
}

/// How a Thread of pi reaches it. `Rpc` is `pi --mode rpc`, which Cursio drives itself (`acp::pi_rpc`): it is the road of a person who says nothing (`DEFAULT_ROUTE`). `Acp` is the adapter
/// `pi-acp`: the person's `route = "acp"` in `[agent_start.pi]` or the word `acp` of `ROUTE_ENV` picks it, once, when the Thread starts, and `cursio doctor --agents` says which is on and where
/// the word that picked it was said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Acp,
    Rpc,
}

/// The road a Thread of pi takes when nothing says another: pi's own protocol, driven by Cursio itself. It was the adapter until a real pi had been driven through the bridge for a turn,
/// `/compact`, Send now, a Stop and a Thread opened again; the adapter stays a word away.
pub const DEFAULT_ROUTE: Route = Route::Rpc;

/// The environment word that picks the road, for a test and for a person who tries it for one start: it wins over the config.
pub const ROUTE_ENV: &str = "CURSIO_PI_ROUTE";

/// The line that starts pi's own protocol.
pub const RPC_COMMAND: [&str; 3] = ["pi", "--mode", "rpc"];

/// What a road does with the three things that a person presses while pi works, in the words that the doctor says them with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteWords {
    /// What Send now does with a message that waits (`SendNow`).
    pub send_now: super::SendNow,
    /// What Stop does.
    pub stop: &'static str,
    /// What becomes of a line that is said while pi works.
    pub queued: &'static str,
}

impl Route {
    pub const ALL: [Route; 2] = [Route::Acp, Route::Rpc];

    /// The word that names it in the config, in the environment and in the doctor's document.
    pub const fn key(self) -> &'static str {
        match self {
            Route::Acp => "acp",
            Route::Rpc => "rpc",
        }
    }

    /// The road that a word names (case and the spaces around it do not matter), none for any other word.
    pub fn of_word(word: &str) -> Option<Route> {
        Route::ALL.into_iter().find(|route| route.key().eq_ignore_ascii_case(word.trim()))
    }

    /// The card that a Thread on this road is given: pi's own, or the same with the words of the road (`pi_rpc`).
    pub fn spec(self) -> &'static VendorSpec {
        match self {
            Route::Acp => &SPEC,
            Route::Rpc => &super::pi_rpc::SPEC,
        }
    }

    /// What Send now, Stop and a queued line do on this road. `send_now` is read from the card's own methods, as for every agent.
    pub fn words(self) -> RouteWords {
        match self {
            Route::Acp => RouteWords {
                send_now: self.spec().send_now(),
                stop: "cancels the turn (session/cancel); the adapter ends it",
                queued: "waits in the Thread and goes as the next prompt",
            },
            Route::Rpc => RouteWords {
                send_now: self.spec().send_now(),
                stop: "empties pi's own queue (clear_queue) and aborts the run (abort); a retry wait and a compaction are stopped too",
                queued: "waits in the Thread and goes as the next prompt; Send now steers it into the run (steer)",
            },
        }
    }
}

/// The road that is on: the word of the environment wins over the config's, a word that names neither road is not heard, and no word at all is `DEFAULT_ROUTE`.
pub fn route_chosen(env: Option<&str>, setting: Option<&str>) -> Route {
    [env, setting].into_iter().flatten().find_map(Route::of_word).unwrap_or(DEFAULT_ROUTE)
}

/// Where the word that picked the road was said, as the doctor names it: the environment, the config, or `default` where nothing was said (or what was said is no road's name).
pub fn route_source(env: Option<&str>, setting: Option<&str>) -> &'static str {
    if env.and_then(Route::of_word).is_some() {
        "environment"
    } else if setting.and_then(Route::of_word).is_some() {
        "config"
    } else {
        "default"
    }
}

/// The road of this process: `ROUTE_ENV`, else `route` of `[agent_start.pi]`. The config is read only where a start asks, which is the one start of the card's own adapter line.
pub fn route_here() -> Route {
    let env = std::env::var(ROUTE_ENV).ok();
    route_chosen(env.as_deref(), crate::config::Config::load().0.pi_route_setting())
}

/// Whether a command is pi's own protocol: `pi --mode rpc`, by the program's name (a path to it, `pi.exe` too) and the mode's word, in either of its two spellings.
pub fn is_rpc_line(command: &[String]) -> bool {
    let Some(first) = command.first() else { return false };
    if super::without_program_extension(crate::os_paths::last_part(first.trim_matches(['"', '\'']))) != "pi" {
        return false;
    }
    command.iter().any(|word| word == "--mode=rpc") || command.windows(2).any(|pair| pair[0] == "--mode" && pair[1] == "rpc")
}

/// Whether a command is the card's own adapter line and nothing the person added to it: `npx -y pi-acp@0.0.35`, or `pi-acp` alone. A line with words after the adapter is the
/// person's own and is never rewritten.
pub fn is_adapter_line(command: &[String]) -> bool {
    let is_adapter = |word: &String| crate::os_paths::last_part(word.trim_matches(['"', '\''])).starts_with("pi-acp");
    let Some(at) = command.iter().position(is_adapter) else { return false };
    at + 1 == command.len() && command[..at].iter().all(|word| matches!(word.as_str(), "npx" | "-y" | "--yes" | "bunx" | "pnpx"))
}

/// The line that starts a Thread of pi on the road `rpc`, in place of the card's own adapter line; none where the line is not that adapter line, or this is not the road that is on.
pub fn rpc_start(command: &[String], route: Route) -> Option<Vec<String>> {
    (route == Route::Rpc && is_adapter_line(command)).then(|| RPC_COMMAND.iter().map(|word| word.to_string()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Choose, Setting};
    use serde_json::json;

    #[test]
    fn pi_ui_permission_asks_and_pre_turn_notify_and_modes_repeat_thinking() {
        let offer_names = vec!["Alpha".to_string(), "Beta".to_string(), "Cancel".to_string()];
        let (labels, shape) = QUIRKS.permission_ask_shape("pi-ui-select-1", &offer_names, 2).unwrap();
        assert_eq!(labels, vec!["Alpha".to_string(), "Beta".to_string(), "Cancel".to_string()]);
        assert_eq!(shape.head.as_deref(), Some("Extension UI"));
        assert!(QUIRKS.permission_ask_shape("tool-1", &offer_names, 2).is_none());

        let warn_chunk = json!({
            "sessionUpdate": "agent_message_chunk",
            "content": {"type": "text", "text": "Extension warning"},
            "_meta": {"piAcp": {"notify": "warn"}}
        });
        // A warning is a note like the others (red is for what failed), and an error is red.
        assert_eq!(QUIRKS.pre_turn_notify(&warn_chunk), Some(Some(("Extension warning".into(), false))));
        let error_chunk = json!({
            "sessionUpdate": "agent_message_chunk",
            "content": {"type": "text", "text": "Extension failed"},
            "_meta": {"piAcp": {"notify": "error"}}
        });
        assert_eq!(QUIRKS.pre_turn_notify(&error_chunk), Some(Some(("Extension failed".into(), true))));
        // pi-acp 0.0.34 says the level as `{level}` (an object), with `info` where the extension gave none.
        for (level, bad) in [("error", true), ("fatal", true), ("warning", false), ("info", false)] {
            let chunk = json!({
                "sessionUpdate": "agent_message_chunk",
                "content": {"type": "text", "text": "Extension said"},
                "_meta": {"piAcp": {"notify": {"level": level}}}
            });
            assert_eq!(QUIRKS.pre_turn_notify(&chunk), Some(Some(("Extension said".into(), bad))), "{level}");
        }
        let no_level = json!({"content": {"type": "text", "text": "Extension said"}, "_meta": {"piAcp": {"notify": {}}}});
        assert_eq!(QUIRKS.pre_turn_notify(&no_level), Some(Some(("Extension said".into(), false))));
        let plain = json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "An answer"}});
        assert_eq!(QUIRKS.pre_turn_notify(&plain), None, "a chunk that is no notice is what pi said");

        assert!(QUIRKS.should_retry_without_mcp_servers("Invalid params: mcpServers is not supported", None));

        let modes = vec![Choose { value: "high".into(), name: "High".into(), note: String::new(), group: String::new() }];
        let thinking = Setting {
            id: "thought_level".into(),
            name: "Thinking".into(),
            category: "thought_level".into(),
            current: "high".into(),
            choices: modes.clone(),
            note: String::new(),
        };
        assert!(QUIRKS.modes_repeat_thinking(&modes, Some(&thinking)));
    }

    #[test]
    fn the_lines_pi_acp_says_about_its_retries_are_the_adapters_and_a_chunk_that_only_begins_like_one_is_not() {
        let note = |line: &str| Some(AdapterLine::Note(line.to_string()));
        assert_eq!(QUIRKS.adapter_line("Retrying (attempt 2/3, waiting 4s)..."), note("Retrying (attempt 2/3, waiting 4s)..."));
        assert_eq!(QUIRKS.adapter_line("Retrying (attempt 10/10, waiting 120s)...\n"), note("Retrying (attempt 10/10, waiting 120s)..."));
        assert_eq!(QUIRKS.adapter_line("Retrying..."), note("Retrying..."));
        assert_eq!(QUIRKS.adapter_line("Retry finished, resuming."), Some(AdapterLine::TriesOver("Retry finished, resuming.".to_string())));
        for words in [
            "",
            "Retrying",
            "Retrying the build...",
            "Retrying (attempt /3, waiting 2s)...",
            "Retrying (attempt 1/, waiting 2s)...",
            "Retrying (attempt 1/3, waiting s)...",
            "Retrying (attempt 1/3, waiting 2s)... done",
            "Retrying (attempt 1-3, waiting 2s)...",
            "retrying...",
            "Retry finished, resuming.. ",
            "Retry finished, resuming. The build passes.",
        ] {
            assert_eq!(QUIRKS.adapter_line(words), None, "{words:?}");
        }
    }

    #[test]
    fn the_start_that_pi_acp_tells_in_its_answer_to_a_new_session_is_what_it_loaded_and_nothing_where_there_is_none() {
        let told = |info: Value| QUIRKS.startup_info(&json!({"sessionId": "s1", "_meta": {"piAcp": {"startupInfo": info}}}));
        assert_eq!(told(json!("pi v0.0.34\n\n## Context\n- /work/AGENTS.md\n")), Some("pi v0.0.34\n\n## Context\n- /work/AGENTS.md".to_string()));
        for nothing in [json!(null), json!(""), json!("  \n"), json!(7), json!({"text": "x"})] {
            assert_eq!(told(nothing.clone()), None, "{nothing}");
        }
        assert_eq!(QUIRKS.startup_info(&json!({"sessionId": "s1"})), None);
    }

    fn line(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    // Mended to the new fact: the default road is pi's own protocol now (it was the adapter), so a word that says nothing, or says what no road is called, is the bridge, and the adapter is picked by the word `acp`.
    #[test]
    fn the_default_road_is_pis_own_protocol_and_a_word_picks_the_adapter_only_when_it_names_it() {
        assert_eq!(DEFAULT_ROUTE, Route::Rpc, "pi begins on the protocol that Cursio drives itself, and the adapter is a word away");
        assert_eq!(route_chosen(None, None), Route::Rpc);
        assert_eq!(route_chosen(Some("acp"), None), Route::Acp, "the environment word picks the adapter");
        assert_eq!(route_chosen(None, Some("acp")), Route::Acp, "the config's word picks the adapter");
        assert_eq!(route_chosen(Some("rpc"), None), Route::Rpc);
        assert_eq!(route_chosen(None, Some("rpc")), Route::Rpc);
        assert_eq!(route_chosen(Some("acp"), Some("rpc")), Route::Acp, "the environment wins over the config");
        assert_eq!(route_chosen(Some("rpc"), Some("acp")), Route::Rpc);
        assert_eq!(route_chosen(Some("nonsense"), Some("rpc")), Route::Rpc, "a word that names no road is not heard, and the next one is");
        assert_eq!(route_chosen(Some("nonsense"), Some("acp")), Route::Acp);
        assert_eq!(route_chosen(Some("nonsense"), Some("other")), Route::Rpc, "no word that names a road: the card's own road");
        assert_eq!(route_chosen(Some(""), Some("")), Route::Rpc);
        for (word, route) in [("rpc", Some(Route::Rpc)), (" RPC\n", Some(Route::Rpc)), ("Acp", Some(Route::Acp)), ("pi-acp", None), ("rpc2", None), ("", None)] {
            assert_eq!(Route::of_word(word), route, "{word:?}");
        }
        assert_eq!(
            [route_source(None, None), route_source(None, Some("rpc")), route_source(Some("rpc"), Some("acp")), route_source(Some("x"), Some("acp")), route_source(Some("x"), Some("y"))],
            ["default", "config", "environment", "config", "default"]
        );
        assert_eq!([Route::Acp.key(), Route::Rpc.key()], ["acp", "rpc"]);
        assert_ne!(Route::Acp.words(), Route::Rpc.words(), "each road says what Send now, Stop and a queued line do on it");
    }

    #[test]
    fn the_adapters_line_becomes_the_bridges_where_nothing_is_said_and_stays_the_adapters_where_a_word_asks_for_the_adapter() {
        let adapter = line(&["npx", "-y", "pi-acp@0.0.35"]);
        let started = |env: Option<&str>, setting: Option<&str>| rpc_start(&adapter, route_chosen(env, setting));
        assert_eq!(started(None, None), Some(line(&RPC_COMMAND)), "no word: the Thread starts pi's own protocol");
        assert_eq!(started(Some("acp"), None), None, "CURSIO_PI_ROUTE=acp: the adapter's line is left as it is");
        assert_eq!(started(None, Some("acp")), None, "route = \"acp\" in [agent_start.pi]: the adapter's line is left as it is");
        assert_eq!(started(Some("rpc"), Some("acp")), Some(line(&RPC_COMMAND)), "the environment's word is the one that is heard");
        assert_eq!(started(Some("acp"), Some("rpc")), None);
        assert_eq!(started(Some(" ACP\n"), None), None, "case and the spaces round the word do not matter");
        // A line that the person wrote is theirs on every road, the default included.
        for own in [&["pi"][..], &["npx", "-y", "pi-acp@0.0.35", "--verbose"], &["node", "pi-acp"], &["sh", "-c", "pi-acp"]] {
            assert_eq!(rpc_start(&line(own), route_chosen(None, None)), None, "{own:?}");
        }
    }

    #[test]
    fn a_line_is_pis_own_protocol_by_the_program_and_the_mode() {
        for yes in [
            &["pi", "--mode", "rpc"][..],
            &["pi", "--mode=rpc"],
            &["/usr/local/bin/pi", "--mode", "rpc", "--no-themes"],
            &["pi.exe", "--mode", "rpc"],
            &["\"pi\"", "--mode", "rpc"],
            &["pi", "--no-themes", "--mode", "rpc"],
        ] {
            assert!(is_rpc_line(&line(yes)), "{yes:?}");
        }
        for no in [
            &[][..],
            &["pi"],
            &["pi", "--mode", "json"],
            &["pi", "--mode"],
            &["omp", "--mode", "rpc"],
            &["npx", "-y", "pi-acp@0.0.35"],
            &["pi-acp", "--mode", "rpc"],
            &["pip", "--mode", "rpc"],
            &["pi", "rpc"],
        ] {
            assert!(!is_rpc_line(&line(no)), "{no:?}");
        }
    }

    #[test]
    fn only_the_cards_own_adapter_line_becomes_the_bridges_and_a_line_the_person_wrote_is_never_rewritten() {
        for adapter in [&["npx", "-y", "pi-acp@0.0.35"][..], &["pi-acp"], &["npx", "--yes", "pi-acp"], &["bunx", "pi-acp@latest"], &["pnpx", "pi-acp"], &["/opt/bin/pi-acp"]] {
            assert!(is_adapter_line(&line(adapter)), "{adapter:?}");
            assert_eq!(rpc_start(&line(adapter), Route::Rpc), Some(line(&RPC_COMMAND)), "{adapter:?}");
            assert_eq!(rpc_start(&line(adapter), Route::Acp), None, "the adapter's road leaves its line as it is: {adapter:?}");
        }
        for own in [
            &[][..],
            &["pi"],
            &["pi", "--mode", "rpc"],
            &["npx", "-y", "pi-acp@0.0.35", "--verbose"],
            &["node", "pi-acp"],
            &["sh", "-c", "pi-acp"],
            &["npx", "-y", "other-acp"],
            &["env", "X=1", "pi-acp"],
        ] {
            assert!(!is_adapter_line(&line(own)), "{own:?}");
            assert_eq!(rpc_start(&line(own), Route::Rpc), None, "a line that is the person's own is not rewritten: {own:?}");
        }
        assert!(is_rpc_line(&RPC_COMMAND.map(String::from)), "the line that the road starts is the line that the engine knows it by");
    }

    #[test]
    fn the_engine_is_given_the_card_of_the_road_that_the_line_is_and_the_two_cards_share_every_fact_but_the_words_of_the_road_and_how_tools_reach_the_agent() {
        use crate::vendors::{SendNow, acp_vendor};
        let on_rpc = acp_vendor(&line(&RPC_COMMAND), "pi", false).expect("a card for the bridge's line");
        let on_adapter = acp_vendor(&line(&["npx", "-y", "pi-acp@0.0.35"]), "pi", false).expect("a card for the adapter's line");
        assert_eq!((on_rpc.id, on_adapter.id), (VendorId::Pi, VendorId::Pi));
        assert_eq!((on_rpc.send_now(), on_adapter.send_now()), (SendNow::IntoTurnWhenAgentSays, SendNow::StopsAndSends));
        assert_eq!((Route::Rpc.spec().send_now(), Route::Acp.spec().send_now()), (SendNow::IntoTurnWhenAgentSays, SendNow::StopsAndSends));
        // Sign-in, sign-out, files and start line are pi's on both roads: the bridge's card is the adapter's with one more way of Send now.
        assert_eq!(on_rpc.key, on_adapter.key);
        assert_eq!(on_rpc.default_acp_command, on_adapter.default_acp_command, "the card's own line stays the adapter's: the road is chosen when the Thread starts");
        assert_eq!((on_rpc.config_env_vars, on_rpc.default_home_rel), (on_adapter.config_env_vars, on_adapter.default_home_rel));
        assert_eq!(on_rpc.own_screen.sign_out, on_adapter.own_screen.sign_out);
        assert_eq!(on_rpc.own_screen.sign_out, crate::vendors::own_screen::SignOut::Screen("/logout"));
        // Mended to the new fact, over the line: the bridge's card also takes Cursio's tools at the address of the Thread and has no question tool of its own (the extension of pi puts Cursio's among pi's), where the adapter's takes
        // no tool server at all. `pi_ask_tests` has the whole pin.
        assert_eq!((on_rpc.tools_door, on_rpc.lacks_question_tool), (crate::vendors::ToolsDoor::Http, true));
        assert_eq!((on_adapter.tools_door, on_adapter.lacks_question_tool), (crate::vendors::ToolsDoor::Stdio, false));
        // omp's own protocol is omp's, and a line that only has the same two words is not pi's.
        assert_eq!(acp_vendor(&line(&["omp", "--mode", "rpc"]), "omp", true).map(|card| card.id), Some(VendorId::Omp));
        assert!(!is_rpc_line(&line(&["omp", "--mode", "rpc"])));
    }
}
