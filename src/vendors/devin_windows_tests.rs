//! Devin CLI on Windows (the card of Devin, its seventh part). The list of Agent Client Protocol programs gives Devin a zip for each of the two processors of Windows, with the
//! program at `bin\devin.exe` and the word `acp` after it, and no page that was read says where a PC puts it or what its shell must have beside it, so the card says that it runs
//! there and little more: no folder of the program and no need, and one place, the folder of its settings that its own docs name (`%APPDATA%\devin`). The way to get it on a PC is
//! where to look and not a line (`devin_first_hour_tests`), for both of its lines are for a Unix shell. Nothing has run it on a PC.

use super::VendorId;
use super::windows::Way;
use std::path::Path;

fn devin() -> &'static super::VendorSpec {
    VendorId::Devin.spec()
}

// Mended to the new fact (the folder of its settings on a PC is where its docs put it): the slice had no place, and has one now, the roaming app data below the profile that its docs name
// (`%APPDATA%\devin`); the folder of its program and what it needs are still on no page that was read.
#[test]
fn the_card_says_that_devin_has_a_build_for_windows_and_nothing_more_than_the_list_says() {
    let windows = devin().windows;
    assert_eq!(windows.way, Way::Native);
    assert!(windows.program_dirs.is_empty() && windows.needs.is_none(), "no page that was read says where it is put on a PC: {windows:?}");
    assert_eq!(windows.places, [r"AppData\Roaming\devin"], "the one place that its docs name");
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

/// The folder of Devin's settings is one thing on a PC, said once by the card (`default_home_rel`, which is what reads it: the hooks, the list of servers, the first screen) and once by the slice
/// (`places`, as a PC writes it). The fact is from the docs that the card quotes (`%APPDATA%\devin` for `config.json` and for `mcp_config.json`, which is the roaming app data of a profile): no
/// PC has run Devin, and nothing here ran it. Everywhere else the card keeps what the real program was SEEN to use on a Mac (`~/.config/devin`). A home of the test's own, so it runs on every system.
#[test]
fn the_folder_of_devin_is_one_thing_on_a_pc_for_the_card_the_slice_and_what_reads_them() {
    let card = devin();
    let home = Path::new(if cfg!(windows) { r"C:\Users\ann" } else { "/Users/ann" });
    // The slice: where the docs put it, under the profile, written as a PC writes a place.
    assert_eq!(card.windows.places, [r"AppData\Roaming\devin"]);
    let on_a_pc = super::windows::under(home, card.windows.places[0]);
    assert_eq!(on_a_pc, home.join("AppData").join("Roaming").join("devin"));
    // The card: that same folder where the program runs on a PC, and the folder that was seen elsewhere.
    let here = card.default_home_in(home);
    assert_eq!(here, if cfg!(windows) { on_a_pc.clone() } else { home.join(".config").join("devin") });
    // What reads it reads that one: a home that is given, the list of servers (`mcp_config.json` beside the settings, and the place that the Customize view is sent to), and the file that holds the hooks.
    assert_eq!(card.home_given(|_| None, Some(home.to_path_buf())), here);
    assert_eq!(card.mcp_file_under_home(home), Some(here.join("mcp_config.json")));
    let discovered: Vec<_> = card.mcp_home_discovery_rels.iter().map(|rel| crate::os_paths::below(home, rel)).collect();
    assert_eq!(discovered, [here.join("mcp_config.json")], "the place that the Customize view reads is the file the card names");
    let hooks = card.hooks.expect("Devin has hooks");
    assert_eq!(hooks.is_installed_in(&here).1, crate::install::shown(&here.join("config.json")), "the hooks are in the settings of that folder");
}

#[test]
fn the_page_for_the_people_who_write_the_code_says_that_devin_has_a_build_for_windows_and_that_no_pc_has_run_it() {
    let page = crate::testkit::tree::read("docs/WINDOWS.md").replace("\r\n", "\n");
    let line = page.lines().find(|line| line.starts_with("- Devin CLI has a build for Windows")).expect("a line of the page says that Devin has a build for Windows");
    assert!(line.contains("`bin\\devin.exe`") && line.contains("no PC has run it") && line.contains("WSL 2"), "{line}");
}
