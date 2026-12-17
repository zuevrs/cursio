//! The line of the briefing about writing a plugin: a plugin of Rust, Python or Node is a program, and one that only changes how the window looks is Luau and pictures, which an agent is told before it reaches for
//! a compiler.

use super::*;

#[test]
fn the_line_about_plugins_names_the_programs_and_the_luau_of_a_look_and_the_one_command_that_starts_both() {
    assert!(PLUGINS.contains("Rust, Python or Node"), "the programs are still named: {PLUGINS}");
    assert!(PLUGINS.contains("Luau") && PLUGINS.contains("`--luau`"), "the visual kind is named with its flag: {PLUGINS}");
    assert!(PLUGINS.contains("`cursio plugin new NAME`") && PLUGINS.contains("`cursio plugin --skill`"), "{PLUGINS}");
}
