//! Settings, Appearance: the list `Your schemes` and the field over it (b3509). The looks of a person's own (the folder `schemes/`) are a row each with a `Use`; the field narrows them by what is typed
//! (name, id, family) and the card says so when none is left; a press on `Use` picks that look and writes nothing else; with none of one's own the card says where they come from and there is no
//! field; and the search of the settings finds the block by what a person who wants their own looks would type.

use super::keyboard_page::touch;
use super::*;
use crate::theme::custom::OwnList;

const MIDNIGHT: &str = "name = \"Midnight Test\"\nfamily = \"dark\"\nbackground = \"#0b1020\"\naccent = \"#7aa2f7\"\n";
const DAWN: &str = "name = \"Dawn Test\"\nfamily = \"light\"\nbackground = \"#fff4e6\"\naccent = \"#b45309\"\n";
const MOSS: &str = "name = \"Moss Test\"\nfamily = \"dark\"\nbackground = \"#10200f\"\naccent = \"#7ac36a\"\n";

/// The test's own list of looks: these files in a folder of the test's, read into the list this thread has until the guard is dropped.
fn own_list(name: &str, files: &[(&str, &str)]) -> OwnList {
    let own = OwnList::begin();
    let dir = crate::testkit::import::tests_folder(name);
    for (file, text) in files {
        std::fs::write(dir.join(file), text).expect("a file of the test's own folder");
    }
    own.reload(&dir);
    own
}

fn three() -> OwnList {
    own_list("own-themes", &[("ownthm-midnight.toml", MIDNIGHT), ("ownthm-dawn.toml", DAWN), ("ownthm-moss.toml", MOSS)])
}

/// Types into the field over the list, as a person does.
fn type_filter(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.own_filter.update(cx, |field, cx| field.type_text(text, window, cx)))).expect("the window is open");
    drawn(cx, handle);
}

fn shown(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<&'static str> {
    let boxes = drawn(cx, handle);
    ["ownthm-midnight", "ownthm-dawn", "ownthm-moss"].into_iter().filter(|id| boxes.has(&format!("own-theme-use-{id}"))).collect()
}

#[gpui_kit::test]
fn each_look_of_the_folder_has_a_row_with_a_use_and_cursios_own_are_not_in_the_list(cx: &mut TestAppContext) {
    let _own = three();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    assert_eq!(shown(cx, handle), ["ownthm-midnight", "ownthm-dawn", "ownthm-moss"]);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("own-themes-filter"), "a field stands over the list while there is a look in it");
    assert!(!boxes.has("own-theme-use-nord") && !boxes.has("own-theme-use-dark"), "the looks that Cursio has are not a person's");
    let said_now = said(cx, &view);
    assert!(said_now.contains("own schemes: 3 listed, 3 shown\n"), "{said_now}");
}

#[gpui_kit::test]
fn what_is_typed_narrows_the_rows_by_name_by_family_and_by_every_word_and_the_card_says_when_none_is_left(cx: &mut TestAppContext) {
    let _own = three();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    type_filter(cx, handle, &view, "mid");
    assert_eq!(shown(cx, handle), ["ownthm-midnight"], "a part of a name");
    assert!(said(cx, &view).contains("own schemes: 3 listed, 1 shown, filter \"mid\"\n"), "{}", said(cx, &view));
    // The field is emptied by its button (`touch` turns the page to it first), and the rows are all there again.
    touch(cx, handle, &view, "own-themes-filter-clear");
    assert_eq!(shown(cx, handle), ["ownthm-midnight", "ownthm-dawn", "ownthm-moss"]);
    type_filter(cx, handle, &view, "DARK");
    assert_eq!(shown(cx, handle), ["ownthm-midnight", "ownthm-moss"], "the family, in any case");
    type_filter(cx, handle, &view, " moss");
    assert_eq!(shown(cx, handle), ["ownthm-moss"], "every word has to be in it: dark and moss");
    type_filter(cx, handle, &view, " nothing like it");
    assert!(shown(cx, handle).is_empty());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("state-own-themes-no-match-title"), "the card says that none is left");
    assert!(boxes.has("own-themes-filter"), "and the field stays, to be mended");
    assert!(said(cx, &view).contains("own schemes: 3 listed, 0 shown"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_press_on_use_picks_that_look_and_nothing_else_and_the_look_that_is_worn_says_so(cx: &mut TestAppContext) {
    let _own = three();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "own-theme-use-ownthm-dawn");
    let id = crate::theme::schemes::find("ownthm-dawn").expect("the look of the folder").id;
    assert_eq!(*picked.borrow(), [Pick::Theme(ThemeChoice::Scheme(id))]);
    // The window wears it now (the shell would have said so): its row says `In use` and has no button.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&Config::default(), ThemeChoice::Scheme(id), cx))).expect("the window is open");
    assert_eq!(shown(cx, handle), ["ownthm-midnight", "ownthm-moss"], "the look that is worn has no Use");
}

#[gpui_kit::test]
fn with_no_look_of_ones_own_the_card_says_where_they_come_from_and_there_is_no_field(cx: &mut TestAppContext) {
    let _own = own_list("own-themes-none", &[]);
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("state-own-themes-empty-title"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("state-")).collect::<Vec<_>>());
    assert!(!boxes.has("own-themes-filter"), "no field over nothing");
    assert!(said(cx, &view).contains("own schemes: 0 listed, 0 shown\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_block_stands_after_the_rows_of_the_look_and_before_the_import_and_the_search_finds_it(cx: &mut TestAppContext) {
    let _own = three();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    let at = items.iter().position(|item| matches!(item, Item::Block { label, .. } if *label == "Your schemes")).expect("the block is on the page");
    // MENDED to the new fact (b3521, the stacked landing of 2026-11-24, rule 8): the import is a card of its own that begins at its head `Import`, where it began at a `Break` before.
    assert!(matches!(&items[at + 1], Item::Heading(heading) if *heading == "Import"), "the import is a card of its own after it, under its head");
    // MENDED to the new fact (rule 8, A1051a: no pin of which row it is): the rows of the look that other packs added come before it, so the test asks for a row and not for a title.
    // MENDED again (his A1119 and A1128, `theme_modes_block.rs`): the looks are ONE block, `Color schemes`, with a strip for each mode, and the list of the person's own follows it, where it followed a row.
    // MENDED again (b5001, his A1119): the two switches of the extended palette are listed right after the block, each drawn inside the card of its mode, so the block is three places before the list.
    assert!(matches!(&items[at - 3], Item::Block { label, .. } if *label == "Color schemes"), "after the block of the looks");
    assert!(matches!((&items[at - 2], &items[at - 1]), (Item::Within { .. }, Item::Within { .. })), "and its two switches, which the block draws in its cards");
    for query in ["your schemes", "custom themes", "own colours", "filter schemes"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Your schemes"), "{query:?}: {found:?}");
    }
}
