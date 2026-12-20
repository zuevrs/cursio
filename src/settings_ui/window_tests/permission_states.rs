//! The page `macOS permissions` (b2608), one row for each leave and how each of them stands: allowed, never asked, refused, kept off by a profile, switched off while Cursio ran, and one that
//! this copy of Cursio cannot ask for. What a press does and what it never does: it asks macOS once, opens the right pane or System Settings itself, and a page that only opens asks nothing.
//! macOS is never asked here and nothing is opened: `Fake` says what the Mac says and keeps what was asked of it and what was opened. No word of the window and no look is pinned here.

use super::permissions::{NONE, comes_back, go, hear_allow_voice, page};
use super::*;
use crate::screen::{Access, MICROPHONE_PANE, Need, NOTIFICATIONS_PANE, SPEECH_PANE};
use crate::settings_ui::calm;
use crate::settings_ui::permissions_page::{Fake, Mac, Permission, SETTINGS_ROOT, System};
use crate::speech::{self, Grant};

const FIVE: [&str; 5] = ["screen-recording", "accessibility", "microphone", "speech-recognition", "notifications"];

fn voice(microphone: Grant, speech: Grant) -> speech::Standing {
    speech::Standing { microphone, speech, can_ask: true }
}

/// A Mac that allows the screen, the mouse and banners and says `voice` of the microphone and the recognizer.
fn says(voice: speech::Standing) -> Rc<RefCell<Fake>> {
    let fake = Fake::saying(Access::ALL, speech::Access::Ready, Some(2));
    fake.borrow_mut().voice = Some(voice);
    fake
}

/// How the dump says that macOS stands towards the leave that `word` names.
fn standing(told: &str, word: &str) -> String {
    let line = told.lines().find(|line| line.trim_start().starts_with("permissions:")).unwrap_or_default();
    line.trim_start()
        .trim_start_matches("permissions:")
        .split(';')
        .find_map(|each| each.trim().strip_prefix(word).map(|rest| rest.trim().to_string()))
        .unwrap_or_default()
}

/// Everything that was asked of the Mac, the system's questions about the voice included.
fn asked_nothing(fake: &Rc<RefCell<Fake>>) -> bool {
    let fake = fake.borrow();
    fake.asked.is_empty() && fake.opened.is_empty() && fake.voice_asked == 0 && fake.listened == 0
}

#[gpui_kit::test]
fn the_microphone_and_the_recognizer_have_a_row_each_and_the_one_that_is_off_has_the_way_to_its_own_pane(cx: &mut TestAppContext) {
    let fake = says(voice(Grant::Given, Grant::Refused));
    let (_guard, handle, view) = page(cx, &fake);
    let boxes = drawn(cx, handle);
    let rows: Vec<f32> = FIVE.iter().map(|word| boxes.at(&format!("permission-{word}-standing")).y).collect();
    assert!(rows.windows(2).all(|pair| pair[0] < pair[1]), "five rows, in the order of the page: {rows:?}");
    assert!(!boxes.has("permission-microphone-open"), "the microphone is allowed: there is nothing to open");
    assert!(boxes.has("permission-speech-recognition-open"), "the recognizer is off: its row has the way to its pane");
    let told = said(cx, &view);
    assert_eq!((standing(&told, "microphone"), standing(&told, "speech-recognition")), ("allowed".to_string(), "not-allowed".to_string()), "{told}");
    click(cx, handle, "permission-speech-recognition-open");
    assert_eq!(fake.borrow().opened, [SPEECH_PANE], "the pane of Speech Recognition, not the microphone's");
    assert!(fake.borrow().asked.is_empty() && fake.borrow().voice_asked == 0, "a refusal is mended in the pane: nothing is asked again");
}

#[gpui_kit::test]
fn a_leave_that_a_profile_keeps_off_says_so_and_a_press_only_lets_the_person_look(cx: &mut TestAppContext) {
    let fake = says(voice(Grant::Restricted, Grant::Given));
    let (_guard, handle, view) = page(cx, &fake);
    let (asked_for_voice, _listening) = hear_allow_voice(cx, &view);
    assert_eq!(standing(&said(cx, &view), "microphone"), "restricted");
    click(cx, handle, "permission-microphone-open");
    assert_eq!(fake.borrow().opened, [MICROPHONE_PANE]);
    assert_eq!(asked_for_voice.get(), 0, "the person cannot change it, so macOS is not asked");
    assert!(fake.borrow().asked.is_empty() && fake.borrow().voice_asked == 0);
}

#[gpui_kit::test]
fn a_leave_that_was_on_and_is_off_when_the_window_comes_back_is_said_to_have_been_switched_off(cx: &mut TestAppContext) {
    let fake = says(speech::Standing::GIVEN);
    let (_guard, handle, view) = page(cx, &fake);
    let told = said(cx, &view);
    assert!(FIVE.iter().all(|word| standing(&told, word) == "allowed"), "{told}");
    {
        // The person was in System Settings and switched three of them off.
        let mut mac = fake.borrow_mut();
        mac.screen = Access { recording: false, accessibility: true };
        mac.voice = Some(voice(Grant::Refused, Grant::Given));
        mac.banners = Some(1);
    }
    comes_back(cx, handle);
    let told = said(cx, &view);
    let said_of = |word: &str| standing(&told, word);
    assert_eq!(
        (said_of("screen-recording"), said_of("accessibility"), said_of("microphone"), said_of("speech-recognition"), said_of("notifications")),
        ("revoked".to_string(), "allowed".to_string(), "revoked".to_string(), "allowed".to_string(), "revoked".to_string()),
        "{told}"
    );
    let boxes = drawn(cx, handle);
    for word in ["screen-recording", "microphone", "notifications"] {
        assert!(boxes.has(&format!("permission-{word}-open")), "{word}: it is switched on again in its pane");
    }
    assert!(!boxes.has("permission-accessibility-open") && !boxes.has("permission-speech-recognition-open"), "what is on has no button");
    // On again and off again: the window still knows that it was on.
    {
        let mut mac = fake.borrow_mut();
        mac.screen = Access::ALL;
    }
    comes_back(cx, handle);
    assert_eq!(standing(&said(cx, &view), "screen-recording"), "allowed");
    fake.borrow_mut().screen = NONE;
    comes_back(cx, handle);
    assert_eq!(standing(&said(cx, &view), "screen-recording"), "revoked");
}

#[gpui_kit::test]
fn a_copy_that_macos_does_not_let_ask_has_no_button_for_the_voice_or_banners_and_the_screen_and_the_mouse_keep_theirs(cx: &mut TestAppContext) {
    let fake = says(speech::Standing { microphone: Grant::NotAsked, speech: Grant::NotAsked, can_ask: false });
    fake.borrow_mut().screen = NONE;
    let (_guard, handle, view) = page(cx, &fake);
    let told = said(cx, &view);
    for word in ["microphone", "speech-recognition", "notifications"] {
        assert_eq!(standing(&told, word), "unsupported", "{word}: {told}");
    }
    let boxes = drawn(cx, handle);
    for word in FIVE {
        assert!(boxes.has(&format!("permission-{word}-standing")), "{word} still says how it stands");
    }
    for word in ["microphone", "speech-recognition", "notifications"] {
        assert!(!boxes.has(&format!("permission-{word}-open")), "{word}: there is nothing in its pane to switch for a copy that cannot ask");
    }
    for word in ["screen-recording", "accessibility"] {
        assert!(boxes.has(&format!("permission-{word}-open")), "{word}: any program may ask for it");
    }
    assert!(asked_nothing(&fake));
}

#[gpui_kit::test]
fn a_press_whose_pane_this_macos_does_not_have_opens_system_settings_itself(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Ready, Some(2));
    fake.borrow_mut().refuses = vec![Need::Recording.pane_address().to_string()];
    let (_guard, handle, _view) = page(cx, &fake);
    click(cx, handle, "permission-screen-recording-open");
    assert_eq!(fake.borrow().opened, [Need::Recording.pane_address(), SETTINGS_ROOT], "the pane that is not there, and then System Settings itself");
    click(cx, handle, "permission-accessibility-open");
    assert_eq!(fake.borrow().opened.len(), 3, "a pane that opens is not followed by anything: {:?}", fake.borrow().opened);
}

#[gpui_kit::test]
fn a_press_that_neither_its_pane_nor_system_settings_itself_answers_ends_after_the_two_and_a_press_again_tries_the_same_two(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Ready, Some(2));
    let pane = Need::Recording.pane_address();
    fake.borrow_mut().refuses = vec![pane.to_string(), SETTINGS_ROOT.to_string()];
    let (_guard, handle, _view) = page(cx, &fake);
    click(cx, handle, "permission-screen-recording-open");
    assert_eq!(fake.borrow().opened, [pane, SETTINGS_ROOT], "the pane, then System Settings itself, and nothing after the two");
    click(cx, handle, "permission-screen-recording-open");
    assert_eq!(fake.borrow().opened, [pane, SETTINGS_ROOT, pane, SETTINGS_ROOT], "a press again is the same two and never a loop of its own");
    assert_eq!(fake.borrow().asked, [Need::Recording], "macOS was asked once: the press again only opens");
    assert!(drawn(cx, handle).has("permission-screen-recording-open"), "and the row keeps its button for the next press");
}

#[gpui_kit::test]
fn the_macs_own_opener_hands_system_settings_itself_to_the_system_though_the_generic_door_turns_it_away(cx: &mut TestAppContext) {
    // The last resort of a press is an address with a scheme and nothing after it, which `links::is_address` does not take and must not: only this opener lets it through.
    assert!(!crate::links::is_address(SETTINGS_ROOT), "the generic door is not loosened for it");
    assert!(cx.update(|cx| Mac.open(SETTINGS_ROOT, cx)));
    assert_eq!(cx.opened_url().as_deref(), Some(SETTINGS_ROOT), "System Settings itself reached the system's hand");
}

#[gpui_kit::test]
fn the_screen_and_the_mouse_are_asked_once_while_the_window_lives_and_a_press_after_that_only_opens_the_pane(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Ready, Some(2));
    let (_guard, handle, _view) = page(cx, &fake);
    for _ in 0..3 {
        click(cx, handle, "permission-screen-recording-open");
    }
    assert_eq!(fake.borrow().asked, [Need::Recording], "macOS shows its question the first time: the next presses ask nothing");
    assert_eq!(fake.borrow().opened, [Need::Recording.pane_address(); 3], "and every press opens the pane");
    click(cx, handle, "permission-accessibility-open");
    click(cx, handle, "permission-accessibility-open");
    assert_eq!(fake.borrow().asked, [Need::Recording, Need::Accessibility], "the mouse is its own question, asked once as well");
}

#[gpui_kit::test]
fn the_pages_that_tell_what_macos_says_ask_it_nothing_and_open_nothing_when_they_open_or_the_window_comes_back(cx: &mut TestAppContext) {
    // Nothing is allowed and nothing was asked: the worst case for a page that might ask by itself.
    let fake = Fake::saying(NONE, speech::Access::Undecided, Some(0));
    let config = Config::parse("[voice]\nenabled = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::General, &config);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.permissions_system = Box::new(fake.clone()))).expect("the window is open");
    let (asked_for_voice, _listening) = hear_allow_voice(cx, &view);
    for page in [Page::Permissions, Page::Dictation, Page::Notifications, Page::Permissions] {
        go(cx, handle, &view, page);
        drawn(cx, handle);
        comes_back(cx, handle);
        drawn(cx, handle);
    }
    assert!(asked_nothing(&fake), "{:?} {:?} {}", fake.borrow().asked, fake.borrow().opened, fake.borrow().voice_asked);
    assert_eq!(asked_for_voice.get(), 0, "the window asked the shell for no question of the system's");
}

#[gpui_kit::test]
fn the_row_of_dictation_that_says_macos_has_not_been_asked_is_read_again_when_the_window_comes_back(cx: &mut TestAppContext) {
    let fake = Fake::saying(Access::ALL, speech::Access::Undecided, Some(2));
    let config = Config::parse("[voice]\nenabled = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::General, &config);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.permissions_system = Box::new(fake.clone());
            view.go(Page::Dictation, window, cx);
        })
    })
    .expect("the window is open");
    comes_back(cx, handle);
    assert!(drawn(cx, handle).has("allow-voice"), "the Mac says that it has not been asked");
    // The person allowed it in System Settings and came back.
    fake.borrow_mut().microphone = speech::Access::Ready;
    comes_back(cx, handle);
    assert!(!drawn(cx, handle).has("allow-voice"), "what the Mac says now is what the row says");
    assert!(asked_nothing(&fake));
}

#[gpui_kit::test]
fn the_search_finds_the_recognizer_by_what_a_person_would_type_and_the_notifications_page_still_says_when_banners_were_switched_off(cx: &mut TestAppContext) {
    let fake = says(speech::Standing::GIVEN);
    let (_guard, handle, view) = page(cx, &fake);
    for query in ["speech recognition", "recognizer", "transcribe"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, found, ..)| *page == Page::Permissions && *found == "Speech Recognition"), "{query:?}: {found:?}");
    }
    // Banners that were on and are off now are shown on the page of the notifications as a leave that was switched off.
    go(cx, handle, &view, Page::Notifications);
    comes_back(cx, handle);
    fake.borrow_mut().banners = Some(1);
    comes_back(cx, handle);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("permission-notifications-open"), "the way to the pane where they are on again: {:?}", boxes.0.keys().collect::<Vec<_>>());
    click(cx, handle, "permission-notifications-open");
    assert_eq!(fake.borrow().opened, [NOTIFICATIONS_PANE]);
}

/// The line under the name of each row is what the thing is for, and it is drawn: a person decides on a thing that is asked for after reading why.
#[gpui_kit::test]
fn each_row_says_what_it_is_for_in_a_line_that_is_read_and_not_left_to_a_tip(cx: &mut TestAppContext) {
    let fake = says(speech::Standing::GIVEN);
    let (_guard, handle, view) = page(cx, &fake);
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Permissions, window, cx))).expect("the window is open");
    for which in Permission::ALL {
        let row = items
            .iter()
            .find_map(|item| match item {
                Item::Row(row) if row.title == which.title() => Some(row),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{} has a row", which.word()));
        let line = row.detail.as_ref().map(|(text, _)| text.to_string()).unwrap_or_default();
        assert!(row.calm && !row.tipped, "{}: the line is drawn under the name", which.word());
        assert_eq!(line, which.works(), "{}: the line says what it is for", which.word());
        assert!(line.chars().count() <= calm::HINT_CHARS_MOST, "{}: in one short line", which.word());
    }
}
