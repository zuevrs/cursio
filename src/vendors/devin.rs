//! Vendor specification for Devin CLI, the coding agent of Cognition (the program `devin`).
//!
//! Devin speaks the Agent Client Protocol itself: `devin acp` is a server over standard input and output, and no adapter stands between it and
//! Cursio. Every cell below is what the program's own help and its entry in the ACP registry say, as they were read on 2026-11-18, and what its
//! answer to `initialize` says; a cell that none of them says is `Unknown`, `None` or empty, with the reason over the line, and is never a guess.
//! No signed-in turn of the program has been read, so what only a turn shows (how its tool results are worded, where its sessions are kept, the
//! ids of its modes) is left open.

use super::effort_look::{EffortLook, Handle, Hue, Ramp, Show};
use super::{VendorId, VendorSpec};

/// What Devin keeps of the seven kinds of the Customize view (`customize.rs`): its help lists commands that print where each kind is kept
/// (`devin skills paths`, `devin rules paths`, `devin plugins`) and names a project folder `.devin/` for its hooks, and no page that was read says
/// where any of them is, so none is read: every kind stays `Unknown`, which is drawn as a line that says Cursio does not read it, never as none.
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Cell, Customize};
    Customize {
        skills: Cell::Unknown,
        servers: Cell::Unknown,
        rules: Cell::Unknown,
        commands: Cell::Unknown,
        hooks: Cell::Unknown,
        subagents: Cell::Unknown,
        plugins: Cell::Unknown,
    }
};

/// How Devin lists its sessions: Cursio reads no file of Devin's (where it keeps them is on no page that was read), and Devin says what it has when it is asked (ACP `session/list`, which
/// its `initialize` advertises as Gemini CLI's and Droid's do, and whose answer `asked` keeps).
pub struct DevinAsked;

pub static ASKED: DevinAsked = DevinAsked;

impl super::VendorAskedStore for DevinAsked {
    fn sessions(&self, roots: &[std::path::PathBuf], dir: &std::path::Path, reach: crate::sessions::Reach<'_>) -> Vec<crate::sessions::Past> {
        crate::asked::sessions_in(crate::sessions::Product::Devin, dir, roots, reach)
    }

    fn has_content(&self, dir: &std::path::Path, who: &str, cwd: &std::path::Path, id: &str) -> bool {
        crate::asked::has_content(dir, who, cwd, id)
    }
}

pub const SPEC: VendorSpec = VendorSpec {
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
    // `devin [OPTIONS] [prompt]`: the first message is the word after the options.
    initial_prompt_flag: Some(""),
    // No variable of Devin's moves a folder: `DEVIN_MODEL`, `DEVIN_PERMISSION_MODE` and `DEVIN_SANDBOX` are settings of a start.
    config_env_var: None,
    config_env_vars: &[],
    // The only folder of Devin's that a page names is a project folder, `.devin/` (its hooks file); where its folder in the person's home is, no
    // page that was read says. The name is the one that folder suggests and is not a fact, so nothing is written into it, and the card says
    // (`needs_its_program`, in `first_screen`) that a folder of that name is no proof that Devin is here.
    default_home_rel: ".devin",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-devin.svg",
    // No page that was read says where the files of its servers are: the scopes `local`, `project` and `user` of `devin mcp add` name three places and
    // not their files, so none is named here.
    mcp_config_rel: None,
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: None,
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    // The two commands of its page that put a tool server on the list that is for every folder (`--scope user`) and take it off again (`devin mcp add [-s SCOPE] NAME -- COMMAND
    // ARGS`, `devin mcp remove NAME [-s SCOPE]`). They are written down and not used: `mcp_install` stays false, for they were never run against a real Devin.
    mcp_cli_setup: Some(super::McpCliSetup {
        add_prefix: &["mcp", "add", "--scope", "user", "cursio", "--"],
        remove_args: &["mcp", "remove", "cursio", "--scope", "user"],
        deferred_description: false,
    }),
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[],
    mcp_has_embedded_projects_table: false,
    skills_subdir: None,
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: false,
    prompt_folders: &[],
    // It runs hooks (a project file `.devin/hooks.v1.json`, and `/hooks` lists them) and no page that was read says which events it has or what a
    // hook is told, so Cursio sets none up and is told how it is by the Thread alone (`first_screen.tells_by_itself`).
    hooks: None,
    sessions: None,
    acp_quirks: &super::NO_QUIRKS,
    // Its sessions are the ones it says it has when it is asked, as Gemini CLI's and Droid's are (`ASKED` above): the Sessions panel lists them and a row goes back to one by `session.resume_words`.
    asked_sessions: Some(&ASKED),
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "no Devin icon is on this Mac: its colour was not sampled, and none is invented",
    },
    settings_sheet: None,
    // Devin names no flag or setting for how much a model thinks (its global flags are `--model`, `--permission-mode`, `--sandbox` and the like), so
    // its effort card has nothing to draw until a session offers levels. It takes the calm comet of an agent with no row of its own, as dsh does, in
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
    // The five values of `--permission-mode` and the sandbox, as the page of its commands and flags words them (read 2026-11-18; no help of a real program showed them). It
    // asks by default (`normal`), so its floor is `Safe`. No id of a mode of its session was read, so `mode_power` names none: a Thread that is in a mode is read by the words it began with.
    power: super::power::PowerTable {
        floor: super::power::Level::Safe,
        words: &[
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("normal"),
                level: super::power::Level::Safe,
                why: "not raised: its page of commands and flags (read 2026-11-18, not seen on a real help) says normal is the default and keeps the normal permission checks",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("auto"),
                level: super::power::Level::Safe,
                why: "not raised: an alias of normal on the same page (read 2026-11-18, not seen on a real help)",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("accept-edits"),
                level: super::power::Level::Edits,
                why: "its page of commands and flags (read 2026-11-18, not seen on a real help) says accept-edits auto-approves file edits in the workspace, and a command still asks",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("smart"),
                level: super::power::Level::Edits,
                why: "its page (read 2026-11-18, not seen on a real help) says smart approves workspace edits like accept-edits and lets a fast model judge whether other actions are safe to run, asking as normal when it does not: read as Claude Code's auto, files change without asking",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("dangerous"),
                level: super::power::Level::Full,
                why: "its page (read 2026-11-18, not seen on a real help) says dangerous auto-approves every permission prompt, so nothing asks",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("yolo"),
                level: super::power::Level::Full,
                why: "an alias of dangerous on the same page (read 2026-11-18, not seen on a real help)",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("bypass"),
                level: super::power::Level::Full,
                why: "an alias of dangerous on the same page (read 2026-11-18, not seen on a real help); the mode of its screen that is called Bypass is this one",
            },
            super::power::PowerWord {
                flags: &["--permission-mode"],
                value: Some("autonomous"),
                level: super::power::Level::Full,
                why: "its page (read 2026-11-18, not seen on a real help) says autonomous approves everything except file writes and lets the sandbox hold the boundary in place of a prompt; it needs --sandbox, which native Windows cannot run (its page says to use WSL 2)",
            },
            super::power::PowerWord {
                flags: &["--sandbox"],
                value: None,
                level: super::power::Level::Safe,
                why: "not raised: its page (read 2026-11-18, not seen on a real help) says --sandbox runs its commands inside the operating system's sandbox, which limits it; the mode autonomous is the word that asks for more",
            },
        ],
        mode_power: &[],
        bare: None,
    },
    // No feed: no page says where Devin tells its newest version (the registry lists 3000.14.30821, which is not a feed), so none is asked.
    update_feed: super::update_feed::Feed::None,
    // Its page: `devin update` checks for updates and installs them.
    update_line: Some("devin update"),
    // No mode id of its session start was read, so no mode is named.
    side: super::side::NO_SIDE,
    // Not with certainty: its answer to `initialize` says `loadSession`, and no session of it has been gone back to and read.
    wake: super::wake::Wake::Never("its start says it loads a session and nobody has gone back to one of its sessions"),
    tools_door: super::ToolsDoor::Stdio,
    // `ask_user_question` is one of the tools of its profiles.
    lacks_question_tool: false,
    // The installer script of its page (it ends by asking for a login) and the Homebrew cask of its entry in the registry; both are for a Unix shell, so a PC is shown
    // where to look (`windows.install_words`) and no line.
    install: &[
        super::first_hour::InstallWay { label: "curl", line: "curl -fsSL https://cli.devin.ai/install.sh | bash" },
        super::first_hour::InstallWay { label: "brew", line: "brew install --cask devin-cli" },
    ],
    // What a person types into a terminal to sign in (a browser opens). Over ssh, where none can, its page gives `devin auth login --force-manual-token-flow`: a card has one line,
    // so that one is said in the words of the row on the Agents page.
    sign_in: "devin auth login",
    known_bad: &[],
    // Cursio sets nothing up for it and is told how it is by its Thread; the first screen says so, as it does of omp.
    // The folder `.devin` is a guess of a name (`default_home_rel`), so it is not proof that Devin is here: its program has to be (the first screen reads that for a card that sets hooks
    // up; for one that tells by itself, as this one does, it also counts a folder that has been used). `devin acp` reads `WINDSURF_API_KEY` when it is
    // set, which says it is signed in; nothing says it is signed out (the exit code of `devin auth status` is on no page), so a Devin that is here and has not said so is ready.
    first_screen: super::first_hour::FirstScreen {
        gives: "Nothing to set up: Cursio is told how it is by its Thread",
        needs_its_program: true,
        tells_by_itself: true,
        signed_in: super::first_hour::SignedIn { vars: &["WINDSURF_API_KEY"], ..super::first_hour::SignedIn::NOTHING },
        ..super::first_hour::FirstScreen::STANDARD
    },
    terminal_model_flag: Some("--model"),
    // `devin --resume <id>` (short form `-r`, not typed) goes back to a session in its own screen, and `devin -c` to the last one (its pages of commands and flags, saved 2026-11-18); sessions that run in the
    // cloud (`--cloud`) are not Cursio's. NOT seen: that the id that a Thread's `session/new` gives is the id that `--resume` takes, and `devin --resume` of such an id on a real Devin opening the same
    // conversation; that is owed to one run of the real program. No words fork a session in its screen: its `initialize` lists `close`, `delete` and `list` among its session capabilities and no `fork` and no `resume`.
    session: super::session_facts::SessionFacts {
        resume_words: &["devin", "--resume"],
        format: None,
        fork: super::session_facts::ForkOnScreen::No,
        native_source: None,
        wire: "devin",
        in_a_thread: super::session_facts::InAThread::Never,
    },
    mcp_install: false,
    extension: None,
    hook_words: super::hook_words::HookWords::NONE,
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    // False, as in every card, and Devin is the one card that wants it on: its page says it runs its commands through the CLIENT's terminals and sends the shell source of a
    // command in `command` with no `args` (read 2026-11-18), and the engine of a Thread runs `command` as the name of a program and refuses anything else (`acp::engine::
    // client_terminal`), so a turn of Devin begun with the flag would end its first command with a refusal. It is turned on after one real turn has shown what a command of
    // Devin carries and that Stop ends it (`devin_terminals`, and the checks owed for the card).
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: None,
    version_args: Some(&["--version"]),
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    terminal_picks: super::terminal_picks::TerminalPicks { model: true, effort: None },
    forced_effort: None,
    // The list of Agent Client Protocol programs gives it a zip for each processor of Windows, with the program at `bin\devin.exe` and the word `acp` after it (read 2026-11-18); that
    // is all it says, so no folder, no place and no need is written. Both of its lines are for a Unix shell, so a PC is told where its page is and shown no line.
    windows: super::windows::OnWindows {
        install_words: Some("Look at https://docs.devin.ai/cli for how to install it on Windows."),
        ..super::windows::OnWindows::NATIVE
    },
    session_picks: super::session_picks::NO_PICKS,
    #[cfg(feature = "gui")]
    running: None,
    mode_look: super::mode_look::NO_MODE_LOOK,
    #[cfg(feature = "gui")]
    join: super::join::Door::Nothing { why: "no command of Devin CLI that was read opens a second screen onto a session that runs" },
    air: &[],
    #[cfg(feature = "gui")]
    model_list: super::model_list::ModelList::None { why: "`devin models list` exists and its output was never seen, so nothing reads it" },
    screen_only: &[],
};
