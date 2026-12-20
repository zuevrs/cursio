//! The page `macOS permissions` (b2608) without a window: what the system's word about banners is called, what each of the five things stands for, what each button says and
//! which pane of System Settings it opens, and where the page stands in the list. macOS is never asked: `Standings` is made by hand.

use super::*;
use crate::screen::{Access, Need};
use crate::settings_ui::permissions_page::{banners_standing, button_of, Permission, Standing, Standings};
use crate::settings_ui::screen_behind::Behind;
use crate::speech::{self, Grant};

fn voice(microphone: Grant, speech: Grant) -> speech::Standing {
    speech::Standing { microphone, speech, can_ask: true }
}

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
fn each_of_the_five_is_what_its_own_source_says() {
    // MENDED to the NEW fact (a row for the microphone and one for the speech recognition): `Standings` holds the voice as the two grants that macOS gives, and the page has five rows.
    let all = Standings { screen: Access::ALL, behind: Behind::Looking, voice: speech::Standing::GIVEN, banners: Some(2), was: Vec::new() };
    for which in Permission::ALL {
        assert_eq!(all.of(which), Standing::Allowed, "{which:?}");
    }
    let none = Standings { screen: NONE, behind: Behind::Refused, voice: voice(Grant::Refused, Grant::Refused), banners: Some(1), was: Vec::new() };
    for which in Permission::ALL {
        assert_eq!(none.of(which), Standing::NotAllowed, "{which:?}");
    }
    // The screen and the mouse are two answers, and the page tells them apart.
    let screen_only = Standings { screen: Access { recording: true, accessibility: false }, ..all.clone() };
    assert_eq!((screen_only.of(Permission::ScreenRecording), screen_only.of(Permission::Accessibility)), (Standing::Allowed, Standing::NotAllowed));
    let mouse_only = Standings { screen: Access { recording: false, accessibility: true }, ..all.clone() };
    assert_eq!((mouse_only.of(Permission::ScreenRecording), mouse_only.of(Permission::Accessibility)), (Standing::NotAllowed, Standing::Allowed));
    // A microphone and banners that were never asked are not a no.
    let fresh = Standings { voice: voice(Grant::NotAsked, Grant::NotAsked), banners: Some(0), ..none };
    assert_eq!(
        (fresh.of(Permission::Microphone), fresh.of(Permission::SpeechRecognition), fresh.of(Permission::Notifications)),
        (Standing::NotAsked, Standing::NotAsked, Standing::NotAsked)
    );
    // And banners that the system has not told yet are not said to be either.
    assert_eq!(Standings { banners: None, ..all }.of(Permission::Notifications), Standing::Unknown);
}

#[test]
fn a_button_stands_only_where_it_helps_and_says_where_it_goes() {
    use crate::widgets::Kind;
    // MENDED to the new fact (the calm page): a thing that is allowed has no button, there is nothing to open; the button that is there names where it goes (`Open System Settings`) and its kind
    // says whether the person has something to do there.
    let pane = |kind| Some(("Open System Settings", kind));
    for which in Permission::ALL {
        assert_eq!(button_of(which, Standing::Allowed), None, "{which:?} is allowed: there is nothing to open");
        assert_eq!(button_of(which, Standing::Unknown), pane(Kind::Quiet), "{which:?}: where the system would not say, the button only opens the pane, to look");
    }
    for standing in [Standing::NotAllowed, Standing::NotAsked] {
        assert_eq!(button_of(Permission::ScreenRecording, standing), pane(Kind::Secondary), "{standing:?}");
        assert_eq!(button_of(Permission::Accessibility, standing), pane(Kind::Secondary), "{standing:?}");
    }
    assert_eq!(button_of(Permission::Notifications, Standing::NotAsked), None, "banners are asked by the first banner, so there is nothing in the pane to open yet");
    assert_eq!(button_of(Permission::Notifications, Standing::NotAllowed), pane(Kind::Secondary), "refused banners are switched on in the pane");
    assert_eq!(button_of(Permission::Microphone, Standing::NotAsked), Some(("Allow\u{2026}", Kind::Secondary)), "the system's own question");
    assert_eq!(button_of(Permission::Microphone, Standing::NotAllowed), pane(Kind::Secondary), "a refusal is mended in the pane");
}

#[test]
fn the_five_buttons_open_five_different_panes_of_system_settings_each_the_one_its_title_names() {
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
    assert!(panes[3].ends_with("Privacy_SpeechRecognition"), "{panes:?}");
    assert!(panes[4].contains("Notifications"), "{panes:?}");
    // MENDED to the NEW fact (a row of its own for each of the two): the button of the microphone opens the microphone's pane and the one of the recognizer its own; the card that tries the voice
    // has one button for both and picks the pane by which of the two is off.
    assert!(Standings::pane_for_voice(&voice(Grant::Given, Grant::Refused)).ends_with("Privacy_SpeechRecognition"));
    assert!(Standings::pane_for_voice(&voice(Grant::Refused, Grant::Given)).ends_with("Privacy_Microphone"));
}

#[test]
fn the_dump_names_each_by_a_word_that_is_not_translated_and_says_how_macos_stands() {
    let standings = Standings { screen: Access { recording: true, accessibility: false }, behind: Behind::Looking, voice: voice(Grant::NotAsked, Grant::NotAsked), banners: Some(2), was: Vec::new() };
    // MENDED to the NEW fact: the line has a word for the recognizer, between the microphone and the notifications.
    assert_eq!(
        standings.line(),
        "  permissions: screen-recording allowed; accessibility not-allowed; microphone not-asked; speech-recognition not-asked; notifications allowed\n"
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
    assert!(Permission::Microphone.works().contains("Dictation") && Permission::SpeechRecognition.works().contains("Dictation"));
    assert!(Permission::Notifications.works().contains("Banners"));
}

#[test]
fn the_page_is_behind_the_fold_and_after_computers_in_the_enum() {
    assert_eq!(Page::Permissions.name(), "permissions");
    assert_eq!(Page::Permissions.title(), "macOS permissions");
    // MENDED to the NEW fact (the calm list has no groups with a name): the page is behind the fold `Advanced`.
    assert_eq!(Page::Permissions.cluster(), calm::Cluster::Advanced);
    assert!(Page::Permissions.listed());
    let at = |page: Page| Page::ALL.iter().position(|one| *one == page).expect("in the list");
    assert!(at(Page::Permissions) > at(Page::Computers), "it follows Computers");
    assert_eq!(Page::ALL.iter().filter(|one| **one == Page::Permissions).count(), 1);
}
