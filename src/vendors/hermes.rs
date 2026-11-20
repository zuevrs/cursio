//! Vendor specification for Hermes Agent (Nous Research).
//!
//! What is here was read in Hermes' own page on programmatic integration (`hermes acp` serves the Agent Client Protocol on stdio, `--setup` is
//! its terminal sign-in, `--check` verifies its ACP parts) and in one handshake and three turns of Hermes 0.23.2 that were looked at on a Mac.
//! Everything else that a card holds is `None`, empty, `Unknown` or `UNKNOWN`, with the line that says what is not known: a value that no
//! page and no turn shows is never written, because a wrong word here is a wrong word in every place that reads the card.

use super::effort_look::{EffortLook, Handle, Hue, Ramp, Show};
use super::{VendorId, VendorSpec};

/// What Hermes keeps of the seven kinds of the Customize view (`customize.rs`): nobody has looked at any of them. Hermes has skills, servers and
/// a plugin folder of its own, but no page and no turn names a file that Cursio could read, so every cell stays `Unknown`, which is drawn as a
/// line that says Cursio does not read it, never as none.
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

/// What the card, the catalogue and every list call it: said once here, so that the catalogue's row (`catalogue::META`) takes the same word and not a second spelling of it.
pub const NAME: &str = "Hermes Agent";

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Hermes,
    key: "hermes",
    display_name: NAME,
    chip_label: "Hermes",
    tui_binary: "hermes",
    binaries: &["hermes"],
    // Its `initialize` names itself `hermes-agent`, and a Thread says that name as its first word.
    aliases: &["hermes-agent"],
    // `hermes acp` is the program itself with a word, not an adapter in front of it, and it is not in the ACP registry: its page names it.
    default_acp_command: Some("hermes acp"),
    // It has a screen of its own (`hermes --tui`) that is worth a pane, so a new tab of it opens the screen and the Thread is the other way in.
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    // Its page names no flag that takes a first prompt and leaves the screen open: nothing is put on a line for it.
    initial_prompt_flag: None,
    config_env_var: Some("HERMES_HOME"),
    config_env_vars: &["HERMES_HOME"],
    // Another program's code that works on real homes finds it here (and `HERMES_HOME` first), and a third page says the same folder. The first
    // look at a home of a real Hermes is still owed.
    default_home_rel: ".hermes",
    // Its sessions are rows of a database, not files that Cursio could read.
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-hermes.svg",
    // Hermes has servers of its own tools and its page names no file for them (and its `initialize` says no `mcpCapabilities`): a guess at a
    // file would be written into a person's home by `cursio mcp install`, so none is named.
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
    // It has skills, and no page of its names the folder: linking one into a guessed folder would write into a person's home.
    skills_subdir: None,
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: false,
    prompt_folders: &[],
    // No hooks: what a Thread of it says comes over its protocol, and nothing of its own screen is told to Cursio.
    hooks: None,
    // `unknown: the database`. Where its sessions are written and in what shape is not known, so no list of its past sessions is read.
    sessions: None,
    // NO_QUIRKS: its results come as the protocol words them. The numbered fence of a file it read (`1|one`) is not a quirk that a card can
    // say today, and the replay of that turn (`traces/hermes`) shows what a Thread draws of it.
    acp_quirks: &super::NO_QUIRKS,
    asked_sessions: None,
    // The mark of Hermes Agent (`assets/logos/hermes.svg`): `hermesagent.svg` of Lobe Icons (MIT) at commit 9752d967494e48d8f83f2808feb2b0207bf70997, which is the portrait that the
    // project uses as its own icon, with its three paths joined into one (`assets/logos/NOTICE`). The file is in one ink and has no hue of its own, so the card writes no colour for it.
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "Lobe Icons' hermesagent.svg at commit 9752d967494e48d8f83f2808feb2b0207bf70997 (MIT), the portrait that the project uses as its own icon, its three paths joined into one; it has no hue of its own, so none is written",
    },
    settings_sheet: None,
    // Rose, a choice of this table (no icon of Hermes was sampled, see `mark`): a trail of cells that runs to the handle, for a messenger. It is the
    // eleventh card and there are nine shows, so it plays the comet that dsh plays; the palette and the field of strokes tell them apart. Hermes names
    // no effort level that Cursio has seen, so the row waits for the day it has.
    effort_look: EffortLook {
        word: None,
        rainbow: false,
        show: Show::Comet,
        handle: Handle::Disc,
        dark: Hue { base: 0xF43F5E, glow: 0xFFC1CC },
        light: Hue { base: 0xBE123C, glow: 0xE04468 },
        ramp: Ramp::Strokes,
    },
    // `unknown`: its permission choice is an option of the session (`ask`, `workspace_session`) and no saved word of a START LINE changes it, so no
    // word is named and the card is never refused.
    power: super::power::NO_POWER,
    // No feed: nobody has looked at where Hermes tells its newest version.
    update_feed: super::update_feed::Feed::None,
    update_line: None,
    // It can fork a session, but none of its modes is known to only read, which is what a side question asks for.
    side: super::side::NO_SIDE,
    // Not with certainty: its start says it loads sessions and has `resume`, and no recorded handshake shows one come back. A start of it is
    // also 10 to 25 s, which a person would wait for again.
    wake: super::wake::Wake::Never("nobody has looked at whether `hermes acp` goes back to a session with what was said in it"),
    // The baseline of the protocol: a program on stdio. It says no `mcpCapabilities`.
    tools_door: super::ToolsDoor::Stdio,
    lacks_question_tool: false,
    // No line: its own page gives none, and the one a third party gives is a `curl | bash` that Windows would refuse. The homepage is in the
    // catalogue's `Meta`, where a person is sent to look.
    install: &[],
    // `hermes acp --setup` is its sign-in at a terminal. A person whose model comes through a router on their own Mac goes through the same
    // setup and gives the router's address as the provider's: Cursio reads and writes no key and no address of it.
    sign_in: "hermes acp --setup",
    known_bad: &[],
    // `tells_by_itself` follows from having no hooks (`welcome/one_source_tests.rs`): what its Thread tells comes over its protocol.
    first_screen: super::first_hour::FirstScreen {
        gives: "Nothing to set up: its Thread tells Cursio how it is by itself",
        tells_by_itself: true,
        ..super::first_hour::FirstScreen::STANDARD
    },
    terminal_model_flag: None,
    session: super::session_facts::SessionFacts::NONE,
    mcp_install: false,
    extension: None,
    hook_words: super::hook_words::HookWords::NONE,
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    // `unknown`: whether it runs its commands through the client's terminal has not been looked at.
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: None,
    // No saved page says how its program prints a version (`hermes acp --check` checks its protocol parts and is not a version word).
    version_args: None,
    // `initialize` took 5 to 12 s (62 plugins load first) and `session/new` 5 to 13 s, and the first one on a new home took over 120 s.
    typical_start_secs: 45,
    // That first `session/new` of a new home (above) is given 5 minutes before the Thread says that the agent said nothing (b2793), where every other session is given 2. The probe said
    // `over 120 s` and no more: 300 s is a bound that this card chose with room, and not a time that was measured; it only lengthens the wait, and a Thread whose agent answers does not wait for it.
    first_session_within_secs: Some(300),
    customize: CUSTOMIZE,
    terminal_picks: super::terminal_picks::TerminalPicks::NONE,
    forced_effort: None,
    // Nothing is written of Windows: no page says whether `hermes` runs there, or by what name.
    windows: super::windows::OnWindows::UNKNOWN,
    session_picks: super::session_picks::NO_PICKS,
    // No reader: nothing of Hermes' own list of what runs has been looked at.
    #[cfg(feature = "gui")]
    running: None,
    mode_look: super::mode_look::NO_MODE_LOOK,
    // Nothing says that its screen can join a session that runs: another Hermes on it is the only way that is known.
    #[cfg(feature = "gui")]
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another Hermes Agent on it" },
    air: &[],
    #[cfg(feature = "gui")]
    model_list: super::model_list::ModelList::None { why: "its models come in the answer to a new session, so asking for them would leave a session in the person's list" },
    screen_only: &[],
};
