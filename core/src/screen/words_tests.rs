//! The words that a window shows, as Accessibility gives them (b2604, c): which elements say words, in what order, that a field for a password and what is under it is never read, and that the
//! words are bounded. Nothing here asks macOS for anything: the elements are made by hand.

use super::*;

/// An element with the words that the tests care about.
fn node(role: &str, title: &str, value: Option<&str>, children: Vec<AxNode>) -> AxNode {
    AxNode {
        role: role.to_string(),
        subrole: None,
        title: title.to_string(),
        description: String::new(),
        value: value.map(str::to_string),
        enabled: None,
        focused: false,
        frame: None,
        can_press: false,
        children,
        omitted_children: 0,
    }
}

#[test]
fn the_words_are_the_texts_fields_headings_and_links_in_the_order_the_app_gave_them_and_the_chrome_is_left() {
    let tree = vec![node(
        "AXWindow",
        "Notes",
        None,
        vec![
            node("AXToolbar", "", None, vec![node("AXButton", "Share", None, Vec::new())]),
            node(
                "AXScrollArea",
                "",
                None,
                vec![
                    node("AXHeading", "Shopping list", None, Vec::new()),
                    node("AXStaticText", "", Some("Milk"), Vec::new()),
                    node("AXTextArea", "", Some("Eggs\nBread"), Vec::new()),
                    node("AXLink", "Recipes", None, Vec::new()),
                ],
            ),
        ],
    )];
    assert_eq!(words_of(&tree, 1_000), "Shopping list\nMilk\nEggs\nBread\nRecipes", "the title of the window and the button of the toolbar are no words of what it shows");
}

#[test]
fn a_field_for_a_password_and_what_is_under_it_is_never_read() {
    let mut by_subrole = node("AXTextField", "Password", Some("hunter2"), Vec::new());
    by_subrole.subrole = Some("AXSecureTextField".to_string());
    let by_role = node("AXSecureTextField", "", Some("hunter3"), vec![node("AXStaticText", "", Some("under the field"), Vec::new())]);
    let tree = vec![node(
        "AXGroup",
        "",
        None,
        vec![node("AXStaticText", "", Some("Sign in"), Vec::new()), by_subrole, by_role, node("AXStaticText", "", Some("Forgot it?"), Vec::new())],
    )];
    let said = words_of(&tree, 1_000);
    assert_eq!(said, "Sign in\nForgot it?");
    assert!(!said.contains("hunter") && !said.contains("under the field"), "{said}");
}

#[test]
fn a_line_that_repeats_the_one_before_is_said_once_and_blank_ones_are_not_said() {
    let said = |value: &str| node("AXStaticText", "", Some(value), Vec::new());
    let tree = vec![node("AXGroup", "", None, vec![said("Same"), said("Same"), said("  \n "), said("Other"), said("Same")])];
    assert_eq!(words_of(&tree, 1_000), "Same\nOther\nSame");
}

#[test]
fn a_text_with_no_value_says_its_title_and_a_field_with_none_says_nothing() {
    let tree = vec![
        node("AXStaticText", "Label only", None, Vec::new()),
        node("AXTextField", "Search", None, Vec::new()),
        node("AXTextField", "Subject", Some("  "), Vec::new()),
    ];
    assert_eq!(words_of(&tree, 100), "Label only", "the name of an empty field is no word of the window");
}

#[test]
fn the_words_stop_at_the_bound_and_one_huge_value_is_cut_to_it() {
    let many: Vec<AxNode> = (0..50).map(|n| node("AXStaticText", "", Some(&format!("line number {n}")), Vec::new())).collect();
    let said = words_of(&many, 100);
    assert!(said.lines().count() < 50, "reading stopped once the bound was reached: {said}");
    assert!(said.starts_with("line number 0\nline number 1\n"), "{said}");
    let huge = vec![node("AXTextArea", "", Some(&"x".repeat(50_000)), Vec::new())];
    assert_eq!(words_of(&huge, 1_000).chars().count(), 1_000);
    assert_eq!(words_of(&[], 1_000), "");
}
