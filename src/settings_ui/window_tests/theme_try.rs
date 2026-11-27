//! Settings, Appearance: a card of the theme and a card of a strip of looks tell the window which look the pointer is on, and that it left it
//! (`SettingsEvent::TryLook`), so that the window can wear the look while they stay, as the picker of looks does. What the window does with it is read in
//! `shell/settings_try_tests.rs`; here only what is told, and in which order, is.

use super::super::theme_carousel::cards;
use super::super::theme_pair::Wears;
use super::keyboard_page::point_at;
use super::*;

/// A file that says nothing about the looks.
const NOTHING_SAID: Wears = Wears { theme: ThemeChoice::Auto, light: ThemeChoice::Auto, dark: ThemeChoice::Auto };

/// The name that a script clicks a card by.
fn card_name(label: &str) -> String {
    format!("look-{}", crate::probe::slug(label, String::new))
}

/// What the window was told, in the order it was told it: `Some(look)` for a look that is tried on, `None` for the way back.
type Told = Rc<RefCell<Vec<Option<ThemeChoice>>>>;

fn listen_for_tries(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Told, gpui_kit::Subscription) {
    let told = Told::default();
    let heard = told.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::TryLook(look) = event {
                heard.borrow_mut().push(*look);
            }
        })
    });
    (told, listening)
}

/// The pointer, put on a corner of the window where no control is.
fn leave(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(2.0), px(2.0)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// The last thing the window was told.
fn last(told: &Told) -> Option<Option<ThemeChoice>> {
    told.borrow().last().copied()
}

#[gpui_kit::test]
fn the_pointer_on_a_card_of_the_theme_tells_its_look_and_off_the_card_it_tells_the_way_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (told, _listening) = listen_for_tries(cx, &view);
    assert_eq!(last(&told), None, "nothing is told before the pointer comes");
    point_at(cx, handle, &view, "theme-light");
    assert_eq!(last(&told), Some(Some(ThemeChoice::Light)));
    // To the card before it, and to the card after it: GPUI tells the leaving of the one and the coming of the other in an order that depends on which is
    // painted first, and the look that the pointer ends on is the one that is tried either way.
    point_at(cx, handle, &view, "theme-dark");
    assert_eq!(last(&told), Some(Some(ThemeChoice::Dark)), "the pointer went from the second card to the first");
    point_at(cx, handle, &view, "theme-light");
    assert_eq!(last(&told), Some(Some(ThemeChoice::Light)), "and from the first to the second");
    point_at(cx, handle, &view, "theme-auto");
    assert_eq!(last(&told), Some(Some(ThemeChoice::Auto)));
    leave(cx, handle);
    assert_eq!(last(&told), Some(None), "off the cards the window is told to go back");
    let heard = told.borrow().len();
    leave(cx, handle);
    assert_eq!(told.borrow().len(), heard, "a pointer that stays away says nothing more");
}

#[gpui_kit::test]
fn the_pointer_on_a_card_of_a_strip_tells_that_look_whatever_mode_the_window_is_in_and_off_the_cards_it_tells_the_way_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (told, _listening) = listen_for_tries(cx, &view);
    let (light, dark) = (cards(Appearance::Light, NOTHING_SAID), cards(Appearance::Dark, NOTHING_SAID));
    point_at(cx, handle, &view, &card_name(light[1].label));
    assert_eq!(last(&told), Some(Some(ThemeChoice::from_word(light[1].scheme.id))));
    // A card of the other strip is tried on as well: the pointer is the preview, and the window is Auto and does not change its mode for it.
    point_at(cx, handle, &view, &card_name(dark[1].label));
    assert_eq!(last(&told), Some(Some(ThemeChoice::from_word(dark[1].scheme.id))));
    point_at(cx, handle, &view, &card_name(light[2].label));
    assert_eq!(last(&told), Some(Some(ThemeChoice::from_word(light[2].scheme.id))));
    // Cursio's own look of a mode is tried by its own word, which is what the theme above says for it.
    point_at(cx, handle, &view, &card_name(dark[0].label));
    assert_eq!(last(&told), Some(Some(ThemeChoice::Dark)));
    leave(cx, handle);
    assert_eq!(last(&told), Some(None), "off the cards the window is told to go back");
}

#[gpui_kit::test]
fn a_card_that_is_pressed_is_a_pick_and_not_a_try(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (told, _listening) = listen_for_tries(cx, &view);
    let (picked, _hearing) = listen(cx, &view);
    let card = card_name(cards(Appearance::Light, NOTHING_SAID)[1].label);
    point_at(cx, handle, &view, &card);
    let tried = told.borrow().len();
    click(cx, handle, &card);
    assert_eq!(picked.borrow().len(), 1, "the press picked the look");
    assert_eq!(told.borrow().len(), tried, "and told no way back: the window keeps the look that it was shown");
}
