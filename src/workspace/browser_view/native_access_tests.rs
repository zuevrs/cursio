//! What a screen reader is told of the page's place in the window, read from the code that says it. The window's tree is made from the window's elements, so the card that the page stands in is a node of it only if the
//! card says so, and on Windows the page itself is not a node of that tree (`windows/mod.rs` says why): the runtime keeps the page's own window over the card. The card is therefore the one place of the window's
//! tree that tells a reader where the page is and what it is. The Mac's and Windows' cards are one card (`native_pane.rs`), so this holds for both, and a Unix has no web view to name.

/// The text of the function that starts with `head` in the pane, up to the brace that closes it (the one that stands as far in as the function does).
fn body_of(head: &str) -> &'static str {
    let from = crate::testkit::tree::read("src/workspace/browser_view/native_pane.rs").find(head).unwrap_or_else(|| panic!("`{head}` is not in the pane"));
    let step_in = crate::testkit::tree::read("src/workspace/browser_view/native_pane.rs")[..from].rsplit('\n').next().unwrap_or_default();
    let rest = &crate::testkit::tree::read("src/workspace/browser_view/native_pane.rs")[from..];
    let end = rest.find(&format!("\n{step_in}}}\n")).unwrap_or_else(|| panic!("`{head}` does not end"));
    &rest[..end]
}

#[test]
fn the_card_of_a_page_that_is_drawn_is_a_group_of_the_window_s_tree_that_is_named_for_the_page() {
    let card = body_of("fn native_page(");
    assert!(card.contains("let landmark = page_landmark(draws, "), "the name of the card is made for the frame in which a page is drawn in it, and from nothing else");
    assert_eq!(card.matches(".role(gpui_kit::Role::Group)").count(), 1, "the card is one group of the window's tree");
    assert_eq!(card.matches(".aria_label(").count(), 1, "and it has one name");
    assert!(card.contains(".when_some(landmark, "), "the group and its name are the card's only where there is a name to give");
}

#[test]
fn a_card_that_draws_no_page_has_no_name_of_the_page_and_the_name_is_the_one_of_the_tab() {
    let name = body_of("fn page_landmark(");
    assert!(name.contains(".filter(|_| draws)"), "a blank page, a failure, the history and the settings are not a page: what they hold says itself in its own elements");
    assert!(name.contains(r#"tr_f!("Web page: {name}", name = tab_label(page))"#), "the name is the words `Web page:` and what the tab's chip calls the page");
}
