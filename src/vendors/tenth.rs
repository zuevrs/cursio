//! A tenth card that exists in a test build only (`build121_one_card_per_agent`): the proof that one more agent costs ONE card. It is a
//! card of an agent that takes part in everything a card can take part in, and `with_tenth` makes `vendors::all()` say that it is
//! one of the cards for the length of a closure on the calling thread, so that the pin in `one_card_tests.rs` can ask every list, the first
//! screen and the table of the hooks whether it is there. Nothing else in a build knows of it: a list that is spelled out agent by agent
//! (a `match` on `VendorId`, a quoted name) is a list that does not have it, and the pin is red for that list until the list reads the card.

use super::{VendorAskedStore, VendorHooks, VendorId, VendorSpec};
use crate::hooks::Verdict;
use crate::install::Hooked;
use std::cell::Cell;
use std::path::{Path, PathBuf};

pub struct TenthHooks;
pub static HOOKS: TenthHooks = TenthHooks;

pub struct TenthAsked;
pub static ASKED: TenthAsked = TenthAsked;

/// The thirteen cards of every build and the card of the test, in the order of the registry. The test card kept the name that it had when it was the tenth (mended to the new fact:
/// Droid, Hermes Agent, Antigravity and Devin are the tenth to the thirteenth real cards, so the stand-in is the fourteenth).
pub static ALL_WITH: [VendorId; 14] = [
    VendorId::Claude,
    VendorId::Codex,
    VendorId::Omp,
    VendorId::Pi,
    VendorId::Cursor,
    VendorId::OpenCode,
    VendorId::Gemini,
    VendorId::Grok,
    VendorId::Dsh,
    VendorId::Droid,
    VendorId::Hermes,
    VendorId::Antigravity,
    VendorId::Devin,
    VendorId::Tenth,
];

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
}

/// Whether the calling thread is inside `with_tenth`.
pub fn is_on() -> bool {
    ON.with(Cell::get)
}

/// Runs `body` with the tenth card among the cards, on this thread only (a test that is not inside it sees thirteen cards, as every build
/// does). The switch is put back when `body` ends, also when it panics.
pub fn with_tenth<R>(body: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            ON.with(|on| on.set(self.0));
        }
    }
    let _restore = Restore(ON.with(|on| on.replace(true)));
    body()
}

use super::effort_look::DEFAULT_EFFORT_LOOK;
/// What the stand-in card of the tests keeps (`customize.rs`): a skills folder, a server file and hooks, as its other facts say.
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, Place, Shape, Spot};
    Customize {
        skills: Cell::Has(Place::of(&[Spot::new(Base::Agent, "skills", Shape::SkillDirs)])),
        servers: Cell::Has(Place::FROM_CARD),
        rules: Cell::Unknown,
        commands: Cell::Unknown,
        hooks: Cell::Has(Place::FROM_CARD),
        subagents: Cell::Unknown,
        plugins: Cell::Unknown,
        unread: &[],
    }
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Tenth,
    key: "tenth",
    display_name: "Tenth Agent",
    chip_label: "Tenth",
    tui_binary: "tenth-agent",
    binaries: &["tenth-agent"],
    aliases: &["tenth-agent-cli"],
    default_acp_command: Some("tenth-agent acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some(""),
    config_env_var: None,
    config_env_vars: &[],
    default_home_rel: ".tenth",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-tenth.svg",
    mcp_config_rel: Some("mcp.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(super::McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    mcp_cli_setup: None,
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[],
    mcp_has_embedded_projects_table: false,
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: false,
    prompt_folders: &[],
    hooks: Some(&HOOKS),
    sessions: None,
    acp_quirks: &super::NO_QUIRKS,
    asked_sessions: Some(&ASKED),
    mark: super::VendorMark { ink: super::MarkInk::Mono, source: "a card of a test build: no mark" },
    settings_sheet: None,
    effort_look: DEFAULT_EFFORT_LOOK,
    power: super::power::NO_POWER,
    update_feed: super::update_feed::Feed::None,
    update_line: None,
    update_major: None,
    side: super::side::NO_SIDE,
    wake: super::wake::NOT_KNOWN,
    tools_door: super::ToolsDoor::Stdio,
    lacks_question_tool: false,
    install: &[],
    sign_in: "tenth-agent",
    known_bad: &[],
    first_screen: super::first_hour::FirstScreen::STANDARD,
    terminal_model_flag: Some("--model"),
    session: super::session_facts::SessionFacts {
        resume_words: &["tenth-agent", "--resume"],
        format: None,
        fork: super::session_facts::ForkOnScreen::No,
        native_source: None,
        wire: "tenth",
        in_a_thread: super::session_facts::InAThread::Never,
        in_another_folder: super::session_facts::InAnotherFolder::Unchecked,
        fork_at_a_message: false,
    },
    mcp_install: true,
    extension: Some(super::extension::Extension {
        source: "// cursio-extension: 1\n// the tenth card's extension\n",
        folder_var: None,
        xdg_subdir: None,
        home_rel: &[".tenth"],
        file_rel: &["extensions", "cursio.js"],
        noun: "extensions",
        when_read: "a tenth agent that is running reads its extensions when it starts",
        folder_form: None,
    }),
    hook_words: super::hook_words::HookWords { runs_hook_command: true, session_start: &["TenthStart"], wants_object: true, ..super::hook_words::HookWords::NONE },
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: None,
    // The stand-in card of the tests reads no version.
    version_args: None,
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    terminal_picks: super::terminal_picks::TerminalPicks::NONE,
    forced_effort: None,
    windows: super::windows::OnWindows::UNKNOWN,
    session_picks: super::session_picks::NO_PICKS,
    // A card of a test build: no reader.
    running: None,
    mode_look: super::mode_look::NO_MODE_LOOK,
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another tenth on it" },
    air: &[],
    model_list: super::model_list::ModelList::None { why: "a card that exists for the tests only has no program to ask for its models" },
    screen_only: &[],
    sign_in_route: super::SignInRoute::InThread,
    initialize_within_secs: None,
    own_screen: super::own_screen::NOTHING_KNOWN,
    exit_line: None,
    delivery: super::delivery::Delivery::FIRST_TURN_AND_SKILL,
    // A card that exists for the tests only has no program that anything real was seen on.
    tested_versions: None,
    profile_forms: None,
    restart_words: &[],
};

impl VendorHooks for TenthHooks {
    fn parse_hook_stdin(&self, _report: &serde_json::Value) -> Verdict {
        Verdict::Nothing
    }

    /// A folder that is never made: the card of a test build never touches a person's disk.
    fn folder(&self) -> PathBuf {
        std::env::temp_dir().join("cursio-tenth-card-has-no-folder")
    }

    /// Not here, and the file it would change is the one the pin looks for: a list that reads the card shows it.
    fn is_installed_in(&self, _folder: &Path) -> (Hooked, String) {
        (Hooked::NotHere, "~/.tenth/hooks.json".to_string())
    }

    fn install_or_remove_in(&self, _folder: &Path, _verb: &str, _dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        (Vec::new(), None)
    }
}

impl VendorAskedStore for TenthAsked {
    fn sessions(&self, _roots: &[PathBuf], _dir: &Path, _reach: crate::sessions::Reach<'_>) -> Vec<crate::sessions::Past> {
        Vec::new()
    }

    fn has_content(&self, _dir: &Path, _who: &str, _cwd: &Path, _id: &str) -> bool {
        false
    }
}
