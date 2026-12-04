//! The press of `Show Thread` on an agent's own screen waits for the agent to say which conversation the screen was in, for as long as it takes it to say it
//! (`asked::WITHIN_SWITCH` is a ceiling for an agent that never says, not a budget; his A1135b).
//!
//! In a Terminal pane he ran `agy` (Antigravity), asked one thing and pressed Show Thread: the Thread came up empty and said that Antigravity "could not find
//! the earlier messages". The window had started a first `agy acp` only to ask it `session/list`, and ended it after three seconds while `agy` was still signing
//! in. The wait was three seconds in the app and thirty in a test build, so no test met it, and the agent was blamed for what the window had cut short.
//!
//! These tests start from the SCREEN (the earlier tables of the switch start from a Thread and never meet the lookup that a screen without a named session needs):
//! a Terminal pane of the agent that began twenty seconds ago, with one line sent into it, and a stand-in agent that answers `initialize` at once and
//! `session/list` after the time the test gives it (`testkit::slow_list`), with a session of the folder that was written after the screen began.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::switch_unwritten_tests::{Scene, command_of, folder, goes_back_to, screen_is_up, with};
use super::*;
use crate::sessions::Product;
use crate::testkit::{slack_below, slow_list};
use gpui_kit::TestAppContext;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The number of the first screen of a case; the next one is the next number.
pub(super) const FIRST: PaneId = 40;

/// How long a screen had been up when its ground was made, and how long before that the agent says it wrote the conversation of the screen: after
/// the screen began (the lookup takes what the agent wrote since then), and not at this very moment. The screen's age is counted from the making of the
/// ground, which is when the stand-in wrote what it says, and not from the opening of the window: a window waits for the lock that one window test holds at a time,
/// and one that holds it for half a minute (nine stand-ins that never answer, a ceiling each) left the conversations of the next test older than its screen.
const SCREEN_AGE: Duration = Duration::from_secs(20);
pub(super) const WRITTEN_AGO: u64 = 10;

/// What a case stands on: its own folder with the project in it, and the agent that stands in for the product's own.
pub(super) struct Ground {
    pub(super) product: Product,
    dir: PathBuf,
    root: PathBuf,
    /// The line that starts a Thread of the product: the stand-in is the program after the `--`.
    line: String,
    /// dsh has its screen only where the person made the `tui` profile, and its answer is read against its own folder: the home that has it.
    _dsh: Option<crate::testkit::vendors::dsh::TestHome>,
    /// When the ground was made, before its stand-in wrote what it says: the screen of the ground began `SCREEN_AGE` before this.
    staged: std::time::SystemTime,
}

impl Ground {
    /// A ground for `case` of `product`; `agent` stages the stand-in in the case's folder (its `dir`, and the `root` of the project) and says where it is.
    pub(super) fn new(case: &str, product: Product, agent: impl FnOnce(&Path, &Path) -> PathBuf) -> Ground {
        let staged = std::time::SystemTime::now();
        // The folder as the system names it (`/private/tmp`, not `/tmp`): the window finds a project again by that name.
        let dir = crate::os_fs::canonical(folder(&format!("slow-{case}-{}", product.key()))).expect("the case's folder");
        let root = dir.join("project");
        let program = agent(&dir, &root);
        let line = format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {}", product.name(), program.display());
        let dsh = (product == Product::Dsh).then(|| {
            let home = crate::testkit::vendors::dsh::TestHome::new(case);
            home.make_the_screen();
            home
        });
        Ground { product, dir, root, line, _dsh: dsh, staged }
    }
}

impl Ground {
    /// What the agent last said of this folder is forgotten, as when the minute that it is kept for before an ask ahead repeats has passed.
    #[cfg(unix)]
    pub(super) fn minute_passed(&self) {
        let _ = std::fs::remove_file(crate::asked::cache_file(&crate::config::data_dir(), None, self.product.name(), &self.root));
    }
}

impl Drop for Ground {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(crate::asked::cache_file(&crate::config::data_dir(), None, self.product.name(), &self.root));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The pane is the agent's own screen, up in the folder, `SCREEN_AGE` after it began, with one line sent into it where it is `touched`.
fn screen_up(ws: &Workspace, pane: PaneId, product: Product, root: &Path, staged: std::time::SystemTime, touched: bool, cx: &mut Context<Workspace>) {
    screen_is_up(ws, pane, product.spec().tui_binary, root, cx);
    ws.panes[&pane].terminal.update(cx, |terminal, _| {
        terminal.began_at(staged - SCREEN_AGE);
        if touched {
            terminal.sent_for_test(Duration::ZERO);
        }
    });
}

/// A window with one tab for each ground, `FIRST` and the numbers after it: the screen of the ground's agent, whose Thread is the stand-in of the ground. A line was sent into
/// each screen.
pub(super) fn open(cx: &mut TestAppContext, grounds: &[&Ground]) -> Scene {
    open_with(cx, grounds, true)
}

/// `open`, where a line was sent into each screen only if it is `touched`: a screen that nothing was sent into is a plain new Thread where nothing is found, and says nothing of it.
fn open_with(cx: &mut TestAppContext, grounds: &[&Ground], touched: bool) -> Scene {
    let made: Vec<(Product, String, PathBuf, std::time::SystemTime)> =
        grounds.iter().map(|ground| (ground.product, ground.line.clone(), ground.root.clone(), ground.staged)).collect();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, (product, line, root, staged)) in made.iter().enumerate() {
            let pane = FIRST + n as PaneId;
            ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: line.clone() });
            tab_of(&mut ws, &[pane], product.name(), window, cx);
            screen_up(&ws, pane, *product, root, *staged, touched, cx);
        }
        // The level of the tools is given by hand: a test reads no real config, and a Thread that a switch opens is given the tools as any Thread is.
        ws.config.chat_tools = Some(crate::config::ChatTools::Panes);
        ws.active = 0;
        ws
    })
}

/// A second window beside the one that `open` made (the lock that one window test holds is that one's), with one tab for `ground`: the agent's own screen `pane`, with a line sent into it. It is
/// what another window of the same app is, the torn-out window of an agent for one, whose panes are not the first window's.
#[cfg(unix)]
pub(super) fn open_beside(cx: &mut TestAppContext, ground: &Ground, pane: PaneId) -> (gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    let (product, line, root, staged) = (ground.product, ground.line.clone(), ground.root.clone(), ground.staged);
    cx.update(|cx| {
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: line });
                tab_of(&mut ws, &[pane], product.name(), window, cx);
                screen_up(&ws, pane, product, &root, staged, true, cx);
                ws.config.chat_tools = Some(crate::config::ChatTools::Panes);
                ws.active = 0;
                ws
            })
        })
        .expect("a second window")
    })
}

/// A press of the switch of `pane`, which has the keyboard: the pane that takes its place, held while its lookup is out.
pub(super) fn press(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> PaneId {
    with(cx, scene.1, &scene.2, |ws, window, cx| {
        let known: Vec<PaneId> = ws.panes.keys().copied().collect();
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.root.contains(pane)) {
            tab.focused = pane;
        }
        ws.switch_form_with(pane, None, false, window, cx);
        ws.panes.keys().copied().find(|id| !known.contains(id)).unwrap_or(pane)
    })
}

/// What a pane is once its lookup is over.
pub(super) struct Ended {
    /// The session that it goes back to.
    pub(super) session: Option<String>,
    /// Whether it says that it began anew.
    pub(super) anew: bool,
    /// Whether the reason is that the agent did not say which conversation the screen was in (and not that it said that it has none).
    pub(super) unanswered: bool,
    /// The line that was typed into it.
    pub(super) command: String,
}

/// What the pane `pane` is once its lookup is over.
pub(super) fn outcome(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Ended {
    with(cx, scene.1, &scene.2, |ws, _, cx| {
        let terminal = ws.panes[&pane].terminal.read(cx);
        Ended {
            session: terminal.session().map(str::to_string),
            anew: terminal.began_anew(),
            unanswered: terminal.was_unanswered(),
            command: command_of(ws, pane, cx),
        }
    })
}

/// His picture: the agent says which conversation the screen was in four seconds after it is asked, which is longer than the three that the window gave it, and
/// the Thread goes back to it. It was a Thread that began anew. The pane is let go at the answer: it is not held to the ceiling that is there for an agent that
/// says nothing.
#[cfg(unix)]
#[gpui_kit::test]
fn a_screen_whose_agent_names_its_conversation_after_four_seconds_goes_back_to_it(cx: &mut TestAppContext) {
    let session = "antigravity-the-screens-own";
    let ground = Ground::new("late", Product::Antigravity, |dir, root| slow_list::answers_late(dir, root, Duration::from_secs(4), &[(session, WRITTEN_AGO)]));
    let scene = open(cx, &[&ground]);
    let began = Instant::now();
    let new = press(cx, &scene, FIRST);
    assert_ne!(new, FIRST, "the press puts a Thread in the place of the screen");
    cx.run_until_parked();
    let took = began.elapsed();
    let ended = outcome(cx, &scene, new);
    assert_eq!(ended.session.as_deref(), Some(session), "the Thread is in the conversation that the screen was in");
    assert!(!ended.anew, "a Thread that found its conversation does not say that it began anew");
    assert!(goes_back_to(&ended.command, session), "the Thread is started to go back to it: {}", ended.command);
    assert!(took < slack_below(Duration::from_secs(12), crate::asked::WITHIN_SWITCH), "the pane is let go at the answer, not held to the ceiling: {took:?}");
}

/// An agent that ends at once (it cannot sign in) does not hold the pane for the ceiling: the lookup is told by the end of the program (`acp::list::gather` ends
/// on `Ev::Gone`) and the Thread begins anew at that moment.
#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_ends_at_once_does_not_hold_the_pane_for_the_ceiling(cx: &mut TestAppContext) {
    let ground = Ground::new("dies", Product::Antigravity, |dir, _| slow_list::ends_at_once(dir, 1));
    let scene = open(cx, &[&ground]);
    let began = Instant::now();
    let new = press(cx, &scene, FIRST);
    cx.run_until_parked();
    let took = began.elapsed();
    let ended = outcome(cx, &scene, new);
    assert_eq!(ended.session, None, "an agent that ended names no conversation");
    assert!(ended.anew, "the Thread that found nothing says that it began anew");
    assert!(ended.unanswered, "an agent that ended before it said did not say which conversation the screen was in");
    assert!(!ended.command.contains("--resume"), "and it is not started to go back to anything: {}", ended.command);
    assert!(took < slack_below(Duration::from_secs(8), crate::asked::WITHIN_SWITCH), "the end of the agent ends the wait, the ceiling is for an agent that says nothing: {took:?}");
}

/// An agent that never says which conversation the screen was in is waited for to the ceiling and no longer, and the Thread begins anew. The ceiling is the test's
/// own here (`ceiling_for_test`): the one of the app is twenty seconds.
#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_never_answers_is_waited_for_to_the_ceiling_and_no_longer(cx: &mut TestAppContext) {
    let ceiling = Duration::from_secs(2);
    let _ceiling = ceiling_for_test(ceiling);
    let ground = Ground::new("silent", Product::Antigravity, |dir, _| slow_list::never_answers(dir));
    let scene = open(cx, &[&ground]);
    let began = Instant::now();
    let new = press(cx, &scene, FIRST);
    cx.run_until_parked();
    let took = began.elapsed();
    let ended = outcome(cx, &scene, new);
    assert_eq!(ended.session, None, "an agent that said nothing names no conversation");
    assert!(ended.anew, "the Thread that found nothing says that it began anew");
    assert!(ended.unanswered, "and the reason is that the agent did not say, which the line of the Thread tells");
    assert!(took >= ceiling, "the agent is given the whole ceiling: {took:?}");
    // The stand-in would sit in its `sleep 600` for ten minutes: the wait that ends within this is the ceiling's, and the agent is ended after it.
    assert!(took < slack_below(Duration::from_secs(30), Duration::from_secs(600)), "the wait ends at the ceiling: {took:?}");
}

/// An agent that answers, but after the ceiling, is one that did not say in time: the Thread begins anew and says that, and it was not told to go back to what the agent would
/// have named a moment later. The agent is ended at the ceiling (`acp::list::gather`), so its late answer is read by nobody.
#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_answers_after_the_ceiling_is_one_that_did_not_say_in_time(cx: &mut TestAppContext) {
    let ceiling = Duration::from_secs(1);
    let _ceiling = ceiling_for_test(ceiling);
    let ground = Ground::new("too-late", Product::Antigravity, |dir, root| slow_list::answers_late(dir, root, Duration::from_secs(8), &[("antigravity-too-late", WRITTEN_AGO)]));
    let scene = open(cx, &[&ground]);
    let new = press(cx, &scene, FIRST);
    cx.run_until_parked();
    let ended = outcome(cx, &scene, new);
    assert_eq!(ended.session, None, "what the agent would say after the ceiling is not waited for");
    assert!(ended.anew, "the Thread begins anew");
    assert!(ended.unanswered, "and the reason it gives is that the agent did not say in time");
}

/// An agent that answers at once that the folder has no conversation of the screen's is one that has none: the Thread begins anew in the words it always had, and the agent is
/// not blamed for a silence that was not there.
#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_says_it_has_none_is_not_one_that_did_not_say(cx: &mut TestAppContext) {
    let ground = Ground::new("none", Product::Antigravity, |dir, root| slow_list::answers_late(dir, root, Duration::ZERO, &[]));
    let scene = open(cx, &[&ground]);
    let new = press(cx, &scene, FIRST);
    cx.run_until_parked();
    let ended = outcome(cx, &scene, new);
    assert_eq!(ended.session, None, "an agent that lists nothing names no conversation");
    assert!(ended.anew, "the Thread begins anew");
    assert!(!ended.unanswered, "the agent answered, and its answer was that it has none: the Thread does not say that it did not answer");
}

/// The pane that is held while the agent is asked is drawn, and says that it looks (`Terminal::finds_the_conversation`): an empty pane for as long as ten seconds looks like a
/// window that has frozen. The line is there while the wait goes on and gone at the answer.
#[cfg(unix)]
#[gpui_kit::test]
fn the_pane_that_waits_for_the_agent_says_that_it_looks_and_stops_saying_it_at_the_answer(cx: &mut TestAppContext) {
    let session = "antigravity-seen-while-asked";
    let ground = Ground::new("looks", Product::Antigravity, |dir, root| slow_list::answers_late(dir, root, Duration::from_secs(1), &[(session, WRITTEN_AGO)]));
    let scene = open(cx, &[&ground]);
    let new = press(cx, &scene, FIRST);
    let held = with(cx, scene.1, &scene.2, |ws, _, cx| ws.panes[&new].terminal.read(cx).finding_the_conversation());
    assert!(held, "the pane is held while the agent is asked, and it knows that this is what it waits for");
    let seen = spots(cx, scene.1, "chat-state-");
    assert!(seen.contains_key("chat-state-finding"), "the held pane says that it looks for the conversation: {:?}", seen.keys().collect::<Vec<_>>());
    cx.run_until_parked();
    let seen = spots(cx, scene.1, "chat-state-");
    assert!(!seen.contains_key("chat-state-finding"), "the line is gone at the answer: {:?}", seen.keys().collect::<Vec<_>>());
    assert_eq!(outcome(cx, &scene, new).session.as_deref(), Some(session), "and the Thread is in the conversation that was named");
}

/// A screen that nothing was sent into is asked too (its conversation may be one that the agent lists since the screen began), and its pane draws the start that every new Thread
/// shows, not a line of its own besides it.
#[cfg(unix)]
#[gpui_kit::test]
fn a_screen_that_nothing_was_sent_into_is_asked_too_and_its_pane_is_not_told_twice(cx: &mut TestAppContext) {
    let session = "antigravity-of-a-quiet-screen";
    let ground = Ground::new("quiet", Product::Antigravity, |dir, root| slow_list::answers_late(dir, root, Duration::from_secs(1), &[(session, WRITTEN_AGO)]));
    let scene = open_with(cx, &[&ground], false);
    let new = press(cx, &scene, FIRST);
    let seen = spots(cx, scene.1, "chat-state-");
    assert!(!seen.contains_key("chat-state-finding"), "a plain new Thread shows its start and no second line: {:?}", seen.keys().collect::<Vec<_>>());
    cx.run_until_parked();
    let ended = outcome(cx, &scene, new);
    assert_eq!(ended.session.as_deref(), Some(session), "the screen that nothing was sent into goes back to the conversation that the agent names for it");
    assert!(!ended.anew, "and it does not say that it began anew");
}
