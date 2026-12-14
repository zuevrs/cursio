//! The one row of the Terminal page about keeping other programs from reading the keys, right after `Option as Meta`: `Secure Keyboard Entry`, a choice of `Off`, `Passwords` and `Always`
//! that writes the two keys `secure_keyboard_entry` (the lock, off until the file says it is on) and `auto_secure_input` (the lock at a password prompt, on until the file says it is not). It was
//! two switches until the pack of fewer rows. `secure_input_indication` has no control: it is a key of the file only. That the search finds it is the lock-step test of `searchable_of` against the rows.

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
fn the_terminal_page_has_one_row_for_the_two_keys_right_after_option_as_meta_in_plain_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = flat_items(view.items(Page::Terminal, window, cx));
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let meta = titles.iter().position(|title| *title == "Option as Meta").expect("the row of Option as Meta is there");
            assert_eq!(titles.get(meta + 1), Some(&"Secure Keyboard Entry"), "{titles:?}");
            // Mended to the NEW fact (fewer rows): the second switch is a word of the choice and has no row of its own.
            assert_eq!(titles.iter().filter(|title| title.contains("Secure") || title.contains("Protect")).count(), 1, "one row for both keys, and none for the lock: {titles:?}");
            let words = |at: usize| rows[at].detail.as_ref().map(|(words, _)| words.to_string());
            assert_eq!(words(meta + 1).as_deref(), Some("Other programs on this Mac cannot read what you type in Cursio"));
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_the_words_of_both_old_rows(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Terminal));
    let row = rows.iter().find(|row| row.0 == "Secure Keyboard Entry").unwrap_or_else(|| panic!("Secure Keyboard Entry is not searchable"));
    for words in ["keylogger", "sudo", "password"] {
        assert!(row.2.contains(words), "{words}: {row:?}");
    }
    let titles: Vec<&str> = rows.iter().map(|(title, ..)| *title).collect();
    let meta = titles.iter().position(|title| *title == "Option as Meta").unwrap();
    assert_eq!(titles[meta + 1], "Secure Keyboard Entry", "in the order of the page: {titles:?}");
    assert!(!titles.contains(&"Protect password prompts"), "{titles:?}");
}

#[gpui_kit::test]
fn a_press_on_a_word_of_the_choice_picks_the_choice_and_the_keys_it_writes_read_back_as_the_same_choice(cx: &mut TestAppContext) {
    use crate::config::SecureKeyboard;
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    for (name, choice) in [("always", SecureKeyboard::Always), ("off", SecureKeyboard::Off), ("passwords", SecureKeyboard::AtPrompts)] {
        let name = format!("secure-keyboard-entry-{name}");
        page_down_to(cx, handle, &view, &name);
        click(cx, handle, &name);
        let pick = picked.borrow().last().cloned();
        assert_eq!(pick, Some(Pick::SecureKeyboardChoice(choice)), "{name}");
        // What a press writes is read back as the choice it was (nothing is lost on the way through the file).
        let written = crate::config_edit::apply("", &Pick::SecureKeyboardChoice(choice).changes()).unwrap();
        let read = Config::parse(&written).unwrap();
        assert_eq!(SecureKeyboard::of(read.secure_keyboard_entry, read.auto_secure_input), choice, "{written}");
    }
    // The file that says nothing is `Passwords`, as it always was (the lock off, the protection of the prompts on).
    let none = Config::default();
    assert_eq!(SecureKeyboard::of(none.secure_keyboard_entry, none.auto_secure_input), SecureKeyboard::AtPrompts);
}
