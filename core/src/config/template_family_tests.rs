//! The file that is made for a person who has none, on Windows (`windows_template::template_for(true)`): the two lines about the family of the panes name the families of a PC where the
//! template names SF Mono, Menlo and this Mac, and for a Mac and the rest the file is the template as it always was. What else Windows says in another way is held by `windows_template_tests`.

use super::windows_template::template_for;
use super::{Config, TEMPLATE};
use crate::os_fonts::Target;

/// The sentence of a file about the family of the panes, and the line of the key under it.
fn family_lines(file: &str) -> (&str, &str) {
    let mut lines = file.lines();
    let sentence = lines.by_ref().find(|line| line.starts_with("# The family of the panes.")).expect("the file says what the family is when it is left out");
    (sentence, lines.next().expect("and has the key under it"))
}

// Mended to the NEW fact (b4257): this test was never compiled, and three of its assertions said what the file of Windows was when the test was written. The file of Windows is not the
// template with two lines changed: it leaves out the keys and the words that only a Mac has, so it has fewer lines, and the lines that differ are many, not two. And the sentence says
// `this computer` where the test said `this PC` (the rule of `windows_template.txt` that turns `this Mac` into it). What the test is for is held as it was: the two lines of the family.
#[test]
fn the_file_of_a_mac_is_the_template_as_it_was_and_the_file_of_windows_names_the_families_of_a_pc_where_the_template_names_those_of_a_mac() {
    assert_eq!(template_for(false), TEMPLATE, "the file of a Mac and of the rest is the template as it was");
    assert_eq!(
        family_lines(TEMPLATE),
        ("# The family of the panes. Left out, it is SF Mono where this Mac has it and Menlo where it has not; a family named here stays.", "# family = \"Menlo\""),
        "the template names the families of a Mac"
    );
    let pc = template_for(true);
    let (sentence, key) = family_lines(&pc);
    assert_eq!(sentence, "# The family of the panes. Left out, it is Cascadia Mono where this computer has it and Consolas where it has not; a family named here stays.");
    assert_eq!(key, "# family = \"Consolas\"");
    assert!(![sentence, key].iter().any(|line| line.contains("SF Mono") || line.contains("Menlo") || line.contains("Mac")), "{sentence} / {key}");
    assert!(Config::parse(&pc).is_ok(), "the lines are comments, and the file reads as the template does");
}

#[test]
fn the_families_that_the_file_of_windows_names_are_the_ones_the_table_of_fonts_has_for_a_pc() {
    let mono = crate::os_fonts::table(Target::Windows).mono;
    let pc = template_for(true);
    assert_eq!(mono.first().copied(), Some("Cascadia Mono"));
    assert_eq!(mono.last().copied(), Some("Consolas"));
    for family in [mono[0], mono[mono.len() - 1]] {
        assert!(pc.contains(family), "{family} is not in the file");
    }
}
