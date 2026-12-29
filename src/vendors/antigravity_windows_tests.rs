//! Antigravity on a PC, as far as its saved pages say. The registry of agents (read on 2026-11-18) lists a build of its server for `windows-x86_64` and for `windows-aarch64`, so it has a program of its
//! own there and no WSL is asked for. No saved page says where that program is put on a PC or whether its folder sits at the same place under the profile, so no folder is written and nothing is asked of
//! the computer (the words that stand in the place of a line are those of `antigravity_first_hour_tests.rs`). The one thing its page says of a system is that `--mode auto` needs a newer program on Windows
//! than elsewhere, and the card, the page for Windows and this file say it in the same words.

use super::VendorId;
use super::windows::Way;

fn card() -> &'static super::VendorSpec {
    VendorId::Antigravity.spec()
}

#[test]
fn it_has_a_program_of_its_own_on_windows_and_nothing_else_is_written_for_a_pc_that_no_page_says() {
    let windows = card().windows;
    assert_eq!(windows.way, Way::Native, "the registry lists `agy_acp_server.exe` for windows-x86_64 and windows-aarch64");
    assert!(windows.program_dirs.is_empty(), "no page says where its program is put on a PC");
    assert!(windows.places.is_empty(), "no page says that its folder is the same under the profile of a PC, so no folder is made up");
    assert_eq!(windows.needs, None, "no page names a program that it needs beside itself");
    assert_eq!(windows.install_with, None, "its one line is for a Unix shell, so no line is named for Windows");
    // It has a way of its own, so the words that are shown there say where to look and never that WSL is needed.
    assert_eq!(windows.words(), windows.install_words);
    assert!(!windows.words().is_some_and(|words| words.contains("WSL")), "{:?}", windows.words());
}

#[test]
fn the_mode_auto_needs_a_newer_program_on_windows_than_elsewhere_and_the_card_and_the_page_for_windows_say_so() {
    let spec = card();
    let word = spec.power.words.iter().find(|word| word.value == Some("auto")).expect("a word for `--mode auto`");
    let row = spec.power.mode_power.iter().find(|row| row.id == "auto").expect("a row for the mode auto");
    for why in [word.why, row.why] {
        assert!(why.contains("v1.3.5+ on macOS and Linux") && why.contains("v1.4.4+ on Windows"), "the version that each system needs: {why}");
    }
    let page = crate::testkit::tree::read("docs/WINDOWS.md");
    let line = page.lines().find(|line| line.contains("Antigravity's `--mode auto`")).expect("the page for Windows has a line for it");
    assert!(line.contains("v1.4.4") && line.contains("v1.3.5") && line.contains("sandbox"), "{line}");
}
