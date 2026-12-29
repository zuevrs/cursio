//! What Windows says of transparency (`build213`): the three switches that take the see-through from a window, and what the program does with a change of them.

use super::*;

#[test]
fn any_of_the_three_switches_of_windows_is_less_transparency_and_none_of_them_is_not() {
    // Transparency effects (the value of the person's own key; a key that was never written is on), Battery saver, high contrast.
    for (effects, saver, contrast, less) in [
        (None, false, false, false),
        (Some(1), false, false, false),
        (Some(0), false, false, true),
        (None, true, false, true),
        (Some(1), true, false, true),
        (None, false, true, true),
        (Some(1), false, true, true),
        (Some(0), true, true, true),
    ] {
        let said = windows_says(effects, saver, contrast);
        assert_eq!(said.reduce_transparency, less, "effects {effects:?}, Battery saver {saver}, high contrast {contrast}");
        assert!(!said.increase_contrast, "Increase contrast is not read on Windows: {said:?}");
    }
    // A value that is neither 0 nor 1 is not the switch turned off: only 0 is.
    assert!(!windows_says(Some(2), false, false).reduce_transparency);
}

#[test]
fn the_words_of_a_file_say_the_same_as_the_words_of_a_variable() {
    let less = Display { increase_contrast: false, reduce_transparency: true };
    for words in ["reduce-transparency", "reduce-transparency\r\n", "reduce-transparency\n", " reduce-transparency ", "other,reduce-transparency", "other\r\nreduce-transparency\r\n"] {
        assert_eq!(display_of_words(words), less, "{words:?}");
    }
    for words in ["", "\r\n", " ", "transparency-off", "reduce-transparencies"] {
        assert_eq!(display_of_words(words), Display::default(), "{words:?}");
    }
    assert_eq!(display_of_words("increase-contrast\r\nreduce-transparency\r\n"), Display { increase_contrast: true, reduce_transparency: true });
}

#[test]
fn a_change_of_what_the_system_says_is_told_once_and_the_same_again_is_nothing() {
    // What the tests say is nothing, and a test puts it back.
    assert_eq!(read(), Display::default());
    let less = Display { increase_contrast: false, reduce_transparency: true };
    assert!(!tell(Display::default()), "nothing was asked and nothing is");
    assert!(tell(less), "less transparency is a change");
    assert!(reduce_transparency() && !increase_contrast());
    assert!(!tell(less), "the same again is no change");
    assert!(tell(Display { increase_contrast: true, reduce_transparency: true }), "so is a firmer edge asked for on top of it");
    assert!(increase_contrast());
    assert!(tell(Display::default()), "and the way back is a change");
    assert!(!reduce_transparency() && !increase_contrast());
    assert!(!tell(Display::default()));
}

#[test]
fn what_the_window_goes_by_follows_the_system_in_the_glass_the_row_and_the_plan_alike() {
    // The one place the switches are read is `reduce_transparency`: the Glass look (`glass_on`) and the material behind the window (`backdrop::windows_backdrop`) both read it, so
    // that a window cannot be see-through and Classic at once.
    assert_ne!(glass_shown(true, true, reduce_transparency()), reduce_transparency());
    tell(Display { increase_contrast: false, reduce_transparency: true });
    assert!(!glass_shown(true, true, reduce_transparency()), "less transparency: not Glass");
    tell(Display::default());
    assert!(glass_shown(true, true, reduce_transparency()), "none: Glass again");
}

#[test]
fn the_reader_of_the_system_is_built_wherever_the_module_that_calls_it_is_built() {
    // `win32` is made in every build for Windows (the offscreen one too) and calls `windows_says`, so the function may be left out of a build only where `win32` is, and a second line
    // of `cfg` on it that gates the feature `offscreen` breaks that one build. The tests never build the program itself, so only this sees it.
    let source = crate::testkit::tree::read("src/access.rs");
    let attributes_above = |item: &str| -> Vec<String> {
        let at = source.find(item).unwrap_or_else(|| panic!("access.rs has {item}"));
        source[..at].lines().rev().take_while(|line| line.starts_with("#[") || line.starts_with("///")).filter(|line| line.starts_with("#[")).map(str::to_string).collect()
    };
    assert_eq!(attributes_above("mod win32;"), ["#[cfg(windows)]"], "win32 is made in every build for Windows");
    assert_eq!(attributes_above("pub fn windows_says("), ["#[cfg(any(windows, test))]"], "windows_says is there wherever win32 is, and in the tests");
}