//! The page `macOS permissions` (b2608) without a window: what the system's word about banners is called, what each of the four things stands for, what each button says and
//! which pane of System Settings it opens, and where the page stands in the list. macOS is never asked: `Standings` is made by hand.

use super::*;
use crate::screen::{Access, Need};
use crate::settings_ui::permissions_page::{banners_standing, button_of, Permission, Standing, Standings};
use crate::speech;

const NONE: Access = Access { recording: false, accessibility: false };

#[test]
fn the_systems_word_about_banners_is_one_of_four_standings_and_a_word_it_does_not_know_is_not_a_yes() {
    assert_eq!(banners_standing(Some(0)), Standing::NotAsked);
    assert_eq!(banners_standing(Some(1)), Standing::NotAllowed);
    for allowed in [2, 3, 4] {
        assert_eq!(banners_standing(Some(allowed)), Standing::Allowed, "status {allowed}: allowed, provisionally or for a moment");
    }
    assert_eq!(banners_standing(None), Standing::Unknown, "before the system has answered");
    for odd in [-1, 5, 9] {
        assert_eq!(banners_standing(Some(odd)), Standing::Unknown, "status {odd} is a word that this build does not know");
    }
}

#[test]
fn each_of_the_four_is_what_its_own_source_says() {
    let all = Standings { screen: Access::ALL, microphone: speech::Access::Ready, banners: Some(2) };
    for which in Permission::ALL {
        assert_eq!(all.of(which), Standing::Allowed, "{which:?}");
    }
    let none = Standings { screen: NONE, microphone: speech::Access::Refused("The microphone is off".into()), banners: Some(1) };
    for which in Permission::ALL {
        assert_eq!(none.of(which), Standing::NotAllowed, "{which:?}");
    }
    // The screen and the mouse are two answers, and the page tells them apart.
    let screen_only = Standings { screen: Access { recording: true, accessibility: false }, ..all.clone() };
    assert_eq!((screen_only.of(Permission::ScreenRecording), screen_only.of(Permission::Accessibility)), (Standing::Allowed, Standing::NotAllowed));
    let mouse_only = Standings { screen: Access { recording: false, accessibility: true }, ..all.clone() };
    assert_eq!((mouse_only.of(Permission::ScreenRecording), mouse_only.of(Permission::Accessibility)), (Standing::NotAllowed, Standing::Allowed));
    // A microphone and banners that were never asked are not a no.
    let fresh = Standings { microphone: speech::Access::Undecided, banners: Some(0), ..none };
    assert_eq!((fresh.of(Permission::Microphone), fresh.of(Permission::Notifications)), (Standing::NotAsked, Standing::NotAsked));
    // And banners that the system has not told yet are not said to be either.
    assert_eq!(Standings { banners: None, ..all }.of(Permission::Notifications), Standing::Unknown);
}

#[test]
fn each_button_says_what_it_does_and_a_thing_that_is_allowed_has_the_quiet_one() {
    use crate::widgets::Kind;
    // The button names where it goes, in the app's own words, and is as short as the word of how macOS stands beside it allows (`row_kit`: a control at the right of a title is
    // no wider than 260 points; `Open System Settings` was 273 with `Not known`). The kind says whether the person has something to do there.
    let open = ("System Settings", Kind::Quiet);
    let allow = ("System Settings", Kind::Secondary);
    for standing in [Standing::NotAllowed, Standing::NotAsked, Standing::Unknown] {
        assert_eq!(button_of(Permission::ScreenRecording, standing), allow, "{standing:?}");
        assert_eq!(button_of(Permission::Accessibility, standing), allow, "{standing:?}");
        assert_eq!(button_of(Permission::Notifications, standing), open, "banners are asked by the first banner, so the page only opens the pane: {standing:?}");
    }
    for which in Permission::ALL {
        assert_eq!(button_of(which, Standing::Allowed), open, "{which:?} is allowed: the button only opens the pane, to look");
    }
    assert_eq!(button_of(Permission::Microphone, Standing::NotAsked), ("Allow\u{2026}", Kind::Secondary), "the system's own question");
    assert_eq!(button_of(Permission::Microphone, Standing::NotAllowed), allow, "a refusal is mended in the pane");
}

#[test]
fn the_four_buttons_open_four_different_panes_of_system_settings_each_the_one_its_title_names() {
    let unread = Standings::unread();
    let panes: Vec<&str> = Permission::ALL.iter().map(|which| unread.pane(*which)).collect();
    for (at, pane) in panes.iter().enumerate() {
        assert!(pane.starts_with("x-apple.systempreferences:"), "{pane}");
        assert!(!panes[..at].contains(pane), "{pane} is the pane of two rows");
    }
    assert_eq!(panes[0], Need::Recording.pane_address());
    assert_eq!(panes[1], Need::Accessibility.pane_address());
    assert!(panes[0].ends_with("Privacy_ScreenCapture") && panes[1].ends_with("Privacy_Accessibility"), "{panes:?}");
    assert!(panes[2].ends_with("Privacy_Microphone"), "{panes:?}");
    assert!(panes[3].contains("Notifications"), "{panes:?}");
    // Dictation needs Speech Recognition as well: when that is what macOS refused the button opens its pane, and the microphone's otherwise.
    let speech_refused = Standings { microphone: speech::Access::Refused("Speech Recognition is off for Cursio".into()), ..unread.clone() };
    assert!(speech_refused.pane(Permission::Microphone).ends_with("Privacy_SpeechRecognition"));
    let mic_refused = Standings { microphone: speech::Access::Refused("The microphone is off for Cursio".into()), ..unread };
    assert!(mic_refused.pane(Permission::Microphone).ends_with("Privacy_Microphone"));
}

#[test]
fn the_dump_names_each_by_a_word_that_is_not_translated_and_says_how_macos_stands() {
    let standings = Standings { screen: Access { recording: true, accessibility: false }, microphone: speech::Access::Undecided, banners: Some(2) };
    assert_eq!(
        standings.line(),
        "  permissions: screen-recording allowed; accessibility not-allowed; microphone not-asked; notifications allowed\n"
    );
    assert!(Standings::unread().line().contains("notifications not-known"), "{}", Standings::unread().line());
}

#[test]
fn every_row_has_a_title_what_works_because_of_it_and_the_words_a_search_finds_it_by() {
    let mut titles: Vec<&str> = Vec::new();
    for which in Permission::ALL {
        let (title, works, words) = (which.title(), which.works(), which.search_words());
        assert!(!titles.contains(&title), "{title} is the title of two rows");
        titles.push(title);
        assert!(works.chars().count() >= 20 && works.chars().count() <= 100, "{title}: what works is one short line, not {} letters: {works}", works.chars().count());
        assert!(!works.ends_with('.'), "{title}: a line under a title has no full stop: {works}");
        for word in ["permission", "macos", "privacy"] {
            assert!(words.contains(word), "{title}: a person who types {word:?} finds the row");
        }
        assert!(words.contains(&title.to_lowercase()), "{title}: its own name finds it");
    }
    // The words that a person knows what works by are on the rows: the screen tools and Point at the screen, Dictation, the banners.
    assert!(Permission::ScreenRecording.works().contains("screen tools") && Permission::ScreenRecording.works().contains("Point at the screen"));
    assert!(Permission::Accessibility.works().contains("screen tools"));
    assert!(Permission::Microphone.works().contains("Dictation"));
    assert!(Permission::Notifications.works().contains("Banners"));
}

#[test]
fn the_page_is_in_the_integrations_group_after_computers() {
    assert_eq!(Page::Permissions.name(), "permissions");
    assert_eq!(Page::Permissions.title(), "macOS permissions");
    assert_eq!(Page::Permissions.group(), "Integrations");
    assert!(Page::Permissions.listed());
    let at = |page: Page| Page::ALL.iter().position(|one| *one == page).expect("in the list");
    assert!(at(Page::Permissions) > at(Page::Computers), "it follows Computers, in its group");
    assert_eq!(Page::ALL.iter().filter(|one| **one == Page::Permissions).count(), 1);
}

#[cfg(feature = "offscreen")]
#[test]
fn the_words_that_the_first_card_says_are_the_pages_own_and_a_windows_pc_has_none() {
    // The flag that has the pages drawn as Windows draws them is shared by the window tests of a run, which hold the window while it is set.
    let _window = crate::probe::lock_window();
    let (names, page) = crate::settings_ui::permission_words().expect("a Mac has the page");
    let listed: Vec<&str> = Permission::ALL.iter().map(|which| which.title()).collect();
    assert_eq!(names, listed, "the card names what the page lists, in its order");
    assert_eq!(page, Page::Permissions.title(), "and the page by its own title");
    crate::settings_ui::mac_only::pretend_windows(true);
    let on_a_pc = crate::settings_ui::permission_words();
    crate::settings_ui::mac_only::pretend_windows(false);
    assert!(on_a_pc.is_none(), "Windows asks for none of the four, and has no page to name");
}
