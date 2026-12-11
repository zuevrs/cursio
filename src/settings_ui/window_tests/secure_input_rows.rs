//! The two switches of the Terminal page, right after `Option as Meta`: `Secure Keyboard Entry` (off until the file says it is on, writes
//! `secure_keyboard_entry`) and `Protect password prompts` (on until the file says it is not, writes `auto_secure_input`), each one row with
//! plain words. `secure_input_indication` has no switch: it is a key of the file only. That the search finds them is the lock-step test of
//! `searchable_of` against the rows.

use super::*;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again.
fn page_down_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn(cx, handle);
    let (body, at) = (first.at("settings-body"), first.at(name));
    let gone = cx.update(|cx| -f32::from(view.read(cx).scroll.offset().y));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y + gone - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}

#[gpui_kit::test]
fn the_terminal_page_has_one_row_for_each_key_right_after_option_as_meta_in_plain_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = flat_items(view.items(Page::Terminal, window, cx));
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let meta = titles.iter().position(|title| *title == "Option as Meta").expect("the row of Option as Meta is there");
            assert_eq!(titles.get(meta + 1), Some(&"Secure Keyboard Entry"), "{titles:?}");
            assert_eq!(titles.get(meta + 2), Some(&"Protect password prompts"), "{titles:?}");
            assert_eq!(titles.iter().filter(|title| title.contains("Secure") || title.contains("Protect")).count(), 2, "one row each, and none for the lock: {titles:?}");
            let words = |at: usize| rows[at].detail.as_ref().map(|(words, _)| words.to_string());
            assert_eq!(words(meta + 1).as_deref(), Some("Other programs on this Mac cannot read what you type in Cursio"));
            // b337: the row says the limit now (inside tmux nothing is seen that asks for a password), so this pin is mended to the new words.
            assert_eq!(words(meta + 2).as_deref(), Some("Secure Keyboard Entry comes on at a password prompt, but not inside tmux"));
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_search_finds_both_rows_by_the_words_of_what_they_guard(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Terminal));
    for (title, words) in [("Secure Keyboard Entry", "keylogger"), ("Protect password prompts", "sudo")] {
        let row = rows.iter().find(|row| row.0 == title).unwrap_or_else(|| panic!("{title} is not searchable"));
        assert!(row.2.contains(words), "{title}: {row:?}");
    }
    let titles: Vec<&str> = rows.iter().map(|(title, ..)| *title).collect();
    let meta = titles.iter().position(|title| *title == "Option as Meta").unwrap();
    assert_eq!(&titles[meta + 1..meta + 3], ["Secure Keyboard Entry", "Protect password prompts"], "in the order of the page: {titles:?}");
}

#[gpui_kit::test]
fn the_first_switch_is_off_until_the_file_says_it_is_on_and_the_second_is_on_until_it_says_not(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    page_down_to(cx, handle, &view, "secure-keyboard-entry");
    click(cx, handle, "secure-keyboard-entry");
    assert_eq!(*picked.borrow(), [Pick::SecureKeyboardEntry(true)], "the file says nothing: it is off, and a press turns it on");
    page_down_to(cx, handle, &view, "auto-secure-input");
    click(cx, handle, "auto-secure-input");
    assert_eq!(*picked.borrow(), [Pick::SecureKeyboardEntry(true), Pick::AutoSecureInput(false)], "the file says nothing: it is on, and a press turns it off");
    // What the file says is what the switches show: the first on and the second off, each press picks the other end.
    let said = Config { secure_keyboard_entry: true, auto_secure_input: false, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&said, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "secure-keyboard-entry");
    click(cx, handle, "secure-keyboard-entry");
    page_down_to(cx, handle, &view, "auto-secure-input");
    click(cx, handle, "auto-secure-input");
    assert_eq!(picked.borrow()[2..], [Pick::SecureKeyboardEntry(false), Pick::AutoSecureInput(true)]);
}
