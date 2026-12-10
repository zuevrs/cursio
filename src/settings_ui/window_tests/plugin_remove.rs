//! Taking a plugin away from Settings -> Plugins: a Remove button under every open line, a card that says what goes before anything is sent, and a
//! request only from the `Remove` of that card (the page's own way of asking, as turning a plugin on has).

use super::*;
use crate::plugin_proto::{PluginStatus, PluginSummary};
use crate::settings_ui::plugins_page::PluginDo;

fn plugin(id: &str, status: PluginStatus) -> PluginSummary {
    PluginSummary { id: id.into(), name: format!("Plugin {id}"), status, ..Default::default() }
}

fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, list: Vec<PluginSummary>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(list, true, cx))).unwrap();
}

#[gpui_kit::test]
fn a_card_asks_before_it_removes_a_plugin_and_only_its_remove_sends_the_request(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let events: Rc<RefCell<Vec<PluginDo>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    let _sub = cx
        .update_window(handle, |_, _, cx| {
            cx.subscribe(&view, move |_, event, _| {
                if let SettingsEvent::Plugin(what) = event {
                    sink.borrow_mut().push(what.clone());
                }
            })
        })
        .unwrap();
    tell(cx, handle, &view, vec![plugin("notes", PluginStatus::Running), plugin("script", PluginStatus::Off)]);
    plugin_open(cx, handle, "notes");
    plugin_open(cx, handle, "script");

    let boxes = drawn(cx, handle);
    assert!(
        boxes.has("plugin-remove-notes") && boxes.has("plugin-remove-script"),
        "each card has a Remove, running or not; drawn: {:?}",
        boxes.0.keys().collect::<Vec<_>>()
    );
    assert!(!boxes.has("plugin-remove-confirm"), "nothing is asked until a card's Remove is pressed");

    click(cx, handle, "plugin-remove-notes");
    assert!(events.borrow().is_empty(), "the press on a card only asks: nothing is sent");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-remove-confirm") && boxes.has("plugin-remove-cancel"), "the card that asks is open; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let told = said(cx, &view);
    assert!(told.contains("plugins asking: remove notes"), "{told}");
    assert!(told.contains("It is stopped first") && told.contains("cannot be undone"), "a plugin that runs is told it is stopped first: {told}");

    // Cancel: nothing is sent and the card closes.
    click(cx, handle, "plugin-remove-cancel");
    assert!(events.borrow().is_empty());
    assert!(!drawn(cx, handle).has("plugin-remove-confirm"), "Cancel closes the card");
    assert!(!said(cx, &view).contains("plugins asking: remove"));

    // One that is off is not told it is stopped.
    click(cx, handle, "plugin-remove-script");
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains("plugins asking: remove script") && !told.contains("It is stopped first"), "{told}");

    // Its Remove sends the request, once, and the card closes with the press.
    click(cx, handle, "plugin-remove-confirm");
    assert_eq!(*events.borrow(), vec![PluginDo::Remove("script".into())]);
    assert!(!drawn(cx, handle).has("plugin-remove-confirm"));
}

#[gpui_kit::test]
fn the_card_that_asks_to_remove_goes_when_the_plugin_is_gone_and_takes_the_place_of_the_one_that_turns_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    tell(cx, handle, &view, vec![plugin("notes", PluginStatus::Off), plugin("script", PluginStatus::Off)]);
    plugin_open(cx, handle, "notes");
    plugin_open(cx, handle, "script");

    click(cx, handle, "plugin-remove-notes");
    assert!(drawn(cx, handle).has("plugin-remove-confirm"));
    // The list that the host sends once it has removed the plugin has no card to ask about.
    tell(cx, handle, &view, vec![plugin("script", PluginStatus::Off)]);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("plugin-remove-confirm") && !boxes.has("plugin-remove-notes") && boxes.has("plugin-remove-script"), "drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("plugins asking: remove"));

    // The card that asks to turn a plugin on gives way to the one that asks to remove: the two never stand together.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.plugins.asking = Some("script".to_string());
            cx.notify();
        })
    })
    .unwrap();
    assert!(drawn(cx, handle).has("plugin-confirm"));
    click(cx, handle, "plugin-remove-script");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-remove-confirm") && !boxes.has("plugin-confirm"), "drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
}
