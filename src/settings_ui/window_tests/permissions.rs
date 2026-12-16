//! The page `macOS permissions` (b2608): a row for each of Screen Recording, Accessibility, Microphone, Speech Recognition and Notifications, each saying how macOS stands towards Cursio, what works
//! because of it, and a button that asks and opens the right pane of System Settings. macOS is never asked here and no pane is opened: `Fake` says what it has allowed and keeps what
//! was asked of it and what was opened.

use super::mac_only_rows::PretendWindows;
use super::welcome_settings::narrow;
use super::*;
use crate::screen::{Access, Need};
use crate::settings_ui::permissions_page::Fake;
use crate::speech;

pub(super) const NONE: Access = Access { recording: false, accessibility: false };
pub(super) const SCREEN_ONLY: Access = Access { recording: true, accessibility: false };

/// The five, by the word that names their controls to a script, in the order of the page.
const WORDS: [&str; 5] = ["screen-recording", "accessibility", "microphone", "speech-recognition", "notifications"];

/// The page, opened over a window that was opened on another page: the Mac is `fake` from the moment the page opens, so that nothing is asked of macOS. The card has risen when this
/// returns (its 120 ms arrival would put a box a fraction of a point off).
pub(super) fn page(cx: &mut TestAppContext, fake: &Rc<RefCell<Fake>>) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.permissions_system = Box::new(fake.clone());
            view.go(Page::Permissions, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    (guard, handle, view)
}

/// The window comes back to the front: the system says it was not and then was (as `tools_screen` does).
pub(super) fn comes_back(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let mut away = gpui_kit::VisualTestContext::from_window(handle, cx);
    away.deactivate_window();
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
}

pub(super) fn go(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, page: Page) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(page, window, cx))).expect("the window is open");
}

/// How many times the window asked to be allowed to listen, which it asks of macOS itself.
pub(super) fn hear_allow_voice(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<std::cell::Cell<usize>>, gpui_kit::Subscription) {
    let count = Rc::new(std::cell::Cell::new(0usize));
    let heard = count.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::AllowVoice) {
                heard.set(heard.get() + 1);
            }
        })
    });
    (count, listening)
}

#[gpui_kit::test]
fn the_page_has_a_row_for_each_of_the_five_in_order_with_how_macos_stands_and_a_button_on_one_line(cx: &mut TestAppContext) {
    // MENDED to the new fact (the calm page): a thing that is allowed has no button, there is nothing to open, so the rows that have one are the rows of what is not allowed. (And to the NEW fact
    // of a row for the speech recognition: the Mac here refuses both halves of the voice.)
    let fake = Fake::saying(NONE, speech::Access::Ready, Some(1));
    fake.borrow_mut().voice = Some(speech::Standing { microphone: speech::Grant::Refused, speech: speech::Grant::Refused, can_ask: true });
    let (_guard, handle, view) = page(cx, &fake);
    let boxes = drawn(cx, handle);
    let mut over = f32::MIN;
    for word in WORDS {
        let (standing, button) = (boxes.at(&format!("permission-{word}-standing")), boxes.at(&format!("permission-{word}-open")));
        assert!(same(standing.middle(), button.middle()), "{word}: the word and the button are on one line: {standing:?} {button:?}");
        assert!(standing.right() <= button.x + 0.5, "{word}: the word stands left of the button: {standing:?} {button:?}");
        assert!(button.y > over, "{word}: the rows follow in the order of the page: {button:?} after {over}");
        assert!(button.h >= 24.0 && button.w >= 24.0, "{word}: the button is a hand wide: {button:?}");
        over = button.bottom() - 1.0;
    }
    assert!(boxes.has("page-permissions"), "the page has its place in the list: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let told = said(cx, &view);
    assert!(
        told.contains("  permissions: screen-recording not-allowed; accessibility not-allowed; microphone not-allowed; speech-recognition not-allowed; notifications not-allowed\n"),
        "the page says how macOS stands to a script: {told}"
    );
    assert!(fake.borrow().asked.is_empty() && fake.borrow().opened.is_empty(), "opening the page asks macOS nothing and opens nothing");
}

#[gpui_kit::test]
fn what_is_allowed_says_so_in_a_word_and_has_no_button_and_what_is_not_has_one(cx: &mut TestAppContext) {
    // MENDED to the new fact (the calm page): the button of a thing that is allowed, `System Settings` that only opened its pane, is gone; the word stays, and nothing is asked or opened.
    let fake = Fake::saying(SCREEN_ONLY, speech::Access::Ready, Some(2));
    let (_guard, handle, view) = page(cx, &fake);
    let boxes = drawn(cx, handle);
    for word in WORDS {
        assert!(boxes.has(&format!("permission-{word}-standing")), "{word} says how macOS stands: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    for word in ["screen-recording", "microphone", "speech-recognition", "notifications"] {
        assert!(!boxes.has(&format!("permission-{word}-open")), "{word} is allowed: there is nothing to open");
    }
    assert!(boxes.has("permission-accessibility-open"), "what is not allowed has its button");
    let told = said(cx, &view);
    assert!(
        told.contains("  permissions: screen-recording allowed; accessibility not-allowed; microphone allowed; speech-recognition allowed; notifications allowed\n"),
        "the page says how macOS stands to a script: {told}"
    );
    assert!(fake.borrow().asked.is_empty() && fake.borrow().opened.is_empty(), "macOS is asked for nothing that it has already allowed, and nothing is opened");
}

#[gpui_kit::test]
fn a_press_asks_macos_for_that_one_thing_and_opens_its_pane(cx: &mut TestAppContext) {
    for (word, need) in [("screen-recording", Need::Recording), ("accessibility", Need::Accessibility)] {
        let fake = Fake::saying(NONE, speech::Access::Ready, Some(2));
        let (_guard, handle, _view) = page(cx, &fake);
        click(cx, handle, &format!("permission-{word}-open"));
        assert_eq!(fake.borrow().asked, [need], "{word}: one press asks for the one thing and not the other");
        assert_eq!(fake.borrow().opened, [need.pane_address()], "{word}: and opens its pane");
    }
}

#[gpui_kit::test]
fn the_microphone_never_asked_has_the_window_ask_macos_and_one_that_was_refused_opens_its_pane(cx: &mut TestAppContext) {
    {
        // Never asked: there is nothing in the pane to switch on yet, so macOS's own question is asked (by the window, as the Dictation page asks it) and no pane opens.
        let fake = Fake::saying(Access::ALL, speech::Access::Undecided, Some(2));
        let (_guard, handle, view) = page(cx, &fake);
        let (asked_for_voice, _listening) = hear_allow_voice(cx, &view);
        assert!(said(cx, &view).contains("microphone not-asked"), "{}", said(cx, &view));
        click(cx, handle, "permission-microphone-open");
        assert_eq!(asked_for_voice.get(), 1, "the press asks for the microphone once");
        assert!(fake.borrow().opened.is_empty() && fake.borrow().asked.is_empty(), "no pane is opened for a thing that was never asked");
    }
    // MENDED to the NEW fact (a row of its own for each of the two): what macOS refused is the row that has the way to its own pane, and the other, that is allowed, has no button.
    for (why, word, pane) in [
        ("The microphone is off for Cursio", "microphone", "Privacy_Microphone"),
        ("Speech Recognition is off for Cursio", "speech-recognition", "Privacy_SpeechRecognition"),
    ] {
        let fake = Fake::saying(Access::ALL, speech::Access::Refused(why.to_string()), Some(2));
        let (_guard, handle, view) = page(cx, &fake);
        let (asked_for_voice, _listening) = hear_allow_voice(cx, &view);
        assert!(said(cx, &view).contains(&format!("{word} not-allowed")), "{}", said(cx, &view));
        click(cx, handle, &format!("permission-{word}-open"));
        assert_eq!(asked_for_voice.get(), 0, "a refusal is mended in the pane: asking again would show nothing");
        let opened = fake.borrow().opened.clone();
        assert!(opened.len() == 1 && opened[0].ends_with(pane), "{why}: opens {pane}: {opened:?}");
    }
}

#[gpui_kit::test]
fn notifications_only_open_their_pane_for_the_first_banner_is_what_asks(cx: &mut TestAppContext) {
    // MENDED to the new fact (the calm page): banners that were never asked have no button (the first banner asks, and there is nothing in the pane yet) and banners that are allowed have none either;
    // a refusal, and what the system has not said yet, have the one that opens the pane.
    for banners in [Some(0), Some(1), Some(2), None] {
        let fake = Fake::saying(Access::ALL, speech::Access::Ready, banners);
        let (_guard, handle, view) = page(cx, &fake);
        let has_button = matches!(banners, Some(1) | None);
        assert_eq!(drawn(cx, handle).has("permission-notifications-open"), has_button, "{banners:?}");
        if has_button {
            click(cx, handle, "permission-notifications-open");
            let opened = fake.borrow().opened.clone();
            assert!(opened.len() == 1 && opened[0].contains("Notifications"), "{banners:?}: {opened:?}");
        }
        assert!(fake.borrow().asked.is_empty(), "{banners:?}: the page never asks for banners: {:?}", fake.borrow().asked);
        let word = match banners {
            Some(0) => "not-asked",
            Some(1) => "not-allowed",
            Some(_) => "allowed",
            None => "not-known",
        };
        assert!(said(cx, &view).contains(&format!("notifications {word}\n")), "{banners:?}: {}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_page_reads_macos_again_when_the_window_comes_back_and_only_while_it_is_the_page(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Refused("The microphone is off for Cursio".into()), Some(1));
    let (_guard, handle, view) = page(cx, &fake);
    // The recognizer is allowed here (the Mac refuses the microphone only), so the line has it so.
    let nothing = "  permissions: screen-recording not-allowed; accessibility not-allowed; microphone not-allowed; speech-recognition allowed; notifications not-allowed\n";
    assert!(said(cx, &view).contains(nothing), "{}", said(cx, &view));

    // The person switches the screen and the mouse on in System Settings. Until they come back the page says what it said.
    fake.borrow_mut().screen = Access::ALL;
    assert!(said(cx, &view).contains(nothing), "nothing asked macOS again: {}", said(cx, &view));
    let looked = fake.borrow().looked.get();
    comes_back(cx, handle);
    assert!(fake.borrow().looked.get() > looked, "the window at the front looked again");
    let told = said(cx, &view);
    assert!(told.contains("screen-recording allowed; accessibility allowed; microphone not-allowed;"), "{told}");
    assert!(drawn(cx, handle).has("permission-screen-recording-standing"));

    // On another page the window coming back reads nothing and the dump has no line of it; the page reads when it is opened.
    go(cx, handle, &view, Page::Terminal);
    let looked = fake.borrow().looked.get();
    comes_back(cx, handle);
    assert_eq!(fake.borrow().looked.get(), looked, "what is not drawn is not looked into");
    assert!(!said(cx, &view).contains("permissions:"), "{}", said(cx, &view));
    fake.borrow_mut().screen = SCREEN_ONLY;
    go(cx, handle, &view, Page::Permissions);
    // MENDED to the NEW fact: the mouse and the keyboard were allowed when the page last looked and are off now, so the page says they were switched off, not that they are refused.
    assert!(said(cx, &view).contains("screen-recording allowed; accessibility revoked;"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_press_reads_macos_again_so_that_what_the_system_answered_at_once_is_shown(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Ready, Some(2));
    let (_guard, handle, view) = page(cx, &fake);
    assert!(said(cx, &view).contains("screen-recording not-allowed"), "{}", said(cx, &view));
    // macOS says yes the moment it is asked (a person who allowed it before and revoked nothing), and the page shows it without the window leaving the front.
    fake.borrow_mut().screen = Access::ALL;
    click(cx, handle, "permission-screen-recording-open");
    assert!(said(cx, &view).contains("screen-recording allowed; accessibility allowed"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_search_finds_each_row_by_the_words_a_person_would_type(cx: &mut TestAppContext) {
    let fake = Fake::saying(Access::ALL, speech::Access::Ready, Some(2));
    let (_guard, handle, view) = page(cx, &fake);
    for (query, title) in [
        ("screen recording", "Screen Recording"),
        ("record the screen", "Screen Recording"),
        ("accessibility", "Accessibility"),
        ("click type control", "Accessibility"),
        ("microphone", "Microphone"),
        ("speech recognition", "Microphone"),
        ("speech recognition", "Speech Recognition"),
        ("notifications", "Notifications"),
        ("banners", "Notifications"),
        ("permissions", "Screen Recording"),
        ("privacy", "Microphone"),
    ] {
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
        assert!(found.iter().any(|(page, found, ..)| *page == Page::Permissions && *found == title), "{query:?} finds {title:?} on the page: {found:?}");
    }
}

#[gpui_kit::test]
fn on_windows_there_is_no_such_page_in_the_list_and_no_search_finds_a_row_of_it(cx: &mut TestAppContext) {
    let fake = Fake::saying(Access::ALL, speech::Access::Ready, Some(2));
    let (_guard, handle, view) = page(cx, &fake);
    assert!(drawn(cx, handle).has("page-permissions"), "a Mac lists it");
    go(cx, handle, &view, Page::General);
    let _windows = PretendWindows::on();
    assert!(!Page::Permissions.listed() && !Page::listed_pages().contains(&Page::Permissions), "Windows asks a program for none of the four");
    assert!(!drawn(cx, handle).has("page-permissions"), "the list of a Windows page has no row for it");
    for query in ["screen recording", "microphone", "speech recognition", "permissions", "accessibility"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().all(|(page, ..)| *page != Page::Permissions), "{query:?} finds a row of a page that Windows has not: {found:?}");
    }
}

#[gpui_kit::test]
fn in_the_narrowest_window_every_row_is_whole_and_every_button_a_hand_wide(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Undecided, None);
    let (_guard, handle, _view) = page(cx, &fake);
    let boxes = narrow(cx, handle, 560.0, 900.0);
    let body = boxes.at("settings-body");
    assert!(body.w < 560.0 && body.w > 300.0, "the page is drawn in the narrow window: {body:?}");
    for word in WORDS {
        for name in [format!("permission-{word}-standing"), format!("permission-{word}-open")] {
            let spot = boxes.at(&name);
            assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "{name} {spot:?} is not whole in {body:?}");
            assert!(spot.w >= 24.0 && spot.h >= 17.0, "{name} is squeezed to {spot:?}");
        }
        assert!(boxes.at(&format!("permission-{word}-open")).h >= 24.0, "{word}: the button is a hand tall");
    }
    // What macOS says of each (`permission-<word>-standing`) is words to read, 19 high like any line of a row: the button beside it is what a hand presses,
    // and it was measured above to be a hand tall.
    let standings: Vec<String> = WORDS.iter().map(|word| format!("permission-{word}-standing")).collect();
    let mut excused: Vec<(&str, &str)> = super::agents::NOT_PRESSED.to_vec();
    for name in &standings {
        excused.push((name.as_str(), "how macOS stands, as words to read: the button beside it is pressed"));
    }
    let misses = crate::controls::under_hit(&excused);
    assert!(misses.is_empty(), "controls of the page of permissions that are under {} points a side:\n{}", crate::controls::HIT, misses.join("\n"));
}
