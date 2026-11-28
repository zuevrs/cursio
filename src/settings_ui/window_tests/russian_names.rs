//! A Russian window is pressed by the same names as an English one on EVERY page: a control's name is made of the English of its title (`i18n::source` gives
//! the English back from the Russian that is drawn), so a Russian text that two different English titles share cannot be told back, and the script that presses
//! the control stops finding it in a window that speaks Russian. The language tests of the first slice draw three pages; this draws them all.

use super::*;
use crate::i18n::{self, Lang};

/// The names of the controls that a page draws, one for each.
fn named(cx: &mut TestAppContext, page: Page) -> Vec<String> {
    let _lock = lock_window();
    let (handle, _view) = settings_window_held(cx, page, &Config::default());
    let names = drawn(cx, handle).0.keys().cloned().collect();
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    names
}

#[gpui_kit::test]
fn every_page_drawn_in_russian_has_its_controls_under_the_names_they_have_in_english(cx: &mut TestAppContext) {
    let mut lost = Vec::new();
    for page in Page::ALL {
        let english = named(cx, page);
        let _speaking = i18n::forced::speak(Lang::Ru);
        let russian = named(cx, page);
        let gone: Vec<&String> = english.iter().filter(|name| !russian.contains(name)).collect();
        let new: Vec<&String> = russian.iter().filter(|name| !english.contains(name)).collect();
        if !gone.is_empty() || !new.is_empty() {
            lost.push(format!("{page:?}: only in English {gone:?}, only in Russian {new:?}"));
        }
    }
    assert!(lost.is_empty(), "{}", lost.join("\n"));
}
