//! The window set at the workspace layer, walked by seed (`agent_window.rs`). The cases of `agent_window_move_tests.rs`, `agent_window_sign_in_tests.rs` and `agent_window_holder_tests.rs`
//! each pin one road through the windows; this walks many, in an order nobody wrote: the first window has three or five tabs, a stand-in program stands for each Thread, and each step takes
//! an agent out into a window of its own (by the line of the menu, or a tab torn out at the pointer), gives it back (by the red button or by the key), asks for a window for an agent that has
//! one, closes a pane from somewhere else, signs in at a terminal, or types in a field. Nothing is spawned: the windows are stand-ins over a session of the test that keeps no pane.
//!
//! After every step four rules are read from the windows themselves, and not from what the step meant to do:
//! 1. one holder: a pane is held by one window, the one that its agent is in, and found from every window by its session; a pane that was closed is held by none, and no window holds a
//!    pane that nobody asked for;
//! 2. the same program: the program of a pane is the one it had, it has not ended, and a turn that was at work is at work;
//! 3. the words survive: the words in the field of a Thread and the screen of its sign-in are what they were left as, whichever window the Thread is in;
//! 4. nobody is moved: the tabs of the first window are the panes that are here, in the order they stood in, and the tab in front is the one that was in front unless the step was about
//!    it (the agent that left it, the agent that came back to it).
//!
//! The seeds are fixed, so a run walks the same walks, and a break prints its seed, its tabs and the walk shrunk to the steps that still break it (as `acp/tests/window_set_model.rs`
//! shrinks the engine's): paste that case into `walk` to look at it alone.

use super::agent_window_move_tests::{a_session, give_a_thread, move_it, press_the_red_button, tab_panes};
use super::agent_window_tests::{a_first_window, draw, give_a_tab};
use super::*;
use crate::actions::CloseWindow;
use crate::chat::Event;
use crate::testkit::mutate::Rng;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, EntityId, TestAppContext};
use std::collections::BTreeMap;

/// The pane that never leaves the first window, so that the window is never left with no tab (a window with none is the shell's to close).
const ANCHOR: PaneId = 1;

/// How many steps a walk has, and how many walks one run makes.
const STEPS: usize = 14;
const WALKS: u64 = 16;

/// What a person types: a line, two lines, accents and Japanese, one letter, and nothing (the field emptied).
const TEXTS: [&str; 5] = ["half a thought", "two lines\nof words", "naïve café, 日本語", "x", ""];

#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    RedButton,
    Key,
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// `Move to window` on a Thread of the first window.
    TakeOut(PaneId),
    /// A tab torn out of the bar at the pointer: any pane, a shell too.
    TearOut(PaneId),
    /// A second ask for a window for a pane that has one, from the first window and from the window itself: it brings the window forward and makes no other.
    AskAgain(PaneId),
    /// The window of an agent is closed.
    Back(PaneId, How),
    /// The pane was closed from somewhere else (the command line), wherever it is.
    Closed(PaneId),
    /// The program of a Thread says that its agent's sign-in goes on at the terminal (`true`), or is over.
    SignIn(PaneId, bool),
    /// The field of a Thread is given words, as typing leaves them.
    Typed(PaneId, &'static str),
}

/// What the walk expects, step by step: where each pane is, what was said to it and what is open. It is made of the steps alone, so it can run ahead of the windows to choose the steps that mean something.
#[derive(Clone, Debug)]
struct Model {
    /// The panes as they stood in the first window's tabs, one pane to a tab.
    home: Vec<PaneId>,
    threads: Vec<PaneId>,
    /// The panes in windows of their own, in the order they went out.
    out: Vec<PaneId>,
    gone: Vec<PaneId>,
    drafts: BTreeMap<PaneId, &'static str>,
    signing: Vec<PaneId>,
    working: Option<PaneId>,
}

impl Model {
    fn new(five: bool, working: Option<PaneId>) -> Model {
        let (home, threads) = if five { (vec![1, 2, 3, 4, 5], vec![2, 4]) } else { (vec![1, 2, 3], vec![2]) };
        Model { home, threads, out: Vec::new(), gone: Vec::new(), drafts: BTreeMap::new(), signing: Vec::new(), working }
    }

    fn living(&self) -> Vec<PaneId> {
        self.home.iter().copied().filter(|pane| !self.gone.contains(pane)).collect()
    }

    /// The panes that have a tab in the first window.
    fn here(&self) -> Vec<PaneId> {
        self.living().into_iter().filter(|pane| !self.out.contains(pane)).collect()
    }

    fn living_threads(&self) -> Vec<PaneId> {
        self.living().into_iter().filter(|pane| self.threads.contains(pane)).collect()
    }

    /// Whether a step means something now: a pane that is out cannot be taken out, an agent that is here cannot be given back.
    fn means_something(&self, step: &Step) -> bool {
        match step {
            Step::TakeOut(pane) => *pane != ANCHOR && self.threads.contains(pane) && self.here().contains(pane),
            Step::TearOut(pane) => *pane != ANCHOR && self.here().contains(pane),
            Step::AskAgain(pane) | Step::Back(pane, _) => self.out.contains(pane),
            Step::Closed(pane) | Step::SignIn(pane, _) | Step::Typed(pane, _) => self.living_threads().contains(pane),
        }
    }

    /// The model after the step, and whether the step meant something (when it did not, the model is as it was).
    fn apply(&mut self, step: &Step) -> bool {
        if !self.means_something(step) {
            return false;
        }
        match *step {
            Step::TakeOut(pane) | Step::TearOut(pane) => self.out.push(pane),
            Step::AskAgain(_) => {}
            Step::Back(pane, _) => self.out.retain(|out| *out != pane),
            Step::Closed(pane) => {
                self.gone.push(pane);
                self.out.retain(|out| *out != pane);
                self.drafts.remove(&pane);
                self.signing.retain(|signing| *signing != pane);
                if self.working == Some(pane) {
                    self.working = None;
                }
            }
            Step::SignIn(pane, on) => {
                self.signing.retain(|signing| *signing != pane);
                if on {
                    self.signing.push(pane);
                }
            }
            Step::Typed(pane, text) => {
                self.drafts.insert(pane, text);
            }
        }
        true
    }
}

/// One walk: the tabs the first window has (five when `five`, else three), the Thread whose turn is at work, and the steps.
#[derive(Clone, Debug)]
struct Case {
    seed: u64,
    five: bool,
    working: Option<PaneId>,
    steps: Vec<Step>,
}

impl Case {
    fn of_seed(seed: u64) -> Case {
        let mut rng = Rng::new(seed);
        let five = rng.below(2) == 0;
        let working = match rng.below(3) {
            0 => None,
            1 => Some(2),
            _ if five => Some(4),
            _ => None,
        };
        let mut model = Model::new(five, working);
        let mut steps = Vec::new();
        let mut tries = 0;
        while steps.len() < STEPS && tries < 400 {
            tries += 1;
            let step = propose(&mut rng, &model);
            if model.apply(&step) {
                steps.push(step);
            }
        }
        Case { seed, five, working, steps }
    }
}

/// A step that may or may not mean something now: the kind by chance, the pane among those that the kind is for.
fn propose(rng: &mut Rng, model: &Model) -> Step {
    let from = |rng: &mut Rng, panes: Vec<PaneId>| if panes.is_empty() { ANCHOR } else { panes[rng.below(panes.len())] };
    match rng.below(100) {
        0..=24 => Step::TakeOut(from(rng, model.here().into_iter().filter(|pane| model.threads.contains(pane)).collect())),
        25..=34 => Step::TearOut(from(rng, model.here())),
        35..=42 => Step::AskAgain(from(rng, model.out.clone())),
        43..=57 => Step::Back(from(rng, model.out.clone()), How::RedButton),
        58..=64 => Step::Back(from(rng, model.out.clone()), How::Key),
        65..=71 => Step::Closed(from(rng, model.living_threads())),
        72..=83 => Step::SignIn(from(rng, model.living_threads()), rng.below(3) != 0),
        _ => Step::Typed(from(rng, model.living_threads()), TEXTS[rng.below(TEXTS.len())]),
    }
}

/// A window of an agent that is out.
struct Open {
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
}

/// What a program was when the walk began: the program itself, and whether it had ended or exited.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Program {
    id: EntityId,
    exited: bool,
    ended: bool,
}

/// The windows of a walk.
struct World {
    handle: AnyWindowHandle,
    first: Entity<Workspace>,
    agents: BTreeMap<PaneId, Open>,
    programs: BTreeMap<PaneId, Program>,
    /// How many windows the test had open before the first window of the walk.
    base: usize,
}

/// What the first window showed before a step.
struct Before {
    front: Option<u64>,
    front_pane: Option<PaneId>,
}

fn session_of(pane: PaneId) -> &'static str {
    match pane {
        2 => "session-two",
        4 => "session-four",
        _ => "no-session",
    }
}

/// The first window of a case: three tabs (a screen, a Thread, a screen) or five (a screen, a Thread, a screen, a Thread, a screen), the Thread's tab in front.
fn a_world(cx: &mut TestAppContext, case: &Case) -> (crate::probe::WindowGuard, World) {
    let base = cx.update(|cx| cx.windows().len());
    let (guard, handle, first) = a_first_window(cx);
    let told = |pane: PaneId| {
        let mut told = a_session(session_of(pane));
        if case.working == Some(pane) {
            told.extend([Event::Started, Event::Working { doing: Some("thinking".into()), secs: 3 }]);
        }
        told
    };
    give_a_tab(cx, handle, &first, 1);
    give_a_thread(cx, handle, &first, 2, told(2));
    give_a_tab(cx, handle, &first, 3);
    if case.five {
        give_a_thread(cx, handle, &first, 4, told(4));
        give_a_tab(cx, handle, &first, 5);
    }
    cx.update(|cx| first.update(cx, |ws, _| ws.active = 1));
    let programs: BTreeMap<PaneId, Program> = cx.update(|cx| {
        let ws = first.read(cx);
        ws.panes
            .iter()
            .map(|(pane, entry)| {
                let terminal = entry.terminal.clone();
                let read = terminal.read(cx);
                (*pane, Program { id: terminal.entity_id(), exited: read.exited.is_some(), ended: read.ended().is_some() })
            })
            .collect()
    });
    (guard, World { handle, first, agents: BTreeMap::new(), programs, base })
}

/// The window and the workspace that the model says hold the pane.
fn holder<'a>(world: &'a World, model: &Model, pane: PaneId) -> (AnyWindowHandle, &'a Entity<Workspace>) {
    match world.agents.get(&pane).filter(|_| model.out.contains(&pane)) {
        Some(open) => (open.handle, &open.workspace),
        None => (world.handle, &world.first),
    }
}

/// The seat of an agent that is out, as the first window keeps it.
fn seat(cx: &mut TestAppContext, first: &Entity<Workspace>, pane: PaneId) -> Option<Open> {
    cx.update(|cx| first.read(cx).moved.iter().find(|seat| seat.pane == pane).and_then(|seat| Some(Open { handle: seat.window, workspace: seat.workspace.upgrade()? })))
}

fn is_open(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    cx.update_window(handle, |_, _, _| ()).is_ok()
}

/// What the first window has in front: the tab, and the pane in it.
fn front_of(cx: &mut TestAppContext, world: &World) -> Before {
    cx.update(|cx| {
        let first = world.first.read(cx);
        let tab = first.tabs.get(first.active);
        Before { front: tab.map(|tab| tab.id), front_pane: tab.map(|tab| tab.focused) }
    })
}

/// Does the step in the windows. Where the app does not do what the step asks, the words say so.
fn act(cx: &mut TestAppContext, world: &mut World, model: &Model, step: &Step) -> Result<(), String> {
    match *step {
        Step::TakeOut(pane) | Step::TearOut(pane) => {
            let torn = matches!(step, Step::TearOut(_));
            let moved = if torn {
                let at = gpui_kit::point(gpui_kit::px(140.0), gpui_kit::px(90.0));
                let moved = world.handle.update(cx, |_, window, cx| world.first.update(cx, |ws, cx| ws.move_pane_to_window_at(pane, Some(at), window, cx)));
                cx.run_until_parked();
                moved.map_err(|_| "the first window is not open".to_string())?
            } else {
                move_it(cx, world.handle, &world.first, pane)
            };
            if !moved {
                return Err(format!("the first window holds pane {pane} and did not take it out"));
            }
            let Some(open) = seat(cx, &world.first, pane) else { return Err(format!("pane {pane} is out and the first window keeps no seat for it")) };
            world.agents.insert(pane, open);
        }
        Step::AskAgain(pane) => {
            if !move_it(cx, world.handle, &world.first, pane) {
                return Err(format!("the first window, asked again for a window for pane {pane}, said that it has none"));
            }
            let open = &world.agents[&pane];
            let own = open.handle.update(cx, |_, window, cx| open.workspace.update(cx, |ws, cx| ws.move_pane_to_window(pane, window, cx)));
            cx.run_until_parked();
            if !own.map_err(|_| format!("the window of pane {pane} is not open"))? {
                return Err(format!("the window of pane {pane}, asked for a window for it, said that it has none"));
            }
        }
        Step::Back(pane, how) => {
            let open = world.agents.remove(&pane).ok_or_else(|| format!("the walk has no window for pane {pane}"))?;
            if !is_open(cx, open.handle) {
                return Err(format!("the window of pane {pane} is gone while the model has the agent out"));
            }
            match how {
                How::RedButton => press_the_red_button(cx, open.handle),
                How::Key => {
                    draw(cx, open.handle);
                    cx.dispatch_action(open.handle, CloseWindow);
                    cx.run_until_parked();
                }
            }
            if is_open(cx, open.handle) {
                return Err(format!("the window of pane {pane} is still open after it was closed by the {how:?}"));
            }
        }
        Step::Closed(pane) => {
            let said = world.handle.update(cx, |_, window, cx| world.first.update(cx, |ws, cx| ws.on_news(News::Gone(pane), window, cx)));
            cx.run_until_parked();
            said.map_err(|_| "the first window is not open".to_string())?;
            if let Some(open) = world.agents.remove(&pane) {
                if is_open(cx, open.handle) {
                    return Err(format!("the window of pane {pane} is still open after its agent was closed from somewhere else"));
                }
            }
        }
        Step::SignIn(pane, on) => {
            let (_, workspace) = holder(world, model, pane);
            cx.update(|cx| {
                if let Some(entry) = workspace.read(cx).panes.get(&pane) {
                    entry.terminal.clone().update(cx, |terminal, cx| terminal.hears(&[Event::Login { on }], cx));
                }
            });
            cx.run_until_parked();
        }
        Step::Typed(pane, text) => {
            let (handle, workspace) = holder(world, model, pane);
            let workspace = workspace.clone();
            let typed = cx.update_window(handle, |_, window, cx| {
                let Some(chat) = workspace.read(cx).panes.get(&pane).and_then(|entry| entry.chat.clone()) else { return false };
                chat.update(cx, |chat, cx| chat.composer.update(cx, |input, cx| input.set_value(text, window, cx)));
                true
            });
            cx.run_until_parked();
            if !typed.unwrap_or(false) {
                return Err(format!("the window that should hold pane {pane} has no Thread of it to type in"));
            }
        }
    }
    Ok(())
}

/// Two frames of every window that should be open.
fn draw_all(cx: &mut TestAppContext, world: &World) -> Result<(), String> {
    let mut windows = vec![("the first window".to_string(), world.handle)];
    windows.extend(world.agents.iter().map(|(pane, open)| (format!("the window of pane {pane}"), open.handle)));
    for (name, handle) in windows {
        for _ in 0..2 {
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).map_err(|_| format!("{name} is not open"))?;
        }
    }
    Ok(())
}

/// The four rules, read from the windows after `step`.
fn rules(cx: &mut TestAppContext, world: &World, model: &Model, before: &Before, step: &Step) -> Result<(), String> {
    let mut windows: Vec<(String, Entity<Workspace>)> = vec![("the first window".to_string(), world.first.clone())];
    windows.extend(world.agents.iter().map(|(pane, open)| (format!("the window of pane {pane}"), open.workspace.clone())));

    // 1. One holder.
    let count = cx.update(|cx| cx.windows().len());
    if count != world.base + 1 + model.out.len() {
        return Err(format!("rule 1 (one holder): {} windows are open and {} agents are out, so there should be {}", count - world.base, model.out.len(), 1 + model.out.len()));
    }
    let seats: Vec<PaneId> = cx.update(|cx| {
        let mut seats: Vec<PaneId> = world.first.read(cx).moved.iter().map(|seat| seat.pane).collect();
        seats.sort_unstable();
        seats
    });
    let mut out = model.out.clone();
    out.sort_unstable();
    if seats != out {
        return Err(format!("rule 1 (one holder): the first window keeps seats for {seats:?} and the agents that are out are {out:?}"));
    }
    for pane in model.living() {
        let held: Vec<&str> = windows
            .iter()
            .filter(|(_, workspace)| cx.update(|cx| workspace.read(cx).panes.contains_key(&pane)))
            .map(|(name, _)| name.as_str())
            .collect();
        let (_, want) = holder(world, model, pane);
        let want = windows.iter().find(|(_, workspace)| workspace == want).map(|(name, _)| name.as_str()).unwrap_or("?");
        if held != [want] {
            return Err(format!("rule 1 (one holder): pane {pane} is held by {held:?} and should be held by {want} alone"));
        }
    }
    for pane in &model.gone {
        if let Some((name, _)) = windows.iter().find(|(_, workspace)| cx.update(|cx| workspace.read(cx).panes.contains_key(pane))) {
            return Err(format!("rule 1 (one holder): pane {pane} was closed and {name} holds it still"));
        }
    }
    for (name, workspace) in &windows {
        let mut panes: Vec<PaneId> = cx.update(|cx| workspace.read(cx).panes.keys().copied().collect());
        panes.sort_unstable();
        if let Some(stranger) = panes.iter().find(|pane| !model.living().contains(pane)) {
            return Err(format!("rule 1 (one holder): {name} holds pane {stranger}, which nobody asked for"));
        }
    }
    for pane in model.threads.iter().copied() {
        let alive = model.living().contains(&pane);
        for (name, workspace) in &windows {
            let found = cx.update(|cx| workspace.read(cx).holder_of_session(PaneId::MAX, session_of(pane), cx)).map(|found| found.pane);
            let want = alive.then_some(pane);
            if found != want {
                return Err(format!("rule 1 (one holder): {name} looks for the session of pane {pane} and finds {found:?}, and {want:?} holds it"));
            }
        }
    }

    // 2. The same program.
    for pane in model.living() {
        let (_, workspace) = holder(world, model, pane);
        let now = cx.update(|cx| {
            let entry = workspace.read(cx).panes.get(&pane)?;
            let terminal = entry.terminal.clone();
            let read = terminal.read(cx);
            Some(Program { id: terminal.entity_id(), exited: read.exited.is_some(), ended: read.ended().is_some() })
        });
        if now != world.programs.get(&pane).copied() {
            return Err(format!("rule 2 (the same program): the program of pane {pane} was {:?} and is {now:?}", world.programs.get(&pane)));
        }
    }
    for pane in model.living_threads() {
        let (_, workspace) = holder(world, model, pane);
        let working = cx.update(|cx| workspace.read(cx).panes.get(&pane).is_some_and(|entry| entry.terminal.read(cx).chat().is_some_and(|log| log.working.is_some())));
        if working != (model.working == Some(pane)) {
            return Err(format!("rule 2 (the same program): the turn of pane {pane} is {} and was {}", if working { "at work" } else { "not at work" }, if model.working == Some(pane) { "at work" } else { "not at work" }));
        }
    }

    // 3. The words survive.
    for pane in model.living_threads() {
        let (_, workspace) = holder(world, model, pane);
        let field = cx.update(|cx| workspace.read(cx).panes.get(&pane).and_then(|entry| entry.chat.clone()).map(|chat| chat.read(cx).draft(cx)));
        let want = model.drafts.get(&pane).copied().unwrap_or("");
        if field.as_deref() != Some(want) {
            return Err(format!("rule 3 (the words survive): the field of pane {pane} has {field:?} and was left with {want:?}"));
        }
        let (shown, signing) = cx.update(|cx| {
            let entry = &workspace.read(cx).panes[&pane];
            (entry.chat_shown, entry.terminal.read(cx).signing_in())
        });
        let want = model.signing.contains(&pane);
        if (shown, signing) != (!want, want) {
            return Err(format!("rule 3 (the words survive): pane {pane} shows the {} and is {}signing in, and its sign-in is {}", if shown { "conversation" } else { "screen" }, if signing { "" } else { "not " }, if want { "on" } else { "over" }));
        }
    }

    // 4. Nobody is moved.
    let order = tab_panes(cx, &world.first);
    let here: Vec<Vec<PaneId>> = model.here().into_iter().map(|pane| vec![pane]).collect();
    if order != here {
        return Err(format!("rule 4 (nobody is moved): the tabs of the first window are {order:?} and the panes that are here, in the order they stood in, are {here:?}"));
    }
    let after = front_of(cx, world);
    let leaves = cx.update(|cx| {
        let first = world.first.read(cx);
        first.tabs.get(first.active).map(|tab| tab.root.leaves())
    });
    let Some(leaves) = leaves else { return Err("rule 4 (nobody is moved): no tab of the first window is in front".to_string()) };
    if !after.front_pane.is_some_and(|focused| leaves.contains(&focused)) {
        return Err(format!("rule 4 (nobody is moved): the pane in focus in the tab in front is not one of its panes {leaves:?}"));
    }
    match step {
        Step::Back(pane, _) if leaves != vec![*pane] => {
            return Err(format!("rule 4 (nobody is moved): pane {pane} came back and the tab in front is {leaves:?}"));
        }
        Step::TakeOut(pane) | Step::TearOut(pane) | Step::Closed(pane) if before.front_pane == Some(*pane) => {}
        Step::Back(..) => {}
        _ if after.front != before.front => {
            return Err(format!("rule 4 (nobody is moved): the tab in front was {:?} and is {:?}, and the step was not about it", before.front, after.front));
        }
        _ => {}
    }
    Ok(())
}

/// Closes what a walk opened: every agent is given back, then the first window goes.
fn close_all(cx: &mut TestAppContext, world: &mut World) {
    let out: Vec<PaneId> = world.agents.keys().copied().collect();
    for pane in out {
        if let Some(open) = world.agents.remove(&pane) {
            if is_open(cx, open.handle) {
                press_the_red_button(cx, open.handle);
            }
        }
    }
    let _ = cx.update_window(world.handle, |_, window, _| window.remove_window());
    cx.run_until_parked();
}

/// One walk in a world of its own. The first break is told with the step it came after.
fn walk(cx: &mut TestAppContext, case: &Case) -> Result<(), String> {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("window-set-walk");
    let (_guard, mut world) = a_world(cx, case);
    let mut model = Model::new(case.five, case.working);
    let mut outcome = Ok(());
    for (at, step) in case.steps.iter().enumerate() {
        let mut next = model.clone();
        // A step that means nothing after the steps that were taken out of a shrunk walk is left out.
        if !next.apply(step) {
            continue;
        }
        let before = front_of(cx, &world);
        let done = act(cx, &mut world, &model, step).and_then(|()| {
            model = next;
            draw_all(cx, &world)?;
            rules(cx, &world, &model, &before, step)
        });
        if let Err(words) = done {
            outcome = Err(format!("after step {at}, {step:?}: {words}"));
            break;
        }
    }
    close_all(cx, &mut world);
    outcome
}

/// The walk with steps taken out while it still breaks: the shortest walk of the steps that are left, which is what is looked at.
fn shrunk(cx: &mut TestAppContext, case: &Case) -> (Case, String) {
    let mut small = case.clone();
    let mut why = walk(cx, &small).expect_err("the walk breaks");
    loop {
        let mut shorter = false;
        for at in 0..small.steps.len() {
            let mut fewer = small.clone();
            fewer.steps.remove(at);
            if let Err(words) = walk(cx, &fewer) {
                small = fewer;
                why = words;
                shorter = true;
                break;
            }
        }
        if !shorter {
            return (small, why);
        }
    }
}

#[gpui_kit::test]
fn the_window_set_walked_by_seed_keeps_its_four_rules_after_every_step(cx: &mut TestAppContext) {
    for walk_of in 0..WALKS {
        let case = Case::of_seed(0x57_0000 + walk_of);
        // Printed before it runs, so that a failure that is a panic and not a broken rule has the case that made it.
        eprintln!("walk of seed {:#x}: {} tabs, turn at work: {:?}, steps: {:?}", case.seed, if case.five { 5 } else { 3 }, case.working, case.steps);
        if walk(cx, &case).is_err() {
            let (small, why) = shrunk(cx, &case);
            let steps: Vec<String> = small.steps.iter().enumerate().map(|(at, step)| format!("  {at}. {step:?}")).collect();
            panic!(
                "the window set broke a rule.\nseed {:#x}, {} tabs, turn at work: {:?}, shrunk from {} steps to {}:\n{}\n{why}",
                case.seed,
                if case.five { 5 } else { 3 },
                case.working,
                case.steps.len(),
                small.steps.len(),
                steps.join("\n"),
            );
        }
    }
}

#[test]
fn a_walk_is_made_of_steps_that_mean_something_and_is_the_same_for_the_same_seed() {
    let (one, two) = (Case::of_seed(0x57_0003), Case::of_seed(0x57_0003));
    assert_eq!(one.steps, two.steps, "the seed is the walk");
    for walk_of in 0..WALKS {
        let case = Case::of_seed(0x57_0000 + walk_of);
        assert!(case.steps.len() >= STEPS / 2, "a walk has steps: {case:?}");
        let mut model = Model::new(case.five, case.working);
        for step in &case.steps {
            assert!(model.apply(step), "every step of a walk means something where it stands: {step:?} in {case:?}");
        }
        assert!(case.steps.iter().any(|step| matches!(step, Step::TakeOut(_) | Step::TearOut(_))), "an agent is taken out in every walk: {case:?}");
    }
}
