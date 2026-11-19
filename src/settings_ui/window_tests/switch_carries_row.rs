//! The choice `When I switch agent, carry` of the Agents page (`build126_menus_and_cards_plain`, t4): three words in a pill, `Everything`, `Summary` and
//! `Plan`, in the fold `More` after `Let idle Threads sleep` (the last of a Thread's own choices), a press that picks one (`Pick::SwitchCarries`, which
//! writes `switch_carries`), and words under the title that say what each does and that the door of a hand-off chooses for one Thread. The list of agents
//! in a Thread has no switch of this level any more (it says what a choice carries in one line at its foot), so this row and the door are where the level
//! is chosen. That the search finds it is the lock-step test of `searchable_of`. Nothing is started and nothing is written.

use super::*;
use crate::config::SwitchCarries;

#[gpui_kit::test]
fn the_choice_is_a_row_of_more_after_the_sleep_and_says_what_goes_along_and_where_one_thread_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let titles: Vec<&str> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
            let sleep = titles.iter().position(|title| *title == "Let idle Threads sleep").expect("the row of the sleep");
            let carries: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "When I switch agent, carry").map(|(at, _)| at).collect();
            assert_eq!(carries, vec![sleep + 1], "one row, right after the sleep, which keeps the place the other pins give it: {titles:?}");
            let Some(Item::Row(row)) = more.items.iter().find(|item| matches!(item, Item::Row(row) if row.title == "When I switch agent, carry")) else { unreachable!() };
            let words = row.detail.as_ref().map(|(words, _)| words.to_string()).unwrap_or_default();
            // MENDED to the new fact (his A1013d, `pack_cards_text_walls_1119`): the words said again what the three choices beside them say (all of it, a summary, a plan only) and were five lines; they say what the
            // choices do not, what a Summary holds and that the palette's hand-off chooses for one Thread.
            for part in ["Summary includes the changes", "hand-off chooses for one Thread"] {
                assert!(words.contains(part), "the words under the title say {part}: {words}");
            }
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_a_word_that_is_not_chosen_picks_it_and_the_file_decides_which_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-switch-carries-summary");
    assert!(boxes.has("settings-row-when-i-switch-agent--carry"), "the row's title is named for the scripts: {:?}", boxes.0.keys().filter(|name| name.contains("switch")).collect::<Vec<_>>());
    for word in ["settings-switch-carries-everything", "settings-switch-carries-summary", "settings-switch-carries-plan"] {
        assert!(boxes.has(word), "{word} is drawn: {:?}", boxes.0.keys().filter(|name| name.contains("carries")).collect::<Vec<_>>());
    }
    // The file says nothing, which is everything: a press on Summary picks it.
    click(cx, handle, "settings-switch-carries-summary");
    assert_eq!(*picked.borrow(), [Pick::SwitchCarries(SwitchCarries::Summary)]);
    // The file says summary: a press on Plan picks that.
    let summary = Config { switch_carries: Some(SwitchCarries::Summary), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&summary, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-switch-carries-plan");
    click(cx, handle, "settings-switch-carries-plan");
    assert_eq!(picked.borrow().last(), Some(&Pick::SwitchCarries(SwitchCarries::Plan)));
}
