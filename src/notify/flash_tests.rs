//! The taskbar button of a window flashes where the Dock icon of a Mac bounces (`build209`, n4): the same asks and the same failures, no more often
//! than `BOUNCE_COOLDOWN`, and nothing else. The notifier has no window to flash, so what it keeps is the word that a flash is due (`take_attention`),
//! which the window takes after each thing it tells the system. The window's own half, which calls GPUI, is in `shell/away_status_tests.rs`.

use super::*;

fn note(pane: u32, kind: Kind) -> Note {
    Note { machine: None, pane, kind, title: "Claude Code".to_string(), body: "it needs you".to_string() }
}

/// The system is not told anything: the tests read what the notifier kept.
struct Nobody;

impl Poster for Nobody {
    fn post(&mut self, _: SystemNotification) {}

    fn dismiss(&mut self, _: &str) {}
}

/// What the window would do after this was told: whether the button is to flash.
fn flashes(notifier: &mut Notifier, kind: Kind) -> bool {
    notifier.bounce_if_needed(kind);
    notifier.take_attention()
}

#[test]
fn an_ask_or_a_failure_flashes_the_button_once_and_a_burst_of_them_flashes_it_once() {
    for first in [Kind::Waiting, Kind::Failed] {
        let mut notifier = Notifier::new(true);
        assert!(flashes(&mut notifier, first), "{first:?}: the first one flashes");
        for next in [Kind::Waiting, Kind::Failed, Kind::Waiting] {
            assert!(!flashes(&mut notifier, next), "{first:?} and then {next:?} within the cooldown: the burst is one flash");
        }
        assert!(!notifier.take_attention(), "the word is taken with the flash: nothing is due until the next bounce");
    }
}

#[test]
fn what_asks_for_nothing_never_flashes_the_button_and_does_not_use_up_the_cooldown_of_what_does() {
    for kind in [Kind::Bell, Kind::Message, Kind::Finished, Kind::Reset, Kind::Told, Kind::Working] {
        let mut notifier = Notifier::new(true);
        assert!(!flashes(&mut notifier, kind), "{kind:?}");
        assert!(flashes(&mut notifier, Kind::Waiting), "after {kind:?} an ask is still the first to flash");
    }
}

#[test]
fn the_cooldown_is_the_docks_and_a_flash_is_due_again_once_it_has_passed() {
    let mut notifier = Notifier::new(true);
    assert!(flashes(&mut notifier, Kind::Waiting));
    // The last bounce was a second short of the cooldown ago: not yet. A second over it: again.
    let ago = |by: Duration| Instant::now().checked_sub(by).expect("the machine has been up for a minute");
    notifier.bounce.last = Some(ago(BOUNCE_COOLDOWN - Duration::from_secs(1)));
    assert!(!flashes(&mut notifier, Kind::Failed), "a second short of the cooldown");
    notifier.bounce.last = Some(ago(BOUNCE_COOLDOWN + Duration::from_secs(1)));
    assert!(flashes(&mut notifier, Kind::Failed), "a second over it");
}

#[test]
fn a_script_that_tells_nobody_has_the_same_word_and_it_is_the_windows_seam_that_leaves_the_button_alone() {
    // The decision does not depend on whether the system is told, as the Dock's does not (`bounce_seam` is the empty one for it): the shell of a
    // script gives its window an empty `flash`, which `shell/away_status_tests.rs` shows.
    let mut script = Notifier::new(false);
    assert!(flashes(&mut script, Kind::Waiting));
}

#[test]
fn the_banners_that_bounce_the_dock_are_the_ones_that_flash_the_button() {
    // A banner for a failure, and a banner for an ask that is new: each is one flash. A change of the same ask is told quietly and flashes nothing.
    let mut notifier = Notifier::new(true);
    assert!(notifier.deliver(note(1, Kind::Failed), &mut Nobody));
    assert!(notifier.take_attention(), "a failure");
    assert!(notifier.deliver(note(2, Kind::Finished), &mut Nobody));
    assert!(!notifier.take_attention(), "a finish asks for nothing");

    let mut notifier = Notifier::new(true);
    assert!(notifier.ask("w1", note(3, Kind::Waiting), true, None, &mut Nobody));
    assert!(notifier.take_attention(), "a new ask");
    assert!(notifier.ask("w1", note(3, Kind::Waiting), false, None, &mut Nobody), "the same ask, told again in other words");
    assert!(!notifier.take_attention(), "a change of an ask is no new call on the person");
}
