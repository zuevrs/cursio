//! A plugin that was installed is not on, and the page does not let one press turn it on: the line of a plugin that was never looked at has the way to the card that says where it came from, which version it
//! is and what it says it uses, and only that card's `Turn on` sends `Enable`. Every word is the plugin's own or the record of its install, and a manifest that says nothing is told apart from one that says it
//! uses nothing.

use super::*;
use crate::plugin_proto::{PluginStatus, PluginSummary};
use crate::settings_ui::plugins_page::PluginDo;

/// A plugin that was installed from a place and never turned on: off, not approved.
fn fresh(id: &str) -> PluginSummary {
    PluginSummary {
        id: id.into(),
        name: format!("Plugin {id}"),
        description: "Shows open pull requests".into(),
        version: "1.2.0".into(),
        status: PluginStatus::Off,
        source: Some("acme/tool @ 0123456".into()),
        came_from: Some("https://github.com/acme/tool.git at 0123456".into()),
        capabilities: vec!["panes.read".into(), "ui.panel".into()],
        declares_said: true,
        ..Default::default()
    }
}

fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, list: Vec<PluginSummary>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(list, true, cx))).unwrap();
}

/// What the page asks of the window, as the window would hear it; the subscription stays alive with the second part.
fn listen(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> (Rc<RefCell<Vec<PluginDo>>>, Box<dyn std::any::Any>) {
    let events: Rc<RefCell<Vec<PluginDo>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    let subscription = cx
        .update_window(handle, |_, _, cx| {
            cx.subscribe(view, move |_, event, _| {
                if let SettingsEvent::Plugin(what) = event {
                    sink.borrow_mut().push(what.clone());
                }
            })
        })
        .unwrap();
    (events, Box::new(subscription))
}

/// The lines of the readout that are the card that is open: the list lines of every plugin are always in it, and a test of one plugin's card reads only these.
fn card_lines(told: &str) -> String {
    told.lines().filter(|line| line.trim_start().starts_with("plugins asking")).collect::<Vec<_>>().join("\n")
}

fn asking(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Option<String> {
    cx.update_window(handle, |_, _, cx| view.read(cx).plugins.asking.clone()).unwrap()
}

#[gpui_kit::test]
fn a_plugin_that_was_installed_waits_off_and_only_the_card_that_it_opens_turns_it_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    let turned_off = PluginSummary { approved: true, ..fresh("kept") };
    let running = PluginSummary { status: PluginStatus::Running, enabled: true, approved: true, ..fresh("busy") };
    tell(cx, handle, &view, vec![fresh("new"), turned_off, running]);
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains("plugin new waits: review access"), "{told}");
    assert!(!told.contains("plugin kept waits") && !told.contains("plugin busy waits"), "only a plugin that was never looked at waits: {told}");

    // The press on its line opens the card, which says what it is and what it asks; nothing is sent.
    click(cx, handle, "plugin-toggle-new");
    assert!(events.borrow().is_empty(), "{:?}", events.borrow());
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("new"));
    let boxes = drawn(cx, handle);
    for name in ["plugin-confirm-about", "plugin-confirm-version", "plugin-confirm-from", "plugin-confirm-declares"] {
        assert!(boxes.has(name), "{name} is not drawn; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let told = said(cx, &view);
    assert!(told.contains("plugins asking: turn on new"), "{told}");
    assert!(told.contains("plugins asking version: 1.2.0"), "{told}");
    assert!(told.contains("plugins asking from: https://github.com/acme/tool.git at 0123456"), "{told}");
    assert!(told.contains("plugins asking declares: panes.read, ui.panel (declared, not enforced)"), "{told}");
    assert!(!told.to_lowercase().contains("verified") && !told.contains("checked by Cursio"), "what a plugin declares is its word, never a finding: {told}");

    // Cancel leaves it as it was: off, waiting, and nothing sent.
    click(cx, handle, "plugin-cancel");
    assert!(events.borrow().is_empty());
    assert_eq!(asking(cx, handle, &view), None);
    assert!(said(cx, &view).contains("plugin new waits: review access"));

    // Turn on is the one press that enables, and it enables the plugin that the card was about.
    click(cx, handle, "plugin-toggle-new");
    click(cx, handle, "plugin-confirm");
    assert_eq!(*events.borrow(), vec![PluginDo::Enable("new".into())]);
}

#[gpui_kit::test]
fn a_plugin_that_changed_since_it_was_turned_on_waits_for_a_look_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    let moved = PluginSummary { status: PluginStatus::NeedsApproval, enabled: true, approved: false, ..fresh("moved") };
    tell(cx, handle, &view, vec![moved]);
    drawn(cx, handle);
    assert!(said(cx, &view).contains("plugin moved waits: review access"));

    click(cx, handle, "plugin-toggle-moved");
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("moved"), "it asks again, with the words it has now");
    assert!(events.borrow().is_empty(), "and nothing is sent by the press that opened the card");
}

#[gpui_kit::test]
fn a_plugin_that_comes_with_cursio_and_one_that_this_cursio_will_not_turn_on_have_nothing_to_review(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let shipped = PluginSummary { included: true, approved: true, ..fresh("shipped") };
    let refused = PluginSummary { cannot_turn_on: Some("needs a newer Cursio".into()), ..fresh("refused") };
    tell(cx, handle, &view, vec![shipped, refused]);
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(!told.contains("waits: review access"), "{told}");
}

#[gpui_kit::test]
fn the_card_says_a_manifest_that_has_no_list_as_it_is_and_tells_it_from_one_that_says_nothing_is_used(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let silent = PluginSummary { capabilities: Vec::new(), declares_said: false, ..fresh("silent") };
    let none = PluginSummary { capabilities: Vec::new(), declares_said: true, ..fresh("none") };
    tell(cx, handle, &view, vec![silent, none, fresh("words")]);

    click(cx, handle, "plugin-toggle-silent");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm-access") && !boxes.has("plugin-confirm-declares"), "drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let told = card_lines(&said(cx, &view));
    assert!(told.contains("plugins asking access: Declares: not stated (its manifest does not say)"), "{told}");
    assert!(!told.contains("Declares: nothing"), "a manifest with no list does not say that nothing is used: {told}");

    click(cx, handle, "plugin-cancel");
    click(cx, handle, "plugin-toggle-none");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm-access"), "drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let told = card_lines(&said(cx, &view));
    assert!(told.contains("plugins asking access: Declares: nothing (declared, not enforced)"), "{told}");
    assert!(!told.contains("not stated"), "{told}");

    click(cx, handle, "plugin-cancel");
    click(cx, handle, "plugin-toggle-words");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm-declares") && !boxes.has("plugin-confirm-access"), "the words that a plugin names are lines of their own: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!card_lines(&said(cx, &view)).contains("plugins asking access"));
}

#[gpui_kit::test]
fn the_card_says_where_a_plugin_came_from_and_that_no_record_does_where_none_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let by_hand = PluginSummary { source: None, came_from: None, ..fresh("by-hand") };
    tell(cx, handle, &view, vec![fresh("recorded"), by_hand]);

    click(cx, handle, "plugin-toggle-recorded");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm-from") && !boxes.has("plugin-confirm-unrecorded"), "drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!card_lines(&said(cx, &view)).contains("origin: not recorded"));

    click(cx, handle, "plugin-cancel");
    click(cx, handle, "plugin-toggle-by-hand");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm-unrecorded") && !boxes.has("plugin-confirm-from"), "drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(said(cx, &view).contains("plugins asking origin: not recorded"));

    // The open line of a plugin says the same before anything is pressed.
    click(cx, handle, "plugin-cancel");
    plugin_open(cx, handle, "by-hand");
    plugin_open(cx, handle, "recorded");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-unrecorded-by-hand") && !boxes.has("plugin-unrecorded-recorded"), "drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let told = said(cx, &view);
    assert!(told.contains("plugin by-hand origin: not recorded") && !told.contains("plugin recorded origin"), "{told}");
}

#[gpui_kit::test]
fn a_card_is_put_away_when_the_plugin_says_other_words_than_the_card_showed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, vec![fresh("new")]);
    click(cx, handle, "plugin-toggle-new");
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("new"));

    // A list that moves what the card does not show (the program's number, its failures, its words about itself) leaves the card where it is.
    tell(cx, handle, &view, vec![PluginSummary { pid: Some(9), failures: 2, description: "Other words".into(), ..fresh("new") }]);
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("new"));

    // A list that says it declares more (or another version, or another place) puts it away: a yes would be for words that were not shown.
    let more = PluginSummary { capabilities: vec!["panes.read".into(), "ui.panel".into(), "places".into()], ..fresh("new") };
    tell(cx, handle, &view, vec![more.clone()]);
    assert_eq!(asking(cx, handle, &view), None);
    assert!(events.borrow().is_empty(), "{:?}", events.borrow());

    // Looked at again, the card says the new words, and its yes is for them.
    click(cx, handle, "plugin-toggle-new");
    let told = said(cx, &view);
    assert!(told.contains("plugins asking places: ") && told.contains("(declared, enforced)"), "the new word is on the card: {told}");
    click(cx, handle, "plugin-confirm");
    assert_eq!(*events.borrow(), vec![PluginDo::Enable("new".into())]);
}

#[gpui_kit::test]
fn installing_from_the_page_asks_for_the_install_and_for_nothing_that_turns_a_plugin_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, Vec::new());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_plugin_install("acme/tool", window, cx))).unwrap();
    drawn(cx, handle);
    click(cx, handle, "plugins-install");
    assert_eq!(*events.borrow(), vec![PluginDo::Install { source: "acme/tool".into(), ref_: None }]);

    // What comes back is the list with the plugin in it, off: the page has it waiting for a look and sends nothing by itself.
    tell(cx, handle, &view, vec![fresh("tool")]);
    drawn(cx, handle);
    assert!(said(cx, &view).contains("plugin tool waits: review access"));
    assert_eq!(asking(cx, handle, &view), None, "no card opens by itself");
    assert_eq!(events.borrow().len(), 1, "{:?}", events.borrow());
}
