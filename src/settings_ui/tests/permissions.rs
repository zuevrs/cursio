//! The page `macOS permissions` (b2608) without a window: what the system's word about banners is called, what each of the five things stands for, what each button says and
//! which pane of System Settings it opens, and where the page stands in the list. macOS is never asked: `Standings` is made by hand.

use super::*;
use crate::screen::{Access, KEYBOARD_PANE, MICROPHONE_PANE, NOTIFICATIONS_PANE, Need, SOUND_PANE, SPEECH_PANE};
use crate::settings_ui::permissions_page::{banners_standing, button_of, open_pane_with, Permission, Standing, Standings, SETTINGS_ROOT};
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

// The step that every door into a pane of System Settings takes when the system will not open the pane (`open_pane_with`): the Settings' own buttons, the Tools row, and the strip of a call and its gear.
// The system here is inert: it takes the addresses that the test lists, says no to the rest, and keeps every address that it was handed. Nothing is opened and macOS is asked nothing.

/// Whether the system took what the door asked it, and every address that the door handed over, in order.
fn handed_to(system_takes: &[&str], pane: &str) -> (bool, Vec<String>) {
    let mut handed = Vec::new();
    let took = open_pane_with(pane, |address| {
        handed.push(address.to_string());
        system_takes.contains(&address)
    });
    (took, handed)
}

/// Every pane of a Mac that a door of the window or of a call opens.
fn panes_of_a_mac() -> Vec<&'static str> {
    vec![Need::Recording.pane_address(), Need::Accessibility.pane_address(), MICROPHONE_PANE, SPEECH_PANE, NOTIFICATIONS_PANE, SOUND_PANE, KEYBOARD_PANE]
}

#[test]
fn a_pane_that_opens_is_handed_over_once_and_nothing_follows_it() {
    for pane in panes_of_a_mac() {
        assert_eq!(handed_to(&[pane], pane), (true, vec![pane.to_string()]), "{pane}");
        // System Settings itself would be taken as well, and is still not asked for.
        assert_eq!(handed_to(&[pane, SETTINGS_ROOT], pane), (true, vec![pane.to_string()]), "{pane}");
    }
}

#[test]
fn a_pane_that_this_macos_has_not_is_followed_by_system_settings_itself_once() {
    for pane in panes_of_a_mac() {
        assert_eq!(handed_to(&[SETTINGS_ROOT], pane), (true, vec![pane.to_string(), SETTINGS_ROOT.to_string()]), "{pane}: the pane that is not there, and then System Settings itself");
    }
}

#[test]
fn where_neither_the_pane_nor_system_settings_is_taken_it_is_over_after_the_two() {
    for pane in panes_of_a_mac() {
        assert_eq!(handed_to(&[], pane), (false, vec![pane.to_string(), SETTINGS_ROOT.to_string()]), "{pane}: the pane, System Settings itself, and no third try");
    }
}

#[test]
fn system_settings_itself_is_asked_for_once_and_not_as_its_own_last_resort() {
    assert_eq!(handed_to(&[SETTINGS_ROOT], SETTINGS_ROOT), (true, vec![SETTINGS_ROOT.to_string()]));
    assert_eq!(handed_to(&[], SETTINGS_ROOT), (false, vec![SETTINGS_ROOT.to_string()]), "a refusal of it is not tried again");
}

#[test]
fn a_page_of_windows_that_is_not_taken_is_asked_once_and_a_mac_is_never_the_place_to_send_a_pc() {
    use crate::voice::call::{WINDOWS_LANGUAGE_PANE, WINDOWS_MICROPHONE_PANE, WINDOWS_SOUND_PANE, WINDOWS_SPEECH_PANE};
    for page in [WINDOWS_LANGUAGE_PANE, WINDOWS_MICROPHONE_PANE, WINDOWS_SOUND_PANE, WINDOWS_SPEECH_PANE] {
        assert_eq!(handed_to(&[], page), (false, vec![page.to_string()]), "{page}: nothing of System Settings follows a page of Windows");
        assert_eq!(handed_to(&[page], page), (true, vec![page.to_string()]), "{page}");
    }
}

#[test]
fn the_generic_door_still_turns_system_settings_itself_away_and_takes_every_pane_of_a_mac() {
    // The step above hands System Settings itself over by its own opener (`hand_over`). The generic door is not loosened for it: it wants something after the colon of a scheme.
    assert!(!crate::links::is_address(SETTINGS_ROOT));
    for pane in panes_of_a_mac() {
        assert!(crate::links::is_address(pane), "{pane}");
    }
}
