//! The thread that owns the window's host (b2711): orders go in, and what the code drew comes out as what the window is told. A real thread and real VMs run here, in the folders of a test; the
//! words of the half are read from a channel with a deadline that only ends a hang, never a count of turns.

use std::collections::BTreeMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::half::{Half, Order, Said};
use super::world_tests::World;
use crate::plugin_host::EngineEffect;
use crate::plugin_proto::PluginStatus;

/// A half whose words arrive on a channel.
fn half() -> (Half, mpsc::Receiver<Said>) {
    let (words, heard) = mpsc::channel();
    (Half::start(move |said| drop(words.send(said))), heard)
}

/// Reads what the half says until `found` has what the test waits for.
fn until<T>(heard: &mpsc::Receiver<Said>, mut found: impl FnMut(&Said) -> Option<T>) -> T {
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    loop {
        match heard.recv_timeout(by.saturating_duration_since(Instant::now())) {
            Ok(said) => {
                if let Some(got) = found(&said) {
                    return got;
                }
            }
            Err(_) => panic!("the half did not say it in time"),
        }
    }
}

/// The words of the chip that the effects set (none for one taken away).
fn chip_in(said: &Said) -> Option<Option<String>> {
    let Said::Effects(effects) = said else { return None };
    effects.iter().find_map(|effect| match effect {
        EngineEffect::PlaceSet { chip, .. } => Some(chip.as_ref().map(|chip| chip.text.clone())),
        _ => None,
    })
}

fn standing_in(said: &Said) -> Option<BTreeMap<String, PluginStatus>> {
    match said {
        Said::Standing(standing) => Some(standing.clone()),
        _ => None,
    }
}

fn hello(world: &World) {
    world.plugin("hello", "cursio.place{ place = 'pane.chip', data = { text = 'hello' } }\nprint('loaded')\nfunction open_board(arg)\n  cursio.place{ place = 'pane.chip', data = { text = 'pane ' .. tostring(arg.pane) } }\nend");
    world.approve("hello");
}

#[test]
fn the_half_runs_what_this_computer_wants_tells_the_window_what_the_code_drew_and_how_it_stands_and_writes_the_log() {
    let world = World::new("window-half-runs");
    hello(&world);
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["hello"])));

    assert_eq!(until(&heard, chip_in), Some("hello".to_string()));
    let standing = until(&heard, standing_in);
    assert_eq!(standing["hello"], PluginStatus::Running);
    // The lines of the log are written by the thread, in this computer's folder of data, and are not told to the window.
    assert!(world.log("hello").contains("[luau] loaded"), "{}", world.log("hello"));
}

#[test]
fn a_command_that_is_ordered_is_run_by_the_thread_and_one_that_does_not_run_comes_back_as_a_problem() {
    let world = World::new("window-half-command");
    hello(&world);
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["hello"])));
    half.send(Order::Command { plugin: "hello".into(), command: "open-board".into(), pane: Some(5) });
    assert_eq!(until(&heard, |said| chip_in(said).filter(|chip| chip.as_deref() == Some("pane 5"))), Some("pane 5".to_string()));

    half.send(Order::Command { plugin: "hello".into(), command: "no-such-thing".into(), pane: None });
    let message = until(&heard, |said| match said {
        Said::Problem { message } => Some(message.clone()),
        _ => None,
    });
    assert!(message.starts_with("unknown_method: "), "the message is in the form the window says a program's error from: {message}");
}

#[test]
fn a_plugin_that_is_turned_off_is_stopped_by_the_next_order_and_its_chip_is_taken_away() {
    let world = World::new("window-half-off");
    hello(&world);
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["hello"])));
    assert_eq!(until(&heard, chip_in), Some("hello".to_string()));
    assert!(until(&heard, standing_in).contains_key("hello"));

    half.send(Order::Sync(world.wanted(&[])));
    assert_eq!(until(&heard, chip_in), None, "the chip goes with the plugin");
    assert!(until(&heard, standing_in).is_empty());
}

#[test]
fn a_plugin_that_is_on_and_cannot_run_stands_failed_with_the_words_and_nothing_is_started() {
    let world = World::new("window-half-unapproved");
    world.plugin("hello", "cursio.place{ place = 'pane.chip', data = { text = 'hello' } }");
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["hello"])));
    let standing = until(&heard, standing_in);
    assert!(matches!(&standing["hello"], PluginStatus::Failed(why) if why.contains("not what was approved on this computer")), "{standing:?}");
    assert!(heard.recv_timeout(Duration::from_millis(300)).is_err(), "nothing was drawn");
}

#[test]
fn a_half_that_is_dropped_stops_what_runs_and_takes_what_it_drew_away() {
    let world = World::new("window-half-dropped");
    hello(&world);
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["hello"])));
    assert_eq!(until(&heard, chip_in), Some("hello".to_string()));
    drop(half);
    assert_eq!(until(&heard, chip_in), None, "the window is closed, and its chip is not left behind");
}
