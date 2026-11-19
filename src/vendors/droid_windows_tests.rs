//! What the card of Droid says of Windows (`droid.rs`, `windows`): no saved page tells how it is installed there, where its program or its folder lives, or what it needs, so every one of those cells
//! is `Unknown` and a person on Windows is sent to the page of the product instead of being shown a line for macOS or Linux. The row of the table of facts is in `windows_facts_tests.rs`.

use super::windows::{self, Way};
use super::*;

fn droid() -> &'static VendorSpec {
    by_key("droid").expect("Droid has a card").spec()
}

#[test]
fn nothing_of_droid_on_windows_is_settled_and_a_person_there_is_given_the_page_of_the_product() {
    let on = droid().windows;
    assert_eq!(on.way, Way::Unknown);
    assert!(on.program_dirs.is_empty() && on.places.is_empty() && on.needs.is_none() && on.install_with.is_none());
    let words = on.install_words.expect("it says where to look");
    assert!(words.starts_with("Look at https://factory.ai/product/cli"), "{words}");
    assert!(!words.contains("curl") && !words.contains("| sh"), "no line for another system: {words}");
}

#[test]
fn on_windows_the_line_of_the_catalogue_that_is_for_a_unix_shell_is_not_shown_and_elsewhere_it_is() {
    let spec = droid();
    assert!(windows::install_for(spec, true).is_empty(), "the one line of Droid is for a Unix shell");
    let elsewhere = windows::install_for(spec, false);
    assert_eq!(elsewhere.len(), 1);
    assert_eq!(elsewhere[0].line, "curl -fsSL https://app.factory.ai/cli | sh");
}
