//! The rule of the warm adapter as data (`warm::plan`): what starts one, what does not, and one test for each reason to let one go. The rule reads no clock and no
//! window, so every test says the time as a number and nothing waits.
use super::warm::*;
use crate::sessions::Product;
use std::path::{Path, PathBuf};
use std::time::Duration;

const CLAUDE: Product = Product::Claude;
const OPENCODE: Product = Product::OpenCode;
const CODEX: Product = Product::Codex;
const OMP: Product = Product::Omp;

fn secs(count: u64) -> Duration {
    Duration::from_secs(count)
}

fn folder() -> PathBuf {
    PathBuf::from("/work/app")
}

/// The cards as the first commit of this change leaves them for the tests of the rule: a time for Claude Code, OpenCode and (so that a third agent can be
/// told apart from the limit) Codex, none for omp.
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

fn screen(product: Product, quiet: u64) -> Pane {
    Pane { product, folder: folder(), shows: Shows::Screen { quiet: secs(quiet) }, focused: false }
}

fn thread(product: Product) -> Pane {
    Pane { product, folder: folder(), shows: Shows::Thread, focused: false }
}

fn held(product: Product, state: State) -> Held {
    // Started a moment before the time the scenes are looked at (`Scene::at(500)`), so that one that is still starting is well within its time.
    Held { product, folder: folder(), began: secs(495), state, stamp: 7, alive: true }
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
}

impl Scene {
    fn at(now: u64) -> Scene {
        Scene { now, on: true, front: Front::Here, panes: Vec::new(), held: Vec::new(), stamp: 7, cool: Vec::new() }
    }

    fn plan(&self) -> Vec<Action> {
        let stamp = self.stamp;
        let stamp_now = move |_: Product, _: &Path| stamp;
        let world = World {
            now: secs(self.now),
            on: self.on,
            front: self.front,
            panes: &self.panes,
            held: &self.held,
            card: &card,
            stamp_now: &stamp_now,
            cool_until: &self.cool,
        };
        plan(&world)
    }
}

fn start(product: Product) -> Action {
    Action::Start { product, folder: folder() }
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
        let panes = [screen(CLAUDE, 5)];
        let card = under(ms);
        let stamp_now = |_: Product, _: &Path| 7;
        let world = World { now: secs(500), on: true, front: Front::Here, panes: &panes, held: &[], card: &card, stamp_now: &stamp_now, cool_until: &[] };
        assert_eq!(plan(&world).is_empty(), !starts, "a card that says {ms} ms");
    }
}

#[test]
fn the_cards_say_what_was_measured_and_no_other_card_says_anything() {
    assert_eq!(CLAUDE.spec().acp_quirks.warm_initialize(), Some(Duration::from_millis(530)), "Claude Code's adapter answered in 0.53 s");
    assert_eq!(OPENCODE.spec().acp_quirks.warm_initialize(), Some(Duration::from_millis(2500)), "OpenCode answered in 2.5 s");
    for product in Product::all() {
        if *product != CLAUDE && *product != OPENCODE {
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
    assert_eq!(scene.plan(), [Action::Start { product: CLAUDE, folder: typing.folder.clone() }], "the focused pane, though the other has been quiet longer");
    scene.panes = vec![other.clone(), Pane { focused: false, ..typing }];
    assert_eq!(scene.plan(), [Action::Start { product: CLAUDE, folder: other.folder }], "with no focus, the one quiet the longest");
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
    assert_eq!(scene.plan(), [drop_for(CLAUDE, Why::NoScreen), Action::Start { product: CLAUDE, folder: PathBuf::from("/work/elsewhere") }]);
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
