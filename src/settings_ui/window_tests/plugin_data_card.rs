//! The card that asks `Turn on "X"?` says what the plugin holds that runs, and only code gets the warning that code carries: a plugin that is data only (scenes that the window draws itself) has a sentence of
//! its own and the places that its manifest fills, Luau code and a program keep theirs, and a list that claims both data and code is told by the code. Every card keeps its Cancel and its Turn on, the one press
//! that enables. The tests read which parts are drawn and what the page says to a script, never the words of a sentence (a word of the window is not pinned).

use super::*;
use crate::plugin_host::{needs, places};
use crate::plugin_proto::{PluginKind, PluginStatus, PluginSummary};
use crate::settings_ui::plugins_page::PluginDo;

/// A plugin that was never turned on and declares `places`, as the list says it: what it is made of and whether the server calls it data only.
fn plugin(id: &str, kind: PluginKind, data_only: bool) -> PluginSummary {
    PluginSummary { id: id.into(), name: id.into(), status: PluginStatus::Off, kind, data_only, capabilities: vec!["places".into()], ..Default::default() }
}

fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, list: Vec<PluginSummary>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(list, true, cx))).unwrap();
}

/// The card is asked for as the press on the row asks for it (`plugin_flip`): nothing is sent, and what it was read for is kept.
fn ask(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &str) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.plugin_flip(id, true, cx))).unwrap();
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

/// The lines of the readout that are the card that is open: the list lines of every plugin are always in it, and a test of one card reads only these.
fn card_lines(told: &str) -> String {
    told.lines().filter(|line| line.trim_start().starts_with("plugins asking")).collect::<Vec<_>>().join("\n")
}

/// The sentences that say what runs, by the part that draws each: a card has the one that is for what its plugin holds and none of the others.
const SENTENCES: [&str; 3] = ["plugin-confirm-data", "plugin-confirm-runs", "plugin-confirm-luau"];

#[gpui_kit::test]
fn the_card_of_scenes_has_no_warning_of_code_and_every_other_kind_keeps_the_card_it_had(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    // (id, kind, said to be data only, the one sentence that its card has, where a script is told that the code runs, whether it is told only the places that a manifest fills)
    let kinds = [
        ("theme", PluginKind::Process, true, "plugin-confirm-data", Some("none"), true),
        ("code", PluginKind::Luau, false, "plugin-confirm-luau", Some("window"), false),
        ("script", PluginKind::Process, false, "plugin-confirm-runs", None, false),
        // A list that claims both is told by its code: a package of scenes and code is not the plugin that holds none.
        ("claims-both", PluginKind::Luau, true, "plugin-confirm-luau", Some("window"), false),
    ];
    tell(cx, handle, &view, kinds.iter().map(|(id, kind, data_only, ..)| plugin(id, *kind, *data_only)).collect());
    drawn(cx, handle);
    for (id, _, _, sentence, runs, scenes) in kinds {
        ask(cx, handle, &view, id);
        let boxes = drawn(cx, handle);
        assert!(boxes.has("plugin-confirm"), "{id}: the card is open; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
        let sentences: Vec<&str> = SENTENCES.into_iter().filter(|part| boxes.has(part)).collect();
        assert_eq!(sentences, [sentence], "{id}: the one sentence for what it holds; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
        assert!(boxes.has("plugin-cancel") && boxes.has("plugin-confirm"), "{id}: the card keeps the two buttons");
        assert!(boxes.has("plugin-confirm-places"), "{id}: it declared the word, so the places are said; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());

        let told = card_lines(&said(cx, &view));
        assert!(told.contains(&format!("plugins asking: turn on {id}")), "{id}: {told}");
        match runs {
            Some(word) => assert!(told.contains(&format!("plugins asking runs: {word}")), "{id}: a script reads where the code runs: {told}"),
            None => assert!(!told.contains("plugins asking runs"), "{id}: a program's card says what it always did: {told}"),
        }
        let said_places = places::words_of_places(scenes).join(", ");
        assert!(told.contains(&format!("plugins asking places: {said_places} ({})", needs::ENFORCED)), "{id}: {told}");
    }
    // The places that a manifest fills are some of the places that code may fill, so a card of scenes says fewer than the other cards do.
    assert!(places::words_of_places(true).len() < places::words_of_places(false).len());
}

#[gpui_kit::test]
fn the_card_of_scenes_asks_before_it_turns_anything_on_and_a_plugin_that_changed_asks_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let (events, _listening) = listen(cx, handle, &view);
    let theme = plugin("theme", PluginKind::Process, true);
    tell(cx, handle, &view, vec![theme.clone()]);
    drawn(cx, handle);
    assert!(said(cx, &view).contains("plugin theme waits: review access"), "a plugin of scenes waits for a look as any other does");

    // Cancel turns nothing on, and `Turn on` is the one press that sends `Enable`, for the plugin that the card is about.
    ask(cx, handle, &view, "theme");
    drawn(cx, handle);
    click(cx, handle, "plugin-cancel");
    assert!(events.borrow().is_empty(), "{:?}", events.borrow());
    ask(cx, handle, &view, "theme");
    drawn(cx, handle);
    assert!(events.borrow().is_empty(), "opening the card sends nothing: {:?}", events.borrow());
    click(cx, handle, "plugin-confirm");
    assert_eq!(*events.borrow(), vec![PluginDo::Enable("theme".into())]);

    // What changed since it was turned on is asked again, as it was: the manifest of the plugin is what an approval pins, and the card that was read for the old one is put away.
    let changed = PluginSummary { status: PluginStatus::NeedsApproval, ..theme.clone() };
    tell(cx, handle, &view, vec![changed.clone()]);
    drawn(cx, handle);
    assert!(said(cx, &view).contains("plugin theme waits: review access"), "a changed plugin waits for a look again");
    ask(cx, handle, &view, "theme");
    tell(cx, handle, &view, vec![PluginSummary { version: "2.0.0".into(), ..changed }]);
    let asking = cx.update_window(handle, |_, _, cx| view.read(cx).plugins.asking.clone()).unwrap();
    assert_eq!(asking, None, "the card was read for other words than the list now says");
}

#[gpui_kit::test]
fn a_card_that_was_read_for_a_program_is_put_away_when_the_list_says_the_plugin_is_data_only(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    tell(cx, handle, &view, vec![plugin("one", PluginKind::Process, false)]);
    ask(cx, handle, &view, "one");
    let asking = |cx: &mut TestAppContext| cx.update_window(handle, |_, _, cx| view.read(cx).plugins.asking.clone()).unwrap();
    assert_eq!(asking(cx).as_deref(), Some("one"));
    tell(cx, handle, &view, vec![plugin("one", PluginKind::Process, true)]);
    assert_eq!(asking(cx), None, "the sentence that was shown is not the one that is true now, so the next yes is for what is shown");
}
