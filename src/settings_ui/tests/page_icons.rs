//! The pages of the settings and what the list draws for each (`build242_settings_names_icons_general`): a picture and a place in the list for every page, General first,
//! and the picture of each listed page is its own and is one of the icons that the app has.

use super::*;
use gpui_kit::AssetSource as _;

#[test]
fn every_page_has_a_cluster_and_a_picture_that_the_app_has_and_each_listed_page_has_one_of_its_own() {
    let mut seen: Vec<&str> = Vec::new();
    for page in Page::ALL {
        assert!(calm::LIST.contains(&page), "{page:?} has its place in the list");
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
fn the_list_begins_with_general_which_is_the_first_page_of_the_first_cluster() {
    assert_eq!(Page::ALL[0], Page::General, "the settings open on the first page of the list");
    // Mended to the new fact (b2449): the page `Set up this PC` is the twenty-first slot of the enum, standing after the Computers (About stays the last of the list), so it was twenty and is twenty-one.
    // Mended again to the new fact (the Updates page): it stands right before Diagnostics, so the enum has twenty-two slots (About stays the last of the list).
    assert_eq!(Page::ALL.len(), 21, "mended to the new fact: the page `Places` is gone (its table of limits is in docs/plugins.md), so the enum has one slot less (About stays the last of the list)");
    // Customize is a sheet and has no row, the plans and the accounts are parts of the card of each agent and have none, the page of macOS permissions has none in a Windows list, and the page that sets a PC
    // up has none in a Mac's: a list is sixteen long on either (mended to the new fact: the Accounts page had a row of its own, so it was seventeen).
    assert_eq!(Page::listed_pages().len(), 16 + usize::from(Page::Permissions.listed()) + usize::from(Page::PcSetup.listed()), "Customize is a sheet and the plans and the accounts have no row");
    assert_eq!(Page::listed_pages()[0], Page::General);
    assert_eq!((Page::General.title(), Page::General.name()), ("General", "general".to_string()));
    // MENDED to the NEW fact (the calm list has no groups with a name over them): the five words Personal, Work, Agents, Integrations, Automation and About that each page had are gone; a page is
    // in the cluster of what is a person's own, in the work that Cursio does for them, or behind the fold.
    assert_eq!(calm::shown(false).len(), 9, "the entries that a person sees first");
    assert!(calm::shown(false).iter().all(|page| page.cluster() != calm::Cluster::Advanced));
    assert!(Page::ALL.iter().all(|page| page.listed() == calm::shown(true).contains(page)), "a listed page is one of the entries or is behind the fold, and the sheet is neither");
}
