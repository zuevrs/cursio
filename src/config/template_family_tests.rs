//! The file that is made for a person who has none (`config::template_for`): on Windows its two lines about the family of the panes name the families of a PC where the template
//! names SF Mono, Menlo and this Mac, and for a Mac and the rest it is the template as it always was.

use super::*;
use crate::os_fonts::Target;

#[test]
fn the_file_of_a_mac_is_the_template_as_it_was_and_the_file_of_windows_changes_the_two_lines_that_name_the_families_of_a_mac_and_no_other() {
    for target in [Target::Mac, Target::Other] {
        assert_eq!(template_for(target), TEMPLATE, "{target:?}: the file of a Mac is the template as it was");
    }
    let pc = template_for(Target::Windows);
    let (mac_lines, pc_lines): (Vec<&str>, Vec<&str>) = (TEMPLATE.lines().collect(), pc.lines().collect());
    assert_eq!(mac_lines.len(), pc_lines.len(), "no line is added or taken away");
    let changed: Vec<(&str, &str)> = mac_lines.iter().zip(&pc_lines).filter(|(mac, pc)| mac != pc).map(|(mac, pc)| (*mac, *pc)).collect();
    assert_eq!(changed.len(), 2, "{changed:?}");
    assert!(changed[0].0.contains("SF Mono") && changed[1].0.contains("Menlo"), "the lines that change are the ones that name the Mac's families: {changed:?}");
    assert_eq!(
        changed[0].1,
        "# The family of the panes. Left out, it is Cascadia Mono where this PC has it and Consolas where it has not; a family named here stays."
    );
    assert_eq!(changed[1].1, "# family = \"Consolas\"");
    assert!(!changed.iter().any(|(_, pc)| pc.contains("SF Mono") || pc.contains("Menlo") || pc.contains("Mac")), "{changed:?}");
    assert!(Config::parse(&pc).is_ok(), "the lines are comments, and the file reads as the template does");
}

#[test]
fn the_families_that_the_file_of_windows_names_are_the_ones_the_table_of_fonts_has_for_a_pc() {
    let mono = crate::os_fonts::table(Target::Windows).mono;
    let pc = template_for(Target::Windows);
    assert_eq!(mono.first().copied(), Some("Cascadia Mono"));
    assert_eq!(mono.last().copied(), Some("Consolas"));
    for family in [mono[0], mono[mono.len() - 1]] {
        assert!(pc.contains(family), "{family} is not in the file");
    }
}
