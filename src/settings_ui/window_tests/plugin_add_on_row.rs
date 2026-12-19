//! The switch `List add-on` on the card of a plugin (`plugin_surfaces.rs`, the key `sidebar_add_on` of `[plugin.ID]`): only a plugin that is Luau code and declared `places` has one, it stands off until the
//! file says otherwise, and a press is one choice (`Pick::SidebarAddOn`) that the window hands on and that the file keeps. Nothing runs here: the plugins are plain summaries, no list is drawn and the
//! choice is read back from a file that is written as a string.

use super::*;
use crate::plugin_proto::{PluginKind, PluginStatus, PluginSummary};

fn plugin(id: &str, kind: PluginKind, capabilities: &[&str]) -> PluginSummary {
    PluginSummary {
        id: id.into(),
        name: id.into(),
        kind,
        enabled: true,
        approved: true,
        status: PluginStatus::Running,
        capabilities: capabilities.iter().map(|word| word.to_string()).collect(),
        ..Default::default()
    }
}

/// The page with these plugins, and the cards of `open` unfolded and no other.
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, plugins: Vec<PluginSummary>, open: &[&str]) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.set_plugins(plugins, true, cx);
            view.plugins.open = open.iter().map(|id| id.to_string()).collect();
            cx.notify();
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn only_the_card_of_a_plugin_that_fills_the_places_has_the_switch_and_a_press_chooses_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let all = vec![
        plugin("tester", PluginKind::Luau, &["places"]),
        plugin("notes", PluginKind::Luau, &["panes.read"]),
        plugin("daemon", PluginKind::Process, &["places"]),
    ];
    show(cx, handle, &view, all.clone(), &["tester", "notes", "daemon"]);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-sidebar-add-on-tester"), "the plugin that fills the places has the switch; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("plugin-sidebar-add-on-notes"), "a plugin that did not declare the word has none");
    assert!(!boxes.has("plugin-sidebar-add-on-daemon"), "nor has a program: only Luau code fills the places of the window");
    assert!(picked.borrow().is_empty(), "a switch that is only drawn chooses nothing: {:?}", picked.borrow());

    // One card open, so that its switch is in view; the press is the one choice.
    show(cx, handle, &view, all, &["tester"]);
    drawn(cx, handle);
    click(cx, handle, "plugin-sidebar-add-on-tester");
    assert_eq!(*picked.borrow(), [Pick::SidebarAddOn { plugin: "tester".into(), on: true }], "the switch stands off until it is pressed, and the press says it is turned on");
}

#[gpui_kit::test]
fn a_plugin_that_the_file_puts_into_the_lists_has_the_switch_on_and_a_press_turns_it_off(cx: &mut TestAppContext) {
    let file = Config::parse("[plugin.tester]\nsidebar_add_on = true\n").expect("a file that puts the plugin into the lists");
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &file);
    let (picked, _listening) = listen(cx, &view);
    show(cx, handle, &view, vec![plugin("tester", PluginKind::Luau, &["places"])], &["tester"]);
    drawn(cx, handle);
    click(cx, handle, "plugin-sidebar-add-on-tester");
    assert_eq!(*picked.borrow(), [Pick::SidebarAddOn { plugin: "tester".into(), on: false }], "the file says it is on, so the press turns it off");
}
