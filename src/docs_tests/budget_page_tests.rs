//! What the reference says of the byte budgets of the lists of tools that `cursio mcp` sends: the lines that `src/mcp/tests/list_budget.rs` holds. A budget that is moved there on purpose (the
//! file says each move and why) is moved on the page too, and the page does not keep a number that the test has left behind.

/// The number that the line `const NAME: usize = N;` of the test of the budgets gives, with its digits in groups of three as the page writes them (`57,000`).
fn budget(name: &str) -> String {
    let begins = format!("const {name}: usize = ");
    let at = crate::testkit::tree::read("core/src/mcp/tests/list_budget.rs").find(&begins).unwrap_or_else(|| panic!("src/mcp/tests/list_budget.rs has no line `{begins}N;`"));
    let digits: String = crate::testkit::tree::read("core/src/mcp/tests/list_budget.rs")[at + begins.len()..].chars().take_while(|ch| *ch != ';').filter(char::is_ascii_digit).collect();
    // The one way to write a count (`diff::thousands`, `chat_ui::tests::one_count` lints a second loop of the kind).
    crate::diff::thousands(digits.parse::<usize>().unwrap_or_else(|_| panic!("src/mcp/tests/list_budget.rs: `{name}` is no number: `{digits}`")))
}

#[test]
fn the_digits_of_a_budget_are_grouped_as_the_page_writes_them() {
    assert!(budget("READ").chars().all(|ch| ch.is_ascii_digit() || ch == ','), "{}", budget("READ"));
    assert_eq!(budget("ALL").len(), budget("ALL").replace(',', "").len() + (budget("ALL").replace(',', "").len() - 1) / 3);
}

#[test]
fn the_reference_gives_the_budgets_that_the_test_of_the_lists_of_tools_holds() {
    let says = format!("(`all` {} bytes, `panes` {}, `read` {};", budget("ALL"), budget("PANES"), budget("READ"));
    assert!(crate::testkit::tree::read("docs/REFERENCE.md").contains(&says), "docs/REFERENCE.md has to say `{says}` of the lists of `cursio mcp --tools`: src/mcp/tests/list_budget.rs holds those lines");
}
