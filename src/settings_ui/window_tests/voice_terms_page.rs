//! Settings, Dictation: the block `Corrected words` (the `[[voice_term]]` tables): one line for each entry, a line that opens to change the words or take the entry out, what the file would refuse said
//! and not written, `Undo` for the last change, a search over the list, and the block where the page has its other rows and nowhere else. The window is told of the choices as it always is (a
//! `Pick`); no file is written here and no Thread is open.

use super::keyboard_page::touch;
use super::*;
use crate::config::voice_terms::{TermEdit, VoiceTerm};

const FILE: &str = r#"
[voice]
send_words = ["send"]

[[voice_term]]
heard = "курсио"
text = "Cursio"

[[voice_term]]
heard = "аппа"
text = "App"
project = "/w/app"

[[voice_term]]
heard = "open ai"
text = "OpenAI"
project = "/w/app"
machine = "box"
"#;

fn entry(heard: &str, text: &str, project: Option<&str>, machine: Option<&str>) -> VoiceTerm {
    VoiceTerm { heard: heard.into(), text: text.into(), project: project.map(str::to_string), machine: machine.map(str::to_string) }
}

fn first() -> VoiceTerm {
    entry("курсио", "Cursio", None, None)
}

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, search: Option<&str>, heard: Option<&str>, text: Option<&str>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_voice_term(search, heard, text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn opened(cx: &mut TestAppContext, config: &Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::Dictation, config);
    open_more(cx, handle, &view, dictation_page::MORE_ID);
    (guard, handle, view)
}

/// The window is told the file's words, as it is when a change was written.
fn is_set(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_block_lists_each_entry_in_the_order_of_the_file_under_the_words_that_send(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let boxes = drawn(cx, handle);
    for name in ["voice-term-line-0", "voice-term-line-1", "voice-term-line-2", "voice-terms-search"] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.has("voice-term-line-3") && !boxes.has("voice-term-heard"), "no more lines than entries, and no line is open until one is pressed");
    assert!(boxes.at("voice-send-words-field").y < boxes.at("voice-term-line-0").y, "the block stands under the words that send");
    assert!(boxes.at("voice-term-line-0").y < boxes.at("voice-term-line-1").y && boxes.at("voice-term-line-1").y < boxes.at("voice-term-line-2").y);
    assert!(said(cx, &view).contains("  corrected words: 3 kept\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_page_with_no_entry_says_what_the_block_is_for_and_has_no_search(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = opened(cx, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("voice-terms-none") && !boxes.has("voice-terms-search") && !boxes.has("voice-term-line-0"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_block_is_not_shown_where_the_page_has_no_other_row_because_dictation_is_off(cx: &mut TestAppContext) {
    let mut config = Config::parse(FILE).unwrap();
    config.voice.enabled = false;
    let (_guard, handle, _view) = settings_window(cx, Page::Dictation, &config);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("dictation") && !boxes.has("voice-term-line-0") && !boxes.has("voice-terms-none"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_press_on_a_line_opens_it_with_its_words_and_a_second_press_shuts_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    touch(cx, handle, &view, "voice-term-line-0");
    let boxes = drawn(cx, handle);
    for name in ["voice-term-heard", "voice-term-text", "voice-term-use", "voice-term-reset", "voice-term-remove"] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let typed = cx.update(|cx| (view.read(cx).voice_terms.heard.read(cx).text().to_string(), view.read(cx).voice_terms.text.read(cx).text().to_string()));
    assert_eq!(typed, ("курсио".to_string(), "Cursio".to_string()), "the two fields say what the entry says");
    assert!(said(cx, &view).contains("    open: \"курсио\" -> \"Cursio\""), "{}", said(cx, &view));
    // One line is open at a time: another line takes its place.
    touch(cx, handle, &view, "voice-term-line-1");
    let typed = cx.update(|cx| view.read(cx).voice_terms.heard.read(cx).text().to_string());
    assert_eq!(typed, "аппа");
    touch(cx, handle, &view, "voice-term-line-1");
    assert!(!drawn(cx, handle).has("voice-term-use"), "a second press shuts the line");
}

#[gpui_kit::test]
fn use_picks_the_change_of_that_entry_and_undo_picks_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-0");
    type_in(cx, handle, &view, None, None, Some("  CURSIO  "));
    touch(cx, handle, &view, "voice-term-use");
    let now = entry("курсио", "CURSIO", None, None);
    assert_eq!(*picks.borrow(), [Pick::VoiceTerm(TermEdit::Replace { was: first(), now: now.clone() })], "the words are kept as the file would keep them, and nothing else is picked");
    // The file is told back: the line says what was done and has Undo, which picks the way back.
    let mut config = Config::parse(FILE).unwrap();
    config.voice_terms[0] = now.clone();
    is_set(cx, handle, &view, &config);
    assert!(drawn(cx, handle).has("voice-term-undo"));
    assert!(said(cx, &view).contains("    undo: Changed to CURSIO for курсио\n"), "{}", said(cx, &view));
    touch(cx, handle, &view, "voice-term-undo");
    assert_eq!(picks.borrow().last(), Some(&Pick::VoiceTerm(TermEdit::Replace { was: now, now: first() })));
    assert_eq!(picks.borrow().len(), 2);
    is_set(cx, handle, &view, &Config::parse(FILE).unwrap());
    assert!(!drawn(cx, handle).has("voice-term-undo"), "Undo goes with the press");
}

#[gpui_kit::test]
fn return_in_a_field_of_an_open_line_is_use_and_in_the_search_it_is_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-0");
    type_in(cx, handle, &view, Some("cur"), None, Some("Cursio!"));
    touch(cx, handle, &view, "voice-terms-search");
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    assert!(picks.borrow().is_empty(), "Return in the search writes nothing");
    touch(cx, handle, &view, "voice-term-text");
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(*picks.borrow(), [Pick::VoiceTerm(TermEdit::Replace { was: first(), now: entry("курсио", "Cursio!", None, None) })]);
}

#[gpui_kit::test]
fn remove_takes_that_entry_out_and_undo_puts_it_back_where_the_file_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-1");
    touch(cx, handle, &view, "voice-term-remove");
    let gone = entry("аппа", "App", Some("/w/app"), None);
    assert_eq!(*picks.borrow(), [Pick::VoiceTerm(TermEdit::Remove(gone.clone()))]);
    assert!(!drawn(cx, handle).has("voice-term-heard"), "the line is shut with the entry gone");
    let mut config = Config::parse(FILE).unwrap();
    config.voice_terms.remove(1);
    is_set(cx, handle, &view, &config);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("voice-term-line-1") && !boxes.has("voice-term-line-2") && boxes.has("voice-term-undo"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    touch(cx, handle, &view, "voice-term-undo");
    assert_eq!(picks.borrow().last(), Some(&Pick::VoiceTerm(TermEdit::Add(gone))));
}

#[gpui_kit::test]
fn what_the_file_would_refuse_is_said_and_not_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "voice-term-line-0");
    for (heard, text, why) in [
        (None, Some("/model"), "begin with"),
        (None, Some("курсио"), "are the words heard"),
        (Some("запусти send"), None, "end with a word that sends"),
        (Some("  "), Some(" "), "need words"),
    ] {
        type_in(cx, handle, &view, None, heard, text);
        touch(cx, handle, &view, "voice-term-use");
        assert!(said(cx, &view).contains("    refused: ") && said(cx, &view).contains(why), "{why}: {}", said(cx, &view));
        assert!(picks.borrow().is_empty(), "{why}: nothing is picked for words that the file would refuse");
        // The fields go back to the entry for the next case.
        type_in(cx, handle, &view, None, Some("курсио"), Some("Cursio"));
    }
    // Words that the same list keeps for the same place are no other entry's to take.
    let mut config = Config::parse(FILE).unwrap();
    config.voice_terms.push(entry("мир", "World", None, None));
    is_set(cx, handle, &view, &config);
    type_in(cx, handle, &view, None, Some("мир"), None);
    assert!(said(cx, &view).contains("kept for these words already"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_search_narrows_the_list_by_the_words_heard_the_words_typed_or_the_project(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx, &Config::parse(FILE).unwrap());
    type_in(cx, handle, &view, Some("openai"), None, None);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("voice-term-line-2") && !boxes.has("voice-term-line-0") && !boxes.has("voice-term-line-1"), "one entry has `OpenAI`, and a line keeps the number of its entry in the file: {:?}", boxes.0.keys().collect::<Vec<_>>());
    type_in(cx, handle, &view, Some("zzz"), None, None);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("voice-term-line-0") && boxes.has("voice-terms-no-match") && boxes.has("voice-terms-search"), "nothing found is said, and the search stays");
    type_in(cx, handle, &view, Some(""), None, None);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("voice-term-line-0") && boxes.has("voice-term-line-2"), "an empty search lists every entry");
}

#[gpui_kit::test]
fn the_page_search_finds_the_block_by_its_name(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["corrected words", "dictation vocabulary"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Dictation && *title == "Corrected words"), "{query:?}: {found:?}");
    }
}
