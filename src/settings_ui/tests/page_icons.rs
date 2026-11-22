//! The pages of the settings and what the list draws for each (`build242_settings_names_icons_general`): a picture and a group for every page, General first,
//! and the picture of each listed page is its own and is one of the icons that the app has.

use super::*;
use gpui_kit::AssetSource as _;

/// The picture of each listed page: the choice of the study, one line of the set for each, in the order of the list.
const PICTURES: [(Page, &str); 18] = [
    (Page::General, assets::SLIDERS_HORIZONTAL),
    (Page::Appearance, assets::PALETTE),
    (Page::Notifications, assets::BELL),
    (Page::Shortcuts, assets::KEYBOARD),
    (Page::Dictation, assets::MIC),
    (Page::Projects, assets::FOLDER),
    (Page::Terminal, assets::TERMINAL),
    (Page::Agents, assets::BOT),
    (Page::Rail, assets::PANEL_LEFT),
    // Mended to the new fact (`build280_subscriptions_place`): the Subscriptions page stands between the Rail and Customize (which has no row), and wears the sparkle.
    (Page::Subscriptions, assets::SPARKLES),
    (Page::Tools, assets::WRENCH),
    (Page::Computers, assets::LAPTOP),
    // Mended to the new fact (b2608): the page of macOS permissions stands after Computers, in the same group, and wears the lock (no Windows list has its row).
    (Page::Permissions, assets::LOCK),
    (Page::Schedules, assets::CALENDAR_CLOCK),
    (Page::Plugins, assets::PLUG),
    // Mended to the new fact (b2703): the page of the places that a plugin may fill stands right after the plugins, in the same group, and wears the pin (no other row has it).
    (Page::Places, assets::PIN),
    // Mended to the new fact (b2609): the Diagnostics page stands between the Plugins and About, and wears the eye (no other row has it).
    (Page::Diagnostics, assets::EYE),
    (Page::About, assets::INFORMATION_CIRCLE),
];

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

#[test]
fn each_listed_page_wears_the_picture_that_was_chosen_for_it_and_the_table_is_the_list() {
    // The table says every page that a Mac lists; a system that has none of the four things (Windows) leaves the page of them out of its list (b2608).
    let table: Vec<Page> = PICTURES.iter().map(|(page, _)| *page).filter(|page| page.listed()).collect();
    assert_eq!(table, Page::listed_pages(), "the table is the list, in its order");
    for (page, icon) in PICTURES {
        assert_eq!(page.icon(), icon, "{page:?}");
    }
    // Customize has no row, so its picture is never drawn there: it wears the one of its Skills, which is not any other page's.
    assert!(!Page::Customize.listed());
    assert!(PICTURES.iter().all(|(_, icon)| *icon != Page::Customize.icon()), "the picture of a page that has no row is nobody else's");
}

#[test]
fn the_list_begins_with_general_which_is_the_first_page_of_the_first_group() {
    assert_eq!(Page::ALL[0], Page::General, "the settings open on the first page of the list");
    assert_eq!(Page::ALL.len(), 19, "mended to the new fact (b2703): the page of the places is the eighteenth slot of the enum, standing after the plugins (About stays the last of the list)");
    // Customize is a sheet and has no row, and the page of macOS permissions has none in a Windows list.
    assert_eq!(Page::listed_pages().len(), 17 + usize::from(Page::Permissions.listed()), "Customize is a sheet and has no row");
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
