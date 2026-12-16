//! About leads with the build (`about_page.rs`): the version that runs, the build, the system and the chip, which `Copy version` copies and the page shows, then the help, the licenses and the list of
//! the settings in a card of their own. The way to take Cursio off this computer stands apart from both, alone in a fold that is shut at rest. What is copied holds the facts of the page and nothing
//! else: no path, no name, no setting. The windows are GPUI's test platform: nothing is opened, copied to a real clipboard or removed.

use super::*;

/// The cards of the page as it plans them: each small title with the titles of its rows, and the folds with the titles of what is in them.
fn plan(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> (Vec<(&'static str, Vec<&'static str>)>, Vec<(&'static str, Vec<&'static str>)>) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let (mut cards, mut folds): (Vec<(&'static str, Vec<&'static str>)>, Vec<(&'static str, Vec<&'static str>)>) = (Vec::new(), Vec::new());
            for item in view.about_items(cx) {
                match item {
                    Item::Heading(title) => cards.push((title, Vec::new())),
                    Item::Row(row) => match cards.last_mut() {
                        Some(card) => card.1.push(row.title),
                        None => cards.push(("", vec![row.title])),
                    },
                    Item::Advanced(fold) => {
                        let titles = fold.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
                        folds.push((fold.id, titles));
                    }
                    _ => {}
                }
            }
            (cards, folds)
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_page_is_the_build_then_the_help_and_the_way_out_stands_apart_in_a_fold_that_holds_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let (cards, folds) = plan(cx, handle, &view);
    let heads: Vec<&str> = cards.iter().map(|card| card.0).collect();
    assert_eq!(heads, [tr!("Build"), tr!("Help")], "{cards:?}");
    assert_eq!(cards[0].1.first().copied(), Some(tr!("Version")), "the page leads with the version: {cards:?}");
    assert!(cards[0].1.contains(&tr!("Official build")), "{cards:?}");
    // The help is all of its doors, the list of the settings among them: none of them is behind a fold.
    for door in about_links::Door::ALL {
        assert!(cards[1].1.contains(&door.title()), "{door:?} stands in the card of help: {cards:?}");
    }
    assert!(cards.iter().all(|card| !card.1.contains(&leave::mac_title())), "the way out is in no card of the everyday ones: {cards:?}");
    assert_eq!(folds, [(about_page::MORE_ID, vec![leave::mac_title()])], "one fold, and the way out is all that is in it");
    let drawn_at_rest = drawn(cx, handle);
    assert!(!drawn_at_rest.has("leave-mac-open") && drawn_at_rest.has("settings-advanced-about-more"), "shut at rest: {:?}", drawn_at_rest.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_facts_that_copy_version_copies_are_the_ones_the_page_shows_and_hold_nothing_of_the_person(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-version") && boxes.has("about-build"), "the version and the build are on the page: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The system and the chip are the words under the name of the row, as a search reads them.
    let platform = crate::version_info::platform_line();
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::About));
    let under_version = rows.iter().find(|row| row.0 == tr!("Version")).map(|row| row.1.clone()).unwrap_or_default();
    assert!(under_version.contains(&platform), "the system and the chip stand under the version: {under_version:?}");
    click(cx, handle, "about-copy-version");
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).unwrap_or_default();
    let installed = cx.update(|cx| view.read(cx).about.installed.clone());
    for fact in [installed.as_str(), crate::BUILD, platform.as_str()] {
        assert!(copied.contains(fact), "{fact:?} is on the page and in the copy: {copied}");
    }
    assert_eq!(copied, crate::version_info::copy_line(), "what the Help menu copies");
    assert!(!copied.contains('\n') && !copied.chars().any(char::is_control), "one line: {copied:?}");
    for private in [Some(crate::os_paths::home_dir().display().to_string()), std::env::current_dir().ok().map(|folder| folder.display().to_string())].into_iter().flatten() {
        assert!(!copied.contains(&private), "no path of this computer is in the copy: {copied}");
    }
}
