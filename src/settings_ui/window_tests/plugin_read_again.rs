//! The host would not take a yes to turn a plugin on because its folder was written again after the card was read, and the window tells the page (`SettingsView::plugin_read_again`). The card of that
//! plugin comes back, read from the list as it stands now and saying so; a card that a person is reading is never taken from them, a plugin that has nothing to turn on gets no card, and the words
//! of one card are never on another. Nothing is sent but the yes that a person presses on the card that came back.

use super::*;
use crate::plugin_proto::{PluginStatus, PluginSummary};
use crate::settings_ui::plugins_page::{PluginDo, READ_AGAIN_SETTLE};

/// A plugin that was installed and never turned on: off, not approved.
fn fresh(id: &str) -> PluginSummary {
    PluginSummary {
        id: id.into(),
        name: format!("Plugin {id}"),
        description: "Shows open pull requests".into(),
        version: "1.2.0".into(),
        status: PluginStatus::Off,
        source: Some("acme/tool @ 0123456".into()),
        capabilities: vec!["panes.read".into()],
        declares_said: true,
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

/// The card that came back has stood for a moment: the press that follows it is the person's own.
fn settle() {
    crate::widgets::advance_clock(READ_AGAIN_SETTLE + std::time::Duration::from_millis(1));
}

/// The lines of the readout that are the card that is open.
fn card_lines(told: &str) -> String {
    told.lines().filter(|line| line.trim_start().starts_with("plugins asking")).collect::<Vec<_>>().join("\n")
}

/// The card of `id` is opened by the press on its row and said yes to: `Enable` goes, and no card stands.
fn said_yes_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &str) {
    click(cx, handle, &format!("plugin-toggle-{id}"));
    click(cx, handle, "plugin-confirm");
    assert_eq!(asking(cx, handle, view), None);
}

#[gpui_kit::test]
fn a_yes_that_the_host_held_back_brings_the_card_back_as_the_plugin_is_now_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, vec![fresh("new")]);
    drawn(cx, handle);
    said_yes_to(cx, handle, &view, "new");
    assert_eq!(*events.borrow(), vec![PluginDo::Enable("new".into())]);

    // The host looked at the folder again and says what is there now (another version and other words); its refusal is told next.
    tell(cx, handle, &view, vec![PluginSummary { version: "1.3.0".into(), description: "Other words about itself".into(), ..fresh("new") }]);
    assert_eq!(asking(cx, handle, &view), None, "a list does not bring a card up");
    refused(cx, handle, &view, "new");
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("new"));
    let boxes = drawn(cx, handle);
    for name in ["plugin-confirm-reread", "plugin-confirm-version", "plugin-confirm-about", "plugin-confirm", "plugin-cancel"] {
        assert!(boxes.has(name), "{name} is not drawn; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let told = said(cx, &view);
    let card = card_lines(&told);
    assert!(card.contains("plugins asking: turn on new") && card.contains("plugins asking version: 1.3.0"), "the card is read from the list as it stands now: {card}");
    assert!(card.contains("plugins asking reread: "), "and says that it was changed: {card}");
    assert_eq!(*events.borrow(), vec![PluginDo::Enable("new".into())], "the card sends nothing by itself coming back");

    // Its yes is the person's own, for what is shown.
    settle();
    click(cx, handle, "plugin-confirm");
    assert_eq!(*events.borrow(), vec![PluginDo::Enable("new".into()), PluginDo::Enable("new".into())]);
    assert_eq!(asking(cx, handle, &view), None);
}

#[gpui_kit::test]
fn the_card_that_came_back_is_left_by_cancel_and_neither_a_list_nor_a_new_look_brings_its_words_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    let moved = PluginSummary { version: "1.3.0".into(), ..fresh("new") };
    tell(cx, handle, &view, vec![fresh("new")]);
    said_yes_to(cx, handle, &view, "new");
    tell(cx, handle, &view, vec![moved.clone()]);
    refused(cx, handle, &view, "new");
    assert!(drawn(cx, handle).has("plugin-confirm-reread"));

    click(cx, handle, "plugin-cancel");
    assert_eq!(asking(cx, handle, &view), None);
    // The host's list comes again, and again: the card stays away, for it was left.
    tell(cx, handle, &view, vec![moved.clone()]);
    tell(cx, handle, &view, vec![PluginSummary { pid: Some(7), ..moved.clone() }]);
    assert_eq!(asking(cx, handle, &view), None);
    assert_eq!(card_lines(&said(cx, &view)), "", "{}", said(cx, &view));
    assert_eq!(*events.borrow(), vec![PluginDo::Enable("new".into())], "cancel sent nothing");

    // A press on the row is a new review: the card as the plugin is, with none of the words of the one that was left.
    click(cx, handle, "plugin-toggle-new");
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("new"));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm") && !boxes.has("plugin-confirm-reread"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let card = card_lines(&said(cx, &view));
    assert!(card.contains("plugins asking version: 1.3.0") && !card.contains("reread"), "{card}");
}

#[gpui_kit::test]
fn a_refusal_brings_the_card_back_again_each_time_it_comes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, vec![fresh("new")]);
    said_yes_to(cx, handle, &view, "new");
    for version in ["1.3.0", "1.4.0", "1.5.0"] {
        tell(cx, handle, &view, vec![PluginSummary { version: version.into(), ..fresh("new") }]);
        refused(cx, handle, &view, "new");
        assert_eq!(asking(cx, handle, &view).as_deref(), Some("new"), "{version}");
        assert!(drawn(cx, handle).has("plugin-confirm-reread"), "{version}");
        assert!(card_lines(&said(cx, &view)).contains(&format!("plugins asking version: {version}")), "{version}");
        settle();
        click(cx, handle, "plugin-confirm");
    }
    assert_eq!(events.borrow().len(), 4, "a yes each time, and the person's own: {:?}", events.borrow());
}

#[gpui_kit::test]
fn a_plugin_that_has_nothing_to_turn_on_gets_no_card_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    let running = PluginSummary { status: PluginStatus::Running, enabled: true, approved: true, ..fresh("busy") };
    let shipped = PluginSummary { included: true, approved: true, ..fresh("shipped") };
    let too_new = PluginSummary { cannot_turn_on: Some("needs a newer Cursio".into()), ..fresh("newer") };
    let broken = PluginSummary { status: PluginStatus::Invalid("line 1: nothing".into()), ..fresh("broken") };
    tell(cx, handle, &view, vec![running, shipped, too_new, broken, fresh("waits")]);
    for id in ["busy", "shipped", "newer", "broken", "gone"] {
        refused(cx, handle, &view, id);
        assert_eq!(asking(cx, handle, &view), None, "{id}");
    }
    assert!(!drawn(cx, handle).has("plugin-confirm-reread"));
    // A plugin that waits for a look is the one that gets its card back.
    refused(cx, handle, &view, "waits");
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("waits"));
    assert!(events.borrow().is_empty(), "{:?}", events.borrow());
}

#[gpui_kit::test]
fn a_card_that_a_person_is_reading_is_not_taken_by_the_refusal_of_another_plugin(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, vec![fresh("first"), fresh("second")]);
    drawn(cx, handle);
    click(cx, handle, "plugin-toggle-second");
    refused(cx, handle, &view, "first");
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("second"), "the card of the second plugin stays");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("plugin-confirm-reread"), "no word of the first plugin's refusal is on it");
    assert_eq!(card_lines(&said(cx, &view)).lines().next(), Some("  plugins asking: turn on second"));
    // The card that asks about taking a plugin away is left as it is too.
    click(cx, handle, "plugin-cancel");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.plugin_ask_remove("second", cx))).unwrap();
    refused(cx, handle, &view, "first");
    assert_eq!(asking(cx, handle, &view), None, "the card that asks to remove stands");
    assert!(said(cx, &view).contains("plugins asking: remove second"), "{}", said(cx, &view));
    assert!(events.borrow().is_empty(), "{:?}", events.borrow());
}

#[gpui_kit::test]
fn the_words_of_the_card_that_came_back_are_on_that_plugin_s_card_only(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, vec![fresh("first"), fresh("second")]);
    said_yes_to(cx, handle, &view, "first");
    tell(cx, handle, &view, vec![PluginSummary { version: "1.3.0".into(), ..fresh("first") }, fresh("second")]);
    refused(cx, handle, &view, "first");
    assert!(drawn(cx, handle).has("plugin-confirm-reread"));

    // The person chooses the second plugin instead: its card is a fresh review and says nothing of the first one's refusal.
    click(cx, handle, "plugin-toggle-second");
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("second"));
    assert!(!drawn(cx, handle).has("plugin-confirm-reread"));
    assert!(!said(cx, &view).contains("reread"), "{}", said(cx, &view));
    click(cx, handle, "plugin-confirm");
    assert_eq!(*events.borrow(), vec![PluginDo::Enable("first".into()), PluginDo::Enable("second".into())], "a yes on the second card is for the second plugin alone");

    // The first plugin chosen again is a fresh review too.
    click(cx, handle, "plugin-toggle-first");
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("first"));
    assert!(!drawn(cx, handle).has("plugin-confirm-reread"), "what the refusal said is not on the next look");
}

#[gpui_kit::test]
fn a_card_that_came_back_is_put_away_when_the_plugin_is_written_once_more_or_goes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, vec![fresh("new")]);
    said_yes_to(cx, handle, &view, "new");
    tell(cx, handle, &view, vec![PluginSummary { version: "1.3.0".into(), ..fresh("new") }]);
    refused(cx, handle, &view, "new");
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("new"));

    // Words that the card does not show leave it, and words that it does put it away, as for any card: a yes is only ever for what was shown.
    tell(cx, handle, &view, vec![PluginSummary { version: "1.3.0".into(), pid: Some(3), ..fresh("new") }]);
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("new"));
    tell(cx, handle, &view, vec![PluginSummary { version: "1.4.0".into(), ..fresh("new") }]);
    assert_eq!(asking(cx, handle, &view), None);
    assert_eq!(card_lines(&said(cx, &view)), "");

    // And a plugin that was taken away takes its card with it.
    tell(cx, handle, &view, vec![PluginSummary { version: "1.4.0".into(), ..fresh("new") }]);
    refused(cx, handle, &view, "new");
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("new"));
    tell(cx, handle, &view, Vec::new());
    assert_eq!(asking(cx, handle, &view), None);
    assert_eq!(events.borrow().len(), 1, "{:?}", events.borrow());
}

#[gpui_kit::test]
fn a_press_that_follows_the_refused_one_at_once_is_not_a_yes_on_the_card_that_came_back(cx: &mut TestAppContext) {
    // The clock stands still until the test moves it, so that "at once" does not depend on how busy the machine is.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    tell(cx, handle, &view, vec![fresh("new")]);
    said_yes_to(cx, handle, &view, "new");
    tell(cx, handle, &view, vec![PluginSummary { version: "1.3.0".into(), ..fresh("new") }]);
    refused(cx, handle, &view, "new");
    assert!(drawn(cx, handle).has("plugin-confirm-reread"));

    // The second click of a double click, or a key still held down, finds the card that has only just come back: it is not read, and the press is not a yes.
    click(cx, handle, "plugin-confirm");
    assert_eq!(asking(cx, handle, &view).as_deref(), Some("new"), "the card stays");
    assert_eq!(*events.borrow(), vec![PluginDo::Enable("new".into())], "only the first yes was sent");

    // The press that comes when the card has stood for a moment is a yes, and it is the person's own.
    settle();
    click(cx, handle, "plugin-confirm");
    assert_eq!(asking(cx, handle, &view), None);
    assert_eq!(*events.borrow(), vec![PluginDo::Enable("new".into()), PluginDo::Enable("new".into())]);
}
