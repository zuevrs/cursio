//! The two caps on the Worktrees of Tasks in Settings, Projects (b3715): two stepper rows after the rows of the clean-up of merged Tasks, off until the file says a number, a press
//! up from Off says the first number of its own key and a press down from the first number says Off, and the search finds each by the words a person would use. What the caps do
//! is in `worktree/cap_tests.rs` and `workspace/auto_cap_tests.rs`.

use super::notify_buttons::reach;
use super::*;
use crate::settings_ui::cap_rows::{GB_STEPS, count_about, count_title, gb_about, gb_title};

fn config(count: u32, gb: u32) -> Config {
    Config::parse(&format!("worktree_max_count = {count}\nworktree_max_gb = {gb}\n")).expect("a config")
}

/// The name of the box that a row's title has, as the scripts read it.
fn row_of(title: &str) -> String {
    format!("settings-row-{}", crate::probe::slug(title, || "row".to_string()))
}

/// What the search lists for what is typed in it: the page and the title of each row it found.
fn search_titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, &'static str)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(typed, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, title, _)| (*page, *title)).collect())
}

#[gpui_kit::test]
fn the_two_rows_follow_the_clean_up_rows_with_their_words_and_the_steppers_are_named_for_the_scripts(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let boxes = reach(cx, handle, &view, "worktree-max-gb-up");
    let (by_count, by_room) = (row_of(count_title()), row_of(gb_title()));
    for name in [by_count.as_str(), by_room.as_str(), "worktree-max-count-down", "worktree-max-count-up", "worktree-max-gb-down", "worktree-max-gb-up"] {
        assert!(boxes.has(name), "{name} is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let (clean, count, room) = (boxes.at("settings-row-clean-up-merged-tasks"), boxes.at(&by_count), boxes.at(&by_room));
    assert!(clean.y < count.y && count.y < room.y, "after the clean-up row, the number of Worktrees first and then the room: {clean:?} {count:?} {room:?}");
    let (body, up) = (boxes.at("settings-body"), boxes.at("worktree-max-gb-up"));
    assert!(up.y >= body.y && up.bottom() <= body.bottom() + 1.0, "the last control is in the page's window once the page is taken down to it: {body:?} {up:?}");
    // Each stepper has its two buttons, the one that goes down before the one that goes up, and each stands in the row that is its own: the first above the second row's title and the
    // second below the first row's.
    for id in ["worktree-max-count", "worktree-max-gb"] {
        let (down, up) = (boxes.at(&format!("{id}-down")), boxes.at(&format!("{id}-up")));
        assert!(down.right() <= up.x, "{id}: the arrow down is before the arrow up: {down:?} {up:?}");
    }
    assert!(boxes.at("worktree-max-count-up").y < room.y && boxes.at("worktree-max-gb-up").y > count.y, "each stepper is in its own row: {count:?} {room:?}");
}

#[gpui_kit::test]
fn the_rows_say_off_until_the_file_says_a_number_and_then_what_the_cap_does_and_leaves_alone(cx: &mut TestAppContext) {
    for (count, gb) in [(0, 0), (25, 0), (0, 50), (25, 50)] {
        let (_guard, handle, view) = settings_window(cx, Page::Projects, &config(count, gb));
        let table = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.searchable_of(Page::Projects))).unwrap();
        let line_of = |title: &str| table.iter().find(|entry| entry.0 == title).map(|entry| entry.1.clone()).unwrap_or_else(|| panic!("{title} is in the table: {table:?}"));
        assert_eq!(line_of(count_title()), count_about(count), "{count} {gb}");
        assert_eq!(line_of(gb_title()), gb_about(gb), "{count} {gb}");
        let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Projects, window, cx))).unwrap();
        let under = |title: &str| {
            items
                .iter()
                .find_map(|item| match item {
                    Item::Row(row) if row.title == title => row.detail.as_ref().map(|(text, _)| text.to_string()),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("the row {title} has a line under its title"))
        };
        assert_eq!(under(count_title()), line_of(count_title()), "the row and the search say the same words");
        assert_eq!(under(gb_title()), line_of(gb_title()), "the row and the search say the same words");
        // What the words are is the table's: a cap that is on says its own number, and one that is off has none to say.
        assert_eq!(under(count_title()).contains(&count.to_string()), count > 0, "{}", under(count_title()));
        assert_eq!(under(gb_title()).contains(&gb.to_string()), gb > 0, "{}", under(gb_title()));
        // The script's page says nothing of a cap that is off, so that what it said before is what it says now, and says each cap that is on.
        let seen = said(cx, &view);
        assert_eq!(seen.contains("worktrees: at most "), count > 0 || gb > 0, "{seen}");
        assert_eq!(seen.contains(&format!("worktrees: at most {count} for each project")), count > 0, "{seen}");
        assert_eq!(seen.contains(&format!("worktrees: at most {gb} GB together")), gb > 0, "{seen}");
    }
}

#[gpui_kit::test]
fn a_press_up_from_off_says_the_first_number_of_its_own_key_and_a_press_down_from_it_says_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    reach(cx, handle, &view, "worktree-max-gb-up");
    // Off is the first step: there is nothing below it, and a press on the arrow that is not for anything says nothing.
    click(cx, handle, "worktree-max-count-down");
    click(cx, handle, "worktree-max-gb-down");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    click(cx, handle, "worktree-max-count-up");
    click(cx, handle, "worktree-max-gb-up");
    assert_eq!(*picked.borrow(), [Pick::WorktreeMaxCount(5), Pick::WorktreeMaxGb(5)], "each press says only its own number of its own key");

    // The file says 5 and 5: a press down says Off (the key is `0`, as the file says it), and a press up says the next step.
    let on = config(5, 5);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    reach(cx, handle, &view, "worktree-max-gb-up");
    click(cx, handle, "worktree-max-count-down");
    click(cx, handle, "worktree-max-gb-up");
    assert_eq!(picked.borrow()[2..], [Pick::WorktreeMaxCount(0), Pick::WorktreeMaxGb(10)]);

    // A number that was written by hand and is not a step still has a step on each side of it.
    let by_hand = config(8, 30);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&by_hand, ThemeChoice::Auto, cx))).unwrap();
    reach(cx, handle, &view, "worktree-max-gb-up");
    click(cx, handle, "worktree-max-count-up");
    click(cx, handle, "worktree-max-gb-down");
    assert_eq!(picked.borrow()[4..], [Pick::WorktreeMaxCount(10), Pick::WorktreeMaxGb(25)]);

    // The top step has nothing above it.
    let top = config(100, *GB_STEPS.last().unwrap());
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&top, ThemeChoice::Auto, cx))).unwrap();
    reach(cx, handle, &view, "worktree-max-gb-up");
    click(cx, handle, "worktree-max-count-up");
    click(cx, handle, "worktree-max-gb-up");
    assert_eq!(picked.borrow().len(), 6, "no press at the top of a stepper picks anything: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_search_finds_each_row_by_the_words_a_person_would_use(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["cap", "disk space", "worktrees", "delete"] {
        let found = search_titles(cx, handle, &view, typed);
        for title in [count_title(), gb_title()] {
            assert!(found.iter().any(|(page, found)| *page == Page::Projects && *found == title), "{typed} finds {title}: {found:?}");
        }
    }
    let found = search_titles(cx, handle, &view, "gigabytes");
    assert!(found.iter().any(|(page, title)| *page == Page::Projects && *title == gb_title()), "{found:?}");
}
