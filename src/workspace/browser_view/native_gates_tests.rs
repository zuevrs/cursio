//! The gates of the native page, read from the code that holds them (b2724). The Mac's shape cannot be built where Windows is, nor Windows' where the Mac is, so what each shape needs of the code is held here as text, which any
//! system reads the same: what a web view tells is one list for both, the window hears it in one place, and what the Mac's files say is in the part of the list that the Mac has.

use std::collections::BTreeSet;

/// What only the Mac builds and names an event in: its web view, and the window test that stands in for it.
fn the_macs_text() -> [&'static str; 2] {
    [crate::testkit::tree::read("src/browser/native/macos.rs"), include_str!("native_pane/stand_in.rs")]
}

/// The variants of the list of events, each with whether only Windows has it (it has `#[cfg(windows)]` above it).
fn variants_written() -> Vec<(String, bool)> {
    let body = crate::testkit::tree::read("src/browser/native/mod.rs").split("pub enum Event {\n").nth(1).expect("the list is written").split("\n}\n").next().expect("the list ends");
    let mut only_windows = false;
    let mut found = Vec::new();
    for line in body.lines() {
        // A variant stands one step in; what stands deeper is its fields, and a doc line is no variant.
        let Some(line) = line.strip_prefix("    ").filter(|line| !line.starts_with(' ') && !line.starts_with("///")) else { continue };
        if line == "#[cfg(windows)]" {
            only_windows = true;
        } else {
            found.push((line.chars().take_while(|c| c.is_alphanumeric()).collect(), std::mem::take(&mut only_windows)));
        }
    }
    found
}

/// The events that the window's hearing has an arm for, each with whether it is for Windows alone.
fn arms_written() -> Vec<(String, bool)> {
    let body = crate::testkit::tree::read("src/workspace/browser_view/native_pane.rs").split("fn native_hear(&mut self, event: web::Event, window: &mut Window, cx: &mut Context<Self>) {\n").nth(1).expect("the hearing is written").split("\n    }\n").next().expect("the hearing ends");
    let mut only_windows = false;
    let mut found = Vec::new();
    for line in body.lines() {
        let Some(line) = line.strip_prefix("            ").filter(|line| !line.starts_with(' ')) else { continue };
        if line == "#[cfg(windows)]" {
            only_windows = true;
        } else if let Some(arm) = line.strip_prefix("web::Event::") {
            found.push((arm.chars().take_while(|c| c.is_alphanumeric()).collect(), std::mem::take(&mut only_windows)));
        }
    }
    found
}

#[test]
fn what_a_web_view_tells_is_one_list_for_the_two_systems_that_have_one() {
    assert_eq!(crate::testkit::tree::read("src/browser/native/mod.rs").matches("pub enum Event {\n").count(), 1, "one list of events, for the Mac and for Windows, and not a list for each");
    assert_eq!(crate::testkit::tree::read("src/browser/native/mod.rs").matches("pub enum Event {}").count(), 1, "and one empty list, for the systems that have no web view");
    let gate = crate::testkit::tree::read("src/browser/native/mod.rs").split("pub enum Event {\n").next().expect("the list is written").lines().rev().nth(1).expect("the list has a gate");
    assert_eq!(gate, r#"#[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]"#, "the list is there where a web view is made");
    let (shared, windows): (Vec<_>, Vec<_>) = variants_written().into_iter().partition(|(_, only_windows)| !only_windows);
    assert_eq!(shared.len(), 8, "the Mac's eight are the ones that both say: {shared:?}");
    assert_eq!(windows.len(), 7, "and Windows says seven more: {windows:?}");
}

#[test]
fn the_window_hears_each_event_in_one_place_in_the_shape_of_each_system() {
    assert_eq!(crate::testkit::tree::read("src/workspace/browser_view/native_pane.rs").matches("fn native_hear(").count(), 2, "one hearing for the systems that have a web view, and the empty one for the others");
    // Where the Mac builds it, the arms of `cfg(windows)` are not there, and what is left must be all of what the Mac's list has: no arm names a variant that the Mac does not have, and none is missing.
    let (mut variants, mut arms) = (variants_written(), arms_written());
    variants.sort();
    arms.sort();
    assert_eq!(arms, variants, "an arm for each variant, and the arms of Windows' variants are the ones that carry `cfg(windows)`");
    // And the one set of words for what a page refused to do.
    assert_eq!(crate::testkit::tree::read("src/workspace/browser_view/native_pane.rs").matches("fn refusal_words(").count(), 1);
    assert_eq!(crate::testkit::tree::read("src/workspace/browser_view/native_pane.rs").matches("Refusal::Address =>").count(), 1, "the words of a refusal are written once, and not for each system");
}

#[test]
fn the_files_that_only_the_mac_builds_name_no_event_that_only_windows_has() {
    let only_windows: BTreeSet<String> = variants_written().into_iter().filter(|(_, only_windows)| *only_windows).map(|(name, _)| name).collect();
    let mut named = 0;
    for source in the_macs_text() {
        for (at, found) in source.match_indices("Event::") {
            let name: String = source[at + found.len()..].chars().take_while(|c| c.is_alphanumeric()).collect();
            assert!(!only_windows.contains(&name), "the Mac's code names `Event::{name}`, which only Windows' list has");
            named += 1;
        }
    }
    assert!(named >= 8, "the Mac's web view and its stand-in say what the list has (found {named})");
}

#[test]
fn a_page_that_was_loaded_again_is_told_of_by_the_tab_that_it_is_of() {
    // The foot speaks of the page in view: the arm that left the tab out said it of whichever page was in front, for a page in the background as well.
    assert_eq!(crate::testkit::tree::read("src/workspace/browser_view/native_pane.rs").matches("web::Event::Crashed").count(), 1, "the window hears it in one place");
    let arm = crate::testkit::tree::read("src/workspace/browser_view/native_pane.rs").split("web::Event::Crashed { tab } => {\n").nth(1).expect("the arm reads the tab of the page that stopped").split("\n            }\n").next().expect("the arm ends");
    assert!(arm.contains("native.source == Source::Person"), "only the person's pages are in view for it: {arm}");
    assert!(arm.contains("model::crash_is_told(tab, front)"), "and the page is told of where it is the one in front: {arm}");
    // And a web view that cannot go on is no page that was loaded again: what the foot said of that is taken back.
    let down = crate::testkit::tree::read("src/workspace/browser_view/native_pane.rs").split("web::Event::Down { why } => {\n").nth(1).expect("the end of the web view is heard").split("\n            }\n").next().expect("the arm ends");
    assert!(down.contains("crashed_words()"), "the end of the web view takes back what the foot said of a page that was loaded again: {down}");
}

#[test]
fn a_page_that_was_loaded_again_leaves_what_was_typed_in_the_address_field_alone_and_sends_no_address() {
    // What a person typed in the address field and did not send is theirs: the window hears that a page was loaded again as words in the foot and does no more. No address is written to the field or sent to a page from that arm, so
    // a navigation that was not submitted is never made by it, and what the page is taken to is the page's own memory (`Going`) and not the window's.
    let arm = crate::testkit::tree::read("src/workspace/browser_view/native_pane.rs").split("web::Event::Crashed { tab } => {\n").nth(1).expect("the arm reads the tab of the page that stopped").split("\n            }\n").next().expect("the arm ends");
    for touched in ["field", "native_navigate", "native_send", "native_blank_address", "browser_go", "browser_navigate_url", "browser_edit_address", "host.go", "Go::"] {
        assert!(!arm.contains(touched), "the hearing of a page that was loaded again must not touch `{touched}`: {arm}");
    }
}
