//! A call inside a call inside a call: `f(f(f(` is a value that a file can nest as deep as its tokens go (two hundred thousand are read), and the reader
//! went one level of the stack down for each, so a file of a few hundred kilobytes ended the program that read it. A table has a depth at which the
//! reader leaves it as computed (`MOST_DEPTH`); a call is held to the same.

use super::*;

/// How deep the calls and tables of a value are nested.
fn deep(value: &Value) -> usize {
    match value {
        Value::Call(_, args) => 1 + args.iter().map(deep).max().unwrap_or(0),
        Value::Table(entries) => 1 + entries.iter().map(|(_, inner)| deep(inner)).max().unwrap_or(0),
        _ => 0,
    }
}

fn nested_calls(levels: usize) -> String {
    format!("{}1{}", "f(".repeat(levels), ")".repeat(levels))
}

#[test]
fn calls_inside_calls_are_read_no_deeper_than_tables_inside_tables_are() {
    let tokens = lex(&nested_calls(200));
    let value = Reader { tokens: &tokens, at: 0, keep_paths: false }.value(0);
    assert!(deep(&value) <= MOST_DEPTH, "{} calls deep", deep(&value));
    let tables = lex(&format!("{}{}", "{".repeat(200), "}".repeat(200)));
    let table = Reader { tokens: &tables, at: 0, keep_paths: false }.value(0);
    assert!(deep(&table) <= MOST_DEPTH, "{} tables deep, the bound that calls are held to", deep(&table));
}

#[test]
fn a_few_calls_inside_each_other_are_read_whole() {
    let tokens = lex(&nested_calls(5));
    let value = Reader { tokens: &tokens, at: 0, keep_paths: false }.value(0);
    assert_eq!(deep(&value), 5);
    let mut inner = &value;
    while let Value::Call(name, args) = inner {
        assert_eq!(name, "f");
        inner = &args[0];
    }
    assert_eq!(inner, &Value::Num(1.0));
}

#[test]
fn a_file_of_calls_sixty_thousand_deep_is_read_on_a_small_stack_and_the_rest_of_it_still_is() {
    let file = format!("config.font = {}\nconfig.font_size = 13\n", nested_calls(60_000));
    let imported = std::thread::Builder::new().stack_size(1 << 20).spawn(move || parse(&file)).expect("a thread").join().expect("the file is read, not a stack overflow");
    assert_eq!(imported.font_size, Some(13.0));
    assert!(imported.skipped.iter().any(|skipped| skipped.what.starts_with("config.font ")), "{:?}", imported.skipped);
}

#[test]
fn the_keys_of_a_file_of_calls_sixty_thousand_deep_are_read_on_a_small_stack_too() {
    let file = format!("config.keys = {{ {{ key = 't', mods = 'CMD', action = {} }} }}\n", nested_calls(60_000));
    let read = std::thread::Builder::new().stack_size(1 << 20).spawn(move || keys(&file)).expect("a thread").join().expect("the keys are read, not a stack overflow");
    assert!(read.plans.len() <= 1, "{:?}", read.plans);
}
