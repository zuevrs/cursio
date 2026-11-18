//! Settings, Appearance: a card of the theme and a row of the lists under Auto tell the window which look the pointer or the keys are on, and that they left it
//! (`SettingsEvent::TryLook`), so that the window can wear the look while they stay, as the picker of looks does. What the window does with it is read in
//! `shell/settings_try_tests.rs`; here only what is told, and in which order, is.

use super::super::theme_pair::choices;
use super::keyboard_page::{point_at, touch};
use super::rows_keyboard::tap;
use super::*;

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
fn the_pointer_on_a_row_of_a_list_tells_that_look_and_escape_tells_the_way_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (told, _listening) = listen_for_tries(cx, &view);
    touch(cx, handle, &view, "select-scheme-light");
    assert_eq!(last(&told), None, "opening the list tries nothing: the look that is worn is the one that is chosen");
    point_at(cx, handle, &view, "scheme-light-solarized-light");
    assert_eq!(last(&told), Some(Some(ThemeChoice::from_word("solarized-light"))));
    point_at(cx, handle, &view, "scheme-light-gruvbox-light");
    assert_eq!(last(&told), Some(Some(ThemeChoice::from_word("gruvbox-light"))));
    tap(cx, handle, "escape");
    assert_eq!(last(&told), Some(None), "Escape puts the list away and the window back");
    assert!(!drawn(cx, handle).has("scheme-light-solarized-light"), "the list is shut");
}

#[gpui_kit::test]
fn the_keys_on_a_row_tell_that_look_and_return_on_the_look_that_is_worn_tells_the_way_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (told, _listening) = listen_for_tries(cx, &view);
    touch(cx, handle, &view, "select-scheme-light");
    // The keys start on the look that is chosen, Cursio's own, which is the first row; Down walks to the one after it.
    let second = choices(Appearance::Light, ThemeChoice::Auto)[1].scheme.id;
    tap(cx, handle, "down");
    assert_eq!(last(&told), Some(Some(ThemeChoice::from_word(second))));
    tap(cx, handle, "up");
    assert_eq!(last(&told), Some(Some(ThemeChoice::Light)), "back on Cursio's own look of the side, which is tried by its own word");
    tap(cx, handle, "enter");
    assert_eq!(last(&told), Some(None), "Return on the look that is worn takes nothing and puts the window back");
    assert!(!drawn(cx, handle).has(&format!("scheme-light-{second}")), "the list is shut");
}

#[gpui_kit::test]
fn a_row_that_is_taken_is_a_pick_and_not_a_try(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (told, _listening) = listen_for_tries(cx, &view);
    let (picked, _hearing) = listen(cx, &view);
    touch(cx, handle, &view, "select-scheme-light");
    point_at(cx, handle, &view, "scheme-light-solarized-light");
    let tried = told.borrow().len();
    touch(cx, handle, &view, "scheme-light-solarized-light");
    assert_eq!(picked.borrow().len(), 1, "the press picked the look");
    assert_eq!(told.borrow().len(), tried, "and told no way back: the window keeps the look that it was shown");
}
