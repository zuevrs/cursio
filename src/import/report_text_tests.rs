//! `cursio import --from X` prints what another terminal's file says, to a terminal. A word of that file is text that no one wrote for this screen:
//! the escape of a Lua string (`\n`) is a line break in it, and an escape character in it would be sent to the terminal that prints the report (a title
//! set, a screen cleared, a line hidden). What is printed holds none, as the rows of the keys, the picker of Windows Terminal and iTerm2's names already hold none.

use super::*;

/// A WezTerm file whose strings say `nl` where a line break may be and `tab` where a tab may be: Lua says them by `\n` and `\t`.
fn wezterm_file(nl: &str, tab: &str) -> String {
    let ansi = vec!["'#203040'"; 8].join(", ");
    format!(
        "local config = {{}}\n\
         config.color_scheme = 'Two{nl}Lines'\n\
         config.color_schemes = {{ ['Two{nl}Lines'] = {{ foreground = '#e0e0e0', background = '#101010', ansi = {{ {ansi} }}, brights = {{ {ansi} }} }} }}\n\
         config.default_cwd = '/tmp/a{nl}b'\n\
         config.default_prog = {{ '/bin/zsh{nl}-l' }}\n\
         config.default_cursor_style = 'Odd{tab}Style'\n\
         return config\n"
    )
}

fn printed(file: &str) -> String {
    report(&wezterm::parse(file), Path::new("wezterm.lua"))
}

#[test]
fn what_a_wezterm_file_says_with_a_line_break_in_a_string_is_printed_on_the_line_it_belongs_to() {
    let hostile = printed(&wezterm_file("\\n", "\\t"));
    assert!(hostile.chars().all(|ch| ch == '\n' || !ch.is_control()), "{hostile:?}");
    // The words are the same words, a space where the break was: no row of the report is cut in two.
    assert_eq!(hostile, printed(&wezterm_file(" ", " ")), "{hostile}");
    assert!(hostile.lines().any(|line| line.contains("Two Lines")), "{hostile}");
}

#[test]
fn every_part_of_the_report_is_free_of_what_a_terminal_would_act_on() {
    let mut imported = Imported::new(Source::WezTerm);
    imported.skip("shell (\u{1b}]0;owned\u{7})", "left as it is\nand a second line");
    imported.keybinds_note.push("2 key bindings\u{1b}[2J".to_string());
    imported.notes.push("a note\r\nwith a line break".to_string());
    imported.warnings.push("a warning\u{8}\u{8}\u{8}".to_string());
    let text = report(&imported, Path::new("/tmp/x/wezterm.lua"));
    assert!(text.chars().all(|ch| ch == '\n' || !ch.is_control()), "{text:?}");
    // The first line, what is said of nothing coming along, the heading of what does not, and one row for each of the four.
    assert_eq!(text.lines().count(), 7, "{text}");
}

#[test]
fn a_report_of_plain_words_is_as_it_was() {
    let mut imported = Imported::new(Source::Ghostty);
    imported.skip("keybind", "Cursio's keys are in Settings");
    imported.notes.push("a note with \u{e9} and \u{65e5}\u{672c} in it".to_string());
    let text = report(&imported, Path::new("/tmp/x/config"));
    assert!(text.contains("    keybind: Cursio's keys are in Settings\n"), "{text}");
    assert!(text.contains("  note: a note with \u{e9} and \u{65e5}\u{672c} in it\n"), "{text}");
}
