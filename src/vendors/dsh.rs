//! Vendor specification for DeepSeek CLI (`dsh`).

use super::{CallWords, Reworded, StoppedCall, VendorAcpQuirks, VendorHooks, VendorId, VendorSpec};
use super::dsh_helpers;
use super::dsh_read;
use super::reword::{Earlier, HelperFrame};
use super::SettingsSheet;
use crate::hooks::{Told, Verdict, other_step, text};
use crate::install::{Hooked, backup_path, change_keeping_first, read_for_status, shown};
use crate::plugins;
use crate::wire::AgentState;
use serde_json::Value;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct DshHooks;
pub static HOOKS: DshHooks = DshHooks;

pub struct DshQuirks;
pub static QUIRKS: DshQuirks = DshQuirks;

/// The line that gets dsh from the npm registry: the card's `npm` way of getting it, and the line of the button that takes a version that is behind to the newest (the package is the one that `update_feed` reads).
const NPM_LINE: &str = "npm install -g @deepseek-ai/dsh";

use super::effort_look::{EffortLook, Handle, Show};
/// What dsh keeps of the seven kinds of the Customize view (`customize.rs`): its hooks, its skills and, since 2026-12-01, its rules are read. Its skills are the folders of `<its home>/skills` (the
/// card's `skills_subdir`: `p3_11_dsh_skills` found it, rank 400 in its own docs; mended in r206, `build172` had written `Unknown` before that fact was in the card and
/// the two met in the merge). Its rules are the instruction files of the package that loads them (`rules` below). It has no MCP file on its card; its plugins are named in its `--help`
/// (`dsh plugin`), and its commands are registered by plugins in code (`docs/subsystems/commands.md` of its repository: "plugin-owned commands"), which is no folder of files to list. All of that stays `Unknown`.
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, Kind, Place, Shape, Spot};
    Customize {
        skills: Cell::Has(Place::of(&[Spot::new(Base::Agent, "skills", Shape::SkillDirs)])),
        servers: Cell::Unknown,
        // `packages/context/agent-instructions/README.md` of its own repository (deepseek-ai/deepseek-harness, read 2026-12-01), "What the agent gets" and "Configuration": the first request carries the
        // user-global chain, the rules file of `$DSH_HOME` and then the one of the shared root (`~/.agents`, or `$DSH_AGENTS_HOME`), and the project chain: the shared rules file and `CLAUDE.md` (the base candidates) of
        // every folder from the project root (the one with a `.git`) down to the working directory. Listed: the two user-global files, and the project's shared rules file and `CLAUDE.md` at its root; the
        // `AGENTS.local.md` and `CLAUDE.local.md` overlays and the files of the folders below the root are not.
        rules: Cell::Has(Place::of(&[Spot::new(Base::Agent, "AGENTS.md", Shape::File), Spot::new(Base::Home, ".agents/AGENTS.md", Shape::File), Spot::new(Base::Project, "CLAUDE.md", Shape::File)]).shared()),
        commands: Cell::Unknown,
        hooks: Cell::Has(Place::FROM_CARD),
        subagents: Cell::Unknown,
        plugins: Cell::Unknown,
        // The reason of its servers, said by the page under `Not read yet` (b4753): the card has no file of MCP servers for it (`mcp_config_rel`), so there is nothing to read.
        unread: &[(Kind::Servers, "Cursio knows of no file where it keeps its MCP servers")],
    }
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Dsh,
    key: "dsh",
    display_name: "dsh",
    chip_label: "dsh",
    tui_binary: "dsh",
    binaries: &["dsh"],
    aliases: &[],
    default_acp_command: Some("dsh --profile acp"),
    starts_as_thread: true,
    requires_base_binary_on_path: false,
    initial_prompt_flag: None,
    config_env_var: None,
    config_env_vars: &[],
    default_home_rel: ".dsh",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-deepseek.svg",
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
    // dsh reads the skills of `<its home>/skills` (rank 400, `user-dsh`, in `docs/subsystems/skills.md` of deepseek-ai/deepseek-harness; each
    // folder with a `SKILL.md` is one, and a link to a folder is followed). The profiles `acp`, `headless`, `web` and `sdk` all start from
    // `dsh-base`, which has that provider. Cursio looks in `~/.dsh` only: `VendorSpec::current_home` does not read `DSH_HOME` for dsh.
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: true,
    prompt_folders: &[],
    hooks: Some(&HOOKS),
    sessions: None,
    acp_quirks: &QUIRKS,
    asked_sessions: Some(&ASKED),
    mark: super::VendorMark {
        ink: super::MarkInk::Solid(0x4D6BFE),
        source: "DeepSeek's blue #4D6BFE, read from DSH Desktop.app/Contents/Resources/app/build/tray-icon.svg, @deepseek-ai/dsh-skill-badge/assets/dsh-badge.md and @deepseek-ai/dsh-client-ui-attachment/lib/client.js (--dsw-alias-brand-primary); the app icon itself (icon.icns and @deepseek-ai/dsh-web-frontend's favicon.svg) is a black whale (#090909) on a #F7F7F8 tile",
    },
    settings_sheet: Some(&SHEET),
    // dsh: the calm comet on a knob, named here though it is also the default look; the colour is the theme's one accent for every agent.
    effort_look: EffortLook {
        word: None,
        show: Show::Comet,
        handle: Handle::Disc,
    },
    // `unknown`: it stops for an approval (its `waiting` event) and its `agent` mode is worded "Default coding agent" and no more
    // (its own `--help`, read on 2026-10-28 for fix120 d2, names no flag of power: `--profile` and `--patch`
    // choose WHAT is booted, and the app's own flags are in `dsh --profile <name> --help`, which was not read)
    // (`chat_options.rs` fixture `dsh`); our code names no start word of dsh that changes what it may do without asking. No floor and no word,
    // as `NO_POWER` says; the one thing it knows (build76) is its read-only `plan` mode, so a dsh Manager that the person put in plan mode is `Safe`
    // and refuses a wider helper, and in any other mode it is `unknown` as before.
    // The two rows of `mode_power` are for a dsh that SENDS modes, and the one that was read on 2026-10-29 (dsh 0.1.5-rc.2 started as
    // `dsh --profile acp`, which is `deepseek-harness-acp 0.0.1`) sends none: its `session/new` has the options
    // `model` and `reasoning_effort`, no `modes` and no option of the category `mode`. So with that profile (fix130, g2) nothing reaches them: a Thread of
    // dsh has no Mode chip and no Mode row (`chat_options::footer` has no mode to give), the server never hears a mode (`PaneInner::hear_mode`), so a dsh
    // Manager is read by its start words, which are `unknown`, and is never refused. The older package `@deepseek-ai/dsh-acp` did
    // send `agent` and `plan` (the fixture `dsh` of `chat_options.rs`) and a newer dsh may again, so the rows STAY: one profile read once is no reason to
    // take a row away. What is true with the profile of today is pinned in `window_tests/real_dsh_bar.rs` (the bar) and `server_power_mode_tests.rs`.
    // The `side` below did not stay: a way that no Thread could reach told a person that dsh "did not say it can fork a session" and not that it has no side.
    power: super::power::PowerTable {
        floor: super::power::Level::Unknown,
        words: &[],
        mode_power: &[
            super::power::ModePower {
                id: "agent",
                name: "agent",
                level: super::power::Level::Unknown,
                why: "no statement: \"Default coding agent\" (chat_options.rs fixture `dsh`) says nothing of whether it asks first, so the start words decide, which are unknown",
            },
            super::power::ModePower {
                id: "plan",
                name: "plan",
                level: super::power::Level::Safe,
                why: "the agent words it \"Read-only planning mode\" (chat_options.rs fixture `dsh`)",
            },
        ],
        bare: None,
        terminal_only: &[],
    },
    // The package `@deepseek-ai/dsh` of the npm registry (its program is `dsh`, MIT): its `latest` was `0.2.2-rc.5` on 2026-11-21, while 0.1.5-rc.2 was installed (SEEN). Both are release candidates,
    // which `update_version::is_newer` tells apart (`0.1.5-rc.2` is older than `0.2.2-rc.5`, which is not older than itself).
    update_feed: super::update_feed::Feed::Npm("@deepseek-ai/dsh"),
    // Its own `--help` (read 2026-10-28) names no command that updates it, only `web` and `plugin`, so the button runs the card's npm way of getting it (`install` below), which fetches the newest
    // from the same package that the feed reads, as Gemini CLI's does.
    update_line: Some(NPM_LINE),
    update_major: None,
    // No side (a real `dsh --profile acp`, deepseek-harness-acp 0.0.1, run again on 2026-12-09 through a Thread): its handshake lists `session/close`, `list` and `resume` and no `fork`, and its `session/new` offers the
    // option `model` and no mode, so a side has no copy of the session to read in and no read-only mode to be held to; a start that asked for the mode `plan` ended saying that dsh offers no mode. The mode `plan`
    // ("Read-only planning mode") belongs to the older package `@deepseek-ai/dsh-acp` (the fixture `dsh` of `chat_options.rs`): a dsh that sends it again gets its way back as
    // `super::side::plan("Read-only planning mode", "chat_options.rs, fixtures::dsh (the mode `plan`)", None)`, and that starts seeded (`SideWay::seeded`) while it still says no `fork`.
    side: super::side::NO_SIDE,
    // dsh answers `session/resume` and tells nothing of what was said (`acp_quirks.local_history` reads its own file where a window
    // needs it): the window already has the rows.
    wake: super::wake::Wake::Resume,
    // dsh's ACP profile takes tool servers at an address only: it says `mcpCapabilities {"http": true}`, and a program in `mcpServers` ends in an
    // error that names them (the owner's picture of 2026-10-28 08:13: the foot chip said `No tools`). Cursio opens a door of the Thread for it.
    tools_door: super::ToolsDoor::Http,
    // dsh's ACP profile has no tool that asks the person: a call of `ask_user_question` ended in an empty answer and then `unknown tool` (the
    // same picture). So Cursio gives it its own.
    lacks_question_tool: true,
    // The line of an npm package, SEEN 2026-11-21 in the registry: `@deepseek-ai/dsh` (MIT) gives the program `dsh`, so `npm install -g @deepseek-ai/dsh` is how it is put on a computer that has
    // npm. Shown, copied or typed into a tab by the first run, and run by the person's own `Update` when a newer one is out (`update_line`). NEVER a `brew` line: `brew info dsh` is another program (Dancer's shell), not this one.
    install: &[super::first_hour::InstallWay { label: "npm", line: NPM_LINE, note: tr_const!("dsh needs Node 24.22.3 or later in 24.x, or 26.13.1 or later.") }],
    sign_in: "dsh",
    known_bad: &[],
    // The Node that dsh runs on, as the notes of its release 0.2.3-alpha.2 name it: 24.22.3 or later within 24.x, or 26.13.1 or later. It is said beside its npm line, where a person with an older Node
    // would otherwise first meet dsh's own refusal, under `Details` of the ended band (the `note` of its way). What dsh prints in that case has not been read, so no word of it is quoted here.
    first_screen: super::first_hour::FirstScreen {
        gives: "Shows when it works, waits for you or asks, and what it answered",
        ..super::first_hour::FirstScreen::STANDARD
    },
    terminal_model_flag: None,
    session: super::session_facts::SessionFacts {
        // dsh runs nothing bare: its screen is the profile `tui`, which only exists where the person made it (`has_screen`).
        resume_words: &["dsh", "--profile", SCREEN_PROFILE, "--resume"],
        format: Some(crate::sessions::SessionFormat::Dsh),
        fork: super::session_facts::ForkOnScreen::No,
        native_source: None,
        wire: "dsh",
        in_a_thread: super::session_facts::InAThread::Never,
        // Its history is read from the log of the folder it was made in (`tail_in`).
        in_another_folder: super::session_facts::InAnotherFolder::FiledByFolder,
        fork_at_a_message: false,
    },
    mcp_install: false,
    extension: None,
    hook_words: super::hook_words::HookWords { runs_hook_command: true, session_start: &["SessionStart"], session_start_event: Some("session-start"), ..super::hook_words::HookWords::NONE },
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    // The same fact seen from the other side: it starts no program, so the programs of the person's Library are left out of its Thread and the
    // Thread says so (`say_left_out`).
    refuses_programs: true,
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: None,
    // Named by dsh's own `--help` (`-V, --version`). The look at the agents asks for it, and compares it with the newest that the feed names (`update_feed`).
    version_args: Some(&["--version"]),
    // SEEN with a real dsh 0.2.2-rc.5 on 2026-12-08 (`dsh --profile sdk`, a new private HOME, no Cursio in the way, no model asked): the first start in a HOME answered `initialize` after 60.7 s at a load of 3.8, the second after 2.1 s and the third
    // after 1.0 s. Its own `initialize` took 46 to 50 s on a loaded Mac (real checks C211 and C212), and `dsh --profile acp` gave none in 150 s at a load of 34 to 39 with the swap full (C210). A minute is what a first start takes on a quiet Mac: it is
    // the count under which a Thread says that its first start is long (`first_start_words`), and the silence of a start is told after it and not at the 20 s that the others have.
    typical_start_secs: 60,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    // Its own `--help` names no flag for the model or how much it thinks (its screen is a profile): nothing is put on its line.
    terminal_picks: super::terminal_picks::TerminalPicks::NONE,
    forced_effort: None,
    // The plan's table (section 4) did not check dsh on Windows: nothing is written. Its npm line is shown there as it stands, as Grok's and pi's are (the card says nothing of Windows, and a PowerShell,
    // a `cmd` and a Git Bash all run `npm`).
    windows: super::windows::OnWindows::UNKNOWN,
    // Its screen cannot be started in the Thread's model or level (no flag), and has no mode over ACP. What a request that the screen made ran with is in the session's log
    // (`session_picks_dsh`).
    session_picks: super::session_picks::SessionPicks { record: Some(super::session_picks::Record::DshLog), mode: None },
    // It says what it has when it is asked (`session/list`) and has no list of what runs: a session of it runs while its own log is written to, which the
    // reader looks at again by the file's time (`file_clock`) whenever the window has the list that it said.
    running: Some(crate::sessions::Reader { way: crate::sessions::Way::Files, read: dsh_running }),
    mode_look: MODE_LOOK,
    // Its `session/list` says what sessions it has and not which run, and no command opens a second screen onto one that does (`screens.tsv` of build273).
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another dsh on it" },
    air: &[],
    // Its `session/new` answers the models, but the session it makes is a folder on disk at once (`src/asked.rs`, `src/sessions/no_turn_tests.rs`) and dsh can close a session and
    // not delete one: a read leaves ONE empty session in dsh's own history. That cost was taken on 19 November 2026 over a tab with no models until a Thread of dsh is open: the read is
    // made once for a home, where no list is known, and kept (`OneShotOnce`). Cursio's own list of Sessions leaves a session with no turn out (`dsh_session_has_no_turn`).
    model_list: super::model_list::ModelList::OneShotOnce {
        why: "its session/new writes a session folder at once and it can close a session but not delete one, so the read leaves one empty session in its own history; it is made once and its list kept, as chosen on 19 November 2026 over a tab with no models",
    },
    // The commands of dsh's own screen, but `/plan`, which the window's own command answers first (`chat_offer::said`). `compact` is here although the window leaves `/compact` to an agent that compacts.
    screen_only: &["compact", "feedback", "goal", "permission", "export"],
    sign_in_route: super::SignInRoute::InThread,
    // The first start in a new home answers `initialize` after 60.7 s on a quiet Mac (above), and 30 s ended every first Thread of a new person with a question about the protocol (b5659). 120 s is twice the longest time that was measured quiet:
    // it is a bound with room, as Hermes Agent's (`hermes.rs`), multiplied by the factor of a busy computer (`computer_load::start_factor`), and it goes on while dsh prints (`Engine::start_goes_on`).
    initialize_within_secs: Some(120),
    own_screen: super::own_screen::NOTHING_KNOWN,
    // None: none of the commands of dsh's own screen that were read ends it (`screen_only` above holds the five, and none of them leaves), so a dsh in a terminal is never let go of.
    exit_line: None,
    delivery: super::delivery::Delivery::FIRST_TURN_AND_HOOK,
    // The real `session/new` of dsh 0.1.5-rc.2 (2026-10-29) and real runs of the Thread's cells on 0.2.2-rc.5 (2026-12-07).
    tested_versions: Some(super::tested_versions::TestedVersions::between("0.1.5-rc.2", "0.2.2-rc.5")),
    // dsh runs nothing bare: its Thread is the profile `acp` and its screen the profile `tui` (`SCREEN_PROFILE`), a folder of its home that the person makes (`has_screen`).
    profile_forms: Some(super::profile_forms::ProfileForms { flag: "--profile", thread: "acp", screen: SCREEN_PROFILE, screen_command, has_screen }),
    restart_words: super::restart_words::DSH,
};

/// What kind each of dsh's modes is (`mode_look`), for the dsh that sends modes (the two rows of `mode_power`): `plan` plans, `agent` says nothing of asking.
const MODE_LOOK: super::mode_look::ModeLook = {
    use super::mode_look::ModeKind::*;
    super::mode_look::ModeLook { modes: &[("agent", Other), ("plan", Plan)], others: &[] }
};

/// dsh's reader of what runs now: what it said it had, and the clock of its log (`sessions::asked_clock`).
fn dsh_running(look: &crate::sessions::Look) -> crate::sessions::Reading {
    crate::sessions::asked_clock(crate::sessions::Product::Dsh, look)
}

/// The profile that is dsh's screen. dsh runs nothing bare (`dsh` alone ends with `error: --profile <name> is required`) and its own
/// help names `dsh --profile tui --resume <session>` as the screen's form. The profile is a folder of `profiles/` in dsh's home that the
/// person makes first (`dsh plugin --profile tui add <package>`): Cursio never makes it, and without it dsh has no screen to go to.
pub(crate) const SCREEN_PROFILE: &str = "tui";

/// What starts dsh's screen, in this one place: `Product::terminal` and `Product::resume` put what they add after it, and nothing types
/// the bare `dsh`.
pub(crate) fn screen_command() -> String {
    format!("dsh --profile {SCREEN_PROFILE}")
}

/// Whether the dsh whose home is `home` has the profile of its screen. A profile is a folder, as the five that dsh keeps for itself are.
pub(crate) fn has_screen_in(home: &Path) -> bool {
    home.join("profiles").join(SCREEN_PROFILE).is_dir()
}

/// How long `has_screen` keeps what it found. The head of a dsh Thread asks in every frame it is drawn, and one look is not free: measured
/// with a loop of `Instants` on the real way in a scratch home (2026-10-22), 24 µs with no profile and 25 µs with one, for the two variables
/// of the environment and the working folder that dsh's home is found from and the `stat` after them, so three questions in a frame were
/// 75 µs of syscalls. A person who has just made the profile cannot tell a second from none.
const SCREEN_KEPT: Duration = Duration::from_secs(1);

/// What dsh's home is found from: `DSH_HOME` and `HOME`. The working folder is not in it, though a `DSH_HOME` that is not absolute is
/// from there: a program that moves its working folder is not one whose answer matters for a second.
type HomeGiven = (Option<OsString>, Option<OsString>);

/// What the last look found, and for which home.
struct Seen {
    given: HomeGiven,
    at: Instant,
    screen: bool,
}

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

/// The answer kept in `slot` if it is for this `given` and younger than `SCREEN_KEPT` at `now`; else `look` is asked and what it says is
/// kept. Another home is another look, never the old answer. (`now` and `look` are given, so that a test needs neither a clock nor a disk.)
fn kept_or_look(slot: &mut Option<Seen>, given: HomeGiven, now: Instant, look: impl FnOnce() -> bool) -> bool {
    if let Some(seen) = slot.as_ref().filter(|seen| seen.given == given && now.saturating_duration_since(seen.at) < SCREEN_KEPT) {
        return seen.screen;
    }
    let screen = look();
    *slot = Some(Seen { given, at: now, screen });
    screen
}

/// Whether the dsh of this computer has its screen: `has_screen_in` for the home that dsh finds (`plugins::dsh::folder`), kept for
/// `SCREEN_KEPT`. A dsh on another computer cannot be looked into from here (see `Product::has_screen`). A test that says dsh's home for
/// itself (`TestHome`) skips what is kept, and never looks in the home of the person who runs it.
pub(crate) fn has_screen() -> bool {
    #[cfg(all(test, feature = "offscreen"))]
    if let Some(home) = HOME_IN_TEST.with(|home| home.borrow().clone()) {
        return has_screen_in(&home);
    }
    let given = (std::env::var_os("DSH_HOME"), crate::os_paths::home_var());
    let mut slot = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    kept_or_look(&mut slot, given, Instant::now(), || has_screen_in(&plugins::dsh::folder()))
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// The home that a test says dsh has, in the place of the one dsh finds (`TestHome`). It is the thread of the test's, so that no test
    /// reads the home of the person who runs it, nor the one that another test made.
    static HOME_IN_TEST: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// A home of dsh that a test makes for itself, with the five profiles of the Mac where the fault was found (`acp`, `desktop`, `headless`,
/// `multica`, `web`: none is a screen). While it lives `has_screen` looks in it, and never in the home of the person who runs the test;
/// it is taken away when it is dropped. A window test runs on one thread, so the home is for the thread.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) struct TestHome {
    dir: PathBuf,
}

#[cfg(all(test, feature = "offscreen"))]
impl TestHome {
    pub(crate) fn new(tag: &str) -> TestHome {
        static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("cursio-dsh-home-{tag}-{}-{made}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for name in ["acp", "desktop", "headless", "multica", "web"] {
            std::fs::create_dir_all(dir.join("profiles").join(name)).unwrap();
        }
        HOME_IN_TEST.with(|slot| *slot.borrow_mut() = Some(dir.clone()));
        TestHome { dir }
    }

    /// The person makes the profile (`dsh plugin --profile tui add <package>`): dsh has its screen from then on.
    pub(crate) fn make_the_screen(&self) {
        std::fs::create_dir_all(self.dir.join("profiles").join(SCREEN_PROFILE)).unwrap();
    }
}

#[cfg(all(test, feature = "offscreen"))]
impl Drop for TestHome {
    fn drop(&mut self) {
        HOME_IN_TEST.with(|slot| *slot.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// What the settings sheet says of dsh (`agent_sheet`): its folder holds sessions and a plugin list and no settings file that Cursio knows of,
/// so the page offers the folder and nothing is read.
const SHEET: SettingsSheet = SettingsSheet {
    door: tr_const!("dsh settings"),
    file: None,
    keys: &[],
    counted: &[],
    rules: &[],
    project_servers: &[],
};

pub struct DshAsked;

pub static ASKED: DshAsked = DshAsked;

impl super::VendorAskedStore for DshAsked {
    fn sessions(
        &self,
        roots: &[PathBuf],
        dir: &Path,
        reach: crate::sessions::Reach<'_>,
    ) -> Vec<crate::sessions::Past> {
        crate::asked::sessions_in(crate::sessions::Product::Dsh, dir, roots, reach)
    }

    fn has_content(&self, dir: &Path, who: &str, cwd: &Path, id: &str) -> bool {
        crate::asked::has_content(dir, who, cwd, id)
            || crate::acp::dsh_history::load(id, cwd).is_some_and(|h| !h.updates.is_empty())
    }

    /// dsh keeps each session as a log in its own folder (`session.v3.jsonl.zstd`), which the replay of a session that is gone back to reads whole (`acp::dsh_history`): the last exchanges of the
    /// same reading are the preview, so that a Thread that goes back to a session shows what was said in it while dsh is still starting. Whether a log is there is known when it is read.
    fn reads_tail(&self) -> bool {
        true
    }

    /// Without a folder the log is looked for where dsh keeps those of no folder.
    fn tail(&self, id: &str, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
        crate::acp::dsh_history::tail_rows(Path::new(""), id, exchanges)
    }

    fn tail_in(&self, cwd: &Path, id: &str, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
        crate::acp::dsh_history::tail_rows(cwd, id, exchanges)
    }
}

/// What dsh's router says, in lower case, when a message finds no key for the model's route: the first words of `no API key for provider route "deepseek-official"; store DEEPSEEK_API_KEY through the credentials
/// service ...`, which a real run of 2026-12-08 ended its first message with in a home that has none, on both routes. They are dsh's: no other agent of the table words a missing key so.
const NO_KEY_FOR_ROUTE: &str = "no api key for provider route";

impl VendorAcpQuirks for DshQuirks {
    fn local_history(&self, session: &str, cwd: &Path) -> Option<Vec<Value>> {
        crate::acp::dsh_history::load(session, cwd).map(|h| h.updates)
    }

    /// dsh can only go on from a session (`session/resume`) and tells none of it; the Thread tells it from the log, so the preview that was read from the same log stands until that replay is told.
    fn replays_local_history(&self) -> bool {
        true
    }

    /// A first message from a home that has no key is a sign-in that was never made (`NO_KEY_FOR_ROUTE`), and dsh says it in words alone: the error is the JSON-RPC internal error with no field that names a cause.
    fn says_signed_out(&self, said: &str) -> bool {
        said.to_lowercase().contains(NO_KEY_FOR_ROUTE)
    }

    /// Seen in row 20 of the first real sweep (2026-11-04): a command that dsh was running went on for 15 s after the Stop; and on the real wire of
    /// 2026-11-11, six times: a job that dsh's model ran in the background survives a Stop too (`stop_left_jobs`). Its `--help` says nothing of how to
    /// end a command, so this card has no note about where to end it (`stop_leaves_commands_note`): the line of the Stop says that the command may
    /// still be running, and what Cursio ended a moment later (`stop_ends_commands`) is said under it.
    fn stop_leaves_commands(&self) -> bool {
        true
    }

    /// Seen on the real wire of 2026-11-11 (six turns): dsh's model now often runs a command as a background job. `bash` with `run_in_background` is over
    /// as it starts the job (`completed`, `started background job bash-1`), and the model waits for it with `job_output` (`wait`), which stays open; the
    /// Stop ended that call (`Error: wait aborted`) and not the job, a 30 s loop that ran on to its end, while the Thread said `cancelled`. A job is open
    /// from the `bash` call that began it until the turn's calls show it over (`job_is_over`), and one open job is enough. The wait is often in a later
    /// turn than the start (the model starts the job and ends its turn, and the person asks it to wait): a job of an earlier turn, which `jobs_kept` held,
    /// is left too when this turn has a call open that waits for it or kills it.
    fn stop_left_jobs(&self, calls: &[StoppedCall<'_>], earlier: &[String]) -> bool {
        a_job_is_open(calls, earlier)
    }

    /// The jobs that this turn began and none of its calls shows over, with those that were kept before it and are not shown over either: a job that ended
    /// in a turn (its `job_output` said `[status: completed ...]`, its `job_kill` came back) is no longer one that a Stop can leave.
    fn jobs_kept(&self, calls: &[StoppedCall<'_>], earlier: &[String]) -> Vec<String> {
        jobs_open(calls, earlier)
    }

    /// Its Stop leaves the command and the job (`stop_leaves_commands`), so Cursio ends the shells that the turn started, a moment after the Stop (`engine/tree.rs`),
    /// as it does for Codex.
    fn stop_ends_commands(&self) -> bool {
        true
    }

    /// The words of dsh's router for a model that is only another spelling of a route the list already has, kept so that an old config still names it: its
    /// description begins `Same route as` (the model `deepseek-flash` of its `session/new`). The descriptions of its other routes say what each one is and
    /// never begin so.
    fn is_spelling_of_another(&self, description: &str) -> bool {
        description.trim_start().starts_with(SPELLING_NOTE)
    }

    /// dsh has a second way in beside `--profile acp`: `--profile sdk`, the runtime that its own programs are built on, which speaks JSON-RPC over its input and output (not ACP) and which this program
    /// bridges (`acp::dsh_sdk`). It is off until the person turns it on (`[agent_route]`, or the environment word that tests use): the line that the card gives is the ACP one.
    fn sdk_route(&self) -> Option<super::SdkRoute> {
        Some(super::SdkRoute { flag: "--profile", acp: "acp", sdk: "sdk" })
    }

    /// Where the answer to `initialize` says that a message that comes while its turn runs is taken into that turn: the bridge of the SDK route answers `initialize` itself and says it, since the server
    /// queues a second `session/prompt` at once and its running turn reads it at the next step. `dsh --profile acp` says no such thing, so the flag is true on the SDK route alone (`VendorSpec::send_now_on`).
    fn prompt_in_turn_flag(&self) -> Option<&'static str> {
        Some(crate::acp::dsh_sdk::PROMPT_WHILE_RUNNING)
    }

    /// The SDK route says in its answer to `initialize` that the agent begins turns of its own (`dsh_sdk::STARTS_OWN_TURNS`): the rounds of a goal that `/goal` set, the fire of a reminder, and a message that a turn
    /// ended before it read, which the server runs next by itself. The engine then follows such a turn as one of the Thread's, Working with its Stop, and not as rows with no sign of work. `dsh --profile acp` says
    /// nothing of it, so its turns stay as they were.
    fn starts_own_turns(&self, initialize: &serde_json::Value) -> bool {
        initialize.pointer(crate::acp::dsh_sdk::STARTS_OWN_TURNS).and_then(serde_json::Value::as_bool) == Some(true)
    }

    /// The server of dsh has no cancel for one helper and no way in for a word (the SDK route's header says so), but its model has a tool of its own that interrupts an agent (`interrupt_agent`), and a helper
    /// of dsh is one of the agents that the model made: the person asks in words and the model does it. Which tool it takes for a word to a helper that runs is the model's; it was not tried against the program.
    fn helper_asks(&self) -> super::HelperAsks {
        super::HelperAsks::BOTH
    }

    /// The two calls of dsh that are about its helpers and carry the bare name of the tool as their title (SEEN on the real wire of `traces/dsh/dsh_first.jsonl`: `wait_agent` with the input `{"timeout_ms": 120000}` and
    /// `list_agents` with `{}`, both of the kind `other`): the row said the name, as a call of a tool that nothing is known of is said, and the live line said it too. They are said in the words that the Thread has for
    /// the same things, `Waiting on subagents` as the line says of a turn that waits on helpers and a listing of agents (the list holds the lead and its helpers). A call of another name or of another kind is left as it came.
    fn reword_call(&self, call: &CallWords<'_>) -> Option<Reworded> {
        if call.kind != "other" {
            return None;
        }
        match call.title.trim() {
            WAIT_AGENT => Some(Reworded::titled(dsh_helpers::WAITING)),
            LIST_AGENTS => Some(Reworded::titled(dsh_helpers::LISTING)),
            _ => None,
        }
    }

    /// What dsh's ACP profile says of a helper is three answers and nothing else (SEEN on the real wire of `traces/dsh/dsh_first.jsonl`, and in dsh's own log of the same session, which records the helper's life that
    /// the wire leaves out): the call `subagent` is answered at once with `started subagent NAME` while the helper goes on apart, so the row of that call said Done at the launch and the window knew of no helper at all;
    /// `list_agents` says which agents run and which are inactive, and a `wait_agent` that did not time out says that one finished. The call that launched a helper is read as still at work, with the helper in the roster
    /// (`dsh_helpers::launched`), and a list or a wait that says a helper is over ends it (`dsh_helpers::heard`). A frame that is none of those is left as it came.
    fn helper_frame(&self, update: &Value, earlier: Option<Earlier<'_>>) -> Option<HelperFrame> {
        dsh_helpers::launched(update, earlier).or_else(|| dsh_helpers::heard(update, earlier))
    }

    /// The helper of dsh that runs apart ends with a notice that dsh gives its parent, which starts a turn of the parent's own (its log says so; the ACP profile says it in no frame that names the helper). Where no list or
    /// wait said the end, the roster keeps the helper at work through the turn that launched it and the turn after it and closes it at the end of that one, as stopped (`Engine::close_held_helpers`), so a helper that
    /// ended unseen is not a wheel that turns for ever and an agent that is never let go; a list that says it still runs keeps it for another turn.
    fn holds_helpers_by_turn(&self) -> bool {
        true
    }

    /// SEEN on a real run of dsh over ACP (2026-12-09, the flash route): the Stop that came seven seconds after a helper began, which ran `sleep 70`, ended the turn and not the helper; its report came 80 seconds later in the turn
    /// of the next message. The helper's row stays at work through the Stop (`Engine::close_held_helpers`).
    fn stop_leaves_helpers(&self) -> bool {
        true
    }

    /// Its server has no cancel for one helper, but its model has a tool of its own that interrupts an agent (`helper_asks`): the person asks in words, as the note says.
    fn stop_leaves_helpers_note(&self, count: usize) -> Option<String> {
        Some(if count == 1 { "The helper goes on. Ask dsh to end it.".to_string() } else { format!("{count} helpers go on. Ask dsh to end them.") })
    }

    /// What `wait_agent` gives back is the JSON object `{"timedOut":false}`, the one key and a bool (SEEN on the same wire), which a row showed as it came: a word of the tool's own bookkeeping, no sentence. It is said as
    /// what it means, that the wait ended because a helper finished or that it ran out of time with a helper still at work (`wait_result`). Only a result whose whole text is that object and nothing else is changed, so
    /// an answer that has other keys, a key of another type, or other words round it (a command that prints the same braces among other lines) is left as it came.
    fn result_without_marks(&self, update: &Value) -> Option<Value> {
        if text(update, "sessionUpdate")? != "tool_call_update" {
            return None;
        }
        let [block] = update.get("content")?.as_array()?.as_slice() else {
            return None;
        };
        let nested = block.get("content");
        let said = wait_result(nested.unwrap_or(block).get("text")?.as_str()?)?;
        let mut update = update.clone();
        let at = if nested.is_some() { "/content/0/content/text" } else { "/content/0/text" };
        *update.pointer_mut(at)? = Value::String(said.to_string());
        Some(update)
    }

    /// The answer of dsh's read tool is wrapped (SEEN on the real wire of `captures/dsh-0.0.1-read.jsonl`): the path and the kind of what was read in tags, then the lines of the file each after its number
    /// (`1: alpha`), a blank line and `(End of file - total 2 lines)`. The title of the call says the file, so the row keeps the lines of the file (`dsh_read`) and not the agent's own bookkeeping round them.
    fn read_result_without_numbers(&self, text: &str) -> Option<String> {
        dsh_read::lines_of_the_file(text)
    }
}

/// The names that dsh gives its two calls about helpers (`reword_call`).
const WAIT_AGENT: &str = "wait_agent";
const LIST_AGENTS: &str = "list_agents";

/// The sentence for what `wait_agent` gave back, where the whole text is a JSON object with the one key `timedOut` and a bool for it: `false` is a wait that ended because a helper finished, `true` one that ran out of time
/// with a helper still at work. `None` for any other text (not JSON, not an object, more keys, no `timedOut`, one that is not a bool).
fn wait_result(words: &str) -> Option<&'static str> {
    let object: Value = serde_json::from_str(words.trim()).ok()?;
    let timed_out = object.as_object().filter(|object| object.len() == 1)?.get("timedOut")?.as_bool()?;
    Some(if timed_out { "Timed out, a subagent is still at work" } else { dsh_helpers::WAIT_ENDED })
}

/// The permission presets that dsh's SDK takes by `/permission <name>`, each as its name, the title that a Thread's control shows and what it means: the two that the table of its permission-presets package
/// has by default (read from its published page on 2026-12-06; nothing was run). `auto`, which exists only while an integration is loaded, and `custom`, the label of what matches no preset, are never
/// ones to pick and are not here. A deployment can configure others and the wire has no list of them, so a preset that dsh says it is in and that is not here is shown as it is named
/// (`acp::dsh_sdk`): this list is what a Thread offers, not what dsh has. The words are the card's own and say only what the two knobs of a preset do: under `workspace-write` a file changes inside the
/// project's folder and an operation that the approval policy holds back asks the person, and under `danger-full-access` the file sandbox is off and the policy asks nothing.
pub(crate) const SDK_PRESETS: [(&str, &str, &str); 2] = [
    ("workspace-write", "Workspace write", "Changes files inside the project folder only; asks you when an operation needs approval"),
    ("danger-full-access", "Full access", "Files are not restricted and nothing asks you first"),
];

/// How the description of a model that is a second spelling of another begins (`is_spelling_of_another`).
const SPELLING_NOTE: &str = "Same route as";

/// How dsh's `bash` begins its result when the command was run in the background: `started background job bash-1`.
const JOB_STARTED: &str = "started background job ";

/// The longest id that a job is told by: dsh's are `bash-12`. A longer word after the start words is no id, so that the ids that are kept from one turn to the next
/// (`jobs_kept`) are a few bytes each whatever a result says.
const MOST_ID: usize = 64;

/// The id of the job that a call began: a call that was given `run_in_background` and says in its result that the job started. Both are needed, for a
/// command that only prints those words (`echo started background job x`, `rg` over a file that holds them) is no job. The call's title is not read: that
/// of a command is its first line (`StoppedCall::title`).
fn job_started_by<'a>(call: &StoppedCall<'a>) -> Option<&'a str> {
    if call.input.and_then(|input| input.get("run_in_background")).and_then(Value::as_bool) != Some(true) {
        return None;
    }
    call.results.iter().copied().find_map(|text| {
        let rest = text.trim_start().strip_prefix(JOB_STARTED)?;
        let end = rest.find(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '-' | '_'))).unwrap_or(rest.len());
        Some(&rest[..end]).filter(|id| !id.is_empty() && id.len() <= MOST_ID)
    })
}

/// The id of the job that a call is waiting for or ending right now: a `job_output` or a `job_kill` that has not come back (a call that has says what became of the
/// job, which `job_is_over` reads), as its input names the job.
fn job_waited_on<'a>(call: &StoppedCall<'a>) -> Option<&'a str> {
    if !call.results.is_empty() || !matches!(call.title.split_whitespace().next(), Some("job_output" | "job_kill")) {
        return None;
    }
    call.input.and_then(|input| input.get("job_id")).and_then(Value::as_str).map(str::trim).filter(|id| !id.is_empty())
}

/// Whether a word that says how a job stands says that it is over: anything but `running`, as `completed`, `killed` or `failed` (a trailing comma or
/// bracket is not part of the word).
fn is_over(status: &str) -> bool {
    let word = status.trim_matches(|ch: char| !ch.is_alphanumeric());
    !word.is_empty() && !word.eq_ignore_ascii_case("running")
}

/// How the job stands at the end of what `job_output` gave back: `[status: completed, exit code: 0]` after the job's own output, `[status: running]` while it
/// goes on. The last such mark counts, for the output may print the words itself.
fn status_in_output(text: &str) -> Option<&str> {
    const MARK: &str = "[status: ";
    let rest = &text[text.rfind(MARK)? + MARK.len()..];
    rest.split(|ch: char| matches!(ch, ',' | ']') || ch.is_whitespace()).next().filter(|word| !word.is_empty())
}

/// How job `id` stands in what `job_list` gave back: one line for each job, `bash-1 [bash] completed — sleep 4; echo finished-ok`. The id must end where
/// the line says it does, so that `bash-1` is not `bash-10`.
fn status_in_list<'a>(text: &'a str, id: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix(id).filter(|rest| rest.starts_with(char::is_whitespace))?;
        let (_, after_kind) = rest.trim_start().strip_prefix('[')?.split_once(']')?;
        after_kind.split_whitespace().next()
    })
}

/// Whether a call came back with a result that is no error: dsh words an error as `Error: ...` (`Error: wait aborted`, `Error: tool call aborted`), and a call
/// that has not come back has no result.
fn answered(call: &StoppedCall<'_>) -> bool {
    !call.results.is_empty() && !call.results.iter().any(|text| text.trim_start().starts_with("Error"))
}

/// Whether the calls of the turn show job `id` over: a `job_kill` of it that was answered, a `job_output` of it that ends in a status that is not `running`, or a
/// `job_list` that lists it with one. The calls are in no order, and need not be: a job's id is its own, and nothing that ended it can come before it began.
fn job_is_over(calls: &[StoppedCall<'_>], id: &str) -> bool {
    calls.iter().any(|call| {
        let about_it = call.input.and_then(|input| input.get("job_id")).and_then(Value::as_str).map(str::trim) == Some(id);
        match call.title.split_whitespace().next() {
            Some("job_kill") => about_it && answered(call),
            Some("job_output") => about_it && call.results.iter().any(|text| status_in_output(text).is_some_and(is_over)),
            Some("job_list") => call.results.iter().any(|text| status_in_list(text, id).is_some_and(is_over)),
            _ => false,
        }
    })
}

/// Whether the turn began a job that its calls do not show over, or has a call open that waits for or ends a job that an earlier turn began (`earlier`, what
/// `jobs_kept` said then) and that its calls do not show over either. The calls of a turn are let go as the next begins, so a job of an earlier turn is known by its
/// id alone, and it counts only where this turn has a call open for it: a job that the turn does nothing about ran on before the Stop and goes on after it, and the
/// Stop did not meet it.
fn a_job_is_open(calls: &[StoppedCall<'_>], earlier: &[String]) -> bool {
    calls.iter().filter_map(job_started_by).any(|id| !job_is_over(calls, id))
        || calls.iter().filter_map(job_waited_on).any(|id| earlier.iter().any(|kept| kept == id) && !job_is_over(calls, id))
}

/// The jobs that go on after the calls of a turn: those that `earlier` held and those that it began, none of which its calls show over, each once, the older first.
/// The calls are in no order, so the jobs that the turn began are put in the order of the numbers in their ids (`bash-9` before `bash-10`), which is how dsh gave them.
fn jobs_open(calls: &[StoppedCall<'_>], earlier: &[String]) -> Vec<String> {
    let mut began: Vec<&str> = calls.iter().filter_map(job_started_by).collect();
    began.sort_by_key(|id| (id.len(), *id));
    let mut open: Vec<String> = Vec::new();
    for id in earlier.iter().map(String::as_str).chain(began) {
        if !job_is_over(calls, id) && !open.iter().any(|known| known == id) {
            open.push(id.to_string());
        }
    }
    open
}

impl VendorHooks for DshHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        dsh(report)
    }

    fn folder(&self) -> PathBuf {
        plugins::dsh::folder()
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        dsh_hooked_in(folder)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        dsh_command_in(folder, verb, dry)
    }

    fn session_start_reply(&self, _report: &Value, hint: &str) -> Option<String> {
        Some(hint.to_string())
    }
}

/// What Cursio's plugin for dsh tells (`extensions/dsh.mjs`, which `cursio hooks install dsh` puts in dsh's home). dsh
/// has no hook that runs a command, so the plugin listens where its agent loop says what it does and runs
/// `cursio hook dsh` with one of these on standard input, in the order they happened. `event` says which:
///
/// - `session-start` (`source`): a session began or was taken up again.
/// - `running`: a turn began (dsh's `agent/status`); `prompt` (`prompt`): what the user asked it (`agent/pre-step`).
/// - `tool` (`tool_name`, `tool_input`): a step is done (`tools/result`).
/// - `waiting` (`kind`: `approval` or `question`, `tool_name`, `message`): it stopped for the user (`approval/request`,
///   `user-questions/request`); `resumed`: the user answered.
/// - `done` (`message`: what it answered): the turn is over. `error` (`message`): it is over because of an error
///   (`agent/error`).
///
/// And `session_id` with all that the agent itself does, which is what `dsh --resume` is given.
pub fn dsh(report: &Value) -> Verdict {
    let working = |task: Option<String>, activity: Option<String>| {
        Verdict::Say(Told { state: Some(AgentState::Working), task, activity, ..Told::default() })
    };
    let said = |key: &str| text(report, key).map(str::to_string);
    match text(report, "event") {
        Some("session-start") => match text(report, "source") {
            Some("startup" | "resume" | "clear") | None => Verdict::Clear,
            Some(_) => Verdict::Nothing,
        },
        Some("running" | "resumed") => working(None, None),
        Some("prompt") => working(said("prompt"), None),
        Some("tool") => {
            let input = report.get("tool_input").unwrap_or(&Value::Null);
            working(None, text(report, "tool_name").and_then(|tool| other_step(tool, input)))
        }
        Some("waiting") => Verdict::state(
            AgentState::Waiting,
            said("message").or_else(|| match (text(report, "kind"), text(report, "tool_name")) {
                (Some("question"), _) => Some("Has a question".to_string()),
                (_, Some(tool)) => Some(format!("Wants to use {tool}")),
                // Nothing is known of what it waits for: `Needs you` says it.
                _ => None,
            }),
        ),
        Some("done") => Verdict::state(AgentState::Done, said("message")),
        Some("error") => Verdict::state(AgentState::Error, said("message")),
        _ => Verdict::Nothing,
    }
}

/// How dsh stands with Cursio's plugin, and the file that names it: two things are in its home, the plugin and the
/// block in `cordis.patch.yml` that names it, and one of the two is `Partly`.
pub(crate) fn dsh_hooked_in(folder: &Path) -> (Hooked, String) {
    let (patch, plugin) = (folder.join(plugins::dsh::PATCH_FILE), folder.join(plugins::dsh::PLUGIN_FILE));
    let place = shown(&patch);
    if !folder.exists() {
        return (Hooked::NotHere, place);
    }
    let (patch_text, plugin_text) = match (read_for_status(&patch), read_for_status(&plugin)) {
        (Ok(patch_text), Ok(plugin_text)) => (patch_text, plugin_text),
        (Err(problem), _) | (_, Err(problem)) => return (Hooked::Unreadable(problem), place),
    };
    let named = match plugins::dsh::has(patch_text.as_deref()) {
        Ok(named) => named,
        Err(problem) => return (Hooked::Unreadable(format!("{place} {problem}")), place),
    };
    let state = match plugin_text.as_deref().map(plugins::dsh::whose) {
        None if !named => Hooked::No,
        None => Hooked::Partly(1, 2),
        Some(plugins::Mine::Not) => Hooked::Unreadable(format!("{} is somebody else's file, not Cursio's", shown(&plugin))),
        Some(plugins::Mine::Edited) => Hooked::Unreadable(plugins::edited_words(&shown(&plugin))),
        Some(_) if !named => Hooked::Partly(1, 2),
        Some(plugins::Mine::Current) => Hooked::Yes,
        Some(plugins::Mine::Older) => Hooked::Old,
    };
    (state, place)
}

/// What the verb comes to for dsh, whose home is `folder`.
pub(crate) fn dsh_command_in(folder: &Path, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    let (patch, plugin) = (folder.join(plugins::dsh::PATCH_FILE), folder.join(plugins::dsh::PLUGIN_FILE));
    match verb {
        "status" => {
            let (state, place) = dsh_hooked_in(folder);
            let said = match state {
                Hooked::NotHere | Hooked::No => format!("no plugin in {place}"),
                Hooked::Yes => format!("installed in {place}, and the plugin is {}", shown(&plugin)),
                Hooked::Old => format!(
                    "{place} names an older Cursio's plugin ({}); `cursio hooks install dsh` brings it up to date",
                    shown(&plugin)
                ),
                Hooked::Partly(..) | Hooked::Untrusted(_) => format!(
                    "only half of it is there (the block in {place}, and the plugin file {}); `cursio hooks install dsh` puts the rest",
                    shown(&plugin)
                ),
                Hooked::Unreadable(problem) => return (Vec::new(), Some(problem)),
            };
            (vec![said], None)
        }
        "install" => dsh_install(&patch, &plugin, dry),
        _ => dsh_uninstall(&patch, &plugin, dry),
    }
}

/// The plugin goes in first, so that the patch file never names a file that is not there (dsh does not start with a
/// plugin it cannot load), and nothing is written at all when the patch file cannot be added to.
/// The copy that stays beside the patch file is the file as the person had it before Cursio first changed it (`change_keeping_first`), through the uninstall and the install after it.
pub(crate) fn dsh_install(patch: &Path, plugin: &Path, dry: bool) -> (Vec<String>, Option<String>) {
    // The two files are in one folder, and its turn is kept from the first to the last: an uninstall that came between the two steps
    // took the plugin away, and the block that followed it then named a plugin that is not there.
    let _turn = crate::install::hold(patch);
    // The patch file is met as the real change will meet it, a link to nowhere and a file made read only included: the plugin goes in only
    // when the block can follow it.
    if let Err(problem) = change_keeping_first(patch, true, plugins::dsh::add) {
        return (Vec::new(), Some(problem));
    }
    let plugin_done = change_keeping_first(plugin, dry, |text| match text.map(plugins::dsh::whose) {
        Some(plugins::Mine::Not) => {
            Err("is somebody else's file, not Cursio's; it is left as it is (move it away, and Cursio puts its own)".into())
        }
        Some(plugins::Mine::Edited) => Err(plugins::EDITED.into()),
        Some(plugins::Mine::Current) => Ok(None),
        _ => Ok(Some(plugins::dsh::PLUGIN.to_string())),
    });
    let plugin_done = match plugin_done {
        Ok(done) => done,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let patch_done = match change_keeping_first(patch, dry, plugins::dsh::add) {
        Ok(done) => done,
        Err(problem) => {
            // The check above could not know that the patch file would not take the block (another program holds it, and Windows does not let
            // it be replaced): the plugin that this install has just made goes again, so that a refused install leaves the files as they were.
            if matches!(plugin_done, crate::install::Done::Wrote(crate::install::Wrote::Changed { backup: None })) {
                let _ = std::fs::remove_file(plugin);
            }
            return (Vec::new(), Some(problem));
        }
    };
    let mut lines = vec![
        plugin_done.says(plugin, "put Cursio's plugin in", "has Cursio's plugin already"),
        patch_done.says(patch, "added Cursio's plugin to", "already names Cursio's plugin"),
    ];
    let unchanged = plugin_done.nothing() && patch_done.nothing();
    if !dry && !unchanged {
        lines.push("(a dsh that is running reads its patches when it starts: it counts from its next start)".to_string());
    }
    (lines, None)
}

/// The block goes out of the patch file first, so that it never names a plugin that is gone. A plugin file that is
/// not Cursio's is left where it is.
pub(crate) fn dsh_uninstall(patch: &Path, plugin: &Path, dry: bool) -> (Vec<String>, Option<String>) {
    // The turn of the folder from the block to the plugin, as in `dsh_install`: the plugin is removed with no turn of its own.
    let _turn = crate::install::hold(patch);
    let unpatched = match dsh_unpatch(patch, dry) {
        Ok(said) => said,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let unplugged = match read_for_status(plugin) {
        Err(problem) => return (vec![unpatched], Some(problem)),
        Ok(None) => format!("{} has none of Cursio's plugin: no file", shown(plugin)),
        Ok(Some(text)) if !plugins::dsh::plugin_is_ours(&text) => {
            format!("{} is somebody else's file, not Cursio's; it is left as it is", shown(plugin))
        }
        Ok(Some(text)) if plugins::dsh::whose(&text) == plugins::Mine::Edited => plugins::edited_words(&shown(plugin)),
        Ok(Some(_)) if dry => format!("would remove {} (nothing was removed)", shown(plugin)),
        Ok(Some(_)) => match std::fs::remove_file(plugin) {
            Ok(()) => format!("took Cursio's plugin out of {}: the file is gone", shown(plugin)),
            Err(error) => return (vec![unpatched], Some(crate::io_words::cannot("remove", plugin.display(), &error))),
        },
    };
    (vec![unpatched, unplugged], None)
}

/// Takes Cursio's block out of the patch file. A file that has nothing else in it was Cursio's to make, and is removed
/// (as it was, it is kept beside, unless a copy from before is there: that one is the person's file as it was before Cursio's first change, and it stays, b4894); a link is not removed,
/// but left a list of nothing, which dsh starts with and an empty file it does not.
fn dsh_unpatch(patch: &Path, dry: bool) -> Result<String, String> {
    let is_link = std::fs::symlink_metadata(patch).is_ok_and(|metadata| metadata.file_type().is_symlink());
    let before = read_for_status(patch)?;
    let after = plugins::dsh::remove(before.as_deref()).map_err(|problem| format!("{} {problem}", patch.display()))?;
    if !is_link && after.as_deref().is_some_and(|after| after.trim().is_empty()) {
        if dry {
            return Ok(format!(
                "would take Cursio's plugin out of {}: nothing else is in it, so the file would go (nothing was removed)",
                shown(patch)
            ));
        }
        let backup = backup_path(patch);
        // A copy that is there is the one of the FIRST change: the file as the person had it before Cursio touched it (`change_keeping_first` keeps it in the other changes too). The file that goes now
        // holds Cursio's block and nothing else, so the copy stays and is not replaced by it (b4894). Where there is none, the file as it is now is kept whole and on the disk before it is removed
        // (`atomic_file::keep_copy`), so that the removal can never take the only whole copy of the person's file.
        let earlier_copy = backup.is_file();
        let removed = if earlier_copy {
            std::fs::remove_file(patch)
        } else {
            std::fs::read(patch).and_then(|bytes| crate::atomic_file::keep_copy(patch, &backup, &bytes)).and_then(|()| std::fs::remove_file(patch))
        };
        removed.map_err(|error| crate::io_words::cannot("remove", patch.display(), &error))?;
        let kept = if earlier_copy { "the copy from before Cursio's first change is kept in" } else { "as it was, it is kept in" };
        return Ok(format!("took Cursio's plugin out of {}: nothing else was in it, so the file is gone ({kept} {})", shown(patch), shown(&backup)));
    }
    let done = change_keeping_first(patch, dry, |text| {
        plugins::dsh::remove(text).map(|after| after.map(|after| if after.trim().is_empty() { "[]\n".to_string() } else { after }))
    })?;
    Ok(done.says(patch, "took Cursio's plugin out of", "has none of Cursio's plugin"))
}

// ---- what dsh keeps ----------------------------------------------------------------------------------

/// A string as one safe path segment, the way dsh writes one: letters, digits and `.`, `_`, `-` as they are, and every
/// other UTF-16 unit (the `~` too) as `~` and four capital hex digits. A segment that is `.` or `..` is written out.
pub(crate) fn dsh_segment(raw: &str) -> String {
    match raw {
        "." => return "~002E".to_string(),
        ".." => return "~002E~002E".to_string(),
        _ => {}
    }
    raw.encode_utf16()
        .map(|unit| match u8::try_from(unit) {
            Ok(byte) if byte != b'~' && (byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')) => {
                char::from(byte).to_string()
            }
            _ => format!("~{unit:04X}"),
        })
        .collect()
}

/// The name of the folder dsh keeps a project's sessions in: the path with each run of `/`, `\` and `:` as one `-`, the
/// other characters as a segment has them, no `-` at the start, at most 251 characters, between two `--`.
pub(crate) fn dsh_project_key(cwd: &str) -> String {
    let mut readable = String::new();
    let mut separator = false;
    for unit in cwd.encode_utf16() {
        match u8::try_from(unit) {
            Ok(b'/' | b'\\' | b':') => {
                if !separator {
                    readable.push('-');
                }
                separator = true;
            }
            Ok(byte) if byte != b'~' && (byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')) => {
                readable.push(char::from(byte));
                separator = false;
            }
            _ => {
                readable.push_str(&format!("~{unit:04X}"));
                separator = false;
            }
        }
    }
    let readable = readable.trim_start_matches('-');
    format!("--{}--", if readable.is_empty() { "root" } else { &readable[..readable.len().min(251)] })
}

/// Where dsh keeps its sessions: `sessions` in its home (`DSH_HOME`, or `~/.dsh`).
pub(crate) fn dsh_sessions() -> PathBuf {
    crate::plugins::dsh::folder().join("sessions")
}

/// Stateful per-file line folder for `dsh` session logs (`.jsonl.zstd` / `.jsonl`).
#[derive(Clone, Default)]
pub struct DshFold {
    usage: crate::sessions::Usage,
    has_usage: bool,
    current_model: Option<String>,
    models: Vec<crate::sessions::ByModel>,
    last_said: Option<String>,
    cost_nanos: u64,
}

impl DshFold {
    pub fn line(&mut self, text: &str) {
        let trimmed = text.trim();
        if !trimmed.starts_with('{') {
            return;
        }
        let Ok(line) = serde_json::from_str::<Value>(trimmed) else {
            return;
        };
        let kind = line
            .get("event")
            .and_then(Value::as_str)
            .or_else(|| line.get("type").and_then(Value::as_str))
            .unwrap_or_default();
        let data = line.get("data").unwrap_or(&line);

        if let Some(model) = data
            .get("header")
            .and_then(|h| h.get("config"))
            .and_then(|c| c.get("model"))
            .and_then(Value::as_str)
            .or_else(|| data.get("model").and_then(Value::as_str))
            .or_else(|| data.get("message").and_then(|m| m.get("model")).and_then(Value::as_str))
            .or_else(|| line.get("model").and_then(Value::as_str))
            .map(str::trim)
            .filter(|m| !m.is_empty())
        {
            self.current_model = Some(model.to_string());
        }

        if matches!(kind, "assistant/message" | "assistant" | "message") {
            let msg = data.get("message").unwrap_or(data);
            if let Some(text) = extract_assistant_text(msg) {
                self.last_said = Some(text);
            }
        }

        let usage_obj = data
            .get("usage")
            .or_else(|| data.get("message").and_then(|m| m.get("usage")))
            .or_else(|| line.get("usage"))
            .or_else(|| matches!(kind, "usage" | "response/usage" | "turn/usage" | "step/usage").then_some(data));
        if let Some(u) = usage_obj
            && let Some((used, cost)) = parse_dsh_usage(u)
        {
            if used.total() > 0 || used.cached > 0 {
                self.usage.add(used);
                self.has_usage = true;
                let model = self.current_model.clone();
                match self.models.iter_mut().find(|p| p.model == model) {
                    Some(part) => part.usage.add(used),
                    None => self.models.push(crate::sessions::ByModel { model, usage: used }),
                }
            }
            self.cost_nanos = self.cost_nanos.saturating_add(cost);
        }
    }

    pub fn snapshot(
        &self,
    ) -> (
        Option<crate::sessions::Usage>,
        Vec<crate::sessions::ByModel>,
        Option<String>,
        u64,
    ) {
        (
            self.has_usage.then_some(self.usage),
            self.models.clone(),
            self.last_said.clone(),
            self.cost_nanos,
        )
    }
}

fn extract_assistant_text(msg: &Value) -> Option<String> {
    match msg.get("content") {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Some(Value::Array(parts)) => {
            let joined: Vec<&str> = parts
                .iter()
                .filter(|p| p.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            (!joined.is_empty()).then(|| joined.join(" "))
        }
        _ => None,
    }
}

fn parse_dsh_usage(u: &Value) -> Option<(crate::sessions::Usage, u64)> {
    if !u.is_object() {
        return None;
    }
    let num = |k: &str| u.get(k).and_then(Value::as_u64);
    let cached = num("cache_read_input_tokens")
        .or_else(|| num("cached_input_tokens"))
        .or_else(|| num("prompt_cache_hit_tokens"))
        .or_else(|| num("cache_read_tokens"))
        .or_else(|| num("cacheRead"))
        .or_else(|| num("cached"))
        .unwrap_or(0);
    let cache_write = num("cache_creation_input_tokens")
        .or_else(|| num("cache_write_tokens"))
        .or_else(|| num("prompt_cache_miss_tokens"))
        .or_else(|| num("cacheWrite"))
        .unwrap_or(0);
    // What the usage says it WROTE to the cache, as the fields that say so: a miss (`prompt_cache_miss_tokens`) is only input that was not
    // in the cache, and is priced as input.
    let wrote = num("cache_creation_input_tokens").or_else(|| num("cache_write_tokens")).or_else(|| num("cacheWrite")).unwrap_or(0);
    let out = num("output_tokens")
        .or_else(|| num("outputTokens"))
        .or_else(|| num("completion_tokens"))
        .or_else(|| num("completionTokens"))
        .or_else(|| num("output"))
        .unwrap_or(0);
    let fresh = if let Some(inp) = num("input_tokens").or_else(|| num("inputTokens")).or_else(|| num("input")) {
        inp.saturating_add(cache_write)
    } else if let Some(prompt) = num("prompt_tokens").or_else(|| num("promptTokens")) {
        prompt.saturating_sub(cached).saturating_add(cache_write)
    } else if let Some(total) = num("used").or_else(|| num("total_tokens")).or_else(|| num("totalTokens")) {
        total.saturating_sub(out).saturating_sub(cached)
    } else {
        0
    };
    let cost_usd = u
        .get("cost")
        .and_then(|c| {
            c.as_f64()
                .or_else(|| c.get("total").and_then(Value::as_f64))
                .or_else(|| c.get("amount").and_then(Value::as_f64))
        })
        .or_else(|| u.get("cost_usd").and_then(Value::as_f64))
        .filter(|v| v.is_finite() && *v > 0.0);
    let cost_nanos = cost_usd.map(|v| (v * 1_000_000_000.0).round() as u64).unwrap_or(0);
    if fresh == 0 && out == 0 && cached == 0 && cost_nanos == 0 {
        return None;
    }
    // One count and no word of how long: a write of five minutes, as omp's is (`vendors::omp`), and never more than `fresh`, of which it is a part.
    let wrote_5m = wrote.min(fresh);
    Some((crate::sessions::Usage { fresh, out, cached, wrote_5m, ..Default::default() }, cost_nanos))
}

/// The largest log, in bytes on disk, that the readers of a log take: the picks of the Thread's model and level (`session_picks_dsh`), the head that names a
/// session in the list (`dsh_head_info`), the digest of what a session used (`sessions::digest_file_from`) and the replay of a session that is opened
/// (`crate::acp::dsh_history::load_file`). A log is held whole to be decoded, so each looks at the file first and lets go of one over this, as of a log that cannot be decoded. What a
/// log may decode to is `crate::acp::dsh_history::MOST_TEXT`, which every reader of a dsh log shares.
pub const MOST_LOG: u64 = 32 << 20;

/// Scans `sessions_dir` (`<dsh_home>/sessions`) for `dsh` sessions belonging to `roots`.
pub(crate) fn dsh_past_sessions(
    roots: &[PathBuf],
    sessions_dir: &Path,
    now: std::time::SystemTime,
) -> Vec<crate::sessions::Past> {
    if !sessions_dir.is_dir() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut seen_files = std::collections::HashSet::new();
    for root in roots {
        let cwd_str = root.to_string_lossy();
        let key = if cwd_str.is_empty() {
            "_no-cwd".to_string()
        } else {
            dsh_project_key(&cwd_str)
        };
        let project_dir = sessions_dir.join(key);
        let Ok(entries) = std::fs::read_dir(&project_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let entry_path = entry.path();
            let Some(file_path) = best_dsh_session_file(&entry_path) else {
                continue;
            };
            if !seen_files.insert(file_path.clone()) {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&file_path) else {
                continue;
            };
            let at = meta.modified().unwrap_or(now);
            let fallback_id = entry_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("dsh-session")
                .to_string();
            let (id, title, no_turn) = dsh_head_info(&file_path, &fallback_id);
            // A log with its header and nothing that a person said is a session that nothing was said in: `session/new` writes it at once (the
            // canary of 2026-10-29), and a row that is called `dsh session` for want of a title is clutter in `cursio sessions` and in Spend
            // (fix130, g5). The file stays where it is: it is a person's, and it is only not listed.
            if no_turn {
                continue;
            }
            out.push(crate::sessions::Past {
                product: crate::sessions::Product::Dsh,
                id,
                title,
                cwd: root.clone(),
                at,
                file: Some(file_path),
                archived: false,
                named: false,
            });
        }
    }
    out
}

fn best_dsh_session_file(entry: &Path) -> Option<PathBuf> {
    if entry.is_file() {
        let name = entry.file_name()?.to_str()?;
        if name.ends_with(".jsonl.zstd") || name.ends_with(".jsonl.zst") || name.ends_with(".jsonl") {
            return Some(entry.to_path_buf());
        }
        return None;
    }
    let dir = std::fs::read_dir(entry).ok()?;
    let mut best: Option<(u8, PathBuf)> = None;
    for item in dir.flatten() {
        let path = item.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let rank = if name.ends_with(".jsonl.zstd") {
            3
        } else if name.ends_with(".jsonl.zst") {
            2
        } else if name.ends_with(".jsonl") {
            1
        } else {
            continue;
        };
        if best.as_ref().is_none_or(|(r, _)| rank >= *r) {
            best = Some((rank, path));
        }
    }
    best.map(|(_, p)| p)
}

/// The id and the title that the first lines of a log say, and whether nothing was said in it (`dsh_log_has_no_turn`; a log that cannot be read
/// is not said to be that, and is kept as it was). A log whose file is over `MOST_LOG`, or whose text is over `dsh_history::MOST_TEXT`, is read as one that cannot be: the
/// list holds no more than a session's text for it, the file is looked at (`stat`) before it is read and a big one is not, and the row is there, with the name of its folder
/// for an id and `dsh session` for a title.
fn dsh_head_info(path: &Path, fallback_id: &str) -> (String, String, bool) {
    let mut id = fallback_id.to_string();
    let mut title = String::from("dsh session");
    let Some(bytes) = std::fs::metadata(path).ok().filter(|meta| meta.len() <= MOST_LOG).and_then(|_| std::fs::read(path).ok()) else {
        return (id, title, false);
    };
    let Some(decoded) = crate::acp::dsh_history::decode_bytes_within(&bytes, crate::acp::dsh_history::MOST_TEXT) else {
        return (id, title, false);
    };
    for line in decoded.lines().take(64) {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if v.get("type").and_then(Value::as_str) == Some("session")
            && let Some(sid) = v.get("id").and_then(Value::as_str).filter(|s| !s.is_empty())
        {
            id = sid.to_string();
        }
        let kind = v
            .get("event")
            .and_then(Value::as_str)
            .or_else(|| v.get("type").and_then(Value::as_str));
        let data = v.get("data").unwrap_or(&v);
        if kind == Some("session/title")
            && let Some(t) = data.get("title").and_then(Value::as_str).filter(|s| !s.trim().is_empty())
        {
            title = t.trim().to_string();
            break;
        }
        if kind == Some("user/message") {
            let is_plugin = data
                .get("source")
                .and_then(|s| s.get("kind"))
                .and_then(Value::as_str)
                .is_some_and(|k| k != "user");
            if !is_plugin
                && let Some(content) = data.get("content")
                && let Some(asked) = crate::sessions::asked(content)
            {
                title = asked;
            }
        }
    }
    (id, title, dsh_log_has_no_turn(&decoded))
}

/// How many records of a log `dsh_log_has_no_turn` looks at: a log of more than that is no header with a few records after it, whatever they are.
const HEADER_LOG_AT_MOST: usize = 200;

/// Whether a decoded log is one that nothing was said in: it has its `session` header, no `user/message` that a person wrote, and nothing that the reader which
/// goes back into a session (`dsh_history::parse_jsonl`) would show. A `user/message` of a plugin (its source is not the user's: dsh's plugins put their context
/// into the log that way) is no turn. The kind of a record is its `event`, else its `type`, as `dsh_head_info` reads it. `session/new` writes such a log at once,
/// and dsh's own list has the session with no title and no time (the canary of 2026-10-29; fix130, g5). A text with no header, or that is not lines of JSON, is
/// not said to be that: it may be a person's session in a shape that is not known here, and a session is never taken for empty on a guess. A real session
/// ends the look at its first turn, so what this costs is the head of a log and no more.
pub(crate) fn dsh_log_has_no_turn(text: &str) -> bool {
    let mut header = false;
    for (at, record) in text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()).enumerate() {
        if at >= HEADER_LOG_AT_MOST {
            return false;
        }
        let kind = record.get("event").and_then(Value::as_str).or_else(|| record.get("type").and_then(Value::as_str));
        header |= kind == Some("session");
        if kind == Some("user/message") {
            let data = record.get("data").unwrap_or(&record);
            let source = data.get("source").or_else(|| data.pointer("/message/source")).and_then(|source| source.get("kind")).and_then(Value::as_str);
            if source.is_none_or(|source| source == "user") {
                return false;
            }
        }
    }
    header && crate::acp::dsh_history::parse_jsonl(text, 1).is_some_and(|history| history.updates.is_empty())
}

/// The largest log, in bytes on disk, that `dsh_session_has_no_turn` looks into. A log that nothing was said in is its header, a few hundred bytes; a bigger one
/// is not read at all, so asking about a project with many long sessions costs a `stat` for each and no more.
const EMPTY_LOG_AT_MOST: u64 = 64 * 1024;

/// Whether the log of dsh's session `id` in `cwd`, kept under `sessions`, is one that nothing was said in (`dsh_log_has_no_turn`). A session whose log is not
/// there, is big, or cannot be read is not said to be that, and neither is one whose text is over `dsh_history::MOST_TEXT` (a log of few bytes on disk that decodes to
/// hundreds of megabytes is let go of whole, and the session stays in the list). Nothing is written or taken away: the file is a person's.
pub(crate) fn dsh_session_has_no_turn(sessions: &Path, cwd: &str, id: &str) -> bool {
    let Some(file) = crate::acp::dsh_history::find_session_file(sessions, id, Path::new(cwd)) else {
        return false;
    };
    let Ok(meta) = std::fs::metadata(&file) else {
        return false;
    };
    if meta.len() > EMPTY_LOG_AT_MOST {
        return false;
    }
    std::fs::read(&file)
        .ok()
        .and_then(|bytes| crate::acp::dsh_history::decode_bytes_within(&bytes, crate::acp::dsh_history::MOST_TEXT))
        .is_some_and(|text| dsh_log_has_no_turn(&text))
}

/// The newest time of a file, or of a folder and of what is directly in it, in seconds since 1970. dsh appends to the log
/// that is in a session's folder, which does not change the time of the folder itself.
fn newest_time(path: &Path) -> Option<u64> {
    use std::time::UNIX_EPOCH;
    let secs = |metadata: &std::fs::Metadata| {
        metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|since| since.as_secs())
    };
    let metadata = std::fs::metadata(path).ok()?;
    let mut newest = secs(&metadata)?;
    if metadata.is_dir() {
        for entry in std::fs::read_dir(path).ok()?.flatten().take(64) {
            newest = newest.max(entry.metadata().ok().as_ref().and_then(secs).unwrap_or(0));
        }
    }
    Some(newest)
}

/// When a session of dsh was last written to, as far as its folder says (`<sessions>/<project>/<id>`, or `session-<id>`;
/// the file system's time, and nothing of what is in the session is read), in seconds since 1970. dsh gives no time for a
/// session when it is asked to list them, and a row without a time cannot be put in its place or told from the next.
pub(crate) fn dsh_time(sessions: &Path, cwd: &str, id: &str) -> Option<u64> {
    if id.is_empty() {
        return None;
    }
    let project = sessions.join(if cwd.is_empty() { "_no-cwd".to_string() } else { dsh_project_key(cwd) });
    [id.to_string(), format!("session-{id}")]
        .iter()
        .filter_map(|name| newest_time(&project.join(dsh_segment(name))))
        .max()
}

/// A time as ISO 8601 in UTC (`2025-10-29T14:22:15Z`), the way `session/list` says one, which `acp::seconds_of` reads.
pub(crate) fn iso_of(secs: u64) -> String {
    let (days, rest) = (i64::try_from(secs / 86_400).unwrap_or(0), secs % 86_400);
    // The day of the calendar that is that many days after 1970-01-01, the Gregorian one: the inverse of what
    // `acp::seconds_of` counts days by, with the year starting in March.
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_based = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_based + 2) / 5 + 1;
    let month = if march_based < 10 { march_based + 3 } else { march_based - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::{hook_command, with_session};
    use serde_json::json;

    fn state(state: AgentState, message: Option<&str>) -> Verdict {
        Verdict::state(state, message.map(str::to_string))
    }

    fn working_at(activity: &str) -> Verdict {
        Verdict::Say(Told { state: Some(AgentState::Working), activity: Some(activity.into()), ..Told::default() })
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-dsh-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn dsh_works_asks_is_done_or_failed_in_the_words_of_the_others() {
        let said = |report: Value| dsh(&report);
        assert_eq!(said(json!({"event": "running", "session_id": "s1"})), state(AgentState::Working, None));
        assert_eq!(said(json!({"event": "resumed"})), state(AgentState::Working, None));
        // What it was asked starts a turn, as it does for the others.
        assert_eq!(
            said(json!({"event": "prompt", "prompt": "fix the build"})),
            Verdict::Say(Told { state: Some(AgentState::Working), task: Some("fix the build".into()), ..Told::default() })
        );
        assert_eq!(said(json!({"event": "prompt", "prompt": "  "})), state(AgentState::Working, None));
        // It stops for the user: for a permission, in its own words when it has them, and for a question.
        assert_eq!(
            said(json!({"event": "waiting", "kind": "approval", "tool_name": "bash", "message": "run cargo publish"})),
            state(AgentState::Waiting, Some("run cargo publish"))
        );
        assert_eq!(
            said(json!({"event": "waiting", "kind": "approval", "tool_name": "bash"})),
            state(AgentState::Waiting, Some("Wants to use bash"))
        );
        assert_eq!(said(json!({"event": "waiting", "kind": "approval"})), state(AgentState::Waiting, None));
        assert_eq!(
            said(json!({"event": "waiting", "kind": "question", "message": "Which branch?"})),
            state(AgentState::Waiting, Some("Which branch?"))
        );
        assert_eq!(said(json!({"event": "waiting", "kind": "question"})), state(AgentState::Waiting, Some("Has a question")));
        // The turn is over: with what it answered, or with what went wrong.
        assert_eq!(said(json!({"event": "done", "message": "Fixed it."})), state(AgentState::Done, Some("Fixed it.")));
        assert_eq!(said(json!({"event": "done"})), state(AgentState::Done, None));
        assert_eq!(said(json!({"event": "error", "message": "rate limited"})), state(AgentState::Error, Some("rate limited")));
        assert_eq!(said(json!({"event": "error"})), state(AgentState::Error, None));
    }

    #[test]
    fn dsh_steps_are_said_as_the_others_say_them() {
        let said = |tool: &str, input: Value| dsh(&json!({"event": "tool", "tool_name": tool, "tool_input": input}));
        assert_eq!(said("bash", json!({"command": "cargo test --release"})), working_at("Ran cargo test --release"));
        assert_eq!(said("pwsh", json!({"command": "dir"})), working_at("Ran dir"));
        assert_eq!(said("read", json!({"path": "/w/src/main.rs"})), working_at("Read main.rs"));
        assert_eq!(said("write", json!({"file_path": "/w/notes.md"})), working_at("Wrote notes.md"));
        assert_eq!(said("edit", json!({"path": "/w/src/lib.rs"})), working_at("Edited lib.rs"));
        assert_eq!(said("grep", json!({"pattern": "TODO"})), working_at("Searched for TODO"));
        assert_eq!(said("glob", json!({"pattern": "**/*.rs"})), working_at("Searched for **/*.rs"));
        assert_eq!(said("web_fetch", json!({"url": "https://example.com/a/b"})), working_at("Fetched example.com"));
        assert_eq!(said("web_search", json!({})), working_at("Searched the web"));
        assert_eq!(said("todo_write", json!({})), working_at("Updated the plan"));
        // One tool for looking at, making and changing a file: what it does is the `command`.
        assert_eq!(said("str_replace_editor", json!({"command": "view", "path": "/w/a.py"})), working_at("Read a.py"));
        assert_eq!(said("str_replace_editor", json!({"command": "create", "path": "/w/a.py"})), working_at("Wrote a.py"));
        assert_eq!(said("str_replace_editor", json!({"command": "str_replace", "path": "/w/a.py"})), working_at("Edited a.py"));
        assert_eq!(said("skill", json!({})), working_at("Used skill"));
        // No tool named is no step to say, but still at work.
        assert_eq!(dsh(&json!({"event": "tool"})), state(AgentState::Working, None));
    }

    #[test]
    fn dsh_clears_the_pane_when_a_session_begins_and_says_nothing_of_what_it_does_not_know() {
        let said = |report: Value| dsh(&report);
        for source in ["startup", "resume", "clear"] {
            assert_eq!(said(json!({"event": "session-start", "source": source})), Verdict::Clear, "{source}");
        }
        assert_eq!(said(json!({"event": "session-start"})), Verdict::Clear);
        assert_eq!(said(json!({"event": "session-start", "source": "compact"})), Verdict::Nothing);
        for odd in [json!({}), json!({"event": "mystery"}), json!({"event": 3}), json!("running"), json!(null)] {
            assert_eq!(said(odd.clone()), Verdict::Nothing, "{odd}");
        }
    }

    #[test]
    fn dsh_says_which_session_it_is_in_and_its_own_command_is_known() {
        // The session is added to what it says, the way it is for every agent.
        let report = json!({"event": "running", "session_id": "1f2e3d4c-aaaa-bbbb-cccc-0123456789ab", "cwd": "/w"});
        let Verdict::Say(told) = with_session(dsh(&report), &report) else { panic!("said something") };
        assert_eq!(told.session.as_deref(), Some("1f2e3d4c-aaaa-bbbb-cccc-0123456789ab"));
        // What is not a plain id is not taken.
        let odd = json!({"event": "running", "session_id": "a b; rm -rf /"});
        let Verdict::Say(told) = with_session(dsh(&odd), &odd) else { panic!("said something") };
        assert_eq!(told.session, None);
        // `cursio hook dsh` is a hook that is there (it is not "no hook for dsh"). What is told is not said to a pane here:
        // a report that is nothing is all that is tried.
        assert_eq!(hook_command(&["dsh".to_string(), "{\"event\":\"mystery\"}".to_string()]), 0);
        assert_eq!(hook_command(&["nonesuch".to_string()]), 2);
    }

    const DSH_THEIRS: &str = "# my patches\n- insert:\n    - id: mine\n      name: ./mine.mjs\n\n# and this\n- remove: [other]\n";

    #[test]
    fn dsh_gets_a_plugin_and_a_block_in_its_patch_file_and_loses_both_again() {
        let dir = folder("dsh-cycle");
        let (patch, plugin) = (dir.join("cordis.patch.yml"), dir.join("cursio-status.mjs"));
        std::fs::write(&patch, DSH_THEIRS).unwrap();
        let (lines, problem) = dsh_command_in(&dir, "status", false);
        assert!(problem.is_none() && lines[0].starts_with("no plugin in "), "{lines:?}");
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::No);

        // A dry run says what would be done to each of the two, and does nothing.
        let (lines, problem) = dsh_command_in(&dir, "install", true);
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines[0].starts_with("would change ") && lines[0].contains("cursio-status.mjs"), "{lines:?}");
        assert!(lines[1].starts_with("would change ") && lines[1].contains("cordis.patch.yml: 7 lines become 13"), "{lines:?}");
        assert_eq!(lines.len(), 2, "nothing to count from next start: nothing was written");
        assert_eq!(read(&patch), DSH_THEIRS);
        assert!(!plugin.exists());

        // It goes in: the plugin whole, and the patch file as it was with a block after it; his file is kept beside.
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines[0].starts_with("put Cursio's plugin in ") && lines[0].ends_with("(a new file)"), "{lines:?}");
        assert!(lines[1].starts_with("added Cursio's plugin to ") && lines[1].contains("it is kept in"), "{lines:?}");
        assert!(lines[2].contains("next start"), "{lines:?}");
        assert_eq!(read(&plugin), plugins::dsh::PLUGIN);
        let patched = read(&patch);
        assert!(patched.starts_with(DSH_THEIRS), "what he wrote is kept to the byte: {patched}");
        assert!(patched.contains("- id: cursio-status") && patched.contains("name: ./cursio-status.mjs"), "{patched}");
        assert_eq!(read(&backup_path(&patch)), DSH_THEIRS);
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Yes);
        assert!(dsh_command_in(&dir, "status", false).0[0].starts_with("installed in "));

        // Again: nothing is changed.
        let (lines, _) = dsh_command_in(&dir, "install", false);
        assert!(lines[0].ends_with("has Cursio's plugin already") && lines[1].ends_with("already names Cursio's plugin"), "{lines:?}");
        assert_eq!(lines.len(), 2);
        assert_eq!(read(&patch), patched);

        // A dry uninstall leaves both; the real one gives him his file back as it was.
        let (lines, _) = dsh_command_in(&dir, "uninstall", true);
        assert!(lines[0].starts_with("would change ") && lines[1].starts_with("would remove "), "{lines:?}");
        assert!(plugin.exists() && read(&patch) == patched);
        let (lines, problem) = dsh_command_in(&dir, "uninstall", false);
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines[0].starts_with("took Cursio's plugin out of ") && lines[1].contains("the file is gone"), "{lines:?}");
        assert_eq!(read(&patch), DSH_THEIRS, "the file is as he had it");
        assert!(!plugin.exists());
        let (lines, _) = dsh_command_in(&dir, "uninstall", false);
        assert!(lines[0].ends_with("has none of Cursio's plugin") && lines[1].contains("no file"), "{lines:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn dsh_with_no_patch_file_is_given_one_and_it_goes_again_when_nothing_else_is_in_it() {
        let dir = folder("dsh-fresh");
        let patch = dir.join("cordis.patch.yml");
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines[1].starts_with("added Cursio's plugin to ") && lines[1].ends_with("(a new file)"), "{lines:?}");
        assert_eq!(read(&patch), plugins::dsh::block());
        // Taking it out leaves no file dsh could not start with (an empty one is not a list): the file is gone, and kept.
        let (lines, _) = dsh_command_in(&dir, "uninstall", false);
        assert!(lines[0].contains("nothing else was in it, so the file is gone"), "{lines:?}");
        assert!(!patch.exists());
        assert_eq!(read(&backup_path(&patch)), plugins::dsh::block());
        // A dry one says so too.
        dsh_command_in(&dir, "install", false);
        let (lines, _) = dsh_command_in(&dir, "uninstall", true);
        assert!(lines[0].contains("so the file would go"), "{lines:?}");
        assert!(patch.exists());
        // A link is not removed: it is left a list of nothing.
        std::fs::remove_file(&patch).unwrap();
        let real = dir.join("dotfiles/dsh.yml");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, plugins::dsh::block()).unwrap();
        crate::os_fs::symlink(&real, &patch).unwrap();
        let (_, problem) = dsh_command_in(&dir, "uninstall", false);
        assert!(problem.is_none(), "{problem:?}");
        assert!(std::fs::symlink_metadata(&patch).unwrap().file_type().is_symlink());
        assert_eq!(read(&real), "[]\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_leaves_a_patch_file_it_cannot_add_to_and_a_plugin_that_is_not_cursios_alone() {
        let dir = folder("dsh-odd");
        let (patch, plugin) = (dir.join("cordis.patch.yml"), dir.join("cursio-status.mjs"));
        // Not a list: nothing is written, not even the plugin, and what to do is said.
        std::fs::write(&patch, "insert: []\n").unwrap();
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(lines.is_empty() && problem.as_deref().is_some_and(|problem| problem.contains("cordis.patch.yml") && problem.contains("cursio hooks dsh")), "{problem:?}");
        assert!(!plugin.exists());
        assert_eq!(read(&patch), "insert: []\n");
        assert!(matches!(dsh_hooked_in(&dir).0, Hooked::No), "no block, no plugin: not yet");
        // Somebody else's plugin of that name: neither file is touched.
        std::fs::write(&patch, DSH_THEIRS).unwrap();
        std::fs::write(&plugin, "export const name = 'mine'\n").unwrap();
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(lines.is_empty() && problem.is_some_and(|problem| problem.contains("somebody else's")));
        assert_eq!(read(&patch), DSH_THEIRS);
        assert!(matches!(dsh_hooked_in(&dir).0, Hooked::Unreadable(why) if why.contains("somebody else's")));
        assert!(dsh_command_in(&dir, "status", false).1.is_some());
        // Uninstalling leaves it where it is, and says so, though the block (there is none here) goes.
        let (lines, problem) = dsh_command_in(&dir, "uninstall", false);
        assert!(problem.is_none() && lines[1].contains("somebody else's file"), "{lines:?}");
        assert_eq!(read(&plugin), "export const name = 'mine'\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_leaves_a_plugin_that_a_person_changed_alone_and_says_so() {
        let dir = folder("dsh-edited");
        let (patch, plugin) = (dir.join("cordis.patch.yml"), dir.join("cursio-status.mjs"));
        std::fs::write(&patch, DSH_THEIRS).unwrap();
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(problem.is_none(), "{lines:?} {problem:?}");
        let with_block = read(&patch);
        let own = format!("{}// a line of my own\n", plugins::dsh::PLUGIN);
        std::fs::write(&plugin, &own).unwrap();
        // Status says it, install is refused before anything is written, and the file stays as the person made it.
        assert!(matches!(dsh_hooked_in(&dir).0, Hooked::Unreadable(why) if why.contains("was changed after Cursio put it there")));
        assert!(dsh_command_in(&dir, "status", false).1.is_some_and(|problem| problem.contains("was changed after Cursio put it there")));
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(lines.is_empty() && problem.is_some_and(|problem| problem.contains("was changed after Cursio put it there") && !problem.contains("somebody else's")));
        assert_eq!((read(&plugin), read(&patch)), (own.clone(), with_block));
        // Uninstalling takes Cursio's block out of the patch file and leaves the plugin, and says why.
        let (lines, problem) = dsh_command_in(&dir, "uninstall", false);
        assert!(problem.is_none() && lines[1].contains("was changed after Cursio put it there"), "{lines:?}");
        assert_eq!(read(&plugin), own);
        assert_eq!(read(&patch), DSH_THEIRS);
        // A second uninstall says the same and still leaves it.
        let (lines, problem) = dsh_command_in(&dir, "uninstall", false);
        assert!(problem.is_none() && lines[1].contains("was changed after Cursio put it there"), "{lines:?}");
        assert_eq!(read(&plugin), own);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_that_is_half_set_up_is_said_and_finished() {
        let dir = folder("dsh-half");
        let (patch, plugin) = (dir.join("cordis.patch.yml"), dir.join("cursio-status.mjs"));
        // The block with no plugin (somebody removed the file): dsh would not start, which is what to fix.
        std::fs::write(&patch, plugins::dsh::add(Some(DSH_THEIRS)).unwrap().unwrap()).unwrap();
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Partly(1, 2));
        assert!(dsh_command_in(&dir, "status", false).0[0].starts_with("only half of it is there"));
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(problem.is_none() && lines[0].starts_with("put Cursio's plugin in ") && lines[1].ends_with("already names Cursio's plugin"), "{lines:?}");
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Yes);
        // An older Cursio's plugin is brought up to date.
        std::fs::write(&plugin, "// cursio-extension: dsh 0\nold\n").unwrap();
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Old);
        let (lines, _) = dsh_command_in(&dir, "install", false);
        assert!(lines[0].starts_with("put Cursio's plugin in "), "{lines:?}");
        assert_eq!(read(&plugin), plugins::dsh::PLUGIN);
        // The plugin with no block.
        std::fs::write(&patch, DSH_THEIRS).unwrap();
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Partly(1, 2));
        // No home at all is not given one by looking.
        let nowhere = dir.join("none");
        assert_eq!(dsh_hooked_in(&nowhere).0, Hooked::NotHere);
        assert!(!nowhere.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_quirks_returns_none_when_no_local_history_exists() {
        let dir = folder("dsh-no-hist");
        assert!(QUIRKS.local_history("nonexistent-session-id", &dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_jsonl_zstd_fixture_is_decoded_and_folded_into_sessions_and_spend() {
        use ruzstd::encoding::{CompressionLevel, compress_to_vec};
        let home = folder("dsh-zstd-fold");
        let root = home.join("project");
        std::fs::create_dir_all(&root).unwrap();
        let cwd_str = root.to_string_lossy().into_owned();
        let sessions_dir = home.join(".dsh").join("sessions");
        let session_dir = sessions_dir
            .join(dsh_project_key(&cwd_str))
            .join(dsh_segment("session-dsh-42"));
        std::fs::create_dir_all(&session_dir).unwrap();

        let frame0 = format!(
            "{{\"type\":\"session\",\"version\":3,\"id\":\"session-dsh-42\",\"createdAt\":1700000000000,\"cwd\":{cwd_json}}}\n",
            cwd_json = serde_json::to_string(&cwd_str).unwrap()
        );
        let frame1 = concat!(
            "{\"type\":\"event\",\"seq\":1,\"event\":\"user/message\",\"data\":{\"source\":{\"kind\":\"user\"},\"content\":[{\"type\":\"text\",\"text\":\"Inspect token usage\"}]}}\n",
            "{\"type\":\"event\",\"seq\":2,\"event\":\"request/header\",\"data\":{\"header\":{\"config\":{\"model\":\"deepseek-chat\"}}}}\n",
            "{\"type\":\"event\",\"seq\":3,\"event\":\"assistant/message\",\"data\":{\"message\":{\"role\":\"assistant\",\"content\":[{\"type\":\"text\",\"text\":\"Checked the files.\"}],\"usage\":{\"input_tokens\":1200,\"output_tokens\":300,\"cache_read_input_tokens\":500,\"cost\":{\"total\":0.02}}}}}\n"
        );
        let frame2 = "{\"type\":\"event\",\"seq\":4,\"event\":\"assistant/message\",\"data\":{\"message\":{\"role\":\"assistant\",\"content\":[{\"type\":\"text\",\"text\":\"All done.\"}],\"usage\":{\"prompt_tokens\":2500,\"prompt_cache_hit_tokens\":500,\"completion_tokens\":400,\"cost\":0.03}}}}\n";

        let mut zstd_bytes = Vec::new();
        for chunk in [frame0.as_str(), frame1, frame2] {
            zstd_bytes.extend_from_slice(&compress_to_vec(chunk.as_bytes(), CompressionLevel::Uncompressed));
        }
        let zstd_path = session_dir.join("session.v3.jsonl.zstd");
        std::fs::write(&zstd_path, &zstd_bytes).unwrap();

        let homes = crate::sessions::Homes::of(&home, None, None, None, None);
        let now = crate::sessions::wall_now();
        let past_list = crate::sessions::earlier(&root, &homes, 10, now);
        assert_eq!(past_list.len(), 1);
        assert_eq!(past_list[0].product, crate::sessions::Product::Dsh);
        assert_eq!(past_list[0].id, "session-dsh-42");
        assert_eq!(past_list[0].title, "Inspect token usage");
        // The card lists dsh by asking it (`asked_sessions`, with its own titles and ids): the log is read for what the session used
        // and is not a row of that list (r53: it shadowed what dsh says, and `dsh_gui.sh` and `dsh_history_gui.sh` failed).
        assert!(crate::sessions::earlier_listed(&root, &homes, 10, now).is_empty());

        let digest = crate::sessions::digest(&past_list[0]).expect("decoded and folded dsh session");
        let usage = digest.usage.expect("dsh usage folded");
        assert_eq!(usage.fresh, 1200 + 2000);
        assert_eq!(usage.out, 300 + 400);
        assert_eq!(usage.cached, 500 + 500);
        assert_eq!(usage.total(), 3900);
        assert_eq!(digest.cost_nanos, 50_000_000);
        assert_eq!(digest.recap.as_deref(), Some("All done."));

        let _ = std::fs::remove_dir_all(&home);
    }
}

#[cfg(test)]
#[path = "dsh_screen_kept_tests.rs"]
mod screen_kept_tests;
#[cfg(test)]
#[path = "dsh_kept_copy_tests.rs"]
mod kept_copy_tests;
#[cfg(test)]
#[path = "dsh_skills_tests.rs"]
mod skills_tests;
