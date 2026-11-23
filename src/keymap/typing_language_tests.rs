//! The language that a keyboard layout speaks for, as `Automatic` dictation reads it (`Layout::typing_language`): a layout of Cyrillic letters is Russian, and every other says nothing, so
//! that dictation is left to the system's language there.

use super::layout_fixtures_tests::nine;

#[test]
fn a_cyrillic_keyboard_is_russian_and_the_other_eight_say_nothing_of_the_language() {
    for (who, layout) in nine() {
        let said = layout.typing_language();
        if who == "Russian" {
            assert_eq!(said, Some("ru-RU"), "{who}: the key of `a` types a Cyrillic letter");
        } else {
            assert_eq!(said, None, "{who}: Latin letters (and Greek and Hebrew, which the row has no word for) name no language of the row");
        }
    }
}
