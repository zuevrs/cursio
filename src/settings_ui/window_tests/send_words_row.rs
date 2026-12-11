//! Settings, Dictation: the row `Words that send` (b3379; the key `voice.send_words`): a field, `Use` and `Reset`, and one line that says what is understood now. What is typed is
//! written as a list apart by commas, trimmed and with none empty or twice; Return in the field is `Use`; the field says the list as it was kept; the block is shown where the page
//! has its other rows (dictation on) and nowhere else; and the search finds it by the words of Cursor's own row, `Voice Submit Keywords`.

use super::keyboard_page::touch;
use super::*;

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_send_words(text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn line(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).send_words_line())
}

fn is_set(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, words: &[&str]) {
    let mut config = Config::default();
    config.voice.send_words = words.iter().map(|word| word.to_string()).collect();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_row_is_on_the_dictation_page_under_the_switch_that_sends_with_a_field_and_two_buttons(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    open_more(cx, handle, &view, dictation_page::MORE_ID);
    touch(cx, handle, &view, "voice-send-words-field");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("voice-send-words-field") && boxes.has("voice-send-words-use") && boxes.has("voice-send-words-clear"));
    let (field, used, reset) = (boxes.at("voice-send-words-field"), boxes.at("voice-send-words-use"), boxes.at("voice-send-words-clear"));
    assert!(field.x < used.x && used.x < reset.x && same(field.y, used.y) && same(used.y, reset.y), "the field, then Use, then Reset, on one line: {field:?} {used:?} {reset:?}");
    assert!(boxes.at("voice-send").y < field.y, "the row is under the switch that presses Return every time");
    // DELETED: the pin of the word that the line said while the list was empty (`None`), which is no longer what the line says: it says what the row does (a pin of a word of the window).
    assert!(said(cx, &view).contains("voice send words: []"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn use_picks_the_words_as_a_list_and_return_in_the_field_does_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    open_more(cx, handle, &view, dictation_page::MORE_ID);
    let (picks, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, "  send ,, Submit ; go   ahead , send ");
    touch(cx, handle, &view, "voice-send-words-use");
    assert_eq!(*picks.borrow(), [Pick::DictationSendWords(vec!["send".to_string(), "Submit".to_string(), "go ahead".to_string()])]);
    // The field says the list as it was kept.
    let typed = cx.update(|cx| view.read(cx).send_words.read(cx).text().to_string());
    assert_eq!(typed, "send, Submit, go ahead");
    // Return, with the keyboard in the field.
    type_in(cx, handle, &view, "over");
    touch(cx, handle, &view, "voice-send-words-field");
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(picks.borrow().last(), Some(&Pick::DictationSendWords(vec!["over".to_string()])));
    assert_eq!(picks.borrow().len(), 2);
    // Only blanks and commas is no word: none.
    type_in(cx, handle, &view, " , ; ");
    touch(cx, handle, &view, "voice-send-words-use");
    assert_eq!(picks.borrow().last(), Some(&Pick::DictationSendWords(Vec::new())));
}

#[gpui_kit::test]
fn reset_puts_none_back_and_empties_the_field(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.voice.send_words = vec!["send".to_string(), "submit".to_string()];
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &config);
    open_more(cx, handle, &view, dictation_page::MORE_ID);
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-send-words-clear");
    assert_eq!(*picks.borrow(), [Pick::DictationSendWords(Vec::new())]);
    let typed = cx.update(|cx| view.read(cx).send_words.read(cx).text().to_string());
    assert_eq!(typed, "", "the field is empty");
}

#[gpui_kit::test]
fn the_field_starts_with_what_the_file_says(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.voice.send_words = vec!["send".to_string(), "submit".to_string()];
    let (_guard, _handle, view) = settings_window(cx, Page::Dictation, &config);
    let typed = cx.update(|cx| view.read(cx).send_words.read(cx).text().to_string());
    assert_eq!(typed, "send, submit");
}

#[gpui_kit::test]
fn the_line_says_what_the_words_do_and_stops_naming_them_when_the_list_is_empty(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    is_set(cx, handle, &view, &["send", "submit"]);
    assert_eq!(line(cx, &view), "Sends when you end with send, submit; the word is not typed");
    is_set(cx, handle, &view, &[]);
    // DELETED: the pin of the word `None` that the line said for an empty list (a pin of a word of the window). What stays is the fact: the list is no longer named.
    assert!(!line(cx, &view).contains("send, submit"), "{}", line(cx, &view));
}

#[gpui_kit::test]
fn the_block_is_not_shown_where_the_page_has_no_other_row_because_dictation_is_off(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.voice.enabled = false;
    let (_guard, handle, _view) = settings_window(cx, Page::Dictation, &config);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("dictation") && !boxes.has("voice-send-words-field"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_block_can_be_found_by_the_search(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["words that send", "voice submit keywords", "submit keywords"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Dictation && *title == "Words that send"), "{query:?}: {found:?}");
    }
}
