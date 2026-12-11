//! The row `Language` of Dictation has a word `Auto` besides System, English and Russian: it stands first, it goes by the keyboard that is in use, and a press on it writes `auto`.

use super::keyboard_page::point_at;
use super::*;

#[gpui_kit::test]
fn the_language_of_dictation_can_be_automatic_and_a_press_on_it_writes_auto(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    point_at(cx, handle, &view, "select-voice-language");
    click(cx, handle, "select-voice-language");
    let open = drawn(cx, handle);
    for word in ["system", "auto", "english"] {
        assert!(open.has(&format!("voice-language-{word}")), "{word} is a word of the language: {:?}", open.0.keys().filter(|name| name.contains("voice-language")).collect::<Vec<_>>());
    }
    let (system, auto) = (open.at("voice-language-system"), open.at("voice-language-auto"));
    // Mended to the new fact: Auto stands first, over System, and both before the languages that are named.
    assert!(auto.y < system.y, "Auto stands over System, before the languages that are named: {auto:?} {system:?}");
    click(cx, handle, "voice-language-auto");
    assert_eq!(*picked.borrow(), [Pick::DictationLanguage("auto".into())], "a press writes `auto`, which is no language of the recognizer's but the keyboard's");
}

#[gpui_kit::test]
fn the_page_says_what_the_file_says_and_the_row_is_found_by_the_words_that_name_automatic(cx: &mut TestAppContext) {
    let auto = Config::parse("[voice]\nlanguage = \"auto\"\n").expect("a config the test wrote");
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &auto);
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains("language auto"), "the page says what the file says: {told}");
    for typed in ["keyboard", "detect", "automatic"] {
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        assert!(
            found.iter().any(|hit| hit.page == Page::Dictation && hit.title == "Language"),
            "{typed:?} finds `Language` on Dictation; what it finds: {:?}",
            found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>()
        );
    }
}
