//! The keys of a strip of looks try the look they come to on the window, as the pointer does, and keep nothing: Enter, Space or a press picks the look that is shown, Escape puts the window back and
//! leaves the settings open, and going to another page does not leave a look on the window that was only being tried (`SettingsEvent::TryLook`). What the window does with what it is told is read
//! in `shell/settings_try_tests.rs`; here only what is told, and in which order, is.

use super::super::theme_carousel::{self, cards};
use super::super::theme_pair::{Wears, mode_word};
use super::rows_keyboard::{keyboard_is, tab_to, tap};
use super::*;

/// A file that says nothing about the looks.
const NOTHING_SAID: Wears = Wears { theme: ThemeChoice::Auto, light: ThemeChoice::Auto, dark: ThemeChoice::Auto };

/// The name that a script clicks a card by.
fn card_name(label: &str) -> String {
    format!("look-{}", crate::probe::slug(label, String::new))
}

/// What the window was told of the looks, in the order it was told it.
#[derive(Debug, Clone, PartialEq)]
enum Told {
    /// The window is asked to wear this look for as long as the settings stay on it, or (`None`) to go back to the one it wore.
    Try(Option<ThemeChoice>),
    /// A look was picked.
    Pick(Pick),
}

type Heard = Rc<RefCell<Vec<Told>>>;

fn listen_for_looks(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Heard, gpui_kit::Subscription) {
    let heard = Heard::default();
    let told = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::TryLook(look) => told.borrow_mut().push(Told::Try(*look)),
            SettingsEvent::Pick(pick) if matches!(pick, Pick::Theme(_) | Pick::ThemeLight(_) | Pick::ThemeDark(_)) => told.borrow_mut().push(Told::Pick(pick.clone())),
            _ => {}
        })
    });
    (heard, listening)
}

/// Tab to the card of the Dark strip that Tab stops on, and the cards of that strip.
fn on_the_dark_strip(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<theme_carousel::Card> {
    drawn(cx, handle);
    let dark = cards(Appearance::Dark, NOTHING_SAID);
    assert!(tab_to(cx, handle, view, &card_name(dark[0].label), 140), "Tab comes to the card of the Dark strip");
    dark
}

#[gpui_kit::test]
fn an_arrow_from_a_card_of_a_strip_shows_the_look_it_comes_to_and_picks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (heard, _listening) = listen_for_looks(cx, &view);
    let dark = on_the_dark_strip(cx, handle, &view);
    tap(cx, handle, "right");
    assert_eq!(keyboard_is(cx, &view).0, card_name(dark[1].label), "the keyboard goes with the arrow");
    assert_eq!(*heard.borrow(), [Told::Try(Some(dark[1].try_as))], "the look that the arrow came to is shown, and nothing is picked");
    tap(cx, handle, "right");
    assert_eq!(heard.borrow().last(), Some(&Told::Try(Some(dark[2].try_as))), "from one look to the next, with no way back told between");
    tap(cx, handle, "left");
    assert_eq!(heard.borrow().last(), Some(&Told::Try(Some(dark[1].try_as))), "and back");
    assert!(!heard.borrow().iter().any(|told| matches!(told, Told::Pick(_) | Told::Try(None))), "{:?}", heard.borrow());
}

#[gpui_kit::test]
fn enter_picks_the_look_that_is_shown_and_tells_no_way_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (heard, _listening) = listen_for_looks(cx, &view);
    let dark = on_the_dark_strip(cx, handle, &view);
    tap(cx, handle, "right");
    tap(cx, handle, "right");
    let tried = heard.borrow().len();
    tap(cx, handle, "enter");
    let after: Vec<Told> = heard.borrow()[tried..].to_vec();
    assert_eq!(after, [Told::Pick(dark[2].pick.clone())], "Enter keeps the look the keys are on, and the window is not told to go back: it keeps the look it was shown");
}

#[gpui_kit::test]
fn escape_puts_the_window_back_and_the_settings_stay(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (heard, _listening) = listen_for_looks(cx, &view);
    let dark = on_the_dark_strip(cx, handle, &view);
    tap(cx, handle, "right");
    assert_eq!(heard.borrow().last(), Some(&Told::Try(Some(dark[1].try_as))));
    tap(cx, handle, "escape");
    assert_eq!(heard.borrow().last(), Some(&Told::Try(None)), "Escape asks the window to go back to the look it wore");
    assert!(!heard.borrow().iter().any(|told| matches!(told, Told::Pick(_))), "and nothing was picked: {:?}", heard.borrow());
    assert!(said(cx, &view).contains(&format!("theme carousel {}", mode_word(Appearance::Dark))), "the settings are still on the page: {}", said(cx, &view));
    let told = heard.borrow().len();
    tap(cx, handle, "right");
    assert_eq!(heard.borrow().len(), told + 1, "and the next arrow tries again");
}

#[gpui_kit::test]
fn going_to_another_page_puts_the_window_back_from_a_look_that_was_only_tried(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (heard, _listening) = listen_for_looks(cx, &view);
    let dark = on_the_dark_strip(cx, handle, &view);
    tap(cx, handle, "right");
    assert_eq!(heard.borrow().last(), Some(&Told::Try(Some(dark[1].try_as))));
    click(cx, handle, &format!("page-{}", Page::General.name()));
    assert_eq!(heard.borrow().last(), Some(&Told::Try(None)), "a page that has no looks does not hold the window in one that was not kept");
    let told = heard.borrow().len();
    click(cx, handle, &format!("page-{}", Page::Appearance.name()));
    assert_eq!(heard.borrow().len(), told, "and coming back tells nothing: the look was put back once");
}

#[gpui_kit::test]
fn a_look_that_was_picked_leaves_nothing_for_escape_to_take_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (heard, _listening) = listen_for_looks(cx, &view);
    let dark = on_the_dark_strip(cx, handle, &view);
    tap(cx, handle, "right");
    tap(cx, handle, "enter");
    let told = heard.borrow().len();
    // Escape after the pick has no look to put back: it is the page's own key again.
    tap(cx, handle, "escape");
    assert!(!heard.borrow()[told..].iter().any(|told| matches!(told, Told::Try(None))), "a picked look is the window's: {:?}", heard.borrow());
    assert_eq!(heard.borrow().iter().filter(|told| matches!(told, Told::Pick(_))).count(), 1, "one pick: {:?} of {}", heard.borrow(), dark.len());
}
