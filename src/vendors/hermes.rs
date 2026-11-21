//! Vendor specification for Hermes Agent (Nous Research).
//!
//! Two kinds of fact stand in this card, and each cell says which one it stands on. SEEN: Hermes Agent 0.23.2 was run for real on a Mac with no account of
//! anyone's: its own screen, `hermes acp`, `--version` and `--help`, the files that a fresh home made, a turn that answered, a turn that read a file, a
//! `session/list` and hooks that fired over ACP. PAGE: its page on programmatic integration (`hermes acp` serves the Agent Client Protocol
//! on stdio, `--setup` is its terminal sign-in, `--check` verifies its ACP parts) and the template of its `config.yaml`, which were read and not run. A value that
//! neither shows is never written, because a wrong word here is a wrong word in every place that reads the card: its cell stays `None`, empty, `Unknown` or
//! `UNKNOWN`, with the line that says what would settle it.
//!
//! SEEN on 0.23.2:
//! - `hermes --version` prints `Hermes Agent v0.23.2 (2026.9.24) · upstream 27ea115f` and the install folder on the next line (`version_args`).
//! - `<home>/.hermes/` (`HERMES_HOME` and `HOME` move it) holds `config.yaml`, `auth.json`, `shell-hooks-allowlist.json`, `state.db` (SQLite: the tables `sessions` and
//!   `messages` among 14 others), `kanban.db`, `projects.db`, `hooks/` (Python hooks of its gateway), `plugins/`, `memories/`, `logs/` and `SOUL.md`.
//! - Its screen has a title with the version, a box of Available Tools and Skills, a model line (`glm-5.3-flash · Nous Research`), the folder, `Session: 7612a726` (eight
//!   hex characters) and the prompt; the FIRST run of a new home asks first whether to share data.
//! - Its start line takes `-m/--model MODEL` (`HERMES_INFERENCE_MODEL`), `--provider`, `--reasoning LEVEL`, `-t/--toolsets`, `--resume/-r SESSION` (an id such as
//!   `20260225_143052_a1b2c3`, or a title), `--continue [NAME]`, `--worktree`, `--accept-hooks`, `--yolo`, `--tui`, `--cli`, `--native`, `-z PROMPT` (a one-shot: it prints
//!   and ends, so it is no first message for a pane) and `--in DIR`.
//! - Over ACP, `initialize` took 0.8 s and `session/new` 2.5 s on a warm home (5 to 12 s and 5 to 13 s on the first runs, and over 120 s for the first `session/new` of a
//!   NEW home); `sessionCapabilities` are `fork`, `list` and `resume`; `session/new` says the modes `default`, `accept_edits` and `dont_ask`, the options
//!   `edit_approval_policy` (category `mode`, `ask`), `model` and `reasoning_effort` (category `thought_level`, `medium`) and the one model `custom:glm-5.3-flash`;
//!   `session/list` answered `{sessions: []}` for a fresh folder; a read is a `tool_call` of kind `read` titled `read_file: NAME` with no permission ask and 19
//!   `agent_thought_chunk`s; the id of a session there is `local-<64 hex>`, which is not the kind of id that `--resume` takes.
//!
//! The hooks that fired and the servers that `config.yaml` names are told at `hooks` and at `mcp_config_rel`, each with what stops the card from using them yet.

use super::effort_look::{EffortLook, Handle, Hue, Ramp, Show};
use super::{VendorId, VendorSpec};

/// What Hermes keeps of the seven kinds of the Customize view (`customize.rs`). It has skills, servers, hooks and a plugin folder of its own. Its servers and its hooks are
/// mappings of `config.yaml` (see `mcp_config_rel` and `hooks`), and no reader behind a cell can read YAML (the readers of `mcp_*` and of the hooks events know JSON and TOML).
/// For the rest no page and no turn names a file that Cursio could read, so every cell stays `Unknown`, which is drawn as a line that says Cursio does not read it, never as none.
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
    // It has a screen of its own (SEEN: the title, the box of tools, the model line and the prompt; `--tui`, `--cli` and `--native` are the flags that choose it) that is
    // worth a pane, so a new tab of it opens the screen and the Thread is the other way in.
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    // `--help` of the program (SEEN) names no flag that takes a first message and leaves the screen open: `-z PROMPT` is a one-shot that prints and ends, and `--resume` and
    // `--continue` go back to a session. Whether `hermes [chat]` has a flag of its own for a first message is not known: its own page was not read. So nothing is put on a line.
    initial_prompt_flag: None,
    config_env_var: Some("HERMES_HOME"),
    config_env_vars: &["HERMES_HOME"],
    // SEEN: a real run made `<home>/.hermes/` and put everything there that was listed in the header (`config.yaml`, `auth.json`, `shell-hooks-allowlist.json`, `state.db`,
    // `kanban.db`, `projects.db`, `hooks/`, `plugins/`, `memories/`, `logs/`, `SOUL.md`); `HERMES_HOME` and `HOME` both move it, and the card names `HERMES_HOME` because that is the
    // one that is the program's own. Another program's code that works on real homes finds the same folder.
    default_home_rel: ".hermes",
    // Its sessions are rows of `state.db` (SQLite, SEEN: the tables `sessions` and `messages`), not files that Cursio could read.
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-hermes.svg",
    // PAGE (the template of its `config.yaml`, read and not run): its servers are the `mcp_servers:` mapping of `<home>/.hermes/config.yaml`, `NAME: {command, args, env}` for a
    // program on stdio and `NAME: {url}` for a remote one, with `sampling`, `keepalive` and `lazy` as options, and `hermes mcp list|remove|test|configure|login|reauth|catalog|install`
    // are commands of it; its `initialize` says no `mcpCapabilities`. The file is still not named here because `mcp_shape` can say JSON (`StandardMcpServers`, `OpenCodeMcp`) and
    // TOML (`CodexToml`) and no YAML, and a card with a file and no shape is read as JSON under `mcpServers` (`library_mcp`, `library_import`): the file of a person would be
    // called unreadable. A YAML shape in those readers, and in `mcp_setup` and `acp::tools`, is a feature of its own. `mcp_install` stays false for a second reason: the installer
    // edits TEXT (`install::change`: backup, lock, whole or nothing, through a link), so a block between two markers could be put in and taken out again without touching a comment
    // of the file, but it cannot merge into a `mcp_servers:` key that the person has already, and `hermes mcp add` was never run to see what it writes.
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
    // No hooks yet: what a Thread of it says comes over its protocol, and nothing of its own screen is told to Cursio. What was SEEN of its hooks, so that the day they are built
    // starts from facts: a real run fired `on_session_open`, `on_session_start`, `pre_llm_call`, `pre_tool_call`, `post_tool_call`, `post_llm_call` and `on_session_end` over ACP (not
    // seen: `on_session_finalize`, `subagent_stop`, `post_compaction`), each with the JSON `{hook_event_name, tool_name, tool_input, session_id, cwd, profile, extra}` on stdin (snake_case;
    // `tool_name` and `tool_input` are null off a tool event; `extra` holds `task_id`, `turn_id`, `tool_call_id`, `duration_ms`, `result`, `status` or `user_message`, `model`, `completed`,
    // `failed`, `interrupted` and `turn_exit_reason`). Two traps: the `cwd` of that JSON is Hermes' OWN install folder, so a hook cannot tell its pane by it (a hook of a SCREEN run is
    // told by the `CURSIO_PANE` and `CURSIO_SOCK` that it has if it inherits what the pane's process had, as it was seen to inherit `HERMES_HOME`; a Thread has no pane and neither variable,
    // `acp/warm.rs`), and a hook that is not in `shell-hooks-allowlist.json` is SKIPPED where Hermes has no terminal to ask (ACP, `-z`, its gateway), so a Thread never runs one that was only
    // written into the YAML (the question that it asks at a terminal was not seen). Hooks are the `hooks:` mapping of `config.yaml`, a list of `{matcher, command, timeout, fail_closed}` for
    // each event; `hooks_auto_accept: true` and `--accept-hooks` approve EVERY hook of a person (the real run that fired them set `HERMES_ACCEPT_HOOKS=1`) and are not Cursio's to switch
    // on, so the narrowest way is to approve Cursio's own (event, command) pairs in the allowlist's own format. What stops the card until then: (1) the format of that allowlist and the
    // rules by which Hermes approves a command (`shell_hooks.py` of Hermes) were not read when this was written; (2) what each event's JSON holds beyond its keys was not read either, so no
    // state (`working`, `done`, `waiting`) can be told from an event yet; (3) the installer edits TEXT and has no YAML reader, so it could put a block between two markers into a
    // `config.yaml` and take it out again without touching a comment, but it cannot merge into a `hooks:` key that the person has already (most YAML readers let the second of two equal keys
    // hide the first), and a file that has one is to be refused in words and never rewritten.
    hooks: None,
    // SEEN: its sessions are rows of `<home>/.hermes/state.db` (SQLite: the tables `sessions` and `messages` among 14 others). A reader of that file is a feature of its own and is not
    // built, so no list of its past sessions is read from disk; what it says when asked is `asked_sessions` below.
    sessions: None,
    // NO_QUIRKS: SEEN of a real read: a `tool_call` of kind `read` titled `read_file: NAME`, no permission ask, 19 `agent_thought_chunk`s, and a reply in one chunk that begins with two
    // newlines, all as the protocol words them. The numbered fence of a file it read (`1|one`) is not a quirk that a card can say today, and the replay of that turn (`traces/hermes`) shows
    // what a Thread draws of it; that replay is a typed copy of these shapes and not the real file, so a replay of the real wire is owed.
    acp_quirks: &super::NO_QUIRKS,
    // `session/list` is a method of it (SEEN: `sessionCapabilities` has `list`, and a real call answered `{sessions: []}` for a fresh folder), so the card has a door here. It is not opened:
    // a row that is listed is gone back to by `session.resume_words`, and the id that its screen takes (`hermes --resume 20260225_143052_a1b2c3`, or a title) is not the id of an ACP session
    // (`local-<64 hex>`), so a row would type an id that its screen does not know (`vendors/screen_door_tests.rs` holds that reason). It waits for a list that has sessions in it, to see which
    // id they carry, and for the `currentHermesSessionId` of `_meta.hermes.sessionProvenance` to be carried by the Thread.
    asked_sessions: None,
    // The mark of Hermes Agent (`assets/logos/hermes.svg`): `hermesagent.svg` of Lobe Icons (MIT) at commit 9752d967494e48d8f83f2808feb2b0207bf70997, which is the portrait that the
    // project uses as its own icon, with its three paths joined into one (`assets/logos/NOTICE`). The file is in one ink and has no hue of its own, so the card writes no colour for it.
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "Lobe Icons' hermesagent.svg at commit 9752d967494e48d8f83f2808feb2b0207bf70997 (MIT), the portrait that the project uses as its own icon, its three paths joined into one; it has no hue of its own, so none is written",
    },
    settings_sheet: None,
    // Rose, a choice of this table (no icon of Hermes was sampled, see `mark`): a trail of cells that runs to the handle, for a messenger. It is the
    // eleventh card and there are nine shows, so it plays the comet that dsh plays; the palette and the field of strokes tell them apart. Its `session/new` says an option
    // `reasoning_effort` (SEEN: category `thought_level`, current `medium`; `--reasoning LEVEL` is the flag of its start line), but the stops that it offers are not in hand, so no
    // stop has a word of its own and the row waits for the day they are.
    effort_look: EffortLook {
        word: None,
        rainbow: false,
        show: Show::Comet,
        handle: Handle::Disc,
        dark: Hue { base: 0xF43F5E, glow: 0xFFC1CC },
        light: Hue { base: 0xBE123C, glow: 0xE04468 },
        ramp: Ramp::Strokes,
    },
    // `unknown`: its permission choice is an option of the session (SEEN: `edit_approval_policy`, category `mode`, current `ask`, beside the modes `default`, `accept_edits` and
    // `dont_ask`), and its start line has `--yolo` and `--accept-hooks` (SEEN in its `--help`). What that help says of the two, and what the descriptions of the three modes say, is not
    // in hand, and a flag is not guessed, so no word is named and the card is never refused. `--yolo` is the word that a table is owed for first: a helper that is started with it holds
    // more than its Manager may give it.
    power: super::power::NO_POWER,
    // No feed: nobody has looked at where Hermes tells its newest version.
    update_feed: super::update_feed::Feed::None,
    update_line: None,
    // It can fork a session (SEEN: `sessionCapabilities` has `fork`), but none of its modes is known to only read, which is what a side question asks for: the modes are `default`,
    // `accept_edits` and `dont_ask`, and what their descriptions say is not in hand.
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
    // `tells_by_itself` follows from having no hooks (`welcome/one_source_tests.rs`): what its Thread tells comes over its protocol, and its own screen tells Cursio nothing yet, so there
    // is nothing for Continue to write. The day it has hooks the card stops being `tells_by_itself` and this sentence changes with it. (The first run of a new home asks on its screen
    // whether to share data: that question is the person's, and no setup of Cursio's answers it.)
    first_screen: super::first_hour::FirstScreen {
        gives: "Nothing to set up: its Thread tells Cursio how it is by itself",
        tells_by_itself: true,
        ..super::first_hour::FirstScreen::STANDARD
    },
    // SEEN in its `--help`: `-m/--model MODEL` (and the variable `HERMES_INFERENCE_MODEL`). Two readers take it from the card. A helper that is started in a terminal with a model puts it
    // on the line (`agent start --model`, `control::with_agent_model`). And the first menu's tabs take "has a flag" for "starts with a model": a model that Hermes ITSELF listed in this run
    // rides along into its new Thread, as the `--model` of the Thread's own line and with the id as it listed it, and a model that no list gave never does (`workspace/agent_switch.rs`,
    // `model_goes_along`; until this flag, a pick on its tab always started it at its own default and opened the model menu of the new Thread instead). The model of a Thread does not ride
    // along on the line of its SCREEN (`terminal_picks` below): the id that a Thread shows is `custom:glm-5.3-flash` and the model line of the screen reads `glm-5.3-flash · Nous Research`,
    // so what `-m` takes of an id with a provider in front of it is not seen.
    terminal_model_flag: Some("-m"),
    // `hermes --resume SESSION` (or `-r`: an id such as `20260225_143052_a1b2c3`, or a title) goes back to a session in its own screen, and `--continue [NAME]` to the last one (SEEN in its
    // `--help`). The words are NOT written: the id of a Thread's session is `local-<64 hex>` (SEEN), which is not that kind of id, and the `currentHermesSessionId` that `session/new` says
    // beside it (`_meta.hermes.sessionProvenance`) was not compared with the id that the screen shows (`Session: 7612a726`, eight hex characters). With no words the card is no `Product` and
    // has no door to its screen (`vendors/screen_door_tests.rs` says so, with the reason). No fork flag is among the flags that were seen, so its screen has no words that fork.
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
    // SEEN: `hermes --version` prints `Hermes Agent v0.23.2 (2026.9.24) · upstream 27ea115f` and the install folder on the next line. The first line is the answer
    // (`update_check::agents::installed_in` reads `0.23.2` out of it and not the date after it: `hermes_tests/seen.rs`). The readers that ask every program with `--version` when a card
    // says none (the Agents page, the first screen) are unchanged by it; the two that need the card to say it (the look against a feed, the read after an update) have nothing to do for
    // this card yet, because it has no feed and no update line.
    version_args: Some(&["--version"]),
    // What a start takes when the Mac is busy, which the field asks for, and 45 is a bound with room over what was timed, not the mean of anything: on the first runs `initialize` took
    // 5 to 12 s (62 plugins load first) and `session/new` 5 to 13 s, 25 s together, and a start that long is a normal one that the default of 20 s would tell as silent. On a warm home
    // they took 0.8 s and 2.5 s, so the number only lengthens the time before a Thread says that the agent has said nothing. The first `session/new` of a NEW home took over 120 s.
    typical_start_secs: 45,
    // That first `session/new` of a new home (above) is given 5 minutes before the Thread says that the agent said nothing (b2793), where every other session is given 2. The probe said
    // `over 120 s` and no more: 300 s is a bound that this card chose with room, and not a time that was measured; it only lengthens the wait, and a Thread whose agent answers does not wait for it.
    first_session_within_secs: Some(300),
    customize: CUSTOMIZE,
    // The model and the level of a Thread are not put on the line of its screen: the model's id is `custom:glm-5.3-flash` in a Thread and `glm-5.3-flash` on the screen's own line, so what
    // `-m` takes is not seen, and `--reasoning LEVEL` is a flag whose levels are not in hand.
    terminal_picks: super::terminal_picks::TerminalPicks::NONE,
    forced_effort: None,
    // Nothing is written of Windows: no page says whether `hermes` runs there, or by what name.
    windows: super::windows::OnWindows::UNKNOWN,
    session_picks: super::session_picks::NO_PICKS,
    // No reader: nothing of Hermes' own list of what runs has been looked at.
    #[cfg(feature = "gui")]
    running: None,
    // `unknown`: the modes `default`, `accept_edits` and `dont_ask` and the option `edit_approval_policy` (`ask`) are SEEN, but a kind is written only where the agent's own words for a mode
    // say it, and those words (the descriptions in `session/new`, the other values of the option) are not in hand. A kind is not read from a name: Claude Code's `dontAsk` is "deny if not
    // pre-approved", the opposite of what the name seems to say.
    mode_look: super::mode_look::NO_MODE_LOOK,
    // Nothing says that its screen can join a session that runs: another Hermes on it is the only way that is known.
    #[cfg(feature = "gui")]
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another Hermes Agent on it" },
    air: &[],
    #[cfg(feature = "gui")]
    model_list: super::model_list::ModelList::None { why: "its models come in the answer to a new session, so asking for them would leave a session in the person's list" },
    screen_only: &[],
};
