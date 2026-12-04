//! What a person chose on an agent's own screen before sending its first message is asked of the Thread that comes back.
//!
//! An agent writes its session with the first message, so a screen that has sent nothing has no file that says what was chosen on it, and the Thread that took the screen's place began at the agent's own
//! defaults. What was chosen stands on the rows of the screen and nowhere else, and the window reads them from the pane's grid where no file says it: a file that DOES say it wins over the rows. There are
//! two readers and a group of tests for each:
//!
//! - Cursor Agent and OpenCode (`vendors::session_picks::mode_on_screen`): Cursor Agent makes its chat's store, and OpenCode its session in the database, with the FIRST message. Shift+Tab on Cursor
//!   Agent's screen, or Tab on OpenCode's, before it is written to no file, so the Thread that opened had its own mode (a real v2026.11.05 and a real 1.19.0, 2026-11-10: the person set Plan, saw it on the
//!   screen, and the Thread said agent and build). Such a screen has no session to name either, so the trips are the ones the person made, with none: the window asks the agent what it has (a stand-in
//!   that has nothing) and the Thread is a new one.
//! - Claude Code and Codex (`vendors::session_picks_screen`): the mode that Shift+Tab walked to and the level that a menu set are on the rows of the screen, and the Thread began at the agent's own
//!   defaults. The screen is a stand-in pane whose grid holds the rows as the agent draws them, and no file is written; where a test wants one it writes it as the agent does.
//!
//! The agents are stand-ins: what the screen draws is fed to the pane's grid by the test, the files of the agent are made by the test in a place of its own, and what the window would have asked of the
//! Thread is read from `fork_carry::asked_in_test`. No agent runs.

use super::door_tests::{quiet_workspace, tab_of};
use super::fork_carry::asked_in_test;
use super::popover_kit::window;
use super::switch_fresh_screen_tests::NO_SESSIONS;
use super::switch_picks_tests::{asked_for, comes_up, option, pair};
use super::switch_unwritten_tests::{folder, homes_in, screen_is_up, session_of, stand_in, stand_in_wrote, with};
use super::*;
use crate::chat::{Event, Setting};
use crate::cursor_store::Bases;
use crate::testkit::sessions::cursor_live::bases_for_test;
use crate::sessions::Product;
use crate::vendors::dsh::iso_of;
use crate::testkit::vendors::session_picks_fixture::{CursorChat, cursor_base, opencode_home, place, seconds_on, user};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// The pane of the screen that goes to a Thread.
const PANE: PaneId = 774;
/// The chat of Cursor Agent and the session of OpenCode that a trip goes back to, where it goes back to one.
const CHAT: &str = "7a1d9b3c-0e5f-4c2a-8d41-5b6c7d8e9f01";
const SESSION: &str = "ses_footer1";
const SONNET: &str = "anthropic/claude-sonnet-4-5";
const GPT: &str = "openai/gpt-5.2";

/// Cursor Agent's options for a chat at `mode`, as its Thread lists them.
fn cursor_options(mode: &str) -> Vec<Setting> {
    vec![option("mode", "mode", mode, &["agent", "plan", "ask"]), option("model", "model", "auto", &["auto", "gpt-5.2"])]
}

/// OpenCode's options for a session at `mode`.
fn opencode_options(mode: &str) -> Vec<Setting> {
    vec![
        option("mode", "mode", mode, &["build", "plan"]),
        option("model", "model", SONNET, &[SONNET, GPT]),
        option("effort", "thought_level", "default", &["default", "high", "max"]),
    ]
}

/// What Cursor Agent's screen draws while its chat is new, from the top of the pane (`vendors/real_screens/cursor-agent-2026.11.05_110x34_empty.txt`), with `foot` over the model's line: it draws
/// one in Plan, Debug and Ask, and none in its own mode.
fn cursor_draws(foot: Option<&str>) -> String {
    let foot = foot.map(|foot| format!("  {foot}\n")).unwrap_or_default();
    format!("\n\n  Cursor Agent\n  v2026.11.05-86047df\n\n\n  → Plan, search, build anything\n\n{foot}  Auto\n  /private/tmp/live/work")
}

/// What OpenCode's screen draws while its session is new (`vendors/real_screens/opencode-1.19.0_110x34_empty.txt`): the prompt box in the middle of the pane, the agent, the model and its provider on
/// the box's last line, and the row of hints under its bar.
fn opencode_draws(agent: &str) -> String {
    format!(
        "\n\n\n\n\n  ┃\n  ┃  Ask anything…\n  ┃\n  ┃  {agent} · glm-5.3-flash router\n  ╹▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀\n                    tab agents  ctrl+p commands\n\n\n  /private/tmp/live/work              1.19.0"
    )
}

/// What the program in front draws on its screen once it is up: `text` from the top of the pane, a row to each line (a program moves down a row with a carriage return and a line feed).
fn screen_shows(ws: &Workspace, pane: PaneId, text: &str, cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.update(cx, |terminal, _| {
        let mut term = terminal.term.lock();
        Processor::<StdSyncHandler>::new().advance(&mut *term, text.replace('\n', "\r\n").as_bytes());
    });
}

/// A trip from a screen to a Thread.
struct Trip {
    product: Product,
    /// What the screen has drawn.
    draws: String,
    /// What the pane's last Thread had picked (the pane holds it), or nothing for a pane that began as a screen.
    held: Option<Vec<Setting>>,
    /// The session the pane is going back to, where it is going back to one. None is a screen that has sent nothing.
    session: Option<&'static str>,
    /// What the agent of the Thread that comes back says of its options when it is up.
    answers: Vec<Setting>,
}

/// The screen of `trip.product` in a window goes to a Thread. With no session the window asks the agent what it has (a stand-in that has nothing, as in `switch_fresh_screen_tests`) and the Thread is a
/// new one. What the window asked of that Thread, in order. `dir` is the test's own folder; the agent's own files are made by the caller.
fn screen_to_thread(cx: &mut TestAppContext, label: &str, dir: &Path, trip: Trip) -> Vec<(String, String)> {
    let Trip { product, draws, held, session, answers } = trip;
    let root = dir.join("project");
    let _environment = crate::testkit::vendors::forced_effort::pin_environment_in_test(&[]);
    let _homes = session.is_none().then(|| crate::testkit::sessions::homes_for_test(homes_in(dir)));
    let line = match session {
        Some(_) => stand_in(product),
        None => format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {}", product.name(), crate::testkit::stage::executable(&dir.join("standin-acp.sh"), NO_SESSIONS).display()),
    };
    let (_guard, handle, workspace) = {
        let (root, draws, held) = (root.clone(), draws.clone(), held.clone());
        window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: line });
            tab_of(&mut ws, &[PANE], "work", window, cx);
            ws.active = 0;
            screen_is_up(&ws, PANE, product.key(), &root, cx);
            screen_shows(&ws, PANE, &draws, cx);
            ws.panes[&PANE].terminal.update(cx, |terminal, _| {
                if let Some(session) = session {
                    terminal.resumes(session.to_string());
                }
                if let Some(held) = held {
                    terminal.carries_picks(product.key(), held);
                }
            });
            ws
        })
    };
    // The stand-in screen holds what it was made to draw, row for row: a pane narrower than the words would wrap them out of the rows that the reader looks in.
    let seen = cx.update(|cx| workspace.read(cx).panes[&PANE].terminal.read(cx).screen_text());
    for row in draws.lines().filter(|row| !row.trim().is_empty()) {
        assert!(seen.lines().any(|shown| shown == row.trim_end()), "{label}: the screen lost the row {row:?}:\n{seen}");
    }
    // Show Thread on the screen: a new Thread takes its place, and the agent of it says what it says when it is up.
    asked_in_test();
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(PANE, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, PANE, "{label}: the Thread takes the place of the screen");
    let said = [Event::Reset, Event::Settings { items: answers }, Event::Hello { who: product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: session.map(str::to_string) }];
    comes_up(cx, &workspace, handle, thread, &said);
    // Where the agent was asked what it has, the lookup is run out: it found nothing, and the Thread stays the new one it was made as.
    cx.run_until_parked();
    let asked = asked_for(thread, label);
    let _ = std::fs::remove_dir_all(dir);
    asked
}

#[gpui_kit::test]
fn a_mode_chosen_with_shift_tab_on_cursors_screen_before_the_first_message_is_asked_of_the_thread(cx: &mut TestAppContext) {
    // The chat has no store (the first message makes it) and the screen has no session to name: the foot line of the screen is all that says the mode. Cursor's own folder is empty and is the only one looked in.
    let base = place("footer-cursor-empty").join(".cursor");
    std::fs::create_dir_all(&base).unwrap();
    let _bases = bases_for_test(Bases::one(&base));
    let mut go = |label: &str, foot: Option<&str>, held: Option<Vec<Setting>>| {
        let dir = folder(&format!("footer-{label}"));
        screen_to_thread(cx, label, &dir, Trip { product: Product::Cursor, draws: cursor_draws(foot), held, session: None, answers: cursor_options("agent") })
    };
    assert_eq!(go("cursor-plan", Some("Plan (shift+tab to cycle)"), Some(cursor_options("agent"))), [pair("mode", "plan")], "Plan on the screen is Plan in the Thread");
    assert_eq!(go("cursor-ask", Some("Ask (shift+tab to cycle)"), Some(cursor_options("agent"))), [pair("mode", "ask")], "the screen's Ask is the Thread's ask");
    assert_eq!(go("cursor-began", Some("Plan (shift+tab to cycle)"), None), [pair("mode", "plan")], "a pane that began as a screen holds nothing, and the Thread still gets the mode");
    // Debug is the agent mode with another prompt: the Thread that had Plan is not put back in it.
    assert_eq!(go("cursor-debug", Some("Debug (shift+tab to cycle)"), Some(cursor_options("plan"))), [], "the Thread is in its agent mode, as the screen is");
    // The agent's own mode has no foot line, so a screen that shows none says no mode and the Thread keeps what it had.
    assert_eq!(go("cursor-agent", None, Some(cursor_options("plan"))), [pair("mode", "plan")], "the held mode is asked as it always was");
    assert_eq!(go("cursor-agent-began", None, None), [], "nothing was held and nothing was said");
    let _ = std::fs::remove_dir_all(base.parent().unwrap());
}

#[gpui_kit::test]
fn a_mode_that_the_chats_store_holds_wins_over_the_foot_line(cx: &mut TestAppContext) {
    // The chat has a store that says plan, written after the screen began; the foot line says Ask. A file that says the mode is what the screen did, and the words are read only where none does.
    let dir = folder("footer-cursor-store");
    let facts = format!(r#"{{"agentId":"{CHAT}","latestRootBlobId":"b1","name":"New Agent","mode":"plan","isRunEverything":false,"createdAt":1,"lastUsedModel":"auto","blobEncryptionKey":"c2VjcmV0"}}"#);
    let chat = CursorChat { facts: &facts, store_at: seconds_on(120), turn_at: None };
    let Some(base) = cursor_base("footer-cursor-store", &dir.join("project"), CHAT, &chat, None) else { return };
    let _bases = bases_for_test(Bases::one(&base));
    let trip = Trip { product: Product::Cursor, draws: cursor_draws(Some("Ask (shift+tab to cycle)")), held: Some(cursor_options("agent")), session: Some(CHAT), answers: cursor_options("agent") };
    assert_eq!(screen_to_thread(cx, "cursor-store", &dir, trip), [pair("mode", "plan")], "the store's mode, not the screen's words");
    let _ = std::fs::remove_dir_all(base.parent().unwrap());
}

#[gpui_kit::test]
fn a_tab_on_opencodes_screen_before_the_first_message_is_asked_of_the_thread(cx: &mut TestAppContext) {
    // The session is not in the database yet (the first message makes it) and the screen has no session to name: the agent in the prompt box is all that says it.
    let mut go = |label: &str, draws: String, held: Option<Vec<Setting>>| {
        let dir = folder(&format!("footer-{label}"));
        screen_to_thread(cx, label, &dir, Trip { product: Product::OpenCode, draws, held, session: None, answers: opencode_options("build") })
    };
    assert_eq!(go("opencode-plan", opencode_draws("Plan"), Some(opencode_options("build"))), [pair("mode", "plan")], "Plan in the box is Plan in the Thread");
    assert_eq!(go("opencode-began", opencode_draws("Plan"), None), [pair("mode", "plan")], "a pane that began as a screen holds nothing, and the Thread still gets the mode");
    // The person went back to Build on the screen: the Thread that had Plan is not put in it, which is the bug the other way round.
    assert_eq!(go("opencode-build", opencode_draws("Build"), Some(opencode_options("plan"))), [], "the Thread is in Build, as the screen is");
    // A person's own agent is not guessed, and a screen with no box says no mode: the Thread keeps what it had.
    assert_eq!(go("opencode-own", opencode_draws("Review"), Some(opencode_options("plan"))), [pair("mode", "plan")], "the held mode is asked as it always was");
    assert_eq!(go("opencode-none", String::new(), Some(opencode_options("plan"))), [pair("mode", "plan")], "the held mode is asked as it always was");
}

#[gpui_kit::test]
fn an_agent_that_the_database_holds_wins_over_the_prompt_box(cx: &mut TestAppContext) {
    // A message after the screen began says plan; the box says Build. A file that says the agent is what the screen did, and the box is read only where none does.
    let dir = folder("footer-opencode-db");
    let written = [(SESSION, seconds_on(120), user("plan", SONNET, Some("default")))];
    let Some((home, _pin)) = opencode_home("footer-opencode-db", &written, None) else { return };
    let trip = Trip { product: Product::OpenCode, draws: opencode_draws("Build"), held: Some(opencode_options("build")), session: Some(SESSION), answers: opencode_options("build") };
    assert_eq!(screen_to_thread(cx, "opencode-db", &dir, trip), [pair("mode", "plan")], "the database's agent, not the box's");
    let _ = std::fs::remove_dir_all(&home);
}

/// What the window asked of the Thread that came back: the option's id and the value, in order.
type Asked = Vec<(String, String)>;

const LEVELS: [&str; 6] = ["default", "low", "medium", "high", "xhigh", "max"];
const MODES: [&str; 4] = ["default", "acceptEdits", "plan", "auto"];

/// A Claude Thread's own options at `effort` and `mode`, as its adapter lists them.
fn claude_options(effort: &str, mode: &str) -> Vec<Setting> {
    vec![option("model", "model", "sonnet", &["sonnet", "opus"]), option("effort", "thought_level", effort, &LEVELS), option("mode", "mode", mode, &MODES)]
}

/// A Codex Thread's own options: its model and the level it is at.
fn codex_options(effort: &str) -> Vec<Setting> {
    vec![option("model", "model", "gpt-6.1-sol", &["gpt-6.1-sol", "gpt-6.1-terra"]), option("effort", "thought_level", effort, &["low", "medium", "high", "xhigh", "ultra"])]
}

/// The rows of Claude Code's start as the agent draws them under its header, 60 columns wide: the level on the right above the box (none on a screen that was typed on), the box and the mode row.
fn claude_rows(level: Option<&str>, mode_row: &str) -> String {
    let rule = "─".repeat(60);
    let level = level.map(|word| format!("{:>60}", format!("◈ {word} · /effort"))).unwrap_or_default();
    ["", "  ▐▛███▛█   Claude Code v2.1.295", "", &level, &rule, "❯", &rule, "", mode_row].join("\r\n")
}

/// The rows of Codex's start: the box, its status row (model, level, folder) and the hint under it.
fn codex_rows(status: &str) -> String {
    ["", "  >_ OpenAI Codex (v0.166.0)", "", "› Ask Codex to do anything", "", status, "  ← for agents · ? for shortcuts"].join("\r\n")
}

/// A time after the screen began, as a line of a transcript names it.
fn later() -> String {
    iso_of(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() + 120)
}

/// The screen of `product` in a window, its grid holding `rows`, goes to a Thread whose agent says `answers` of its options when it is up. `held` is what the pane's last Thread had picked
/// (a pane that began as a screen holds none), and `written` the lines that the agent's session file got after the screen began: with none there is no file, as for a screen that sent nothing.
/// `screen_to_thread` is the same trip for Cursor Agent and OpenCode, whose stores the caller makes; here the homes are the test's own and a session file may be written first (`stand_in_wrote`).
fn rows_to_thread(cx: &mut TestAppContext, label: &str, product: Product, rows: &str, held: Option<Vec<Setting>>, written: &[String], answers: Vec<Setting>) -> Asked {
    let dir = folder(&format!("footer-{label}"));
    let (root, session) = (dir.join("project"), session_of(product));
    // The person's own homes and settings are never read: the agent's folder and the home are the test's, empty but for what is written here.
    std::fs::create_dir_all(dir.join("home")).unwrap();
    let _home = crate::testkit::procinfo::pin_home_in_test(dir.join("home"));
    let _environment = crate::testkit::vendors::forced_effort::pin_environment_in_test(&[]);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    if !written.is_empty() {
        let file = stand_in_wrote(&homes_in(&dir), &root, product, &session, 1).expect("a message is written");
        let mut text = std::fs::read_to_string(&file).unwrap();
        for line in written {
            text.push_str(line);
            text.push('\n');
        }
        std::fs::write(&file, text).unwrap();
    }
    let (_guard, handle, workspace) = {
        let (root, session, rows, held, filed) = (root.clone(), session.clone(), rows.to_string(), held.clone(), !written.is_empty());
        window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: stand_in(product) });
            tab_of(&mut ws, &[PANE], "work", window, cx);
            ws.active = 0;
            screen_is_up(&ws, PANE, product.key(), &root, cx);
            ws.panes[&PANE].terminal.update(cx, |terminal, _| {
                // What the agent drew: the rows, one under the other from the top of its screen.
                {
                    let mut term = terminal.term.lock();
                    Processor::<StdSyncHandler>::new().advance(&mut *term, rows.as_bytes());
                }
                // A screen that sent nothing knows no session; one that is going back to a filed session does.
                if filed {
                    terminal.resumes(session);
                }
                if let Some(held) = held {
                    terminal.carries_picks(product.key(), held);
                }
            });
            ws
        })
    };
    // Show Thread on the screen: a new Thread takes its place, and the agent of it says what it says when it is up.
    asked_in_test();
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(PANE, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, PANE, "{label}: the Thread takes the place of the screen");
    let said = [Event::Reset, Event::Settings { items: answers }, Event::Hello { who: product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session) }];
    comes_up(cx, &workspace, handle, thread, &said);
    let asked = asked_for(thread, label);
    let _ = std::fs::remove_dir_all(&dir);
    asked
}

#[gpui_kit::test]
fn the_mode_and_the_level_on_the_rows_of_claude_codes_new_screen_are_asked_of_the_thread(cx: &mut TestAppContext) {
    // Nothing was sent: no file, no session, a pane that holds no picks. The person cycled Shift+Tab to plan mode and picked `max` with `/effort`, and the Thread that comes back says the
    // agent's own defaults (the worst it can say): it is asked for the level and the mode that the rows show, as it is for what a file shows.
    let rows = claude_rows(Some("max"), "  ⏸ plan mode on (shift+tab to cycle) · ← for agents");
    let asked = rows_to_thread(cx, "claude-rows", Product::Claude, &rows, None, &[], claude_options("default", "default"));
    assert_eq!(asked, [pair("effort", "max"), pair("mode", "plan")]);
}

#[gpui_kit::test]
fn the_level_on_the_status_row_of_codexs_new_screen_is_asked_of_the_thread(cx: &mut TestAppContext) {
    // Codex's screen says the model's name, the level and the folder on one row, over a hint; the mode is not on its rows, so only the level is asked.
    let rows = codex_rows("  GPT-6.1-Sol ultra · /tmp/work-footer-codex");
    let asked = rows_to_thread(cx, "codex-rows", Product::Codex, &rows, None, &[], codex_options("medium"));
    assert_eq!(asked, [pair("effort", "ultra")]);
}

#[gpui_kit::test]
fn a_kind_that_a_file_names_wins_over_the_rows_and_the_rows_fill_the_rest(cx: &mut TestAppContext) {
    // The pane's last Thread had the level `high` and the mode `acceptEdits`. A prompt that was sent on the screen ran in `default` (the file's word), while the rows now say plan mode and
    // `max`: the mode is the file's, which the screen's row does not beat, and the level, which no file names, is the rows'.
    let prompt = format!(r#"{{"type":"user","timestamp":"{}","permissionMode":"default","message":{{"role":"user","content":"look at the tests"}}}}"#, later());
    let rows = claude_rows(Some("max"), "  ⏸ plan mode on (shift+tab to cycle) · ← for agents");
    let held = claude_options("high", "acceptEdits");
    let asked = rows_to_thread(cx, "claude-file-wins", Product::Claude, &rows, Some(held), &[prompt], claude_options("default", "acceptEdits"));
    assert_eq!(asked, [pair("effort", "max"), pair("mode", "default")], "the mode is not asked as `plan`");
}
