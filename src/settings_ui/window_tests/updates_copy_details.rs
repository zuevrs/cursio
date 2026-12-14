//! `Copy details` on a row of the Updates page that failed: the press puts the words of the fault on the clipboard and the button says so, as the other copy buttons of the settings do, until the fault
//! reads another way. The windows are GPUI's test platform: nothing is reached and nothing is started.

use super::*;
use crate::settings_ui::updates_page::copy_details_label;
use crate::update_check::download::Standing;

const FAULT: &str = "Bad checksum, so the file was removed";

/// The download of a newer Cursio failed with `words`, as the window tells the page.
fn failed(cx: &mut TestAppContext, view: &Entity<SettingsView>, words: &str) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newer = Some(("0.1.0-alpha.99".to_string(), "https://github.com/cursio-dev/cursio/releases/latest".to_string()));
            view.update_standing(Standing::Failed(words.to_string()), cx);
        })
    });
}

#[test]
fn the_label_says_copied_only_for_the_row_and_the_words_that_were_copied() {
    let copied = Some(("cursio".to_string(), FAULT.to_string()));
    let offered = copy_details_label(None, "cursio", FAULT);
    let done = copy_details_label(copied.as_ref(), "cursio", FAULT);
    assert_ne!(done, offered, "after the press the button says that the words are copied");
    assert_eq!(copy_details_label(copied.as_ref(), "cursio", "The file could not be written"), offered, "a fault that reads another way is copied again");
    assert_eq!(copy_details_label(copied.as_ref(), "claude", FAULT), offered, "another row's button is not the one that was pressed");
}

#[gpui_kit::test]
fn copy_details_puts_the_fault_on_the_clipboard_and_remembers_which_words_it_copied(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    failed(cx, &view, FAULT);
    assert!(drawn(cx, handle).has("updates-copy-cursio"), "a download that failed offers `Copy details`");
    assert_eq!(cx.update(|cx| view.read(cx).about.details_copied.clone()), None, "a page that is only drawn has copied nothing");
    click(cx, handle, "updates-copy-cursio");
    let clipboard = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(clipboard.as_deref(), Some(FAULT));
    assert_eq!(cx.update(|cx| view.read(cx).about.details_copied.clone()), Some(("cursio".to_string(), FAULT.to_string())));
    // The page is told again of the same fault (the look ran once more): it is still copied. A fault that reads another way is not.
    failed(cx, &view, FAULT);
    let kept = cx.update(|cx| view.read(cx).about.details_copied.clone());
    assert_ne!(copy_details_label(kept.as_ref(), "cursio", FAULT), copy_details_label(None, "cursio", FAULT), "the same fault, told again, stays copied");
    let other = "The file could not be written";
    failed(cx, &view, other);
    let kept = cx.update(|cx| view.read(cx).about.details_copied.clone());
    assert_eq!(copy_details_label(kept.as_ref(), "cursio", other), copy_details_label(None, "cursio", other), "a fault that reads another way offers the copy again");
}
