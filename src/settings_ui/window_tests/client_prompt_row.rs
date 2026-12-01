//! The switch `Tell a Thread’s agent where it runs` of the Tools page, the last row of More (b1544): one row with the words that say what is sent, a switch
//! that is on until the file says `off`, one pick for a press on the switch or on the row's words, and a search that finds it by what a person types for
//! it. What the key does to a session is in `acp/tests/system_paragraph.rs`.

use super::tools_calm::{press_on, tools_window};
use super::*;
use crate::settings_ui::tools_page::{client_prompt_about, client_prompt_about_of};
use crate::vendors::VendorId;

const TITLE: &str = "Tell a Thread’s agent where it runs";

/// More is open: pressed open where it is shut, and left as it is where it is open already (a page that is shown again keeps its folds).
fn open_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    drawn(cx, handle);
    if said(cx, view).contains("more shut") {
        press_on(cx, handle, view, "settings-advanced-tools");
    }
    assert!(said(cx, view).contains("more open"), "{}", said(cx, view));
}

#[gpui_kit::test]
fn the_last_row_of_more_is_the_switch_with_the_words_that_say_what_is_sent(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Tools, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == "tools")) else {
                panic!("the page has More");
            };
            let Some(Item::Row(row)) = more.items.last() else { panic!("the last of More is a row") };
            assert_eq!(row.title, TITLE, "the words that the task asked for");
            let hint = row.detail.as_ref().map(|(words, colour)| (words.to_string(), *colour));
            // The one line under it says what is sent and to whom, and it is the line that the cards give (`client_prompt_about`): what it names is held below.
            assert_eq!(hint.as_ref().map(|(words, _)| words.clone()), Some(client_prompt_about()), "the one line under it is read from the cards");
            assert_eq!(hint.map(|(_, colour)| colour), Some(view.theme.text_dim), "in the colour of every hint");
            assert!(row.flip.is_some(), "a switch, so that a press on the row's words is a press on it");
            // The row before it is the other agent's switch of the fold: this one is beside it and not above the browser.
            let titles: Vec<&str> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
            assert_eq!(titles.iter().filter(|title| **title == TITLE).count(), 1, "one row: {titles:?}");
            assert_eq!(titles[titles.len() - 2], "Show Claude Code's limits", "{titles:?}");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn it_is_under_more_and_the_page_at_rest_says_nothing_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let rest = drawn(cx, handle);
    assert!(!rest.has("client-prompt"), "More is shut, so the page at rest is as it was");
    assert!(!said(cx, &view).contains("client prompt"), "{}", said(cx, &view));
    let open = press_on(cx, handle, &view, "settings-advanced-tools");
    assert!(open.has("client-prompt") && open.has("settings-row-tell-a-thread-s-agent-where-it-runs"), "{:?}", open.0.keys().collect::<Vec<_>>());
    assert!(said(cx, &view).contains("tools client prompt: on\n"), "{}", said(cx, &view));
    // The switch is a control of the size of every control of the page, and is inside the page's window once the page is taken down to it.
    let switch = open.at("client-prompt");
    assert!(switch.w >= 24.0 && switch.h >= 24.0, "{switch:?}");
}

#[gpui_kit::test]
fn the_switch_is_on_until_the_file_says_off_and_a_press_picks_the_other_end_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    open_more(cx, handle, &view);
    // The file says nothing: the switch is on, so a press turns it off.
    press_on(cx, handle, &view, "client-prompt");
    assert_eq!(*picked.borrow(), [Pick::ClientPrompt(false)]);
    // A press on the row's words is a press on the switch, once.
    press_on(cx, handle, &view, "settings-row-tell-a-thread-s-agent-where-it-runs");
    assert_eq!(*picked.borrow(), [Pick::ClientPrompt(false), Pick::ClientPrompt(false)], "the row's words are the switch's");
    // The file says it is off: a press turns it on, and the page says what the file says.
    let off = Config { client_prompt: config::ClientPrompt::Off, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).expect("the window is open");
    super::tools_calm::agents_stand(cx, handle, &view);
    open_more(cx, handle, &view);
    drawn(cx, handle);
    assert!(said(cx, &view).contains("tools client prompt: off\n"), "{}", said(cx, &view));
    press_on(cx, handle, &view, "client-prompt");
    assert_eq!(picked.borrow().last(), Some(&Pick::ClientPrompt(true)));
    assert_eq!(picked.borrow().len(), 3, "a press picks once");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_types_for_it_and_opens_more(cx: &mut TestAppContext) {
    for query in ["where it runs", "tell the agent", "system prompt", "paragraph"] {
        let (_guard, handle, view) = tools_window(cx, &Config::default());
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            });
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        let at = found
            .iter()
            .position(|(page, title, group)| *page == Page::Tools && *title == TITLE && *group == Some("tools"))
            .unwrap_or_else(|| panic!("{query:?} finds the row in More of the Tools page, and found {:?}", found.iter().map(|(page, title, _)| format!("{}/{title}", page.name())).collect::<Vec<_>>()));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
        let boxes = drawn(cx, handle);
        assert!(said(cx, &view).contains("more open"), "{query}: the result opens More: {}", said(cx, &view));
        assert!(boxes.has("client-prompt"), "{query}: the switch is drawn where the search went");
    }
}

/// Whether `name` stands in `words` as a name, with no letter or digit against it on either side (`Pi` is no part of `Pipe`).
fn names(words: &str, name: &str) -> bool {
    words.match_indices(name).any(|(at, _)| {
        let before = words[..at].chars().next_back();
        let after = words[at + name.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

// The line under the switch used to be typed (`Claude Code and Codex are told, when a Thread begins ...`), so it said less than was true: every agent of a Thread is told, and two
// of them in their system prompt. It is read from the table of the cards now (`vendors::delivery`, `ThreadWay`), and this holds WHICH agents it names, not its words (the old pin of the
// exact sentence is gone with the sentence).
#[test]
fn the_line_under_the_switch_names_the_agents_that_the_cards_say_take_the_briefing_as_their_system_prompt_and_no_other() {
    let words = client_prompt_about();
    for agent in VendorId::ALL {
        let card = agent.spec();
        assert_eq!(names(&words, card.display_name), card.delivery.takes_the_field(), "{}: {words}", card.key);
    }
    // Not typed: the page's source has no pair of names for this line, so the line follows the table when a card changes.
    assert!(!include_str!("../tools_page.rs").contains("Claude Code and Codex"), "the page types the two names");
}

#[test]
fn the_line_follows_the_table_it_is_given_by_name_for_one_two_or_none_and_leaves_no_hole() {
    let two = client_prompt_about_of(&["Alpha", "Beta"]);
    assert!(two.contains(&crate::firstrun::and_list(&["Alpha", "Beta"])), "the names reach the line joined as every list of names is: {two}");
    let one = client_prompt_about_of(&["Alpha"]);
    assert!(names(&one, "Alpha") && !names(&one, "Beta"), "{one}");
    let none = client_prompt_about_of(&[]);
    assert!(!names(&none, "Alpha") && none != one && none != two, "no name where the table has none: {none}");
    for line in [&two, &one, &none] {
        assert!(!line.contains('{') && !line.contains('}'), "a hole is left in the line: {line}");
    }
}
