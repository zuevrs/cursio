//! `[orchestration] helpers_open` (design38_helpers_fold): where a helper that a Manager started opens. In a tab of its own, listed under the Manager's row in the vertical tabs, unless
//! the file says `beside`, which is what the window did before (the first helper at the right of the Manager, the second under the first, the rest in tabs). The two words and no others
//! (a word that is not one is a mistake of the file with its line, read as the default, and the rest of the file is kept), the template names the key at its default among the keys of
//! its table, and the reference says what each word does.

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_a_tab_unless_the_file_says_beside_and_each_word_reads_back() {
    assert_eq!(OrchestrationConfig::default().helpers_open, HelpersOpen::Tab);
    assert_eq!(Config::default().orchestration.helpers_open, HelpersOpen::Tab);
    assert_eq!(Config::parse("").unwrap().orchestration.helpers_open, HelpersOpen::Tab, "a file with no word for it");
    let table = Config::parse("[orchestration]\nmax_children = 3\n").unwrap().orchestration;
    assert_eq!((table.max_children, table.helpers_open), (3, HelpersOpen::Tab), "a table that has the other keys but not this one");
    for (word, open) in [("tab", HelpersOpen::Tab), ("beside", HelpersOpen::Beside)] {
        let read = Config::parse(&format!("[orchestration]\nmax_children = 3\nhelpers_open = \"{word}\"\n")).unwrap().orchestration;
        assert_eq!(read.helpers_open, open, "{word}");
        assert_eq!(read.helpers_open.word(), word, "the word that is written is the word that was read");
        assert_eq!((read.enabled, read.max_depth, read.max_children, read.max_tab_panes), (true, 1, 3, 8), "the keys beside it are read as they were");
    }
}

#[test]
fn a_word_that_is_not_one_of_the_two_is_told_with_its_line_and_read_as_a_tab() {
    for word in ["Beside", "TAB", "tabs", "right", "", "both", "1", "on"] {
        assert!(Config::parse(&format!("[orchestration]\nhelpers_open = \"{word}\"\n")).is_err(), "{word:?}");
    }
    assert!(Config::parse("[orchestration]\nhelpers_open = true\n").is_err(), "a yes or a no is not a word of it");
    let text = "[orchestration]\nmax_depth = 2\nhelpers_open = \"under\"\nmax_children = 3\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    let orchestration = config.orchestration;
    assert_eq!((orchestration.max_depth, orchestration.max_children, orchestration.helpers_open), (2, 3, HelpersOpen::Tab), "the keys on both sides of it are kept");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 3, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("helpers_open"), "{left_out:?}");
}

#[test]
fn the_template_names_the_key_at_its_default_inside_the_table_of_the_limits() {
    let line = "# helpers_open = \"tab\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let at = |key: &str| TEMPLATE.lines().position(|line| line == key).unwrap_or_else(|| panic!("the template has no line {key:?}"));
    assert!(at("# [orchestration]") < at(line), "it is a key of the table");
    assert!(at("# max_children = 6") < at(line), "it follows the limits");
    // The lines of the table, uncommented, are a table that is read as the defaults say.
    let first = at("# [orchestration]");
    let table: String = TEMPLATE.lines().skip(first).take_while(|line| line.starts_with("# ")).map(|line| format!("{}\n", &line[2..])).collect();
    let read = Config::parse(&table).unwrap().orchestration;
    assert_eq!(read, OrchestrationConfig::default(), "{table}");
    assert_eq!(Config::parse("[orchestration]\nhelpers_open = \"beside\"\n").unwrap().orchestration.helpers_open, HelpersOpen::Beside, "and the other word is read");
}

#[test]
fn the_reference_says_what_each_word_does() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[orchestration]` |")).expect("the table has a row for the limits");
    for word in ["`helpers_open`", "`\"tab\"` (the default)", "listed under its Manager's row", "`\"beside\"`", "the second under it", "320 by 140"] {
        assert!(row.contains(word), "the row of [orchestration] in REFERENCE.md does not say {word}");
    }
}
