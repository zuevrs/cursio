//! The rows of a page in a window of 200 to 520 points (`fix14_narrow_windows`): the title and its words keep a line to read in, and a
//! control that has no room beside them goes under them. A title broke letter by letter down the page (`T h e m e`, in the room that the
//! row of three theme pictures left it) and `Show Cursio` was a word to a line in 40 points.
//!
//! The search of the settings in a window of 520 points, where the pages are a strip over the page: Escape in it empties the words before it puts the settings away, and a press on a found
//! row goes to its page and puts the search away, as in a wide window. Nothing here pins a size, a colour or a word.

use super::welcome_settings::narrow;
use super::*;

/// The least of a title's box, as the page says it (`ROW_WORDS_LEAST`).
const LEAST: f32 = 120.0;

#[gpui_kit::test]
fn in_a_narrow_window_no_row_has_its_words_squeezed_to_less_than_a_line_to_read_in(cx: &mut TestAppContext) {
    for page in [Page::Appearance, Page::Shortcuts, Page::Terminal] {
        // One window for a page, made narrower step by step: a second `settings_window` while the first one's guard is held would wait
        // on the lock for ever.
        let (_guard, handle, _view) = settings_window(cx, page, &Config::default());
        for width in [520.0, 400.0, 300.0, 200.0] {
            let boxes = narrow(cx, handle, width, 900.0);
            let body = boxes.at("settings-body");
            let titles: Vec<(&String, &Spot)> = boxes.0.iter().filter(|(name, _)| name.starts_with("settings-row-")).collect();
            assert!(!titles.is_empty(), "{page:?} at {width}: no row is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
            for (name, spot) in titles {
                // A title is as wide as the least, or as wide as the page has when that is less (200 points leave a card of about 150).
                let least = LEAST.min(body.w - 2.0 * crate::controls::MD - 2.0 * crate::controls::MD);
                assert!(spot.w >= least - 0.5, "{page:?} at {width}: {name} is squeezed to {spot:?} in {body:?}");
            }
        }
    }
}

#[gpui_kit::test]
fn in_a_narrow_window_the_key_of_a_shortcut_goes_under_its_words_when_it_has_no_room_beside_them(cx: &mut TestAppContext) {
    // One window, made narrower: the guard of the first is still held when a second would be opened, and the lock is not reentrant.
    let (_guard, handle, _view) = settings_window(cx, Page::Shortcuts, &Config::default());
    let beside = narrow(cx, handle, 520.0, 900.0);
    let (words, key) = (beside.at("settings-row-show-cursio"), beside.at("shortcut-0"));
    assert!(words.right() <= key.x + 0.5, "at 520 the key has room beside its words: {words:?} {key:?}");
    let under = narrow(cx, handle, 300.0, 900.0);
    let (words, key) = (under.at("settings-row-show-cursio"), under.at("shortcut-0"));
    assert!(key.y >= words.y + 17.0, "at 300 the key goes under the words: {words:?} {key:?}");
    assert!(key.x >= words.x - 0.5 && key.right() <= under.at("settings-body").right() + 0.5, "{key:?} is whole in the body");
}

/// Escape, as the keyboard sends it to the window.
fn escape(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("escape").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
}

/// `words` typed into the search, with the keyboard in the settings, and the frame drawn.
fn type_in_the_search(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            window.focus(&view.focus, cx);
            view.type_search(words, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

fn searched(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).search.read(cx).text().to_string())
}

#[gpui_kit::test]
fn escape_in_the_search_of_a_narrow_window_empties_it_first_and_puts_the_settings_away_the_second_time(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let closes = Rc::new(RefCell::new(0usize));
    let counted = closes.clone();
    let _closing = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::Close) {
                *counted.borrow_mut() += 1;
            }
        })
    });
    narrow(cx, handle, 520.0, 700.0);
    type_in_the_search(cx, handle, &view, "blinking");
    assert!(!cx.update(|cx| view.read(cx).results_shown.is_empty()), "something is found for the words");
    escape(cx, handle);
    assert_eq!(searched(cx, &view), "", "the first Escape empties the search");
    assert_eq!(*closes.borrow(), 0, "and the settings stay");
    escape(cx, handle);
    assert_eq!(*closes.borrow(), 1, "the second puts them away");
}

#[gpui_kit::test]
fn a_press_on_a_found_row_of_a_narrow_window_goes_to_its_page_and_puts_the_search_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    narrow(cx, handle, 520.0, 700.0);
    type_in_the_search(cx, handle, &view, "blinking");
    let (page, _title, _group) = cx.update(|cx| view.read(cx).results_shown.first().copied()).expect("a row is found");
    assert_ne!(page, Page::General, "the first row found is on another page than the one that is open");
    click(cx, handle, "settings-result-0");
    assert_eq!(cx.update(|cx| view.read(cx).page), page, "the press opens the page of the row");
    assert_eq!(searched(cx, &view), "", "and the search is put away");
}
