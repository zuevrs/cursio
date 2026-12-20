//! What reads a press as the chord of Alt with a dead key (`keymap/alt_text.rs`): only a PC does, and only a press that the system calls text, with Alt held and no Control, no Windows key and no function key (Shift may be
//! held). What a window does with such a press is asked of a window (`workspace/alt_text_window_tests.rs`, and on Windows `app/win_text_presses_tests.rs`).

use super::alt_text;
use super::windows::as_a_pc;
use gpui_kit::{KeyDownEvent, Keystroke, Modifiers};

#[test]
fn only_a_pc_reads_a_press_that_is_text_as_a_chord_and_only_when_it_is_alt_with_shift_or_alone() {
    for bits in 0..64u32 {
        let (prefer, alt, control, shift, platform, function) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0, bits & 16 != 0, bits & 32 != 0);
        let event = KeyDownEvent {
            keystroke: Keystroke { modifiers: Modifiers { control, alt, shift, platform, function }, key: "w".to_string(), key_char: Some("x".to_string()) },
            is_held: false,
            prefer_character_input: prefer,
        };
        let held = format!("prefer {prefer}, alt {alt}, control {control}, shift {shift}, platform {platform}, function {function}");
        assert!(!alt_text::is_a_chord(&event), "a window that is not a PC's reads no press so ({held})");
        let on_a_pc = as_a_pc(|| alt_text::is_a_chord(&event));
        assert_eq!(on_a_pc, prefer && alt && !control && !platform && !function, "{held}");
    }
}
