//! The cursor in what comes from iTerm2, Terminal.app, WezTerm and Alacritty (b330, `fix93_tern_faults`): the keys that each app writes in its own
//! file, with the numbers and words that the app itself writes. Ghostty's and Alacritty's shape and blink are in `cursor_tests.rs`; here the three
//! that read no cursor at all (or, for iTerm2, said the shape as skipped and never brought it) bring it as `cursor_shape` and `cursor_blink`, and the
//! rates of the blink that Cursio has no setting for (WezTerm's `cursor_blink_rate`, Alacritty's `blink_interval`) are said as skipped.

use super::*;

fn skipped(imported: &Imported) -> Vec<String> {
    imported.skipped.iter().map(|one| one.what.clone()).collect()
}

/// An iTerm2 file with one profile and the keys that the test gives it, as `com.googlecode.iterm2.plist` has them under `New Bookmarks`.
fn iterm(keys: &str) -> Imported {
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict><key>Default Bookmark Guid</key><string>G</string>\
         <key>New Bookmarks</key><array><dict><key>Guid</key><string>G</string><key>Name</key><string>Default</string>{keys}</dict></array></dict></plist>"
    );
    plist::parse_iterm(&xml).expect("a file of iTerm2's").finish()
}

/// A preferences file of Terminal.app with the profile `name` and the keys that the test gives it. The keys are the ones of the profiles that the app
/// itself ships (`Initial Settings/Homebrew.terminal`: `CursorBlink` true and `CursorType` 0; `Red Sands.terminal`: `CursorType` 1), under
/// `Window Settings` as `com.apple.Terminal.plist` keeps them.
fn terminal(name: &str, keys: &str) -> Imported {
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict><key>Default Window Settings</key><string>{name}</string>\
         <key>Window Settings</key><dict><key>{name}</key><dict>{keys}<key>name</key><string>{name}</string><key>type</key><string>Window Settings</string></dict></dict></dict></plist>"
    );
    plist::parse_terminal(&xml, &|_| None).expect("a file of Terminal.app's").finish()
}

#[test]
fn iterm2_brings_the_shape_of_its_cursor_and_says_a_blinking_one_has_no_twin() {
    // `Cursor Type`: 0 underline, 1 vertical bar, 2 box (iTerm2's `CURSOR_UNDERLINE`, `CURSOR_VERTICAL`, `CURSOR_BOX`).
    for (number, shape) in [(0, CursorShapeSetting::Underline), (1, CursorShapeSetting::Bar), (2, CursorShapeSetting::Block)] {
        let imported = iterm(&format!("<key>Cursor Type</key><integer>{number}</integer><key>Blinking Cursor</key><false/>"));
        assert_eq!(imported.cursor_shape, Some(shape), "Cursor Type {number}");
        assert_eq!(imported.cursor_style, None, "Cursor Type {number}: nothing is left to skip");
        assert_eq!(imported.cursor_blink, Some(CursorBlink::Auto), "Blinking Cursor false is a cursor that blinks only when a program asks it to");
        assert!(skipped(&imported).iter().all(|what| !what.starts_with("cursor")), "{:?}", imported.skipped);
        assert!(imported.comes().contains(&("Cursor shape", shape.word().to_string())), "{:?}", imported.comes());
    }
    let blinking = iterm("<key>Cursor Type</key><integer>1</integer><key>Blinking Cursor</key><true/>");
    assert_eq!(blinking.cursor_shape, Some(CursorShapeSetting::Bar));
    assert_eq!(blinking.cursor_blink, None, "a cursor that blinks until a program asks it not to has no word in Cursio");
    assert_eq!(skipped(&blinking), ["cursor blink (on)"]);
    assert!(blinking.skipped[0].why.contains("Settings, Terminal, Cursor, Blink"), "{:?}", blinking.skipped);
    // A profile that says nothing of the cursor brings nothing of it.
    let silent = iterm("<key>Scrollback Lines</key><integer>10</integer>");
    assert_eq!((silent.cursor_shape, silent.cursor_blink), (None, None));
    assert!(skipped(&silent).is_empty(), "{:?}", silent.skipped);
}

#[test]
fn terminal_app_brings_the_shape_and_the_blink_that_its_own_profiles_write() {
    // Homebrew.terminal, as the app ships it: a block that blinks.
    let homebrew = terminal("Homebrew", "<key>CursorBlink</key><true/><key>CursorType</key><integer>0</integer>");
    assert_eq!(homebrew.cursor_shape, Some(CursorShapeSetting::Block));
    assert_eq!(homebrew.cursor_blink, None);
    assert_eq!(skipped(&homebrew), ["cursor blink (on)"]);
    // Red Sands.terminal: an underline, and no `CursorBlink` key at all (a steady cursor says nothing).
    let sands = terminal("Red Sands", "<key>CursorType</key><integer>1</integer>");
    assert_eq!(sands.cursor_shape, Some(CursorShapeSetting::Underline));
    assert_eq!(sands.cursor_blink, None);
    assert!(skipped(&sands).is_empty(), "{:?}", sands.skipped);
    // The third word of Settings, Text, Cursor is the vertical bar; a profile that turned the blink off says so.
    let bar = terminal("Mine", "<key>CursorBlink</key><false/><key>CursorType</key><integer>2</integer>");
    assert_eq!((bar.cursor_shape, bar.cursor_blink), (Some(CursorShapeSetting::Bar), Some(CursorBlink::Auto)));
    // A number that is none of the three is said as it stands, not turned into a shape; a profile with no cursor key brings none.
    let odd = terminal("Odd", "<key>CursorType</key><integer>7</integer>");
    assert_eq!(odd.cursor_shape, None);
    assert_eq!(skipped(&odd), ["cursor style (CursorType 7)"]);
    let basic = terminal("Basic", "");
    assert_eq!((basic.cursor_shape, basic.cursor_blink, basic.cursor_style), (None, None, None));
}

#[test]
fn wezterm_brings_the_shape_of_its_default_cursor_and_what_its_blink_rate_means() {
    let blinking_bar = wezterm::parse("local config = wezterm.config_builder()\nconfig.default_cursor_style = 'BlinkingBar'\nreturn config\n");
    assert_eq!(blinking_bar.cursor_shape, Some(CursorShapeSetting::Bar));
    assert_eq!(blinking_bar.cursor_blink, None);
    assert_eq!(skipped(&blinking_bar), ["cursor blink (BlinkingBar)"]);
    for (word, shape) in [("SteadyBlock", CursorShapeSetting::Block), ("SteadyUnderline", CursorShapeSetting::Underline), ("SteadyBar", CursorShapeSetting::Bar)] {
        let steady = wezterm::parse(&format!("config.default_cursor_style = \"{word}\"\n"));
        assert_eq!((steady.cursor_shape, steady.cursor_blink), (Some(shape), Some(CursorBlink::Auto)), "{word}");
        assert!(skipped(&steady).is_empty(), "{word}: {:?}", steady.skipped);
    }
    let underline = wezterm::parse("config.default_cursor_style = 'BlinkingUnderline'\n");
    assert_eq!(underline.cursor_shape, Some(CursorShapeSetting::Underline));
    // A rate of 0 is no blink whatever the style says, which is Cursio's `off`; the default rate says nothing; any other is the time between blinks, which is
    // brought in where Cursio's cursor can have it (100 to 2000 ms: `cursor_blink_interval`) and said as skipped where it cannot (build116, t5).
    let none = wezterm::parse("config.default_cursor_style = 'BlinkingBar'\nconfig.cursor_blink_rate = 0\n");
    assert_eq!((none.cursor_shape, none.cursor_blink), (Some(CursorShapeSetting::Bar), Some(CursorBlink::Off)));
    assert!(skipped(&none).is_empty(), "{:?}", none.skipped);
    let normal = wezterm::parse("config.cursor_blink_rate = 800\n");
    assert!(skipped(&normal).is_empty() && normal.cursor_blink.is_none(), "{:?}", normal.skipped);
    let quick = wezterm::parse("config.default_cursor_style = 'BlinkingBar'\nconfig.cursor_blink_rate = 500\n");
    assert_eq!(skipped(&quick), ["cursor blink (BlinkingBar)"]);
    assert_eq!(quick.cursor_blink_interval, Some(500), "a rate that a cursor can have is brought in");
    let slow = wezterm::parse("config.cursor_blink_rate = 5000\n");
    assert_eq!(slow.cursor_blink_interval, None);
    assert_eq!(skipped(&slow), ["cursor blink rate (5000 ms)"]);
    assert!(slow.skipped[0].why.contains("100 to 2000"), "{:?}", slow.skipped);
    // A word that is not one of the six, and a style that is computed (which is never run), stay told.
    let odd = wezterm::parse("config.default_cursor_style = 'Triangle'\n");
    assert_eq!((odd.cursor_shape, odd.cursor_blink), (None, None));
    assert_eq!(skipped(&odd), ["cursor style (Triangle)"]);
    let computed = wezterm::parse("config.default_cursor_style = pick_style()\n");
    assert_eq!(computed.cursor_shape, None);
    assert!(skipped(&computed).iter().any(|what| what.starts_with("config.default_cursor_style (computed")), "{:?}", computed.skipped);
}

#[test]
fn alacritty_brings_its_blink_interval_in_from_either_of_its_files_when_a_cursor_can_have_it() {
    let toml = alacritty::parse_toml("[cursor]\nblink_interval = 500\n[cursor.style]\nshape = \"Beam\"\nblinking = \"Always\"\n", &|_| None);
    assert_eq!((toml.cursor_shape, toml.cursor_blink), (Some(CursorShapeSetting::Bar), Some(CursorBlink::On)));
    assert!(skipped(&toml).is_empty(), "{:?}", toml.skipped);
    assert_eq!(toml.cursor_blink_interval, Some(500));
    // The older file keeps the interval under `cursor:` too.
    let yaml = alacritty::parse_yaml("cursor:\n  style:\n    shape: Beam\n    blinking: Always\n  blink_interval: 500\n");
    assert_eq!((yaml.cursor_shape, yaml.cursor_blink), (Some(CursorShapeSetting::Bar), Some(CursorBlink::On)));
    assert!(skipped(&yaml).is_empty(), "{:?}", yaml.skipped);
    assert_eq!(yaml.cursor_blink_interval, Some(500));
    // A time that no cursor of Cursio's has is said as skipped, with the times it can have.
    let short = alacritty::parse_toml("[cursor]\nblink_interval = 50\n", &|_| None);
    assert_eq!(short.cursor_blink_interval, None);
    assert_eq!(skipped(&short), ["cursor blink interval (50 ms)"]);
    assert!(short.skipped[0].why.contains("100 to 2000"), "{:?}", short.skipped);
    // A file with no interval says nothing of it, and an interval that is not a number is not told as one.
    let silent = alacritty::parse_toml("[cursor.style]\nshape = \"Beam\"\n", &|_| None);
    assert!(skipped(&silent).is_empty(), "{:?}", silent.skipped);
    assert!(skipped(&alacritty::parse_toml("[cursor]\nblink_interval = \"fast\"\n", &|_| None)).is_empty());
}
