//! What the card of Droid says of Windows (`droid.rs`, `windows`): no saved page tells where its program or its folder lives there, or what it needs, so every one of those cells
//! is `Unknown`; the one thing that is known is how it is installed, which is Factory's own script for PowerShell, and a person on Windows is told it in words and is not shown a
//! line for macOS or Linux. The row of the table of facts is in `windows_facts_tests.rs`.

use super::windows::{self, Way};
use super::*;

fn droid() -> &'static VendorSpec {
    by_key("droid").expect("Droid has a card").spec()
}

// Mended to the new fact (the real look of 2026-11-21: Factory's own installer for Windows is the script at `https://app.factory.ai/cli/windows`, run as `irm https://app.factory.ai/cli/windows | iex`): the words
// said "Look at https://factory.ai/product/cli for how to install it on Windows.", for no saved page kept the command of the Windows tab of its install block. They quote Factory's line now.
#[test]
fn nothing_of_droid_on_windows_is_settled_but_its_installer_and_a_person_there_is_told_it_in_words() {
    let on = droid().windows;
    assert_eq!(on.way, Way::Unknown);
    assert!(on.program_dirs.is_empty() && on.places.is_empty() && on.needs.is_none() && on.install_with.is_none());
    let words = on.install_words.expect("it says how to install it");
    // Factory's line is the fact; the sentence in front of it is the window's own and is not pinned.
    assert!(words.ends_with("irm https://app.factory.ai/cli/windows | iex"), "the words quote Factory's own line for PowerShell, as it stands: {words}");
    assert!(!words.contains("curl") && !words.contains("| sh"), "no line for another system: {words}");
}

#[test]
fn on_windows_the_line_of_the_catalogue_that_is_for_a_unix_shell_is_not_shown_and_elsewhere_it_is() {
    let spec = droid();
    // The line for PowerShell is in the words and not a line of the card: a line is typed into a new tab, and a PC's tab is not known to be PowerShell's.
    assert!(windows::install_for(spec, true).is_empty(), "the one line of Droid is for a Unix shell");
    let elsewhere = windows::install_for(spec, false);
    assert_eq!(elsewhere.len(), 1, "a Mac is not shown the line for PowerShell");
    assert_eq!(elsewhere[0].line, "curl -fsSL https://app.factory.ai/cli | sh");
}
