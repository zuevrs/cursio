//! The choice `When I switch agent, carry` of the Agents page (`build126_menus_and_cards_plain`, t4): three words in a pill, `Everything`, `Summary` and
//! `Plan`, on the tab Thread in view (the choices of what a Thread does with a message and with another agent), a press that picks one (`Pick::SwitchCarries`, which
//! writes `switch_carries`), and words under the title that say what each does and that the door of a hand-off chooses for one Thread. The list of agents
//! in a Thread has no switch of this level any more (it says what a choice carries in one line at its foot), so this row and the door are where the level
//! is chosen. That the search finds it is the lock-step test of `searchable_of`. Nothing is started and nothing is written.

use super::*;
use crate::config::SwitchCarries;

#[gpui_kit::test]
fn the_choice_is_a_row_of_the_tab_thread_and_says_what_goes_along_and_where_one_thread_is_chosen(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the row is in view on the tab Thread and no fold holds it. DELETED (a pin of place): that it stood right after the sleep of idle tabs, which is a row of another group now.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            assert!(!items.iter().any(|item| matches!(item, Item::Advanced(_))), "the tab Thread has no fold");
            let carries = items.iter().filter(|item| matches!(item, Item::Row(row) if row.title == "Switching agents")).count();
            assert_eq!(carries, 1, "one row, titled Switching agents");
            let Some(Item::Row(row)) = items.iter().find(|item| matches!(item, Item::Row(row) if row.title == "Switching agents")) else { unreachable!() };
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
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-switch-carries-summary");
    assert!(boxes.has("settings-row-switching-agents"), "the row's title is named for the scripts: {:?}", boxes.0.keys().filter(|name| name.contains("switch")).collect::<Vec<_>>());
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
