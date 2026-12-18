//! The address of a page in each text that the Browser makes for an agent from the page's own address, on the person's pages and on the agent's: the question of a page that did not load, the words of a
//! picked element, the message of a picture of a part of the page, and the console errors. None of them tells what a page keeps in its address that only one person should hold, and each tells the page
//! whole otherwise. Logic only: every secret here is an obvious marker, every host is one that is reserved for tests, and no case reads a size, a colour or a word of a look.
use super::area::report;
use super::format_console_errors_for_agent;
use super::native_pane::failure_for_agent;
use crate::browser::viewer::format_inspected_element;
use serde_json::json;
use std::path::Path;

const MARK: &str = "PRIVATE-MARKER";
/// An address as a page that did not load can have it: a sign-in, a field of the query that names a secret, a page number, and a route that carries a field.
const URL: &str = "https://name:PRIVATE-MARKER-1@host.invalid/app?page=2&code=PRIVATE-MARKER-2#/callback?state=PRIVATE-MARKER-3";
/// The same address, as every address that goes to an agent is told.
const TOLD: &str = "https://host.invalid/app?page=2&code=\u{2026}#/callback?state=\u{2026}";
const ERROR: &str = "Uncaught TypeError: x is undefined";

#[test]
fn the_question_of_a_page_that_did_not_load_tells_its_address_without_what_is_private_in_any_form_of_it() {
    let said = failure_for_agent(URL, "the connection was refused");
    assert!(said.contains(TOLD) && said.contains("the connection was refused"), "{said}");
    assert!(!said.contains(MARK), "{said}");
    // Forms that a person types or a page keeps: more slashes than the two, a name that is longer than a name is, a route with a query, an address that stands in a field.
    for raw in [
        "https:///name:PRIVATE-MARKER-1@host.invalid/app?page=2".to_string(),
        "https:////name:PRIVATE-MARKER-1@host.invalid/app?page=2".to_string(),
        format!("https://host.invalid/app?{}token=PRIVATE-MARKER-1", "k".repeat(80)),
        "https://host.invalid/#!/cb?code=PRIVATE-MARKER-1&page=2".to_string(),
        "https://host.invalid/app?next=https://other.invalid/cb?code=PRIVATE-MARKER-1".to_string(),
    ] {
        let said = failure_for_agent(&raw, "it took too long");
        assert!(!said.contains(MARK), "{raw}: {said}");
        assert!(said.contains("it took too long") && said.ends_with('?'), "{raw}: {said}");
    }
    // What is kept is the page: its host, its path and its page numbers.
    let said = failure_for_agent("https://host.invalid:8443/docs/guide?page=2&per_page=50", "the connection was lost");
    assert!(said.contains("https://host.invalid:8443/docs/guide?page=2&per_page=50"), "{said}");
}

#[test]
fn the_console_errors_and_the_message_of_a_picture_name_the_page_by_the_address_that_every_address_is_told_by() {
    let errors = vec![ERROR.to_string()];
    let said = format_console_errors_for_agent(URL, "Sign in", &errors).expect("the page has an error");
    assert!(said.contains(&format!("on \"Sign in\" ({TOLD})")) && said.contains(ERROR), "{said}");
    assert!(!said.contains(MARK), "{said}");
    let said = format_console_errors_for_agent(URL, "", &errors).expect("the page has an error");
    assert!(said.contains(&format!("on {TOLD} ")) && !said.contains(MARK), "{said}");
    // The message of a picture of a part of the page: where the picture is, which page it is of (by its title, and by the address told so) and the errors.
    let message = report(Path::new("/tmp/cursio-browser/shot-1.png"), (120, 36), URL, "Sign in", None, &errors);
    assert!(message.contains(&format!("Page: \"Sign in\" ({TOLD})")) && message.contains(ERROR), "{message}");
    assert!(!message.contains(MARK), "{message}");
    let message = report(Path::new("/tmp/cursio-browser/shot-1.png"), (120, 36), URL, "", None, &[]);
    assert!(message.contains(&format!("Page: {TOLD}")) && !message.contains(MARK), "{message}");
    // A page that has no address says nothing of one.
    let message = report(Path::new("/tmp/cursio-browser/shot-1.png"), (120, 36), "", "", None, &[]);
    assert!(!message.contains("Page:"), "{message}");
}

#[test]
fn the_words_of_a_picked_element_name_its_page_by_the_address_that_every_address_is_told_by() {
    let element = json!({"tag": "button", "id": "go"});
    let words = format_inspected_element(&element, 5.0, 6.0, URL).expect("an element");
    assert!(words.starts_with(&format!("Inspected element at (5, 6) on {TOLD}:\n")), "{words}");
    assert!(!words.contains(MARK), "{words}");
    let words = format_inspected_element(&element, 5.0, 6.0, "").expect("an element");
    assert!(words.starts_with("Inspected element at (5, 6):\n"), "{words}");
}
