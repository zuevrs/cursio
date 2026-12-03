//! Where the test code of a file ends (b4927). The rule read everything after the first `#[cfg(test)]` as test code, so a file that has one before a single item early on (a `use`, a `mod tests;`
//! line, a helper) and production code after it was read as if that code were a test: a `set_var` of the program itself was a fault of a test, and a marker that stood in a comment was a start. A
//! marker now covers the item that it stands before, the next marker is read in its turn, and a marker in a comment or a string is none.

use super::*;

const SETS: &str = "    unsafe { std::env::set_var(\"HOME\", \"/tmp/x\") };";

fn lines(parts: &[&str]) -> String {
    parts.join("\n") + "\n"
}

#[test]
fn production_code_after_a_single_item_of_test_code_is_not_read_as_a_test() {
    for early in [
        "#[cfg(test)]\nuse crate::testkit::scratch::Scratch;",
        "#[cfg(test)]\nmod tests;",
        "#[cfg(test)]\n#[path = \"x_tests.rs\"]\nmod x_tests;",
        "#[cfg(all(test, feature = \"offscreen\"))]\nuse a::b;",
        "#[cfg(test)]\nuse a::{b, c};",
        "#[cfg(test)]\nfn helper(sizes: [u8; 4]) -> Vec<(u8, u8)> {\n    Vec::new()\n}",
    ] {
        let file = lines(&[early, "pub fn home() {", SETS, "}"]);
        let faults = faults_in("src/example.rs", &file);
        assert!(faults.is_empty(), "{early:?} made the code after it a test: {faults:?}");
    }
}

#[test]
fn a_block_of_tests_ends_at_its_brace_and_what_follows_is_production_code_again() {
    let file = lines(&["#[cfg(test)]", "mod tests {", "    fn t() { let open = '{'; }", "}", "pub fn home() {", SETS, "}"]);
    assert!(faults_in("src/example.rs", &file).is_empty(), "{:?}", faults_in("src/example.rs", &file));
}

#[test]
fn a_test_module_after_such_an_item_is_still_read_and_its_lines_are_the_lines_of_the_file() {
    let file = lines(&["#[cfg(test)]", "use a::b;", "pub fn home() {", "}", "#[cfg(test)]", "mod tests {", "    fn t() {", SETS, "    }", "}"]);
    let faults = faults_in("src/example.rs", &file);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].contains("(line 8)"), "{faults:?}");
}

#[test]
fn a_marker_in_a_comment_or_in_a_string_is_no_marker() {
    let file = lines(&["// what follows #[cfg(test)] is read as test code", "pub fn home() {", "    let said = \"#[cfg(test)]\";", SETS, "}"]);
    assert!(faults_in("src/example.rs", &file).is_empty(), "{:?}", faults_in("src/example.rs", &file));
}

#[test]
fn a_file_of_tests_is_read_whole_as_it_was() {
    let file = lines(&["fn t() {", SETS, "}"]);
    assert_eq!(faults_in("src/example_tests.rs", &file).len(), 1);
}
