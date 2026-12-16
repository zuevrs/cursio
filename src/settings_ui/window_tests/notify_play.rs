//! Settings, Notifications: what the button that plays the tone of an event does and does not do, and what the events card says of the ways that are on and quiet. The button plays the one tone that
//! stands in the list of its event, once, and nothing else (no banner, no test notification, no pick); it plays nothing where the tone would not be heard (the Sound switch of the event is off, or
//! a Focus is on and `Mute in Focus` holds the tones) and the line of the event says why; a press while a tone of the page still sounds is let go of. The Mac is a `Fake` that says what it says
//! and keeps what it was asked: a Focus is read and never asked for, and no pane is opened. No sound is made and no banner shown: the window is only asked to.

use super::*;
use super::keyboard_page::touch;
use super::rows_keyboard::{keyboard_is, tab_to, tap};
use super::super::notify_events::TONE_HOLD;
use crate::config::SoundTone;
use crate::screen::Access;
use crate::settings_ui::permissions_page::Fake;
use crate::speech;

/// What the window was asked to do by a press, in the order of the presses.
#[derive(Clone, Debug, PartialEq)]
enum Asked {
    Tone(SoundTone),
    Test,
    Other,
}

/// Every thing that the window tells the shell, except the picks of the settings: a tone, a test notification, and anything else.
fn listen_to_all(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<Vec<Asked>>>, gpui_kit::Subscription) {
    let asked = Rc::new(RefCell::new(Vec::<Asked>::new()));
    let heard = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::Pick(_) => {}
            SettingsEvent::PlayTone(tone) => heard.borrow_mut().push(Asked::Tone(*tone)),
            SettingsEvent::TestNotification => heard.borrow_mut().push(Asked::Test),
            _ => heard.borrow_mut().push(Asked::Other),
        })
    });
    (asked, listening)
}

/// The page `Notifications` over a window that was opened on another page, the Mac being `fake` from the moment it opens, so that nothing is asked of it.
fn page(cx: &mut TestAppContext, config: &Config, fake: &Rc<RefCell<Fake>>) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::General, config);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.permissions_system = Box::new(fake.clone());
            view.go(Page::Notifications, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    (guard, handle, view)
}

/// The window comes back to the front: the system says it was not and then was.
fn comes_back(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let mut away = gpui_kit::VisualTestContext::from_window(handle, cx);
    away.deactivate_window();
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
}

/// The Mac that says nothing of a Focus and has nothing asked of it.
fn mac(focus: Option<bool>) -> Rc<RefCell<Fake>> {
    let fake = Fake::saying(Access::ALL, speech::Access::Ready, Some(2));
    fake.borrow_mut().focus = focus;
    fake
}

/// Whether the Mac was asked for something or sent somewhere: it must not be, by a page that looks and by a button that plays.
fn was_left_alone(fake: &Rc<RefCell<Fake>>) -> bool {
    let fake = fake.borrow();
    fake.asked.is_empty() && fake.opened.is_empty()
}

fn sound_of(done: bool, focus_mute: bool) -> Config {
    Config::parse(&format!("[notifications]\ndone_sound = {done}\nfocus_mute = {focus_mute}\n")).unwrap()
}

#[gpui_kit::test]
fn a_press_plays_the_tone_of_its_event_once_and_asks_for_nothing_else(cx: &mut TestAppContext) {
    let fake = mac(None);
    let (_guard, handle, view) = page(cx, &sound_of(true, true), &fake);
    let (asked, _listening) = listen_to_all(cx, &view);
    touch(cx, handle, &view, "play-sound-done");
    assert_eq!(*asked.borrow(), [Asked::Tone(SoundTone::Bell)], "one tone, the one in the list, and no banner, no test and nothing else");
    assert!(!said(cx, &view).contains("notify play muted"), "{}", said(cx, &view));
    assert!(was_left_alone(&fake), "playing a tone asks the Mac for nothing and opens no pane: {:?}", fake.borrow().asked);
}

#[gpui_kit::test]
fn an_event_whose_sound_is_off_plays_nothing_and_its_line_says_why_until_the_sound_is_on(cx: &mut TestAppContext) {
    let fake = mac(None);
    let (_guard, handle, view) = page(cx, &sound_of(false, true), &fake);
    let (asked, _listening) = listen_to_all(cx, &view);
    // Before the press nothing is said: a switch that is off needs no line to say it is.
    assert!(!drawn(cx, handle).has("notify-grid-why-done-sound-off"));
    touch(cx, handle, &view, "play-sound-done");
    assert!(asked.borrow().is_empty(), "the tone of an event whose sound is off is not played: {:?}", asked.borrow());
    assert!(drawn(cx, handle).has("notify-grid-why-done-sound-off"), "and the line of the event says so");
    assert!(said(cx, &view).contains("  notify play muted: done\n"), "{}", said(cx, &view));
    // The other events say nothing of it.
    assert!(!drawn(cx, handle).0.keys().any(|name| name.starts_with("notify-grid-why-needs-")));
    // The sound is switched on (the file is read again): the line goes with its reason, and the same button plays.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&sound_of(true, true), ThemeChoice::Auto, cx))).expect("the window is open");
    assert!(!drawn(cx, handle).has("notify-grid-why-done-sound-off"), "the reason is gone");
    touch(cx, handle, &view, "play-sound-done");
    assert_eq!(*asked.borrow(), [Asked::Tone(SoundTone::Bell)]);
    assert!(was_left_alone(&fake));
}

#[gpui_kit::test]
fn a_focus_that_is_on_holds_the_tones_where_mute_in_focus_says_so_and_says_so_before_any_press(cx: &mut TestAppContext) {
    let fake = mac(Some(true));
    let (_guard, handle, view) = page(cx, &sound_of(true, true), &fake);
    let (asked, _listening) = listen_to_all(cx, &view);
    // The line stands as the standing of the event, with no press: the Sound of Done is on and says nothing now.
    assert!(drawn(cx, handle).has("notify-grid-why-done-focus-on"), "{:?}", drawn(cx, handle).0.keys().filter(|name| name.starts_with("notify-grid-why-")).collect::<Vec<_>>());
    assert!(!drawn(cx, handle).has("notify-grid-why-needs-focus-on"), "an event whose sound is off has no tone for a Focus to hold");
    assert!(said(cx, &view).contains("  notify held: done [focus-on]\n") && said(cx, &view).contains("  notify focus: on\n"), "{}", said(cx, &view));
    touch(cx, handle, &view, "play-sound-done");
    assert!(asked.borrow().is_empty(), "no tone is played into a Focus: {:?}", asked.borrow());
    assert!(said(cx, &view).contains("  notify play muted: done\n"), "{}", said(cx, &view));
    // `Mute in Focus` is off: the tone is the person's to hear, and the line is gone.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&sound_of(true, false), ThemeChoice::Auto, cx))).expect("the window is open");
    assert!(!drawn(cx, handle).has("notify-grid-why-done-focus-on"));
    touch(cx, handle, &view, "play-sound-done");
    assert_eq!(*asked.borrow(), [Asked::Tone(SoundTone::Bell)]);
    assert!(was_left_alone(&fake), "a Focus is read and never asked for: {:?} {:?}", fake.borrow().asked, fake.borrow().opened);
}

#[gpui_kit::test]
fn a_focus_that_the_mac_does_not_say_is_not_claimed_and_one_that_is_off_holds_nothing(cx: &mut TestAppContext) {
    for focus in [None, Some(false)] {
        let fake = mac(focus);
        let (_guard, handle, view) = page(cx, &sound_of(true, true), &fake);
        let (asked, _listening) = listen_to_all(cx, &view);
        assert!(!drawn(cx, handle).0.keys().any(|name| name.starts_with("notify-grid-why-")), "{focus:?}");
        let expected = if focus.is_none() { "  notify focus: unknown\n" } else { "  notify focus: off\n" };
        assert!(said(cx, &view).contains(expected), "{focus:?}: {}", said(cx, &view));
        touch(cx, handle, &view, "play-sound-done");
        assert_eq!(*asked.borrow(), [Asked::Tone(SoundTone::Bell)], "{focus:?}");
    }
}

#[gpui_kit::test]
fn a_focus_that_began_after_the_page_looked_is_found_by_the_press_and_by_coming_back_to_the_window(cx: &mut TestAppContext) {
    let fake = mac(Some(false));
    let (_guard, handle, view) = page(cx, &sound_of(true, true), &fake);
    let (asked, _listening) = listen_to_all(cx, &view);
    assert!(!drawn(cx, handle).has("notify-grid-why-done-focus-on"));
    // The Focus begins while the page is open: the press asks the Mac again, and plays nothing.
    fake.borrow_mut().focus = Some(true);
    touch(cx, handle, &view, "play-sound-done");
    assert!(asked.borrow().is_empty(), "{:?}", asked.borrow());
    assert!(drawn(cx, handle).has("notify-grid-why-done-focus-on"));
    // It ends, and the window comes back to the front: the line is read again and goes, and what the last press was told goes with it.
    fake.borrow_mut().focus = Some(false);
    comes_back(cx, handle);
    assert!(!drawn(cx, handle).has("notify-grid-why-done-focus-on"));
    assert!(!said(cx, &view).contains("notify play muted"), "{}", said(cx, &view));
    assert!(fake.borrow().focus_looked.get() >= 3, "the page looked when it opened, the press looked, and the window coming back looked: {}", fake.borrow().focus_looked.get());
    assert!(was_left_alone(&fake));
}

#[gpui_kit::test]
fn a_second_press_while_the_tone_sounds_is_let_go_of_and_the_one_after_it_plays(cx: &mut TestAppContext) {
    let fake = mac(None);
    let (_guard, handle, view) = page(cx, &sound_of(true, true), &fake);
    let (asked, _listening) = listen_to_all(cx, &view);
    touch(cx, handle, &view, "play-sound-done");
    touch(cx, handle, &view, "play-sound-done");
    assert_eq!(*asked.borrow(), [Asked::Tone(SoundTone::Bell)], "the second press came while the first tone sounded: two tones never sound over one another");
    // The tone is over (a person waits for it): the next press plays.
    std::thread::sleep(TONE_HOLD + std::time::Duration::from_millis(60));
    touch(cx, handle, &view, "play-sound-done");
    assert_eq!(*asked.borrow(), [Asked::Tone(SoundTone::Bell), Asked::Tone(SoundTone::Bell)]);
}

#[gpui_kit::test]
fn the_test_notification_holds_the_buttons_back_while_its_tone_sounds_and_a_press_on_play_sends_no_test(cx: &mut TestAppContext) {
    let fake = mac(None);
    let (_guard, handle, view) = page(cx, &sound_of(true, true), &fake);
    let (asked, _listening) = listen_to_all(cx, &view);
    touch(cx, handle, &view, "notify-test");
    touch(cx, handle, &view, "play-sound-done");
    assert_eq!(*asked.borrow(), [Asked::Test], "the tone of the test is sounding: Play waits, and plays no banner of its own");
    std::thread::sleep(TONE_HOLD + std::time::Duration::from_millis(60));
    touch(cx, handle, &view, "play-sound-done");
    assert_eq!(*asked.borrow(), [Asked::Test, Asked::Tone(SoundTone::Bell)]);
}

#[gpui_kit::test]
fn the_button_of_an_event_is_a_stop_of_the_tab_key_and_enter_plays_it(cx: &mut TestAppContext) {
    let fake = mac(None);
    let (_guard, handle, view) = page(cx, &sound_of(true, true), &fake);
    let (asked, _listening) = listen_to_all(cx, &view);
    assert!(tab_to(cx, handle, &view, "play-sound-done", 80), "Tab comes to the button of Done");
    assert_eq!(keyboard_is(cx, &view), ("play-sound-done".to_string(), true), "and the ring is drawn on it");
    tap(cx, handle, "enter");
    assert_eq!(*asked.borrow(), [Asked::Tone(SoundTone::Bell)], "Enter is a press");
}

#[gpui_kit::test]
fn a_page_that_is_only_looked_at_asks_the_mac_for_nothing_and_never_asks_about_a_focus_by_name(cx: &mut TestAppContext) {
    let fake = mac(Some(true));
    let (_guard, handle, _view) = page(cx, &Config::default(), &fake);
    for width in [860.0, 640.0, 330.0] {
        super::welcome_settings::narrow(cx, handle, width, 1400.0);
    }
    comes_back(cx, handle);
    assert!(was_left_alone(&fake), "nothing was asked and nothing was opened by looking: {:?} {:?}", fake.borrow().asked, fake.borrow().opened);
    assert!(fake.borrow().focus_looked.get() >= 1, "a Focus is read, quietly, as the page opens");
}
