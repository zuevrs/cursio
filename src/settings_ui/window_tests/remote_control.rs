//! The master switch of remote control on the Agents page, in the card of the page for every agent (`build105`, t6): on to begin with, above the two switches that it covers, a press
//! picks its own key; off, it says what it shuts, and the two switches it shuts say `Off` in place of a switch that would flip back by itself.

use super::agents_told::page_down_to;
use super::*;
use crate::settings_ui::teach_page::{REMOTE_CONTROL, SHUT_BY_MASTER};

/// The words under the row of the card (above More) with this title, and whether a press anywhere on the row flips a switch (the page tells it by the type
/// of the row's control: a row of words has none).
fn row_in_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, title: &str) -> (Vec<&'static str>, Option<String>, bool) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let row = rows.iter().find(|row| row.title == title).unwrap_or_else(|| panic!("no row {title:?} in {:?}", rows.iter().map(|row| row.title).collect::<Vec<_>>()));
            (rows.iter().map(|row| row.title).collect(), row.detail.as_ref().map(|(words, _)| words.to_string()), row.flip.is_some())
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_master_switch_is_a_row_of_the_card_above_the_two_it_covers_and_on_to_begin_with_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let (titles, words, flips) = row_in_more(cx, handle, &view, REMOTE_CONTROL);
    // Mended to the new fact: the card has the choice of the default agent first and then the note and the naming of tabs, and the master switch stands above the two switches that it covers.
    let at = |title: &str| titles.iter().position(|one| *one == title).unwrap_or_else(|| panic!("no row {title:?} in {titles:?}"));
    assert!(at(REMOTE_CONTROL) < at("Agents may start agents") && at("Agents may start agents") < at("Let agents bring a tab to the front"), "the master, then what it covers: {titles:?}");
    assert_eq!(words.as_deref(), Some("On: the settings below stand as you set them."));
    assert!(flips, "it is a switch");
    assert!(said(cx, &view).contains("remote control: on"), "{}", said(cx, &view));
    // The two switches that it covers are switches while it is on, with their own words.
    let (_, start_words, start_flips) = row_in_more(cx, handle, &view, "Agents may start agents");
    assert!(start_flips && start_words.is_some_and(|words| words.starts_with("Each agent may have up to")));
    let (_, focus_words, focus_flips) = row_in_more(cx, handle, &view, "Let agents bring a tab to the front");
    assert!(focus_flips && focus_words.is_some_and(|words| words.starts_with("Off: an agent can open a tab")));
    // A press turns it off and says only its own key.
    let boxes = page_down_to(cx, handle, &view, "remote-control");
    let body = boxes.at("settings-body");
    let switch = boxes.at("remote-control");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window: {body:?} {switch:?}");
    click(cx, handle, "remote-control");
    assert_eq!(*picked.borrow(), [Pick::RemoteControl(false)]);
}

#[gpui_kit::test]
fn with_the_master_off_it_says_what_it_shuts_and_the_two_it_shuts_are_words_and_not_switches(cx: &mut TestAppContext) {
    // Read as the file is read: the two caps that the file says are on are shut by what `settled` does, and the page shows them so.
    let config = Config::parse("remote_control = false\nagents_may_focus = true\n[orchestration]\nenabled = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
    let (picked, _listening) = listen(cx, &view);
    let (_, words, flips) = row_in_more(cx, handle, &view, REMOTE_CONTROL);
    let words = words.expect("the row has words under its title");
    assert!(flips && words.starts_with("Off:") && words.contains("whatever the settings below say"), "{words}");
    for title in ["Agents may start agents", "Let agents bring a tab to the front"] {
        let (_, words, flips) = row_in_more(cx, handle, &view, title);
        assert_eq!(words.as_deref(), Some(SHUT_BY_MASTER), "{title}");
        assert!(!flips, "{title}: a press on the row would write a key that nothing reads while the master is off");
    }
    assert!(said(cx, &view).contains("remote control: off") && said(cx, &view).contains("agents may focus: off"), "{}", said(cx, &view));
    // The master's own press gives them back: it picks on.
    let boxes = page_down_to(cx, handle, &view, "remote-control");
    assert!(boxes.has("remote-control") && !boxes.has("agents-may-start") && !boxes.has("agents-may-focus"), "only the master is a switch now");
    click(cx, handle, "remote-control");
    assert_eq!(*picked.borrow(), [Pick::RemoteControl(true)]);
}
