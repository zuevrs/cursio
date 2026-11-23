//! The language that dictation listens in (`language_for`): what the setting says, except `auto`, which is the language of the keyboard that is in use.

use super::*;

#[test]
fn auto_goes_by_the_keyboard_and_no_other_setting_does() {
    assert_eq!(language_for("auto", Some("ru-RU")), "ru-RU", "a keyboard of Cyrillic letters is heard as Russian");
    assert_eq!(language_for("auto", None), "", "a keyboard that says nothing of the language leaves it to the system, as an empty setting does");
    assert_eq!(language_for("", Some("ru-RU")), "", "System stays the system's whatever the keyboard is: only `auto` follows it");
    assert_eq!(language_for("en-US", Some("ru-RU")), "en-US", "a language that is named is the one that is heard");
    assert_eq!(language_for("ru-RU", None), "ru-RU");
    assert_eq!(language_for(" Auto ", Some("ru-RU")), "ru-RU", "the word is read as the rest of the file's words are: without the spaces round it, in any case");
}
