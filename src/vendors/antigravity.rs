//! Vendor specification for Antigravity, Google's coding agent (its terminal program is `agy`).
//!
//! Every fact here was read in the agent's own pages (CLI commands, Headless mode) or in the answer of a real `agy acp` to `initialize`; a fact
//! that neither says is left out and said so beside its line, never guessed. The agent keeps its sign-in in the system keyring and has no
//! hooks that Cursio knows the words of, so its Thread is followed over ACP alone.

use super::{VendorId, VendorSpec};

use super::effort_look::DEFAULT_EFFORT_LOOK;
use super::settings_sheet::{FileFormat, KeyKind, SettingKey, SettingsFile, SettingsSheet, word};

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

/// What kind each of Antigravity's four modes is (`mode_look`), from its CLI commands page (read on 2026-11-18): the standard mode asks, `accept-edits` "auto-approve[s]
/// workspace file edits", `auto` has the agent check what needs to run outside the sandbox (a judge of its own, as Claude Code's `auto` is) and `plan` does "research and
/// outline steps before writing code". The ids are the CLI's own words; the ids that a session lists over ACP were not seen (no signed-in session was started), so a row that
/// they do not match is drawn as a quiet dot, which claims nothing.
const MODE_LOOK: super::mode_look::ModeLook = {
    use super::mode_look::ModeKind::*;
    super::mode_look::ModeLook { modes: &[("default", AsksFirst), ("accept-edits", EditsOnly), ("auto", Auto), ("plan", Plan)], others: &[] }
};

/// What the words of an `agy` start line mean for its power (`power`), and what each of its four modes lets it do, from the two tables of its CLI commands page (the flags and
/// the settings, read on 2026-11-18). No `--help` of a real `agy` was read, so a row of the words says `not seen on a real help` where it ends, as Gemini CLI's do. `auto` is
/// here to READ a line that names it: no line that Cursio makes names it (`antigravity_slices_tests.rs` looks), because it needs the terminal sandbox and is not for business
/// accounts. A start that names no mode is read at the level of `auto` (`bare`): the settings table says `agentMode` is `auto` where it is available, so a plain `agy` may change
/// files without asking, and the reading errs on the side of what it may do; whether `agy acp` begins there too was not seen, which the words of `bare` say.
const POWER: super::power::PowerTable = super::power::PowerTable {
    floor: super::power::Level::Safe,
    words: &[
        super::power::PowerWord {
            flags: &["--dangerously-skip-permissions"],
            value: None,
            level: super::power::Level::Full,
            why: "the flags table of its CLI commands page (read on 2026-11-18) words it \"Auto-approve all tool permission requests without prompting\"; not seen on a real help",
        },
        super::power::PowerWord {
            flags: &["--mode"],
            value: Some("accept-edits"),
            level: super::power::Level::Edits,
            why: "the flags table of its CLI commands page (read on 2026-11-18) lists it among the values of --mode, and the settings table words the mode \"auto-approve workspace file edits\"; not seen on a real help",
        },
        super::power::PowerWord {
            flags: &["--mode"],
            value: Some("auto"),
            level: super::power::Level::Edits,
            why: "the flags table of its CLI commands page (read on 2026-11-18) lists it among the values of --mode (v1.3.5+ on macOS and Linux, v1.4.4+ on Windows, with the terminal sandbox): files change without asking, commands run in the sandbox, and what must run outside it is checked by the agent, so it is the step below Full (the row `auto` of `mode_power`); not seen on a real help",
        },
        super::power::PowerWord {
            flags: &["--mode"],
            value: Some("plan"),
            level: super::power::Level::Safe,
            why: "not raised: the settings table of its CLI commands page (read on 2026-11-18) words the mode \"research and outline steps before writing code\"; not seen on a real help",
        },
        super::power::PowerWord {
            flags: &["--sandbox"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: the flags table of its CLI commands page (read on 2026-11-18) words it \"Run in a terminal sandbox with OS containment restrictions enabled\", which narrows what a command reaches and asks nothing of a cap; not seen on a real help",
        },
    ],
    mode_power: &[
        super::power::ModePower {
            id: "default",
            name: "default",
            level: super::power::Level::Safe,
            why: "the settings table of its CLI commands page (read on 2026-11-18) calls it the standard mode, and its `toolPermission` begins at \"request-review\", which \"prompts for write, bash, web, and MCP tools\"",
        },
        super::power::ModePower {
            id: "accept-edits",
            name: "accept edits",
            level: super::power::Level::Edits,
            why: "the settings table of its CLI commands page (read on 2026-11-18) words it \"auto-approve workspace file edits\": files change without asking, commands still ask",
        },
        super::power::ModePower {
            id: "auto",
            name: "auto",
            level: super::power::Level::Edits,
            why: "the settings table of its CLI commands page (read on 2026-11-18) words it \"auto-approves edits, runs commands in the terminal sandbox by default, and automatically checks any command that needs to run outside the sandbox\", and \"irreversible actions still prompt\"; it needs v1.3.5+ on macOS and Linux and v1.4.4+ on Windows: the ladder has no step between Edits and Full, and the sandbox is on, so it is the step below Full, as Claude Code's `auto` is",
        },
        super::power::ModePower {
            id: "plan",
            name: "plan",
            level: super::power::Level::Safe,
            why: "the settings table of its CLI commands page (read on 2026-11-18) words it \"research and outline steps before writing code\"",
        },
    ],
    bare: Some(super::power::Bare {
        mode: "auto",
        level: super::power::Level::Edits,
        mode_flags: &["--mode", "--dangerously-skip-permissions"],
        way_out: "a start that names no mode may begin in auto, which changes files without asking: name the mode (`--mode plan`)",
        why: "the settings table of its CLI commands page (read on 2026-11-18) says `agentMode` is \"auto\" where it is available (v1.5.7+), and the row `auto` of `mode_power` is Edits; whether `agy acp` begins there too is not known",
    }),
};

/// What the settings sheet says of Antigravity (`agent_sheet`): the keys of its settings table that say how a session begins, read from the `settings.json` in its folder and
/// never written (the table was read on its CLI commands page on 2026-11-18, and no real file of it was looked at, so a word that a file holds and the card does not name is
/// shown as the file spells it). Where it reads its rules from is on no page, so the sheet says so.
const SHEET: SettingsSheet = SettingsSheet {
    door: "Antigravity settings",
    file: Some(SettingsFile { names: &["settings.json"], format: FileFormat::Json }),
    keys: &[
        SettingKey {
            id: "agentMode",
            label: "Mode",
            about: "The mode a session begins in",
            paths: &[&["agentMode"]],
            kind: KeyKind::Choice(&[word("", "Default"), word("accept-edits", "Accept edits"), word("auto", "Auto"), word("plan", "Plan")]),
        },
        SettingKey {
            id: "toolPermission",
            label: "Tool permission",
            about: "How far its tools may go without asking",
            paths: &[&["toolPermission"]],
            kind: KeyKind::Choice(&[
                word("request-review", "Request review"),
                word("proceed-in-sandbox", "Proceed in the sandbox"),
                word("always-proceed", "Always proceed"),
                word("strict", "Strict"),
            ]),
        },
        SettingKey { id: "enableTerminalSandbox", label: "Terminal sandbox", about: "Whether its commands run in the sandbox", paths: &[&["enableTerminalSandbox"]], kind: KeyKind::Switch },
        SettingKey { id: "model", label: "Model", about: "The model chosen with /model", paths: &[&["model"]], kind: KeyKind::Text },
        SettingKey { id: "permissions", label: "Permissions", about: "Rules that allow, ask about and deny its tools", paths: &[&["permissions"]], kind: KeyKind::PermissionRules },
    ],
    counted: &[],
    rules: &[],
    rules_hint: "Cursio does not know which files Antigravity reads for rules.",
    project_servers: &[],
    note: None,
};

/// How Antigravity lists its sessions: Cursio reads no file of its (where it keeps them is on no page), and it says what it has when it is asked (ACP `session/list`, which its real
/// `initialize` of 1.5.11 lists among its session capabilities as Gemini CLI's and Droid's do, and whose answer `asked` keeps).
pub struct AntigravityAsked;

pub static ASKED: AntigravityAsked = AntigravityAsked;

impl super::VendorAskedStore for AntigravityAsked {
    fn sessions(&self, roots: &[std::path::PathBuf], dir: &std::path::Path, reach: crate::sessions::Reach<'_>) -> Vec<crate::sessions::Past> {
        crate::asked::sessions_in(crate::sessions::Product::Antigravity, dir, roots, reach)
    }

    fn has_content(&self, dir: &std::path::Path, who: &str, cwd: &std::path::Path, id: &str) -> bool {
        crate::asked::has_content(dir, who, cwd, id)
    }
}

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
    // Its sessions are the ones it says it has when it is asked, as Gemini CLI's and Droid's are (`ASKED` above): the Sessions panel lists them and a row goes back to one by `session.resume_words`.
    asked_sessions: Some(&ASKED),
    // The mark of Google's Antigravity CLI (`assets/logos/antigravity.svg`): `antigravity.svg` of Lobe Icons (MIT) at commit 9752d967494e48d8f83f2808feb2b0207bf70997, its one path kept
    // as it is (`assets/logos/NOTICE`). The file is in one ink and has no hue of its own, so the card writes no colour for it.
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "Lobe Icons' antigravity.svg at commit 9752d967494e48d8f83f2808feb2b0207bf70997 (MIT), its one path kept as it is; it has no hue of its own, so none is written",
    },
    // The page of settings that reads `settings.json` in its folder (`SHEET` above); read only.
    settings_sheet: Some(&SHEET),
    // No page lists the efforts of its models (`--effort` is `low` to `max`, and which model takes which is not said), so the look is the default one.
    effort_look: DEFAULT_EFFORT_LOOK,
    power: POWER,
    // No feed: no saved page says where it tells its newest version.
    update_feed: super::update_feed::Feed::None,
    update_line: None,
    // Nothing is known of its modes over ACP: no session start of Antigravity is among the fixtures of `chat_options.rs`.
    side: super::side::NO_SIDE,
    // Its start says that it can load and resume a session, but no recorded handshake or Thread of it has been seen to come back.
    wake: super::wake::Wake::Never("its start says it can load and resume a session, but no Thread of it has been seen to come back"),
    // Its real `initialize` has no `mcpCapabilities` (that field names only http and sse), and a stdio entry is the protocol's baseline that every agent has to take,
    // so the door stays `Stdio`. Whether `agy acp` really takes Cursio's own tools is not known until a `--tools` turn of a signed-in one has been seen, and a card
    // has no word yet for "takes no tool server".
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
    // `agy --conversation <id>` resumes a conversation by its id in its own screen, and `-c` goes to the last one (its CLI commands page, saved 2026-11-18). NOT seen: that the id that a Thread's `session/new`
    // gives is the id that `--conversation` takes (its page says nothing of the two being one), and `agy --conversation` of such an id on a real Antigravity opening the same conversation; that is owed
    // to one run of the real program. No words fork a conversation in its screen: no page names any, and its real `initialize` lists `additionalDirectories`, `close`, `list`, `load` and `resume`, and no `fork`.
    session: super::session_facts::SessionFacts {
        resume_words: &["agy", "--conversation"],
        format: None,
        fork: super::session_facts::ForkOnScreen::No,
        native_source: None,
        wire: "antigravity",
        in_a_thread: super::session_facts::InAThread::Never,
    },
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
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    terminal_picks: super::terminal_picks::TerminalPicks::NONE,
    forced_effort: None,
    // A program of its own on Windows: the registry of agents (read on 2026-11-18) lists a build of its server for `windows-x86_64` and `windows-aarch64`
    // (`agy_acp_server.exe`), so it needs no WSL. No page that was read says how it is put on a PC, where its program goes or whether its folder sits at the
    // same place under the profile, so no folder is written and no need is named, and the card names its homepage in the place of a line (its line above is for
    // a Unix shell). `--mode auto` needs v1.4.4 there against v1.3.5 elsewhere (`POWER` says it).
    windows: super::windows::OnWindows {
        install_words: Some("Look at https://antigravity.google for how to install it on Windows."),
        ..super::windows::OnWindows::NATIVE
    },
    session_picks: super::session_picks::NO_PICKS,
    // No reader: where it keeps what runs is not known.
    #[cfg(feature = "gui")]
    running: None,
    mode_look: MODE_LOOK,
    #[cfg(feature = "gui")]
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another Antigravity on it" },
    air: &[],
    #[cfg(feature = "gui")]
    model_list: super::model_list::ModelList::None {
        why: "its `models` command prints a table of slugs and labels that no reader here takes yet, and no recorded session of it shows a one-shot way that leaves nothing behind",
    },
    screen_only: &[],
};
