//! A plugin that this Cursio will not turn on (it needs a newer Cursio, or carries a bad SDK stamp) says why under its name, and its switch does not
//! open the card that asks to turn it on. A plugin that can be turned on has no such line.

use super::*;
use crate::plugin_proto::{PluginStatus, PluginSummary};

const NEEDS: &str = "plugin `future` needs Cursio 999.0.0 or newer, and this is Cursio 0.1.0-alpha.4: update Cursio, then turn it on";

fn plugin(id: &str, cannot: Option<&str>) -> PluginSummary {
    PluginSummary { id: id.into(), name: id.into(), status: PluginStatus::Off, cannot_turn_on: cannot.map(str::to_string), ..Default::default() }
}

#[gpui_kit::test]
fn a_plugin_that_needs_a_newer_cursio_says_so_under_its_name_and_its_switch_does_not_ask_to_turn_it_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(vec![plugin("future", Some(NEEDS)), plugin("now", None)], true, cx))).unwrap();

    plugin_open(cx, handle, "future");
    plugin_open(cx, handle, "now");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-cannot-turn-on-future"), "the reason is drawn under the name; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("plugin-cannot-turn-on-now"), "and only for the plugin that has one");
    let told = said(cx, &view);
    assert!(told.contains(&format!("plugin future cannot turn on: {NEEDS}")), "{told}");
    assert!(!told.contains("plugin now cannot turn on"), "{told}");

    click(cx, handle, "plugin-toggle-future");
    assert_eq!(cx.update_window(handle, |_, _, cx| view.read(cx).plugins.asking.clone()).unwrap(), None, "pressing its switch does not open the card");

    click(cx, handle, "plugin-toggle-now");
    assert_eq!(cx.update_window(handle, |_, _, cx| view.read(cx).plugins.asking.clone()).unwrap().as_deref(), Some("now"), "the other one asks as it always did");
}
