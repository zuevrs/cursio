//! Devin CLI on Windows (the card of Devin, its seventh part). The list of Agent Client Protocol programs gives Devin a zip for each of the two processors of Windows, with the
//! program at `bin\devin.exe` and the word `acp` after it, and no page that was read says where a PC puts it or what its shell must have beside it, so the card says that it runs
//! there and nothing more: no folder, no place, no need. The way to get it on a PC is where to look and not a line (`devin_first_hour_tests`), for both of its lines are for a
//! Unix shell. Nothing has run it on a PC.

use super::VendorId;
use super::windows::Way;

fn devin() -> &'static super::VendorSpec {
    VendorId::Devin.spec()
}

#[test]
fn the_card_says_that_devin_has_a_build_for_windows_and_nothing_more_than_the_list_says() {
    let windows = devin().windows;
    assert_eq!(windows.way, Way::Native);
    assert!(windows.program_dirs.is_empty() && windows.places.is_empty() && windows.needs.is_none(), "no page that was read says where it is put on a PC: {windows:?}");
    assert!(windows.install_with.is_none() && windows.install_words.is_some(), "a way for Windows that is words and not a line: {windows:?}");
}

#[test]
fn the_program_of_devin_is_found_by_the_name_that_its_file_has_on_windows_too() {
    for program in ["devin", "devin.exe", "DEVIN.EXE", "/opt/devin/bin/devin.exe", "\"/opt/devin/bin/devin.exe\""] {
        assert_eq!(super::by_binary(program), Some(VendorId::Devin), "{program}");
    }
    if cfg!(windows) {
        for program in [r".\bin\devin.exe", r"C:\Users\a\AppData\Local\devin\bin\devin.exe"] {
            assert_eq!(super::by_binary(program), Some(VendorId::Devin), "{program}");
        }
    }
    // The Thread is started with the word of its page, which is the registry's `devin.exe acp` without the `.exe` a Windows adds by itself.
    assert_eq!(devin().default_acp_command, Some("devin acp"));
    assert_eq!(devin().binaries, ["devin"]);
}

#[test]
fn the_page_for_the_people_who_write_the_code_says_that_devin_has_a_build_for_windows_and_that_no_pc_has_run_it() {
    let page = include_str!("../../docs/WINDOWS.md").replace("\r\n", "\n");
    let line = page.lines().find(|line| line.starts_with("- Devin CLI has a build for Windows")).expect("a line of the page says that Devin has a build for Windows");
    assert!(line.contains("`bin\\devin.exe`") && line.contains("no PC has run it") && line.contains("WSL 2"), "{line}");
}
