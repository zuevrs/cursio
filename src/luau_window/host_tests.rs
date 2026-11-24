//! The plugins that run in the window (b2711): code is started from what the plan read, draws through the engine that stands behind it, is stopped and started again by the plan and by
//! the breaker, and answers a command. Real VMs run here; the engine, the clock and the folders are the host's own, and no window or program is.

use std::time::{Duration, Instant};

use serde_json::json;

use super::host::Host;
use super::world_tests::World;
use crate::plugin_host::{Budgets, EngineEffect};
use crate::plugin_proto::PluginStatus;

/// Every chip that the effects set, as (plugin, its words); none for one that was taken away.
fn chips(effects: &[EngineEffect]) -> Vec<(String, Option<String>)> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            EngineEffect::PlaceSet { plugin, chip, .. } => Some((plugin.clone(), chip.as_ref().map(|chip| chip.text.clone()))),
            _ => None,
        })
        .collect()
}

/// Every line that the effects put into a plugin's log.
fn logged(effects: &[EngineEffect]) -> Vec<String> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            EngineEffect::Log { line, .. } => Some(line.clone()),
            _ => None,
        })
        .collect()
}

fn said(plugin: &str, words: &str) -> (String, Option<String>) {
    (plugin.to_string(), Some(words.to_string()))
}

/// A host with the plugins `enabled` of the world started in it.
fn started(world: &World, enabled: &[&str]) -> (Host, Vec<EngineEffect>, Instant) {
    let mut host = Host::new(Budgets::default());
    let now = Instant::now();
    let effects = host.sync(world.plan(enabled), now);
    (host, effects, now)
}

#[test]
fn a_plugin_that_is_on_and_approved_runs_and_draws_as_a_program_does_and_what_it_prints_goes_to_its_log() {
    let world = World::new("window-host-draws");
    world.plugin("hello", "cursio.place{ place = 'pane.chip', data = { text = 'hello', tone = 'good' } }\nprint('loaded', 3)");
    world.approve("hello");

    let (host, effects, _) = started(&world, &["hello"]);
    assert_eq!(chips(&effects), [said("hello", "hello")], "{effects:?}");
    assert!(logged(&effects).contains(&"[luau] loaded\t3".to_string()), "{:?}", logged(&effects));
    assert_eq!(host.standings()["hello"], PluginStatus::Running);
    assert_eq!(host.due(Instant::now()), None, "nothing waits for its turn");
}

#[test]
fn a_plugin_that_is_turned_off_is_stopped_and_what_it_drew_goes_with_it() {
    let world = World::new("window-host-off");
    world.plugin("hello", "cursio.place{ place = 'pane.chip', data = { text = 'hello' } }\ncursio.panel{ panel = 'board', doc = ui.col{ ui.text('a board') } }");
    world.approve("hello");
    let (mut host, first, now) = started(&world, &["hello"]);
    assert!(first.iter().any(|effect| matches!(effect, EngineEffect::PanelNews { plugin, panel, .. } if plugin == "hello" && panel == "board")), "{first:?}");

    let stopped = host.sync(world.plan(&[]), now + Duration::from_secs(1));
    assert_eq!(chips(&stopped), [("hello".to_string(), None)], "the chip is taken away");
    assert!(stopped.iter().any(|effect| matches!(effect, EngineEffect::PanelClosed { plugin, panel } if plugin == "hello" && panel == "board")), "and the panel is closed: {stopped:?}");
    assert!(logged(&stopped).iter().any(|line| line.contains("stopped: it was turned off, taken away or changed")), "{:?}", logged(&stopped));
    assert!(host.standings().is_empty());
    // A plan that is the same as the one before starts nothing and stops nothing.
    assert!(host.sync(world.plan(&[]), now + Duration::from_secs(2)).is_empty());
}

#[test]
fn a_plan_that_is_the_same_leaves_the_code_that_runs_alone() {
    let world = World::new("window-host-same");
    world.plugin("hello", "cursio.place{ place = 'pane.chip', data = { text = 'once' } }\nprint('loaded')");
    world.approve("hello");
    let (mut host, _, now) = started(&world, &["hello"]);
    let again = host.sync(world.plan(&["hello"]), now + Duration::from_secs(5));
    assert!(again.is_empty(), "the code was not loaded again, so it drew and printed nothing more: {again:?}");
}

#[test]
fn code_that_is_written_again_is_stopped_until_it_is_approved_and_what_runs_after_is_the_new_code() {
    let world = World::new("window-host-changed");
    world.plugin("hello", "cursio.place{ place = 'pane.chip', data = { text = 'one' } }");
    world.approve("hello");
    let (mut host, first, now) = started(&world, &["hello"]);
    assert_eq!(chips(&first), [said("hello", "one")]);

    world.write("hello", "init.luau", "cursio.place{ place = 'pane.chip', data = { text = 'two' } }");
    let left = host.sync(world.plan(&["hello"]), now + Duration::from_secs(1));
    assert_eq!(chips(&left), [("hello".to_string(), None)], "what nobody approved does not run, and the chip of the old code is gone");
    assert!(matches!(&host.standings()["hello"], PluginStatus::Failed(why) if why.contains("not what was approved")), "{:?}", host.standings());

    world.approve("hello");
    let after = host.sync(world.plan(&["hello"]), now + Duration::from_secs(2));
    assert_eq!(chips(&after), [said("hello", "two")]);
    assert_eq!(host.standings()["hello"], PluginStatus::Running);
}

#[test]
fn a_file_that_is_written_after_the_approval_is_never_what_a_running_plugin_loads() {
    let world = World::new("window-host-read-once");
    world.plugin("hello", "function word() return require('lib/words') end");
    world.write("hello", "lib/words.luau", "return 'approved'");
    world.approve("hello");
    let (mut host, _, now) = started(&world, &["hello"]);

    // The folder changes after the plugin was started and before its code asks for the file: the code that was read is what answers.
    world.write("hello", "lib/words.luau", "return 'swapped in'");
    let (answer, _) = host.command("hello", "word", None, now + Duration::from_secs(1));
    assert_eq!(answer.expect("the function answers"), json!("approved"));
}

#[test]
fn a_command_calls_the_function_of_the_same_name_with_the_pane_and_what_it_draws_comes_out() {
    let world = World::new("window-host-command");
    world.plugin("hello", "function open_board(arg)\n  cursio.place{ place = 'pane.chip', data = { text = 'pane ' .. tostring(arg.pane) } }\n  return { opened = true }\nend");
    world.approve("hello");
    let (mut host, first, now) = started(&world, &["hello"]);
    assert!(chips(&first).is_empty());

    let (answer, effects) = host.command("hello", "open-board", Some(7), now + Duration::from_secs(1));
    assert_eq!(answer.expect("the function answers"), json!({ "opened": true }));
    assert_eq!(chips(&effects), [said("hello", "pane 7")], "{effects:?}");

    // A function that the code does not have is an unknown method, and a plugin that does not run here is refused, in the words of the protocol.
    let (missing, _) = host.command("hello", "not-there", None, now + Duration::from_secs(2));
    assert_eq!(missing.expect_err("no such function").code, "unknown_method");
    let (stranger, _) = host.command("nobody", "open-board", None, now + Duration::from_secs(2));
    assert_eq!(stranger.expect_err("no such plugin").code, "refused");
    assert_eq!(host.standings()["hello"], PluginStatus::Running, "an error of a call does not stop the plugin");
}

#[test]
fn two_chips_in_a_row_are_paced_as_a_program_is_paced_and_the_newest_is_the_one_that_stays() {
    let world = World::new("window-host-paced");
    world.plugin("hello", "cursio.place{ place = 'pane.chip', data = { text = 'first' } }\ncursio.place{ place = 'pane.chip', data = { text = 'second' } }\ncursio.place{ place = 'pane.chip', data = { text = 'third' } }");
    world.approve("hello");
    let (mut host, first, now) = started(&world, &["hello"]);
    assert_eq!(chips(&first), [said("hello", "first")], "the rest wait for their turn");

    let due = host.due(Instant::now()).expect("a chip waits for its turn");
    assert!(due > now, "its turn is later than the start");
    let later = host.tick(due + Duration::from_millis(1));
    assert_eq!(chips(&later), [said("hello", "third")], "the newest only: {later:?}");
    assert_eq!(host.due(Instant::now()), None);
}

#[test]
fn a_call_that_the_engine_refuses_is_written_to_the_log_and_the_code_goes_on() {
    let world = World::new("window-host-refused");
    // The manifest declares no `places`, so the door refuses the chip as it refuses a program's.
    world.plugin_with("hello", "local ok = pcall(cursio.place, { place = 'pane.chip', data = { text = 'x' } })\nprint('went on', ok)", "[]");
    world.approve("hello");
    let (host, effects, _) = started(&world, &["hello"]);
    assert!(chips(&effects).is_empty(), "{effects:?}");
    let lines = logged(&effects);
    assert!(lines.iter().any(|line| line.starts_with("[window] cursio.place `pane.chip` was refused: permission_denied: ")), "{lines:?}");
    assert!(lines.contains(&"[luau] went on\tfalse".to_string()), "{lines:?}");
    assert_eq!(host.standings()["hello"], PluginStatus::Running);
}

#[test]
fn code_that_fails_stands_failed_with_the_words_is_started_again_by_the_breaker_and_stays_down_after_three_failures() {
    let world = World::new("window-host-fails");
    world.plugin("hello", "cursio.place{ place = 'pane.chip', data = { text = 'drawn before it fell' } }\nerror('boom')");
    world.approve("hello");
    let (mut host, first, now) = started(&world, &["hello"]);
    assert!(chips(&first).iter().all(|(_, text)| text.is_none()), "what the code drew in a load that failed is not shown: {first:?}");
    assert!(matches!(&host.standings()["hello"], PluginStatus::Failed(why) if why.contains("boom")), "{:?}", host.standings());
    assert_eq!(logged(&first).iter().filter(|line| line.starts_with("[window] stopped: ") && line.contains("boom")).count(), 1, "{:?}", logged(&first));

    // The breaker waits a second, then two, and the third failure within a minute leaves it down.
    let due = host.due(now).expect("it waits to be started again");
    assert!(due >= now + Duration::from_millis(900) && due <= now + Duration::from_secs(2), "{:?}", due.duration_since(now));
    assert!(host.tick(now + Duration::from_millis(100)).is_empty(), "not before its turn");
    let again = host.tick(due);
    assert!(logged(&again).iter().any(|line| line.contains("boom")), "the failure of the second start is written too: {again:?}");
    let third = host.due(now).map(|at| host.tick(at));
    assert!(third.is_some(), "it still waits for a third start");
    assert_eq!(host.due(now), None, "and after the third failure nothing waits: it stays down until it is turned off and on");
    assert!(matches!(&host.standings()["hello"], PluginStatus::Failed(why) if why.contains("boom")));

    // Turned off and on again, it is started afresh.
    host.sync(world.plan(&[]), now + Duration::from_secs(10));
    let afresh = host.sync(world.plan(&["hello"]), now + Duration::from_secs(11));
    assert!(logged(&afresh).iter().any(|line| line.contains("boom")), "{afresh:?}");
}
