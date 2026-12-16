//! Settings in Russian, as the search and the doors of the palette see it. The table of the search (`searchable_plan`) is made apart from the pages, and the test that holds the two together
//! (`perf.rs`) speaks English, where `tr!` changes nothing: a copy of a row that leaves `tr!` off a constant gives an English name or line in the middle of a Russian list of hits, and is not
//! the name that the page draws the row by, which is what a press on a hit, a door of the palette and a link all look the row up by (`lit_at`, `show_setting_row`). Nothing here pins a word of
//! Russian: a text is held to the table, and a name to the English that it is asked for with.

use super::*;
use crate::i18n::{self, Lang};
use crate::settings_ui::rows;

/// The settings that the pages list their rows for, as the table of doors is made (`setting_doors.rs`): the start, everything that adds a row turned on, and the tabs at the side.
fn the_ways() -> [Config; 3] {
    [Config::default(), super::setting_doors::everything_on(), Config::parse("tabs = \"vertical\"\n").expect("a config with the tabs at the side")]
}

/// What the table of the search holds, for each page: its title, its line, and the page, for every way the settings can be.
fn the_table(cx: &mut TestAppContext) -> Vec<(Page, &'static str, String)> {
    let mut table = Vec::new();
    for config in the_ways() {
        let (handle, view) = settings_window_held(cx, Page::General, &config);
        for page in Page::ALL {
            let plan = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.searchable_plan(page))).expect("the window is open");
            table.extend(plan.into_iter().map(|(title, detail, ..)| (page, title, detail)));
        }
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
    table
}

#[gpui_kit::test]
fn no_name_or_line_in_the_table_of_the_search_is_an_english_text_that_the_table_would_translate_in_a_window_that_speaks_russian(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let _guard = lock_window();
    let table = the_table(cx);
    let mut faults: Vec<String> = Vec::new();
    for (page, title, detail) in &table {
        for (what, text) in [("name", title.to_string()), ("line", detail.clone())] {
            if text.is_empty() {
                continue;
            }
            let asked: &'static str = Box::leak(text.clone().into_boxed_str());
            let answer = i18n::text(asked);
            if answer != text.as_str() {
                faults.push(format!("{}: the {what} {text:?} is a text of the table (it is {answer:?} there), and the search gives it as it is", page.name()));
            }
        }
    }
    assert!(table.len() > 300, "every page was asked for its table, in every way: {} rows", table.len());
    faults.sort();
    faults.dedup();
    assert!(faults.is_empty(), "a name or a line of the table of the search that is not asked for through `tr!`:\n{}", faults.join("\n"));
}

/// A door of the palette (`rows.tsv`) names its row in English, and the window finds the row again in the table of its page by the name that it says it in (`show_setting_row`): the row is
/// lit and the fold that holds it is opened by that. A row that the table lists in English, in a window that speaks Russian, is not found, and the door only opens the page.
#[gpui_kit::test]
fn every_door_of_the_palette_finds_its_row_in_the_table_of_its_page_in_a_window_that_speaks_russian(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let _guard = lock_window();
    let table = the_table(cx);
    let (mut lost, mut tried) = (Vec::new(), 0);
    for door in rows::doors() {
        // A row that a Mac's pages list alone has no door to find on another system (`setting_doors.rs`).
        if cfg!(not(target_os = "macos")) && super::setting_doors::A_MACS.iter().any(|line| line.ends_with(door.title)) {
            continue;
        }
        let (said, system) = (tr!(door.title), tr!(crate::os_words::system_words(door.title)));
        tried += 1;
        if !table.iter().any(|(page, shown, _)| *page == door.page && (*shown == said || *shown == system)) {
            lost.push(format!("{} / {}: the table of the page does not list {said:?}", door.page.name(), door.title));
        }
    }
    assert!(tried >= 200, "the doors were each looked for in the table of their page: {tried}");
    assert!(lost.is_empty(), "a door that finds no row in a window that speaks Russian:\n{}", lost.join("\n"));
}

/// The block that stands for the list of agents and the card of the tools are laid out by the name that the table gives them, which is what a press on their hit lights them by (`lit_at`).
#[gpui_kit::test]
fn the_list_of_agents_and_the_card_of_the_tools_are_laid_out_by_the_name_that_the_table_gives_them_in_a_window_that_speaks_russian(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let _guard = lock_window();
    let (handle, view) = settings_window_held(cx, Page::General, &Config::default());
    for (page, english) in [(Page::Agents, "Agents on this computer"), (Page::Tools, "Tools per agent")] {
        let said = tr!(english);
        let (listed, laid) = cx
            .update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.go(page, window, cx);
                    let listed = view.searchable_plan(page).iter().any(|(title, ..)| *title == said);
                    let laid = view.items(page, window, cx).iter().any(|item| matches!(item, Item::Block { label, .. } | Item::Card { label, .. } if *label == said));
                    (listed, laid)
                })
            })
            .expect("the window is open");
        assert!(listed, "the table of {} lists {english:?} as {said:?}", page.name());
        assert!(laid, "the page {} lays {english:?} out as {said:?}, which is the name that a press on its hit lights it by", page.name());
    }
}

/// What a person types for a row besides its name finds it (the words of `rows.tsv`, in English), in a window that speaks Russian too: the table keeps them by the English title of the row.
#[gpui_kit::test]
fn a_synonym_finds_its_row_in_the_search_of_a_window_that_speaks_russian(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let _guard = lock_window();
    let doors = rows::doors();
    // Mended to the new fact (`hung.rs`): the rows of the list at the side are left out while the tabs stand in a strip, and the row that stretches the tabs of a strip while they stand in a list, so the
    // words are tried in a window of each kind and a row is found when the window that draws it finds it.
    let tried: Vec<_> = doors
        .iter()
        .filter(|door| !door.synonyms.is_empty())
        .filter(|door| !(cfg!(not(target_os = "macos")) && super::setting_doors::A_MACS.iter().any(|line| line.ends_with(door.title))))
        // A title that two rows have is known by the first of them: the other has no hit of its own.
        .filter(|door| doors.iter().filter(|other| tr!(other.title) == tr!(door.title)).count() == 1)
        .collect();
    let first_of = |door: &rows::Door| door.synonyms.split(',').next().unwrap_or("").trim().to_string();
    let mut found_by_one = vec![false; tried.len()];
    for config in [super::setting_doors::everything_on(), super::setting_doors::everything_on_in_a_list()] {
        let (handle, view) = settings_window_held(cx, Page::General, &config);
        for (at, door) in tried.iter().enumerate() {
            let said = tr!(door.title);
            let found = cx.update(|cx| view.read(cx).found_rows(&first_of(door)));
            found_by_one[at] |= found.iter().any(|hit| hit.title == said);
        }
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
    let missed: Vec<String> = tried.iter().zip(&found_by_one).filter(|(_, found)| !**found).map(|(door, _)| format!("{} / {} is not found by {:?}", door.page.name(), door.title, first_of(door))).collect();
    assert!(tried.len() >= 60 && missed.is_empty(), "{} tried; {missed:#?}", tried.len());
}
