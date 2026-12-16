//! The master switch of remote control on the Agents page, in the group Access of the tab Workers & access (`build105`, t6): on to begin with, above the switch for helpers that it covers, a press
//! picks its own key; off, it says what it shuts, and what hangs on it is not drawn at all (`calm::dependents`), where it used to stand dimmed with a line that said why.

use super::agents_told::page_down_to;
use super::*;
use crate::settings_ui::teach_page::{BRING_FRONT, REMOTE_CONTROL, START_AGENTS};

/// The titles of the rows of the card (above More) and of More, in their order, and, for the row with this title, the words under it and whether a press anywhere on the row flips a
/// switch (the page tells it by the type of the row's control: a row of words has none).
fn row_in_page(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, title: &str) -> (Vec<&'static str>, Option<(Option<String>, bool)>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let mut rows: Vec<&Row> = Vec::new();
            for item in &items {
                match item {
                    Item::Row(row) => rows.push(row),
                    Item::Advanced(more) => rows.extend(more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None })),
                    _ => {}
                }
            }
            let found = rows.iter().find(|row| row.title == title).map(|row| (row.detail.as_ref().map(|(words, _)| words.to_string()), row.flip.is_some()));
            (rows.iter().map(|row| row.title).collect(), found)
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_master_switch_is_a_row_of_the_card_above_the_one_it_covers_and_on_to_begin_with_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The rows are on the tab Workers & access (the tabs of the Agents page), which is shown as a person shows it.
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    let (titles, master) = row_in_page(cx, handle, &view, REMOTE_CONTROL);
    let (words, flips) = master.expect("the master's row is there");
    let at = |title: &str| titles.iter().position(|one| *one == title).unwrap_or_else(|| panic!("no row {title:?} in {titles:?}"));
    assert!(at(REMOTE_CONTROL) < at(START_AGENTS), "the master, then what it covers: {titles:?}");
    assert_eq!(words.as_deref(), Some("Agents can start workers, bring a tab forward and use Cursio's tools in a Thread"));
    assert!(flips, "it is a switch");
    assert!(said(cx, &view).contains("remote control: on"), "{}", said(cx, &view));
    // What hangs on it is there while it is on, with its own words: the switch for workers in the card and the tab that an agent brings forward in More.
    let (_, start) = row_in_page(cx, handle, &view, START_AGENTS);
    let (start_words, start_flips) = start.expect("the row of the workers is there while the master is on");
    assert!(start_flips && start_words.is_some_and(|words| words.starts_with("Each agent can run up to")));
    let (_, focus) = row_in_page(cx, handle, &view, BRING_FRONT);
    let (focus_words, focus_flips) = focus.expect("the row of the tab that an agent brings forward is there while the master is on");
    assert!(focus_flips && focus_words.is_some_and(|words| words.starts_with("An agent can open a tab")));
    // A press turns it off and says only its own key.
    let boxes = page_down_to(cx, handle, &view, "remote-control");
    let body = boxes.at("settings-body");
    let switch = boxes.at("remote-control");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window: {body:?} {switch:?}");
    click(cx, handle, "remote-control");
    assert_eq!(*picked.borrow(), [Pick::RemoteControl(false)]);
}

#[gpui_kit::test]
fn with_the_master_off_it_says_what_it_shuts_and_what_hangs_on_it_is_not_drawn(cx: &mut TestAppContext) {
    // Read as the file is read: the two caps that the file says are on are shut by what `settled` does, and the page shows none of what hangs on the master.
    let config = Config::parse("remote_control = false\nagents_may_focus = true\n[orchestration]\nenabled = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    let (titles, master) = row_in_page(cx, handle, &view, REMOTE_CONTROL);
    let (words, flips) = master.expect("the master's row is there");
    assert!(flips && words.as_deref() == Some("No agent can start workers, bring a tab forward or use Cursio's tools"), "{words:?}");
    for title in [START_AGENTS, BRING_FRONT, "Workers open", "Close finished workers", "Worker depth", "Workers per agent"] {
        assert!(!titles.contains(&title), "{title}: a row that hangs on the master is not drawn while it is off: {titles:?}");
    }
    assert!(said(cx, &view).contains("remote control: off") && said(cx, &view).contains("agents may focus: off"), "{}", said(cx, &view));
    // The master's own press gives them back: it picks on.
    let boxes = page_down_to(cx, handle, &view, "remote-control");
    assert!(boxes.has("remote-control") && !boxes.has("agents-may-start") && !boxes.has("agents-may-focus"), "only the master is a switch now");
    click(cx, handle, "remote-control");
    assert_eq!(*picked.borrow(), [Pick::RemoteControl(true)]);
}
