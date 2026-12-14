//! The rule of the warm adapter as data (`warm::plan`): what starts one, what does not, what is held for the Thread opened last, and one test for each reason to let
//! one go. The rule reads no clock and no window, so every test says the time as a number and nothing waits.
use super::warm::*;
use crate::memory::pressure::Pressure;
use crate::sessions::Product;
use std::path::{Path, PathBuf};
use std::time::Duration;

const CLAUDE: Product = Product::Claude;
const OPENCODE: Product = Product::OpenCode;
const CURSOR: Product = Product::Cursor;
const HERMES: Product = Product::Hermes;
const CODEX: Product = Product::Codex;
const OMP: Product = Product::Omp;

fn secs(count: u64) -> Duration {
    Duration::from_secs(count)
}

fn folder() -> PathBuf {
    PathBuf::from("/work/app")
}

/// The cards as the first commit of this change leaves them for the tests of the rule: a time for Claude Code, OpenCode, Cursor Agent and (so that a third and a fourth agent can be
/// told apart from the limit) Codex, none for omp.
fn card(product: Product) -> Option<Duration> {
    if product == CLAUDE {
        Some(Duration::from_millis(530))
    } else if product == OPENCODE {
        Some(Duration::from_millis(2500))
    } else if product == CURSOR {
        Some(Duration::from_millis(1310))
    } else if product == CODEX {
        Some(Duration::from_millis(900))
    } else {
        None
    }
}

fn screen(product: Product, quiet: u64) -> Pane {
    Pane { product, folder: folder(), shows: Shows::Screen { quiet: secs(quiet) }, focused: false }
}

fn thread(product: Product) -> Pane {
    Pane { product, folder: folder(), shows: Shows::Thread, focused: false }
}

fn held(product: Product, state: State) -> Held {
    // Started a moment before the time the scenes are looked at (`Scene::at(500)`), so that one that is still starting is well within its time.
    Held { product, folder: folder(), began: secs(495), state, stamp: 7, alive: true, for_last: false }
}

/// An adapter that was started for the next Thread of the agent used last, and not for a screen.
fn held_for_last(product: Product, state: State) -> Held {
    Held { for_last: true, ..held(product, state) }
}

/// The Thread opened last: this agent, in the usual folder, at this second of the clock.
fn opened(product: Product, at: u64) -> Option<Last> {
    Some(Last { product, folder: folder(), at: secs(at) })
}

fn ready_since(at: u64) -> State {
    State::Ready { since: secs(at) }
}

/// What the rule says for a world: the panes, what is held, the time, and the rest as a window in front with the setting on and every stamp as it was.
struct Scene {
    now: u64,
    on: bool,
    front: Front,
    panes: Vec<Pane>,
    held: Vec<Held>,
    stamp: u64,
    cool: Vec<(Product, Duration)>,
    last: Option<Last>,
    machine: Machine,
}

impl Scene {
    fn at(now: u64) -> Scene {
        Scene { now, on: true, front: Front::Here, panes: Vec::new(), held: Vec::new(), stamp: 7, cool: Vec::new(), last: None, machine: Machine::default() }
    }

    fn plan(&self) -> Vec<Action> {
        self.plan_by(&card)
    }

    /// The same, with the times that `card` gives in place of the table above: `app_card` is what the window asks, the cards of the agents themselves.
    fn plan_by(&self, card: &dyn Fn(Product) -> Option<Duration>) -> Vec<Action> {
        let stamp = self.stamp;
        let stamp_now = move |_: Product, _: &Path| stamp;
        let world = World {
            now: secs(self.now),
            on: self.on,
            front: self.front,
            panes: &self.panes,
            held: &self.held,
            card,
            on_screen: &|_| false,
            stamp_now: &stamp_now,
            cool_until: &self.cool,
            last: self.last.as_ref(),
            // The first Thread of a window is `warm_first_tests`'s: none of these scenes has one.
            first: None,
            machine: self.machine,
        };
        plan(&world)
    }
}

/// The start of an adapter for a quiet screen, in the usual folder.
fn start(product: Product) -> Action {
    Action::Start { product, folder: folder(), for_last: false }
}

/// The start of an adapter for the next Thread of the agent used last, in the usual folder.
fn start_for_last(product: Product) -> Action {
    Action::Start { product, folder: folder(), for_last: true }
}

fn drop_for(product: Product, why: Why) -> Action {
    Action::Drop { product, why }
}

// ---- what starts one

#[test]
fn a_quiet_screen_of_a_slow_agent_gets_one_adapter() {
    let mut scene = Scene::at(500);
    scene.panes = vec![screen(CLAUDE, 2)];
    assert_eq!(scene.plan(), [start(CLAUDE)]);
}

#[test]
fn a_screen_that_was_written_to_a_moment_ago_gets_none() {
    let mut scene = Scene::at(500);
    scene.panes = vec![Pane { shows: Shows::Screen { quiet: Duration::from_millis(1999) }, ..screen(CLAUDE, 0) }];
    assert_eq!(scene.plan(), [], "1.999 s is not quiet");
    scene.panes = vec![Pane { shows: Shows::Screen { quiet: QUIET_FOR }, ..screen(CLAUDE, 0) }];
    assert_eq!(scene.plan(), [start(CLAUDE)], "2 s is");
}

#[test]
fn an_agent_that_answers_at_once_is_never_held() {
    let mut scene = Scene::at(500);
    scene.panes = vec![screen(OMP, 30)];
    assert_eq!(scene.plan(), [], "omp's card gives no time: it is never held");
}

#[test]
fn the_card_must_say_the_wait_is_worth_a_process() {
    let under = |ms: u64| move |product: Product| (product == CLAUDE).then(|| Duration::from_millis(ms));
    for (ms, starts) in [(399u64, false), (400, true), (2500, true)] {
        let card = under(ms);
        let stamp_now = |_: Product, _: &Path| 7;
        // The same card for a quiet screen of the agent and for the Thread opened last.
        let screens = [screen(CLAUDE, 5)];
        let threads = [thread(CLAUDE)];
        let last = opened(CLAUDE, 490);
        for (panes, last) in [(&screens[..], None), (&threads[..], last.as_ref())] {
            let world =
                World { now: secs(500), on: true, front: Front::Here, panes, held: &[], card: &card, on_screen: &|_| false, stamp_now: &stamp_now, cool_until: &[], last, first: None, machine: Machine::default() };
            assert_eq!(plan(&world).is_empty(), !starts, "a card that says {ms} ms, for {panes:?}");
        }
    }
}

#[test]
fn the_cards_say_what_was_measured_and_no_other_card_says_anything() {
    assert_eq!(CLAUDE.spec().acp_quirks.warm_initialize(), Some(Duration::from_millis(530)), "Claude Code's adapter answered in 0.53 s");
    assert_eq!(OPENCODE.spec().acp_quirks.warm_initialize(), Some(Duration::from_millis(2500)), "OpenCode answered in 2.5 s");
    // Mended to the new fact (the measurement of 2026-11-25): Cursor Agent's adapter answered in 1.31 s, and this list of the cards that say a number had two names.
    assert_eq!(CURSOR.spec().acp_quirks.warm_initialize(), Some(Duration::from_millis(1310)), "Cursor Agent answered in 1.31 s");
    // Mended to the new fact (the eight starts of real windows, 2026-12-09 and 2026-12-12): Hermes Agent's adapter answered in 1.40 s at the median, and this list had three names.
    assert_eq!(HERMES.spec().acp_quirks.warm_initialize(), Some(Duration::from_millis(1400)), "Hermes Agent answered in 1.4 s");
    for product in Product::all() {
        if *product != CLAUDE && *product != OPENCODE && *product != CURSOR && *product != HERMES {
            assert_eq!(product.spec().acp_quirks.warm_initialize(), None, "{product:?}: no number of its own is written down, so it is never held");
        }
    }
}

#[test]
fn only_one_is_held_for_an_agent_and_two_in_all() {
    // Two screens of one agent: one adapter.
    let mut scene = Scene::at(500);
    scene.panes = vec![screen(CLAUDE, 5), Pane { folder: PathBuf::from("/work/other"), ..screen(CLAUDE, 9) }];
    assert_eq!(scene.plan().len(), 1);
    // One held for it already: no second.
    scene.held = vec![held(CLAUDE, ready_since(450))];
    assert_eq!(scene.plan(), []);
    // Three agents, each with a quiet screen: the two slowest to answer.
    let mut scene = Scene::at(500);
    scene.panes = vec![screen(CLAUDE, 5), screen(OPENCODE, 5), screen(CODEX, 5)];
    assert_eq!(scene.plan(), [start(OPENCODE), start(CODEX)], "the slowest first, and the third is over the limit");
    // One that is held counts toward the two, and so does one that is only being started.
    scene.held = vec![held(OPENCODE, State::Starting)];
    assert_eq!(scene.plan(), [start(CODEX)]);
    scene.held = vec![held(OPENCODE, State::Starting), held(CODEX, ready_since(450))];
    assert_eq!(scene.plan(), []);
    // One that is let go of this turn leaves room for the next.
    scene.held = vec![held(OPENCODE, State::Starting), Held { alive: false, ..held(CODEX, ready_since(450)) }];
    scene.panes = vec![screen(CLAUDE, 5), screen(OPENCODE, 5), screen(CODEX, 5)];
    assert_eq!(scene.plan(), [drop_for(CODEX, Why::Gone), start(CLAUDE)]);
}

#[test]
fn the_pane_that_has_the_keyboard_is_the_one_an_adapter_is_held_for() {
    let mut scene = Scene::at(500);
    let other = Pane { folder: PathBuf::from("/work/other"), ..screen(CLAUDE, 90) };
    let typing = Pane { folder: PathBuf::from("/work/typing"), focused: true, ..screen(CLAUDE, 3) };
    scene.panes = vec![other.clone(), typing.clone()];
    assert_eq!(scene.plan(), [Action::Start { product: CLAUDE, folder: typing.folder.clone(), for_last: false }], "the focused pane, though the other has been quiet longer");
    scene.panes = vec![other.clone(), Pane { focused: false, ..typing }];
    assert_eq!(scene.plan(), [Action::Start { product: CLAUDE, folder: other.folder, for_last: false }], "with no focus, the one quiet the longest");
}

#[test]
fn a_screen_that_has_been_quiet_as_long_as_an_adapter_is_held_is_not_about_to_switch() {
    let mut scene = Scene::at(500);
    scene.panes = vec![Pane { shows: Shows::Screen { quiet: UNUSED_AFTER }, ..screen(CLAUDE, 0) }];
    assert_eq!(scene.plan(), [start(CLAUDE)], "just within the time");
    scene.panes = vec![Pane { shows: Shows::Screen { quiet: UNUSED_AFTER + Duration::from_millis(1) }, ..screen(CLAUDE, 0) }];
    assert_eq!(scene.plan(), [], "an adapter that was let go of for not being taken is not started again for the same silence");
}

#[test]
fn nothing_is_held_for_an_agent_that_a_thread_of_the_window_runs_or_that_is_cold_on_purpose() {
    let mut scene = Scene::at(500);
    scene.panes = vec![screen(CLAUDE, 9), thread(CLAUDE)];
    assert_eq!(scene.plan(), [], "a Thread of Claude Code runs here: its adapter is its own");
    scene.panes = vec![screen(CLAUDE, 9)];
    scene.cool = vec![(CLAUDE, secs(800))];
    assert_eq!(scene.plan(), [], "its last adapter did not work");
    scene.now = 800;
    scene.cool = vec![(CLAUDE, secs(800))];
    assert_eq!(scene.plan(), [start(CLAUDE)], "the time is over");
}

#[test]
fn nothing_starts_while_the_window_is_away_and_an_adapter_is_kept_for_a_minute_of_it() {
    let mut scene = Scene::at(500);
    scene.panes = vec![screen(CLAUDE, 9)];
    scene.front = Front::Away { since: secs(490) };
    assert_eq!(scene.plan(), [], "nothing is started for a window that is not in front");
    scene.held = vec![held(CLAUDE, ready_since(450))];
    scene.front = Front::Away { since: secs(440) };
    assert_eq!(scene.plan(), [], "60 s away is not more than 60 s");
    scene.front = Front::Away { since: secs(439) };
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::Away)]);
}

#[test]
fn a_setting_that_is_off_starts_none_and_lets_go_of_all() {
    let mut scene = Scene::at(500);
    scene.on = false;
    scene.panes = vec![screen(CLAUDE, 9)];
    assert_eq!(scene.plan(), []);
    scene.held = vec![held(CLAUDE, ready_since(450)), held(OPENCODE, State::Starting)];
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::Off), drop_for(OPENCODE, Why::Off)]);
}

// ---- what is held for the Thread opened last

#[test]
fn the_agent_whose_thread_was_opened_last_has_one_adapter_held_for_its_next_thread_though_that_thread_runs() {
    let mut scene = Scene::at(500);
    scene.panes = vec![thread(CLAUDE)];
    scene.last = opened(CLAUDE, 490);
    assert_eq!(scene.plan(), [start_for_last(CLAUDE)], "a Thread of Claude Code runs here, and one is held for the next");
    scene.panes = Vec::new();
    assert_eq!(scene.plan(), [start_for_last(CLAUDE)], "the Thread may be closed by now: the agent was the last all the same");
    // In the folder of that Thread, which is where the next is likely to be.
    let elsewhere = PathBuf::from("/work/elsewhere");
    scene.last = Some(Last { folder: elsewhere.clone(), ..opened(CLAUDE, 490).unwrap() });
    assert_eq!(scene.plan(), [Action::Start { product: CLAUDE, folder: elsewhere, for_last: true }]);
    scene.last = None;
    assert_eq!(scene.plan(), [], "no Thread was opened: nothing is held for the next");
}

#[test]
fn an_adapter_is_started_for_the_last_thread_from_two_seconds_after_it_opened_to_three_minutes() {
    let mut scene = Scene::at(500);
    scene.panes = vec![thread(CLAUDE)];
    for (ago_ms, starts) in [(0u64, false), (1999, false), (2000, true), (180_000, true), (180_001, false)] {
        scene.last = Some(Last { at: secs(500) - Duration::from_millis(ago_ms), ..opened(CLAUDE, 0).unwrap() });
        let wanted = if starts { vec![start_for_last(CLAUDE)] } else { Vec::new() };
        assert_eq!(scene.plan(), wanted, "the Thread was opened {ago_ms} ms ago");
    }
}

#[test]
fn an_agent_whose_card_gives_no_time_is_not_held_for_as_the_last_either() {
    let mut scene = Scene::at(500);
    scene.panes = vec![thread(OMP)];
    scene.last = opened(OMP, 490);
    assert_eq!(scene.plan(), [], "omp's card gives no time: it answers at once, and is never held");
}

#[test]
fn a_quiet_screen_of_the_agent_asks_for_the_adapter_before_the_last_thread_does() {
    let mut scene = Scene::at(500);
    let elsewhere = PathBuf::from("/work/elsewhere");
    scene.panes = vec![Pane { folder: elsewhere.clone(), ..screen(CLAUDE, 9) }];
    scene.last = opened(CLAUDE, 490);
    assert_eq!(scene.plan(), [Action::Start { product: CLAUDE, folder: elsewhere, for_last: false }], "one adapter for the agent: for the screen that may be switched");
}

#[test]
fn the_thread_opened_last_counts_toward_the_two_in_all_and_takes_the_place_that_is_free() {
    let mut scene = Scene::at(500);
    // OpenCode is the slowest to answer, so its adapter is the first that is asked for; Claude Code and Codex have quiet screens.
    scene.panes = vec![screen(CLAUDE, 5), screen(CODEX, 5), thread(OPENCODE)];
    scene.last = opened(OPENCODE, 490);
    scene.held = vec![held(CLAUDE, ready_since(450)), held(CODEX, ready_since(450))];
    assert_eq!(scene.plan(), [], "two are held already");
    scene.held = vec![held(CLAUDE, State::Starting), held(CODEX, State::Starting)];
    assert_eq!(scene.plan(), [], "and two that are only being started count as well");
    scene.held = vec![held(CLAUDE, ready_since(450))];
    assert_eq!(scene.plan(), [start_for_last(OPENCODE)], "one place is free: the slowest agent has it, and not Codex's screen");
    scene.held = vec![held(CLAUDE, ready_since(450)), Held { alive: false, ..held(CODEX, ready_since(450)) }];
    assert_eq!(scene.plan(), [drop_for(CODEX, Why::Gone), start_for_last(OPENCODE)], "one that is let go of in this turn leaves its place");
}

#[test]
fn one_adapter_is_held_for_an_agent_whoever_it_was_started_for() {
    let mut scene = Scene::at(500);
    scene.panes = vec![thread(CLAUDE)];
    scene.last = opened(CLAUDE, 490);
    scene.held = vec![held_for_last(CLAUDE, ready_since(450))];
    assert_eq!(scene.plan(), [], "one is held for the Thread after the last: no second");
    scene.held = vec![held(CLAUDE, ready_since(450))];
    assert_eq!(scene.plan(), [], "the slot is the same as a screen's, and the Thread that runs is no reason to let go of it where it is the last");
}

#[test]
fn the_adapter_held_for_the_last_thread_is_kept_while_a_thread_of_its_agent_runs_and_no_screen_is_there() {
    let mut scene = Scene::at(500);
    scene.last = opened(CLAUDE, 490);
    scene.held = vec![held_for_last(CLAUDE, ready_since(450))];
    scene.panes = vec![thread(CLAUDE)];
    assert_eq!(scene.plan(), [], "a Thread of the agent runs, and the adapter is for the one after it");
    scene.panes = Vec::new();
    assert_eq!(scene.plan(), [], "the Thread has been closed, and no screen was ever asked for: a person may still open another");
}

#[test]
fn an_adapter_held_for_the_last_thread_is_let_go_of_when_the_last_is_another_agents_or_another_folders() {
    let mut scene = Scene::at(500);
    scene.panes = vec![thread(CLAUDE), thread(OPENCODE)];
    scene.held = vec![held_for_last(CLAUDE, ready_since(450))];
    scene.last = opened(OPENCODE, 490);
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::NotLast), start_for_last(OPENCODE)], "another agent's Thread is the last");
    let elsewhere = PathBuf::from("/work/elsewhere");
    scene.panes = vec![thread(CLAUDE)];
    scene.last = Some(Last { folder: elsewhere.clone(), ..opened(CLAUDE, 490).unwrap() });
    assert_eq!(
        scene.plan(),
        [drop_for(CLAUDE, Why::NotLast), Action::Start { product: CLAUDE, folder: elsewhere, for_last: true }],
        "the same agent's, in another folder: the next is likely there"
    );
    // One that was held for a screen is let go of for a Thread that runs, as it was before there was a last.
    scene.panes = vec![thread(CLAUDE), thread(OPENCODE)];
    scene.held = vec![held(CLAUDE, ready_since(450))];
    scene.last = opened(OPENCODE, 490);
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::ThreadRuns), start_for_last(OPENCODE)]);
    // One that a quiet screen of its own agent has a use for is not let go of because another agent's Thread was opened, whoever it was held for.
    scene.panes = vec![screen(CLAUDE, 9), thread(OPENCODE)];
    assert_eq!(scene.plan(), [start_for_last(OPENCODE)], "held for a screen, and the screen is there");
    scene.held = vec![held_for_last(CLAUDE, ready_since(450))];
    assert_eq!(scene.plan(), [start_for_last(OPENCODE)], "held for the Thread, and the screen has a use for it now: the slot is one");
}

#[test]
fn the_adapter_held_for_the_last_thread_is_let_go_of_at_the_times_of_any_other() {
    let mut scene = Scene::at(500);
    scene.panes = vec![thread(CLAUDE)];
    scene.last = opened(CLAUDE, 495);
    scene.held = vec![held_for_last(CLAUDE, State::Ready { since: secs(500) - UNUSED_AFTER + Duration::from_millis(1) })];
    assert_eq!(scene.plan(), [], "one millisecond short of three minutes");
    scene.held = vec![held_for_last(CLAUDE, State::Ready { since: secs(500) - UNUSED_AFTER })];
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::Unused), start_for_last(CLAUDE)], "three minutes with nobody taking it, and a Thread was opened a moment ago");
    scene.held = vec![held_for_last(CLAUDE, ready_since(450))];
    scene.front = Front::Away { since: secs(440) };
    assert_eq!(scene.plan(), [], "60 s away is not more than 60 s");
    scene.front = Front::Away { since: secs(439) };
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::Away)], "and nothing is started in its place while the window is away");
}

#[test]
fn the_adapter_goes_when_the_thread_it_was_held_for_is_too_old_to_be_followed_by_another() {
    let mut scene = Scene::at(500);
    scene.panes = vec![thread(CLAUDE)];
    scene.held = vec![held_for_last(CLAUDE, ready_since(450))];
    scene.last = Some(Last { at: secs(500) - UNUSED_AFTER, ..opened(CLAUDE, 0).unwrap() });
    assert_eq!(scene.plan(), [], "three minutes after the Thread was opened: a person may still open another");
    scene.last = Some(Last { at: secs(500) - UNUSED_AFTER - Duration::from_millis(1), ..opened(CLAUDE, 0).unwrap() });
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::NotLast)], "a moment longer: nobody is about to, and none is started again for the same Thread");
}

#[test]
fn an_agent_that_is_cold_on_purpose_or_whose_adapter_ended_is_not_held_for_as_the_last_either() {
    let mut scene = Scene::at(500);
    scene.panes = vec![thread(CLAUDE)];
    scene.last = opened(CLAUDE, 490);
    scene.cool = vec![(CLAUDE, secs(800))];
    assert_eq!(scene.plan(), [], "its last adapter did not work");
    scene.now = 800;
    scene.last = opened(CLAUDE, 790);
    assert_eq!(scene.plan(), [start_for_last(CLAUDE)], "the time is over");
    scene.now = 500;
    scene.cool = Vec::new();
    scene.last = opened(CLAUDE, 490);
    scene.held = vec![Held { alive: false, ..held_for_last(CLAUDE, ready_since(450)) }];
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::Gone)], "one that ended is not started again in the same turn");
}

#[test]
fn nothing_is_started_for_the_last_thread_while_the_setting_is_off_or_the_window_is_away() {
    let mut scene = Scene::at(500);
    scene.panes = vec![thread(CLAUDE)];
    scene.last = opened(CLAUDE, 490);
    scene.on = false;
    assert_eq!(scene.plan(), []);
    scene.on = true;
    scene.front = Front::Away { since: secs(499) };
    assert_eq!(scene.plan(), []);
    scene.front = Front::Here;
    assert_eq!(scene.plan(), [start_for_last(CLAUDE)]);
}

// ---- every agent whose own card gives a time: one table for all of them, so that an agent that was measured later (Hermes Agent) has what the first three have

/// The times that the cards of the agents give, which is what the window asks (`warm_watch`).
fn app_card(product: Product) -> Option<Duration> {
    product.spec().acp_quirks.warm_initialize()
}

/// The agents that the window holds an adapter for: those whose card gives a time that is worth a process.
fn held_agents() -> Vec<Product> {
    Product::all().iter().copied().filter(|product| app_card(*product).is_some_and(|time| time >= SLOW_FROM)).collect()
}

/// What the rule did to `held` in this turn, as the window does it: the adapters let go of are gone and the ones started are there, still starting.
fn apply(held: &mut Vec<Held>, actions: &[Action], now: u64) {
    for action in actions {
        match action {
            Action::Drop { product, .. } => held.retain(|one| one.product != *product),
            Action::Start { product, folder, for_last } => held.push(Held { product: *product, folder: folder.clone(), began: secs(now), state: State::Starting, stamp: 7, alive: true, for_last: *for_last }),
        }
    }
}

#[test]
fn hermes_agent_is_one_of_the_agents_that_the_window_holds_an_adapter_for() {
    let agents = held_agents();
    assert!(agents.contains(&HERMES), "its card gives a time: {agents:?}");
    assert!(agents.contains(&CLAUDE) && agents.contains(&OPENCODE) && agents.contains(&CURSOR), "and so do the three before it: {agents:?}");
    assert!(!agents.contains(&OMP), "omp answers at once");
}

#[test]
fn the_thread_opened_last_has_one_adapter_held_for_the_next_thread_of_its_agent_whichever_the_agent_is() {
    for product in held_agents() {
        let mut scene = Scene::at(500);
        scene.panes = vec![thread(product)];
        scene.last = opened(product, 490);
        assert_eq!(scene.plan_by(&app_card), [start_for_last(product)], "{product:?}: a Thread of it runs, and one adapter is held for the next");
        scene.held = vec![held_for_last(product, State::Starting)];
        assert_eq!(scene.plan_by(&app_card), [], "{product:?}: one that is being started is the one, and no second is asked for");
        scene.held = vec![held_for_last(product, ready_since(450))];
        assert_eq!(scene.plan_by(&app_card), [], "{product:?}: one that is ready is the one");
    }
}

#[test]
fn the_adapter_held_for_the_next_thread_is_let_go_of_at_the_same_times_for_every_agent() {
    for product in held_agents() {
        let mut scene = Scene::at(500);
        scene.panes = vec![thread(product)];
        scene.last = opened(product, 495);
        scene.held = vec![held_for_last(product, State::Ready { since: secs(500) - UNUSED_AFTER + Duration::from_millis(1) })];
        assert_eq!(scene.plan_by(&app_card), [], "{product:?}: one millisecond short of the time that nobody takes it for");
        scene.held = vec![held_for_last(product, State::Ready { since: secs(500) - UNUSED_AFTER })];
        assert_eq!(scene.plan_by(&app_card), [drop_for(product, Why::Unused), start_for_last(product)], "{product:?}: that time, and a Thread was opened a moment ago");
        scene.held = vec![held_for_last(product, ready_since(450))];
        scene.front = Front::Away { since: secs(500) - AWAY_FOR };
        assert_eq!(scene.plan_by(&app_card), [], "{product:?}: the time away is not more than the time that is kept");
        scene.front = Front::Away { since: secs(500) - AWAY_FOR - Duration::from_millis(1) };
        assert_eq!(scene.plan_by(&app_card), [drop_for(product, Why::Away)], "{product:?}: a moment more, and nothing is started in its place");
    }
}

#[test]
fn the_thread_opened_last_takes_the_place_that_is_free_and_never_a_third() {
    let agents = held_agents();
    assert!(agents.len() >= 3, "the limit is told apart from the agents only with three: {agents:?}");
    for product in &agents {
        let others: Vec<Product> = agents.iter().copied().filter(|other| other != product).collect();
        let mut scene = Scene::at(500);
        scene.last = opened(*product, 490);
        // One other agent holds an adapter for its quiet screen: one place is free, and it is the next Thread's.
        scene.panes = vec![thread(*product), screen(others[0], 5)];
        scene.held = vec![held(others[0], ready_since(450))];
        assert_eq!(scene.plan_by(&app_card), [start_for_last(*product)], "{product:?}: one place is free");
        // Two others hold one each: the next Thread of this agent has no place, and the quiet screens of the others ask for none beyond their own.
        scene.panes = vec![thread(*product), screen(others[0], 5), screen(others[1], 5)];
        scene.held = vec![held(others[0], ready_since(450)), held(others[1], ready_since(450))];
        assert_eq!(scene.plan_by(&app_card), [], "{product:?}: two are held already, and they are not let go of to make room");
    }
}

/// Hermes Agent's Thread is opened, then Claude Code's screen is quiet, then screens of two more agents are, then the Thread opened last is another agent's and Hermes Agent's again: at every
/// turn the adapters that are held are two at the most and one for each agent, whatever the rule asks for, and what it asks is told too.
#[test]
fn two_held_agents_never_become_three_through_a_run_of_turns() {
    /// One turn of the rule on what is held: what it asks is said, and then, whatever it asked, no more than two are held and one for each agent.
    fn turn(now: u64, panes: Vec<Pane>, last: Option<Last>, want: Vec<Action>, held_now: &mut Vec<Held>) {
        let mut scene = Scene::at(now);
        scene.panes = panes;
        scene.last = last;
        scene.held = held_now.clone();
        let actions = scene.plan_by(&app_card);
        assert_eq!(actions, want, "turn at {now} s");
        apply(held_now, &actions, now);
        assert!(held_now.len() <= MOST_ALL, "turn at {now} s: {} are held, over the {MOST_ALL} that are allowed", held_now.len());
        for one in held_now.iter() {
            assert!(held_now.iter().filter(|other| other.product == one.product).count() <= MOST_PER_AGENT, "turn at {now} s: more than one for {:?}", one.product);
        }
    }
    let mut held_now: Vec<Held> = Vec::new();
    // A Thread of Hermes Agent was opened at 490: one adapter is held for its next.
    turn(500, vec![thread(HERMES)], opened(HERMES, 490), vec![start_for_last(HERMES)], &mut held_now);
    // A quiet screen of Claude Code takes the second place.
    turn(502, vec![thread(HERMES), screen(CLAUDE, 9)], opened(HERMES, 490), vec![start(CLAUDE)], &mut held_now);
    // Screens of OpenCode and Cursor Agent are quiet too, and each is slower to answer than Claude Code: there is no third place.
    turn(504, vec![thread(HERMES), screen(CLAUDE, 11), screen(OPENCODE, 9), screen(CURSOR, 9)], opened(HERMES, 490), Vec::new(), &mut held_now);
    // An OpenCode Thread is opened: it is the last now, so Hermes Agent's adapter goes and the place is OpenCode's.
    turn(
        510,
        vec![thread(HERMES), thread(OPENCODE), screen(CLAUDE, 17)],
        opened(OPENCODE, 505),
        vec![drop_for(HERMES, Why::NotLast), start_for_last(OPENCODE)],
        &mut held_now,
    );
    // And a Hermes Agent Thread again: the other way round.
    turn(
        520,
        vec![thread(HERMES), thread(OPENCODE), screen(CLAUDE, 27)],
        opened(HERMES, 515),
        vec![drop_for(OPENCODE, Why::NotLast), start_for_last(HERMES)],
        &mut held_now,
    );
    let mut kept: Vec<Product> = held_now.iter().map(|one| one.product).collect();
    kept.sort_by_key(|product| product.key());
    assert_eq!(kept, [CLAUDE, HERMES], "Claude Code's screen and Hermes Agent's next Thread hold the two places");
}

// ---- what lets one go: one test for each reason, and the list that walks them

/// A world in which `why` is the only reason to let go of the held adapter of Claude Code, and the action that says so.
fn world_with_only(why: Why) -> Scene {
    let mut scene = Scene::at(500);
    scene.panes = vec![screen(CLAUDE, 9)];
    scene.held = vec![held(CLAUDE, ready_since(450))];
    match why {
        Why::Off => scene.on = false,
        Why::Unused => scene.held = vec![held(CLAUDE, State::Ready { since: secs(500) - UNUSED_AFTER })],
        Why::NoScreen => scene.panes = vec![screen(OMP, 9)],
        Why::ThreadRuns => scene.panes.push(thread(CLAUDE)),
        Why::Away => scene.front = Front::Away { since: secs(500) - AWAY_FOR - secs(1) },
        Why::Changed => scene.stamp = 8,
        Why::Gone => scene.held[0].alive = false,
        Why::Slow => scene.held = vec![Held { began: secs(500) - START_WITHIN, ..held(CLAUDE, State::Starting) }],
        // Held for the Thread after the last one, which was of Claude Code; the last is OpenCode's now, and no screen of Claude Code asks for it.
        Why::NotLast => {
            scene.panes = vec![thread(OPENCODE)];
            scene.held = vec![held_for_last(CLAUDE, ready_since(450))];
            scene.last = opened(OPENCODE, 490);
        }
        // The system says it is about to end programs: nothing is held, whatever else is so.
        Why::Pressure => scene.machine = Machine { pressure: Pressure::Critical, memory: 0 },
    }
    scene
}

#[test]
fn every_reason_to_let_go_has_a_world_where_it_alone_does() {
    for why in Why::ALL {
        let scene = world_with_only(why);
        let drops: Vec<Action> = scene.plan().into_iter().filter(|action| matches!(action, Action::Drop { .. })).collect();
        assert_eq!(drops, [drop_for(CLAUDE, why)], "{why:?}");
    }
}

#[test]
fn an_adapter_with_no_reason_to_go_is_kept_and_nothing_else_is_asked() {
    let mut scene = Scene::at(500);
    scene.panes = vec![screen(CLAUDE, 9)];
    scene.held = vec![held(CLAUDE, ready_since(450))];
    assert_eq!(scene.plan(), []);
    scene.held = vec![held(CLAUDE, State::Starting)];
    assert_eq!(scene.plan(), [], "still starting, and well within the time it is given");
}

#[test]
fn the_times_are_exact_at_their_edges() {
    let mut scene = world_with_only(Why::Unused);
    // A screen that has been quiet for longer than an adapter is held is one nobody is about to switch from: nothing is started in the place of the one let go of.
    scene.panes = vec![screen(CLAUDE, 400)];
    scene.held = vec![held(CLAUDE, State::Ready { since: secs(500) - UNUSED_AFTER + Duration::from_millis(1) })];
    assert_eq!(scene.plan(), [], "one millisecond short of three minutes");
    scene.held = vec![held(CLAUDE, State::Ready { since: secs(500) - UNUSED_AFTER })];
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::Unused)], "three minutes");
    scene.held = vec![Held { began: secs(500) - START_WITHIN + Duration::from_millis(1), ..held(CLAUDE, State::Starting) }];
    assert_eq!(scene.plan(), [], "a start that has had almost the 30 s");
    scene.held = vec![Held { began: secs(500) - START_WITHIN, ..held(CLAUDE, State::Starting) }];
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::Slow)]);
}

#[test]
fn a_screen_of_another_folder_is_not_the_one_an_adapter_was_held_for() {
    let mut scene = Scene::at(500);
    scene.panes = vec![Pane { folder: PathBuf::from("/work/elsewhere"), ..screen(CLAUDE, 9) }];
    scene.held = vec![held(CLAUDE, ready_since(450))];
    // The adapter of the folder that was left is let go of, and the screen that is there now is the one an adapter is wanted for.
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::NoScreen), Action::Start { product: CLAUDE, folder: PathBuf::from("/work/elsewhere"), for_last: false }]);
}

#[test]
fn only_an_adapter_that_did_not_work_leaves_the_agent_cold() {
    for why in Why::ALL {
        assert_eq!(why.cools(), matches!(why, Why::Gone | Why::Slow), "{why:?}");
    }
}

#[test]
fn a_dead_adapter_is_told_before_anything_else_about_it() {
    // It is gone and its screen is gone too: the reason is that it died, which is the one that cools.
    let mut scene = Scene::at(500);
    scene.held = vec![Held { alive: false, ..held(CLAUDE, ready_since(450)) }];
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::Gone)]);
}

// ---- what the machine says: how short of memory it is, and how much it has

const GIB: u64 = 1 << 30;

fn machine(pressure: Pressure, gib: u64) -> Machine {
    Machine { pressure, memory: gib * GIB }
}

/// A window with a quiet screen of each agent in `wanted` (so each asks for an adapter), `held` already held for as many (answered, and started a hundred seconds ago), on a machine that says
/// `pressure` and has `gib` GiB of memory.
fn on_machine(pressure: Pressure, gib: u64, wanted: &[Product], held_for: &[Product]) -> Scene {
    let mut scene = Scene::at(500);
    scene.machine = machine(pressure, gib);
    scene.panes = wanted.iter().map(|agent| screen(*agent, 5)).collect();
    scene.held = held_for.iter().map(|agent| Held { began: secs(400), ..held(*agent, ready_since(450)) }).collect();
    scene
}

#[test]
fn the_most_that_may_be_held_in_all_follows_the_pressure_and_the_memory_of_the_machine() {
    // What the system says, how much memory the machine has (bytes), and how many may be held in all.
    let table: &[(Pressure, u64, usize)] = &[
        (Pressure::Normal, 0, 2),
        (Pressure::Normal, 8 * GIB, 2),
        (Pressure::Normal, 16 * GIB, 2),
        (Pressure::Normal, 32 * GIB - 1, 2),
        (Pressure::Normal, 32 * GIB, 3),
        (Pressure::Normal, 48 * GIB, 3),
        (Pressure::Normal, 64 * GIB - 1, 3),
        (Pressure::Normal, 64 * GIB, 4),
        (Pressure::Normal, 128 * GIB, 4),
        (Pressure::Normal, 4096 * GIB, 4),
        (Pressure::Warn, 0, 2),
        (Pressure::Warn, 16 * GIB, 2),
        (Pressure::Warn, 32 * GIB, 2),
        (Pressure::Warn, 64 * GIB, 2),
        (Pressure::Warn, 4096 * GIB, 2),
        (Pressure::Critical, 0, 0),
        (Pressure::Critical, 16 * GIB, 0),
        (Pressure::Critical, 64 * GIB, 0),
        (Pressure::Critical, 4096 * GIB, 0),
    ];
    for (pressure, memory, most) in table {
        assert_eq!(most_all(Machine { pressure: *pressure, memory: *memory }), *most, "{pressure:?}, {memory} bytes");
    }
    assert_eq!((MOST_ALL, MOST_WITH_ROOM, MOST_PER_AGENT), (2, 4, 1));
}

#[test]
fn what_is_started_and_what_is_let_go_of_follows_the_machine() {
    // Four agents that have a number in their card, each with a quiet screen: the slowest to answer is asked for first.
    let all = [CLAUDE, OPENCODE, CURSOR, CODEX];
    let in_order = [OPENCODE, CURSOR, CODEX, CLAUDE];
    let starts = |agents: &[Product]| agents.iter().map(|agent| start(*agent)).collect::<Vec<Action>>();
    // Two screens of one agent, which is one adapter however much room there is: for the one that has been quiet the longer.
    let mut twice = on_machine(Pressure::Normal, 128, &[CLAUDE], &[]);
    twice.panes.push(Pane { folder: PathBuf::from("/work/other"), ..screen(CLAUDE, 9) });
    let for_the_other = vec![Action::Start { product: CLAUDE, folder: PathBuf::from("/work/other"), for_last: false }];
    let cases: Vec<(&str, Scene, Vec<Action>)> = vec![
        ("room, 16 GiB: the two in all", on_machine(Pressure::Normal, 16, &all, &[]), starts(&in_order[..2])),
        ("room, memory not known: the two in all", on_machine(Pressure::Normal, 0, &all, &[]), starts(&in_order[..2])),
        ("room, 32 GiB: a third", on_machine(Pressure::Normal, 32, &all, &[]), starts(&in_order[..3])),
        ("room, 64 GiB: a fourth", on_machine(Pressure::Normal, 64, &all, &[]), starts(&in_order)),
        ("room, 64 GiB, two held: the rest fill the places", on_machine(Pressure::Normal, 64, &all, &[OPENCODE, CURSOR]), starts(&in_order[2..])),
        ("room, 64 GiB, all four held: nothing more", on_machine(Pressure::Normal, 64, &all, &in_order), Vec::new()),
        ("room, 128 GiB, two screens of one agent: still one for an agent", twice, for_the_other),
        ("short, 64 GiB: the two in all, as without the memory", on_machine(Pressure::Warn, 64, &all, &[]), starts(&in_order[..2])),
        ("short, 64 GiB, two held: nothing more", on_machine(Pressure::Warn, 64, &all, &[OPENCODE, CURSOR]), Vec::new()),
        ("about to end programs: none is started", on_machine(Pressure::Critical, 64, &all, &[]), Vec::new()),
        (
            "about to end programs: every one that is held goes, and none is started in its place",
            on_machine(Pressure::Critical, 64, &all, &[OPENCODE]),
            vec![drop_for(OPENCODE, Why::Pressure)],
        ),
    ];
    for (what, scene, wanted) in cases {
        assert_eq!(scene.plan(), wanted, "{what}");
    }
}

#[test]
fn what_is_over_what_the_machine_may_hold_is_let_go_of_the_one_wanted_least_lately_first() {
    // Four held, each for a screen that was written to this long ago (5, 10, 20 and 40 s): the longer ago, the less lately it was wanted.
    let mut scene = Scene::at(500);
    scene.panes = vec![screen(OPENCODE, 5), screen(CURSOR, 10), screen(CODEX, 20), screen(CLAUDE, 40)];
    scene.held = [OPENCODE, CURSOR, CODEX, CLAUDE].map(|agent| Held { began: secs(400), ..held(agent, ready_since(450)) }).to_vec();
    scene.machine = machine(Pressure::Normal, 64);
    assert_eq!(scene.plan(), [], "with room all four stay");
    scene.machine = machine(Pressure::Warn, 64);
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::Pressure), drop_for(CODEX, Why::Pressure)], "the first word of trouble leaves two: the two wanted most lately");
    scene.machine = machine(Pressure::Critical, 64);
    assert_eq!(scene.plan(), [CLAUDE, CODEX, CURSOR, OPENCODE].map(|agent| drop_for(agent, Why::Pressure)), "the last word lets go of every one at once, the one wanted least lately first");
    // A Thread of the agent that runs wants its adapter now, and the Thread opened last wanted its own when it was opened: the screen that nobody has written to for longest goes first.
    let mut scene = Scene::at(500);
    scene.panes = vec![thread(CLAUDE), screen(OPENCODE, 100), screen(CODEX, 50)];
    scene.last = opened(CLAUDE, 495);
    scene.held = vec![
        Held { began: secs(400), ..held_for_last(CLAUDE, ready_since(450)) },
        Held { began: secs(400), ..held(OPENCODE, ready_since(450)) },
        Held { began: secs(400), ..held(CODEX, ready_since(450)) },
    ];
    scene.machine = machine(Pressure::Warn, 16);
    assert_eq!(scene.plan(), [drop_for(OPENCODE, Why::Pressure)], "three are held and two may be: the screen quiet the longest");
    // One that is let go of for another reason is told for that reason, and the rest for the machine.
    scene.machine = machine(Pressure::Critical, 16);
    scene.held[2].alive = false;
    assert_eq!(scene.plan(), [drop_for(CODEX, Why::Gone), drop_for(OPENCODE, Why::Pressure), drop_for(CLAUDE, Why::Pressure)]);
}

#[test]
fn an_agent_whose_card_gives_no_time_is_never_held_whatever_the_machine_says() {
    for pressure in [Pressure::Normal, Pressure::Warn, Pressure::Critical] {
        for gib in [0, 16, 32, 64, 256] {
            let mut scene = Scene::at(500);
            scene.machine = machine(pressure, gib);
            scene.panes = vec![screen(OMP, 30), thread(OMP)];
            scene.last = opened(OMP, 490);
            assert_eq!(scene.plan(), [], "{pressure:?}, {gib} GiB: omp answers at once");
        }
    }
}

#[test]
fn the_system_is_asked_the_first_time_and_then_once_in_ten_seconds() {
    assert!(reading_is_due(None, secs(0)), "never asked");
    for (now_ms, due) in [(100_000u64, false), (100_001, false), (109_999, false), (110_000, true), (110_001, true), (500_000, true)] {
        assert_eq!(reading_is_due(Some(secs(100)), Duration::from_millis(now_ms)), due, "{now_ms} ms, asked at 100 s");
    }
    assert!(!reading_is_due(Some(secs(100)), secs(50)), "a clock that stands before the last asking is no reason to ask");
    assert_eq!(READ_EVERY, secs(10));
}
