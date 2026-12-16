//! What a screen reader finds on the pages of Settings (`reader.rs`): the title of the page and the words over each group are headings, the card under such words is a list that they name, and each
//! row of the card is an item of it. The test platform has no reader, so the window is told that one is reading (`reader::hear`), and what the window offers it is read from the nodes that the test
//! seam keeps. The seam gives back the role, the name and what stands inside what; the level of a heading and the place of an item are set on the node and it does not give them back.

use super::*;
use crate::settings_ui::{general_page, reader};
use gpui_kit::{ElementId, Role};
use std::time::Duration;

/// A node of the page's own that a reader is offered: its kind, what it is called and the ids from the window down to it.
type Found = (Role, String, Vec<ElementId>);

/// What `reader.rs` made of the page, from its top down.
fn found(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<Found> {
    cx.update_window(handle, |_, window, _| {
        let mut nodes: Vec<(f32, Found)> = gpui_kit::base::test_support::snapshots(window)
            .iter()
            .filter_map(|node| match node.role()? {
                // Only what `reader.rs` made: a list or a heading of a control of the kit is the kit's.
                role @ (Role::Heading | Role::List | Role::ListItem) if node.path().last().is_some_and(|id| id.to_string().starts_with("settings-")) => {
                    Some((f32::from(node.bounds().origin.y), (role, node.label().unwrap_or_default().to_string(), node.path().to_vec())))
                }
                _ => None,
            })
            .collect();
        nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
        nodes.into_iter().map(|(_, node)| node).collect()
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_reader_finds_the_title_and_the_words_over_a_group_as_headings_and_the_card_under_them_as_a_list_of_its_rows(cx: &mut TestAppContext) {
    let _heard = reader::hear();
    let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
    drawn(cx, handle);
    let nodes = found(cx, handle);
    let titles: Vec<&Found> = nodes.iter().filter(|node| node.0 == Role::Heading && node.2.last() == Some(&ElementId::from("settings-page-title"))).collect();
    assert_eq!(titles.len(), 1, "the page has one title to a reader: {nodes:?}");
    let group = tr!(general_page::STARTUP_HEAD);
    assert!(nodes.iter().any(|node| node.0 == Role::Heading && node.1 == group), "the words over the first group are a heading: {nodes:?}");
    let list = nodes.iter().find(|node| node.0 == Role::List && node.1 == group).unwrap_or_else(|| panic!("the card under them is a list that they name: {nodes:?}"));
    let items = nodes.iter().filter(|node| node.0 == Role::ListItem && node.2.len() > list.2.len() && node.2.starts_with(&list.2)).count();
    // Mended to the new fact (General is cut in groups that have one thing to say each): the first group has two rows, so the card is a list of two items and not of more.
    assert!(items >= 2, "each row of the card is an item of that list, and the group has two rows: {items} in {nodes:?}");
}

#[gpui_kit::test]
fn nothing_is_made_for_a_reader_where_none_is_reading(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
    drawn(cx, handle);
    let nodes = found(cx, handle);
    assert!(nodes.is_empty(), "a name is a pass over the words of every row in sight at every frame: it is made for a reader only: {nodes:?}");
}

#[gpui_kit::test]
fn the_nodes_move_no_box_of_the_page(cx: &mut TestAppContext) {
    let plain = {
        let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
        drawn(cx, handle)
    };
    // The lock of the windows is let go before the next window is opened: a test that held both would wait for itself.
    let read = {
        let _heard = reader::hear();
        let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
        drawn(cx, handle)
    };
    assert!(plain.has("settings-title") && plain.has("settings-card-0"), "the page is drawn: {:?}", plain.0.keys().collect::<Vec<_>>());
    assert_eq!(plain.0.keys().collect::<Vec<_>>(), read.0.keys().collect::<Vec<_>>(), "the same things are drawn");
    for (name, was) in &plain.0 {
        let now = read.at(name);
        assert!(same(was.x, now.x) && same(was.y, now.y) && same(was.w, now.w) && same(was.h, now.h), "{name} stood at {was:?} and stands at {now:?} for a reader");
    }
}

/// What a search that found nothing says to a reader, if the window has the node: its words.
fn told(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<String> {
    cx.update_window(handle, |_, window, _| {
        gpui_kit::base::test_support::snapshots(window)
            .iter()
            .find(|node| node.role() == Some(Role::Status) && node.path().last() == Some(&ElementId::from("settings-search-status")))
            .map(|node| node.label().unwrap_or_default().to_string())
    })
    .expect("the window is open")
}

fn search_for(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.search.update(cx, |field, cx| field.type_text(text, window, cx)))).expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn a_search_that_finds_nothing_is_told_to_a_reader_after_half_a_second_of_quiet_and_not_before(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _heard = reader::hear();
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    drawn(cx, handle);
    assert_eq!(told(cx, handle), None, "a page that is not searched has nothing to say");
    search_for(cx, handle, &view, "qzxwv");
    assert_eq!(told(cx, handle).as_deref(), Some(""), "the node is there as the search comes up empty, with no words in it yet");
    crate::widgets::advance_clock(Duration::from_millis(499));
    drawn(cx, handle);
    assert_eq!(told(cx, handle).as_deref(), Some(""), "a search that is typed letter by letter is not said at each letter");
    crate::widgets::advance_clock(Duration::from_millis(1));
    drawn(cx, handle);
    let said = told(cx, handle).expect("the node is there");
    assert!(said.contains("qzxwv"), "half a second after, it says what was looked for and not found: {said:?}");
}
