//! A Thread whose agent never wrote its session, switched to the agent's own screen and back (`fix32_omp_back_to_terminal`).
//!
//! An agent that keeps its sessions in files (omp, Claude Code, Codex, pi) writes one with the first message, yet its Thread knows an id from
//! the first moment. `omp --resume <that id>` says it has no such session and ends: the owner pressed `Show Terminal` on a Thread and was left
//! with an ended band over a room that was nearly blank, a switch that said `Show Thread`, and two buttons that went round in a circle.
//!
//! A window of GPUI's test platform holds a workspace whose pane is a stand-in (a closed session, nothing is spawned). The agent is a stand-in
//! too: what it writes is written by the test, as that agent writes it, into homes made for the test (`sessions::homes_for_test`), never the
//! homes of the person who runs it. Each agent goes through three cases (no message, one message, several) and four presses: `Show Terminal`,
//! `Show Thread` on the screen that came up, and the two buttons of the band of a Thread that ended. The table of what each did is printed
//! (`cargo test ... switch_unwritten -- --nocapture`).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{self, window};
use super::*;
use crate::chat;
use crate::sessions::{Homes, Product};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::{Path, PathBuf};
pub(super) use crate::testkit::steps::with;

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What was said in the Thread before the press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Case {
    /// The Thread began, and nothing was sent: the agent has written no file.
    NoMessage,
    /// One message and its answer: the agent has written its session.
    OneMessage,
    /// Several of them.
    Several,
}

impl Case {
    const ALL: [Case; 3] = [Case::NoMessage, Case::OneMessage, Case::Several];

    fn messages(self) -> usize {
        match self {
            Case::NoMessage => 0,
            Case::OneMessage => 1,
            Case::Several => 4,
        }
    }

    fn written(self) -> bool {
        self.messages() > 0
    }
}

/// The four agents that keep a file for each session (`Product::keeps_files`).
const FILE_KEEPERS: [Product; 4] = [Product::Omp, Product::Claude, Product::Codex, Product::Pi];

/// What the pane says once the agent's own screen is up, where the Thread had nothing written to go back to (and nothing was asked in it).
/// Mended to the new fact (fix174, t3): the words used to be "began a new session: the Thread had nothing written yet to go back to", said for
/// every case, also to a person whose Thread of thirteen lines was filed by the agent in a folder that the window did not look in.
fn anew_words(product: Product) -> String {
    format!("This Thread has no messages yet, so {} starts empty.", product.name())
}

/// The session the Thread of `product` is in. It is an id that its adapter handed out at once.
pub(super) fn session_of(product: Product) -> String {
    format!("{}-session-1", product.key())
}

/// What the Thread of `product` is configured to be in these tests: a stand-in, never the agent's own adapter. It is a program that is there
/// (`/bin/sh` on a Unix and `cmd` on Windows, which has no `/bin/sh`: nothing is run in a stand-in pane), because the band of a Thread whose
/// program is not there has no way to the screen.
pub(super) fn stand_in(product: Product) -> String {
    let program = if cfg!(windows) { "cmd" } else { "/bin/sh" };
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {program}", product.name())
}

/// `text` as it stands inside the quotes of a JSON string: the folder of a Windows has backslashes, which JSON reads as the start of an escape.
pub(super) fn json_in(text: &str) -> String {
    let quoted = serde_json::to_string(text).unwrap();
    quoted[1..quoted.len() - 1].to_string()
}

/// A folder for one run of one test, which is gone before it is made.
pub(super) fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-unwritten-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    dir
}

pub(super) fn homes_in(dir: &Path) -> Homes {
    Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") }
}

fn write(path: &Path, lines: &[String]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, lines.join("\n") + "\n").unwrap();
}

/// The file that `product` has written for `session` in `root` once `messages` have been exchanged in it, as that agent writes it. Where
/// there were none, there is no file at all: it writes one with the first message.
pub(super) fn stand_in_wrote(homes: &Homes, root: &Path, product: Product, session: &str, messages: usize) -> Option<PathBuf> {
    if messages == 0 {
        return None;
    }
    let cwd = json_in(root.to_str().unwrap());
    let mut lines = Vec::new();
    let path = match product {
        Product::Claude => {
            for n in 1..=messages {
                lines.push(format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"question {n}"}}}}"#));
                lines.push(format!(r#"{{"type":"assistant","cwd":"{cwd}","message":{{"role":"assistant","content":"answer {n}"}}}}"#));
            }
            homes.claude.join("projects").join(crate::testkit::sessions::claude_folder(root)).join(format!("{session}.jsonl"))
        }
        Product::Codex => {
            lines.push(format!(r#"{{"type":"session_meta","payload":{{"id":"{session}","cwd":"{cwd}"}}}}"#));
            for n in 1..=messages {
                lines.push(format!(r#"{{"type":"event_msg","payload":{{"type":"user_message","message":"question {n}"}}}}"#));
                lines.push(format!(r#"{{"type":"event_msg","payload":{{"type":"agent_message","message":"answer {n}"}}}}"#));
            }
            homes.codex.join(format!("sessions/2026/10/12/rollout-2026-10-12T10-00-00-{session}.jsonl"))
        }
        Product::Omp | Product::Pi => {
            lines.push(r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string());
            lines.push(format!(r#"{{"type":"session","version":3,"id":"{session}","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#));
            for n in 1..=messages {
                lines.push(format!(r#"{{"type":"message","id":"u{n}","message":{{"role":"user","content":[{{"type":"text","text":"question {n}"}}]}}}}"#));
                lines.push(format!(r#"{{"type":"message","id":"a{n}","message":{{"role":"assistant","content":[{{"type":"text","text":"answer {n}"}}]}}}}"#));
            }
            let home = if product == Product::Omp { &homes.omp } else { &homes.pi };
            home.join("sessions").join(crate::testkit::sessions::omp_folder(root)).join(format!("2026-10-12T10-00-00-000Z_{session}.jsonl"))
        }
        other => panic!("{other:?} keeps no files"),
    };
    write(&path, &lines);
    Some(path)
}

/// A window with one tab and one pane in it, `pane`: the Thread of `product` in `root`, at `session`, which the stand-in has said. The pane
/// was started with the command of its Thread, as a Thread's is. Nothing of it is run.
pub(super) fn scene(cx: &mut TestAppContext, pane: PaneId, product: Product, session: &str, root: &Path) -> Scene {
    let (session, root) = (session.to_string(), root.to_path_buf());
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: stand_in(product) });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            terminal.started_as(&stand_in(product));
            terminal.cwd = Some(root.clone());
            let told = [
                chat::Event::Reset,
                chat::Event::Hello { who: product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session) },
            ];
            terminal.hears(&told, cx);
        });
        ws
    })
}

fn focused(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| workspace.read(cx).tabs[0].focused)
}

/// What was typed into the shell of the pane when it began.
pub(super) fn command_of(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> String {
    ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string()
}

/// What the foot line of the pane says.
pub(super) fn note_of(ws: &Workspace, pane: PaneId) -> Option<String> {
    ws.panes[&pane].note.as_ref().map(|note| note.text.clone())
}

/// The card of the pane `pane` has been up for `by`: the press that began its switch moves into the past.
pub(super) fn let_card_in(ws: &mut Workspace, pane: PaneId, by: Duration) {
    let held = ws.panes.get_mut(&pane).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched");
    held.since = Instant::now().checked_sub(by).expect("the clock is older than that");
}

/// The program `program` is in front in the pane and has taken the whole screen (what an agent's own screen does), in the folder it was
/// in. The window learns it by the process, and a test that says the process says the folder again, which the hook leaves out.
pub(super) fn screen_is_up(ws: &Workspace, pane: PaneId, program: &str, root: &Path, cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.update(cx, |terminal, cx| {
        terminal.process_is(program, cx);
        terminal.cwd = Some(root.to_path_buf());
        let mut term = terminal.term.lock();
        Processor::<StdSyncHandler>::new().advance(&mut *term, b"\x1b[?1049h\x1b[2J\x1b[H");
    });
}

/// What the stand-in program says to the shell when it stops: the shell is in front again, in the folder.
fn program_stops(ws: &Workspace, pane: PaneId, program: &str, root: &Path, cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.update(cx, |terminal, cx| {
        terminal.process_is(program, cx);
        terminal.process_is("zsh", cx);
        terminal.cwd = Some(root.to_path_buf());
    });
}

/// The Thread's program is gone and the shell is in front: the pane tells an ended Thread (the band of `chat_states::ended`).
pub(super) fn thread_ended(ws: &Workspace, pane: PaneId, root: &Path, cx: &mut Context<Workspace>) {
    program_stops(ws, pane, "cursio", root, cx);
}

/// What the pane shows, in a line: what was typed, and what the pane says of it.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    /// What was typed into the shell of the pane that took the place.
    typed: String,
    /// What the pane says under the card once the form is up, if anything.
    note: Option<String>,
    /// Whether the new Thread says that it began anew (`Terminal::began_anew`).
    anew: bool,
    /// The session the new pane is in.
    session: Option<String>,
}

impl Seen {
    fn of(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> Seen {
        let terminal = ws.panes[&pane].terminal.read(cx);
        Seen { typed: command_of(ws, pane, cx), note: note_of(ws, pane), anew: terminal.began_anew(), session: terminal.session().map(str::to_string) }
    }

    fn show(&self) -> String {
        format!(
            "{:?}{}{}",
            self.typed.trim_end(),
            if self.anew { " [Thread begins anew]" } else { "" },
            self.note.as_ref().map(|note| format!(" [note: {note}]")).unwrap_or_default()
        )
    }
}

/// The command of a Terminal that goes back to `session`, or begins anew where there is none, as the window types it.
pub(super) fn terminal_command(product: Product, session: Option<&str>) -> String {
    format!("{}\r", product.terminal(session).expect("the agent has a screen"))
}

/// Whether the command that opens a Thread goes back to `session`.
pub(super) fn goes_back_to(command: &str, session: &str) -> bool {
    command.contains(&format!(" --resume {session} "))
}

/// A press of `Show Terminal` on the Thread of `product`, and what the pane is when the screen is up. The stand-in program stays up.
fn show_terminal(cx: &mut TestAppContext, product: Product, case: Case, pane: PaneId) -> (Seen, Seen) {
    let dir = folder(&format!("show-{}-{case:?}", product.key()));
    let (root, session) = (dir.join("project"), session_of(product));
    stand_in_wrote(&homes_in(&dir), &root, product, &session, case.messages());
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, pane, product, &session, &root);

    // Show Terminal: the card is up with the Terminal opening, at the session or anew.
    let opening = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(opening, pane, "{product:?} {case:?}: the pane is replaced by the one that opens the Terminal");
    let on_the_card = cx.update(|cx| Seen::of(workspace.read(cx), opening, cx));
    // The stand-in comes up: the card goes out, and what the pane has to say of how it began is said then.
    let up = with(cx, handle, &workspace, |ws, _, cx| {
        screen_is_up(ws, opening, product.key(), &root, cx);
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);
        let seen = Seen::of(ws, opening, cx);
        // And the card is gone, as it is a moment after it began to go out.
        ws.panes.get_mut(&opening).expect("the pane").switching = None;
        seen
    });
    let _ = std::fs::remove_dir_all(&dir);
    (on_the_card, up)
}

/// A press of `Show Thread` on the screen of `product` that came up (see `show_terminal`).
fn show_thread_on_the_screen(cx: &mut TestAppContext, product: Product, case: Case, pane: PaneId) -> Seen {
    let dir = folder(&format!("thread-{}-{case:?}", product.key()));
    let (root, session) = (dir.join("project"), session_of(product));
    stand_in_wrote(&homes_in(&dir), &root, product, &session, case.messages());
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, pane, product, &session, &root);
    let opening = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        screen_is_up(ws, opening, product.key(), &root, cx);
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);
        ws.panes.get_mut(&opening).expect("the pane").switching = None;
        opening
    });
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(opening, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, opening, "{product:?} {case:?}: the Thread takes the place of the screen");
    let seen = cx.update(|cx| Seen::of(workspace.read(cx), thread, cx));
    let _ = std::fs::remove_dir_all(&dir);
    seen
}

/// A press of one of the two buttons of the band of a Thread that ended, and what the pane that takes the place is.
fn press_in_the_band(cx: &mut TestAppContext, product: Product, case: Case, pane: PaneId, button: &str) -> Seen {
    let dir = folder(&format!("band-{}-{case:?}-{button}", product.key()));
    let (root, session) = (dir.join("project"), session_of(product));
    stand_in_wrote(&homes_in(&dir), &root, product, &session, case.messages());
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, pane, product, &session, &root);
    with(cx, handle, &workspace, |ws, _, cx| thread_ended(ws, pane, &root, cx));
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.read(cx);
        assert!(terminal.ended().is_some(), "{product:?} {case:?}: the Thread is over");
    });
    popover_kit::click(cx, handle, "chat-ended", button);
    let after = focused(cx, &workspace);
    assert_ne!(after, pane, "{product:?} {case:?}: {button} puts another pane in the place of the band");
    let seen = cx.update(|cx| Seen::of(workspace.read(cx), after, cx));
    let _ = std::fs::remove_dir_all(&dir);
    seen
}

/// One agent in one case, through the four presses. Prints the row of the table and says what each must do.
fn walk(cx: &mut TestAppContext, product: Product, case: Case, base: PaneId) {
    let session = session_of(product);
    let (on_the_card, up) = show_terminal(cx, product, case, base);
    let thread = show_thread_on_the_screen(cx, product, case, base + 1);
    let to_terminal = press_in_the_band(cx, product, case, base + 2, "chat-ended-terminal");
    let resume = press_in_the_band(cx, product, case, base + 3, "chat-ended-resume");
    eprintln!(
        "| {:<6} | {:<10} | {} | {} | {} | {} |",
        product.key(),
        format!("{case:?}"),
        up.show(),
        thread.show(),
        to_terminal.show(),
        resume.show()
    );

    if case.written() {
        // The agent has the session: everything goes back to it, as it did, and nothing is said of a beginning.
        let at_the_session = terminal_command(product, Some(&session));
        assert_eq!(on_the_card.typed, at_the_session, "{product:?} {case:?}: Show Terminal goes back to the session");
        assert_eq!(on_the_card.session.as_deref(), Some(session.as_str()));
        assert_eq!(up.note, None, "{product:?} {case:?}: nothing to say of a session that was gone back to");
        assert!(goes_back_to(&thread.typed, &session) && !thread.anew, "{product:?} {case:?}: Show Thread goes back to it: {thread:?}");
        assert_eq!(to_terminal.typed, at_the_session, "{product:?} {case:?}: Open in Terminal goes back to it");
        assert!(goes_back_to(&resume.typed, &session) && !resume.anew, "{product:?} {case:?}: Resume Thread goes back to it: {resume:?}");
    } else {
        // Nothing was written: a new conversation in the form that is asked for, which says that it is new and why.
        let anew = terminal_command(product, None);
        assert_eq!(on_the_card.typed, anew, "{product:?} {case:?}: Show Terminal begins the screen anew, and types no session");
        assert_eq!(on_the_card.session, None);
        assert_eq!(up.note, Some(anew_words(product)), "{product:?} {case:?}: and says so once the screen is up");
        // Mended to the new fact (A619, `fix231`; the pair `i4` and `i4b` of `switch_matrix_tests` says why): this said "begins a Thread, and says so", but nobody
        // typed into the screen that the first press opened, so the Thread is a plain new one and says nothing of an earlier session that was never there.
        assert!(!thread.typed.contains("--resume") && !thread.anew, "{product:?} {case:?}: Show Thread on it begins a plain Thread: {thread:?}");
        assert_eq!(to_terminal.typed, anew, "{product:?} {case:?}: Open in Terminal begins the screen anew");
        assert!(
            !resume.typed.contains("--resume") && resume.anew,
            "{product:?} {case:?}: Resume Thread begins a Thread in the place, and says so: {resume:?}"
        );
    }
}

#[gpui_kit::test]
fn omp_goes_from_its_thread_to_its_screen_and_back_by_the_session_it_has_written_and_anew_where_it_has_not(cx: &mut TestAppContext) {
    for (n, case) in Case::ALL.into_iter().enumerate() {
        walk(cx, Product::Omp, case, 100 + 10 * n as PaneId);
    }
}

#[gpui_kit::test]
fn claude_goes_from_its_thread_to_its_screen_and_back_by_the_session_it_has_written_and_anew_where_it_has_not(cx: &mut TestAppContext) {
    for (n, case) in Case::ALL.into_iter().enumerate() {
        walk(cx, Product::Claude, case, 200 + 10 * n as PaneId);
    }
}

#[gpui_kit::test]
fn codex_goes_from_its_thread_to_its_screen_and_back_by_the_session_it_has_written_and_anew_where_it_has_not(cx: &mut TestAppContext) {
    for (n, case) in Case::ALL.into_iter().enumerate() {
        walk(cx, Product::Codex, case, 300 + 10 * n as PaneId);
    }
}

#[gpui_kit::test]
fn pi_goes_from_its_thread_to_its_screen_and_back_by_the_session_it_has_written_and_anew_where_it_has_not(cx: &mut TestAppContext) {
    for (n, case) in Case::ALL.into_iter().enumerate() {
        walk(cx, Product::Pi, case, 400 + 10 * n as PaneId);
    }
}

/// The window's own measure of what the pane shows while a switch is on its way: the cover that `switch_cover` says, and the place the
/// switch of the pane goes to.
fn cover_and_switch(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> (String, Option<Form>) {
    let report = ws.switching_report(pane, cx).unwrap_or_else(|| "not switched".to_string());
    let cover = report.rsplit(", ").next().unwrap_or_default().to_string();
    (cover, ws.form_to_switch_to(pane, cx))
}

#[gpui_kit::test]
fn a_screen_that_stops_at_once_leaves_the_card_that_says_what_did_not_open_and_a_way_back_that_works(cx: &mut TestAppContext) {
    // The session is written, so the screen is typed to go back to it, and the stand-in agent stops at once (the suite's stand-in does it
    // with FAKE_CRASH: an agent that cannot start). The pane kept the command of the Thread it came from, so what it tells of that stop is an
    // ended Thread that nobody asked for: it was shown over a pane whose switch said `Show Thread`, with the band of a Thread and nothing
    // else. It is the screen that did not open, and the card says so.
    let (product, case) = (Product::Omp, Case::OneMessage);
    let dir = folder("stops-at-once");
    let (root, session) = (dir.join("project"), session_of(product));
    stand_in_wrote(&homes_in(&dir), &root, product, &session, case.messages());
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, 500, product, &session, &root);
    let opening = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(500, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_eq!(command_of(ws, opening, cx), terminal_command(product, Some(&session)));
        program_stops(ws, opening, product.key(), &root, cx);
        let_card_in(ws, opening, Duration::from_millis(400));
        opening
    });
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(ws.panes[&opening].terminal.read(cx).ended().is_some(), "the pane tells an ended Thread: this is what was wrongly shown");
        let flight = ws.flight_of(opening, cx).expect("the switch is still on its way");
        assert!(flight.ended && flight.way_back && flight.opening == Form::Terminal, "{flight:?}");
        let (cover, switch) = cover_and_switch(ws, opening, cx);
        assert_eq!(cover, r#"failed "omp did not open in Terminal""#);
        assert_eq!(switch, Some(Form::Chat), "the switch names the place it goes back to, as the card does");
    });
    // What is drawn is the card with its way back, and not the band of a Thread over a room that has nothing in it: the body of the pane is
    // laid out and neither drawn nor answered to while the card is up.
    let seen = popover_kit::spots(cx, handle, "switch-cover");
    assert!(seen.contains_key("switch-cover-failed") && seen.contains_key("switch-cover-back"), "{seen:?}");
    with(cx, handle, &workspace, |ws, _, cx| {
        let layer = ws.switch_layer(opening, cx);
        assert_eq!(layer.live, crate::workspace::switch_cover::Live::Hidden);
        assert!(layer.card.is_some());
    });
    // The way back works: the Thread, at the session, in the place of the pane, which wears what it wore.
    popover_kit::click(cx, handle, "switch-cover", "switch-cover-back");
    let back = focused(cx, &workspace);
    assert_ne!(back, opening);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(goes_back_to(&command_of(ws, back, cx), &session), "{}", command_of(ws, back, cx));
        assert!(!ws.panes.contains_key(&opening), "the screen that did not open is let go of");
    });
    // And where that Thread stops at once too, the pane is the ended Thread that it is, and its switch says the Terminal, which is where it goes.
    with(cx, handle, &workspace, |ws, _, cx| {
        thread_ended(ws, back, &root, cx);
        let_card_in(ws, back, Duration::from_millis(400));
        ws.watch_switch(back, cx);
        ws.panes.get_mut(&back).expect("the pane").switching = None;
    });
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(ws.panes[&back].shows_chat() && ws.panes[&back].terminal.read(cx).ended().is_some());
        assert_eq!(ws.form_to_switch_to(back, cx), Some(Form::Terminal), "a Thread that is shown says `Show Terminal`");
    });
    assert!(popover_kit::drawn(cx, handle, "chat-ended").contains(&"chat-ended-resume".to_string()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_screen_that_was_asked_for_by_a_thread_with_nothing_written_is_never_typed_a_session_to_go_back_to(cx: &mut TestAppContext) {
    // The stand-in of omp that says what omp says of a session it does not know ("Session ... not found") and stops: it is never typed one.
    let (product, case) = (Product::Omp, Case::NoMessage);
    let dir = folder("never-typed");
    let (root, session) = (dir.join("project"), session_of(product));
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, 510, product, &session, &root);
    let opening = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(510, None, false, window, cx);
        ws.tabs[0].focused
    });
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let typed = command_of(ws, opening, cx);
        assert!(!typed.contains(&session) && !typed.contains("resume"), "{typed}");
        // The way back is a Thread of its own as well: the session it was in was never written, and going back to it would fail.
        let flight = ws.flight_of(opening, cx).expect("the screen is on its way");
        assert!(flight.way_back && !flight.ended, "{flight:?} {case:?}");
    });
    // Back from the card: the Thread begins anew, with no session in the command, and says so.
    with(cx, handle, &workspace, |ws, window, cx| {
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.switch_form_with(opening, Some(Form::Chat), false, window, cx);
    });
    let back = focused(cx, &workspace);
    assert_ne!(back, opening);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(!command_of(ws, back, cx).contains("--resume"), "{}", command_of(ws, back, cx));
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_thread_on_another_computer_that_was_spoken_in_goes_back_to_its_session_as_it_did_for_what_is_there_is_not_looked_into_from_here(cx: &mut TestAppContext) {
    // Mended to the new fact: a Computer's Thread used to go back to its session whatever had been said in it (`Case::NoMessage` pinned that, and ended in the agent's own `not found`).
    // It still does where something was said in it, which is when the agent has filed the session over there.
    let (product, case) = (Product::Omp, Case::OneMessage);
    let dir = folder("far-away");
    let (root, session) = (dir.join("project"), session_of(product));
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, 520, product, &session, &root);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.machine = Some("devbox".to_string());
            cx.notify();
        })
    });
    with(cx, handle, &workspace, |ws, _, cx| {
        ws.panes[&520].terminal.update(cx, |terminal, cx| {
            terminal.hears(&[chat::Event::User { text: "question 1".into(), queued: false, files: Vec::new() }], cx);
        });
    });
    let opening = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(520, None, false, window, cx);
        ws.tabs[0].focused
    });
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(command_of(ws, opening, cx), terminal_command(product, Some(&session)), "{case:?}: its files are over there, and not looked into");
    });
    with(cx, handle, &workspace, |ws, _, cx| {
        screen_is_up(ws, opening, product.key(), &root, cx);
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);
        assert_eq!(note_of(ws, opening), None, "nothing is said of a beginning that was not one");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_thread_on_another_computer_that_nothing_was_said_in_begins_its_screen_anew_as_one_on_this_computer_does(cx: &mut TestAppContext) {
    // The files over there are not looked into from here, but the Thread knows whether anything was said in it, and an agent files its session with the first message: asked for the
    // id of a Thread that was quiet, the screen says that it has no such session and ends, which left the pane a shell (`fix32_omp_back_to_terminal`, over a Computer).
    let (product, case) = (Product::Omp, Case::NoMessage);
    let dir = folder("far-away-quiet");
    let (root, session) = (dir.join("project"), session_of(product));
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, 520, product, &session, &root);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.machine = Some("devbox".to_string());
            cx.notify();
        })
    });
    let opening = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(520, None, false, window, cx);
        ws.tabs[0].focused
    });
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(command_of(ws, opening, cx), terminal_command(product, None), "{case:?}: there is no session over there to go back to, and none is asked for");
    });
    with(cx, handle, &workspace, |ws, _, cx| {
        screen_is_up(ws, opening, product.key(), &root, cx);
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);
        assert_eq!(note_of(ws, opening), Some(anew_words(product)), "and the screen says that it begins empty, in the words of a Thread on this Mac");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn an_agent_that_is_asked_what_it_has_goes_back_to_its_session_as_it_did(cx: &mut TestAppContext) {
    // Cursor Agent and OpenCode keep their sessions where only they can read them: what they have is what they say when asked, and there is
    // no file of theirs here to find a session missing from. Their screen is typed the session, with or without files.
    let dir = folder("asked");
    let root = dir.join("project");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    for (n, product) in [Product::Cursor, Product::OpenCode].into_iter().enumerate() {
        let pane = 530 + n as PaneId;
        let session = session_of(product);
        let (_guard, handle, workspace) = scene(cx, pane, product, &session, &root);
        let opening = with(cx, handle, &workspace, |ws, window, cx| {
            ws.switch_form_with(pane, None, false, window, cx);
            ws.tabs[0].focused
        });
        cx.update(|cx| {
            let ws = workspace.read(cx);
            assert_eq!(command_of(ws, opening, cx), terminal_command(product, Some(&session)), "{product:?}");
        });
        drop(workspace);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn interrupted_load_with_an_empty_local_index_reopens_the_confirmed_session(cx: &mut TestAppContext) {
    let product = Product::Omp;
    let dir = folder("interrupted-load");
    let (root, session) = (dir.join("project"), session_of(product));
    std::fs::create_dir_all(&root).unwrap();
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, 697, product, &session, &root);
    with(cx, handle, &workspace, |ws, _, cx| {
        ws.panes[&697].terminal.update(cx, |term, cx| {
            term.hears(&[
                chat::Event::Resumed { loaded: true, told: 0 },
                chat::Event::User { text: "read the changes".into(), queued: false, files: vec![] },
                chat::Event::Started,
                chat::Event::Said { text: "partial".into(), fresh: true },
                chat::Event::Over,
            ], cx);
        });
        thread_ended(ws, 697, &root, cx);
        let record = ws.saved_agent_for(697, cx).unwrap();
        assert_eq!(record.session.as_deref(), Some(session.as_str()));
        assert!(record.in_turn && record.spoken);
    });
    popover_kit::click(cx, handle, "chat-ended", "chat-ended-resume");
    let new = focused(cx, &workspace);
    assert_ne!(new, 697);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(goes_back_to(&command_of(ws, new, cx), &session));
        assert!(!ws.panes[&new].terminal.read(cx).began_anew());
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_band_of_a_thread_that_ended_with_nothing_written_is_not_ended_for_a_shell_that_has_something_else_to_do(cx: &mut TestAppContext) {
    // `Resume Thread` begins a new Thread in the place, and the place is a shell: where that shell is busy, nothing of it is touched, as for
    // any resume, and the Thread says so in one line.
    let (product, case) = (Product::Omp, Case::NoMessage);
    let dir = folder("busy");
    let (root, session) = (dir.join("project"), session_of(product));
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, 540, product, &session, &root);
    with(cx, handle, &workspace, |ws, _, cx| {
        thread_ended(ws, 540, &root, cx);
        ws.panes[&540].terminal.update(cx, |terminal, cx| {
            terminal.process_is("sleep", cx);
            terminal.cwd = Some(root.clone());
        });
    });
    popover_kit::click(cx, handle, "chat-ended", "chat-ended-resume");
    assert_eq!(focused(cx, &workspace), 540, "{case:?}: the pane is not replaced");
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&540].terminal.read(cx);
        assert!(terminal.ended().is_some(), "the Thread did not start over");
        let said = terminal.chat().map(|log| log.items.iter().any(|item| matches!(item, chat::Item::Note { text, bad: true } if text == crate::chat_states::NOT_RESUMED_BUSY)));
        assert_eq!(said, Some(true), "one line says why");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_words_of_a_screen_that_begins_anew_say_that_it_is_new_and_why() {
    // Mended to the new fact (fix174, t3; the pin of the matrix, `switch_matrix_tests`, says the two ways of it): nothing was asked in the Thread.
    assert_eq!(Workspace::begins_anew_words("omp", false), "This Thread has no messages yet, so omp starts empty.");
    // The word of the other direction, in the same plain shape: the agent, what it did not say, and that the Thread starts a new session.
    assert_eq!(
        crate::chat_states::anew_line("omp"),
        "omp could not find the earlier messages, so this Thread starts a new one."
    );
}

#[test]
fn the_four_agents_that_keep_files_are_the_four_that_are_walked() {
    let keepers: Vec<Product> = Product::all().iter().copied().filter(|product| product.keeps_files()).collect();
    assert_eq!(keepers.len(), FILE_KEEPERS.len(), "{keepers:?}");
    assert!(keepers.iter().all(|product| FILE_KEEPERS.contains(product)), "{keepers:?}");
}

#[test]
fn a_thread_with_nothing_written_is_told_in_one_voice_whether_the_switch_or_the_bridge_finds_it_out() {
    // b707. `Workspace::begins_anew_words` is what a switch says for a Thread whose session was never written (`Back::New`, fix174 t3). The bridge of
    // Cursor Agent finds the same fact out by another road (neither store holds the conversation: `Outcome::NothingToCopy`) and used to say it in
    // its own sentence, "began a new session: the Thread had nothing written yet to go back to". Now it says it in the switch's words.
    use crate::cursor_store::{Outcome, Way};
    use crate::workspace::cursor_bridge::{join_says, release_for};
    for name in ["Cursor Agent", "omp", "Claude Code"] {
        for asked in [false, true] {
            let release = release_for(Way::ToScreen, &Outcome::NothingToCopy, name, asked);
            assert_eq!(release.says, Some(Workspace::begins_anew_words(name, asked)), "{name} asked={asked}: the bridge says it as the switch does");
            assert!(release.fresh && !release.begins_anew, "{name}: the screen is started anew, and the Thread is not told it began anew");
        }
    }
    // A Thread that comes from the screen says nothing of its own: it carries its own line that it began anew.
    assert_eq!(release_for(Way::ToThread, &Outcome::NothingToCopy, "Cursor Agent", true).says, None);
    // Where both speak in one pane, the sentence is there once; another fact is added after it; a pane that has said nothing takes the words.
    let words = Workspace::begins_anew_words("Cursor Agent", false);
    let mut held = Some(words.clone());
    join_says(&mut held, words.clone());
    assert_eq!(held, Some(words.clone()), "the same sentence is not said twice");
    join_says(&mut held, "The screen may open empty.".to_string());
    assert_eq!(held, Some(format!("{words} The screen may open empty.")), "another fact follows what is there");
    let mut none = None;
    join_says(&mut none, words.clone());
    assert_eq!(none, Some(words));
}

#[gpui_kit::test]
fn resume_keeps_an_unsent_file_in_the_replacement_field(cx: &mut TestAppContext) {
    use crate::vendors::session_actions::{Route, Said};
    let declared = || chat::Event::Declared { said: Said::starting(1, "codex", Route::Acp) };
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("resume-field");
    let dir = folder("resume-field");
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("Apricot1825.txt");
    std::fs::write(&file, b"synthetic attachment").unwrap();
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let product = Product::Codex;
    let (_guard, handle, workspace) = scene(cx, 5825, product, &session_of(product), &root);
    let words = "an unrelated unsent question";
    let recorded = stand_in(product);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.chat_changed(5825, window, cx);
        let pane = &ws.panes[&5825];
        pane.terminal.update(cx, |term, cx| term.hears(&[
            declared(),
            chat::Event::User { text: "previous turn".into(), queued: false, files: Vec::new() },
            chat::Event::Said { text: "reply".into(), fresh: true },
            chat::Event::Over,
        ], cx));
        pane.chat.as_ref().unwrap().update(cx, |chat, cx| {
            chat.type_text(words, window, cx);
            chat.attach(std::slice::from_ref(&file), cx);
            chat.draft_save_now(cx);
        });
    });
    let original = with(cx, handle, &workspace, |ws, _, cx| {
        thread_ended(ws, 5825, &root, cx);
        let source = &ws.panes[&5825];
        let terminal = source.terminal.read(cx);
        let field = source.chat.as_ref().unwrap().read(cx).field_for_resume(cx).expect("draft of an ended Thread");
        assert_eq!(field.text, words);
        assert_eq!(field.files, [file.to_string_lossy().into_owned()]);
        assert!(terminal.chat_command().is_some());
        assert_eq!(terminal.session(), Some(session_of(product).as_str()));
        assert!(Workspace::assistant_provider(terminal).is_some());
        assert!(ws.plain_draft_session(&session_of(product)));
        assert!(source.chat.as_ref().unwrap().read(cx).resume_draft_owner(cx).is_some());
        ws.resume_origin(5825, cx).expect("owner of the original draft")
    });
    popover_kit::click(cx, handle, "chat-ended", "chat-ended-resume");
    let next = focused(cx, &workspace);
    assert_ne!(next, 5825);
    with(cx, handle, &workspace, |ws, window, cx| {
        let term = ws.panes[&next].terminal.clone();
        assert!(term.read(cx).began_anew());
        assert!(ws.panes[&next].resume_draft.is_some(), "unclaimed draft before the new session");
        term.update(cx, |terminal, cx| {
            terminal.started_as(&recorded);
            terminal.hears(&[
                chat::Event::Reset,
                chat::Event::Hello {
                    who: product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: false, session: None,
                },
                chat::Event::Hello {
                    who: product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some("fresh-5825".into()),
                },
            ], cx);
        });
        ws.chat_told(next, window, cx);
        let view = ws.panes[&next].chat.as_ref().unwrap().read(cx);
        assert!(term.read(cx).chat().unwrap().awaiting_declaration);
        assert!(view.draft(cx).is_empty() && view.attached().is_empty());
        assert!(ws.panes[&next].resume_draft.is_some());
    });
    // The declaration can be a later frame. The terminal must wake the workspace on its own.
    with(cx, handle, &workspace, |ws, _, cx| {
        ws.panes[&next].terminal.update(cx, |terminal, cx| terminal.hears(&[declared(), declared()], cx));
    });
    with(cx, handle, &workspace, |ws, _, cx| {
        let term = ws.panes[&next].terminal.clone();
        let view = ws.panes[&next].chat.as_ref().unwrap().read(cx);
        assert!(term.read(cx).chat().unwrap().ready);
        assert!(!term.read(cx).chat().unwrap().awaiting_declaration);
        let destination = ws.resume_origin(next, cx).expect("owner of the replacement field");
        assert!(original.accepts(&destination), "same provider, folder, and account");
        assert!(ws.panes[&next].resume_draft.is_none(), "handled once");
        assert_eq!(view.draft(cx), words);
        assert_eq!(view.attached(), vec![file.to_string_lossy().into_owned()]);
        assert!(view.held_words().is_empty());
        assert!(term.read(cx).pending_words.is_empty());
        let keys = view.draft_keys_all(cx);
        let saved = crate::scrollsave::read_chat_draft_in(drafts.path(), &keys).unwrap();
        assert_eq!(saved.text, words);
        assert_eq!(saved.files, view.attached());
    });
    let _ = std::fs::remove_dir_all(&dir);
}
