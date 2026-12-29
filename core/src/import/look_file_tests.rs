//! The look that `cursio import` writes is read back by the list of looks. The name of the colours is a word of another terminal's file, and Lua says
//! `\n` and `\t` inside a string: a name with a line break in it was written as it was, and a control character in a string of TOML is no TOML at all, so
//! the look that the import had just made was a file that the list of looks left out.

use super::*;

/// A look of the dark kind, named `name`.
fn look_named(name: &str) -> SchemeFile {
    SchemeFile {
        id: "imported-wezterm-x".to_string(),
        name: name.to_string(),
        light: false,
        bg: [0x10, 0x10, 0x10],
        fg: [0xe0, 0xe0, 0xe0],
        cursor: [0xe0, 0xe0, 0xe0],
        cursor_text: None,
        selection: [0x40, 0x40, 0x40],
        selection_text: None,
        accent: [0x00, 0x00, 0xff],
        ansi: [[0x20, 0x30, 0x40]; 16],
    }
}

/// What a WezTerm file with a scheme of its own makes of it: the scheme is named `lua`, as the Lua text of a string has it.
fn wezterm_look(lua: &str) -> Imported {
    let ansi = ["'#203040'"; 8].join(", ");
    let text = format!(
        "local config = {{}}\nconfig.color_scheme = '{lua}'\n\
         config.color_schemes = {{ ['{lua}'] = {{ foreground = '#e0e0e0', background = '#101010', ansi = {{ {ansi} }}, brights = {{ {ansi} }} }} }}\n\
         return config\n"
    );
    wezterm::parse(&text)
}

#[test]
fn a_look_whose_name_has_a_control_character_is_written_as_a_look_that_reads_back() {
    for name in ["Two\nLines", "a\r\nb", "esc\u{1b}[2J", "bell\u{7}", "del\u{7f}", "nul\u{0}", "tab\tstop"] {
        let text = look_named(name).render();
        let back = SchemeFile::parse("imported-wezterm-x", &text).unwrap_or_else(|why| panic!("the look named {name:?} is written so that it cannot be read ({why}):\n{text}"));
        assert!(!back.name.chars().any(char::is_control), "{name:?} -> {:?}", back.name);
    }
}

#[test]
fn the_letters_of_a_name_that_is_cut_by_a_line_break_are_all_kept() {
    let back = SchemeFile::parse("imported-wezterm-x", &look_named("Imported: Two\nLines").render()).unwrap();
    assert_eq!(back.name, "Imported: TwoLines");
}

#[test]
fn a_name_that_has_a_mark_that_turns_a_line_round_is_read_back_without_it() {
    // Another terminal's name for its colours may carry one (U+202A to U+202E, U+2066 to U+2069): the picker says it in a line, and the mark would set the rest of the line the other way.
    let back = SchemeFile::parse("imported-wezterm-x", &look_named("Two\u{202e}Lines \u{2066}x\u{2069}").render()).unwrap();
    assert_eq!(back.name, "TwoLines x");
}

#[test]
fn a_name_that_has_a_quote_or_a_backslash_is_written_without_them_as_before() {
    let back = SchemeFile::parse("imported-wezterm-x", &look_named(r#"Say "hi" \o/"#).render()).unwrap();
    assert_eq!(back.name, "Say hi o/");
}

#[test]
fn a_wezterm_scheme_named_with_a_line_break_in_lua_is_a_look_that_is_written_and_read_back() {
    let imported = wezterm_look(r"Two\nLines");
    assert_eq!(imported.palette_name.as_deref(), Some("Two\nLines"), "Lua says a line break by its escape, and the name has one");
    let scheme = plan(&imported).scheme.expect("colours that have a name come as a look");
    let text = scheme.render();
    let back = SchemeFile::parse(&scheme.id, &text).unwrap_or_else(|why| panic!("the look is written so that it cannot be read ({why}):\n{text}"));
    assert_eq!(back.name, "Imported: WezTerm TwoLines");
    assert_eq!(back.ansi[3], [0x20, 0x30, 0x40]);
}
