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
use super::popover_kit::window;
use super::switch_unwritten_tests::{Scene, command_of, folder, goes_back_to, screen_is_up, with};
use super::*;
use crate::sessions::Product;
use crate::testkit::{slack_below, slow_list};
use gpui_kit::TestAppContext;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The number of the first screen of a case; the next one is the next number.
const FIRST: PaneId = 40;

/// How long a screen has been up when its person presses the switch, and how long ago the agent says it wrote the conversation of the screen: after
/// the screen began (the lookup takes what the agent wrote since then), and not at this very moment.
const SCREEN_AGE: Duration = Duration::from_secs(20);
const WRITTEN_AGO: u64 = 10;

/// What a case stands on: its own folder with the project in it, and the agent that stands in for the product's own.
struct Ground {
    product: Product,
    dir: PathBuf,
    root: PathBuf,
    /// The line that starts a Thread of the product: the stand-in is the program after the `--`.
    line: String,
    /// dsh has its screen only where the person made the `tui` profile, and its answer is read against its own folder: the home that has it.
    _dsh: Option<crate::vendors::dsh::TestHome>,
}

impl Ground {
    /// A ground for `case` of `product`; `agent` stages the stand-in in the case's folder (its `dir`, and the `root` of the project) and says where it is.
    fn new(case: &str, product: Product, agent: impl FnOnce(&Path, &Path) -> PathBuf) -> Ground {
        // The folder as the system names it (`/private/tmp`, not `/tmp`): the window finds a project again by that name.
        let dir = crate::os_fs::canonical(folder(&format!("slow-{case}-{}", product.key()))).expect("the case's folder");
        let root = dir.join("project");
        let program = agent(&dir, &root);
        let line = format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {}", product.name(), program.display());
        let dsh = (product == Product::Dsh).then(|| {
            let home = crate::vendors::dsh::TestHome::new(case);
            home.make_the_screen();
            home
        });
        Ground { product, dir, root, line, _dsh: dsh }
    }
}

impl Drop for Ground {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(crate::asked::cache_file(&crate::config::data_dir(), None, self.product.name(), &self.root));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The pane is the agent's own screen, up in the folder, with one line sent into it `SCREEN_AGE` after it began.
fn screen_up(ws: &Workspace, pane: PaneId, product: Product, root: &Path, cx: &mut Context<Workspace>) {
    screen_is_up(ws, pane, product.spec().tui_binary, root, cx);
    ws.panes[&pane].terminal.update(cx, |terminal, _| {
        terminal.began_at(std::time::SystemTime::now() - SCREEN_AGE);
        terminal.sent_for_test(Duration::ZERO);
    });
}

/// A window with one tab for each ground, `FIRST` and the numbers after it: the screen of the ground's agent, whose Thread is the stand-in of the ground.
fn open(cx: &mut TestAppContext, grounds: &[&Ground]) -> Scene {
    let made: Vec<(Product, String, PathBuf)> = grounds.iter().map(|ground| (ground.product, ground.line.clone(), ground.root.clone())).collect();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, (product, line, root)) in made.iter().enumerate() {
            let pane = FIRST + n as PaneId;
            ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: line.clone() });
            tab_of(&mut ws, &[pane], product.name(), window, cx);
            screen_up(&ws, pane, *product, root, cx);
        }
        // The level of the tools is given by hand: a test reads no real config, and a Thread that a switch opens is given the tools as any Thread is.
        ws.config.chat_tools = Some(crate::config::ChatTools::Panes);
        ws.active = 0;
        ws
    })
}

/// A press of the switch of `pane`, which has the keyboard: the pane that takes its place, held while its lookup is out.
fn press(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> PaneId {
    with(cx, scene.1, &scene.2, |ws, window, cx| {
        let known: Vec<PaneId> = ws.panes.keys().copied().collect();
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.root.contains(pane)) {
            tab.focused = pane;
        }
        ws.switch_form_with(pane, None, false, window, cx);
        ws.panes.keys().copied().find(|id| !known.contains(id)).unwrap_or(pane)
    })
}

/// What the pane `pane` is once its lookup is over: the session it goes back to, whether it says that it began anew, and the line that was typed into it.
fn outcome(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> (Option<String>, bool, String) {
    with(cx, scene.1, &scene.2, |ws, _, cx| {
        let terminal = ws.panes[&pane].terminal.read(cx);
        (terminal.session().map(str::to_string), terminal.began_anew(), command_of(ws, pane, cx))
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
    let (found, anew, command) = outcome(cx, &scene, new);
    assert_eq!(found.as_deref(), Some(session), "the Thread is in the conversation that the screen was in");
    assert!(!anew, "a Thread that found its conversation does not say that it began anew");
    assert!(goes_back_to(&command, session), "the Thread is started to go back to it: {command}");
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
    let (found, anew, command) = outcome(cx, &scene, new);
    assert_eq!(found, None, "an agent that ended names no conversation");
    assert!(anew, "the Thread that found nothing says that it began anew");
    assert!(!command.contains("--resume"), "and it is not started to go back to anything: {command}");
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
    let (found, anew, _) = outcome(cx, &scene, new);
    assert_eq!(found, None, "an agent that said nothing names no conversation");
    assert!(anew, "the Thread that found nothing says that it began anew");
    assert!(took >= ceiling, "the agent is given the whole ceiling: {took:?}");
    // The stand-in would sit in its `sleep 600` for ten minutes: the wait that ends within this is the ceiling's, and the agent is ended after it.
    assert!(took < slack_below(Duration::from_secs(30), Duration::from_secs(600)), "the wait ends at the ceiling: {took:?}");
}
