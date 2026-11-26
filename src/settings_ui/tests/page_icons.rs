//! The pages of the settings and what the list draws for each (`build242_settings_names_icons_general`): a picture and a group for every page, General first,
//! and the picture of each listed page is its own and is one of the icons that the app has.

use super::*;
use gpui_kit::AssetSource as _;

#[test]
fn every_page_has_a_group_and_a_picture_that_the_app_has_and_each_listed_page_has_one_of_its_own() {
    let mut seen: Vec<&str> = Vec::new();
    for page in Page::ALL {
        assert!(!page.group().is_empty(), "{page:?} has a group");
        let icon = page.icon();
        assert!(icon.starts_with("cursio/") && icon.ends_with(".svg"), "{page:?}: {icon:?} is a file of the app's own set");
        let svg = crate::assets::Assets.load(icon).unwrap().unwrap_or_else(|| panic!("{page:?}: {icon} is not in the assets"));
        assert!(!svg.is_empty(), "{page:?}: {icon} is empty");
        if page.listed() {
            assert!(!seen.contains(&icon), "{page:?} has the picture {icon} of another page");
            seen.push(icon);
        }
    }
    assert_eq!(seen.len(), Page::listed_pages().len(), "a picture for each row of the list");
}

// b2756: the table of the picture that each page wears (`PICTURES`) and the test that held every page to it are DELETED. They pinned a look (which line of the set each page draws), the Accounts page is one
// more row of the list, and a new test never pins a picture (a pin of look that a deliberate change breaks is taken out, not mended). What was logic stays: each listed page has a picture of its own (the
// test above), and the sheet that has no row wears none that a listed page wears (below).
#[test]
fn the_sheet_that_has_no_row_wears_a_picture_that_no_listed_page_wears() {
    assert!(!Page::Customize.listed());
    assert!(Page::listed_pages().iter().all(|page| page.icon() != Page::Customize.icon()), "the picture of a page that has no row is nobody else's");
}

#[test]
fn the_list_begins_with_general_which_is_the_first_page_of_the_first_group() {
    assert_eq!(Page::ALL[0], Page::General, "the settings open on the first page of the list");
    // Mended to the new fact (b2449): the page `Set up this PC` is the twenty-first slot of the enum, standing after the Computers (About stays the last of the list), so it was twenty and is twenty-one.
    assert_eq!(Page::ALL.len(), 21, "mended to the new fact (b2756): the Accounts page is the nineteenth slot of the enum, standing after the page of the plans (About stays the last of the list)");
    // Customize is a sheet and has no row, the page of macOS permissions has none in a Windows list, and the page that sets a PC up has none in a Mac's: a list is nineteen long on either.
    assert_eq!(Page::listed_pages().len(), 18 + usize::from(Page::Permissions.listed()) + usize::from(Page::PcSetup.listed()), "Customize is a sheet and has no row");
    assert_eq!(Page::listed_pages()[0], Page::General);
    assert_eq!((Page::General.title(), Page::General.name(), Page::General.group()), ("General", "general".to_string(), "Personal"));
    // The group of a page is a word of the five that the list draws, or the page's own word for About, which has no name over it.
    let words: Vec<&str> = Page::ALL.iter().map(|page| page.group()).collect();
    for word in &words {
        assert!(["Personal", "Work", "Agents", "Integrations", "Automation", "About"].contains(word), "{word}");
    }
    for page in Page::ALL {
        // Mended to the new fact (b2609): the group of About has two pages, Diagnostics over About, and has no word over it.
        assert_eq!(page.group_name().is_some(), !matches!(page, Page::About | Page::Diagnostics), "{page:?}: every group but About's is named");
        if let Some(name) = page.group_name() {
            assert_eq!(name, page.group(), "{page:?}: the name that is drawn is the word of the group");
        }
    }
}
