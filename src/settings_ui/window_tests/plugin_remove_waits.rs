//! A removal that was said yes to, from the card of a plugin on Settings -> Plugins: the `Remove` of the card waits where it stands while the host takes
//! the plugin away and is not asked twice, the card says why where the plugin stayed, and the list that has no more of the plugin ends it.

use super::*;
use crate::plugin_proto::{PluginStatus, PluginSummary};
use crate::settings_ui::plugins_page::{PluginDo, REMOVAL_WITHIN};
use crate::workspace::plugins::{PluginProgressState, REMOVE_PROGRESS, removal_stayed};

fn plugin(id: &str) -> PluginSummary {
    PluginSummary { id: id.into(), name: format!("Plugin {id}"), status: PluginStatus::Off, ..Default::default() }
}

fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, list: Vec<PluginSummary>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(list, true, cx))).unwrap();
}

/// What the window pushes to the page when the host did not remove the plugin (`Workspace::plugin_problem`).
fn host_says(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &str, why: &str) {
    let said = PluginProgressState { what: format!("{REMOVE_PROGRESS}{id}"), text: removal_stayed(why), done: true, error: true };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugin_progress(Some(said), cx))).unwrap();
}

type TwoOpen = (WindowGuard, AnyWindowHandle, Entity<SettingsView>, Rc<RefCell<Vec<PluginDo>>>, gpui_kit::Subscription);

/// A page with two plugins that are open, and a sink for what the page asks of the window.
fn two_open(cx: &mut TestAppContext) -> TwoOpen {
    let (guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let events: Rc<RefCell<Vec<PluginDo>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    let sub = cx
        .update_window(handle, |_, _, cx| {
            cx.subscribe(&view, move |_, event, _| {
                if let SettingsEvent::Plugin(what) = event {
                    sink.borrow_mut().push(what.clone());
                }
            })
        })
        .unwrap();
    tell(cx, handle, &view, vec![plugin("notes"), plugin("script")]);
    plugin_open(cx, handle, "notes");
    plugin_open(cx, handle, "script");
    (guard, handle, view, events, sub)
}

#[gpui_kit::test]
fn the_remove_of_a_card_waits_while_the_plugin_goes_and_is_not_asked_twice(cx: &mut TestAppContext) {
    let (_guard, handle, view, events, _sub) = two_open(cx);
    click(cx, handle, "plugin-remove-notes");
    click(cx, handle, "plugin-remove-confirm");
    assert_eq!(*events.borrow(), vec![PluginDo::Remove("notes".into())]);
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains("plugin notes removal: working") && !told.contains("plugin script removal"), "only the plugin that was asked about waits: {told}");

    // The button that asked is where it waits: a press on it asks nothing and sends nothing.
    click(cx, handle, "plugin-remove-notes");
    assert!(!drawn(cx, handle).has("plugin-remove-confirm"), "a removal that is under way is not asked for again");
    assert_eq!(events.borrow().len(), 1);

    // The list that has no more of the plugin ends it, and nothing of it is left on the page.
    tell(cx, handle, &view, vec![plugin("script")]);
    assert!(!said(cx, &view).contains("removal"));
}

#[gpui_kit::test]
fn a_plugin_that_stayed_says_why_in_its_card_and_can_be_removed_again(cx: &mut TestAppContext) {
    let (_guard, handle, view, events, _sub) = two_open(cx);
    click(cx, handle, "plugin-remove-notes");
    click(cx, handle, "plugin-remove-confirm");
    // The words of another plugin's removal are not this card's.
    host_says(cx, handle, &view, "elsewhere", "Permission denied");
    assert!(said(cx, &view).contains("plugin notes removal: working"));

    host_says(cx, handle, &view, "notes", "Permission denied");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-remove-stayed-notes"), "the card says why the plugin stayed; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("plugins-progress"), "and the page does not say it a second time at its foot");
    assert!(said(cx, &view).contains(&format!("plugin notes removal: stayed, {}", removal_stayed("Permission denied"))));

    // Asking again takes the old words away; a second yes is a second request.
    click(cx, handle, "plugin-remove-notes");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-remove-confirm") && !boxes.has("plugin-remove-stayed-notes"), "drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    click(cx, handle, "plugin-remove-confirm");
    assert_eq!(*events.borrow(), vec![PluginDo::Remove("notes".into()), PluginDo::Remove("notes".into())]);
    assert!(said(cx, &view).contains("plugin notes removal: working"));
}

#[gpui_kit::test]
fn a_removal_that_gets_no_answer_says_so_and_can_be_asked_again(cx: &mut TestAppContext) {
    let (_guard, handle, view, events, _sub) = two_open(cx);
    click(cx, handle, "plugin-remove-notes");
    click(cx, handle, "plugin-remove-confirm");
    // The time that is given to the press starts when its task is first run.
    cx.run_until_parked();
    assert!(said(cx, &view).contains("plugin notes removal: working"));

    // Half of it is not all of it: the card goes on waiting.
    cx.executor().advance_clock(REMOVAL_WITHIN / 2);
    cx.run_until_parked();
    assert!(said(cx, &view).contains("plugin notes removal: working"));

    // A server that never answers does not keep the card waiting for good.
    cx.executor().advance_clock(REMOVAL_WITHIN);
    cx.run_until_parked();
    let told = said(cx, &view);
    assert!(told.contains("plugin notes removal: stayed"), "{told}");
    assert!(drawn(cx, handle).has("plugin-remove-stayed-notes"), "the card says that it stayed");

    click(cx, handle, "plugin-remove-notes");
    click(cx, handle, "plugin-remove-confirm");
    assert_eq!(events.borrow().len(), 2, "a second yes is a second request");
    assert!(said(cx, &view).contains("plugin notes removal: working"));
}

#[gpui_kit::test]
fn the_time_given_to_a_removal_that_was_answered_does_not_end_the_next_one(cx: &mut TestAppContext) {
    let (_guard, handle, view, _events, _sub) = two_open(cx);
    click(cx, handle, "plugin-remove-notes");
    click(cx, handle, "plugin-remove-confirm");
    cx.run_until_parked();
    host_says(cx, handle, &view, "notes", "Permission denied");

    // Asked again late in the first one's time: the second has all of its own.
    cx.executor().advance_clock(REMOVAL_WITHIN * 3 / 4);
    click(cx, handle, "plugin-remove-notes");
    click(cx, handle, "plugin-remove-confirm");
    cx.run_until_parked();
    cx.executor().advance_clock(REMOVAL_WITHIN / 2);
    cx.run_until_parked();
    let told = said(cx, &view);
    assert!(told.contains("plugin notes removal: working"), "the first press's time is over, the second press's is not: {told}");
}
