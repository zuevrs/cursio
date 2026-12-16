//! The About page of the settings (`about_page.rs`): the last page of the list but one, the version that runs, the build and the way to copy them. The row of a newer version that has its button only when the
//! check found one, and the switch of the daily look (`check_updates`), are the Updates page's (`updates_rows.rs`). The windows are GPUI's test platform:
//! nothing is read from the data folder (a build that is told no repository asks nothing and reads nothing) and no page is opened.

use super::*;

const LATEST: &str = "https://github.com/cursio-dev/cursio/releases/latest";

/// The page told of a newer version, as the check's file would tell it when the page was opened.
fn told_of_a_newer(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newer = Some(("0.1.0-alpha.99".to_string(), LATEST.to_string()));
            cx.notify();
        })
    });
}

#[test]
fn the_about_page_is_the_last_of_the_list_so_that_the_place_a_person_kept_is_where_it_was() {
    assert_eq!(Page::ALL.last().copied(), Some(Page::About));
    // Mended to the new fact (build242, item 3): General is the first slot, so the list has fifteen slots and every page stands one place further than it did
    // (Plugins is the thirteenth, from zero, and was the twelfth). The place that a person kept is a value of the running program only, so no one's place is lost.
    // Mended again to the new fact (`build280_subscriptions_place`): the Subscriptions page stands between the Rail and Customize, so the list has sixteen slots and the pages
    // after it stand one place further (Plugins is the fourteenth, from zero).
    // Mended again to the new fact (b2609): the Diagnostics page stands just before About, so the list has seventeen slots and About is the seventeenth; the pages before Diagnostics
    // keep their places (Plugins is still the fourteenth), and the group of About has two pages.
    // Mended again to the new fact (b2608): the page of macOS permissions stands between Computers and Automations, so the list has seventeen slots and Automations and Plugins
    // stand one place further (Plugins is the fifteenth, from zero).
    // With both pages (the batch that brought the two together): the list has eighteen slots, Diagnostics is the seventeenth and About the eighteenth, and the page of macOS permissions
    // stands between Computers and Automations, so Plugins is the fifteenth from zero.
    // Mended again to the new fact (b2703): the page of the places that a plugin may fill stands right after the plugins, so the list has nineteen slots, Diagnostics is the eighteenth and
    // About the nineteenth, and Plugins is still the fifteenth from zero.
    // Mended again to the new fact (b2756): the Accounts page stands right after the page of the plans, so the list has twenty slots and About is the twentieth, and Plugins is the sixteenth from zero.
    // Mended again to the new fact (b2449): the page `Set up this PC` stands right after the Computers, so the list has twenty-one slots and Plugins is the seventeenth from zero.
    // Mended again to the new fact (the Updates page): it stands right before Diagnostics, so the list has twenty-two slots and no page before it moves (Plugins is still the seventeenth from zero).
    // Mended again to the new fact: the page `Places` is gone, so the list has twenty-one slots (it stood after Plugins, so no page before it moves).
    assert_eq!(Page::ALL.len(), 21);
    // The pages that were there before it keep their places among themselves (a place is kept by its number).
    assert_eq!(Page::ALL.iter().position(|page| *page == Page::Plugins), Some(17));
    assert_eq!((Page::About.title(), Page::About.name().as_str()), ("About", "about"));
    // MENDED to the NEW fact (the calm list has no groups): About and the Diagnostics page that stands over it are both behind the fold `Advanced`.
    assert!(Page::About.cluster() == calm::Cluster::Advanced && Page::Diagnostics.cluster() == calm::Cluster::Advanced);
}

#[gpui_kit::test]
fn the_page_has_the_version_that_runs_and_the_build_with_a_button_that_copies_them_and_no_switch_or_button_of_the_updates(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let boxes = drawn(cx, handle);
    // MENDED to the new fact: the switch of the daily look, the button and the row of a newer version are the Updates page's, and About has no line that points there: the pins that the line stands under
    // the version and on the first screen are DELETED (pins of look, rule 8).
    assert!(boxes.has("page-about") && boxes.has("about-version") && boxes.has("about-build") && boxes.has("about-copy-version"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    for gone in ["update-check", "about-update", "about-check-now", "general-check-now", "link-updates-on-general", "link-updates"] {
        assert!(!boxes.has(gone), "{gone} is not a control of About: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(boxes.at("page-about").y > boxes.at("page-plugins").y, "the page is under the last of the others");
    // A press on `Copy version` puts the line that a person tells someone on the clipboard, and the button says so until the page is read again.
    click(cx, handle, "about-copy-version");
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied, Some(crate::version_info::copy_line()), "the version, the build and the system, in one line, as the Help menu copies them");
    assert!(cx.update(|cx| view.read(cx).about.version_copied), "the button says `Copied`");
}

/// The one quiet line under the version that says how to update by hand (`fix293_update_by_hand`, his A679). It is there when nothing newer is known (and
/// Cursio may not even be allowed to read the page of the releases, so it never will be) and it is there, the same line in the same place, when a newer
/// version is listed. It is the words of the row `Version`, under its title, so the page's other rows are as they were.
#[gpui_kit::test]
fn the_version_has_one_quiet_line_that_says_how_to_update_by_hand_whether_a_newer_version_is_listed_or_not(cx: &mut TestAppContext) {
    #[cfg(not(windows))]
    let by_hand = "Update by hand: drag the new Cursio onto the old";
    #[cfg(windows)]
    let by_hand = "Update by hand: unpack the new zip over the old";
    // MENDED to the new fact: the words under `Version` begin with the system and the chip, which `Copy version` copies as well, so that nothing that is copied is not on the page; the line that says how
    // to update by hand follows them, and the row still holds ONE such line.
    let line = format!("{} \u{b7} {by_hand}", crate::version_info::platform_line());
    let line = line.as_str();
    // What the page's rows say of updating by hand, read from the items that it draws: the row `Version` has it under its title and no other row has any like it.
    let said = |cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>| -> Vec<(&'static str, String)> {
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, cx| {
                view.about_items(cx)
                    .into_iter()
                    .filter_map(|item| match item {
                        Item::Row(row) => row.detail.map(|(text, _)| (row.title, text.to_string())),
                        _ => None,
                    })
                    .filter(|(_, text)| text.contains("Update by hand"))
                    .collect()
            })
        })
        .expect("the window is open")
    };
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    // The line is on the tip of the title `Version` now and is not drawn under it, so the pins that it stands under the title and above the pointer to General are DELETED (pins of look, rule 8):
    // what stays is that the row holds ONE such line and that no row of a newer version is on this page.
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("about-update"), "nothing newer is known and no row of an update is here: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(said(cx, handle, &view), [("Version", line.to_string())], "ONE line, and the Version row's");
    // The search is told the same words for the row, so that the line is also found by what it says.
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::About));
    assert!(rows.iter().any(|(title, detail, ..)| *title == "Version" && detail == line), "{rows:?}");

    told_of_a_newer(cx, &view);
    let boxes = drawn(cx, handle);
    // MENDED to the new fact: the row of a newer version is on the Updates page (`updates_page.rs`), so a newer version changes nothing on this page: the line stays the Version row's.
    assert!(!boxes.has("about-update"), "a newer version is listed and this page has no row of it: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(said(cx, handle, &view), [("Version", line.to_string())], "still ONE line, with a newer version listed");
}

#[test]
fn a_build_that_asks_nothing_knows_of_no_newer_version_whatever_a_file_says() {
    // No repository is told to a test binary (`release_repo`), so the page does not read the data folder at all.
    let about = about_page::About::read(&Config::default());
    assert_eq!(about.installed, env!("CARGO_PKG_VERSION"));
    assert!(about.newer.is_none());
    let off = about_page::About::read(&Config { check_updates: Some(false), ..Config::default() });
    assert!(off.newer.is_none());
}
