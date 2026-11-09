//! What the cards know of their agents on Windows (`build180` t1): the slice of the card (`windows::OnWindows`) says what the pages that the plan of
//! the Windows port kept say, an agent with no native way has no install line on Windows, and a program of an agent is found as a Windows names it.

use super::VendorId;
use super::windows::{Way, install_for, program_dirs_under, under};
use crate::welcome::Agent;
use std::path::Path;

/// One row of the table below: the card, how the agent is had on Windows, the folders of its program, its own files, and what it asks of the computer.
type Page = (VendorId, Way, &'static [&'static str], &'static [&'static str], Option<&'static str>);

/// A row of the table: the agent, the way it is had on Windows, the folders of its programs, the places of its files and what it asks of the machine.
type Page = (VendorId, Way, &'static [&'static str], &'static [&'static str], Option<&'static str>);

/// The nine cards by the plan's table (section 4 of `research23_windows_native_plan/report.md`: Claude Code native, Codex and OpenCode partly through
/// WSL2, Cursor Agent native, omp native, Pi native with Node 22.19, Gemini CLI, Grok and dsh not checked) and, for Claude Code, by the page
/// `claude_setup.html:1748-1793` of the saved pages (`.local\bin\claude.exe`, `.local\share\claude`, `.claude`, `.claude.json`). Nothing else is known, so
/// nothing else is written: the places of the others stay empty.
const PAGES: [Page; 9] = [
    (VendorId::Claude, Way::Native, &[".local\\bin"], &[".local\\share\\claude", ".claude", ".claude.json"], None),
    (VendorId::Codex, Way::NeedsWsl, &[], &[], None),
    (VendorId::Omp, Way::Native, &[], &[], None),
    (VendorId::Pi, Way::Native, &[], &[], Some("Node.js 22.19 or newer")),
    (VendorId::Cursor, Way::Native, &[], &[], None),
    (VendorId::OpenCode, Way::NeedsWsl, &[], &[], None),
    (VendorId::Gemini, Way::Unknown, &[], &[], None),
    (VendorId::Grok, Way::Unknown, &[], &[], None),
    (VendorId::Dsh, Way::Unknown, &[], &[], None),
];

#[test]
fn the_nine_cards_say_of_windows_what_the_saved_pages_say_and_nothing_more() {
    for id in VendorId::ALL {
        let row = PAGES.iter().find(|row| row.0 == id).unwrap_or_else(|| panic!("{id:?} has no row of the pages"));
        let seen = id.spec().windows;
        assert_eq!(seen.way, row.1, "{id:?}: how the agent is had on Windows");
        assert_eq!(seen.program_dirs, row.2, "{id:?}: the folders of its program under the profile");
        assert_eq!(seen.places, row.3, "{id:?}: its own files under the profile");
        assert_eq!(seen.needs, row.4, "{id:?}: what it asks of the computer");
    }
}

#[test]
fn the_places_of_a_card_on_windows_keep_its_own_home_and_its_mcp_file_where_it_names_them() {
    for id in VendorId::ALL {
        let spec = id.spec();
        if spec.windows.places.is_empty() {
            continue;
        }
        let home = spec.default_home_rel.replace('/', "\\");
        assert!(spec.windows.places.contains(&home.as_str()), "{id:?}: its home folder {home} is among its places on Windows {:?}", spec.windows.places);
        if let Some(mcp) = spec.mcp_config_rel.filter(|_| spec.mcp_config_in_home_root) {
            assert!(spec.windows.places.contains(&mcp), "{id:?}: the file of its MCP servers {mcp} is among its places on Windows {:?}", spec.windows.places);
        }
    }
}

#[test]
fn an_agent_with_no_native_way_has_no_install_line_on_windows_and_every_other_card_is_as_it_was() {
    for id in VendorId::ALL {
        let spec = id.spec();
        let names = |lines: &[super::first_hour::InstallWay]| lines.iter().map(|way| (way.label, way.line)).collect::<Vec<_>>();
        assert_eq!(names(install_for(spec, false)), names(spec.install), "{id:?}: another system has the card's lines");
        if spec.windows.way == Way::NeedsWsl {
            assert!(!spec.install.is_empty(), "{id:?}: the card has lines for every other system, so the removal on Windows is a fact the card states");
            assert!(install_for(spec, true).is_empty(), "{id:?}: no native way on Windows, so no line that installs it there");
        } else {
            assert_eq!(names(install_for(spec, true)), names(spec.install), "{id:?}: a card that is not NeedsWsl is as it was on Windows too");
        }
    }
}

#[test]
fn the_first_screen_offers_codex_no_line_on_windows_and_claude_the_one_of_its_card() {
    let codex = crate::firstrun::install_line(Agent::Codex);
    let claude = crate::firstrun::install_line(Agent::Claude);
    assert_eq!(claude, Some(VendorId::Claude.spec().install[0].line), "an agent that has a way of its own keeps the first line of its card");
    if cfg!(windows) {
        assert_eq!(codex, None, "Codex has no native way on Windows: the screen sends a person to its page and not to a line that gives nothing that runs");
    } else {
        assert_eq!(codex, Some(VendorId::Codex.spec().install[0].line), "a Mac and Linux are as they were");
    }
}

#[test]
fn the_row_of_an_agent_with_no_native_way_says_it_needs_wsl_on_windows_and_no_row_says_it_anywhere_else() {
    let page = crate::catalogue::builtin();
    let mut seen = 0;
    for id in VendorId::ALL {
        let spec = id.spec();
        let Some(entry) = page.iter().find(|entry| entry.name == spec.display_name) else { continue };
        seen += 1;
        let says = entry.notes.contains("Needs WSL");
        assert_eq!(says, cfg!(windows) && spec.windows.way == Way::NeedsWsl, "{}: {:?}", spec.display_name, entry.notes);
        assert_eq!(super::windows::words_here(spec).is_some(), says, "{}", spec.display_name);
    }
    assert!(seen >= 7, "the Agents page lists the agents it knows: {seen}");
}

#[test]
fn the_folders_of_the_cards_come_under_the_profile_whichever_system_reads_them() {
    let home = Path::new(if cfg!(windows) { "C:\\Users\\a" } else { "/home/a" });
    assert_eq!(under(home, ".local\\bin"), home.join(".local").join("bin"));
    let cards: Vec<_> = VendorId::ALL.iter().map(|id| id.spec()).collect();
    assert_eq!(program_dirs_under(home, &cards), vec![home.join(".local").join("bin")], "only Claude Code's page names a folder");
    let twice = [VendorId::Claude.spec(), VendorId::Claude.spec()];
    assert_eq!(program_dirs_under(home, &twice).len(), 1, "a folder is listed once");
}

/// A program of an agent is found as Windows names it (the program `claude.exe` that the installer of Claude Code puts under `.local\bin`, a `.cmd` shim of
/// npm for the rest), by the names of `os_exec::program_names` and the folders of `agents::search_dirs`.
#[cfg(windows)]
#[test]
fn every_program_of_the_nine_cards_is_found_on_windows_as_an_exe_or_a_cmd_shim_and_claude_under_its_own_folder() {
    let root = temp("programs");
    let home = root.join("home");
    let bin = home.join(".local").join("bin");
    let shims = root.join("npm");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&shims).unwrap();
    std::fs::write(bin.join("claude.exe"), b"MZ").unwrap();
    for id in VendorId::ALL.iter().filter(|id| **id != VendorId::Claude) {
        std::fs::write(shims.join(format!("{}.cmd", id.spec().tui_binary)), b"@echo off\r\n").unwrap();
    }
    let dirs = vec![shims.clone(), bin.clone()];
    for id in VendorId::ALL {
        let program = id.spec().tui_binary;
        let found = crate::agents::find(program, &dirs).unwrap_or_else(|| panic!("{id:?}: {program} is not found among {dirs:?}"));
        let want = if id == VendorId::Claude { bin.join("claude.exe") } else { shims.join(format!("{program}.cmd")) };
        assert_eq!(found, want, "{id:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(windows)]
fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-windows-facts-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
