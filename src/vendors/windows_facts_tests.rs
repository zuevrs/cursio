//! What the cards know of their agents on Windows (`build180` t1, mended by `build228` t1b): the slice of the card (`windows::OnWindows`) says what the pages that the plan of
//! the Windows port kept say and what the npm registry says of Codex and OpenCode, the line that gets an agent on Windows is the card's own, and a program of
//! an agent is found as a Windows names it.

use super::VendorId;
use super::first_hour::InstallWay;
use super::windows::{OnWindows, Way, install_for, program_dirs_under, under};
use crate::welcome::Agent;
use std::path::Path;

/// One row of the table below: the card, how the agent is had on Windows, the folders of its program, its own files, and what it asks of the computer.
type Page = (VendorId, Way, &'static [&'static str], &'static [&'static str], Option<&'static str>);

/// The nine cards by the plan's table (section 4 of `research23_windows_native_plan/report.md`: Claude Code native, Cursor Agent native, omp native, Pi native
/// with Node 22.19, Gemini CLI, Grok and dsh not checked) and, for Claude Code, by the page `claude_setup.html:1748-1793` of the saved pages
/// (`.local\bin\claude.exe`, `.local\share\claude`, `.claude`, `.claude.json`). Codex and OpenCode are native too, by the npm registry of 2026-11-10: `@openai/codex`
/// lists `@openai/codex-win32-x64` and `-win32-arm64`, and `opencode-ai` lists `opencode-windows-x64`, `-windows-arm64` and a baseline build (the saved page that
/// said they ran in WSL2 only was old). Nothing else is known, so nothing else is written: the places of the others stay empty.
const PAGES: [Page; 9] = [
    (VendorId::Claude, Way::Native, &[".local\\bin"], &[".local\\share\\claude", ".claude", ".claude.json"], None),
    (VendorId::Codex, Way::Native, &[], &[], None),
    (VendorId::Omp, Way::Native, &[], &[], None),
    (VendorId::Pi, Way::Native, &[], &[], Some("Node.js 22.19 or newer")),
    (VendorId::Cursor, Way::Native, &[], &[], None),
    (VendorId::OpenCode, Way::Native, &[], &[], None),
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

/// `build228` t1b: Codex and OpenCode have native Windows builds, and what a person on Windows is shown is what the cards say where they say npm.
#[test]
fn codex_and_opencode_have_native_windows_builds_and_each_card_gives_its_npm_line_on_the_first_screen_and_the_agents_page() {
    let page = crate::catalogue::builtin();
    for (id, agent, line) in [(VendorId::Codex, Agent::Codex, "npm install -g @openai/codex"), (VendorId::OpenCode, Agent::OpenCode, "npm install -g opencode-ai")] {
        let spec = id.spec();
        assert_eq!(spec.windows.way, Way::Native, "{id:?}: the npm registry lists a build for win32 / windows");
        // A folder that is not known stays unknown, and the home folder is what the card said before.
        assert!(spec.windows.places.is_empty() && spec.windows.program_dirs.is_empty(), "{id:?}: no folder is guessed");
        assert_eq!(spec.default_home_rel, if id == VendorId::Codex { ".codex" } else { ".config/opencode" }, "{id:?}: the home folder is the card's own");
        // What Windows shows is the card's npm line and no other: OpenCode's card has a line for a Unix shell before it, which a PowerShell cannot run.
        let shown: Vec<(&str, &str)> = install_for(spec, true).iter().map(|way| (way.label, way.line)).collect();
        assert_eq!(shown, [("npm", line)], "{id:?}: the line that Windows shows");
        assert!(spec.install.iter().any(|way| way.line == line), "{id:?}: it is the line the card gives where it says npm");
        // The first screen, the Agents page and the Thread's band (`install_here`) read that one field: here the first line of the card on this system.
        let here = if cfg!(windows) { line } else { spec.install[0].line };
        assert_eq!(crate::firstrun::install_line(agent), Some(here), "{id:?}: the first screen");
        let entry = page.iter().find(|entry| entry.name == spec.display_name).unwrap_or_else(|| panic!("{} is on the Agents page", spec.display_name));
        assert_eq!(entry.how_to_install.first().map(|hint| hint.command.as_str()), Some(here), "{id:?}: the Agents page starts with it");
        assert!(!entry.notes.contains("WSL"), "{id:?}: the row says nothing of WSL: {:?}", entry.notes);
    }
}

#[test]
fn on_windows_a_card_shows_the_line_it_names_for_it_one_with_no_native_way_shows_none_and_every_other_card_is_as_it_was() {
    let names = |lines: &[InstallWay]| lines.iter().map(|way| (way.label, way.line)).collect::<Vec<_>>();
    for id in VendorId::ALL {
        let spec = id.spec();
        assert_eq!(names(install_for(spec, false)), names(spec.install), "{id:?}: another system has the card's lines");
        let on_windows = names(install_for(spec, true));
        match spec.windows.install_with {
            Some(label) => {
                assert_eq!(on_windows.len(), 1, "{id:?}: a card names ONE line for Windows: {on_windows:?}");
                assert_eq!(on_windows[0].0, label, "{id:?}");
                assert!(names(spec.install).contains(&on_windows[0]), "{id:?}: the line is one the card holds, word for word");
            }
            None => assert_eq!(on_windows, names(spec.install), "{id:?}: a card that names no line is as it was on Windows too"),
        }
    }
    // The ways of a card that says it has no native way (no card says it today; the machinery stays for the next agent that a page says it of) and of one that
    // names a line it does not hold: a line that gives nothing that runs is not offered, and a name that is not there offers no other.
    let mut card = *VendorId::Codex.spec();
    card.windows = OnWindows::NEEDS_WSL;
    assert!(!card.install.is_empty() && install_for(&card, true).is_empty(), "no native way on Windows, so no line that installs it there");
    assert_eq!(names(install_for(&card, false)), names(card.install), "and every other system has the card's lines");
    card.windows = OnWindows { install_with: Some("brew"), ..OnWindows::NATIVE };
    assert!(install_for(&card, true).is_empty(), "a name that the card does not hold offers no line");
}

/// On Windows no card shows a line that only a Unix shell runs (`... | bash`, `brew ...`): `curl` there is the PowerShell command that fetches a page, and Homebrew is not there. Cursor's card has one such
/// line and no other: the line of its own installer for Windows could not be read where this was written, so none is made up for it. It stands in the list, so that the next card with such a line
/// fails here, and so that the card that is known gets out of it.
#[test]
fn no_card_shows_a_line_on_windows_that_only_a_unix_shell_runs_but_the_one_whose_line_for_windows_is_not_known() {
    const NOT_KNOWN_YET: [VendorId; 1] = [VendorId::Cursor];
    for id in VendorId::ALL {
        let lines = install_for(id.spec(), true);
        let unix_only = lines.iter().any(|way| way.line.contains("| bash") || way.line.contains("| sh") || way.line.starts_with("brew "));
        assert_eq!(unix_only, NOT_KNOWN_YET.contains(&id), "{id:?}: {lines:?}");
    }
}

#[test]
fn the_first_screen_offers_codex_the_npm_line_of_its_card_on_windows_as_everywhere_and_claude_the_line_its_card_names_for_the_system() {
    let codex = crate::firstrun::install_line(Agent::Codex);
    let claude = crate::firstrun::install_line(Agent::Claude);
    // Mended to the new fact (`build263b`): Claude's first line is `curl ... | bash`, which a PowerShell cannot run, so its card names its npm line for Windows (`install_with`)
    // and the first screen shows that one there; every other system keeps the first line of the card.
    let want = if cfg!(windows) { "npm install -g @anthropic-ai/claude-code" } else { VendorId::Claude.spec().install[0].line };
    assert_eq!(claude, Some(want), "an agent that names a line for Windows is shown it there, and the first line of its card elsewhere");
    assert_eq!(codex, Some(VendorId::Codex.spec().install[0].line), "Codex's card has one line, npm, and every system is shown it");
}

#[test]
fn no_row_of_the_agents_page_says_it_needs_wsl_and_a_card_that_has_no_native_way_says_it_on_windows_only() {
    let page = crate::catalogue::builtin();
    let mut seen = 0;
    for id in VendorId::ALL {
        let spec = id.spec();
        let Some(entry) = page.iter().find(|entry| entry.name == spec.display_name) else { continue };
        seen += 1;
        assert!(!entry.notes.contains("Needs WSL"), "{}: {:?}", spec.display_name, entry.notes);
        assert_eq!(super::windows::words_here(spec), None, "{}: every card of the nine has a way of its own, or none that a page says", spec.display_name);
    }
    assert!(seen >= 7, "the Agents page lists the agents it knows: {seen}");
    let mut card = *VendorId::Codex.spec();
    card.windows = OnWindows::NEEDS_WSL;
    assert_eq!(super::windows::words_here(&card).is_some(), cfg!(windows), "the words are said on Windows, and nowhere else");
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
