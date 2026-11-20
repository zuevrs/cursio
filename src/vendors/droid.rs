//! Vendor specification for Droid (Factory's coding agent, the program `droid`).
//!
//! Every fact here is from a page that Factory publishes for `droid exec`, from the entry for Droid in the Agent Client Protocol registry, or from the one
//! real `initialize` of Droid 1.14.0 that was recorded (no sign-in, no session). What none of them says is `None`, empty or `Unknown` on its own line
//! and is never guessed: where Droid keeps its sessions, how its hooks are written and the words of its tool results are the three that matter most.

use super::effort_look::DEFAULT_EFFORT_LOOK;
use super::{VendorId, VendorSpec};

/// What `droid` is started with besides what it inherits, when Cursio runs it for a Thread: the registry's entry for Droid names both variables with
/// the line, and the real `initialize` was answered with both set. They stop the program from updating itself in the middle of a session
/// (`acp::cli::agent_env` gives them to the program, and leaves alone a name that the person has set).
pub const START_ENV: &[(&str, &str)] = &[("DROID_DISABLE_AUTO_UPDATE", "true"), ("FACTORY_DROID_AUTO_UPDATE_ENABLED", "false")];

/// What Droid keeps of the seven kinds of the Customize view (`customize.rs`). Its pages say that skills, MCP servers, plugins, subagents and hooks
/// exist, and name no folder or file for any of them, so every kind stays `Unknown`, which is drawn as a line that says Cursio does not read it,
/// never as none.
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
    // script (`adapters`), and Droid is a program that is installed on its own and run as itself. The two variables that go with it are `START_ENV`.
    default_acp_command: Some("droid exec --output-format acp-daemon"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    // Factory's page documents `droid exec [prompt]` only: how the interactive `droid` takes a first prompt is on no saved page.
    initial_prompt_flag: None,
    // No page names a variable that moves its folder.
    config_env_var: None,
    config_env_vars: &[],
    // Its settings are `~/.factory/settings.json` (the page of custom models).
    default_home_rel: ".factory",
    // Where its session files are is not on any saved page: nothing is read from disk.
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-droid.svg",
    // Droid has MCP servers (`--add-tools MCP:NAME` takes one that is configured, and its own JSON-RPC lists, adds and removes them), and no saved
    // page names the file that holds them, nor a command that registers one: the whole group is empty. Cursio's own tools reach it through the
    // `mcpServers` of `session/new`.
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
    // It has skills (its own, the person's, a project's and a plugin's), and no saved page names the folder of the person's, so Cursio links none. With no
    // reason either (a reason makes a card an agent of the Library, which lists it with the words), it is not listed there, as Grok is not.
    skills_subdir: None,
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: false,
    prompt_folders: &[],
    // Its pages name the events of its hooks (`SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, a notification `idle_prompt`) and
    // that settings carry them, and show no entry and no file that holds a person's own. Nothing is written for it until one real look shows
    // them: its Thread is told what it does over ACP alone.
    hooks: None,
    // Unknown: where its session files are. `session/list` is advertised by its `initialize` and nobody has seen an answer.
    sessions: None,
    // No saved trace of a turn shows a wording that differs from the usual one.
    acp_quirks: &super::NO_QUIRKS,
    asked_sessions: None,
    // Factory's own mark, converted (`assets/logos/droid.svg`): the pinwheel of its favicon (https://factory.ai/favicon.svg, fetched on 2026-11-20), without the square it stands
    // on there and with its fill made `currentColor`. It is Factory's trademark and is shown only to name the agent (`assets/logos/NOTICE`). The file is one path in one ink and
    // has no hue of its own, so the card writes no colour for it, and the tile gives it the ink of the row it stands in.
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "Factory's own favicon (https://factory.ai/favicon.svg, fetched 2026-11-20), converted: the pinwheel without the square it stands on and with its fill made currentColor; it has no hue of its own, so none is written",
    },
    settings_sheet: None,
    // Droid has effort levels (`-r`, valid levels depend on the model, the default is per model) and no saved page lists their names, so it has no
    // word of its own for a top stop and no art of its own yet: the look that an agent with no card takes.
    effort_look: DEFAULT_EFFORT_LOOK,
    // The start words of `droid exec` and what each lets it do (Factory's page for it): `power::POWER`.
    power: POWER,
    // No feed: no saved page says where Droid tells its newest version.
    update_feed: super::update_feed::Feed::None,
    update_line: None,
    // No read-only mode of a session of Droid was recorded.
    side: super::side::NO_SIDE,
    // Not with certainty: its `initialize` says `loadSession` and `resume`, and nobody has seen a session of Droid come back with what was said in it.
    wake: super::wake::Wake::Never("it says when it starts that it can load a session and resume one, but no session of Droid was seen to come back with what was said in it"),
    tools_door: super::ToolsDoor::Stdio,
    // It has a question tool of its own (`droid.ask_user`); how that arrives over ACP is not seen.
    lacks_question_tool: false,
    install: &[super::first_hour::InstallWay { label: "curl", line: "curl -fsSL https://app.factory.ai/cli | sh" }],
    // The real `initialize` lists a browser login named `Login`; no page names a command for it, so what is typed is the program, whose first screen asks.
    sign_in: "droid",
    // No version is known not to work. One thing is known: Droid's page says that `--disable-builtin-skills` is not supported in ACP mode, so no
    // line that starts it for a Thread carries it (`droid_slices_tests`).
    known_bad: &[],
    first_screen: super::first_hour::FirstScreen {
        gives: "Nothing is written for it yet: Cursio tells when it works or asks from its screen and, in a Thread, from what the agent says",
        // Nothing of its own says it: what its screen shows of a question is what Cursio goes by.
        tells_when_it_asks: false,
        // What says that it is signed in is left out: no saved page names a file that its login leaves, and the key that its page names
        // (`FACTORY_API_KEY`) is the person's own, which Cursio neither reads nor writes.
        ..super::first_hour::FirstScreen::STANDARD
    },
    // `-m` is the flag of `droid exec`; no saved page shows it on `droid`.
    terminal_model_flag: None,
    session: super::session_facts::SessionFacts::NONE,
    mcp_install: false,
    extension: None,
    hook_words: super::hook_words::HookWords::NONE,
    // It works in the folder it is started in (`--cwd` sets the folder of a one-shot run).
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: None,
    // No flag that prints its version is on a saved page.
    version_args: None,
    // The real `initialize` was answered in 3.6 s; a signed-in `session/new` was not timed.
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    terminal_picks: super::terminal_picks::TerminalPicks::NONE,
    // No setting that forces a level of effort is named on a saved page.
    forced_effort: None,
    // The install block of its page has a tab named Windows and the command inside it was not kept: no way, no folder and no need is written.
    windows: super::windows::OnWindows {
        install_words: Some("Look at https://factory.ai/product/cli for how to install it on Windows."),
        ..super::windows::OnWindows::UNKNOWN
    },
    session_picks: super::session_picks::NO_PICKS,
    #[cfg(feature = "gui")]
    running: None,
    mode_look: super::mode_look::NO_MODE_LOOK,
    #[cfg(feature = "gui")]
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another Droid on it" },
    air: &[],
    #[cfg(feature = "gui")]
    model_list: super::model_list::ModelList::None { why: "its page says that `droid exec --help` prints the available models, and nobody has run it to see how, so no command is relied on" },
    screen_only: &[],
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
    // The modes of an ACP session of Droid are not recorded: no row names one.
    mode_power: &[],
    bare: None,
};
