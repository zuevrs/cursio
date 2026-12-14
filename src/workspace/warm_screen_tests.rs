//! The adapter that is held from the moment the agent's own screen is up (`warm_on_screen`, fix471, his A986b), as data (`warm::plan`): it needs no quiet, is held for ten
//! minutes and not three, goes with the pane, and is asked of the card. The rule reads no clock, so every test says the time as a number and nothing waits.
use super::warm::*;
use crate::sessions::Product;
use std::path::{Path, PathBuf};
use std::time::Duration;

const OPENCODE: Product = Product::OpenCode;
const CLAUDE: Product = Product::Claude;
const CURSOR: Product = Product::Cursor;

fn secs(count: u64) -> Duration {
    Duration::from_secs(count)
}

fn folder() -> PathBuf {
    PathBuf::from("/work/app")
}

/// The times that the cards give in these scenes: OpenCode's and Claude Code's, and none for Cursor Agent, which stands in for a card that says `warm_on_screen` and gives no time
/// (the real card of Cursor Agent gives one since 2026-11-25: `the_cards_say_it_for_opencode_and_cursor_agent_and_for_no_other_agent`).
fn card(product: Product) -> Option<Duration> {
    match product {
        Product::OpenCode => Some(Duration::from_millis(2500)),
        Product::Claude => Some(Duration::from_millis(530)),
        _ => None,
    }
}

/// The agents whose cards say `warm_on_screen`: OpenCode and Cursor Agent.
fn on_screen(product: Product) -> bool {
    product == OPENCODE || product == CURSOR
}

fn screen(product: Product, quiet: u64) -> Pane {
    Pane { product, folder: folder(), shows: Shows::Screen { quiet: secs(quiet) }, focused: false }
}

fn held(product: Product, state: State) -> Held {
    Held { product, folder: folder(), began: secs(495), state, stamp: 7, alive: true, for_last: false }
}

fn ready_since(at: u64) -> State {
    State::Ready { since: secs(at) }
}

fn start(product: Product) -> Action {
    Action::Start { product, folder: folder(), for_last: false }
}

/// What the rule says at the second `now` of the clock for these panes and what is held, with the window in front, the setting on, every stamp as it was, and no Thread opened last.
fn plan_at(now: u64, panes: &[Pane], held: &[Held]) -> Vec<Action> {
    plan_with_last(now, panes, held, None)
}

fn plan_with_last(now: u64, panes: &[Pane], held: &[Held], last: Option<&Last>) -> Vec<Action> {
    let stamp_now = |_: Product, _: &Path| 7;
    // The first Thread of a window is `warm_first_tests`'s: none of these scenes has one.
    let world = World { now: secs(now), on: true, front: Front::Here, panes, held, card: &card, on_screen: &on_screen, stamp_now: &stamp_now, cool_until: &[], last, first: None, machine: Machine::default() };
    plan(&world)
}

#[test]
fn a_screen_of_an_agent_that_is_held_from_the_screen_gets_its_adapter_at_the_first_look_and_the_others_wait_for_their_quiet() {
    assert_eq!(plan_at(500, &[screen(OPENCODE, 0)], &[]), [start(OPENCODE)], "a screen that has only just come: the person is about to type, and is as likely to switch as at any time");
    assert_eq!(plan_at(500, &[screen(OPENCODE, 1)], &[]), [start(OPENCODE)]);
    assert!(plan_at(500, &[screen(CLAUDE, 0)], &[]).is_empty(), "an agent that is not held from the screen is as it was: two seconds of quiet first");
    assert_eq!(plan_at(500, &[screen(CLAUDE, 2)], &[]), [start(CLAUDE)]);
}

#[test]
fn a_card_that_says_it_and_gives_no_time_holds_nothing_yet() {
    // The stand-in card of these scenes gives Cursor Agent no time, as a card that says `warm_on_screen` and was not measured would: the time is what says that a held adapter is worth its memory.
    assert!(plan_at(500, &[screen(CURSOR, 0), screen(CURSOR, 30)], &[]).is_empty());
}

#[test]
fn it_is_held_for_ten_minutes_and_not_for_three() {
    // The sleep of a big agent's adapter is ten minutes (it was thirty): the number itself is the fact that this test holds.
    assert_eq!(SCREEN_HOLD, Duration::from_secs(600), "the adapter of an agent that is held from its screen's first look goes after ten minutes");
    // The screen has been quiet since a little before the adapter answered, as a screen that nobody has touched is: it asks for no adapter of its own the moment one is let go of.
    let at = |product: Product, ago: u64| plan_at(2_000, &[screen(product, ago + 5)], &[held(product, ready_since(2_000 - ago))]);
    assert!(at(OPENCODE, UNUSED_AFTER.as_secs()).is_empty(), "three minutes after it answered it is held");
    assert!(at(OPENCODE, SCREEN_HOLD.as_secs() - 1).is_empty(), "and until just before ten minutes");
    assert_eq!(at(OPENCODE, SCREEN_HOLD.as_secs()), [Action::Drop { product: OPENCODE, why: Why::Unused }], "nobody took it in ten minutes");
    // Claude Code's, which is held after a quiet, keeps its three minutes.
    assert!(at(CLAUDE, UNUSED_AFTER.as_secs() - 1).is_empty());
    assert_eq!(at(CLAUDE, UNUSED_AFTER.as_secs()), [Action::Drop { product: CLAUDE, why: Why::Unused }]);
}

#[test]
fn a_screen_that_has_been_quiet_for_the_whole_hold_is_not_started_for_again_until_something_is_printed_to_it() {
    let hold = SCREEN_HOLD.as_secs();
    assert_eq!(plan_at(5_000, &[screen(OPENCODE, hold)], &[]), [start(OPENCODE)], "quiet for as long as it is held, and no more: the last of it");
    assert!(plan_at(5_000, &[screen(OPENCODE, hold + 1)], &[]).is_empty(), "a screen that nobody has touched for longer is not about to be switched");
}

#[test]
fn the_adapter_goes_with_the_pane_and_with_the_program_on_it() {
    let one = [held(OPENCODE, ready_since(480))];
    assert!(plan_at(500, &[screen(OPENCODE, 4)], &one).is_empty(), "the screen is there: it is held");
    assert_eq!(plan_at(500, &[], &one), [Action::Drop { product: OPENCODE, why: Why::NoScreen }], "the pane was closed");
    // A screen of the agent in another folder is not the one it was held for.
    let elsewhere = Pane { folder: PathBuf::from("/work/other"), ..screen(OPENCODE, 4) };
    assert_eq!(plan_at(500, &[elsewhere], &one)[0], Action::Drop { product: OPENCODE, why: Why::NoScreen });
}

#[test]
fn a_thread_of_the_agent_that_runs_in_the_window_has_its_own_adapter_and_none_is_held_for_a_screen() {
    let thread = Pane { shows: Shows::Thread, ..screen(OPENCODE, 0) };
    assert!(plan_at(500, &[thread.clone(), screen(OPENCODE, 0)], &[]).is_empty(), "no second adapter for a screen of an agent whose Thread runs");
    assert_eq!(plan_at(500, &[thread, screen(OPENCODE, 0)], &[held(OPENCODE, ready_since(480))]), [Action::Drop { product: OPENCODE, why: Why::ThreadRuns }]);
}

#[test]
fn the_one_held_for_the_next_thread_keeps_its_three_minutes_whatever_the_card_says() {
    // Held for the Thread opened last, which is older than that by now, and nothing runs but a screen of the agent in the folder: it is not let go of for the Thread, and
    // is let go of as unused after three minutes, and not ten (the ten are for the screen's own). The same look starts the screen's.
    let last = Last { product: OPENCODE, folder: folder(), at: secs(1_000) };
    let for_last = Held { for_last: true, ..held(OPENCODE, ready_since(1_800)) };
    assert_eq!(
        plan_with_last(2_000, &[screen(OPENCODE, 400)], &[for_last], Some(&last)),
        [Action::Drop { product: OPENCODE, why: Why::Unused }, start(OPENCODE)],
        "200 s after it answered: past three minutes, and a screen's own adapter takes its place"
    );
    let for_screen = held(OPENCODE, ready_since(1_800));
    assert!(plan_with_last(2_000, &[screen(OPENCODE, 400)], &[for_screen], Some(&last)).is_empty(), "the same age, held for the screen: it is held");
}

#[test]
fn the_cards_say_it_for_opencode_and_cursor_agent_and_for_no_other_agent() {
    for product in Product::all() {
        let said = product.spec().acp_quirks.warm_on_screen();
        assert_eq!(said, *product == OPENCODE || *product == CURSOR, "{}", product.key());
    }
    assert!(OPENCODE.spec().acp_quirks.warm_initialize().is_some_and(|time| time >= SLOW_FROM), "OpenCode has the time that makes holding one worth it");
    // Mended to the new fact (the measurement of 2026-11-25, 1.31 s): this said `None`, "nothing is held for it until one is measured".
    assert!(CURSOR.spec().acp_quirks.warm_initialize().is_some_and(|time| time >= SLOW_FROM), "Cursor Agent has the time that makes holding one worth it");
}
