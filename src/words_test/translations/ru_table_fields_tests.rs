//! A table of texts is written one way. The rows of a table that the window draws from (the names of the switches the palette says after `Enable`, the titles and the lines of a page) have a field for
//! each text, and the table says it through `tr_const!` in every row. The check that each text the code asks for has a Russian row reads only what stands inside a macro of the language layer,
//! so a row whose text was left bare is asked for by nobody, owes no row, and shows in English in a Russian window: `tape of agent panes` was one, and `Enable tape of agent panes` stood in the Russian
//! palette among rows that were all `tr_const!`. A field that is said through `tr_const!` in three rows of a file is said so in every row of it.

use super::*;

/// How many rows of one file must say a field through `tr_const!` before a bare text of that field is a row that was forgotten, and not a field of another kind that shares the name.
const ROWS_THAT_SAY_IT: usize = 3;

/// The name of the field that a literal is the value of: `named` in `named: tr_const!("..")` and in `named: ".."`; none for a literal that is the value of nothing with a name.
fn field_of(lit: &Literal) -> Option<&str> {
    let mut head = lit.before.as_str();
    if lit.wrapped.is_some() {
        // `named: tr_const!(` : the bracket, the `!` and the name of the macro come off, and the colon is left.
        head = head.strip_suffix('(')?.trim_end().strip_suffix('!')?.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_');
    }
    let name = head.trim_end().strip_suffix(':')?.trim_end();
    let from = name.rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |at| at + 1);
    let name = &name[from..];
    (!name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit())).then_some(name)
}

/// The bare texts of a source that stand in a field which three rows or more of the same source say through `tr_const!`: `(line, field, text)`.
fn forgotten(source: &str) -> Vec<(usize, String, String)> {
    let lits = literals(&without_test_items(source));
    let mut said: BTreeMap<&str, usize> = BTreeMap::new();
    for lit in lits.iter().filter(|lit| matches!(lit.wrapped, Some(("tr_const!", 0)))) {
        if let Some(field) = field_of(lit) {
            *said.entry(field).or_default() += 1;
        }
    }
    lits.iter()
        .filter(|lit| lit.wrapped.is_none() && has_words(&lit.text) && untranslatable(&lit.text).is_none())
        .filter_map(|lit| field_of(lit).map(|field| (lit, field)))
        .filter(|(_, field)| said.get(field).is_some_and(|rows| *rows >= ROWS_THAT_SAY_IT))
        .map(|(lit, field)| (lit.line, field.to_string(), lit.text.clone()))
        .collect()
}

#[test]
fn a_bare_text_among_the_rows_that_say_a_field_through_tr_const_is_found_and_the_others_are_not() {
    let source = "const NAMES: &[Switch] = &[\n\
        Switch { named: tr_const!(\"copy on select\"), words: \"copy select\" },\n\
        Switch { named: tr_const!(\"visual bell\"), words: \"bell flash\" },\n\
        Switch { named: tr_const!(\"smooth scrolling\"), words: \"scroll\" },\n\
        Switch { named: \"tape of agent panes\", words: \"tape record\" },\n\
        Switch { named: \"~/.config/cursio\", words: \"folder\" },\n\
    ];\n\
    const PAGES: &[Page] = &[Page { title: \"General\" }, Page { title: tr_const!(\"Terminal\") }];\n\
    const DONE: &str = \"nothing left to say\";\n";
    assert_eq!(
        forgotten(source),
        [(5, "named".to_string(), "tape of agent panes".to_string())],
        "a text of a field that three rows say through the macro; not a field that is bare in every row, not a field with one row through the macro, not a path, not a constant"
    );
}

#[test]
fn a_field_that_a_file_says_through_tr_const_in_three_rows_is_said_so_in_every_row_of_it() {
    let mut found = Vec::new();
    for (rel, source) in files_that_ask() {
        for (line, field, text) in forgotten(source) {
            found.push(format!("{rel}:{line}: {field}: {text:?}"));
        }
    }
    assert!(
        found.is_empty(),
        "A row of a table whose text is bare is asked for by nobody, owes no Russian row and shows in English in a Russian window. Write it through `tr_const!` like the rows beside it, and give it its \
         row in i18n/ru.tsv:\n{}",
        found.join("\n")
    );
}
