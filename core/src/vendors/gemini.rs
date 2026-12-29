//! Vendor specification for Gemini CLI.
//!
//! What stands on a REAL Gemini CLI and what stands on a page. A real 0.68.0 (npm, run on 2026-11-21 in a private home, with a local router in place of a model account and nobody's sign-in) gave: its `--help` (the
//! options are read against it in `gemini_real_help_tests`), the ACP handshake, `session/new`, a `session/list` that it refuses, two turns over ACP (a read tool and a shell tool), its hooks on its own screen and over ACP
//! (`gemini_real_hooks_tests`), a session file, and the first screens of a folder that it had not met and of a home with no sign-in. SEEN, and worded in its cell with the version and the day: the handshake, the modes
//! and the models (`default_acp_command`, `effort_look`, `MODE_LOOK`); the permission ask, whose first offer is the broadest (`acp_quirks`; the Thread's side is `acp::tests::gemini_real_wires`); the fault of issue 30129,
//! still there (`can_take_session_start_hint`, `known_bad`); no `session/list` (`asked_sessions`); the files of a session, a JSONL (`keeps_local_session_files`); the power table and the flags of a start (`POWER`,
//! `terminal_picks`, `session`); the first screens (`first_screen`). STILL A PAGE'S WORD, or nobody's: `Notification` over a real ask on the SCREEN, `gemini mcp add` writing its file, a `--resume` of a session that its own
//! screen made (a Thread's, by its id, was seen to come back), a real sign-in (`oauth-personal`, `vertex-ai`, `gateway`: never a person's own), `SessionStart` over ACP on a version newer than 0.72.1, a turn after a `session/load`, the folders of subagents and plugins,
//! Windows, and the `theme` key of the settings sheet. A second real run, of 0.72.1 (2026-12-08, over ACP only), saw the same fault in its hooks, the same four modes, and a shell ask with the same first offer. Where a cell says `0.68.0` or `0.72.1`
//! it is a fact of that version and that day, never of "latest".

use super::draft_frame::{DraftFrame, Edge, Placeholder};
use super::reword::{Earlier, HelperFrame};
use super::{CallWords, McpConfigShape, Reworded, StoppedCall, VendorAcpQuirks, VendorHooks, VendorId, VendorSpec};
use super::settings_sheet::{FileFormat, KeyKind, SettingKey, SettingsFile, folder_file, project_file};
use super::SettingsSheet;
use crate::hooks::{Told, Verdict, other_step, pretty_json, run_for, text};
use crate::install::{
    Hooked, hooks_add_matching, hooks_has, hooks_remove, json_command, read_for_status, shown, status_json,
};
use crate::procinfo;
use crate::wire::AgentState;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub struct GeminiHooks;
pub static HOOKS: GeminiHooks = GeminiHooks;

use super::effort_look::{EffortLook, Handle, Show};
/// What Gemini CLI keeps of the seven kinds of the Customize view and where (`customize.rs`): rules as the agent sheet names them, commands as TOML
/// files. Its skills are folders that each hold a `SKILL.md`, in `skills/` of its own folder (`~/.gemini/skills`), in `.gemini/skills` of a project and in `.agents/skills` of the home and of a project (the study of the
/// agents' skill folders, 2026-12-05; the real help of 0.68.0 lists `gemini skills <command>` "Manage agent skills" and names no folder). They are READ and not given: the card has no `skills_subdir`, since no page says whether the
/// agent follows a link out of its `skills/` folder, so the Library still gives Gemini CLI no skill and says why (`no_skills_reason`), and the setup screen links none (`customize_tests.rs` names the cards that read skills and
/// give none). Not the whole `SHARED` set, as for Devin: only `.agents/skills` is named. Its settings are `~/.gemini/settings.json` and `<project>/.gemini/settings.json`,
/// the project's winning (its settings page), which is where the servers and the hooks are; its hooks page names `/etc/gemini-cli/settings.json` and extensions as further layers.
/// Its subagents are the `.md` files that lie directly in `agents/` of its own folder (`~/.gemini/agents`) and in `.gemini/agents` of a project (the study of 2026-12-05, a page's word: no real Gemini CLI was asked for
/// one). Plugins stay `Unknown`: no page that was read names a folder for them (an extension is a layer of its hooks, and where one lives is not said).
const CUSTOMIZE: super::customize::Customize = {
    use super::customize::{Base, Cell, Customize, HOOKS_NESTED, MD, Place, Shape, Spot, TOML};
    Customize {
        skills: Cell::Has(Place::of(&[
            Spot::new(Base::Agent, "skills", Shape::SkillDirs),
            Spot::new(Base::Project, ".gemini/skills", Shape::SkillDirs),
            Spot::new(Base::Home, ".agents/skills", Shape::SkillDirs),
            Spot::new(Base::Project, ".agents/skills", Shape::SkillDirs),
        ])),
        servers: Cell::Has(Place::FROM_CARD),
        rules: Cell::Has(Place::of(&[Spot::new(Base::Project, "GEMINI.md", Shape::File), Spot::new(Base::Agent, "GEMINI.md", Shape::File)])),
        commands: Cell::Has(Place::of(&[Spot::new(Base::Agent, "commands", TOML)])),
        hooks: Cell::Has(Place::of(&[Spot::new(Base::Agent, "settings.json", HOOKS_NESTED), Spot::new(Base::Project, ".gemini/settings.json", HOOKS_NESTED)])),
        subagents: Cell::Has(Place::of(&[Spot::new(Base::Agent, "agents", MD), Spot::new(Base::Project, ".gemini/agents", MD)])),
        plugins: Cell::Unknown,
        unread: &[],
    }
};

/// Why the Library gives Gemini CLI no skill (`no_skills_reason`). The page of the agent said it under `Not read yet` while the skills cell was `Unknown` (b4756), in the same words; the cell reads now (above), and
/// the words are left as they were: their second clause is older than the cell and is to be said again by whoever decides on a `skills_subdir`.
const SKILLS_OWN_COMMAND: &str = "it manages its skills with its own gemini skills command, and Cursio has not read where it keeps them";

/// The line that gets Gemini CLI from the npm registry: the card's `npm` way of getting it, and the line of the button that takes a version that is known not to work to a newer one (b2827).
const NPM_LINE: &str = "npm install -g @google/gemini-cli";

/// What Gemini CLI's own screen printed in red under its `Get started` menu when Google refused a personal account (SEEN 2026-12-06 on a 0.68 of his, in his picture; the line begins `Failed to sign in. Message: `),
/// while the browser said that the sign-in went well. It is Google's sentence, kept whole with its address so that a card can tell it as Google's and never as Cursio's.
pub const INDIVIDUALS_REFUSED_SAYS: &str = "This client is no longer supported for Gemini Code Assist for individuals. To continue using Gemini, please migrate to the Antigravity suite of products: https://antigravity.google";

/// The part of it that a screen is known by: the middle of the sentence, which the program's own line wraps around.
const INDIVIDUALS_REFUSED_ON_SCREEN: &str = "no longer supported for Gemini Code Assist for individuals";

/// Whether `screen` (the rows of Gemini CLI's own screen as text, `Terminal::screen_text`) carries the line that the program prints when Google refuses a personal account. A line that is longer than the pane is wide
/// goes on in the row below, where a row ends in a line break, so the words are met without the white space between them: a narrow pane splits them as a wide one does not (as `antigravity::refused_on_screen` does).
pub fn individuals_refused(screen: &str) -> bool {
    let squeezed = |text: &str| text.chars().filter(|letter| !letter.is_whitespace()).collect::<String>();
    squeezed(screen).contains(&squeezed(INDIVIDUALS_REFUSED_ON_SCREEN))
}

/// How the red line of a failed sign-in begins on Gemini CLI's own screen (0.68 says `Failed to sign in. Message: ...`; older versions say `Failed to login. Message: ...`).
const FAILURE_STARTS: [&str; 3] = ["failed to sign in", "failed to login", "failed to log in"];

/// The most rows that one failure line may go on over (a pane narrower than the line wraps it), and the most letters of what it says that a card keeps.
const FAILURE_ROWS: usize = 6;
const FAILURE_CHARS: usize = 300;

/// What Gemini CLI's own screen says when a sign-in on it fails for any reason (a network that is down, an account that needs a project, Google's refusal of a personal account): the words after `Message:` in
/// its red line, as the program's own. Only a screen that shows the menu of ways to authenticate counts, so that a conversation on that screen that happens to print a line which begins the same way is
/// no failure of a sign-in. The line goes on in the rows below it where the pane is narrower than it, up to the blank row or to the hint that the screen draws under its menu (`(Use Enter to select)`);
/// the last such line is the attempt that the person has just made. None where the screen has none, and where the line says nothing after `Message:`.
pub fn sign_in_failure_on_screen(screen: &str) -> Option<String> {
    let rows: Vec<&str> = screen.lines().map(str::trim).collect();
    let start_of = |row: &str| FAILURE_STARTS.into_iter().find(|start| row.get(..start.len()).is_some_and(|head| head.eq_ignore_ascii_case(start))).map(str::len);
    let at = rows.iter().copied().rposition(|row| start_of(row).is_some())?;
    // The menu that the failure stands under asks how to authenticate: a screen of a Thread's kind of talk has no such row above its line.
    if !rows[..at].iter().any(|row| row.to_ascii_lowercase().contains("authenticate")) {
        return None;
    }
    let skip = start_of(rows[at])?;
    let mut line = String::new();
    for (n, row) in rows[at..].iter().copied().enumerate().take(FAILURE_ROWS) {
        if row.is_empty() || (n > 0 && row.starts_with('(')) {
            break;
        }
        if n > 0 {
            line.push(' ');
        }
        line.push_str(if n == 0 { &row[skip..] } else { row });
    }
    let said = line.trim_start_matches(|ch: char| ch == '.' || ch == ':' || ch.is_whitespace());
    crate::wire::tidy(said.strip_prefix("Message:").unwrap_or(said), FAILURE_CHARS)
}

/// What Gemini CLI's own screen takes where Settings reaches it too (`own_screen`): `/mcp`, `/hooks` and `/policies`, which lists what was allowed; it has no word for signing out. It lists `/extensions`
/// and `/memory` over its protocol and RUNS them as words in a Thread (SEEN on a real run of 2026-12-12: `/extensions` answered `No extensions installed.` and `/memory` answered `Memory is currently
/// empty.`, each turn ending `end_turn`), so those two are the Thread's and not doors to its screen.
const OWN_SCREEN: super::own_screen::OwnScreen = super::own_screen::OwnScreen {
    sign_out: super::own_screen::SignOut::Unknown,
    servers: super::own_screen::Way::Screen("/mcp"),
    plugins: super::own_screen::Way::Thread("/extensions"),
    rules: super::own_screen::Way::Thread("/memory"),
    hooks: super::own_screen::Way::Screen("/hooks"),
    allowed: super::own_screen::Way::Screen("/policies"),
    tasks: super::own_screen::Way::Screen("/shells"),
};

/// The box of Gemini CLI 0.68.0, found by its foot (`Edge::Footed`, `draft_frame`). Seen on its real screens (`real_screens_tests`, 110 columns): no frame, and no rule next to the words.
/// Under the numbered tips of its start come a rule as wide as the screen and a hint row (`Shift+Tab to accept edits`), then, after a blank row, the row of the words (a space, `>`, a space, the
/// words; the rows after the first begin with three blanks), a blank row and a foot of two rows: `workspace (/directory)`, `sandbox` and `/model`, and under them the folder, `no sandbox` and the
/// model. The box is the rows from the mark down to the blank row over the foot, and the foot's heading (`foot`) is what says that the screen is Gemini's. An empty box shows
/// `Type your message or @path/to/file` (a placeholder). The cursor is hidden and stands where the words end. While a turn runs the hint row says `esc to cancel` (`agent_sense` reads it) and the
/// foot is gone, so nothing is read; a sent message above the box begins with the same ` > ` but is never between the box and the foot.
pub const DRAFT_FRAME: DraftFrame = DraftFrame {
    edge: Edge::Footed,
    marks: &[" >"],
    indent: 3,
    foot: &["workspace (/directory)"],
    status_row: false,
    foot_rows: 1,
    ghost: false,
    placeholders: &[Placeholder::Line("Type your message or @path/to/file")],
    stands_for: &[],
    elsewhere: &["to navigate", "enter to select", "enter to confirm", "esc to cancel", "(esc)"],
};

pub static SPEC: VendorSpec = VendorSpec {
    id: VendorId::Gemini,
    key: "gemini",
    display_name: "Gemini CLI",
    chip_label: "Gemini",
    tui_binary: "gemini",
    binaries: &["gemini"],
    aliases: &["gemini-cli"],
    // A Thread starts it as `gemini --acp` (`--experimental-acp` is the old spelling, which the help of 0.68.0 calls deprecated). The handshake of a real 0.68.0 (2026-11-21), answered in 0.5 to 1.7 s: `protocolVersion` 1,
    // `agentInfo` `{name: "gemini-cli", title: "Gemini CLI", version: "0.68.0"}`, four `authMethods` (`oauth-personal` "Log in with Google", `gemini-api-key` "Gemini API key", `vertex-ai` "Vertex AI", `gateway` "AI API
    // Gateway"; `authenticate` of `gemini-api-key` answers `{}`), and `agentCapabilities` with `loadSession: true`, prompts that take an image, audio and embedded context, MCP over http and sse, and NO `sessionCapabilities`.
    // `session/new` answers in 0.0 s with `modes` (`default` "Prompts for approval", `autoEdit` "Auto-approves edit tools", `yolo` "Auto-approves all tools", `plan` "Read-only mode"; current `default`) and `models` (six ids:
    // `auto`, `gemini-3.1-pro-preview-customtools`, `gemini-3-flash-preview`, `gemini-2.5-pro`, `gemini-3.8-flash`, `gemini-3.5-flash-lite`; current `auto`) and NO `configOptions`; the words that the engine writes to change
    // either are pinned in `acp::tests::gemini_dialect`, and the real program was not asked to change one. A whole turn (a one-word answer, a read of a file, a shell command) took 9.1 to 11.5 s, which is the model's time.
    default_acp_command: Some("gemini --acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    // `-i, --prompt-interactive` of the real help (0.68.0, 2026-11-21): "Execute the provided prompt and continue in interactive mode"; `-p, --prompt` runs "non-interactive (headless) mode" and ends after the answer.
    initial_prompt_flag: Some("-i "),
    config_env_var: Some("GEMINI_CLI_HOME"),
    config_env_vars: &["GEMINI_CLI_HOME"],
    default_home_rel: ".gemini",
    // Gemini CLI saves each conversation by itself under `~/.gemini/tmp/<folder>/chats/` and drops them after 30 days unless `general.sessionRetention` says otherwise (`enabled`, `maxAge` "30d", `maxCount`,
    // `minRetention` "1d"; its session page). SEEN on a real 0.68.0 (2026-11-21): the folder is named for the project's folder, slugged (`gemini_home` became `gemini-home`; the page says a hash, and the header's
    // `projectHash` is one), and a session is ONE JSONL file, `session-YYYY-MM-DDTHH-MM-<first 8 hex of the id>.jsonl`: a header line `{sessionId, projectHash, startTime, lastUpdated, kind: "main"}`, then a record for
    // each message (`type` "user" with `content` a list of `{text}` parts, the FIRST record the program's own `<session_context>` preamble of about 10 KB that nobody typed; `type` "gemini" with `content` a string,
    // `thoughts`, `tokens` and `model`) and lines `{"$set": {...}}` that update the header. A `--resume` from the screen wrote a SECOND file for the same history. Mended to the new fact: Cursio reads those files
    // for the Sessions panel (`gemini_sessions`), but only to fill the list that `session/list` cannot give, folder by folder, so this stays false as it must while `sessions` is None: a card that keeps files
    // has no list asked of it and no reader of its own (`Product::keeps_files`).
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-gemini.svg",
    mcp_config_rel: Some("settings.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    mcp_entry_has_type: false,
    mcp_remote_url_key: "httpUrl",
    // The two commands were RUN (SEEN, 2026-11-22, A1061b item 2, a private home, a clean environment, the program a stand-in that exits 0, the argument `mcp`, Gemini CLI 0.68.0): `gemini mcp add -s user cursio
    // PROGRAM mcp` ended 0 in 0.9 s, said `MCP server "cursio" added to user settings. (stdio)` on STDERR (all of its words are on STDERR) and wrote `{"mcpServers":{"cursio":{"command":...,"args":["mcp"]}}}` into
    // `settings.json`; `gemini mcp remove -s user cursio` ended 0 and left `mcpServers` empty. The DEFAULT scope is the PROJECT's (`./.gemini/settings.json`), so `-s user` is in both lines; there was no `--`
    // before the program, and the words of a level after `mcp` (`--read-only`) were not run. In a folder that is not trusted Gemini CLI turns user servers off (`○ cursio ... - Disabled`): that is its own rule and
    // not a fault of the entry, and the row of the page says so.
    mcp_cli_setup: Some(super::McpCliSetup { add_prefix: &["mcp", "add", "-s", "user", "cursio"], remove_args: &["mcp", "remove", "-s", "user", "cursio"], deferred_description: false }),
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[".gemini/settings.json"],
    mcp_has_embedded_projects_table: false,
    skills_subdir: None,
    no_skills_reason: Some(SKILLS_OWN_COMMAND),
    parent_dir_marks_presence: false,
    // True for its own screen: its `SessionStart` hook ran there in a real Gemini CLI 0.68.0 (2026-11-21, `source: "startup"`), and where Cursio has a hint the card answers it with
    // `hookSpecificOutput.additionalContext` (the shape is the page's: the real runs answered `{}` to every event, so that the program takes the hint from it is not seen). Over ACP, which is how a
    // Thread runs it, `SessionStart` did NOT run in that same 0.68.0, nor did `BeforeTool`, `AfterTool` or `Notification`, with a read tool and with a shell tool that made the program ask the client for a
    // permission itself. Of the six events that Cursio installs (`GEMINI_EVENTS`) five fired on the screen (all but `Notification`, which nothing there gave a reason to fire: no ask was made, and a screen that
    // asks is not seen) and three over ACP (`BeforeAgent`, `AfterAgent`, `SessionEnd`). So the fault of google-gemini/gemini-cli issue 30129 (main `203fbc528` of 2026-11-03, first seen in 0.66.0, where ACP mode
    // returns before `fireSessionStartEvent` and asks the client for a permission itself) is STILL there in 0.68.0, and `BeforeTool` and `AfterTool`, which the issue does not name, did not fire over ACP either. A Thread of it waits for no hook and takes
    // its state and its asks from ACP alone (`acp::tests::gemini_dialect` gives the engine nothing else). The payloads of both runs and the verdict that the card gives each are pinned in `gemini_real_hooks_tests`.
    // A real 0.72.1 (2026-12-08; the seven probe hooks written in this card's own shape, a `*` matcher and a command hook) did the same and no more: a turn whose shell command made the program ask the client fired
    // `BeforeAgent` and `AfterAgent`, and `SessionEnd` when the program's input closed, and never `SessionStart`, `BeforeTool`, `AfterTool` or `Notification`, ask or no ask. Not known: whether a version newer than 0.72.1
    // mends it (none was run).
    can_take_session_start_hint: true,
    prompt_folders: &[("commands", true)],
    hooks: Some(&HOOKS),
    sessions: None,
    // A turn needs none of the dialect's words: a real read turn and a real shell turn of 0.68.0 (2026-11-21) are told as they stand, with the default words (`acp::tests::gemini_real_wires`): a `tool_call` of kind
    // `read` titled with the path and a `tool_call_update` completed; one of kind `execute` titled with the command, `pending` first, then ONE `session/request_permission` (its offers come `proceed_always` "Allow for
    // this session" first and `proceed_once` "Allow" second; the third was cut from the record and is assumed to be `cancel` "Reject") and then `completed`; the answer in `agent_message_chunk`s and a `stopReason` of
    // `end_turn`. What the card says is how it tells a saved session again (`GeminiQuirks`, b4736): its own context and the placeholder of the answer of a tool are no message of the person.
    acp_quirks: &ACP_QUIRKS,
    // Kept: a real 0.68.0 (2026-11-21) lists no `sessionCapabilities` in `initialize`, and a `session/list` sent all the same answered
    // `{"code": -32601, "message": "\"Method not found\": session/list", "data": {"method": "session/list"}}`, so the lister stops at `NO_LIST` before it sends one (`acp::tests::gemini_real_list` pins both).
    // Mended to the new fact: what the asked list is filled with, in place of an answer that Gemini cannot give, is what its own chat files say of the folder (`gemini_sessions::fill`, from `asked::refresh`), so the
    // Sessions panel has its sessions and a click goes back with `gemini --resume ID` (`Product::resume_pane`, `lineage::way_back`). `None` would take `Product::Gemini` away, and with it that line.
    asked_sessions: Some(&ASKED),
    mark: super::VendorMark {
        ink: super::MarkInk::Solid(0x3186FF),
        source: "the blue of the Gemini sparkle, #3186FF: the fill of the first path of gemini.svg in the set of agent marks of a third-party desktop app (Apache-2.0); the green, red and yellow washes that lie over its left side there are not drawn, this logo is one colour",
    },
    settings_sheet: Some(&SHEET),
    // Gemini: cyan, a choice of this table and not the blue of its mark (see `mark`); stars, for the sparkle of its mark. Gemini has no effort levels today: a real `session/new` of 0.68.0
    // (2026-11-21) lists `modes` and `models` and no `configOptions`, and its help has no flag for a level: the row waits for the day it has.
    effort_look: EffortLook {
        word: None,
        show: Show::Starfall,
        handle: Handle::Disc,
    },
    power: POWER,
    // The npm package that `install_line` names.
    update_feed: super::update_feed::Feed::Npm("@google/gemini-cli"),
    // The line that gets it from the registry, which is also what its own update does where `enableAutoUpdate` is on (a real 0.68.0 did it at its first start in a home that had no settings file: it installed
    // 0.70.0 with npm, 2026-11-21). No command of its own that updates was seen in its help, so the button runs the card's npm way of getting it, which fetches the newest.
    update_line: Some(NPM_LINE),
    update_major: None,
    // Its mode `plan`: "Read-only mode". Its `acpUtils.ts` lists the mode only where plan mode is on (the note of the fixture), and a Thread that
    // has no such mode in its list is given no side (`chat_ui/side`: the mode is looked for in what the agent said).
    // A real Gemini CLI 0.73.0 (2026-12-09, a private home) says no `fork` in its `initialize`, so without a brief its side was never offered; the side is a session of its own seeded with a brief, as Devin's and Cursor Agent's are
    // (`SideWay::seeded`). Started in the mode `plan` it knew the brief, was asked to write a file and run a command, said that plan mode forbids both, asked to leave plan mode (`exit_plan_mode`, which the side declines) and
    // left the folder empty. A Gemini that says it can fork is still forked.
    side: Some(
        super::side::plan(
            "Read-only mode",
            "chat_options.rs, fixtures::gemini (the mode `plan`, listed by `buildAvailableModes` where plan mode is on; the same mode and words in a real `session/new` of 0.68.0, 2026-11-21)",
            Some("the mode is listed only where Gemini CLI has plan mode on; where it is not, the side says that it has no read-only mode"),
        )
        .with_brief(),
    ),
    // A real `gemini --acp` 0.68.0 (2026-11-21) says `loadSession: true` and lists no `sessionCapabilities`; its `session/load` of a session that it had saved answered in 2.0 s with `models` and `modes`
    // and replayed the history: a `user_message_chunk` of the program's own `<session_context>` preamble (about 10 KB, with no `messageId`), then the person's words as another, then an `agent_message_chunk`, and an
    // `available_commands_update` a second later. The transcript leaves that preamble out, and the placeholder that the program writes for the answer of a tool (`[Function Response: NAME]`), and tells two records of the
    // user in a row as two messages (`acp::transcript`, the `replay_context` tests). A turn after a load was seen on 0.73.0 (2026-12-09): in a second process the load told the old answer again and the next answer held
    // the word that only the first turn had been given (`traces/gemini/gemini_resume.jsonl`, read by `wake_traces_tests`).
    wake: super::wake::Wake::Load,
    // SEEN in a real run of 2026-12-06 (the cell X3 C08, asked «ask me one multiple-choice question with your question tool»): in every mode, `plan` too, it said that it has no question tool («I don't have a dedicated
    // question tool in this session», `ask_user` is not in its tool list) and asked in plain text. Cursio's own `ask_user_question` is listed only by the address of the Thread (`mcp/ask.rs`: `cursio mcp`, the
    // program that the door `Stdio` starts, runs away from the Thread and has no one to ask), so the card says `Http`, which its real `initialize` allows (`mcpCapabilities` `{"http": true, "sse": true}`,
    // `traces/gemini/gemini_read.jsonl`); the person's own tool servers are still given, as programs, beside the address. NOT seen yet: a call of that tool by a real Gemini (owed: X3 C08 in a trial build).
    tools_door: super::ToolsDoor::Http,
    lacks_question_tool: true,
    install: &[
        super::first_hour::InstallWay { label: "npm", line: NPM_LINE, note: tr_const!("Gemini CLI needs Node.js.") },
        super::first_hour::InstallWay { label: "brew", line: "brew install gemini-cli", note: "" },
    ],
    sign_in: "gemini",
    // The fault of its hooks over ACP (see `can_take_session_start_hint`; the source is `github.com/google-gemini/gemini-cli/issues/30129`), for the versions from the one in which it was first seen to the newest that was run. The issue
    // names 0.66.0, and the two real runs since, 0.68.0 (2026-11-21) and 0.72.1 (2026-12-08), BOTH had it (over ACP their `SessionStart`, `BeforeTool`, `AfterTool` and `Notification` did not fire), so the window is 0.66.0 up to and
    // with 0.72.1. 0.66.1 to 0.67.x and 0.69.x to 0.71.x were never run, but the issue names no version that mends it and both ends were seen with the fault, so they are in. A version after 0.72.1 is out until one is run: a window that
    // reached up to a version that nobody saw would say "known not to work" of it. A person who runs a version of the window is told so, with an `Update` that types the card's npm line, which gets the newest one: unless the newest version that the check named is itself in the window (0.72.1 was the
    // newest on 2026-12-08, so the line only gave the same version back), and then the page offers none and says so (`catalogue::update_mends`); the words below say what works meanwhile, so they need no "update it". `gemini_tune_tests` pins the window; a wider one goes into `known_bad.json` (`known_bad_file`) when someone decides it. A copy that
    // brew put there is not taken by the button, for no page that was read gives a line of brew that updates it. A Thread works in every version: it takes its state and its asks from ACP.
    known_bad: &[super::first_hour::KnownBad {
        from: "0.66.0",
        before: "0.72.2",
        words: "In this Gemini CLI the SessionStart and Notification hooks never run over ACP (github.com/google-gemini/gemini-cli/issues/30129). A Thread does not need them: it takes its state over ACP, so it works as usual. Only Gemini CLI's own screen reports through hooks.",
        fix_line: NPM_LINE,
    }],
    // The first screens of a real 0.68.0 (2026-11-21) in a folder that it had not met: `Do you trust the files in this folder?` with `1. Trust folder (NAME)` (the default), `2. Trust parent folder (NAME)` and
    // `3. Don't trust`, then `Gemini CLI is restarting to apply the trust changes...` and the program starts again by itself (with `GEMINI_CLI_NO_RELAUNCH=true` the process just ENDS, and a pane would see it exit); then, with
    // no sign-in, `? Get started` / `How would you like to authenticate for this project?` with `1. Sign in with Google`, `2. Use Gemini API Key`, `3. Vertex AI`, `No authentication method selected.` and `(Use Enter to select)`.
    // A home that has no settings file UPDATES ITSELF at its first start (`Gemini CLI update available! 0.68.0 -> 0.70.0 ... Attempting to automatically update now...` installed the newer one with npm) unless
    // `<home>/.gemini/settings.json` says `{"general":{"enableAutoUpdate":false,"enableAutoUpdateNotification":false}}`; with `GEMINI_CLI_TRUST_WORKSPACE=true` and that file its screen starts with no question at all, and
    // after a switch from a Thread it shows the same session. `FirstScreen` has no field for the program's own dialogs, so they stand here.
    first_screen: super::first_hour::FirstScreen {
        gives: "Shows when it works, waits for you or asks, and what it answered",
        // `~/.gemini` is also where Antigravity keeps its folder (`antigravity-cli`: its card), so the folder being there is no sign of this agent (b2804). What its own card says it keeps
        // there is: the conversations it saves by itself (`tmp`, see `keeps_local_session_files`), the file its sign-in leaves (`signed_in` below) and its settings (`mcp_config_rel`).
        // `GEMINI.md` is left out: it is the rules file of the folder, and nothing says that no other program reads it.
        home_marks: &["tmp", "oauth_creds.json", "settings.json"],
        signed_in: super::first_hour::SignedIn { files: &[".gemini/oauth_creds.json"], vars: &["GEMINI_API_KEY", "GOOGLE_API_KEY", "GOOGLE_GENAI_USE_VERTEXAI"], ..super::first_hour::SignedIn::NOTHING },
        ..super::first_hour::FirstScreen::STANDARD
    },
    // `-m, --model` of the real help (0.68.0, 2026-11-21): "Model  [string]".
    terminal_model_flag: Some("--model"),
    session: super::session_facts::SessionFacts {
        // `-r, --resume` of the real help (0.68.0, 2026-11-21): "Resume a previous session. Use \"latest\" for most recent or index number (e.g. --resume 5)": it names no id. A switch from a Thread typed `gemini --resume ID` all the
        // same and the screen showed the Thread's own words and answer (a second session file of the same history was written, which nothing reads). Nothing in the help forks a session, on a flag or a command.
        resume_words: &["gemini", "--resume"],
        format: None,
        fork: super::session_facts::ForkOnScreen::No,
        native_source: None,
        wire: "gemini",
        in_a_thread: super::session_facts::InAThread::Never,
        // It saves each conversation under `~/.gemini/tmp/<the folder>/chats/`, so another folder does not list it.
        in_another_folder: super::session_facts::InAnotherFolder::FiledByFolder,
        fork_at_a_message: false,
    },
    // True (SEEN, 2026-11-22, A1061b item 2: see `mcp_cli_setup`): `cursio mcp install` puts Cursio's tools on the list by Gemini CLI's own command and the entry is read back from `settings.json`, the file that
    // `mcp_config_rel` names, in the folder that `GEMINI_CLI_HOME` or the home gives.
    mcp_install: true,
    extension: None,
    // What its hooks say holds for its own screen, where a real 0.68.0 (2026-11-21) ran five of the six events that Cursio installs; over ACP only three of them ran (see `can_take_session_start_hint`), so
    // nothing of a Thread is read from hooks. Every hook answers with `{}` on standard output and the program accepted that; the answer that carries the hint is `hookSpecificOutput.additionalContext`, which was not
    // seen taken. While hooks run its footer says `Executing Hooks: NAME, NAME ...`, one name for each hook that runs (`cursio` for ours), and a hook gets `GEMINI_SESSION_ID`, `GEMINI_PROJECT_DIR`, `GEMINI_CWD`,
    // `GEMINI_PLANS_DIR` and `CLAUDE_PROJECT_DIR` in its environment beside the payload on its standard input (`session_id`, `transcript_path`, `cwd`, `timestamp`, `hook_event_name`).
    hook_words: super::hook_words::HookWords { runs_hook_command: true, session_start: &["SessionStart"], wants_object: true, ..super::hook_words::HookWords::NONE },
    launch_folder: super::launch_folder::LaunchFolder::STAYS,
    own_places: &[],
    rpc_ui: super::rpc_ui::NO_RPC_UI,
    refuses_programs: false,
    // False, and it stays false: the field is a spike (see its doc). The ACP page of Gemini CLI names no method of the client for a terminal. A real 0.68.0 (2026-11-21), in a turn where the client offered no terminal and
    // no file access, ran its shell tool by itself (`wc -c notes.txt`, after one `session/request_permission`, and the answer said 17). Whether it would run its commands through the client's terminal if one were offered was
    // not asked (its `initialize` was seen with `terminal: true` offered, and no turn after it): one real turn with a stand-in that offers it would say, and only then may this change.
    client_terminal: false,
    // READ from the published source of 0.72.1, not seen on a run: its shell tool (`shellExecutionService.ts`) puts `GEMINI_CLI_IN_SHELL=1` into the environment of every command it runs, and since 0.69.0
    // `config.ts` ends an interactive session, `--acp` included, that starts with it set ("Starting a nested interactive Gemini CLI session inside Gemini CLI Shell Mode is not supported", exit 1). So a Cursio, or the
    // server that holds its panes, started from a command of a Gemini CLI session would hand the name to every pane and every adapter, and none of its Gemini CLIs would start. `GEMINI_CLI_NESTED_SESSION` is read by the
    // same guard, but nothing in that source sets it: it is a person's or a wrapper's switch and stays theirs. The plain marker `GEMINI_CLI` is only read by tools, and refuses nothing.
    outer_session_env: &["GEMINI_CLI_IN_SHELL"],
    draft_frame: Some(&DRAFT_FRAME),
    // The word of its preset in `catalogue::PRESETS` (Gemini CLI, `version_args`), which the check has always asked.
    version_args: Some(&["--version"]),
    // The default stays: nothing in the start of Gemini CLI is slow. A real 0.68.0 (2026-11-21) answered `initialize` in 0.5 to 1.7 s and `session/new` in 0.0 s; the 9.1 to 11.5 s of a whole first turn
    // are the model's (the pin of the default for every card is `chat_ui::window_tests::silent_start`).
    typical_start_secs: super::DEFAULT_TYPICAL_START_SECS,
    first_session_within_secs: None,
    customize: CUSTOMIZE,
    // NONE, as the real help leaves it: `-m, --model` is "Model  [string]" with no list of values (0.68.0, 2026-11-21) and no flag of it takes a level of thinking, so the one pick that a Thread could put on its screen's
    // line is the model, and only a run that shows that the id which a Thread lists (`auto`, `gemini-2.5-pro` ...) is what `--model` takes would say so. Its help names two ways to list the models, and neither was run (`model_list`).
    terminal_picks: super::terminal_picks::TerminalPicks::NONE,
    // Gemini lists no level of thinking in `session/new` (a real one of 0.68.0, 2026-11-21, has `modes` and `models` and no `configOptions`; the fixture of `chat_options.rs` says the same), its help has no flag for
    // one, and no page says that a setting forces one.
    forced_effort: None,
    // The plan's table (section 4) did not check Gemini CLI on Windows: nothing is written.
    // No page was read that says how Gemini CLI is had on Windows (`Way::Unknown`), but the card's second line is for Homebrew, which Windows has not: its npm line is the one for it.
    windows: super::windows::OnWindows { install_with: Some("npm"), ..super::windows::OnWindows::UNKNOWN },
    // Its chat file says the model that answered each reply (SEEN on 0.68.0, 2026-12-04, `session_picks_newer`); its mode and its level are in no file, and no flag of its help that takes the mode was read.
    session_picks: super::session_picks::SessionPicks { record: Some(super::session_picks::Record::GeminiChats), mode: None },
    // No reader (build272): Gemini CLI keeps no list of what runs that a program which only looks can read.
    running: None,
    mode_look: MODE_LOOK,
    // No command of Gemini CLI opens a second screen onto a session that runs (`screens.tsv` of build273).
    join: super::join::Door::Nothing { why: "a session that runs can only be opened again by starting another Gemini CLI on it" },
    air: &[],
    model_list: super::model_list::ModelList::None { why: "its help names two ways to list the models, `gemini models` and `--list-models` (0.68.0, 2026-11-21), and neither was run to see what it prints; a session made only to read them has no way back, for its `initialize` lists no `sessionCapabilities` and `session/list` answers -32601" },
    // The commands of Gemini CLI's own screen, from the table of its page of commands (the docs of its main branch, as a study saved them: the names and the aliases that sit beside
    // them, in the page's order, less `?`, which is a mark and no name), but the ones that the window answers first (`/clear`, `/extensions`, `/model`, `/plan`, `/settings`, ...) and the names of the common list
    // (`chat_offer::TERMINAL_ONLY`: `/hooks`, `/mcp`, `/permissions`, `/resume`, `/theme`, `/vim`, ...). The page is of the main branch and not a run of the installed program (the names that its
    // live `available_commands_update` gives are owed), so a name that its version lacks is a door to a screen that does not have it, which is quiet, and a name that it says it has stays the agent's
    // (`Talk::has`). `chat_offer::four_pages_tests` walks the page word by word.
    screen_only: &[
        "about", "agents", "auth", "bug", "chat", "commands", "compress", "copy", "directory", "dir", "docs", "editor", "help", "ide", "init", "memory", "policies",
        "privacy", "quit", "exit", "restore", "rewind", "shells", "bashes", "setup-github", "skills", "stats", "terminal-setup", "tools", "upgrade",
    ],
    // Its Google way (`oauth-personal`) opens its own first screen at the terminal of the pane, as Antigravity's does, whose Google page ended in a code to paste. That Gemini's own page ends in a
    // code is NOT SEEN: its own screen says that its Google sign-in normally ends by a redirect to localhost, and what it shows where the browser cannot open was never run, so this follows
    // Antigravity's. Its key (`gemini-api-key`), Vertex AI and the gateway have no page: the real Gemini CLI 0.68.0 answered `authenticate` of its key with `{}` and the Thread went on, so
    // they stay with the agent.
    sign_in_route: super::SignInRoute::AtTerminal(&["oauth-personal"]),
    initialize_within_secs: None,
    own_screen: OWN_SCREEN,
    // Gemini CLI's page of commands lists `/quit` and `/exit`, two names of the command that ends the program (`chat_offer::four_pages_tests` walks the page word by word); the card types the first.
    exit_line: Some("/quit"),
    delivery: super::delivery::Delivery::FIRST_TURN_AND_HOOK,
    // Real screens and wires of Gemini CLI 0.68.0 (2026-12-04) and real runs of the Thread's cells on 0.73.0 (2026-12-09).
    tested_versions: Some(super::tested_versions::TestedVersions::between("0.68.0", "0.73.0")),
    profile_forms: None,
    restart_words: super::restart_words::GEMINI,
};

// ---- the replay of a saved session -----------------------------------------------------------

/// The longest name of a tool that `is_replay_tool_answer` takes for one: the names of Gemini CLI's tools and of the tools of MCP servers are a few words.
const MOST_TOOL_NAME: usize = 128;

/// How Gemini CLI tells a saved session again (SEEN on 0.68.0, `acp::tests::gemini_replay_wire`): each record is ONE chunk of the user with no id, and two kinds of record are nothing that a person typed, its
/// own context at the head of every session and the placeholder of the answer of a tool. The transcript asks the card (`Transcript::user_chunk`), so a message of another agent's person that looks like them
/// is never cut out of its Thread.
pub struct GeminiQuirks;

pub static ACP_QUIRKS: GeminiQuirks = GeminiQuirks;

impl VendorAcpQuirks for GeminiQuirks {
    /// A command that Gemini CLI moved to the background ends its call with `Command moved to background (PID: N). Output hidden. Press Ctrl+B to view.` (SEEN on 0.68.0, the real run of a command in the
    /// background); it goes on after a Stop, and no frame says when it ends: the number of the process is kept, and a look at the processes that no longer has it is the end (`background::gemini`).
    fn background_command(&self, call: &StoppedCall<'_>, update: &Value) -> Option<super::background::BackgroundCommand> {
        super::background::gemini(call, update)
    }

    /// The context that Gemini CLI writes as the first record of every session of its own (`<session_context>` ... `</session_context>`: its date, its system, a tree of the folder). It tells the record again
    /// with the rest when a session is loaded, as a message of the user with no id, so nobody typed it and the words of the first real message were glued to it. Both ends and the whole text: words that only
    /// mention the tag, and a cut one, are the person's.
    fn is_replay_preamble(&self, text: &str) -> bool {
        let text = text.trim();
        text.starts_with("<session_context>") && text.ends_with("</session_context>")
    }

    /// What Gemini CLI writes where it tells a record of the user again whose parts are the answers of tools: `[Function Response: read_file]` for each, run together or apart (its own text of a part that is no
    /// words). Nobody typed it. The whole text must be such placeholders, each with a name that is one word of letters, digits and `_-.:`: words that only mention one, one with no name, one that is cut and one that
    /// has words after it are the person's.
    fn is_replay_tool_answer(&self, text: &str) -> bool {
        let mut rest = text.trim();
        if rest.is_empty() {
            return false;
        }
        while !rest.is_empty() {
            let Some(after) = rest.strip_prefix("[Function Response: ") else {
                return false;
            };
            let Some((name, tail)) = after.split_once(']') else {
                return false;
            };
            if name.is_empty() || name.len() > MOST_TOOL_NAME || !name.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | ':')) {
                return false;
            }
            rest = tail.trim_start();
        }
        true
    }

    /// A call of a tool of an MCP server is titled `TOOL (SERVER MCP Server)` by Gemini CLI (SEEN on 0.68.0, the real call of Cursio's `pane_list`: `pane_list (cursio MCP Server)`), and the row is said from
    /// those two names as every agent's tool of a server is (`Ran pane_list in cursio`). A title that is not of that shape, one with a space in the name of the tool, and a tool of Gemini's own are left as they are.
    fn reword_call(&self, call: &CallWords<'_>) -> Option<Reworded> {
        // The call of Cursio's own question tool, which `helper_frame` marked in its first frame: it is said as that tool in every frame of the call that follows, whatever title the agent puts back.
        if call.meta.and_then(|meta| meta.get(OWN_QUESTION_MARK)).and_then(Value::as_bool) == Some(true) {
            return Reworded::mcp(crate::mcp_setup::NAME, crate::mcp::ask::NAME);
        }
        if let Some(topic) = topic_of(call) {
            return Some(Reworded::titled(topic));
        }
        if call.kind == "read" {
            // A read is titled with the file's NAME only (SEEN on 0.68.0: `notes.txt`, the file's folder is in `locations`), so a row's link opens that name under the Thread's folder, which is the file only
            // where the file is there. A title that is the name of the file that the call named is said as `Read` and the path; any other title is left as it is.
            let place = call.first_place()?;
            let named = std::path::Path::new(place).file_name().and_then(|name| name.to_str());
            return if named == Some(call.title.trim()) { Reworded::read(place) } else { None };
        }
        let inner = call.title.trim().strip_suffix(" MCP Server)")?;
        let (tool, server) = inner.split_once(" (")?;
        Reworded::mcp(server, tool)
    }

    /// Gemini CLI tells a change of its mode as a message of its own, `[MODE_UPDATE] plan`, right after `session/set_mode` and again when it switches itself (a person allowed a write for the session: `[MODE_UPDATE]
    /// autoEdit`), and sends no `current_mode_update` with it (SEEN on 0.68.0 in two runs: the mode was said in one chunk of its words, and a run read `Executing step 1: [MODE_UPDATE] autoEdit Step 1 complete` as the
    /// agent's own line). The WHOLE trimmed text has to be the token and one name (its modes are `default`, `autoEdit`, `yolo` and `plan`; a name is one word of letters, digits, `_` and `-`): words that only hold the
    /// token among others, a token with no name and one with more words after it are the agent's own words, as they are.
    fn mode_said_in_words(&self, text: &str) -> Option<String> {
        let rest = text.trim().strip_prefix("[MODE_UPDATE]")?;
        let name = rest.trim();
        let spaced = rest.starts_with(char::is_whitespace);
        (spaced && !name.is_empty() && name.len() <= MOST_MODE_NAME && name.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-'))).then(|| name.to_string())
    }

    /// A call by Gemini CLI has no name of its tool in its frame (no `name`, no `_meta`), but its id says it (`name_in_id`). That name is the title of an update that no call began and that has no title of its own (a title
    /// is what a row is said by, and the Thread's own for such a frame is `tool call`), and for the call that hands work to a helper, `invoke_agent`, it is the name of the call as well, which is what makes it a helper's.
    /// Any other call is told as it came, so no other tool is named by a guess; an id of any other shape is no one's.
    /// The call of Cursio's own question tool is titled by the WHOLE call, the questions and all (SEEN on 0.68.0, `traces/gemini/gemini_question.jsonl`: `ask_user_question(questions: [(header: Session focus, id:
    /// session_focus, options: [(description: ...`), in its first frame and in its last, and the row that said it was a line of that text where Claude Code's call of the same tool is `mcp__cursio__ask_user_question`.
    /// The name that its id says (`is_own_question_call`) is told in that one shape, which the window knows by its row and its line; the questions are the card's. The frame also says in its `_meta` that the call
    /// is that tool (`OWN_QUESTION_MARK`), so that `reword_call` keeps those words for the frames that do not pass here: the request for leave puts the whole call back as the title of the row.
    fn helper_frame(&self, update: &Value, earlier: Option<Earlier<'_>>) -> Option<HelperFrame> {
        let call = text(update, "toolCallId")?;
        let name = name_in_id(call)?;
        let titled = earlier.is_none() && text(update, "title").is_none();
        let named = name == HELPER_TOOL && text(update, "name").is_none();
        let question = Reworded::mcp(crate::mcp_setup::NAME, crate::mcp::ask::NAME).map(|said| said.title).filter(|said| self.is_own_question_call(call) && text(update, "title").is_some_and(|title| title != said));
        if !titled && !named && question.is_none() {
            return None;
        }
        let mut frame = update.as_object()?.clone();
        if titled {
            // The tool that hands work to a helper has no word of its own for a person (`invoke_agent`): the policy that refused it says the helper's name, and a frame that does not is a helper with no name.
            let title = if name == HELPER_TOOL { refused_helper(update).unwrap_or(UNNAMED_HELPER) } else { name };
            frame.insert("title".into(), json!(title));
        }
        if named {
            frame.insert("name".into(), json!(name));
        }
        if let Some(said) = question {
            frame.insert("title".into(), json!(said));
            // The agent's request for leave to make the call comes with the whole call as its title too, and is no frame that this reads: it would put the whole call back as the title of the row, and a Stop
            // that ends the row says that title. The id that makes the call Cursio's question tool is in no frame that `reword_call` is given, so the frame says it there, and the words it then gives the call stay.
            if let Some(meta) = frame.entry("_meta").or_insert_with(|| json!({})).as_object_mut() {
                meta.insert(OWN_QUESTION_MARK.into(), json!(true));
            }
        }
        Some(HelperFrame::Said { update: Value::Object(frame), fact: None })
    }

    /// Gemini CLI puts every call of a tool of an MCP server to the person before it runs (`session/request_permission`, kind `other`, four offers: `proceed_always_server` and `proceed_always_tool`, which allow always,
    /// `proceed_once`, which allows once, and `cancel`, which rejects once), and its card for Cursio's own question tool has the whole call for its title, the questions and all, so a person was asked to allow a
    /// call that is a question and then asked the question. The call is Cursio's own question tool when the name that its id says (`name_in_id`) is `mcp_`, the server Cursio gives a Thread, `_` and the tool
    /// that asks (`mcp_cursio_ask_user_question`); another tool of that server, and the same tool name on another server, are no such call. Gemini CLI joins the names of a server and of a tool with an
    /// underscore, so the name alone cannot tell the tool `ask_user_question` of the server `cursio` from the tool `user_question` of a server `cursio_ask`: the Thread asks it of a call only while the address
    /// of its own tools is open.
    fn is_own_question_call(&self, call: &str) -> bool {
        let Some(name) = name_in_id(call) else {
            return false;
        };
        name.strip_prefix("mcp_").and_then(|rest| rest.strip_prefix(crate::mcp_setup::NAME)).and_then(|rest| rest.strip_prefix('_')) == Some(crate::mcp::ask::NAME)
    }

    /// SEEN on 0.68.0 (the real call of Cursio's `pane_list`, whose answer failed its schema): the update of a call of a tool of a server that failed says the error as the wrapper that the agent sent its model, `MCP tool
    /// 'pane_list' reported tool error for function call: {"name":"pane_list","args":{}} with response: [{"functionResponse": ...}]`, and the message inside it is the JSON text of a list of what was wrong, each with a
    /// `message` of its own. The row says the first of them (`Invalid input: expected record, received array`) and leaves out the call and what it was given, which the title of the row says. A failed update
    /// whose text does not parse as that wrapper, or lacks a key of it, is left whole (see `tool_error_line`).
    ///
    /// The call of a command that Gemini CLI moved to the background ends with words that end in the key of ITS screen, which shows what the command prints (`Command moved to background (PID: 79292). Output
    /// hidden. Press Ctrl+B to view.`, SEEN on 0.68.0): the row says them without that sentence, as the agent's words for what it did, and the key is no key of this window. Only that sentence, at the end of the words
    /// that begin so, is left out.
    ///
    /// The call that tells the topic (`topic_of`) ends with a note that its adapter writes in Markdown for its model; the row says the same words as plain lines (`plain_topic`).
    fn result_without_marks(&self, update: &Value) -> Option<Value> {
        if text(update, "status") == Some("completed") {
            return without_the_key_of_its_screen(update).or_else(|| topic_in_plain_lines(update));
        }
        if text(update, "status") != Some("failed") {
            return None;
        }
        let mut said = update.clone();
        let mut mended = false;
        for block in said.get_mut("content")?.as_array_mut()? {
            let at = if block.get("content").is_some() { "/content/text" } else { "/text" };
            let Some(words) = block.pointer_mut(at) else { continue };
            let Some(line) = words.as_str().and_then(tool_error_line) else { continue };
            *words = Value::String(line);
            mended = true;
        }
        mended.then_some(said)
    }

    /// The call that a loaded session tells by its tool's display name alone (`ReadFile`, `Shell`, `WriteFile`), told as it was live, from what the chat file of the session keeps of it (`gemini_replayed`).
    ///
    /// SEEN on a real run of 2026-12-12 (Gemini CLI 0.73.0, a turn that read a file, ran `echo done` and wrote a file, and its session loaded by a second start): `session/load` told each call once, ended, as
    /// `ReadFile`, `Shell` and `WriteFile`, with no place for the read and no words for the command, and the program's own chat file of the session held the arguments and the printed words of all three.
    fn replayed_call(&self, session: &str, folder: &Path, update: &Value) -> Option<Value> {
        super::gemini_replayed::told_again(session, folder, update)
    }

    /// SEEN on Gemini CLI (the real run of 2026-12-09 in its `plan` mode, the model `gemini-3-flash-preview`): the permission to leave plan mode is titled `Requesting plan approval for: PATH`, PATH being the file that
    /// the model wrote its plan to a call before, and it has no content, no input and the offers `Allow` and `Reject`. A title of any other shape is no such ask, and a path with a line break in it is not one file.
    fn plan_file_of_approval(&self, title: &str) -> Option<(String, String)> {
        let path = title.trim().strip_prefix("Requesting plan approval for:")?.trim();
        (!path.is_empty() && !path.contains('\n')).then(|| (path.to_string(), "Requesting plan approval".to_string()))
    }

    /// READ in the source of Gemini CLI 0.73.0 (its `resolvePrompt`; no real run has attached a file whose name needs escaping): a `resource_link` whose address begins with `file://` is read as
    /// `part.uri.slice("file://".length)`, and that string is what `resolveAtCommandPath` looks for on the disk as it is, with no undoing of `%XX`. The address that `wire::file_uri` writes for
    /// `/Users/me/My Doc.pdf` is `file:///Users/me/My%20Doc.pdf`, a name that is not on the disk: the adapter skips the file with a warning among the model's thoughts, and the model is told the escaped
    /// name and nothing of what is in the file. The path as it is has a name that is on the disk.
    fn plain_link_address(&self) -> bool {
        true
    }
}

/// The sentence that ends the words of a command that Gemini CLI moved to the background, and names a key of its own screen.
const SCREEN_KEY_SENTENCE: &str = " Press Ctrl+B to view.";

/// The update that ends the call of a command that went to the background, with its words (`Command moved to background (PID: N). Output hidden. Press Ctrl+B to view.`) said without the sentence that names
/// the key of Gemini CLI's screen; `None` for an update whose words are not of that shape, which are left as they came.
fn without_the_key_of_its_screen(update: &Value) -> Option<Value> {
    let mut said = update.clone();
    let mut mended = false;
    for block in said.get_mut("content")?.as_array_mut()? {
        let at = if block.get("content").is_some() { "/content/text" } else { "/text" };
        let Some(words) = block.pointer_mut(at) else { continue };
        let Some(kept) = words.as_str().filter(|words| words.starts_with("Command moved to background (PID: ")).and_then(|words| words.strip_suffix(SCREEN_KEY_SENTENCE)).map(str::to_string) else {
            continue;
        };
        *words = Value::String(kept);
        mended = true;
    }
    mended.then_some(said)
}

/// The topic that Gemini CLI tells the session is about, from the title of the call that tells it: SEEN on 0.68.0 in two real runs, a call of the kind `think` titled `Update topic to: "Creating and editing
/// big.txt"`, which is the name of the agent's tool and the topic in quotes, and which the model makes at the start of a turn and again when the work changes. The row says the topic, which is what the agent says it
/// is doing, in its own words, and not the name of its tool. A title of any other shape, a call of another kind, a topic with nothing in it, one with a line break in it and one that is not in quotes are left as they came.
fn topic_of(call: &CallWords<'_>) -> Option<String> {
    if call.kind != "think" {
        return None;
    }
    let topic = call.title.trim().strip_prefix("Update topic to:")?.trim().strip_prefix('"')?.strip_suffix('"')?.trim();
    (!topic.is_empty() && !topic.contains(char::is_control)).then(|| topic.to_string())
}

/// The update that ends the call that tells the topic, with the words of its note said as plain lines (`plain_topic`); `None` for an update with no such note, which is left as it came.
fn topic_in_plain_lines(update: &Value) -> Option<Value> {
    let mut said = update.clone();
    let mut mended = false;
    for block in said.get_mut("content")?.as_array_mut()? {
        let at = if block.get("content").is_some() { "/content/text" } else { "/text" };
        let Some(words) = block.pointer_mut(at) else { continue };
        let Some(plain) = words.as_str().and_then(plain_topic) else { continue };
        *words = Value::String(plain);
        mended = true;
    }
    mended.then_some(said)
}

/// The note that ends the call that tells the topic, as plain lines. SEEN on 0.68.0 in two real runs (`captures/gemini-2026-12-11-edit`, calls T1 and T6): the adapter writes the note for its model in Markdown, a
/// heading with a mark of its own and the topic in bold (`## ... Topic: **Creating and editing big.txt**`), the summary under a bold `**Summary:**`, and a quote that opens with the tag of its kind (`> [!STRATEGY]`) and holds the intent
/// (`> **Intent:** ...`). A row shows lines, so the marks of the Markdown were lines of its own in it. They are taken out and nothing else is: the marks of a heading (`##`), the pairs of `**` round words, the marks of a quote
/// (`>`) and the line that is only the tag of a quote's kind; every word, the other lines, a list's own marks and a `**` that has no closing one stay, and a run of blank lines is one. `None` for any text whose first line
/// with words is no heading that says `Topic:`, which is left as it came.
fn plain_topic(words: &str) -> Option<String> {
    let first = words.lines().find(|line| !line.trim().is_empty())?;
    let heading = without_heading_marks(first);
    if heading.len() == first.len() || !heading.trim_start_matches(|ch: char| !ch.is_alphanumeric()).starts_with("Topic:") {
        return None;
    }
    let mut lines: Vec<String> = Vec::new();
    for line in words.lines() {
        let line = line.trim_end();
        let (quoted, line) = match unquoted(line) {
            Some(inner) => (true, inner),
            None => (false, line),
        };
        // The tag of the kind of a quote is a mark and no words.
        if quoted && is_quote_tag(line) {
            continue;
        }
        let plain = without_bold_marks(without_heading_marks(line));
        let blank = plain.trim().is_empty();
        if blank && lines.last().is_none_or(String::is_empty) {
            continue;
        }
        lines.push(if blank { String::new() } else { plain });
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    Some(lines.join("\n"))
}

/// A line of a quote without the marks of the quote (`>`, one space after each, and the marks of a quote inside it); `None` for a line that is no quote's.
fn unquoted(line: &str) -> Option<&str> {
    let mut rest = line.trim_start().strip_prefix('>')?;
    loop {
        rest = rest.strip_prefix(' ').unwrap_or(rest);
        match rest.trim_start().strip_prefix('>') {
            Some(deeper) => rest = deeper,
            None => return Some(rest),
        }
    }
}

/// Whether a line of a quote is only the tag of its kind (`[!STRATEGY]`): `[!`, a name of letters, digits, `_` and `-`, and `]`.
fn is_quote_tag(line: &str) -> bool {
    line.trim().strip_prefix("[!").and_then(|rest| rest.strip_suffix(']')).is_some_and(|name| !name.is_empty() && name.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-')))
}

/// A line of a heading without the marks of the heading: one to six `#` and the space after them. A line whose `#` is no heading's (no space after it, or seven of them) is left as it is.
fn without_heading_marks(line: &str) -> &str {
    let marks = line.len() - line.trim_start_matches('#').len();
    match line[marks..].strip_prefix(' ') {
        Some(rest) if (1..=6).contains(&marks) => rest.trim_start(),
        _ => line,
    }
}

/// A line without the marks of its bold words: each `**` that has a closing `**` after words, and that one. A `**` that is never closed and a pair with nothing between them are text and stay.
fn without_bold_marks(line: &str) -> String {
    let mut plain = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find("**") {
        let after = &rest[open + 2..];
        match after.find("**") {
            Some(close) if close > 0 => {
                plain.push_str(&rest[..open]);
                plain.push_str(&after[..close]);
                rest = &after[close + 2..];
            }
            _ => break,
        }
    }
    plain.push_str(rest);
    plain
}

/// The one line that the error of a call of a tool of a server holds, where `words` is the wrapper that Gemini CLI says it in: `MCP tool 'NAME' reported tool error for function call: CALL with response: [{"functionResponse":
/// {"name": NAME, "response": {"error": {"message": MESSAGE, "isError": true}}}}]`. What follows `with response: ` is read as JSON, and MESSAGE is taken from the first entry of the array. A MESSAGE that is the JSON text of a
/// list is the list of what was wrong (`[{"code": ..., "message": "Invalid input: ..."}]`) and the line is the `message` of the first of them; a MESSAGE that is not JSON is the line as it stands. `None` for words that do not begin
/// `MCP tool '` and say `reported tool error`, have no `with response: ` that is followed by an array, an array without that path of keys, a message that is the JSON text of an object, of a list with nothing in it or of one
/// with an entry that has no `message`, and a line that is empty: all of them are left whole, as no wire showed what they mean.
fn tool_error_line(words: &str) -> Option<String> {
    if !words.strip_prefix("MCP tool '")?.contains("reported tool error") {
        return None;
    }
    let mark = "with response: ";
    let response = words.match_indices(mark).find_map(|(at, _)| serde_json::from_str::<Value>(&words[at + mark.len()..]).ok().filter(Value::is_array))?;
    let message = response.pointer("/0/functionResponse/response/error/message")?.as_str()?;
    let line = match serde_json::from_str::<Value>(message) {
        Ok(Value::Array(list)) => list.iter().map(|issue| issue.get("message")?.as_str()).collect::<Option<Vec<_>>>()?.first()?.to_string(),
        Ok(Value::Object(_)) => return None,
        _ => message.to_string(),
    };
    let line = line.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// The tool of Gemini CLI that hands work to a helper: its docs call the tool `invoke_agent` and the helper the `Generalist Agent`. SEEN (a real turn whose policy refused it): the call is told by ONE update and no
/// `tool_call`, for the id `invoke_agent__invoke_agent_<digits>`, kind `think`, status `failed`, no title, and the one text `Tool execution for "Generalist Agent" denied by policy.`. A call that was let through
/// is not seen yet, so it is read as the call of any helper is.
const HELPER_TOOL: &str = "invoke_agent";

/// What a helper whose call says no name is called: the word that the Thread has for a helper with no name of its own, which the window says in the person's language.
const UNNAMED_HELPER: &str = "Subagent";

/// The longest name of a helper that a refusal may say for the row to take it for one: a helper's name is a word or two.
const MOST_HELPER_NAME: usize = 60;

/// The name of the helper in the sentence that tells that the policy refused its call, which is the whole of the update's text and has this one shape: `Tool execution for "NAME" denied by policy.`. A name with a quote
/// in it, one that is empty or long, one with a control character, and every other sentence (one that only holds the words `denied by policy`, or has more before or after them) say no name, and the row has no name then.
fn refused_helper(update: &Value) -> Option<&str> {
    let words = update.get("content")?.as_array()?.iter().find_map(|block| block.pointer("/content/text").or_else(|| block.get("text")).and_then(Value::as_str))?;
    let name = words.trim().strip_prefix("Tool execution for \"")?.strip_suffix("\" denied by policy.")?.trim();
    (!name.is_empty() && name.chars().count() <= MOST_HELPER_NAME && !name.contains('"') && !name.chars().any(char::is_control)).then_some(name)
}

/// The key in the `_meta` of a frame by which `helper_frame` tells `reword_call` that the call is Cursio's own question tool, which only the id of the call says.
const OWN_QUESTION_MARK: &str = "cursio_own_question";

/// The name of the tool that the id of a call of Gemini CLI says. SEEN on 0.68.0 (`traces/gemini/gemini_read.jsonl`): `read_file__read_file_1796398418631_0`, the name, two underscores, the same name, an underscore, the
/// time in milliseconds, an underscore and a count; the call of a tool of a server is `mcp_cursio_pane_list__mcp_cursio_pane_list_1796399407535_0`. An id of another shape (another agent's, or one whose two names differ) is no
/// one's, and so `None`.
fn name_in_id(id: &str) -> Option<&str> {
    let (name, rest) = id.split_once("__")?;
    let stamp = rest.strip_prefix(name)?.strip_prefix('_')?;
    let numbers = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    (!name.is_empty() && name.len() <= MOST_TOOL_NAME && stamp.split('_').count() <= 2 && stamp.split('_').all(numbers)).then_some(name)
}

/// The longest name of a mode that `mode_said_in_words` takes for one: the ids of Gemini CLI's modes are a word.
const MOST_MODE_NAME: usize = 64;

/// What kind each of Gemini CLI's modes is (`mode_look`), from the words of its fixture (`chat_options.rs`), which a real `session/new` of 0.68.0 (2026-11-21) gives again id for id: Default "prompts for approval", Auto Edit `autoEdit` (the edits
/// are approved), YOLO `yolo` "auto-approves all tools" and Plan. Its ACP page words the call `setSessionMode` as "the approval level for tool calls, for example
/// `auto-approve`", but that example is none of the four ids that it lists, so no row is written for it: an id that nobody has seen is a quiet dot. The model of a
/// Thread is written with `session/set_model` (the page calls it `unstable_setSessionModel`), which the engine does for any agent whose `session/new` lists `models` and no
/// `configOptions`: Gemini's does, so the card needs no word of its own for it (`acp::tests::gemini_dialect` pins both).
const MODE_LOOK: super::mode_look::ModeLook = {
    use super::mode_look::ModeKind::*;
    super::mode_look::ModeLook { modes: &[("default", AsksFirst), ("autoEdit", EditsOnly), ("yolo", FullAccess), ("plan", Plan)], others: &[] }
};

/// What the words of a Gemini CLI start line mean for its power (`power`). Gemini's default mode "Prompts for approval" (`chat_options.rs` fixture `gemini`, and the same words in a real `session/new`), so it is at
/// least `Safe`. The rows were first made from the public page `docs/cli/cli-reference.md` of `google-gemini/gemini-cli` on `main` (read on 2026-10-25) and the frames of `chat_options.rs`; since 2026-11-21 every flag and
/// value of them is read off the `--help` of a real Gemini CLI 0.68.0 (npm, run in a private home), and each `why` quotes the help's own words (`gemini_real_help_tests` reads them against the help as it printed them).
/// What that help settled that the page had not: `-y` and `--yolo` are ONE line, `-y, --yolo`, and not marked deprecated (the page called `-y` the deprecated spelling); the choices of `--approval-mode` are exactly
/// `default`, `auto_edit`, `yolo` and `plan`; it is `--experimental-acp` that is deprecated (`gemini --acp` is the start of a Thread). A row at `Safe` is a flag that is NAMED and raises nothing, with its reason in `why`:
/// since 2026-11-21 that is also `-w, --worktree` (as on the cards of Claude Code, Codex and Cursor Agent), `--include-directories`, `--allowed-tools` (which names tools to run without confirmation and, as Claude Code's
/// `--allowedTools`, does not say which are wide) and `-s, --sandbox`. No other flag is added: `--policy` and `--admin-policy` load policy files whose rules this table cannot read, so no level is read from them, and
/// the rest of the help (`--acp`, `-e`, `-o`, `-r`, `--session-id` ...) names no power at all.
const POWER: super::power::PowerTable = super::power::PowerTable {
    floor: super::power::Level::Safe,
    words: &[
        super::power::PowerWord {
            flags: &["--yolo", "-y"],
            value: None,
            level: super::power::Level::Full,
            why: "`gemini --help` of 0.68.0 (read on 2026-11-21): `-y, --yolo` \"Automatically accept all actions\" is ONE line for both spellings and is not marked deprecated (the public cli-reference.md of gemini-cli, read on 2026-10-25, called `-y` the deprecated spelling); its `session/new` words the mode `yolo` \"Auto-approves all tools\", and `--yolo` is on our list of words that mean no questions (agent_sheet_never.rs)",
        },
        super::power::PowerWord {
            flags: &["--approval-mode"],
            value: Some("yolo"),
            level: super::power::Level::Full,
            why: "`gemini --help` of 0.68.0 (read on 2026-11-21) words this choice of `--approval-mode` \"yolo (auto-approve all tools)\"; its `session/new` words the mode of that name \"Auto-approves all tools\", and the public cli-reference.md of gemini-cli (read on 2026-10-25) lists it too",
        },
        super::power::PowerWord {
            flags: &["--approval-mode"],
            value: Some("auto_edit"),
            level: super::power::Level::Edits,
            why: "`gemini --help` of 0.68.0 (read on 2026-11-21) words this choice of `--approval-mode` \"auto_edit (auto-approve edit tools)\"; its `session/new` words the mode `autoEdit` \"Auto-approves edit tools\": files change without asking, commands still ask",
        },
        super::power::PowerWord {
            flags: &["--approval-mode"],
            value: Some("plan"),
            level: super::power::Level::Safe,
            why: "not raised: `gemini --help` of 0.68.0 (read on 2026-11-21) words this choice of `--approval-mode` \"plan (read-only mode)\", and its `session/new` words the mode \"Read-only mode\"",
        },
        super::power::PowerWord {
            flags: &["--approval-mode"],
            value: Some("default"),
            level: super::power::Level::Safe,
            why: "not raised: `gemini --help` of 0.68.0 (read on 2026-11-21) words this choice of `--approval-mode` \"default (prompt for approval)\", which is what the floor says already (its `session/new` words the mode \"Prompts for approval\")",
        },
        super::power::PowerWord {
            flags: &["-w", "--worktree"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `gemini --help` of 0.68.0 (read on 2026-11-21): `-w, --worktree` \"Start Gemini in a new git worktree\"; the session works in another checkout and asks for what its other words say, so it is named and not counted",
        },
        super::power::PowerWord {
            flags: &["--include-directories"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `gemini --help` of 0.68.0 (read on 2026-11-21): `--include-directories` \"Additional directories to include in the workspace\"; it widens where the tools may work and not whether they ask",
        },
        super::power::PowerWord {
            flags: &["--allowed-tools"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `gemini --help` of 0.68.0 (read on 2026-11-21): `--allowed-tools` \"Tools that are allowed to run without confirmation\" (marked DEPRECATED there, for the Policy Engine); it names tools and the help does not say which of them are wide, so no level can be read from it",
        },
        super::power::PowerWord {
            flags: &["-s", "--sandbox"],
            value: None,
            level: super::power::Level::Safe,
            why: "not raised: `gemini --help` of 0.68.0 (read on 2026-11-21): `-s, --sandbox` \"Run in sandbox?\"; it asks the program to run in its sandbox and says nothing of what is asked before a tool runs, so it is named and not counted",
        },
    ],
    // What each mode of a Gemini CLI Thread means (build76): the ids are the CLI's own as its ACP mode says them (`autoEdit`, where the flag
    // above spells `auto_edit`), the words are in `chat_options.rs` fixture `gemini` (`acpUtils.ts` `buildAvailableModes`).
    mode_power: &[
        super::power::ModePower {
            id: "default",
            name: "default",
            level: super::power::Level::Safe,
            why: "the agent words it \"Prompts for approval\" (chat_options.rs fixture `gemini`; the same words in a real `session/new` of 0.68.0, 2026-11-21), which is what the floor says",
        },
        super::power::ModePower {
            id: "autoEdit",
            name: "auto edit",
            level: super::power::Level::Edits,
            why: "the agent words it \"Auto-approves edit tools\" (chat_options.rs fixture `gemini`; the same words in a real `session/new` of 0.68.0, 2026-11-21): files change without asking, commands still ask",
        },
        super::power::ModePower {
            id: "yolo",
            name: "yolo",
            level: super::power::Level::Full,
            why: "the agent words it \"Auto-approves all tools\" (chat_options.rs fixture `gemini`; the same words in a real `session/new` of 0.68.0, 2026-11-21), and `--yolo` above is Full on the same words",
        },
        super::power::ModePower {
            id: "plan",
            name: "plan",
            level: super::power::Level::Safe,
            why: "the agent words it \"Read-only mode\" (chat_options.rs fixture `gemini`; the same words in a real `session/new` of 0.68.0, 2026-11-21)",
        },
    ],
    bare: None,
    terminal_only: &[],
};

/// What the settings sheet says of Gemini CLI (`agent_sheet`). The file is real (a real 0.68.0 read `general.enableAutoUpdate` and `general.enableAutoUpdateNotification` from it on 2026-11-21, and its hooks are
/// in it), but the key of this sheet is not seen: `theme` is from its documentation, from memory, and newer builds keep it under `ui`, so both places are read.
const SHEET: SettingsSheet = SettingsSheet {
    door: tr_const!("Gemini CLI settings"),
    file: Some(SettingsFile { names: &["settings.json"], format: FileFormat::Json }),
    keys: &[SettingKey {
        id: "theme",
        label: "Theme",
        about: "The colors of Gemini CLI's own screen",
        paths: &[&["ui", "theme"], &["theme"]],
        kind: KeyKind::Text,
    }],
    counted: &[],
    rules: &[project_file("GEMINI.md"), folder_file("GEMINI.md")],
    project_servers: &[".gemini/settings.json"],
};

/// What Gemini CLI has, kept by `asked.rs`: a real 0.68.0 does not list its sessions over ACP (`session/list` answers `-32601`; see `asked_sessions`), so what is kept for a folder is what the chat files of the
/// program say of it (`gemini_sessions`).
pub struct GeminiAsked;

pub static ASKED: GeminiAsked = GeminiAsked;

impl super::VendorAskedStore for GeminiAsked {
    fn sessions(
        &self,
        roots: &[PathBuf],
        dir: &Path,
        reach: crate::sessions::Reach<'_>,
    ) -> Vec<crate::sessions::Past> {
        crate::asked::sessions_in(crate::sessions::Product::Gemini, dir, roots, reach)
    }

    fn has_content(&self, dir: &Path, who: &str, cwd: &Path, id: &str) -> bool {
        crate::asked::has_content(dir, who, cwd, id)
    }

    /// Still false: the program answers `Method not found` to the ask. What the Agents page says of that (`agents_health.rs`: that Cursio shows only the Threads that it began) is older than the chat files that
    /// the Sessions panel now reads (`gemini_sessions`) and is left to be reworded there; its test (`agents_health::gemini_sessions_tests`) pins the sentence as it is.
    fn lists_when_asked(&self) -> bool {
        false
    }

    /// Gemini CLI keeps a chat file for each session (`gemini_sessions`), and a Thread that goes back to one shows its last words from the end of that file where this computer has the folder of chats.
    fn reads_tail(&self) -> bool {
        super::gemini_sessions::can_read()
    }

    /// The chat files are kept folder by folder, so the folder is what finds one (`tail_in`); the id alone finds none (the default `tail` says nothing).
    fn tail_in(&self, cwd: &Path, id: &str, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
        super::gemini_sessions::tail_rows(cwd, id, exchanges)
    }
}

impl VendorHooks for GeminiHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        gemini(report)
    }

    fn folder(&self) -> PathBuf {
        gemini_folder()
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        let path = folder.join("settings.json");
        let place = shown(&path);
        // A folder that holds only Antigravity's is not Gemini CLI's (`home_marks`).
        if !folder.exists() || !SPEC.folder_is_its_own(folder) {
            return (Hooked::NotHere, place);
        }
        let text = match read_for_status(&path) {
            Ok(text) => text,
            Err(problem) => return (Hooked::Unreadable(problem), place),
        };
        let state = match gemini_has(text.as_deref()) {
            Err(problem) => Hooked::Unreadable(format!("{place} {problem}")),
            Ok(have) if have.is_empty() => Hooked::No,
            Ok(have) if have.len() == GEMINI_EVENTS.len() => Hooked::Yes,
            Ok(have) => Hooked::Partly(have.len(), GEMINI_EVENTS.len()),
        };
        (state, place)
    }

    fn install_or_remove(&self, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        gemini_command(verb, dry)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        gemini_command_at(&folder.join("settings.json"), verb, dry)
    }

    fn reply_of(&self, _report: Option<&Value>) -> Option<&'static str> {
        Some("{}")
    }

    fn session_start_reply(&self, report: &Value, hint: &str) -> Option<String> {
        if report.get("hookEventName").is_some() {
            return None;
        }
        if text(report, "hook_event_name") != Some("SessionStart") {
            return None;
        }
        if !matches!(text(report, "source"), None | Some("startup" | "resume" | "clear" | "compact" | "fork")) {
            return None;
        }
        Some(
            json!({
                "hookSpecificOutput": {
                    "hookEventName": "SessionStart",
                    "additionalContext": hint,
                }
            })
            .to_string(),
        )
    }
}

/// What Gemini CLI is set to run. Gemini CLI wants a JSON object on standard
/// output from every hook, whoever runs it, so outside Cursio it is `{}` (kept by a test, see `RUN_CLAUDE`).
#[cfg(any(test, test_support))]
pub const RUN_GEMINI: &str = r#"if [ -n "$CURSIO_BIN" ]; then "$CURSIO_BIN" hook gemini; else echo '{}'; fi"#;

/// The events of Gemini CLI that Cursio is told of: a session begins and ends,
/// a turn begins and ends, a tool is done, and the user is asked. On a real 0.68.0
/// (2026-11-21) its screen fired five of the six (not `Notification`: no ask was made)
/// and ACP three (`BeforeAgent`, `AfterAgent`, `SessionEnd`).
pub const GEMINI_EVENTS: [&str; 6] =
    ["SessionStart", "BeforeAgent", "AfterTool", "Notification", "AfterAgent", "SessionEnd"];

/// How many milliseconds Gemini CLI lets one of Cursio's hooks take (it gives
/// a minute): each one tells a socket and is done.
pub const GEMINI_TIMEOUT: u64 = 5000;

/// One of Cursio's hooks, as it stands in Gemini CLI's `settings.json`.
pub fn gemini_hook() -> Value {
    json!({ "name": "cursio", "type": "command", "command": run_for("gemini"), "timeout": GEMINI_TIMEOUT })
}

/// Gemini CLI's `~/.gemini/settings.json`, with only what tells Cursio in it.
pub fn gemini_settings() -> String {
    let hooks: serde_json::Map<String, Value> = GEMINI_EVENTS
        .into_iter()
        .map(|event| (event.to_string(), json!([{ "matcher": "*", "hooks": [gemini_hook()] }])))
        .collect();
    pretty_json(&json!({ "hooks": hooks }))
}

/// What Gemini CLI's hooks are told: Claude Code's way, with events of its own
/// (`BeforeAgent` when a turn begins, `AfterAgent` when it ends).
pub fn gemini(report: &Value) -> Verdict {
    let Some(event) = text(report, "hook_event_name") else {
        return Verdict::Nothing;
    };
    match event {
        "BeforeAgent" => Verdict::Say(Told {
            state: Some(AgentState::Working),
            task: text(report, "prompt").map(str::to_string),
            ..Told::default()
        }),
        // A tool is done: the user said yes to it, or it needed no one's say.
        "BeforeTool" | "AfterTool" => Verdict::Say(Told {
            state: Some(AgentState::Working),
            activity: text(report, "tool_name")
                .filter(|_| event == "AfterTool")
                .and_then(|tool| other_step(tool, report.get("tool_input").unwrap_or(&Value::Null))),
            ..Told::default()
        }),
        "Notification" => Verdict::state(AgentState::Waiting, text(report, "message").map(str::to_string)),
        // `prompt_response` of an answer that came in chunks holds the text and then the chunks of it again (three real 0.68.0 turns, 2026-11-21): the first copy is the answer (`without_the_second_copy`).
        "AfterAgent" => Verdict::state(AgentState::Done, text(report, "prompt_response").map(without_the_second_copy).map(str::to_string)),
        "SessionStart" => match text(report, "source") {
            Some("startup" | "resume" | "clear") | None => Verdict::Clear,
            Some(_) => Verdict::Nothing,
        },
        "SessionEnd" => Verdict::Clear,
        _ => Verdict::Nothing,
    }
}

/// Where Gemini CLI keeps its things: `.gemini` in the folder it is told to
/// treat as home (`GEMINI_CLI_HOME`), or in the home of the user.
pub fn gemini_folder() -> PathBuf {
    match crate::moved_homes::var_os("GEMINI_CLI_HOME").filter(|path| !path.is_empty()) {
        Some(root) => PathBuf::from(root).join(".gemini"),
        None => procinfo::home().unwrap_or_default().join(".gemini"),
    }
}

/// Where Gemini CLI keeps its settings.
pub fn gemini_path() -> PathBuf {
    gemini_folder().join("settings.json")
}

/// The settings with Cursio's hooks in them, and which events were added to.
/// Gemini CLI has them the way Claude Code does, for everything.
pub fn gemini_add(text: Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String> {
    hooks_add_matching(text, "gemini", &GEMINI_EVENTS, &gemini_hook(), Some("*"))
}

pub fn gemini_remove(text: Option<&str>) -> Result<Option<(String, Vec<String>)>, String> {
    hooks_remove(text, "gemini")
}

pub fn gemini_has(text: Option<&str>) -> Result<Vec<&'static str>, String> {
    hooks_has(text, "gemini", &GEMINI_EVENTS)
}

/// The same for Gemini CLI: its settings are one file.
pub fn gemini_command(verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    gemini_command_at(&gemini_path(), verb, dry)
}

pub fn gemini_command_at(path: &Path, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    json_command(
        path,
        verb,
        dry,
        |path| status_json(path, "gemini", &GEMINI_EVENTS.len(), gemini_has),
        |text| gemini_add(text).map(|done| done.map(|(text, _)| text)),
        |text| gemini_remove(text).map(|done| done.map(|(text, _)| text)),
    )
}

/// The longest answer that `without_the_second_copy` looks through: the look is the square of the length, and the text is the program's.
const MOST_LOOKED_THROUGH: usize = 8_000;

/// The shortest second copy that is taken for one (letters without the blanks): a word that ends a sentence is no copy of it.
const LEAST_SECOND_COPY: usize = 4;

/// The words of an answer that Gemini CLI told in chunks hold the text and then the chunks of it again, the second copy without the first chunk and spaced as the model's pieces were
/// (`prompt_response` of three real turns of 0.68.0: `The first word is **alpha**.  first  word  is  ** alpha**.`). The first copy is the answer. It ends where the rest of the words, but
/// for their blanks, is a SHORTER tail of what stands before: the words up to that blank are kept. An answer that has no such blank, one that repeats itself whole (`Yes.  Yes.`), a tail
/// of fewer than four letters and an answer too long to look through are told as they came.
fn without_the_second_copy(words: &str) -> &str {
    if words.len() > MOST_LOOKED_THROUGH {
        return words;
    }
    let letters: Vec<char> = words.chars().filter(|ch| !ch.is_whitespace()).collect();
    let mut before = 0;
    let mut in_blanks = false;
    for (at, ch) in words.char_indices() {
        if !ch.is_whitespace() {
            in_blanks = false;
            before += 1;
            continue;
        }
        if !in_blanks && before > 0 {
            let after = letters.len() - before;
            if after >= LEAST_SECOND_COPY && after < before && letters[before - after..before] == letters[before..] {
                return &words[..at];
            }
        }
        in_blanks = true;
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(state: AgentState, message: Option<&str>) -> Verdict {
        Verdict::state(state, message.map(str::to_string))
    }

    fn working_at(activity: &str) -> Verdict {
        Verdict::Say(Told { state: Some(AgentState::Working), activity: Some(activity.into()), ..Told::default() })
    }

    #[test]
    fn gemini_works_waits_and_answers() {
        let said = |report: Value| gemini(&report);
        assert_eq!(
            said(json!({"hook_event_name": "BeforeAgent", "prompt": "fix the build"})),
            Verdict::Say(Told {
                state: Some(AgentState::Working),
                task: Some("fix the build".into()),
                ..Told::default()
            })
        );
        // A tool is told of once it is done, with what it did.
        assert_eq!(
            said(json!({"hook_event_name": "AfterTool", "tool_name": "run_shell_command", "tool_input": {"command": "cargo test\nmore"}})),
            working_at("Ran cargo test")
        );
        assert_eq!(
            said(json!({"hook_event_name": "AfterTool", "tool_name": "read_file", "tool_input": {"file_path": "/src/main.rs"}})),
            working_at("Read main.rs")
        );
        assert_eq!(
            said(json!({"hook_event_name": "AfterTool", "tool_name": "replace", "tool_input": {"file_path": "/src/lib.rs"}})),
            working_at("Edited lib.rs")
        );
        assert_eq!(
            said(json!({"hook_event_name": "AfterTool", "tool_name": "google_web_search", "tool_input": {"query": "rust"}})),
            working_at("Searched the web")
        );
        // Before the tool is only work: it may be asked about next.
        assert_eq!(
            said(json!({"hook_event_name": "BeforeTool", "tool_name": "run_shell_command"})),
            state(AgentState::Working, None)
        );
        assert_eq!(
            said(json!({"hook_event_name": "Notification", "notification_type": "ToolPermission", "message": "Allow ls?"})),
            state(AgentState::Waiting, Some("Allow ls?"))
        );
        assert_eq!(
            said(json!({"hook_event_name": "AfterAgent", "prompt": "q", "prompt_response": "All green."})),
            state(AgentState::Done, Some("All green."))
        );
        assert_eq!(said(json!({"hook_event_name": "AfterAgent"})), state(AgentState::Done, None));
        for source in ["startup", "resume", "clear"] {
            assert_eq!(said(json!({"hook_event_name": "SessionStart", "source": source})), Verdict::Clear);
        }
        assert_eq!(said(json!({"hook_event_name": "SessionEnd", "reason": "exit"})), Verdict::Clear);
        assert_eq!(said(json!({"hook_event_name": "PreCompress"})), Verdict::Nothing);
        assert_eq!(said(json!({"prompt": "no event"})), Verdict::Nothing);
    }

    #[test]
    fn gemini_has_entries_that_match_everything_and_the_rest_of_its_settings_stay() {
        let before = r#"{"ui": {"theme": "dark"}, "hooks": {"AfterAgent": [{"matcher": "*", "hooks": [{"name": "mine", "type": "command", "command": "./log.sh"}]}]}}"#;
        let (after, added) = gemini_add(Some(before)).unwrap().unwrap();
        assert_eq!(added, GEMINI_EVENTS);
        let value: Value = serde_json::from_str(&after).unwrap();
        assert_eq!(value["ui"]["theme"], "dark");
        let after_agent = value["hooks"]["AfterAgent"].as_array().unwrap();
        assert_eq!(after_agent.len(), 2, "his entry is kept, and ours is beside it");
        assert_eq!(after_agent[0]["hooks"][0]["name"], "mine");
        assert_eq!(after_agent[1]["matcher"], "*");
        assert_eq!(after_agent[1]["hooks"][0]["name"], "cursio");
        // Not added twice.
        assert!(gemini_add(Some(&after)).unwrap().is_none());
        assert_eq!(gemini_has(Some(&after)).unwrap().len(), GEMINI_EVENTS.len());
        // Taken out, his are left.
        let (gone, removed) = gemini_remove(Some(&after)).unwrap().unwrap();
        assert_eq!(removed.len(), GEMINI_EVENTS.len());
        let value: Value = serde_json::from_str(&gone).unwrap();
        assert_eq!(value["hooks"]["AfterAgent"].as_array().unwrap().len(), 1);
        assert_eq!(value["hooks"].as_object().unwrap().len(), 1, "the lists that were only ours are gone");
        assert_eq!(value["ui"]["theme"], "dark");
        assert!(gemini_remove(Some(&gone)).unwrap().is_none());
    }
}
