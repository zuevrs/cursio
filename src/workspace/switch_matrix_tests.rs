//! The switch between a Thread and the agent's own screen, agent by agent and case by case (`fix174_switching_and_side_ask`, t2 and t7).
//!
//! The owner pressed `Show Terminal` on a Thread of omp and the screen began empty, under the words "the Thread had nothing written yet to go back
//! to", over a session of thirteen lines: omp moves itself from `~` to `/tmp` and files its session under `--private-tmp--`, and the window looked
//! for the file in the folder of the Thread only. One fault of one agent was found by a person. The same question is asked here of every agent in every
//! state that a Thread or a screen may be in, so that the next fault of this kind is found by a test: where the agent filed the session (the Thread's
//! folder, another folder, the real path of a folder that the Thread names through a link), what the Thread knows of it, whether anything was asked in
//! it, whether the pane was begun from the Sessions card, and which way the header of the file stands.
//!
//! Each case is run twice: once as the window was before it looked a session up by its id (`sessions::by_id_off_for_test`) and once as it is. The
//! table of the two verdicts is printed (`cargo test ... switch_matrix -- --nocapture`): `ok` was right before and is right, `fixed` was wrong before and
//! is right, `as designed` is a way that stays on purpose and is said in its case, and a case that is wrong now fails the test. The agents are
//! stand-ins: what each writes is written by the test as that agent writes it, into homes made for the test and never the homes of the person who runs it.
//!
//! Every card there is has its walk (`WALKED`, thirteen agents, and `the_matrix_walks_every_card_there_is` fails for a card that has none): the four that keep a file for each session
//! and the nine that are asked what they have. A case that names where a file is filed, or what shape its header has, does not apply to an agent that keeps no file: the table has its row
//! all the same, with the one line that says why (`applies`). What the screen of an asked agent does when it knows no session is the lookup, walked for every card in `switch_every_card_tests`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::switch_unwritten_tests::{
    Scene, command_of, folder, goes_back_to, homes_in, let_card_in, note_of, screen_is_up, session_of, stand_in, terminal_command, with,
};
use super::*;
use crate::chat;
use crate::sessions::{Homes, Product};
use crate::switch_timeline::{Carried, Why};
use crate::workspace::switch_timeline::{Seen as Looked, record_now};
use gpui_kit::TestAppContext;
use std::path::{Path, PathBuf};

/// Where the agent filed the session of the Thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filed {
    /// Nowhere: the agent has written nothing.
    Nowhere,
    /// Where the agent files the sessions of the Thread's folder.
    ThreadsFolder,
    /// In another folder: the one that a program that moved to another place works in (omp and pi go from `~` to `/tmp`, which they name
    /// `--private-tmp--` and write as `/tmp` in the header), and for Claude Code and Codex the folder of another project.
    Another,
    /// In the folder that is the real path of the Thread's folder, which the Thread names by a link.
    RealPath,
}

/// Which way the header stands in a file of omp or of pi: omp writes a title record first and the header is its second line, pi starts with the header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    OfTheAgent,
    OfTheOther,
}

/// What the window does at the press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expect {
    /// The other form goes back to the session, and nothing is said of a beginning.
    Back,
    /// The other form begins anew and says why (`Workspace::begins_anew_words`).
    Anew,
    /// The other form begins anew and says nothing: there was no earlier session to find (a screen that sent no line, `i4b`).
    Plain,
}

/// What the Thread (or the screen) is when the switch is pressed.
#[derive(Clone, Copy, Debug)]
struct Setup {
    name: &'static str,
    filed: Filed,
    /// Whether the program has said the session's id (`Hello`), or the pane was begun to go back to it. One that has not is looked for by the files.
    said: bool,
    /// Whether a message of the person is in the Thread's log (`Item::User`).
    asked: bool,
    /// Whether the pane was begun to go back to the session from the Sessions card (`Terminal::resumes`): what a window that was closed and a
    /// session that was chosen again from the card leave.
    card: bool,
    /// Whether the agent of a screen said its session by its hooks after its first message (`Terminal::agent_says_session`), with the screen
    /// begun fresh: the other way that a screen knows its session, beside `--resume` (`said`).
    hooks: bool,
    /// Whether a line was sent into the agent of a screen after it was in front (`Terminal::sent_for_test`, a Return): a screen that sent none has no
    /// earlier session to lose, and the Thread that takes its place says nothing of one (`Terminal::sent_into_program`).
    sent: bool,
    /// Whether another screen of the same agent stands in the folder with no session named (`Workspace::has_rival`): the files, and what the agent says, cannot tell whose messages are whose,
    /// so the other form begins anew and says that.
    twin: bool,
    shape: Shape,
    expect: Expect,
    /// A way that stays on purpose, and why (the table says it).
    designed: Option<&'static str>,
}

const fn case(name: &'static str, filed: Filed, said: bool, asked: bool, expect: Expect) -> Setup {
    Setup { name, filed, said, asked, card: false, hooks: false, sent: false, twin: false, shape: Shape::OfTheAgent, expect, designed: None }
}

/// The cases of a Thread that is switched to the agent's own screen.
const THREAD_CASES: [Setup; 12] = [
    case("a_written_in_the_threads_folder", Filed::ThreadsFolder, true, true, Expect::Back),
    case("b_written_and_filed_in_another_folder", Filed::Another, true, true, Expect::Back),
    case("c_the_threads_folder_is_a_link", Filed::RealPath, true, true, Expect::Back),
    case("d_known_and_never_written", Filed::Nowhere, true, false, Expect::Anew),
    case("d2_known_never_written_after_a_question", Filed::Nowhere, true, true, Expect::Anew),
    case("e_never_said_and_nothing_written", Filed::Nowhere, false, false, Expect::Anew),
    case("e2_never_said_and_written_in_the_folder", Filed::ThreadsFolder, false, true, Expect::Back),
    // Another screen of the agent stands in the folder (e3): what is filed there cannot be told from its own, so nothing is taken for this Thread's and the screen begins anew and says that.
    Setup { twin: true, ..case("e3_never_said_and_a_twin_screen_stands_in_the_folder", Filed::ThreadsFolder, false, true, Expect::Anew) },
    Setup { shape: Shape::OfTheOther, ..case("f_header_of_the_other_shape_in_the_folder", Filed::ThreadsFolder, true, true, Expect::Back) },
    Setup { shape: Shape::OfTheOther, ..case("f2_header_of_the_other_shape_in_another_folder", Filed::Another, true, true, Expect::Back) },
    Setup { card: true, ..case("g_chosen_again_from_the_sessions_card_after_the_window_closed", Filed::Another, true, false, Expect::Back) },
    Setup { card: true, ..case("g2_chosen_again_from_the_card_and_written_in_the_folder", Filed::ThreadsFolder, true, false, Expect::Back) },
];

/// The cases of an agent's own screen that is switched to a Thread (t7). `said` is whether the pane knows its session: the agent said it by its
/// hooks, or the pane was begun to go back to it (`Terminal::resumes`, which `Terminal::session` reads the same).
const SCREEN_CASES: [Setup; 10] = [
    case("i_screen_resumed_and_written_in_the_folder", Filed::ThreadsFolder, true, false, Expect::Back),
    case("i2_screen_resumed_and_filed_in_another_folder", Filed::Another, true, false, Expect::Back),
    // A file in the folder is the screen's own only where a line was sent into it (i3): an agent writes its file with the first message, so a screen that nothing was
    // sent into has none, and the newest file of the folder is another conversation's (i3b: the guess took it for the screen's and showed it in the Thread).
    Setup { sent: true, ..case("i3_screen_knows_nothing_a_line_was_sent_and_one_was_written_here", Filed::ThreadsFolder, false, false, Expect::Back) },
    case("i3b_screen_knows_nothing_no_line_was_sent_and_one_was_written_here", Filed::ThreadsFolder, false, false, Expect::Plain),
    // The pair i4 and i4b is his picture of 2026-11-07 (A619, `fix231`): OpenCode opened, nothing typed, the Thread icon pressed, and the Thread said it
    // "could not find the earlier session" when there was none. The line is for a screen that was used (i4: a line was sent, so the agent may have filed a
    // session that its files do not show); a screen that sent none, with words typed in its box or nothing at all, goes to a plain new Thread (i4b). Cursor Agent
    // and OpenCode are walked by `switch_fresh_screen_tests`.
    Setup { sent: true, ..case("i4_screen_knows_nothing_nothing_was_written_and_a_line_was_sent", Filed::Nowhere, false, false, Expect::Anew) },
    case("i4b_screen_knows_nothing_nothing_was_written_and_no_line_was_sent", Filed::Nowhere, false, false, Expect::Plain),
    Setup { hooks: true, ..case("i5_screen_begun_fresh_said_its_id_and_filed_in_another_folder", Filed::Another, false, false, Expect::Back) },
    Setup { hooks: true, ..case("i6_screen_begun_fresh_said_its_id_and_filed_in_the_folder", Filed::ThreadsFolder, false, false, Expect::Back) },
    Setup {
        designed: Some(
            "the Thread is asked for the id and says in its own card that it has no such session, with a way to the screen and one to begin anew",
        ),
        ..case("k_screen_said_an_id_that_was_never_written", Filed::Nowhere, true, false, Expect::Back)
    },
    // Another screen of the agent stands in the folder (i7): a line was sent here, and the files, or what the agent says it has, cannot tell which conversation is this screen's, so the Thread
    // begins anew and says that and not that it could not find them.
    Setup { sent: true, twin: true, ..case("i7_a_line_was_sent_and_a_twin_screen_stands_in_the_folder", Filed::ThreadsFolder, false, false, Expect::Anew) },
];

/// The agents that have a walk of the table below (`the_matrix_of_switches_for_...`): every card there is, the four that keep a file for each session and the nine that are asked what they
/// have. A card that is added is in no table until it is named here, and `the_matrix_walks_every_card_there_is` says so.
const WALKED: [Product; 13] = [
    Product::Claude,
    Product::Codex,
    Product::Omp,
    Product::Pi,
    Product::Cursor,
    Product::OpenCode,
    Product::Gemini,
    Product::Dsh,
    Product::Droid,
    Product::Devin,
    Product::Grok,
    Product::Antigravity,
    Product::Hermes,
];

/// dsh has a screen only where the person made the profile `tui` (`vendors::dsh::has_screen`): the home that has it, for as long as the case runs, and never the home of the person who
/// runs the test. Another agent needs none.
fn dsh_screen(product: Product) -> Option<crate::testkit::vendors::dsh::TestHome> {
    (product == Product::Dsh).then(|| {
        let home = crate::testkit::vendors::dsh::TestHome::new("matrix");
        home.make_the_screen();
        home
    })
}

/// Where the folders of a run are: the folder of the Thread, which is a link when the case says so, and the real folder.
fn places(dir: &Path, linked: bool) -> (PathBuf, PathBuf) {
    let real = dir.join("project");
    if !linked {
        return (real.clone(), real);
    }
    let link = dir.join("linked");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&real, &link).expect("a link to the project");
    (link, real)
}

/// What `product` wrote of the session `id` once a message was exchanged in it, as that agent writes it, where `setup` says it filed it.
fn file_session(homes: &Homes, product: Product, id: &str, setup: &Setup, thread: &Path, real: &Path) {
    let (place, cwd): (PathBuf, String) = match (setup.filed, product) {
        (Filed::Nowhere, _) => return,
        (Filed::ThreadsFolder, _) => (thread.to_path_buf(), thread.to_string_lossy().into_owned()),
        (Filed::RealPath, _) => (real.to_path_buf(), real.to_string_lossy().into_owned()),
        (Filed::Another, Product::Omp | Product::Pi) => (PathBuf::from("/private/tmp"), "/tmp".to_string()),
        (Filed::Another, _) => (PathBuf::from("/elsewhere/other"), "/elsewhere/other".to_string()),
    };
    // The folder goes into the text of a JSON line, where the `\` of a Windows path would start an escape; and Codex keeps the folder of a session only when
    // it is a whole path, which `/tmp` is not on Windows (it has no drive).
    let cwd = if cfg!(windows) && cwd.starts_with('/') { format!("C:{cwd}") } else { cwd };
    let cwd = super::switch_unwritten_tests::json_in(&cwd);
    let lines: Vec<String> = match product {
        Product::Claude => vec![
            format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"question 1"}}}}"#),
            format!(r#"{{"type":"assistant","cwd":"{cwd}","message":{{"role":"assistant","content":"answer 1"}}}}"#),
        ],
        Product::Codex => vec![
            format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{cwd}"}}}}"#),
            r#"{"type":"event_msg","payload":{"type":"user_message","message":"question 1"}}"#.to_string(),
            r#"{"type":"event_msg","payload":{"type":"agent_message","message":"answer 1"}}"#.to_string(),
        ],
        Product::Omp | Product::Pi => {
            let header = format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#);
            let title = r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string();
            let mut lines = if (product == Product::Omp) == (setup.shape == Shape::OfTheAgent) { vec![title, header] } else { vec![header] };
            lines.push(r#"{"type":"message","id":"u1","message":{"role":"user","content":[{"type":"text","text":"question 1"}]}}"#.to_string());
            lines.push(r#"{"type":"message","id":"a1","message":{"role":"assistant","content":[{"type":"text","text":"answer 1"}]}}"#.to_string());
            lines
        }
        other => panic!("{other:?} keeps no files"),
    };
    let path = match product {
        Product::Claude => homes.claude.join("projects").join(crate::testkit::sessions::claude_folder(&place)).join(format!("{id}.jsonl")),
        Product::Codex => homes.codex.join(format!("sessions/2026/10/12/rollout-2026-10-12T10-00-00-{id}.jsonl")),
        Product::Omp => homes.omp.join("sessions").join(crate::testkit::sessions::omp_folder(&place)).join(format!("2026-10-12T10-00-00-000Z_{id}.jsonl")),
        _ => homes.pi.join("sessions").join(crate::testkit::sessions::omp_folder(&place)).join(format!("2026-10-12T10-00-00-000Z_{id}.jsonl")),
    };
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder of the file");
    std::fs::write(&path, lines.join("\n") + "\n").expect("the file");
}

/// A window with one tab and one pane, `pane`, that is the Thread of `product` in `thread`: it has said its session (when the case says so), the
/// person has asked something in it (when it says so), and it was begun from the Sessions card (when it says so). Nothing of it is run.
fn thread_scene(cx: &mut TestAppContext, pane: PaneId, product: Product, setup: &Setup, session: &str, thread: &Path) -> Scene {
    let (session, thread, Setup { said, asked, card, twin, .. }) = (session.to_string(), thread.to_path_buf(), *setup);
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: stand_in(product) });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            terminal.started_as(&stand_in(product));
            terminal.cwd = Some(thread.clone());
            let mut told = vec![
                chat::Event::Reset,
                chat::Event::Hello { who: product.name().into(), cwd: thread.to_string_lossy().into_owned(), ready: true, session: said.then(|| session.clone()) },
            ];
            if asked {
                told.push(chat::Event::User { text: "what is in this folder".into(), queued: false, files: Vec::new() });
                told.push(chat::Event::Said { text: "a few files".into(), fresh: true });
            }
            terminal.hears(&told, cx);
            if card {
                terminal.resumes(session.clone());
            }
        });
        if twin {
            // Another screen of the same agent in the same folder, that nobody has named a session for.
            tab_of(&mut ws, &[pane + 50], "twin", window, cx);
            ws.active = 0;
            screen_is_up(&ws, pane + 50, product.key(), &thread, cx);
        }
        ws
    })
}

/// A window with one tab and one pane, `pane`, that is the screen of `product` in `thread`: it knows its session when the case says so, as it was
/// begun to go back to it (`said`) or as the agent told it by its hooks (`hooks`).
fn screen_scene(cx: &mut TestAppContext, pane: PaneId, product: Product, setup: &Setup, session: &str, thread: &Path) -> Scene {
    let (session, thread, said, hooks, sent, twin) = (session.to_string(), thread.to_path_buf(), setup.said, setup.hooks, setup.sent, setup.twin);
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: stand_in(product) });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        screen_is_up(&ws, pane, product.key(), &thread, cx);
        if sent {
            // After the screen is up, as a Return is: what was typed before the agent was in front went to the shell.
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.sent_for_test(Duration::ZERO));
        }
        if said {
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.resumes(session.clone()));
        }
        if hooks {
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.agent_says_session(&session));
        }
        if twin {
            // Another screen of the same agent in the same folder, that nobody has named a session for.
            tab_of(&mut ws, &[pane + 50], "twin", window, cx);
            ws.active = 0;
            screen_is_up(&ws, pane + 50, product.key(), &thread, cx);
        }
        ws
    })
}

/// `Err` with what is wrong where `ok` does not hold.
fn want(ok: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what()) }
}

/// A Thread of `product`, as `setup` says, switched to the agent's own screen: what is typed, and what the pane says of how it began.
fn thread_to_screen(cx: &mut TestAppContext, product: Product, setup: &Setup, pane: PaneId) -> Result<(), String> {
    let _dsh = dsh_screen(product);
    let dir = folder(&format!("matrix-{}-{}", product.key(), setup.name));
    let (thread, real) = places(&dir, setup.filed == Filed::RealPath);
    let session = session_of(product);
    let homes = homes_in(&dir);
    let _homes = crate::testkit::sessions::homes_for_test(homes.clone());
    let (_guard, handle, workspace) = thread_scene(cx, pane, product, setup, &session, &thread);
    // The agent wrote its file after the pane began, as it does: what a switch finds when nobody said the session is the newest file written SINCE the
    // program began (`Back::Found`), and a file older than the pane is no session that this pane could have begun.
    if product.keeps_files() {
        file_session(&homes, product, &session, setup, &thread, &real);
    }
    let (typed, will_say, said, replaced, row) = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        let typed = command_of(ws, opening, cx);
        let will_say = ws.panes[&opening].switching.as_ref().and_then(|held| held.then_says.clone());
        screen_is_up(ws, opening, product.key(), &thread, cx);
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);
        // The row that the start ends in, as the window would write it when the screen is up.
        let row = record_now(opening, Looked { screen_up: true, ..Looked::default() }).and_then(|record| record.carry());
        (typed, will_say, note_of(ws, opening), opening != pane, row)
    });
    let _ = std::fs::remove_dir_all(&dir);
    want(replaced, || "the press did nothing".to_string())?;
    // Where the agent keeps no file of its own to look in, the id the Thread has is the one that is gone back to, written or not; a Thread that has no id at all (the agent never said one, and no card
    // began it) has none to go back to, and the screen begins anew in the words of a Thread that was asked nothing.
    let expect = if product.keeps_files() || !(setup.said || setup.card) { setup.expect } else { Expect::Back };
    match expect {
        Expect::Back => {
            let back = terminal_command(product, Some(&session));
            want(typed == back, || format!("typed {typed:?}, not {back:?}"))?;
            want(will_say.is_none() && said.is_none(), || format!("it says {will_say:?} / {said:?} of a beginning that was none"))?;
            want(row == Some((Carried::Yes, Why::Found)), || format!("the row of the start says {row:?} for a screen that went back"))
        }
        Expect::Anew => {
            let anew = terminal_command(product, None);
            want(typed == anew, || format!("typed {typed:?}, not {anew:?}"))?;
            let (carried, words) = match (setup.twin, setup.asked) {
                (true, _) => ((Carried::No, Why::Rival), Workspace::begins_anew_because(product.name(), Why::Rival).expect("a sentence for two screens of one agent")),
                (false, true) => ((Carried::No, Why::FileMissing), Workspace::begins_anew_words(product.name(), true)),
                (false, false) => ((Carried::Nothing, Why::NothingAsked), Workspace::begins_anew_words(product.name(), false)),
            };
            want(will_say.as_deref() == Some(words.as_str()) && said.as_deref() == Some(words.as_str()), || {
                format!("it says {will_say:?} / {said:?}, not {words:?}")
            })?;
            // The row says the same fact in its own words: something was asked and the files do not have it, or nothing was asked.
            want(row == Some(carried), || format!("the row of the start says {row:?}, not {carried:?}"))
        }
        Expect::Plain => Err(format!("{}: a plain beginning is the way of a screen to a Thread, and no case of the Thread's list has it", setup.name)),
    }
}

/// The screen of `product`, as `setup` says, switched to a Thread: what is typed, and whether the Thread says that it began anew.
fn screen_to_thread(cx: &mut TestAppContext, product: Product, setup: &Setup, pane: PaneId) -> Result<(), String> {
    let _dsh = dsh_screen(product);
    let dir = folder(&format!("matrix-screen-{}-{}", product.key(), setup.name));
    let (thread, real) = places(&dir, false);
    let session = session_of(product);
    let homes = homes_in(&dir);
    let _homes = crate::testkit::sessions::homes_for_test(homes.clone());
    let (_guard, handle, workspace) = screen_scene(cx, pane, product, setup, &session, &thread);
    // After the screen is up, as the agent writes it (see `thread_to_screen`).
    if product.keeps_files() {
        file_session(&homes, product, &session, setup, &thread, &real);
    }
    let (typed, anew, replaced, row, why) = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        // The row that the start ends in, as the window would write it when the Thread is ready.
        let row = record_now(opening, Looked { rows: true, ready: true, field: true, ..Looked::default() }).and_then(|record| record.carry());
        (command_of(ws, opening, cx), ws.panes[&opening].terminal.read(cx).began_anew(), opening != pane, row, ws.panes[&opening].terminal.read(cx).why_anew())
    });
    let _ = std::fs::remove_dir_all(&dir);
    want(replaced, || "the press did nothing".to_string())?;
    let carried = match setup.expect {
        Expect::Back => (Carried::Yes, Why::Found),
        Expect::Anew if setup.twin => (Carried::No, Why::Rival),
        Expect::Anew => (Carried::No, Why::FileMissing),
        Expect::Plain => (Carried::Nothing, Why::NothingAsked),
    };
    want(row == Some(carried), || format!("the row of the start says {row:?}, not {carried:?}"))?;
    // The Thread says the reason that the press found, where it begins anew (`Terminal::why_anew`); one that goes back, or begins a plain new one, has none to say.
    let said = match setup.expect {
        Expect::Back | Expect::Plain => None,
        Expect::Anew => Some(carried.1),
    };
    want(why == said, || format!("the Thread says {why:?} of why it begins anew, not {said:?}"))?;
    match setup.expect {
        Expect::Back => want(goes_back_to(&typed, &session) && !anew, || format!("typed {typed:?}, and begins anew: {anew}")),
        Expect::Anew => want(!typed.contains("--resume") && anew, || format!("typed {typed:?}, and begins anew: {anew}")),
        Expect::Plain => want(!typed.contains("--resume") && !anew, || format!("typed {typed:?}, and begins anew: {anew}")),
    }
}

/// One line of the table: the agent, the case, what the window did before it looked up by id and what it does.
fn verdict(product: Product, setup: &Setup, before: &Result<(), String>, now: &Result<(), String>) -> (String, bool) {
    let word = match (before.is_ok(), now.is_ok(), setup.designed) {
        (true, true, None) => "ok".to_string(),
        (false, true, None) => "fixed".to_string(),
        (_, true, Some(why)) => format!("as designed: {why}"),
        (_, false, _) => format!("STILL RED: {}", now.as_ref().err().cloned().unwrap_or_default()),
    };
    (format!("| {:<8} | {:<62} | {word} |", product.key(), setup.name), now.is_ok())
}

/// Whether the case makes sense for `product`, and where it does not, the one line that says why (the table prints it in the place of a verdict): an agent that is asked what it has is not looked
/// for in files, so a case about where a file is filed or what shape its header has stands in for none of them.
fn applies(product: Product, setup: &Setup) -> Result<(), &'static str> {
    // A link to a folder needs Developer Mode or an administrator on Windows, so the Thread that names its folder through a link is not made there.
    if cfg!(windows) && setup.filed == Filed::RealPath {
        return Err("a link to a folder needs Developer Mode or an administrator on Windows");
    }
    if product.keeps_files() {
        return Ok(());
    }
    // What these say is the id that the pane has, written or not (and `e` what a Thread with no id does): the cases that differ only by where a file is stand in for none of them.
    if matches!(setup.name.split('_').next(), Some("a" | "d" | "d2" | "e" | "e3" | "g" | "i" | "i5" | "i7" | "k")) {
        return Ok(());
    }
    Err(if setup.shape == Shape::OfTheOther {
        "an agent that is asked keeps no file, so the shape of a header says nothing"
    } else if setup.said || setup.card || setup.hooks {
        "an agent that is asked keeps no file, so where one is filed says nothing: the id that the pane has is what it goes back to"
    } else {
        "the pane knows no session and an agent that is asked has no file to look in: what the agent says it has is read instead (switch_every_card_tests walks that from the screen)"
    })
}

/// The whole table for one agent.
fn walk(cx: &mut TestAppContext, product: Product, base: PaneId) {
    let mut rows = Vec::new();
    let mut red = Vec::new();
    let mut pane = base;
    let mut each = |cx: &mut TestAppContext, setup: &Setup, screen: bool, rows: &mut Vec<String>, red: &mut Vec<String>| {
        if let Err(why) = applies(product, setup) {
            rows.push(format!("| {:<8} | {:<62} | does not apply: {why} |", product.key(), setup.name));
            return;
        }
        let run = |cx: &mut TestAppContext, pane: PaneId| {
            if screen { screen_to_thread(cx, product, setup, pane) } else { thread_to_screen(cx, product, setup, pane) }
        };
        let before = {
            let _off = crate::testkit::sessions::by_id_off_for_test();
            run(cx, pane)
        };
        let now = run(cx, pane + 1);
        pane += 2;
        let (row, ok) = verdict(product, setup, &before, &now);
        rows.push(row.clone());
        if !ok {
            red.push(row);
        }
    };
    for setup in &THREAD_CASES {
        each(cx, setup, false, &mut rows, &mut red);
    }
    for setup in &SCREEN_CASES {
        each(cx, setup, true, &mut rows, &mut red);
    }
    for row in &rows {
        eprintln!("{row}");
    }
    assert!(red.is_empty(), "{} cases are wrong now:\n{}", red.len(), red.join("\n"));
}

#[gpui_kit::test]
fn the_matrix_of_switches_for_claude_code(cx: &mut TestAppContext) {
    walk(cx, Product::Claude, 1000);
}

#[gpui_kit::test]
fn the_matrix_of_switches_for_codex(cx: &mut TestAppContext) {
    walk(cx, Product::Codex, 1100);
}

#[gpui_kit::test]
fn the_matrix_of_switches_for_omp(cx: &mut TestAppContext) {
    walk(cx, Product::Omp, 1200);
}

#[gpui_kit::test]
fn the_matrix_of_switches_for_pi(cx: &mut TestAppContext) {
    walk(cx, Product::Pi, 1300);
}

#[gpui_kit::test]
fn the_matrix_of_switches_for_cursor_agent(cx: &mut TestAppContext) {
    walk(cx, Product::Cursor, 1400);
}

#[gpui_kit::test]
fn the_matrix_of_switches_for_opencode(cx: &mut TestAppContext) {
    walk(cx, Product::OpenCode, 1500);
}

// The seven that the table did not walk (his A1137e, «я хочу по всем агентам рабочее»): each is asked what it has, so it keeps no file and the cases of where a file is filed say why they do not apply.
#[gpui_kit::test]
fn the_matrix_of_switches_for_gemini_cli(cx: &mut TestAppContext) {
    walk(cx, Product::Gemini, 1700);
}

#[gpui_kit::test]
fn the_matrix_of_switches_for_dsh(cx: &mut TestAppContext) {
    walk(cx, Product::Dsh, 1800);
}

#[gpui_kit::test]
fn the_matrix_of_switches_for_droid(cx: &mut TestAppContext) {
    walk(cx, Product::Droid, 1900);
}

#[gpui_kit::test]
fn the_matrix_of_switches_for_devin(cx: &mut TestAppContext) {
    walk(cx, Product::Devin, 2000);
}

#[gpui_kit::test]
fn the_matrix_of_switches_for_grok(cx: &mut TestAppContext) {
    walk(cx, Product::Grok, 2100);
}

#[gpui_kit::test]
fn the_matrix_of_switches_for_antigravity(cx: &mut TestAppContext) {
    walk(cx, Product::Antigravity, 2200);
}

#[gpui_kit::test]
fn the_matrix_of_switches_for_hermes_agent(cx: &mut TestAppContext) {
    walk(cx, Product::Hermes, 2300);
}

#[test]
fn the_matrix_walks_every_card_there_is() {
    let missing: Vec<&str> = Product::all().iter().filter(|product| !WALKED.contains(product)).map(|product| product.name()).collect();
    assert!(missing.is_empty(), "these agents have a card and no walk of the table of switches: {missing:?}");
    let gone: Vec<&str> = WALKED.iter().filter(|product| !Product::all().contains(product)).map(|product| product.name()).collect();
    assert!(gone.is_empty(), "these agents have a walk and no card any more: {gone:?}");
    assert_eq!(WALKED.len(), 13, "thirteen agents have a card");
}

/// What each agent's own screen is typed to go back to a session, written out: the program, then the flag or the subcommand that takes the id of a session, as the help of the agent names it. The
/// card holds the same words (`session.resume_words`), and a card that changes one reads here, in this table, and not only in a test that agrees with it.
const RESUME_WORDS: [(Product, &str); 13] = [
    (Product::Claude, "claude --resume"),
    (Product::Codex, "codex resume"),
    (Product::Omp, "omp --resume"),
    (Product::Pi, "pi --session"),
    (Product::Cursor, "cursor-agent --resume"),
    (Product::OpenCode, "opencode --session"),
    (Product::Gemini, "gemini --resume"),
    (Product::Dsh, "dsh --profile tui --resume"),
    (Product::Droid, "droid --resume"),
    (Product::Devin, "devin --resume"),
    (Product::Grok, "grok --resume"),
    (Product::Antigravity, "agy --conversation"),
    (Product::Hermes, "hermes --resume"),
];

/// The line that the screen of `product` is typed to go back to `session`, as it is written out in `RESUME_WORDS`.
fn resume_line(product: Product, session: &str) -> String {
    let (_, words) = RESUME_WORDS.iter().find(|(listed, _)| *listed == product).expect("a line is written out for every card");
    format!("{words} {session}\r")
}

/// A Thread, its screen, the Thread again and the screen again (h): each press goes back to the session that was there, none begins another, and
/// nothing is said of a beginning that was none. The Thread that comes up is told its session as the agent tells it, by the id it was asked for.
fn there_and_back(cx: &mut TestAppContext, product: Product, setup: &Setup, pane: PaneId) -> Result<(), String> {
    let _dsh = dsh_screen(product);
    let dir = folder(&format!("matrix-round-{}-{}", product.key(), setup.name));
    let (thread, real) = places(&dir, setup.filed == Filed::RealPath);
    let session = session_of(product);
    let homes = homes_in(&dir);
    if product.keeps_files() {
        file_session(&homes, product, &session, setup, &thread, &real);
    }
    let _homes = crate::testkit::sessions::homes_for_test(homes);
    let (_guard, handle, workspace) = thread_scene(cx, pane, product, setup, &session, &thread);
    let name = product.name();
    let mut said = Vec::new();
    // The Thread goes to the screen.
    let screen = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        let screen = ws.tabs[0].focused;
        said.push(ws.panes[&screen].switching.as_ref().and_then(|held| held.then_says.clone()));
        let typed = command_of(ws, screen, cx);
        screen_is_up(ws, screen, product.key(), &thread, cx);
        let_card_in(ws, screen, Duration::from_millis(400));
        ws.watch_switch(screen, cx);
        ws.panes.get_mut(&screen).expect("the pane").switching = None;
        (screen, typed)
    });
    let literal = resume_line(product, &session);
    want(screen.1 == literal, || format!("the screen is typed {:?}, not {literal:?}", screen.1))?;
    // The screen goes to the Thread again.
    let thread_pane = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(screen.0, None, false, window, cx);
        let back = ws.tabs[0].focused;
        let typed = command_of(ws, back, cx);
        said.push(ws.panes[&back].terminal.read(cx).began_anew().then(|| "the Thread begins anew".to_string()));
        // What `--resume ID` leads to: the Thread comes up in that session, which the agent says, and shows what was said in it.
        ws.panes[&back].terminal.update(cx, |terminal, cx| {
            terminal.cwd = Some(thread.clone());
            terminal.hears(
                &[
                    chat::Event::Reset,
                    chat::Event::Hello { who: name.into(), cwd: thread.to_string_lossy().into_owned(), ready: true, session: Some(session.clone()) },
                    chat::Event::User { text: "what is in this folder".into(), queued: false, files: Vec::new() },
                    chat::Event::Said { text: "a few files".into(), fresh: true },
                ],
                cx,
            );
        });
        ws.panes.get_mut(&back).expect("the pane").switching = None;
        (back, typed)
    });
    want(goes_back_to(&thread_pane.1, &session), || format!("the Thread is typed {:?}", thread_pane.1))?;
    // And to the screen once more.
    let again = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(thread_pane.0, None, false, window, cx);
        let back = ws.tabs[0].focused;
        said.push(ws.panes[&back].switching.as_ref().and_then(|held| held.then_says.clone()));
        command_of(ws, back, cx)
    });
    let _ = std::fs::remove_dir_all(&dir);
    want(again == literal, || format!("the screen is typed {again:?} the second time, not {literal:?}"))?;
    // One line is no beginning and may stand here: what Droid's own screen lacks, said at a press that leaves a Thread that has Cursio's tools (the Thread that the first press made has them, the
    // stand-in that the scene began with has not). Every other agent says nothing at all, and Droid nothing else.
    let tools_lost = crate::workspace::switch_tools::left_behind(product, Some("cursio acp --tools panes -- droid"), || true);
    want(said.iter().all(|words| words.is_none() || *words == tools_lost), || format!("something is said of a beginning that was none: {said:?}"))
}

#[gpui_kit::test]
fn a_thread_its_screen_and_the_thread_again_go_back_to_the_session_each_time_for_every_agent(cx: &mut TestAppContext) {
    let mut pane: PaneId = 1600;
    let mut red = Vec::new();
    for &product in Product::all() {
        for setup in [&THREAD_CASES[0], &THREAD_CASES[1], &THREAD_CASES[2]] {
            // The Thread that names its folder through a link is not made on Windows (see `applies`).
            if cfg!(windows) && setup.filed == Filed::RealPath {
                continue;
            }
            let found = there_and_back(cx, product, setup, pane);
            pane += 1;
            let row = format!("| {:<8} | {:<62} | {} |", product.key(), format!("h_round_trip_{}", setup.name), found.as_ref().map_or_else(|why| format!("STILL RED: {why}"), |()| "ok".to_string()));
            eprintln!("{row}");
            if found.is_err() {
                red.push(row);
            }
        }
    }
    assert!(red.is_empty(), "{} round trips are wrong:\n{}", red.len(), red.join("\n"));
}

#[test]
fn the_words_of_a_screen_that_begins_anew_say_it_whole_and_which_way_it_came() {
    // Nothing was asked in the Thread: there is nothing to go back to, and that is why.
    assert_eq!(Workspace::begins_anew_words("omp", false), "This Thread has no messages yet, so omp starts empty.");
    // Something was asked and the session was not found anywhere: it is not called empty.
    assert_eq!(Workspace::begins_anew_words("omp", true), "omp could not find the earlier messages, so its screen starts a new one.");
    // The other way says the same in the same plain words.
    assert_eq!(crate::chat_states::anew_line("omp"), "omp could not find the earlier messages, so this Thread starts a new one.");
}

#[test]
fn every_card_has_the_words_that_its_screen_is_started_with_written_out_here() {
    let listed: Vec<Product> = RESUME_WORDS.iter().map(|(product, _)| *product).collect();
    let missing: Vec<&str> = Product::all().iter().filter(|product| !listed.contains(product)).map(|product| product.name()).collect();
    assert!(missing.is_empty(), "these agents have a card and no line written out here: {missing:?}");
    for (product, words) in RESUME_WORDS {
        assert_eq!(product.spec().session.resume_words.join(" "), words, "{}: the words of the card are not the ones written out here", product.name());
        assert_eq!(product.terminal(Some("an-id")).as_deref(), Some(format!("{words} an-id").as_str()), "{}", product.name());
    }
}

/// A Thread goes to its screen and the person presses again before the screen is up (a slow start: Droid's own screen took its seconds, and four of his presses of 2026-11-21 ended with the form still
/// opening): the press is the answer to the card and goes back, to the Thread in the same session, and the form that was opening is let go of. Nothing is said of a beginning, and the row of the
/// way back says that the session was carried.
fn back_while_opening(cx: &mut TestAppContext, product: Product, pane: PaneId) -> Result<(), String> {
    let setup = &THREAD_CASES[0];
    let _dsh = dsh_screen(product);
    let dir = folder(&format!("matrix-early-{}", product.key()));
    let (thread, real) = places(&dir, false);
    let session = session_of(product);
    let homes = homes_in(&dir);
    if product.keeps_files() {
        file_session(&homes, product, &session, setup, &thread, &real);
    }
    let _homes = crate::testkit::sessions::homes_for_test(homes);
    let (_guard, handle, workspace) = thread_scene(cx, pane, product, setup, &session, &thread);
    let opening = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        ws.tabs[0].focused
    });
    // The screen is not up: the card has come in, and the person presses again.
    let back = with(cx, handle, &workspace, |ws, window, cx| {
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.switch_form_with(opening, None, false, window, cx);
        let back = ws.tabs[0].focused;
        let says = ws.panes[&back].switching.as_ref().and_then(|held| held.then_says.clone());
        (back, command_of(ws, back, cx), ws.panes.contains_key(&opening), ws.panes.len(), Workspace::carry_of(back), says)
    });
    let _ = std::fs::remove_dir_all(&dir);
    want(back.0 != opening && !back.2, || "the form that was opening is not let go of".to_string())?;
    want(back.3 == 1, || format!("{} panes stand in the tab", back.3))?;
    want(goes_back_to(&back.1, &session), || format!("the Thread is typed {:?}, which does not go back to {session}", back.1))?;
    want(back.4 == Some((Carried::Yes, Why::Found)), || format!("the row of the way back says {:?}", back.4))?;
    want(back.5.is_none(), || format!("it says {:?} of a beginning that was none", back.5))
}

#[gpui_kit::test]
fn a_press_back_while_the_screen_is_still_opening_goes_to_the_thread_in_the_same_session_for_every_agent(cx: &mut TestAppContext) {
    let mut red = Vec::new();
    for (pane, &product) in (2400..).zip(Product::all()) {
        let found = back_while_opening(cx, product, pane);
        let row = format!(
            "| {:<8} | {:<62} | {} |",
            product.key(),
            "m_press_back_while_the_screen_opens",
            found.as_ref().map_or_else(|why| format!("STILL RED: {why}"), |()| "ok".to_string())
        );
        eprintln!("{row}");
        if found.is_err() {
            red.push(row);
        }
    }
    assert!(red.is_empty(), "{} agents did not go back while the screen was opening:\n{}", red.len(), red.join("\n"));
}
