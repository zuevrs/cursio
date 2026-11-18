//! Vendor specification for Antigravity, Google's coding agent (its terminal program is `agy`).
//!
//! Every fact here was read in the agent's own pages (CLI commands, Headless mode) or in the answer of a real `agy acp` to `initialize`; a fact
//! that neither says is left out and said so beside its line, never guessed. The agent keeps its sign-in in the system keyring and has no
//! hooks that Cursio knows the words of, so its Thread is followed over ACP alone.

use super::{VendorId, VendorSpec};

use super::effort_look::DEFAULT_EFFORT_LOOK;

/// What Antigravity keeps of the seven kinds of the Customize view (`customize.rs`). No page names the place of any of them (its `/skills`,
/// `/mcp`, `/hooks` and `/plugin` are panels of its own screen), so every kind is `Unknown`, which is drawn as a line that says Cursio does
/// not read it, never as none.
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

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Antigravity,
    key: "antigravity",
    display_name: "Antigravity",
    chip_label: "Antigravity",
    tui_binary: "agy",
    // The registry's server program is the same one that `agy acp` runs: it is `agy_acp_server.par` where it is downloaded as a zip.
    binaries: &["agy", "agy_acp_server", "agy_acp_server.par"],
    aliases: &["antigravity-cli", "antigravity cli", "google antigravity"],
    // Answered `initialize` in a real run of 1.5.11 (protocol 1, `loadSession`, `list`, `resume`, `close`); no page of the agent names ACP.
    default_acp_command: Some("agy acp"),
    starts_as_thread: false,
    // `agy acp` is a subcommand of the program itself, not an adapter that wraps another program.
    requires_base_binary_on_path: false,
    // `-i, --prompt-interactive`: "run an initial prompt interactively and continue the session". `-p` is the headless one.
    initial_prompt_flag: Some("-i "),
    // No page names a variable that moves its folder.
    config_env_var: None,
    config_env_vars: &[],
    default_home_rel: ".gemini/antigravity-cli",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-antigravity.svg",
    // No page names where its MCP servers are kept or how one is added (`/mcp` is a manager on its own screen), and its `initialize` offers no
    // `mcpCapabilities`.
    mcp_config_rel: None,
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: None,
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    mcp_cli_setup: None,
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[],
    mcp_has_embedded_projects_table: false,
    // It has skills (`/skills`), but no page names their folder.
    skills_subdir: None,
    no_skills_reason: None,
    // Its folder sits inside `~/.gemini`, which is Gemini CLI's own: the parent says nothing of this agent.
    parent_dir_marks_presence: false,
    can_take_session_start_hint: false,
    prompt_folders: &[],
    // `/hooks` lists "pre-flight/post-format script hooks", and nothing names their file or their words, so the Thread's notices come over ACP alone.
    hooks: None,
    // Where its sessions are kept and how they are read is not on any page: it has no reader of its own sessions yet.
    sessions: None,
    // No recorded turn of it exists yet, so no way of wording its tool results is known to differ from the common one.
    acp_quirks: &super::NO_QUIRKS,
    asked_sessions: None,
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "no colour of Google's was sampled: the mark is Cursio's own drawing in one colour (assets/logos/NOTICE), and none is invented",
    },
    settings_sheet: None,
    effort_look: DEFAULT_EFFORT_LOOK,
    power: super::power::NO_POWER,
    // No feed: no saved page says where it tells its newest version.
    update_feed: super::update_feed::Feed::None,
    update_line: None,
    // Nothing is known of its modes over ACP: no session start of Antigravity is among the fixtures of `chat_options.rs`.
    side: super::side::NO_SIDE,
    // Its start says that it can load and resume a session, but no recorded handshake or Thread of it has been seen to come back.
    wake: super::wake::Wake::Never("its start says it can load and resume a session, but no Thread of it has been seen to come back"),
    tools_door: super::ToolsDoor::Stdio,
    lacks_question_tool: false,
    // The installer that the real program was put on a Mac with, into `~/.local/bin` (no other way is on a page that was read): shown, copied or typed, never run by
    // Cursio. It is a line for a Unix shell, so a PC is sent to the homepage in its place (`windows` below).
    install: &[super::first_hour::InstallWay { label: "curl", line: "curl -fsSL https://antigravity.google/cli/install.sh | bash" }],
    // Its first screen asks for the account when nobody is signed in ("Authenticate once with an interactive `agy` session first").
    sign_in: "agy",
    known_bad: &[],
    // Its hooks are none, so its Thread is what tells Cursio how it is: there is nothing to set up for it.
    first_screen: super::first_hour::FirstScreen {
        gives: "Nothing to set up: its Thread tells Cursio how it is",
        tells_by_itself: true,
        ..super::first_hour::FirstScreen::STANDARD
    },
    terminal_model_flag: Some("--model"),
    session: super::session_facts::SessionFacts::NONE,
    mcp_install: false,
    extension: None,
    hook_words: super::hook_words::HookWords::NONE,
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    // False in every card until one real turn has been looked at: what `agy acp` does with the client's `terminal/*` methods is not known.
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: None,
    // No page shows what `agy` prints for a version flag, so nothing asks for its version.
    version_args: None,
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    customize: CUSTOMIZE,
    terminal_picks: super::terminal_picks::TerminalPicks::NONE,
    forced_effort: None,
    // No page that was read says how it is put on a PC, so the card names its homepage in the place of a line and makes none up (its line above is for a Unix shell).
    windows: super::windows::OnWindows {
        install_words: Some("Look at https://antigravity.google for how to install it on Windows."),
        ..super::windows::OnWindows::UNKNOWN
    },
    session_picks: super::session_picks::NO_PICKS,
    // No reader: where it keeps what runs is not known.
    #[cfg(feature = "gui")]
    running: None,
    mode_look: super::mode_look::NO_MODE_LOOK,
    #[cfg(feature = "gui")]
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another Antigravity on it" },
    air: &[],
    #[cfg(feature = "gui")]
    model_list: super::model_list::ModelList::None {
        why: "its `models` command prints a table of slugs and labels that no reader here takes yet, and no recorded session of it shows a one-shot way that leaves nothing behind",
    },
    screen_only: &[],
};
