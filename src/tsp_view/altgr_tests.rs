//! The interrupt that the text field of a program takes from the keyboard: Control-C, and not the AltGr key of a PC keyboard that types a character under the C.

use super::*;
use gpui_kit::{Keystroke, Modifiers};

fn press(control: bool, alt: bool, typed: Option<&str>) -> Keystroke {
    Keystroke { modifiers: Modifiers { control, alt, ..Modifiers::default() }, key: "c".into(), key_char: typed.map(str::to_string) }
}

#[test]
fn control_c_interrupts_the_program_and_the_character_that_altgr_types_under_the_c_does_not() {
    assert!(interrupts(&press(true, false, None)), "Control-C is the interrupt");
    // Windows says AltGr as Control and Alt held together: a Polish keyboard types `ć` with it and the C, and a Czech one types `&`.
    assert!(!interrupts(&press(true, true, Some("\u{107}"))), "AltGr and the C type a letter, and the program is not interrupted by it");
    assert!(!interrupts(&press(true, true, Some("&"))), "AltGr and the C type a sign, and the program is not interrupted by it");
    assert!(!interrupts(&press(false, false, Some("c"))), "the letter alone is a letter");
}
