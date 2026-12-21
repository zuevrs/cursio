//! Vendor specification for omp (Oh My Pi).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

use super::draft_frame::{DraftFrame, Edge, Placeholder};
use super::{FailureCause, McpConfigShape, SessionFold, VendorAcpQuirks, VendorId, VendorSessionStore, VendorSpec};
use crate::sessions::{
    ByModel, HEAD, Homes, Past, Product, Reach, Usage, add_part, asked, count, head_lines, last_words,
    model_named, parts_of, title_of, within, written_lately,
};

pub struct OmpSessions;
pub static SESSIONS: OmpSessions = OmpSessions;

pub struct OmpQuirks;
pub static QUIRKS: OmpQuirks = OmpQuirks;

/// Plain-language replacement for omp's internal `"Standard ACP headless mode"` description
/// on the `"default"` mode (`@oh-my-pi/pi-coding-agent/src/modes/acp/acp-agent.ts:1830,1846-1868`,
/// where `"default"` disables read-only plan mode and leaves normal editing and tool execution on).
pub const OMP_DEFAULT_MODE_NOTE: &str = "Full tool access to edit files and run commands";

/// Explanatory note shown in the effort menu when `omp acp` reports only 2 thinking levels (`Off` and `Auto`).
pub const OMP_NON_REASONING_NOTE: &str = "This model has no thinking levels";

/// The id that omp's config keeps how freely it acts under (`omp config get tools.approvalMode`). omp does not tell a window this as an option of its session, so a Thread reads it from the config
/// and gives its chip the value as the mode (`chat_ui::omp_approval`).
pub const APPROVAL_MODE_KEY: &str = "tools.approvalMode";

/// What the card says of a value of omp's `tools.approvalMode`, which is the access of a Thread over omp's own protocol: the level of the same word after `--approval-mode`, for they are the same four values.
/// A value that no row names (a newer omp's) is `Unknown`, never the floor: it is not known to be as narrow as anything.
pub fn approval_level(value: &str) -> super::power::Level {
    POWER.words.iter().find(|word| word.flags.contains(&"--approval-mode") && word.value == Some(value)).map_or(super::power::Level::Unknown, |word| word.level)
}

/// Whether the words that started omp set its approval mode themselves: `--approval-mode`, the two flags that force it to `yolo`, and the plan flags that go on from the plan into a mode of their own
/// (`--plan-yolo`, `--plan-yolo-into`). omp's flag wins over its config for that run, so what the config holds is not what the Thread has, and nothing reads the config for such a Thread.
pub fn approval_pinned(command: &str) -> bool {
    command.split_whitespace().any(|word| {
        let word = word.trim_matches(|ch| ch == '"' || ch == '\'');
        let named = |flag: &str| word == flag || word.strip_prefix(flag).is_some_and(|rest| rest.starts_with('='));
        ["--approval-mode", "--plan-yolo-into"].iter().any(|flag| named(flag)) || ["--auto-approve", "--yolo", "--plan-yolo"].contains(&word)
    })
}

/// How long the engine holds a setting that omp's answer to a change still says the old value of, for omp's own `config_option_update`
/// (`old_value_in_change_answer`). The first real sweep of 2026-11-04 (row 19) read an update about 100 ms after the answer, by its report: no capture
/// of it is kept in this tree, and the tap of the real `omp --mode rpc` 18.14.0 the same day (`fix197`, b829) shows none: its answer to `set_model` says
/// the NEW model, and what the sweep read as an update was the bridge's own (it told the old options on `model_changed`, before the answer; it no longer
/// does, `OmpRpcBridge::options_may_lag`). So with real omp this hold does not fire; it is kept for an answer that does say the old value. 1.5 s is
/// fifteen times the 100 ms, room for a loaded machine, and short enough that an omp that never says it is believed, and the chip goes back, before
/// a person has looked away from it.
pub const CHANGE_UPDATE_WITHIN: Duration = Duration::from_millis(1500);

use super::effort_look::{EffortLook, Handle, Show};
/// What omp keeps of the seven kinds of the Customize view and where (`customize.rs`), from its own document (`omp_cfg.md`, lines 284 to 300): skills
/// from `<ancestor>/.omp/skills` and `~/.omp/agent/skills` (and the managed ones the agent learns), slash commands from `commands/*.md`, rules from
/// `rules/*.{md,mdc}` and a top-level `RULES.md`; after its own it reads the project folders of Claude Code and Codex (`.claude/skills`, `.codex/skills`). omp 19.3.0 took out its
/// discovery of Gemini CLI, Copilot, Cursor, Windsurf, VS Code and Cline and stopped importing other agents' user configuration (its changelog; in `src/discovery/` of 19.4.8
/// `claude.ts` and `codex.ts` scan the project's folders alone), which a place here cannot say by folder: a skill in `~/.claude/skills` still wears omp's mark. Its hook factories are the
/// scripts in `hooks/pre` and `hooks/post` (its own changelog: they "must live in `.omp/hooks/pre/` or `.omp/hooks/post/`", not in `hooks` itself),
/// its plugins the extension modules under `extensions`, and its subagents the markdown in `agents`, where `omp agents unpack` puts the bundled ones;
/// each below the agent's folder and below `.omp` of a project. What it also takes from the folders of other agents is not listed. omp needs no
/// hook of Cursio's.
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, Place, Shape, Spot, MD, MD_MDC, SCRIPTS};
    Customize {
        skills: Cell::Has(
            Place::of(&[
                // The older folder of omp comes first, as the scan of the `/` menu always read it.
                Spot::slash(Base::Home, ".omp/skills", Shape::SkillDirs),
                Spot::slash(Base::Agent, "skills", Shape::SkillDirs),
                Spot::slash(Base::Project, ".omp/skills", Shape::SkillDirs),
                Spot::new(Base::Agent, "managed-skills", Shape::SkillDirs),
            ])
            .also(&[VendorId::Claude, VendorId::Codex]),
        ),
        servers: Cell::Has(Place::FROM_CARD),
        rules: Cell::Has(Place::of(&[
            Spot::new(Base::Agent, "RULES.md", Shape::File),
            Spot::new(Base::Agent, "rules", MD_MDC),
            Spot::new(Base::Project, ".omp/rules", MD_MDC),
        ])),
        commands: Cell::Has(Place::of(&[Spot::new(Base::Agent, "commands", MD), Spot::new(Base::Project, ".omp/commands", MD)])),
        hooks: Cell::Has(Place::of(&[
            Spot::new(Base::Agent, "hooks/pre", SCRIPTS),
            Spot::new(Base::Agent, "hooks/post", SCRIPTS),
            Spot::new(Base::Project, ".omp/hooks/pre", SCRIPTS),
            Spot::new(Base::Project, ".omp/hooks/post", SCRIPTS),
        ])),
        subagents: Cell::Has(Place::of(&[Spot::new(Base::Agent, "agents", MD), Spot::new(Base::Project, ".omp/agents", MD)])),
        plugins: Cell::Has(Place::of(&[Spot::new(Base::Agent, "extensions", SCRIPTS), Spot::new(Base::Project, ".omp/extensions", SCRIPTS)])),
        unread: &[],
    }
};

/// What omp's own screen takes where Settings reaches it too (`own_screen`): `/logout` signs out; omp advertises `/mcp`, `/plugins` and `/forget-approvals`, so a Thread of it runs them as words.
const OWN_SCREEN: super::own_screen::OwnScreen = super::own_screen::OwnScreen {
    sign_out: super::own_screen::SignOut::Screen("/logout"),
    servers: super::own_screen::Way::Thread("/mcp"),
    plugins: super::own_screen::Way::Thread("/plugins"),
    rules: super::own_screen::Way::Unknown,
    hooks: super::own_screen::Way::Unknown,
    allowed: super::own_screen::Way::Thread("/forget-approvals"),
    tasks: super::own_screen::Way::Unknown,
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Omp,
    key: "omp",
    display_name: "omp",
    chip_label: "omp",
    tui_binary: "omp",
    binaries: &["omp"],
    aliases: &["oh-my-pi", "oh my pi"],
    default_acp_command: Some("omp --mode rpc"),
    starts_as_thread: true,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some(""),
    config_env_var: Some("PI_CODING_AGENT_DIR"),
    config_env_vars: &["OMP_CODING_AGENT_DIR", "PI_CODING_AGENT_DIR"],
    default_home_rel: ".omp/agent",
    keeps_local_session_files: true,
    link_keeps_address: false,
    elicit_other_suffix: Some("__other"),
    logo: "cursio/logo-omp.svg",
    mcp_config_rel: Some("mcp.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    mcp_entry_has_type: true,
    mcp_remote_url_key: "url",
    mcp_cli_setup: None,
    mcp_project_discovery_rels: &[".omp/mcp.json", ".omp/.mcp.json"],
    mcp_home_discovery_rels: &[".omp/agent/mcp.json", ".omp/agent/.mcp.json", ".omp/mcp.json"],
    mcp_has_embedded_projects_table: false,
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: true,
    can_take_session_start_hint: false,
    prompt_folders: &[],
    hooks: None,
    sessions: Some(&SESSIONS),
    acp_quirks: &QUIRKS,
    asked_sessions: None,
    mark: super::VendorMark {
        ink: super::MarkInk::Mono,
        source: "no icon of omp's is on this Mac: the site's icon is a gradient on a dark tile (assets/logos/NOTICE) and none could be sampled",
    },
    settings_sheet: None,
    // omp: gold, a choice of this table (omp's mark is black and white here, see `mark`); an orbit, as its pi goes round.
    effort_look: EffortLook {
        word: None,
        show: Show::Orbit,
        handle: Handle::Disc,
    },
    // The words of a start line that raise it, and what it is at least: `POWER` below (b191).
    power: POWER,
    // omp's own `omp update` reads the same npm package (omp's changelog: it reads `/<package>/latest` and falls back to GitHub).
    update_feed: super::update_feed::Feed::Npm("@oh-my-pi/pi-coding-agent"),
    // `omp --help` lists `update`: "Check for and install updates".
    update_line: Some("omp update"),
    update_major: None,
    // Its mode `plan`. omp's own words say it "drafts a plan to a markdown file before any code changes": the mode is read-only for the project, and
    // where that file is was not read (the caveat). It is true of `omp acp` ONLY: the fixtures are the session start of omp's ACP, which names the mode.
    // `omp --mode rpc`, the way a Thread runs omp first, names none and has no command that enters it (the mode belongs to omp's own screen), so a
    // side over rpc was refused whole by the engine (`hold_for_side`: "says no such setting, and not `plan` for its `mode`"), and never run in a mode
    // that is not there (fix170: it used to be asked as a `/plan` prompt, which omp's model answered as words, and the side was not read-only).
    // Since fix174 a program that Cursio starts in omp's place to read is held to reading by what omp is started WITHOUT: `omp --help` lists `--no-tools` ("Disable all
    // built-in tools") and `--no-extensions` ("Disable extension discovery"), both on that line (`flags`; the review of a change starts omp so), and the bridge tells the engine
    // the mode `plan` only for a start that has both (`OmpRpcBridge::config_options`). That the two flags leave omp nothing that changes a file (an MCP tool of Cursio's own
    // is not given to it: `--tools none`) was not run against a real omp: it is still owed.
    // A side question over omp's own protocol is not that program: omp answers it itself (`btw`, `answers_itself`), from the session as it stands and with the reply that is being
    // written in it, on a request of its own whose tool calls omp discards, and keeps the topics. The mode, the flags and the copy of the session's file are not used for it.
    side: Some(
        super::side::plan(
            "Read-only planning mode that drafts a plan to a markdown file before any code changes",
            "chat_options.rs, fixtures::omp_non_reasoning and omp_reasoning (the mode `plan` of `omp acp`); over `omp --mode rpc` `--no-tools --no-extensions` of omp's own `--help`",
            Some("over `omp --mode rpc` a program that reads runs with no tools and no extensions and is told the mode `plan` by Cursio, not by omp; only a real omp can prove that it then changes nothing"),
        )
        .with_flags(&["--no-tools", "--no-extensions"])
        .answering_itself()
        // Read from omp's own code (the source of 18.13.0), not from a run of omp: a side question is a request of its own over a snapshot of the session that includes the reply that is
        // being written, and the tool calls of that request are discarded.
        .seen_at_work("seen: omp's own side question reads the session with the reply that is being written in it (pi-coding-agent session/agent-session.ts, runEphemeralTurn and its snapshot, omp 18.13.0)"),
    ),
    // `omp acp` says `loadSession` and `sessionCapabilities.resume` (`traces/omp`), and omp's session files are read by `sessions`.
    wake: super::wake::Wake::Load,
    tools_door: super::ToolsDoor::Stdio,
    lacks_question_tool: false,
    install: &[super::first_hour::InstallWay { label: "bun", line: "bun install -g @oh-my-pi/pi-coding-agent", note: tr_const!("omp needs Bun 1.4.4 or later.") }],
    sign_in: "omp",
    known_bad: &[],
    // omp is a program that Bun runs, and from 19.1.0 it ends at once with its own refusal when the Bun that runs it is older than 1.4.4 (`acp::omp_bun`, read in its README): its bun
    // line has no use without a Bun, so the first screen, the band of a Thread and the Agents page say which one, beside the line (its way's `note`), as dsh's card says its Node.
    first_screen: super::first_hour::FirstScreen {
        gives: "Nothing to set up: it tells Cursio how it is by itself",
        tells_by_itself: true,
        takes_provider_keys: true,
        ..super::first_hour::FirstScreen::STANDARD
    },
    terminal_model_flag: Some("--model"),
    session: super::session_facts::SessionFacts {
        resume_words: &["omp", "--resume"],
        format: Some(crate::sessions::SessionFormat::Omp),
        fork: super::session_facts::ForkOnScreen::Acp,
        native_source: Some(crate::library::NativeSource::Omp),
        wire: "omp",
        // omp's `switch_session` takes the session's file and answers `cancelled` for one of another folder (`way_not_to_open`).
        in_a_thread: super::session_facts::InAThread::SameFolder,
        // Its sessions are files under `sessions/<the folder>` with the folder in their header, and its own `switch_session` refuses a session of another folder.
        in_another_folder: super::session_facts::InAnotherFolder::FiledByFolder,
        fork_at_a_message: false,
    },
    mcp_install: true,
    extension: None,
    hook_words: super::hook_words::HookWords::NONE,
    // omp 18.14.0 started in the person's HOME folder moves itself to `/tmp` before it does anything (its sessions are filed under `--private-tmp--`
    // with the header `cwd: /tmp`), and its own flag `--cwd=<dir>` is honoured (measured on 2026-11-02, C53 and C54, and the
    // probe of b714: HOME with `--cwd=<home>` files under the slot `-` with the home in the header). `acp/cli.rs::command_to_start` puts the flag in.
    launch_folder: super::launch_folder::LaunchFolder { leaves_home: true, flag: Some("--cwd") },
    own_places: &[],
    rpc_ui: Some(super::rpc_ui::RpcUi { flag: "--mode", plain: "rpc", word: "rpc-ui", source: "omp --help: --mode=<value> Output mode: text (default), json, rpc, acp, or rpc-ui (as 19.4.8 prints it, commands/launch-help.ts; 18.13.3 and 19.1.0 printed the list without acp)" }),
    refuses_programs: false,
    client_terminal: false,
    outer_session_env: &[],
    draft_frame: Some(&DRAFT_FRAME),
    // omp's `--help` does not list it, and its program answers `--version` all the same (`omp 1.4.2`, the line in the doc of `installed_in`): the check has read it so since build34.
    version_args: Some(&["--version"]),
    // Its own runtime starts slowly when the Mac is busy: its session came 14 to 17 s after the request on a loaded Mac against 4 s on a quiet one (fix209), and
    // a Thread that says `It has not answered yet` at 20 s says it of a start that is only slow.
    typical_start_secs: 45,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    // Its own `--help`: `--model=<value>` (line 10; its own example, line 86, is `omp --model opus`) and `--thinking=<value>`, "off, minimal, low, medium,
    // high, xhigh, max, auto" (line 45).
    // `typed`: what a person types by hand to narrow omp or to move where it keeps its things, as the same help words each (`--provider`, line 20; `--allow-home`, 25; `--profile`, 26: "an isolated
    // profile for auth, sessions, settings, and caches"; `--cwd`, 28; `--config`, 30; `--add-dir`, 31; `--session-dir`, 37; `--no-tools`, `--no-lsp` and `--no-pty`, 40-42; `--tools`, 43;
    // `--hook`, 49; `--extension`, 50; `--no-extensions`, 51; `--no-skills`, 52; `--skills`, 53; `--no-rules`, 54). NOT listed: `--api-key`, the prompts, the session's own flags, what ends a
    // screen (`--print`, `--mode`, `--export`) and `--external-thinking`, which its own help warns about.
    terminal_picks: super::terminal_picks::TerminalPicks {
        model: true,
        effort: Some(super::terminal_picks::EffortFlag { flag: "--thinking", key: None, levels: &["off", "minimal", "low", "medium", "high", "xhigh", "max", "auto"] }),
        typed: &[
            super::terminal_picks::valued("--provider"),
            super::terminal_picks::switch("--allow-home"),
            super::terminal_picks::valued("--profile"),
            super::terminal_picks::valued("--cwd"),
            super::terminal_picks::valued("--config"),
            super::terminal_picks::valued("--add-dir"),
            super::terminal_picks::valued("--session-dir"),
            super::terminal_picks::switch("--no-tools"),
            super::terminal_picks::switch("--no-lsp"),
            super::terminal_picks::switch("--no-pty"),
            super::terminal_picks::valued("--tools"),
            super::terminal_picks::valued("--hook"),
            super::terminal_picks::valued("--extension"),
            super::terminal_picks::valued("-e"),
            super::terminal_picks::switch("--no-extensions"),
            super::terminal_picks::switch("--no-skills"),
            super::terminal_picks::valued("--skills"),
            super::terminal_picks::switch("--no-rules"),
        ],
    },
    // No setting of omp's own was seen to force a level over a session's pick: Seen, not mended.
    forced_effort: None,
    // The plan's table (section 4): native on Windows. No page that was kept names its folders, so none is written.
    windows: super::windows::OnWindows::NATIVE,
    // `model_change` and `thinking_level_change` lines of its session file say the model and the level in force (the lines of pi are the same, with the model in two words).
    session_picks: super::session_picks::SessionPicks { record: Some(super::session_picks::Record::PiLines), mode: None },
    // Its session file is written as the session goes. Its `omp ps` lists the programs its daemon supervises (an IDA host, a background command), not
    // sessions, and the lease that says which sessions a running omp owns is probed by omp's own code: neither is read here (build272).
    running: Some(crate::sessions::Reader { way: crate::sessions::Way::Files, read: omp_running }),
    mode_look: MODE_LOOK,
    // `omp ps` lists the programs its daemon supervises, not sessions, and no command opens a second screen onto a session that runs (`screens.tsv` of build273).
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another omp on it" },
    air: &[],
    // `omp models --json` prints one line of JSON and starts no session (its own `omp models --help`). Not a one-shot: the recorded `session/list` right after a `session/new`
    // answers one session and omp has no `session/delete`, so a one-shot would leave a row in the Sessions panel.
    model_list: super::model_list::ModelList::Command { argv: &["models", "--json"], parse: super::model_list::Parse::OmpJson },
    // What omp's own screen has and its RPC mode, the way a Thread of omp talks to it, does not answer: typed as words these went to the model as a prompt. The window says
    // where the screen is and leaves what was typed in the field, since nothing was done with it (`chat_offer::said`). Not `/btw`, which the window's own side answers first
    // (`Builtin::Side`).
    // `schedule` (omp 19.4.0) and `secrets` (19.4.2) are the two that came since: omp's source gives each a handler for its screen only (`handleTui`, no `handle`), and its RPC mode
    // sends a name with no `handle` on to the model as words (`executeAcpBuiltinSlashCommand` of 19.4.8: "matched a TUI-only entry; the caller should forward the input as a prompt").
    screen_only: &[
        "collab", "join", "leave", "copy", "open", "live", "record", "pause", "quit", "delete", "tan", "omfg", "cleanse", "debug", "exit",
        "plan-review", "vibe", "guided-goal", "loop", "queue", "agents", "git", "local", "hub", "skills", "seance", "schedule", "secrets",
    ],
    // omp signs in inside the Thread: its code to paste comes as the Thread's own question (`omp_rpc`'s `input` request), so there is nothing to send to a terminal.
    sign_in_route: super::SignInRoute::InThread,
    initialize_within_secs: None,
    // The start line that Cursio makes takes the briefing as a file on the flag that `omp --help` lists as adding "text or file contents to the system prompt"; a start typed by hand has the skill alone.
    own_screen: OWN_SCREEN,
    // omp's own screen takes `/exit` at its prompt and its session ends with the program: a real omp was ended by that line, and its own list of commands has `/quit` beside it (`screen_only` above).
    exit_line: Some("/exit"),
    delivery: super::delivery::Delivery::FIRST_TURN_AND_SKILL
        .with_flag("--append-system-prompt", "A start typed by hand has no flag, so omp has only the skill that Set up links into its folder of skills"),
    // The real `session/new` of omp 18.13.3 (2026-10-29), its real screens (18.16.0, and the eight composer shapes on 19.4.9) and real runs of the Thread's cells and of its RPC on 19.4.9 (2026-12-08 and 2026-12-09).
    tested_versions: Some(super::tested_versions::TestedVersions::between("18.13.3", "19.4.9")),
    profile_forms: None,
    restart_words: super::restart_words::OMP,
};

/// What kind each of omp's two modes is (`mode_look`): `plan` is "read-only planning mode that drafts a plan to a markdown file before any code changes" (its own words,
/// the frame of `chat_options.rs`); `default` is "standard ACP headless mode", which says nothing of what is asked. After them stand the four values of `tools.approvalMode`, which a
/// Thread gives its chip as its mode (`chat_ui::omp_approval`) and which omp's own table of them words as what each auto-approves: `always-ask` reads by itself and asks before a write and a
/// command, `always-ask-cached` asks so and also before it reads a file it has not been granted, `write` reads and writes by itself and asks before a command, `yolo` asks about nothing.
const MODE_LOOK: super::mode_look::ModeLook = {
    use super::mode_look::ModeKind::*;
    super::mode_look::ModeLook {
        modes: &[("default", Other), ("plan", Plan), ("always-ask", AsksFirst), ("always-ask-cached", AsksFirst), ("write", EditsOnly), ("yolo", FullAccess)],
        others: &[],
    }
};

/// omp's reader of what runs now: the clock of its session files (`sessions::write_clock`).
fn omp_running(look: &crate::sessions::Look) -> crate::sessions::Reading {
    crate::sessions::write_clock(crate::sessions::Product::Omp, look)
}

/// How omp says No at a permission ask: its dialog has no numbers, two lines, `Approve` and `Deny`, and the refusing one is `Deny`. It is found by
/// that word on the helper's screen (`vendors::refusal`, `Server::plugin_deny`).
pub const REFUSAL: super::refusal::Refusal = super::refusal::Refusal::of(&["Deny"]);

/// How omp's own screen draws what is typed and not sent (`draft_frame`, `fix203` t8c; read on the real screens of omp 18.16.0 that were captured on
/// 2026-11-05, `real_screens/omp-18.16.0_*`): between two rules as wide as the screen, a `❯` and a plain space before the first row and two columns
/// of indent before the rest, and ONE row of its own under the lower rule (the status line: the model, the folder, how much of the context is used).
/// omp completes the word that is being typed in a dim colour that the text of the screen does not keep: after `half typed again` the screen says
/// `half typed against`, and a reader of the text alone would carry the person a word that he never wrote. So this card is `ghost`: it is read only
/// with the cursor, which stands right after the typed words and ends them (`draft_frame::at_cursor`), and a screen on which the cursor is not found
/// in the box gives nothing. Its empty box is the mark alone. The words that stand for a long paste are named from pi's own editor (`[paste #1 ...`),
/// as a precaution and not seen on omp: no capture of a paste into omp is kept, and a wrong name here costs nothing (nobody types it). The words of
/// `elsewhere` are the generic ones of a menu, also not seen on omp: a screen that has one in its last rows gives nothing.
///
/// That was the one shape that omp 18.16.0 drew. omp has eight (`composer.shape`) and has drawn `band` by default since 19.0.0, which has no rule and no angle: a status band over
/// a row that begins with a corner. The card reads every one of them (`Edge::Composer`, told by what each draws: `draft_frame::composer`; omp 19.4.9 in all eight, four states
/// each, `omp_shapes/`). The `marks` and the `indent` are those of the old shape (`claude`, two rules and the heavy angle), which is still read as it was; the others carry their own.
/// An empty box has a hint at its right end, `shift-tab to change thinking effort` in the glyphs of those two keys, that is not words and is left out by the cursor, which stands at
/// the start of an empty box; the placeholder names it too, for a cursor that stands further along.
pub const DRAFT_FRAME: DraftFrame = DraftFrame {
    edge: Edge::Composer,
    marks: &["\u{276f}"],
    indent: 2,
    foot: &[],
    status_row: false,
    foot_rows: 1,
    ghost: true,
    placeholders: &[Placeholder::Line("\u{21e7}\u{21e5} to change thinking effort")],
    stands_for: &["[paste #", "[Image #"],
    elsewhere: &["to navigate", "enter to select", "enter to confirm", "esc to cancel", "(esc)"],
};

/// What the words of an omp start line mean for its power (`power`). It is at least `Safe`: `--approval-mode always-ask` is one of the three
/// values its help lists. What omp does when it is started plain is not read (the help names no default for `--approval-mode`, and the
/// card's own note says its default mode has "Full tool access to edit files and run commands", `OMP_DEFAULT_MODE_NOTE`): a plain start asks
/// for nothing, and as a Manager counts as `Safe`, as every agent with such a value does (`vendors/power.rs`). The words are from `omp --help` as
/// it was read on 2026-10-25 (b191); before that this card said nothing and every start of it was unknown. `--plan-yolo-into` is
/// named only inside the help line of `--plan-yolo`, with no line of its own, so it is not a word here. A row at `Safe` is a flag that is NAMED
/// and raises nothing, with its reason in `why`. Read again on 2026-10-28 (fix120, d2): `--approval-mode` now
/// lists a fourth value, `always-ask-cached`, and the help names `--allow-home` and `--add-dir`; all three are named and raise nothing. `--goal`
/// ("Start fresh in goal mode") and `--mode` (an OUTPUT mode: text, json, rpc) say nothing of power and are not words.
const POWER: super::power::PowerTable = super::power::PowerTable {
    floor: super::power::Level::Safe,
    words: &[
        super::power::PowerWord {
            flags: &["--auto-approve"],
            value: None,
            level: super::power::Level::Full,
            why: "`omp --help` (read on 2026-10-25): \"Auto-approve all tool calls (skip approval prompts)\"",
        },
        super::power::PowerWord {
            flags: &["--approval-mode"],
            value: Some("yolo"),
            level: super::power::Level::Full,
            why: "`omp --help` (read on 2026-10-25) lists yolo among the values of --approval-mode (always-ask, write, yolo)",
        },
        super::power::PowerWord {
            flags: &["--approval-mode"],
            value: Some("write"),
            level: super::power::Level::Edits,
            why: "`omp --help` (read on 2026-10-25) lists write among the values of --approval-mode (always-ask, write, yolo)",
        },
        super::power::PowerWord {
            flags: &["--approval-mode"],
            value: Some("always-ask"),
            level: super::power::Level::Safe,
            why: "not raised: the value of --approval-mode (`omp --help`, read on 2026-10-25) that is read as asking nothing of a cap",
        },
        super::power::PowerWord {
            flags: &["--plan-yolo"],
            value: None,
            level: super::power::Level::Edits,
            why: "`omp --help` (read on 2026-10-25): \"Force read-only plan mode at start, auto-approve the plan on the model's first resolve call, then switch to --plan-yolo-into to implement it\"",
        },
        super::power::PowerWord {
            flags: &["--plan"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `--plan=<value>` names a MODEL for planning (`omp --help`, read on 2026-10-25), not a read-only mode, whatever value it is given",
        },
        super::power::PowerWord {
            flags: &["--approval-mode"],
            value: Some("always-ask-cached"),
            level: super::power::Level::Safe,
            why: "not raised: `omp --help` (read on 2026-10-28) lists it beside always-ask among the values of --approval-mode (always-ask, always-ask-cached, write, yolo) and does not say what it caches; it is read as asking, as always-ask is, because a person's yes is asked before anything is kept, and that is for the owner to confirm",
        },
        super::power::PowerWord {
            flags: &["--allow-home"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `omp --help` (read on 2026-10-28): \"Allow starting in ~ without auto-switching to a temp dir\"; it decides where omp may start and not whether it asks",
        },
        super::power::PowerWord {
            flags: &["--add-dir"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `omp --help` (read on 2026-10-28): \"Add a workspace directory beyond the working directory (repeatable)\"; it widens where omp works and not whether it asks",
        },
    ],
    // What each mode of an omp Thread means (build76): the two that omp's own ACP says (`acp-agent.ts` `#getAvailableModes`, and the same words in
    // `chat_options.rs` fixtures `omp_reasoning` and `omp_non_reasoning`). Cursio's own RPC way of running omp offers NO mode since fix170
    // (`build_config_options_of`: omp's RPC has no command for one, and a `/plan` prompt was only words to its model), so a Thread over rpc has no
    // mode to read here; the two rows are for `omp acp`. Plan is the read-only mode. The default mode says nothing of approvals, which
    // `--approval-mode` sets above, so it is no statement and the start words decide.
    mode_power: &[
        super::power::ModePower {
            id: "default",
            name: "default",
            level: super::power::Level::Unknown,
            why: "no statement: \"Standard ACP headless mode\" (omp's own acp-agent.ts, and chat_options.rs fixture `omp_reasoning`) says nothing of approvals, which `--approval-mode` sets, so the start words decide",
        },
        super::power::ModePower {
            id: "plan",
            name: "plan",
            level: super::power::Level::Safe,
            why: "omp words it \"Read-only planning mode that drafts a plan to a markdown file before any code changes\" (omp's own acp-agent.ts, and chat_options.rs fixture `omp_reasoning`)",
        },
    ],
    bare: None,
    terminal_only: &[],
};

impl VendorSessionStore for OmpSessions {
    fn home_in<'a>(&self, homes: &'a Homes) -> &'a Path {
        &homes.omp
    }

    fn profile_sessions_dir(&self, dir: &Path) -> PathBuf {
        dir.join("sessions")
    }

    fn session_exists(&self, home: &Path, session_id: &str) -> bool {
        omp_session_exists(home, session_id)
    }

    fn sessions(&self, roots: &[PathBuf], home: &Path, now: SystemTime, going: bool, reach: Reach<'_>) -> Vec<Past> {
        omp_sessions(Product::Omp, roots, home, now, going, reach)
    }

    fn new_fold(&self) -> Box<dyn SessionFold> {
        Box::new(OmpFold::default())
    }

    fn handoff_line(&self, line: &Value, into: &mut crate::handoff::Builder) {
        omp_handoff_line(line, into);
    }

    fn made_in(&self, home: &Path, session_id: &str) -> Option<PathBuf> {
        let file = crate::acp::omp_copy::find(&self.profile_sessions_dir(home), session_id)?;
        crate::acp::omp_copy::header_cwd(&file)
    }
}

#[cfg(test)]
type TestOmpEnv = (PathBuf, Vec<(String, String)>, Option<PathBuf>);

#[cfg(test)]
thread_local! {
    static TEST_OMP_ENV: std::cell::RefCell<Option<TestOmpEnv>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn with_test_omp_env<T>(
    home: &Path,
    vars: &[(&str, &Path)],
    accounts_base: Option<&Path>,
    f: impl FnOnce() -> T,
) -> T {
    struct Reset(Option<TestOmpEnv>);
    impl Drop for Reset {
        fn drop(&mut self) {
            TEST_OMP_ENV.with(|cell| *cell.borrow_mut() = self.0.take());
        }
    }
    let state = (
        home.to_path_buf(),
        vars.iter().map(|(k, v)| ((*k).to_string(), v.to_string_lossy().into_owned())).collect(),
        accounts_base.map(Path::to_path_buf),
    );
    let prev = TEST_OMP_ENV.with(|cell| cell.borrow_mut().replace(state));
    let _reset = Reset(prev);
    f()
}

/// Where omp keeps its things: in the folder `OMP_CODING_AGENT_DIR` or `PI_CODING_AGENT_DIR` names, or
/// `agent` in the one `PI_CONFIG_DIR` names, or the active account profile (`accounts::active_env(Product::Omp)`),
/// or `.omp/agent` in the home folder.
pub fn omp_folder() -> PathBuf {
    omp_folder_for(None)
}

/// `omp_folder` for the work in `folder`: where the project of that folder has an account of its own (`accounts::use_for_project_in`), the folder of that account is where omp keeps its things for the
/// folder; everywhere else, and for no folder, it is the one in use.
pub fn omp_folder_for(folder: Option<&Path>) -> PathBuf {
    #[cfg(test)]
    if let Some((home, vars, accounts_base)) = TEST_OMP_ENV.with(|cell| cell.borrow().clone()) {
        let account = accounts_base
            .as_deref()
            .and_then(|base| crate::accounts::active_env_for_in(base, Product::Omp, folder, 0))
            .map(|(_, dir)| dir);
        return omp_folder_from(
            &home,
            |variable| vars.iter().find(|(k, _)| k == variable).map(|(_, v)| std::ffi::OsString::from(v)),
            account,
        );
    }
    omp_folder_from(
        &crate::procinfo::home().unwrap_or_default(),
        crate::moved_homes::var_os,
        crate::accounts::active_env_for(Product::Omp, folder).map(|(_, dir)| dir),
    )
}

pub fn omp_folder_from(
    home: &Path,
    env: impl Fn(&str) -> Option<std::ffi::OsString>,
    account_dir: Option<PathBuf>,
) -> PathBuf {
    let given = |variable: &str| env(variable).filter(|path| !path.is_empty());
    omp_folder_with(
        home,
        given("OMP_CODING_AGENT_DIR").or_else(|| given("PI_CODING_AGENT_DIR")),
        given("PI_CONFIG_DIR"),
        account_dir,
    )
}

pub fn omp_folder_with(
    home: &Path,
    agent_dir: Option<std::ffi::OsString>,
    config_dir: Option<std::ffi::OsString>,
    account_dir: Option<PathBuf>,
) -> PathBuf {
    if let Some(dir) = agent_dir.filter(|path| !path.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = config_dir.filter(|path| !path.is_empty()) {
        return home.join(PathBuf::from(dir)).join("agent");
    }
    if let Some(dir) = account_dir.filter(|path| !path.as_os_str().is_empty()) {
        return dir;
    }
    home.join(".omp").join("agent")
}

#[cfg(test)]
pub fn omp_folder_in(home: &Path, agent_dir: Option<std::ffi::OsString>, config_dir: Option<std::ffi::OsString>) -> PathBuf {
    omp_folder_with(home, agent_dir, config_dir, None)
}

/// Whether `session_id` exists under `home/sessions/*/*<session_id>*.jsonl` (returns `true` if `sessions/` is absent or empty).
pub(crate) fn omp_session_exists(home: &Path, session_id: &str) -> bool {
    let base = home.join("sessions");
    if !base.is_dir() {
        return true;
    }
    let Ok(entries) = std::fs::read_dir(&base) else {
        return true;
    };
    let mut any_files = false;
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Ok(files) = std::fs::read_dir(&dir) else {
            continue;
        };
        for f in files.flatten() {
            let p = f.path();
            if p.extension().and_then(|e| e.to_str()) == Some("jsonl") {
                any_files = true;
                if p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.contains(session_id))
                {
                    return true;
                }
            }
        }
    }
    !any_files
}

/// The name omp and pi give the folder that keeps the sessions of a folder: its path
/// without the ONE slash (or backslash) it begins with (their own code has `replace(/^[/\\]/, "")`, b4927), the slashes (and colons) as dashes, and
/// two dashes on each side (verified in a real Pi 0.73.1 run: `--private-tmp-pi-probe-work--`).
/// It is the only name pi makes, the one of omp 15 and older, and the one of a folder outside the person's home in every omp; omp 18.20 and later
/// name a folder under home another way (`home_folder`), so this is no longer the only name that an omp folder of sessions has.
pub fn project_folder(root: &Path) -> String {
    let path = root.to_string_lossy();
    let path = path.strip_prefix(['/', '\\']).unwrap_or(&path);
    let path: String = path.chars().map(|c| if matches!(c, '/' | '\\' | ':') { '-' } else { c }).collect();
    format!("--{path}--")
}

/// The name omp 18.20 and later give the folder that keeps the sessions of a folder under the person's home: a dash, then the path below home with its
/// slashes (and colons) as dashes, so that home itself is `-`, `~/Projects` is `-Projects` and `~/.bb/work` is `-.bb-work`. None where `root` is not
/// under `home`: its folder has the `--path--` name of `project_folder`, as it has for pi and in omp 15 and older.
pub fn home_folder(root: &Path, home: &Path) -> Option<String> {
    let (root, home) = (root.to_string_lossy(), home.to_string_lossy());
    let below = if crate::os_fs::same_place(Path::new(&*root), Path::new(&*home)) { "" } else { crate::os_paths::inside(&root, &home)? };
    let below: String = below.trim_end_matches(['/', '\\']).chars().map(|c| if matches!(c, '/' | '\\' | ':') { '-' } else { c }).collect();
    Some(format!("-{below}"))
}

/// The name, among those that `home_folder` makes, that stands for a project at `root` in the folders of omp's sessions: the one `home_folder` gives it
/// where it is under `home`, and `-` where it is home itself or holds it (every folder named by a path below home is then inside the project). None for a
/// project that is not rooted, or that has no place in home.
fn home_name_of(root: &Path, home: &Path) -> Option<String> {
    if !crate::os_paths::is_rooted(&root.to_string_lossy()) {
        return None;
    }
    if crate::os_fs::is_within(home, root) { Some("-".to_string()) } else { home_folder(root, home) }
}

/// Whether `name`, a folder of omp's `sessions`, is the folder that `own` (a name from `home_name_of`) says, or one of a folder inside it: the name
/// itself, or the name and a dash and more. The second may as well be the folder of a place beside it that begins with the same words (`~/Projects-two`
/// next to `~/Projects`), which the header of each session tells apart, as it does for the other names. `-` is home, and every name made from a path
/// below home is in it: any that is not the `--path--` kind of a place outside home.
fn in_home_folder(name: &str, own: &str) -> bool {
    if own == "-" {
        return name.starts_with('-') && !is_outside_name(name);
    }
    super::after_name(name, own) == Some("") || super::after_name(name, &format!("{own}-")).is_some()
}

/// Whether `name` is made as `project_folder` makes one, two dashes on each side of a path.
fn is_outside_name(name: &str) -> bool {
    name.len() >= 4 && name.starts_with("--") && name.ends_with("--")
}

/// The newest sessions of omp, or of pi, in EVERY folder of `home/sessions` (the list of all projects, `/resume` in omp's own screen),
/// at most `most` of them, newest first. The folders are only listed and the files' times read: a head is read for the `most` newest.
pub(crate) fn omp_every_session(product: Product, home: &Path, now: SystemTime, going: bool, reach: Reach<'_>, most: usize) -> Vec<Past> {
    let folders = match std::fs::read_dir(home.join("sessions")) {
        Ok(folders) => folders,
        Err(error) => {
            crate::sessions::unlisted(product.name(), &home.join("sessions"), &error);
            return Vec::new();
        }
    };
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    for folder in folders.flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir())) {
        let Ok(inside) = std::fs::read_dir(folder.path()) else { continue };
        files.extend(
            inside
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
                .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("jsonl"))
                .filter(|entry| entry.path().file_stem().and_then(|stem| stem.to_str()).is_some_and(|stem| reach.names(stem, &['_'])))
                .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path()))),
        );
    }
    files.sort_by_key(|file| std::cmp::Reverse(file.0));
    let mut found = Vec::new();
    let mut continued = std::collections::HashSet::new();
    for (at, path) in files.into_iter().take_while(|(at, _)| reach.takes(*at)) {
        if found.len() >= most {
            break;
        }
        // Being written to: that session is going on. Its head is read all the same, for the file that it goes on with is the conversation's row.
        let going_on = !going && written_lately(at, now);
        let Some(head) = omp_head_to(&path, product, reach.head()) else { continue };
        continued.extend(head.continues.clone().filter(|_| product == Product::Omp));
        if going_on {
            continue;
        }
        let (Some(id), Some(cwd), Some(title)) = (head.id, head.cwd, head.title) else { continue };
        found.push(Past { product, id, title, cwd, at, file: Some(path), archived: false, named: false });
    }
    one_row_to_a_conversation(found, &continued)
}

/// The sessions without the ones that another file goes on with: omp 19 writes a conversation on in a NEW file (a header with `continuationOf`) when the file it was
/// in is held by another program, so one conversation is in two files or more, and the list has ONE row for it: the newest file's, with its title and its time. `continued` is
/// every id that some header read says a file goes on with, the file of a session that is being written to included.
fn one_row_to_a_conversation(found: Vec<Past>, continued: &std::collections::HashSet<String>) -> Vec<Past> {
    if continued.is_empty() {
        return found;
    }
    found.into_iter().filter(|past| !continued.contains(&past.id)).collect()
}

/// The sessions of omp, or of pi, of a project that are not being written to. Both keep
/// each one as `<time>_<id>.jsonl` in `sessions/<project_folder>/` (verified in Pi 0.73.1:
/// `2026-10-18T17-06-02-445Z_01a14ffa-3e4a-75ce-9d6b-8ee87c471914.jsonl`); omp 18.20 and later name that folder by the path below the person's home
/// where the project is under it (`home_folder`), and the person's home is `procinfo::home()`, as everywhere else. omp writes its
/// own `title` record on the first line and `session` on the second; pi begins with `session`
/// (`version: 3`, `id`, `timestamp`, `cwd`) on the first line and has no `title` line.
pub(crate) fn omp_sessions(product: Product, roots: &[PathBuf], home: &Path, now: SystemTime, going: bool, reach: Reach<'_>) -> Vec<Past> {
    let folders = match std::fs::read_dir(home.join("sessions")) {
        Ok(folders) => folders,
        Err(error) => {
            crate::sessions::unlisted(product.name(), &home.join("sessions"), &error);
            return Vec::new();
        }
    };
    let own: Vec<String> = roots.iter().map(|root| project_folder(root)).collect();
    // omp 18.20 and later name the folder of a place under the person's home by the path below home (`home_folder`), and have only a place outside
    // home in the `--path--` form; the old form is still read, for omp 15 and older and for a place outside home. pi has the old form alone.
    let under_home: Vec<String> = match crate::procinfo::home() {
        Some(person) if product == Product::Omp => roots.iter().filter_map(|root| home_name_of(root, &person)).collect(),
        _ => Vec::new(),
    };
    // The folder of the project itself, and the ones of the folders in it (which begin with the same words,
    // and may be those of another project: the folder a session says it was in tells).
    let mine: Vec<PathBuf> = folders
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            // The letters of the name are told apart by their case on a Unix and not on Windows (`after_name`, build228 t5).
            own.iter().any(|own| super::after_name(&name, own) == Some("") || super::after_name(&name, &format!("{}-", own.strip_suffix("--").unwrap_or(own))).is_some())
                || under_home.iter().any(|own| in_home_folder(&name, own))
        })
        .map(|entry| entry.path())
        .collect();
    // The files of every folder of the project, and the newest of them as many as `reach.files` says: the bound is for the PROJECT, as
    // Claude Code's is (build164 s2), and only the files' times are read of the rest.
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    for folder in mine {
        let listing = match std::fs::read_dir(&folder) {
            Ok(listing) => listing,
            Err(error) => {
                crate::sessions::unlisted(product.name(), &folder, &error);
                continue;
            }
        };
        files.extend(
            listing
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
                .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("jsonl"))
                .filter(|entry| entry.path().file_stem().and_then(|stem| stem.to_str()).is_some_and(|stem| reach.names(stem, &['_'])))
                .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path()))),
        );
    }
    files.sort_by_key(|file| std::cmp::Reverse(file.0));
    let mut found = Vec::new();
    let mut continued = std::collections::HashSet::new();
    for (at, path) in files.into_iter().take_while(|(at, _)| reach.takes(*at)).take(reach.files) {
        // Being written to: that session is going on. Its head is read all the same, for the file that it goes on with is the conversation's row.
        let going_on = !going && written_lately(at, now);
        let Some(head) = omp_head_to(&path, product, reach.head()) else { continue };
        continued.extend(head.continues.clone().filter(|_| product == Product::Omp));
        if going_on {
            continue;
        }
        let (Some(id), Some(cwd), Some(title)) = (head.id, head.cwd, head.title) else { continue };
        if !within(roots, &cwd) {
            continue;
        }
        found.push(Past { product, id, title, cwd, at, file: Some(path), archived: false, named: false });
    }
    one_row_to_a_conversation(found, &continued)
}

/// What the first lines of a session of omp or pi say: its id and where it was, and
/// a title: the name it was given, else the one omp wrote for it, else what was asked first.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct OmpHead {
    pub(crate) id: Option<String>,
    pub(crate) cwd: Option<PathBuf>,
    pub(crate) title: Option<String>,
    /// The id of the session whose conversation this file goes on with, as omp 19 writes it into the header (`continuationOf`): the file that a session was
    /// written on in when the first was held by another program. A copy that Cursio makes for a fork or a side says `parentSession` and is no such file.
    pub(crate) continues: Option<String>,
}

/// What is verified of pi from a real Pi 0.73.1 session (`src/sessions/pi_0.73.1_real_session.jsonl`) and from
/// `@mariozechner/pi-coding-agent`'s `docs/session.md`: each line is a JSON record with a `type`; the header is the
/// `session` record on line 1 (`version: 3`, `id`, `timestamp`, `cwd`; omp's is on line 2 after its own `title` record);
/// followed by `model_change`, `thinking_level_change`, and `message` records (`message.role` `"user"` or `"assistant"`
/// with `content: [{"type": "text", "text": "..."}]`); pi has no `title` record, so its title comes from the first user
/// `message` unless a `session_info` record (`{"type": "session_info", "id": ..., "name": "..."}`, documented in `session.md`)
/// gives a display name, the last non-empty one winning. Still not seen in a real Pi session file: `thinking` blocks in
/// assistant content, `compaction` / `branch_summary` records, and tree branches (`parentId` forks).
pub(crate) fn omp_head(path: &Path, product: Product) -> Option<OmpHead> {
    omp_head_to(path, product, HEAD)
}

/// The same, reading no more than `limit` bytes of the file. What a list's head says of a file is kept while the file is as it was (`head_index`, which is told to begin again
/// when this says more or says it otherwise); the longer read of one session is not.
pub(crate) fn omp_head_to(path: &Path, product: Product, limit: u64) -> Option<OmpHead> {
    if limit == HEAD {
        let kind = if product == Product::Pi { "pi" } else { "omp" };
        return crate::sessions::head_index::cached(kind, path, || read_omp_head(path, product, limit));
    }
    read_omp_head(path, product, limit)
}

fn read_omp_head(path: &Path, product: Product, limit: u64) -> Option<OmpHead> {
    let mut head = OmpHead { id: None, cwd: None, title: None, continues: None };
    let mut asked_first = None;
    let mut named = None;
    for line in head_lines(path, limit)? {
        // What is wanted is known but for a name, which a record of its own can still give later in the file: it is
        // looked for by its word, before a line is read as a record.
        if head.id.is_some() && head.cwd.is_some() && (head.title.is_some() || asked_first.is_some()) {
            if product != Product::Pi {
                break;
            }
            if !line.contains("\"session_info\"") {
                continue;
            }
        }
        let Ok(report) = serde_json::from_str::<Value>(&line) else { continue };
        match report.get("type").and_then(Value::as_str) {
            Some("title") => {
                head.title = report.get("title").and_then(Value::as_str).and_then(title_of);
            }
            Some("session") => {
                head.id = report.get("id").and_then(Value::as_str).map(str::to_string);
                head.cwd = report.get("cwd").and_then(Value::as_str).filter(|cwd| crate::os_paths::is_rooted(cwd)).map(PathBuf::from);
                head.continues = report.get("continuationOf").and_then(Value::as_str).filter(|of| !of.is_empty()).map(str::to_string);
            }
            Some("session_info") if product == Product::Pi => {
                named = report.get("name").and_then(Value::as_str).and_then(title_of);
            }
            Some("message") if asked_first.is_none() => {
                let message = report.get("message");
                if message.and_then(|message| message.get("role")).and_then(Value::as_str) == Some("user") {
                    asked_first = message.and_then(|message| message.get("content")).and_then(asked);
                }
            }
            _ => {}
        }
    }
    head.title = named.or(head.title).or(asked_first);
    Some(head)
}

/// omp and pi say what each assistant message used in `message.usage` (`input`, `output`, `cacheRead`, `cacheWrite`,
/// and `cost.total` when recorded; verified in a real Pi 0.73.1 session in `src/sessions/pi_0.73.1_real_session.jsonl`).
#[derive(Clone, Default)]
pub(crate) struct OmpFold {
    all: Usage,
    any: bool,
    cost_nanos: u64,
    /// What each model used, by the name the messages say (none: the messages that say none).
    parts: Vec<ByModel>,
    said: Option<String>,
}

impl OmpFold {
    pub(crate) fn fold_line(&mut self, text: &str) {
        if !text.contains("\"usage\"") {
            return;
        }
        let Ok(line) = serde_json::from_str::<Value>(text) else { return };
        let Some(message) = line.get("message").filter(|_| line.get("type").and_then(Value::as_str) == Some("message")) else {
            return;
        };
        if message.get("role").and_then(Value::as_str) != Some("assistant") {
            return;
        }
        let Some(usage) = message.get("usage") else { return };
        self.any = true;
        let wrote = count(usage, "cacheWrite");
        let used = Usage {
            fresh: count(usage, "input").saturating_add(wrote),
            out: count(usage, "output"),
            cached: count(usage, "cacheRead"),
            // omp and pi say ONE count for what was put into the cache, not how long it is kept. It is priced as a write of five minutes, the
            // short kind, 1.25 times the input (the price that omp's own list of models gives beside the input price, `acp::omp_facts`),
            // and not as plain input.
            wrote_5m: wrote,
            ..Default::default()
        };
        self.all.add(used);
        if let Some(total) = usage
            .get("cost")
            .and_then(|cost| cost.get("total"))
            .and_then(Value::as_f64)
            .filter(|total| total.is_finite() && *total > 0.0)
        {
            self.cost_nanos = self.cost_nanos.saturating_add((total * 1_000_000_000.0).round() as u64);
        }
        let model = message.get("model").and_then(Value::as_str).and_then(model_named).map(str::to_string);
        add_part(&mut self.parts, model, used);
        if let Some(words) = message.get("content").and_then(last_words) {
            self.said = Some(words);
        }
    }

    pub(crate) fn snapshot(&self) -> (Option<Usage>, Vec<ByModel>, Option<String>, u64) {
        let models = parts_of(self.parts.iter().map(|part| (part.model.clone(), part.usage)));
        (self.any.then_some(self.all), models, self.said.clone(), self.cost_nanos)
    }
}

impl SessionFold for OmpFold {
    fn line(&mut self, text: &str) {
        self.fold_line(text);
    }

    fn done(self: Box<Self>) -> (Option<Usage>, Vec<ByModel>, Option<String>) {
        let (usage, models, said, _) = self.snapshot();
        (usage, models, said)
    }
}

pub(crate) fn omp_handoff_line(line: &Value, into: &mut crate::handoff::Builder) {
    let kind = line.get("type").and_then(Value::as_str).unwrap_or_default();
    if kind != "message" {
        return;
    }
    let message = line.get("message").unwrap_or(&Value::Null);
    match message.get("role").and_then(Value::as_str) {
        Some("user") => {
            let said = crate::handoff::words_of(message.get("content").unwrap_or(&Value::Null));
            if !said.trim().is_empty() && !crate::handoff::is_added(&said) {
                into.asked(&said);
            }
        }
        Some("assistant") => {
            let parts = message.get("content").and_then(Value::as_array).cloned().unwrap_or_default();
            for part in &parts {
                match part.get("type").and_then(Value::as_str) {
                    Some("text") => into.said(part.get("text").and_then(Value::as_str).unwrap_or_default()),
                    Some("toolCall") => {
                        let name = part.get("name").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
                        let arguments = part.get("arguments").unwrap_or(&Value::Null);
                        if matches!(name.as_str(), "edit" | "write" | "ast_edit")
                            && let Some(path) = ["path", "file_path", "file"]
                                .iter()
                                .find_map(|key| arguments.get(*key).and_then(Value::as_str))
                            && !crate::acp::omp_rpc::is_omp_uri(path)
                        {
                            into.edited(path);
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

// ---- omp ACP quirks (echo/wall-time/exit stripping, sign-in detection, presets, roles, mid-turn steer/follow-up)

use super::VendorSlashOutcome;
use crate::chat;

const INTERNAL_ERROR: i64 = -32603;

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str()
}

fn words_of(block: &Value) -> Option<&str> {
    match text(block, "type") {
        Some("content") => block.get("content").and_then(|inner| text(inner, "text")),
        Some("text") => text(block, "text"),
        _ => None,
    }
}

fn text_block(words: &str) -> Value {
    json!({"type": "content", "content": {"type": "text", "text": words}})
}

/// A whole number that an exit code can be. A program of Windows ends with 32 bits, which omp (written in JavaScript) says as the unsigned number they are (3221225477 for a crash, 0xC0000005)
/// where a program of Rust says -1073741819: the same code, read as the signed number that the card shows (b3028, as `acp::dialect::whole` reads it).
fn whole(value: &Value) -> Option<i32> {
    let number = value.as_i64().or_else(|| value.as_f64().filter(|number| number.fract() == 0.0).map(|number| number as i64))?;
    i32::try_from(number).ok().or_else(|| u32::try_from(number).ok().map(|code| code as i32))
}

/// The two ways that `Command exited with code N` can spell a code that is read as `code`: the signed number, and the unsigned one that omp says for a code of Windows above `i32::MAX`.
fn spellings(code: i32) -> [String; 2] {
    [code.to_string(), (code as u32).to_string()]
}

fn shared(raw: &Value) -> bool {
    ["exitCode", "exit_code", "stdout", "stderr", "output_for_prompt"].iter().any(|key| raw.get(key).is_some())
        || raw.get("signal").is_some_and(|signal| !signal.is_null())
        || raw.get("timed_out") == Some(&Value::Bool(true))
}

/// The words with which omp, when nothing is signed in, begins what it says is wrong with a prompt (in `data.details` of an
/// internal error): no model is chosen, or the provider of the one that is has no key.
const SIGNED_OUT: [&str; 2] = ["No model selected.\n\nUse /login", "No API key found for "];

/// Whether an agent's refusal of a prompt says that nothing is signed in (omp's way of saying it).
pub(crate) fn signed_out(code: i64, data: Option<&Value>) -> bool {
    code == INTERNAL_ERROR
        && data
            .and_then(|data| text(data, "details"))
            .is_some_and(|details| SIGNED_OUT.iter().any(|prefix| details.starts_with(prefix)))
}

/// What omp wrote behind a command's output: the line of how it exited (where the result says the same code, so that output that
/// only looks like it is left alone) and the line of how long it took (omp times what it runs in the foreground). omp 19.3.0 bracketed
/// both (`[exit code 3]`, `[took 1.23s]`) in place of `Command exited with code 3` and `Wall time: 1.23 seconds`; both wordings are read, since the
/// agent that a person runs is whichever omp they have. `took` is true only where the result says that the notice was written (`wallTimeNoticeEmitted`:
/// omp leaves it out under a second), so a program's own last line of the same shape stays.
fn without_notices(printed: &str, exit: Option<i32>, timed: bool, took: bool) -> String {
    let mut rest = printed;
    loop {
        if let Some(code) = exit
            && let Some(before) = spellings(code).iter().find_map(|spelled| {
                rest.strip_suffix(&format!("\n\nCommand exited with code {spelled}")).or_else(|| rest.strip_suffix(&format!("\n\n[exit code {spelled}]")))
            })
        {
            rest = before;
        } else if timed && let Some(before) = before_wall_time(rest) {
            rest = before;
        } else if took && let Some(before) = before_took_notice(rest) {
            rest = before;
        } else {
            return rest.to_string();
        }
    }
}

/// Whether `number` is a plain count of seconds: digits, and a point with digits after it.
fn plain_seconds(number: &str) -> bool {
    let (whole, fraction) = match number.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (number, None),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    digits(whole) && fraction.is_none_or(digits)
}

/// The text up to a closing `\n\nWall time: 0.4 seconds`, if it has one.
fn before_wall_time(printed: &str) -> Option<&str> {
    const MARK: &str = "\n\nWall time: ";
    let at = printed.rfind(MARK)?;
    let number = printed[at + MARK.len()..].strip_suffix(" seconds")?;
    plain_seconds(number).then(|| &printed[..at])
}

/// The text up to a closing `\n\n[took 1.23s]` (omp 19.3.0's `formatWallTimeNotice`: two decimals), if it has one.
fn before_took_notice(printed: &str) -> Option<&str> {
    const MARK: &str = "\n\n[took ";
    let at = printed.rfind(MARK)?;
    let number = printed[at + MARK.len()..].strip_suffix("s]")?;
    plain_seconds(number).then(|| &printed[..at])
}

/// What omp's `bash` writes where a command printed nothing: a line of its own, which is no output.
const NO_OUTPUT: &str = "(no output)";

/// omp says a command in `content` as an echo of it (`$ ./run`) and then what it printed; the same text is in `rawOutput.content`,
/// with the code in `rawOutput.details`, where a zero is left out. The echo and the notices are not what it printed. Over `omp --mode rpc`, the road that a Thread
/// takes first, there is no echo: the result stands alone, and it is omp's `bash` where the call was given a command and the details carry what only that tool puts there
/// (the time it took or the code it ended with). Its line for no output is not what the command printed either.
pub(crate) fn omp_shell_output(content: &[Value], raw: &Value, input: Option<&Value>, status: &str) -> Option<(Vec<Value>, Option<i32>)> {
    let echo = content.first().and_then(words_of).filter(|echo| echo.starts_with("$ "));
    let results: Vec<&str> = raw
        .get("content")?
        .as_array()?
        .iter()
        .filter(|block| text(block, "type") == Some("text"))
        .filter_map(|block| text(block, "text"))
        .collect();
    let detail = |key: &str| raw.get("details").and_then(|details| details.get(key));
    // A result that begins with "$ " itself has no echo before it, and one in the shared words is as its agent said it.
    let echoed = echo.is_some_and(|echo| !results.contains(&echo));
    let alone = input.and_then(|input| text(input, "command")).is_some() && ["wallTimeMs", "exitCode"].iter().any(|key| detail(key).is_some_and(Value::is_number));
    if !(echoed || alone) || shared(raw) {
        return None;
    }
    let exit = detail("exitCode").and_then(whole);
    let timed = detail("wallTimeMs").and_then(Value::as_f64).is_some_and(|millis| millis >= 0.0);
    let took = timed && detail("wallTimeNoticeEmitted") == Some(&Value::Bool(true));
    let printed = without_notices(&results.join("\n"), exit, timed, took);
    let printed = if printed.trim() == NO_OUTPUT { String::new() } else { printed };
    // What else came with it stays; its own text is the one block that has what was printed.
    let mut kept: Vec<Value> = content[usize::from(echoed)..]
        .iter()
        .filter(|block| words_of(block).is_none_or(|words| !results.contains(&words)))
        .cloned()
        .collect();
    if !printed.trim().is_empty() {
        kept.push(text_block(&printed));
    }
    // A command that ran to its end in the foreground and says no code ended with 0. One that is still at it, was cut short, was
    // left running or is no process (a service that was started) says nothing of how it ended.
    let ended = status == "completed"
        && timed
        && detail("timedOut") != Some(&Value::Bool(true))
        && detail("signal").is_none_or(Value::is_null)
        && detail("async").is_none()
        && detail("service").is_none()
        && input.and_then(|input| input.get("async")) != Some(&Value::Bool(true));
    Some((kept, exit.or(ended.then_some(0))))
}

pub(crate) fn ensure_omp_role_commands(items: &mut Vec<chat::Command>) {
    const OMP_ROLE_COMMANDS: &[(&str, &str, &str)] = &[
        ("modelpreset", "Switch model role preset", "preset"),
        ("smol", "Set smol (fast/cheap) model role", "model"),
        ("slow", "Set slow (deep reasoning) model role", "model"),
        ("role", "Set a model role (default, smol, slow, plan, commit)", "role model"),
    ];
    for &(name, about, hint) in OMP_ROLE_COMMANDS {
        if !items.iter().any(|c| c.name == name) {
            items.push(chat::Command {
                name: name.to_string(),
                about: about.to_string(),
                hint: Some(hint.to_string()),
            });
        }
    }
}

pub(crate) fn apply_omp_preset(value: &str) -> VendorSlashOutcome {
    match crate::acp::omp_rpc::OmpModelConfig::apply_preset(value) {
        Ok(Some(preset)) => VendorSlashOutcome {
            set_model: preset.default_model().map(str::to_string),
            set_preset: Some(preset.name.clone()),
            force_tell_settings: true,
            note: preset.note_summary(),
            bad: false,
        },
        Ok(None) => VendorSlashOutcome {
            set_model: None,
            set_preset: None,
            force_tell_settings: false,
            note: format!("Unknown omp model preset: {value}"),
            bad: true,
        },
        Err(err) => VendorSlashOutcome {
            set_model: None,
            set_preset: None,
            force_tell_settings: false,
            note: format!("omp config.yml was not updated: {}", crate::io_words::why(&err)),
            bad: true,
        },
    }
}

pub(crate) fn apply_omp_role(role: &str, model: &str) -> VendorSlashOutcome {
    match crate::acp::omp_rpc::OmpModelConfig::set_role(role, model) {
        Ok(cfg) => VendorSlashOutcome {
            set_model: (role == "default").then(|| model.to_string()),
            set_preset: cfg.active_preset(None).map(str::to_string),
            force_tell_settings: false,
            note: format!("Model role {role}: {model}"),
            bad: false,
        },
        Err(err) => VendorSlashOutcome {
            set_model: None,
            set_preset: None,
            force_tell_settings: false,
            note: format!("omp role {role} was not updated: {}", crate::io_words::why(&err)),
            bad: true,
        },
    }
}

pub(crate) fn try_omp_role_slash(line: &str) -> Option<VendorSlashOutcome> {
    let trimmed = line.trim();
    if !trimmed.starts_with('/') {
        return None;
    }
    let (cmd, rest) = match trimmed.find(char::is_whitespace) {
        Some(idx) => (&trimmed[..idx], trimmed[idx..].trim()),
        None => (trimmed, ""),
    };
    match cmd {
        "/modelpreset" => {
            if rest.is_empty() {
                let cfg = crate::acp::omp_rpc::OmpModelConfig::load();
                let note = if cfg.presets.is_empty() {
                    "No omp modelPresets defined in config.yml.".to_string()
                } else {
                    let names: Vec<&str> = cfg.presets.iter().map(|p| p.name.as_str()).collect();
                    let roles = crate::acp::omp_rpc::format_roles_map(&cfg.roles);
                    if roles.is_empty() {
                        format!("Available presets: {}", names.join(", "))
                    } else {
                        format!("Available presets: {} (current: {roles})", names.join(", "))
                    }
                };
                Some(VendorSlashOutcome {
                    set_model: None,
                    set_preset: None,
                    force_tell_settings: false,
                    note,
                    bad: false,
                })
            } else {
                Some(apply_omp_preset(rest))
            }
        }
        "/smol" | "/slow" => {
            let role = &cmd[1..];
            // omp's own `/slow` toggles its slow mode and takes `on` or `off` (its usage line since 19.4.2; `status` too until then): these are words for omp and no model, and written
            // as the role they would put `slow: on` in the person's config.yml. The line goes on to omp; a model after `/slow`, and a bare `/slow`, stay the window's role command.
            if role == "slow" && ["on", "off", "status"].iter().any(|word| rest.eq_ignore_ascii_case(word)) {
                return None;
            }
            if rest.is_empty() {
                let cfg = crate::acp::omp_rpc::OmpModelConfig::load();
                let current = cfg.roles.get(role).map(String::as_str).unwrap_or("unset");
                Some(VendorSlashOutcome {
                    set_model: None,
                    set_preset: None,
                    force_tell_settings: false,
                    note: format!("Model role {role}: {current}"),
                    bad: false,
                })
            } else {
                Some(apply_omp_role(role, rest))
            }
        }
        "/role" => {
            if rest.is_empty() {
                let cfg = crate::acp::omp_rpc::OmpModelConfig::load();
                let roles = crate::acp::omp_rpc::format_roles_map(&cfg.roles);
                let note = if roles.is_empty() {
                    "No omp modelRoles configured.".to_string()
                } else {
                    format!("Model roles: {roles}")
                };
                Some(VendorSlashOutcome {
                    set_model: None,
                    set_preset: None,
                    force_tell_settings: false,
                    note,
                    bad: false,
                })
            } else {
                let (role, model) = match rest.find(char::is_whitespace) {
                    Some(idx) => (&rest[..idx], rest[idx..].trim()),
                    None => (rest, ""),
                };
                if model.is_empty() {
                    let cfg = crate::acp::omp_rpc::OmpModelConfig::load();
                    let current = cfg.roles.get(role).map(String::as_str).unwrap_or("unset");
                    Some(VendorSlashOutcome {
                        set_model: None,
                        set_preset: None,
                        force_tell_settings: false,
                        note: format!("Model role {role}: {current}"),
                        bad: false,
                    })
                } else {
                    Some(apply_omp_role(role, model))
                }
            }
        }
        _ => None,
    }
}

/// What the Thread says to a message that begins with `!!`. On omp's own screen `!!command` runs a command and keeps its output out of what the model
/// reads (`!command` lets the model read it); omp 18.18.1 added the same to its RPC mode, as `excludeFromContext` on the command `bash`, which a runtime says it
/// takes with `supportsBashExcludeFromContext: true` in its `ready` frame (read in the source of omp 18.18.6; older runtimes say nothing and must not be sent it).
/// The Thread has no word for that yet, and what it did with the line was worse than nothing: the bridge takes off ONE `!` and runs `!command`, a command that
/// does not exist, and the failure goes into what the model reads, which is what `!!` is typed to avoid. So the line is left to omp's own screen, as the commands
/// that only that screen has are (`/hub`): it is not run, it is not sent, and the note says where it works and what a Thread does instead.
fn held_for_the_screen(line: &str) -> Option<VendorSlashOutcome> {
    line.trim_start().starts_with("!!").then(|| VendorSlashOutcome {
        set_model: None,
        set_preset: None,
        force_tell_settings: false,
        note: "!! is for omp's own screen, where a command's output stays out of what the model reads. In a Thread, !command runs it and the model reads what it prints.".to_string(),
        bad: false,
    })
}

/// The events of `omp --mode rpc` that the Thread has no word for, by their `type`: the frames of the recorded wire
/// (`src/acp/tests/wires/omp-18.13.3-rpc-pong.jsonl`) that `RpcEvent` does not read. The list is short on purpose: a name is added when an
/// event of omp is seen that the Thread has nothing to say of, and a test ties the list to that wire.
pub const UNWORDED_EVENTS: &[&str] = &["advisor_cost_changed"];

impl VendorAcpQuirks for OmpQuirks {
    fn is_signed_out_error(&self, code: i64, data: Option<&Value>) -> bool {
        signed_out(code, data)
    }

    /// What the provider answered omp's prompt with is `error.httpStatus` of omp's `prompt_result` (`rpc-types.ts`), which the bridge
    /// (`omp_rpc.rs`) passes as `data.httpStatus` and puts in the words as well. The statuses that say what a person does about it, and the
    /// ones that a service fails with; any other (a 403 or a 404 says too many things, and an unknown one nothing) leaves the failure to its words.
    fn failure_cause(&self, _code: i64, data: &Value) -> Option<FailureCause> {
        Some(match data.get("httpStatus")?.as_u64()? {
            401 => FailureCause::SignedOut,
            402 => FailureCause::PlanLimit,
            429 => FailureCause::RateLimit,
            500 | 502 | 503 | 504 | 520 | 522 | 524 | 529 => FailureCause::ServiceBusy,
            400 | 413 | 422 => FailureCause::BadRequest,
            _ => return None,
        })
    }

    fn unworded_events(&self) -> &'static [&'static str] {
        UNWORDED_EVENTS
    }

    fn normalize_shell_output(
        &self,
        content: &[Value],
        raw: &Value,
        input: Option<&Value>,
        status: &str,
    ) -> Option<(Vec<Value>, Option<i32>)> {
        omp_shell_output(content, raw, input, status)
    }

    fn learn_vendor_settings(
        &self,
        settings: &mut Vec<chat::Setting>,
        commands: &mut Vec<chat::Command>,
    ) -> bool {
        let omp_cfg = crate::acp::omp_rpc::OmpModelConfig::load();
        if omp_cfg.presets.len() >= 2 && !settings.iter().any(|s| s.id == "omp_preset") {
            let session_model = settings
                .iter()
                .find(|s| s.id == "model" || s.category == "model")
                .map(|s| s.current.as_str());
            let current = omp_cfg
                .active_preset(session_model)
                .unwrap_or_else(|| omp_cfg.presets[0].name.as_str())
                .to_string();
            let choices = omp_cfg
                .presets
                .iter()
                .map(|p| chat::Choose {
                    value: p.name.clone(),
                    name: p.name.clone(),
                    note: p.summary(),
                    group: String::new(),
                })
                .collect();
            settings.push(chat::Setting {
                id: "omp_preset".into(),
                name: "Preset".into(),
                category: "model_config".into(),
                current,
                choices,
                note: String::new(),
            });
        }
        let before_len = commands.len();
        ensure_omp_role_commands(commands);
        commands.len() != before_len
    }

    fn learn_vendor_commands(&self, items: &mut Vec<chat::Command>) {
        ensure_omp_role_commands(items);
    }

    fn change_vendor_setting(&self, id: &str, value: &str) -> Option<VendorSlashOutcome> {
        (id == "omp_preset").then(|| apply_omp_preset(value))
    }

    fn try_slash_command(&self, line: &str) -> Option<VendorSlashOutcome> {
        try_omp_role_slash(line).or_else(|| held_for_the_screen(line))
    }

    fn promote_queued_notice(&self, omp_rpc: bool, text: &str) -> Option<(&'static str, Value)> {
        (omp_rpc && !text.trim().is_empty()).then(|| ("omp/promote_queued_message", json!({"message": text})))
    }

    fn follow_up_notice(&self, omp_rpc: bool, text: &str) -> Option<(&'static str, Value)> {
        (omp_rpc && !text.trim().is_empty()).then(|| ("omp/follow_up", json!({"message": text})))
    }

    fn default_mode_note(&self, raw_note: &str) -> Option<&'static str> {
        (raw_note == "Standard ACP headless mode").then_some(OMP_DEFAULT_MODE_NOTE)
    }

    fn effort_levels_note(&self, levels_len: usize) -> Option<&'static str> {
        (levels_len == 2).then_some(OMP_NON_REASONING_NOTE)
    }

    /// What omp ended a turn with in C73 (2026-11-04, real omp, a router model of text only, a picture sent): the provider's 400, which omp hands on whole
    /// with the file of the request that it keeps. Its own list says `input: [text, image]` for such a model, so nothing said it before.
    fn text_only_failure_words(&self) -> &'static [&'static str] {
        &["allowed values: ['text']"]
    }

    fn old_value_in_change_answer(&self) -> Option<Duration> {
        Some(CHANGE_UPDATE_WITHIN)
    }
}

#[cfg(test)]
mod windows_exit_tests;

/// The two lines that omp 19.3.0 put in brackets behind a command's output, read beside the words they replaced.
#[cfg(test)]
mod bracketed_notices_tests;

/// What the row of a command says over `omp --mode rpc`, where the result comes with no echo of the command before it.
#[cfg(test)]
mod rpc_shape_tests;

/// What `/slow on` and `/slow off` are: omp's own slow mode, and no model to write into the config.
#[cfg(test)]
mod slow_mode_words_tests;

#[cfg(test)]
mod project_folder_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omp_quirks_notes_sign_in_and_shell_output_normalization() {
        assert_eq!(QUIRKS.default_mode_note("Standard ACP headless mode"), Some(OMP_DEFAULT_MODE_NOTE));
        assert_eq!(QUIRKS.default_mode_note("Other mode"), None);
        assert_eq!(QUIRKS.effort_levels_note(2), Some(OMP_NON_REASONING_NOTE));
        assert_eq!(QUIRKS.effort_levels_note(4), None);

        assert!(QUIRKS.is_signed_out_error(INTERNAL_ERROR, Some(&json!({"details": "No API key found for anthropic."}))));
        assert!(!QUIRKS.is_signed_out_error(-32600, Some(&json!({"details": "No API key found for anthropic."}))));

        let content = [text_block("$ ./run"), text_block("ok\n\nWall time: 0.2 seconds\n\nCommand exited with code 2")];
        let raw = json!({"content": [{"type": "text", "text": "ok\n\nWall time: 0.2 seconds\n\nCommand exited with code 2"}], "details": {"exitCode": 2, "wallTimeMs": 200}});
        let (kept, exit) = QUIRKS.normalize_shell_output(&content, &raw, None, "failed").unwrap();
        assert_eq!(exit, Some(2));
        assert_eq!(kept, vec![text_block("ok")]);
    }

    #[test]
    fn omp_folder_and_config_path_and_welcome_share_one_resolution_rule() {
        let tmp = std::env::temp_dir().join(format!("cursio-omp-folder-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let home = tmp.join("home");
        let omp_env_dir = tmp.join("from-omp-env");
        let pi_env_dir = tmp.join("from-pi-env");
        let pi_cfg_rel = Path::new(".omp-custom");
        let accounts_base = tmp.join("accounts");
        std::fs::create_dir_all(&home).unwrap();

        // 1. Default in empty throwaway HOME: `<home>/.omp/agent`
        with_test_omp_env(&home, &[], None, || {
            let expected = home.join(".omp").join("agent");
            assert_eq!(omp_folder(), expected);
            assert_eq!(crate::acp::omp_rpc::OmpModelConfig::config_path(), expected.join("config.yml"));
        });

        // 2. Active account profile when no env var is set
        let prof = crate::accounts::add_in(&accounts_base, Product::Omp, "work", 0).unwrap();
        crate::accounts::use_profile_in(&accounts_base, Product::Omp, "work", 0).unwrap();
        with_test_omp_env(&home, &[], Some(&accounts_base), || {
            assert_eq!(omp_folder(), prof.dir);
            assert_eq!(crate::acp::omp_rpc::OmpModelConfig::config_path(), prof.dir.join("config.yml"));
        });

        // 3. `PI_CONFIG_DIR` overrides active account profile and appends `/agent` under `home`
        with_test_omp_env(&home, &[("PI_CONFIG_DIR", pi_cfg_rel)], Some(&accounts_base), || {
            let expected = home.join(".omp-custom").join("agent");
            assert_eq!(omp_folder(), expected);
            assert_eq!(crate::acp::omp_rpc::OmpModelConfig::config_path(), expected.join("config.yml"));
        });

        // 4. `PI_CODING_AGENT_DIR` overrides `PI_CONFIG_DIR` and active account profile
        with_test_omp_env(
            &home,
            &[("PI_CODING_AGENT_DIR", &pi_env_dir), ("PI_CONFIG_DIR", pi_cfg_rel)],
            Some(&accounts_base),
            || {
                assert_eq!(omp_folder(), pi_env_dir);
                assert_eq!(crate::acp::omp_rpc::OmpModelConfig::config_path(), pi_env_dir.join("config.yml"));
            },
        );

        // 5. `OMP_CODING_AGENT_DIR` overrides `PI_CODING_AGENT_DIR`, `PI_CONFIG_DIR`, and active account profile,
        // and `welcome::look_with` sees omp as used (`Standing::Itself`) when that folder exists on disk even if `<home>/.omp` does not.
        std::fs::create_dir_all(&omp_env_dir).unwrap();
        with_test_omp_env(
            &home,
            &[
                ("OMP_CODING_AGENT_DIR", &omp_env_dir),
                ("PI_CODING_AGENT_DIR", &pi_env_dir),
                ("PI_CONFIG_DIR", pi_cfg_rel),
            ],
            Some(&accounts_base),
            || {
                assert_eq!(omp_folder(), omp_env_dir);
                assert_eq!(crate::acp::omp_rpc::OmpModelConfig::config_path(), omp_env_dir.join("config.yml"));
                let omp_entry = crate::welcome::look_with(&[])
                    .into_iter()
                    .find(|e| e.agent == crate::welcome::Agent::Omp)
                    .expect("omp entry");
                assert_eq!(omp_entry.standing, crate::welcome::Standing::Itself);
            },
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_message_that_begins_with_two_bangs_is_left_to_omps_own_screen_and_one_bang_still_goes_on_to_omp() {
        // Before, `!!ls` went on to the bridge, which took off one `!` and ran the command `!ls`: the model read its failure.
        for line in ["!!ls -la", "  !!ls", "!! ls", "!!"] {
            let held = QUIRKS.try_slash_command(line).unwrap_or_else(|| panic!("`{line}` goes on to omp"));
            assert!(held.note.starts_with("!! is for omp's own screen"), "{}", held.note);
            assert!(held.note.contains("!command runs it"), "{}", held.note);
            assert!(!held.bad && !held.force_tell_settings && held.set_model.is_none() && held.set_preset.is_none(), "{held:?}");
        }
        // One bang is the command that omp runs and the model reads; two bangs that are not at the start are words.
        for line in ["!ls -la", "what does !!ls do", "say !! twice", "", "   "] {
            assert!(QUIRKS.try_slash_command(line).is_none(), "`{line}` was held");
        }
    }
}
