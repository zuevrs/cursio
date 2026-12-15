//! What the search of the settings promises, as logic: the page and the row that a hit names are the ones that a press on it goes to and lights, for every line of a table of what a person types
//! (`search_lands.tsv`) and for every row of the table of rows (`rows.tsv`); a hit says under its name the line that its row says on its page; and the name of a section that a page asks for is
//! drawn once. Nothing here pins a size, a colour or a gap.

use super::*;
use crate::settings_ui::rows;

/// What is typed, the page it means and the row, one line each, with a tab between them.
const TABLE: &str = include_str!("search_lands.tsv");

/// Picks the hit that is named by `page`, `title` and `group` the way a press on its line does, and says what the window tells of the window then.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, hit: (Page, &'static str, Option<&'static str>)) -> String {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.results_shown = vec![hit];
            view.open_result(0, window, cx);
        })
    })
    .expect("the window is open");
    said(cx, view)
}

/// Types `typed` into the search and draws what is found: the pages and rows of the lines, in the order that they stand.
fn search(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, &'static str)> {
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
fn what_is_typed_in_the_table_finds_its_row_and_a_press_on_the_hit_goes_to_that_page_and_lights_that_row(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let (handle, view) = settings_window_held(cx, Page::General, &super::setting_doors::everything_on());
    let (mut wrong, mut tried) = (Vec::new(), 0);
    for line in TABLE.lines().filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let cells: Vec<&str> = line.split('\t').collect();
        let &[typed, page, title] = &cells[..] else { panic!("a line of the table is what is typed, the page and the row: {line:?}") };
        let page = Page::ALL.iter().copied().find(|known| known.name() == page).unwrap_or_else(|| panic!("{page} is no page"));
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        tried += 1;
        let Some(hit) = found.iter().find(|hit| hit.title == title) else {
            wrong.push(format!("{typed:?} does not find {title}"));
            continue;
        };
        if hit.page != page {
            wrong.push(format!("{typed:?} finds {title} on {}, not on {}", hit.page.name(), page.name()));
            continue;
        }
        let told = pick(cx, handle, &view, (hit.page, hit.title, hit.group));
        if !told.contains(&format!("  lit: {title} on {}\n", page.name())) {
            wrong.push(format!("{typed:?}: a press on {title} does not light it on {}: {told}", page.name()));
        }
        if let Some(group) = hit.group.filter(|group| !told.contains(group)) {
            wrong.push(format!("{typed:?}: {title} is behind {group}, which a press on it does not open"));
        }
    }
    assert!(tried >= 30 && wrong.is_empty(), "{tried} tried; {wrong:#?}");
}

#[gpui_kit::test]
fn the_hit_of_every_row_of_the_table_of_rows_names_its_page_and_its_group_and_a_press_lights_the_row(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let config = super::setting_doors::everything_on();
    let (handle, view) = settings_window_held(cx, Page::General, &config);
    let doors = rows::listed_for(&config);
    // The three settings of the plans stand on the card of an agent that tells a plan, and behind More of the list where none does: the table has the second place, and which one a Mac has
    // depends on the agents that it has. Where they stand on the cards their own tests hold the landing (`plan_settings_on_card.rs`), and they are left out here.
    let on_cards = cx.update(|cx| view.read(cx).plan_settings_on_cards());
    let plan_rows = [subscriptions_page::SHOW_LEFT, subscriptions_page::IN_LIST, subscriptions_page::TASK_BUDGET];
    let (mut wrong, mut tried) = (Vec::new(), 0);
    for door in &doors {
        // Mended to the new fact: a row that is compiled for a Mac alone (`Text smoothing`) has no hit on another system, though the table of doors, which is the file that a Mac makes, lists it
        // there all the same (`setting_doors::A_MACS`, which the other tests of the doors leave out the same way).
        if cfg!(not(target_os = "macos")) && super::setting_doors::A_MACS.iter().any(|line| line.ends_with(door.title)) {
            continue;
        }
        let found = cx.update(|cx| view.read(cx).found_rows(door.title));
        let Some(hit) = found.iter().find(|hit| hit.title == door.title) else {
            wrong.push(format!("{} / {} is not found by its name", door.page.name(), door.title));
            continue;
        };
        // A title that another page has too (a command of the keyboard that is called as a setting is) is known by the first of the pages, and its hit is that page's row of the name.
        if hit.page != door.page {
            continue;
        }
        if on_cards && plan_rows.contains(&door.title) {
            continue;
        }
        if hit.group != door.group {
            wrong.push(format!("{} / {} is behind {:?} on its page and its hit says {:?}", door.page.name(), door.title, door.group, hit.group));
            continue;
        }
        tried += 1;
        let told = pick(cx, handle, &view, (hit.page, hit.title, hit.group));
        if !told.contains(&format!("  lit: {} on {}\n", hit.title, hit.page.name())) {
            wrong.push(format!("{} / {}: a press on the hit does not light the row: {told}", hit.page.name(), hit.title));
        }
        if let Some(group) = hit.group.filter(|group| !told.contains(group)) {
            wrong.push(format!("{} / {} is behind {group}, which a press on the hit does not open", hit.page.name(), hit.title));
        }
    }
    assert!(tried > 200 && wrong.is_empty(), "{tried} tried of {}; {wrong:#?}", doors.len());
}

#[gpui_kit::test]
fn a_hit_says_under_its_name_the_line_its_row_says_and_a_row_that_says_none_has_no_line(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let (handle, view) = settings_window_held(cx, Page::General, &Config::default());
    let (mut with, mut without) = (0, 0);
    for typed in ["launch", "sound", "worktree", "contrast", "tab"] {
        let shown = search(cx, handle, &view, typed);
        let boxes = drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        for (at, (page, title)) in shown.iter().enumerate() {
            let hit = found.iter().find(|hit| hit.page == *page && hit.title == *title).expect("what is shown was found");
            // A page that was found by what it is for says its words at the end of its line, where a row's page would stand.
            let says = hit.title != hit.page.title() && !hit.detail.trim().is_empty();
            let line = format!("settings-result-{at}-line");
            assert_eq!(boxes.has(&line), says, "{typed:?}: {page:?} / {title} says {:?} on its page", hit.detail);
            if says {
                with += 1;
                let (row, words) = (boxes.at(&format!("settings-result-{at}")), boxes.at(&line));
                assert!(words.y >= row.y && words.bottom() <= row.bottom() + 0.5, "{title}: {words:?} is not inside its row {row:?}");
            } else {
                without += 1;
            }
        }
    }
    assert!(with >= 5 && without >= 1, "rows with a line and rows with none were both looked at: {with} {without}");
}

#[gpui_kit::test]
fn the_name_of_a_section_that_a_page_asks_for_is_drawn_and_no_page_asks_for_one_twice(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let (mut asked, mut wrong) = (0, Vec::new());
    for config in [Config::default(), super::setting_doors::everything_on()] {
        let (handle, view) = settings_window_held(cx, Page::General, &config);
        for page in Page::ALL {
            let heads: Vec<&'static str> = cx
                .update_window(handle, |_, window, cx| {
                    view.update(cx, |view, cx| {
                        view.go(page, window, cx);
                        view.items(page, window, cx).iter().filter_map(|item| if let Item::Heading(title) = item { Some(*title) } else { None }).collect()
                    })
                })
                .expect("the window is open");
            let boxes = drawn(cx, handle);
            let mut slugs: Vec<String> = Vec::new();
            for title in heads {
                asked += 1;
                // The box is named from the English of the title, so that a window in another language has the same names.
                let slug = crate::probe::slug(crate::i18n::source(title), || "section".to_string());
                if slugs.contains(&slug) {
                    wrong.push(format!("{}: two sections are both called {title}", page.name()));
                }
                if !boxes.has(&format!("settings-header-{slug}")) {
                    wrong.push(format!("{} / {title} is asked for by the page and not drawn", page.name()));
                }
                slugs.push(slug);
            }
        }
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
    assert!(asked >= 8 && wrong.is_empty(), "{asked} sections asked for; {wrong:#?}");
}
