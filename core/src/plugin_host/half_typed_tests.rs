//! A config file that cannot be read whole leaves the plugins as they are (b4838). The server reads `config.toml` for the host, and a file that a person is in the middle of typing is not TOML for a
//! moment: `Config::load` gives the defaults then, which switch nothing on, and within two seconds the host stopped every plugin that was running and took the links of their skills away. The host
//! asks the backend for the config as it was read to its end (`read_config`), and where it was not it changes nothing: what runs keeps running, and the links stay, until the file is whole again.

use super::wait_tests::{Running, budgets, run_host, wait_until};
use super::*;

/// What the host says of the plugin `steady` now: whether it is on, and its status. The host looks at the config each time it is asked for the list.
fn state_of(running: &Running) -> Option<(bool, PluginStatus)> {
    running.host.list().into_iter().find(|plugin| plugin.id == "steady").map(|plugin| (plugin.enabled, plugin.status))
}

#[test]
fn a_config_saved_in_the_middle_of_a_line_does_not_stop_the_plugin_that_runs() {
    // A plugin that stays alive for the length of the test.
    let script = if cfg!(windows) { "ping -n 120 127.0.0.1 >nul" } else { "sleep 120" };
    let running = run_host("half-typed", &[("steady", script)], budgets(Duration::from_secs(30)));
    running.host.set_enabled("steady", true, false, "cli").expect("a person turns it on");
    let on = (true, PluginStatus::Running);
    assert!(wait_until(Duration::from_secs(30), || state_of(&running).as_ref() == Some(&on)), "the plugin did not start: {:?}", state_of(&running));
    // The file is saved half typed: what the config says of the plugins is nobody's word. The list is a look at the config.
    running.probe.half_typed(true);
    let during = state_of(&running);
    // And the person finishes the line: the file is whole again and says the plugin is on, as it did.
    running.probe.half_typed(false);
    let after = state_of(&running);
    running.stop();
    assert_eq!(during, Some(on.clone()), "a file saved in the middle of a line stopped the plugin that was running");
    assert_eq!(after, Some(on), "and it did not come back as it was");
}

#[test]
fn a_config_that_says_the_plugin_is_off_in_a_file_that_is_whole_still_stops_it() {
    let script = if cfg!(windows) { "ping -n 120 127.0.0.1 >nul" } else { "sleep 120" };
    let running = run_host("whole-off", &[("steady", script)], budgets(Duration::from_secs(30)));
    running.host.set_enabled("steady", true, false, "cli").expect("a person turns it on");
    assert!(wait_until(Duration::from_secs(30), || state_of(&running).is_some_and(|(enabled, _)| enabled)), "the plugin did not come on");
    // A person turns it off in the file (as `set_enabled_in_config` does): the file is whole, so the host acts on it.
    running.host.set_enabled("steady", false, false, "cli").expect("a person turns it off");
    let off = wait_until(Duration::from_secs(30), || state_of(&running).is_some_and(|(enabled, status)| !enabled && status == PluginStatus::Off));
    let state = state_of(&running);
    running.stop();
    assert!(off, "a whole file that says off must still stop the plugin: {state:?}");
}
