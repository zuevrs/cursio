//! The first Thread of a window (`warm::First`, b2408), as data: what asks for an adapter before the first press of New Thread, what does not, the limits it is under, and
//! what lets the adapter go. The rule reads no clock and no window, so every test says the time as a number and nothing waits; the window's side is `warm_first_watch_tests`.
use super::warm::*;
use crate::sessions::Product;
use std::path::{Path, PathBuf};
use std::time::Duration;

const CLAUDE: Product = Product::Claude;
const OPENCODE: Product = Product::OpenCode;
const CODEX: Product = Product::Codex;
const OMP: Product = Product::Omp;

/// The second at which the window was first in front, in every scene.
const FIRST_AT: u64 = 100;

fn secs(count: u64) -> Duration {
    Duration::from_secs(count)
}

fn folder() -> PathBuf {
    PathBuf::from("/work/app")
}

fn elsewhere() -> PathBuf {
    PathBuf::from("/work/elsewhere")
}

/// The cards as the tests of the rule have them: a time for Claude Code, OpenCode and Codex (so that a third agent can be told apart from the limit), none for omp.
fn card(product: Product) -> Option<Duration> {
    if product == CLAUDE {
        Some(Duration::from_millis(530))
    } else if product == OPENCODE {
        Some(Duration::from_millis(2500))
    } else if product == CODEX {
        Some(Duration::from_millis(900))
    } else {
        None
    }
}

/// A press of New Thread would be of this agent, in the usual folder, and the window was first in front at `FIRST_AT`.
fn first(product: Product) -> First {
    First { product, folder: folder(), at: secs(FIRST_AT) }
}

fn screen(product: Product, quiet: u64) -> Pane {
    Pane { product, folder: folder(), shows: Shows::Screen { quiet: secs(quiet) }, focused: false }
}

/// An adapter that was started for the first Thread of the window (or for the next after the Thread opened last: the slot is one), a moment after the window was in front.
fn held(product: Product, state: State) -> Held {
    Held { product, folder: folder(), began: secs(FIRST_AT + 2), state, stamp: 7, alive: true, for_last: true }
}

/// An adapter that was started for a quiet screen.
fn held_for_a_screen(product: Product, state: State) -> Held {
    Held { for_last: false, ..held(product, state) }
}

fn ready_since(at: u64) -> State {
    State::Ready { since: secs(at) }
}

/// What the rule says for a window that waits for its first Thread: the time, the panes and what is held, in front with the setting on and every stamp as it was.
struct Scene {
    now: u64,
    on: bool,
    front: Front,
    panes: Vec<Pane>,
    held: Vec<Held>,
    cool: Vec<(Product, Duration)>,
    last: Option<Last>,
    first: Option<First>,
}

impl Scene {
    /// The window `since` seconds after it was first in front, a press of New Thread being of Claude Code.
    fn after(since: u64) -> Scene {
        Scene {
            now: FIRST_AT + since,
            on: true,
            front: Front::Here,
            panes: Vec::new(),
            held: Vec::new(),
            cool: Vec::new(),
            last: None,
            first: Some(first(CLAUDE)),
        }
    }

    fn plan(&self) -> Vec<Action> {
        let stamp_now = |_: Product, _: &Path| 7;
        let world = World {
            now: secs(self.now),
            on: self.on,
            front: self.front,
            panes: &self.panes,
            held: &self.held,
            card: &card,
            // No agent is held from the moment its screen is up in these scenes: that is `warm_screen_tests`'s.
            on_screen: &|_| false,
            stamp_now: &stamp_now,
            cool_until: &self.cool,
            last: self.last.as_ref(),
            first: self.first.as_ref(),
            machine: Machine::default(),
        };
        plan(&world)
    }
}

/// The start of an adapter for the first Thread, in the usual folder.
fn start(product: Product) -> Action {
    Action::Start { product, folder: folder(), for_last: true }
}

fn drop_for(product: Product, why: Why) -> Action {
    Action::Drop { product, why }
}

// ---- what starts one

#[test]
fn the_first_thread_of_a_window_gets_one_adapter_held_before_the_press_in_the_folder_it_would_start_in() {
    assert_eq!(Scene::after(2).plan(), [start(CLAUDE)]);
    let mut scene = Scene::after(2);
    scene.first = Some(First { folder: elsewhere(), ..first(CLAUDE) });
    assert_eq!(scene.plan(), [Action::Start { product: CLAUDE, folder: elsewhere(), for_last: true }], "the folder that the press would start in");
    scene.first = Some(first(OPENCODE));
    assert_eq!(scene.plan(), [start(OPENCODE)], "and the agent that it would take");
    scene.first = None;
    assert_eq!(scene.plan(), [], "a window that has no first Thread to wait for (one was opened, or no agent can be started) holds none");
}

#[test]
fn it_is_asked_for_from_two_seconds_after_the_window_was_first_in_front_to_three_minutes_after() {
    for (since, starts) in [(0, false), (1, false), (2, true), (90, true), (180, true), (181, false), (600, false)] {
        let wanted = if starts { vec![start(CLAUDE)] } else { Vec::new() };
        assert_eq!(Scene::after(since).plan(), wanted, "{since} s after the window was first in front");
    }
    // A window that has just come up is busy: 1.999 s is not yet, and 2 s is the same time as a screen has to be quiet for.
    let stamp_now = |_: Product, _: &Path| 7;
    let one = first(CLAUDE);
    let world = |now: Duration| World {
        now,
        on: true,
        front: Front::Here,
        panes: &[],
        held: &[],
        card: &card,
        on_screen: &|_| false,
        stamp_now: &stamp_now,
        cool_until: &[],
        last: None,
        first: Some(&one),
        machine: Machine::default(),
    };
    assert_eq!(plan(&world(secs(FIRST_AT) + QUIET_FOR - Duration::from_millis(1))), [], "1.999 s");
    assert_eq!(plan(&world(secs(FIRST_AT) + QUIET_FOR)), [start(CLAUDE)], "2 s");
    assert_eq!(plan(&world(secs(FIRST_AT) + UNUSED_AFTER + Duration::from_millis(1))), [], "180.001 s");
}

#[test]
fn an_agent_that_answers_at_once_is_not_held_for_and_the_card_says_when_the_wait_is_worth_a_process() {
    let mut scene = Scene::after(5);
    scene.first = Some(first(OMP));
    assert_eq!(scene.plan(), [], "omp answers at once: the saving is less than the cost");
    // The same card as for a screen and for the Thread opened last: 399 ms is not worth a process, 400 ms is.
    let stamp_now = |_: Product, _: &Path| 7;
    let one = first(CLAUDE);
    for (ms, starts) in [(399u64, false), (400, true), (2500, true)] {
        let card = move |product: Product| (product == CLAUDE).then(|| Duration::from_millis(ms));
        let world = World {
            now: secs(FIRST_AT + 5),
            on: true,
            front: Front::Here,
            panes: &[],
            held: &[],
            card: &card,
            on_screen: &|_| false,
            stamp_now: &stamp_now,
            cool_until: &[],
            last: None,
            first: Some(&one),
            machine: Machine::default(),
        };
        assert_eq!(plan(&world).is_empty(), !starts, "a card that says {ms} ms");
    }
}

// ---- the same limits

#[test]
fn a_window_that_has_the_setting_off_starts_none_and_lets_go_of_what_was_held_for_its_first_thread() {
    let mut scene = Scene::after(5);
    scene.on = false;
    assert_eq!(scene.plan(), [], "warm_adapters is off: nothing is started");
    scene.held = vec![held(CLAUDE, ready_since(FIRST_AT + 3))];
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::Off)], "and what was held goes");
}

#[test]
fn nothing_is_started_while_the_window_is_away_and_what_is_held_goes_after_a_minute_away() {
    let mut scene = Scene::after(5);
    scene.front = Front::Away { since: secs(FIRST_AT + 3) };
    assert_eq!(scene.plan(), [], "a person who is at another program is not about to press New Thread here");
    scene.held = vec![held(CLAUDE, ready_since(FIRST_AT + 3))];
    scene.now = FIRST_AT + 3 + AWAY_FOR.as_secs();
    assert_eq!(scene.plan(), [], "a minute away is a person who looks at another program for a moment: it stays");
    scene.now += 1;
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::Away)], "over a minute");
}

#[test]
fn at_most_one_adapter_is_held_for_the_agent_and_two_in_all() {
    // One is held for the agent already: no second, however often it is looked at.
    let mut scene = Scene::after(5);
    scene.held = vec![held(CLAUDE, State::Starting)];
    assert_eq!(scene.plan(), [], "one for the agent");
    scene.held = vec![held(CLAUDE, ready_since(FIRST_AT + 3))];
    assert_eq!(scene.plan(), [], "ready, and nobody has taken it yet");
    // Two are held for other agents' screens: no third.
    scene.panes = vec![screen(OPENCODE, 5), screen(CODEX, 5)];
    scene.held = vec![held_for_a_screen(OPENCODE, ready_since(FIRST_AT + 3)), held_for_a_screen(CODEX, ready_since(FIRST_AT + 3))];
    assert_eq!(scene.plan(), [], "two in all");
    // One place is left, and a screen of a slower agent asks for it too: the slower wait has it, the first Thread has none.
    scene.held = vec![held_for_a_screen(CODEX, ready_since(FIRST_AT + 3))];
    assert_eq!(
        scene.plan(),
        [Action::Start { product: OPENCODE, folder: folder(), for_last: false }],
        "OpenCode's 2.5 s is the longest wait, and Claude Code is not started beside it"
    );
    // With no screen asking, the first Thread has the place that is left.
    scene.panes = vec![screen(CODEX, 5)];
    assert_eq!(scene.plan(), [start(CLAUDE)], "one place is free");
}

#[test]
fn an_agent_that_is_cold_on_purpose_is_not_held_for_and_one_that_just_failed_is_not_started_again_at_once() {
    let mut scene = Scene::after(5);
    scene.cool = vec![(CLAUDE, secs(FIRST_AT + 300))];
    assert_eq!(scene.plan(), [], "cooled");
    scene.cool = vec![(CLAUDE, secs(FIRST_AT + 5))];
    assert_eq!(scene.plan(), [start(CLAUDE)], "the cooling is over at its second");
    scene.cool = Vec::new();
    scene.held = vec![Held { alive: false, ..held(CLAUDE, ready_since(FIRST_AT + 3)) }];
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::Gone)], "an adapter that ended is let go of, and not started again in the same turn");
}

#[test]
fn a_quiet_screen_of_the_agent_is_the_one_the_adapter_is_held_for_and_the_first_thread_adds_none() {
    let mut scene = Scene::after(5);
    scene.panes = vec![Pane { folder: elsewhere(), ..screen(CLAUDE, 5) }];
    assert_eq!(scene.plan(), [Action::Start { product: CLAUDE, folder: elsewhere(), for_last: false }], "one adapter for the agent, and the screen has asked first");
}

// ---- what lets it go

#[test]
fn what_is_held_for_the_first_thread_stays_while_it_is_the_first_and_goes_when_it_is_not() {
    let mut scene = Scene::after(10);
    scene.held = vec![held(CLAUDE, ready_since(FIRST_AT + 3))];
    assert_eq!(scene.plan(), [], "a press of New Thread would be of Claude Code in this folder: it stays");
    // A Thread was opened, and nothing follows it yet: the adapter is not wanted for the first Thread any more.
    scene.first = None;
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::NotLast)]);
    // The press would be of another agent now, or in another folder.
    scene.first = Some(first(OPENCODE));
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::NotLast), start(OPENCODE)]);
    scene.first = Some(First { folder: elsewhere(), ..first(CLAUDE) });
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::NotLast), Action::Start { product: CLAUDE, folder: elsewhere(), for_last: true }]);
}

#[test]
fn it_is_let_go_of_three_minutes_after_the_window_was_first_in_front_and_none_is_started_again() {
    let mut scene = Scene::after(180);
    scene.held = vec![held(CLAUDE, ready_since(FIRST_AT + 170))];
    assert_eq!(scene.plan(), [], "three minutes to the second: still the first Thread's time");
    scene.now += 1;
    assert_eq!(
        scene.plan(),
        [drop_for(CLAUDE, Why::NotLast)],
        "nobody opened a Thread in three minutes: the person is not about to, and the adapter that was let go of is not started again for the same wait"
    );
    scene.held = Vec::new();
    assert_eq!(scene.plan(), [], "nor is another");
}

#[test]
fn a_screen_held_adapter_stays_for_the_first_thread_when_its_screen_is_gone() {
    // One adapter serves both: the screen that asked for it is closed, and the press of New Thread would still take it.
    let mut scene = Scene::after(10);
    scene.held = vec![held_for_a_screen(CLAUDE, ready_since(FIRST_AT + 3))];
    assert_eq!(scene.plan(), [], "no screen of the agent is left, and the first Thread is the reason that is");
    scene.first = None;
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::NoScreen)], "without it, the reason to hold it is gone");
}

#[test]
fn the_first_thread_and_the_thread_opened_last_ask_as_one_for_an_agent_and_within_the_limits() {
    let last = |product: Product| Last { product, folder: folder(), at: secs(FIRST_AT) };
    let mut scene = Scene::after(5);
    scene.last = Some(last(CLAUDE));
    assert_eq!(scene.plan(), [start(CLAUDE)], "one adapter for the agent, whichever of the two asks");
    scene.last = Some(last(OPENCODE));
    assert_eq!(scene.plan(), [start(OPENCODE), start(CLAUDE)], "two agents: the slowest first, and two in all are held");
    scene.held = vec![held_for_a_screen(CODEX, ready_since(FIRST_AT + 3))];
    scene.panes = vec![screen(CODEX, 5)];
    assert_eq!(scene.plan(), [start(OPENCODE)], "one place is left: the slowest wait has it");
}
