//! The yes on the card that turns a plugin on says which folder the card was made from (`PluginSummary::pin`), so that the host turns on that folder and no other. The yes carries the pin that the list had when the
//! card was made; a list that gives the plugin another pin while the card is up does not change what the card is for, and the host's refusal of the yes brings the card back; the card that comes back is made from the list
//! as it is then, and its yes carries that pin; a card that was left sends nothing and carries nothing into the next review; and a list with no pin (an older server's) is asked as it always was. Nothing is sent but the
//! yes of a person on a card.

use super::*;
use crate::plugin_proto::{PluginStatus, PluginSummary};
use crate::settings_ui::plugins_page::{PluginDo, READ_AGAIN_SETTLE};

/// A plugin that was installed and never turned on, as a list gives it with `pin`: the code of a plugin is the one thing of it that a pin tells, so a list that is made again for a plugin whose code was written
/// again is `fresh` with another pin and the same words.
fn fresh(id: &str, pin: Option<&str>) -> PluginSummary {
    PluginSummary {
        id: id.into(),
        name: format!("Plugin {id}"),
        description: "Shows open pull requests".into(),
        version: "1.2.0".into(),
        status: PluginStatus::Off,
        pin: pin.map(str::to_string),
        ..Default::default()
    }
}

fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, list: Vec<PluginSummary>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(list, true, cx))).unwrap();
}

/// The window says that the host did not turn `id` on.
fn refused(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &str) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.plugin_read_again(id, cx))).unwrap();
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

fn asking(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Option<String> {
    cx.update_window(handle, |_, _, cx| view.read(cx).plugins.asking.clone()).unwrap()
}

/// The pin that the open card carries for its yes.
fn carried(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Option<String> {
    cx.update_window(handle, |_, _, cx| view.read(cx).plugins.asked_pin.clone()).unwrap()
}

/// The card that came back has stood for a moment: the press that follows it is the person's own.
fn settle() {
    crate::widgets::advance_clock(READ_AGAIN_SETTLE + std::time::Duration::from_millis(1));
}

/// The card of `id` is opened by the press on its row and said yes to: the yes goes, and no card stands.
fn said_yes_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &str) {
    click(cx, handle, &format!("plugin-toggle-{id}"));
    click(cx, handle, "plugin-confirm");
    assert_eq!(asking(cx, handle, view), None);
}

/// The yes of a card that was made from a list with a pin.
fn yes_for(id: &str, pin: &str) -> PluginDo {
    PluginDo::EnableReviewed { id: id.into(), reviewed: pin.into() }
}

#[gpui_kit::test]
fn the_yes_on_a_card_names_the_folder_that_the_card_was_made_from(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, vec![fresh("new", Some("m1:r1"))]);
    drawn(cx, handle);
    click(cx, handle, "plugin-toggle-new");
    assert_eq!(carried(cx, handle, &view).as_deref(), Some("m1:r1"), "the card keeps the pin that it was made from");
    assert!(events.borrow().is_empty(), "a card that is up sends nothing: {:?}", events.borrow());
    click(cx, handle, "plugin-confirm");
    assert_eq!(*events.borrow(), vec![yes_for("new", "m1:r1")], "the host is told which folder the person was shown");
    assert_eq!(carried(cx, handle, &view), None, "and the card carries nothing once it is answered");
}

#[gpui_kit::test]
fn a_list_that_gives_the_plugin_another_pin_while_its_card_is_up_does_not_change_what_the_yes_is_for(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, vec![fresh("new", Some("m1:r1"))]);
    drawn(cx, handle);
    click(cx, handle, "plugin-toggle-new");

    // The code was written again and not a word of the card is different: the card stays, and the person has read it for the first folder, so that is what the yes is for. The host will not take it for the
    // folder that is there now, and the card comes back (`plugin_read_again`).
    tell(cx, handle, &view, vec![fresh("new", Some("m1:r2"))]);
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("new"), "no word that the card shows changed");
    assert_eq!(carried(cx, handle, &view).as_deref(), Some("m1:r1"), "and what it was read for did not follow the list");
    click(cx, handle, "plugin-confirm");
    assert_eq!(*events.borrow(), vec![yes_for("new", "m1:r1")]);
}

#[gpui_kit::test]
fn the_card_that_comes_back_after_a_refusal_is_made_from_the_list_as_it_is_then_and_its_yes_names_that_folder(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, vec![fresh("new", Some("m1:r1"))]);
    drawn(cx, handle);
    said_yes_to(cx, handle, &view, "new");
    assert_eq!(*events.borrow(), vec![yes_for("new", "m1:r1")]);

    // The code was written again before the yes came: the host looked at the folder, the list says the pin of what is there, and the refusal is told next. Not a word of the card is different, and it comes back.
    tell(cx, handle, &view, vec![fresh("new", Some("m1:r2"))]);
    refused(cx, handle, &view, "new");
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("new"));
    assert!(drawn(cx, handle).has("plugin-confirm-reread"), "the card says that it was changed");
    assert_eq!(carried(cx, handle, &view).as_deref(), Some("m1:r2"), "it is made from the list as it stands now");
    assert_eq!(*events.borrow(), vec![yes_for("new", "m1:r1")], "the card that came back sent nothing by itself");

    // The press of a person who has read it is a yes, and it names the folder that the card shows now and not the one that the refused yes was for.
    settle();
    click(cx, handle, "plugin-confirm");
    assert_eq!(*events.borrow(), vec![yes_for("new", "m1:r1"), yes_for("new", "m1:r2")]);
    assert_eq!(asking(cx, handle, &view), None);
}

#[gpui_kit::test]
fn a_card_that_was_left_sends_nothing_and_carries_nothing_into_the_next_review(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, vec![fresh("new", Some("m1:r1"))]);
    drawn(cx, handle);
    click(cx, handle, "plugin-toggle-new");
    click(cx, handle, "plugin-cancel");
    assert_eq!(asking(cx, handle, &view), None);
    assert_eq!(carried(cx, handle, &view), None, "a card that was left carries nothing");
    assert!(events.borrow().is_empty(), "a no sends nothing: {:?}", events.borrow());

    // The plugin was written again while the card was gone, and the person looks again: that review is of the folder that is there now, and not of the one that was left.
    tell(cx, handle, &view, vec![fresh("new", Some("m1:r2"))]);
    said_yes_to(cx, handle, &view, "new");
    assert_eq!(*events.borrow(), vec![yes_for("new", "m1:r2")]);
}

#[gpui_kit::test]
fn a_list_that_has_no_pin_is_asked_as_it_always_was(cx: &mut TestAppContext) {
    // A server of the build before the pin lists none, and the host of that build holds a yes to what it listed last: the yes says nothing of a folder, as it never did.
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, vec![fresh("old", None)]);
    drawn(cx, handle);
    said_yes_to(cx, handle, &view, "old");
    assert_eq!(*events.borrow(), vec![PluginDo::Enable("old".into())]);
}
