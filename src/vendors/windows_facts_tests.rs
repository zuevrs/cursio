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

/// The cards by the plan's table (section 4 of `research23_windows_native_plan/report.md`: Claude Code native, Cursor Agent native, omp native, Pi native
/// with Node 22.19, Gemini CLI, Grok and dsh not checked) and, for Claude Code, by the page `claude_setup.html:1748-1793` of the saved pages
/// (`.local\bin\claude.exe`, `.local\share\claude`, `.claude`, `.claude.json`). Codex and OpenCode are native too, by the npm registry of 2026-11-10: `@openai/codex`
/// lists `@openai/codex-win32-x64` and `-win32-arm64`, and `opencode-ai` lists `opencode-windows-x64`, `-windows-arm64` and a baseline build (the saved page that
/// said they ran in WSL2 only was old). The folder of Cursor Agent's program is from a real PC (`AppData\Local\cursor-agent`, 2026-11-14). Nothing else is known, so
/// nothing else is written: the places of the others stay empty.
/// Mended to the new fact (build264, item 2): the Thread of Claude Code and of Codex starts an npm adapter with `node`, as pi's does, so their cards say they need Node.js.
/// Mended to the new fact (the card of Droid): a tenth row, and the table said nine. No saved page tells how Droid is had on Windows, where its program or its folder is,
/// or what it asks of the computer, so its row is `Unknown` and empty; its card says where to look in the place of a line (`install_words`, `droid_windows_tests.rs`).
/// Antigravity is the twelfth card: native by the registry of agents of 2026-11-18, which lists a build of its server for `windows-x86_64` and `windows-aarch64` (`agy_acp_server.exe`). Its card says where to
/// look on a PC (it has the installer of a Unix shell only), and no page that was read names a folder or a need of it there, so its places stay empty.
/// Devin CLI is native by the list of Agent Client Protocol programs of 2026-11-18, which gives it a zip for `windows-x86_64` and for `windows-aarch64` with the program at
/// `bin\devin.exe`; where a PC puts it and what its shell must have beside it, no page that was read says, so no folder of the program and no need is written for it. Mended to the new fact
/// (the folder of its settings on a PC): its own docs name `%APPDATA%\devin` for `config.json` and `mcp_config.json`, so that one place is written (`devin_windows_tests`).
const PAGES: [Page; 13] = [
    (VendorId::Claude, Way::Native, &[".local\\bin"], &[".local\\share\\claude", ".claude", ".claude.json"], Some("Node.js")),
    (VendorId::Codex, Way::Native, &[], &[], Some("Node.js")),
    (VendorId::Omp, Way::Native, &[], &[], None),
    (VendorId::Pi, Way::Native, &[], &[], Some("Node.js 22.19 or newer")),
    (VendorId::Cursor, Way::Native, &["AppData\\Local\\cursor-agent"], &[], None),
    (VendorId::OpenCode, Way::Native, &[], &[], None),
    (VendorId::Gemini, Way::Unknown, &[], &[], None),
    (VendorId::Grok, Way::Unknown, &[], &[], None),
    (VendorId::Dsh, Way::Unknown, &[], &[], None),
    (VendorId::Droid, Way::Unknown, &[], &[], None),
    // Mended to the new fact: Hermes Agent is the eleventh card, and no saved page of it says anything of Windows, so its row says nothing either. Mended again (the real look of 2026-11-21): the one
    // thing that was read is where its installer for Windows is (a script, in the words of its card), which no cell of this row holds.
    (VendorId::Hermes, Way::Unknown, &[], &[], None),
    (VendorId::Antigravity, Way::Native, &[], &[], None),
    (VendorId::Devin, Way::Native, &[], &["AppData\\Roaming\\devin"], None),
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

/// The cards whose folder on a PC is not the folder they have everywhere else: what the real program was SEEN to use on a Mac is not where its docs put it on a PC, so the card says each
/// (`cfg!(windows)` in its `default_home_rel`) and the slice says the PC's. The folder is written here as the slice writes a place, so that the check below is asked on every system and not
/// only on a PC. The list only shrinks: a card whose two folders are one again is taken off it.
const HOME_ON_A_PC: &[(VendorId, &str)] = &[(VendorId::Devin, "AppData\\Roaming\\devin")];

// Mended to the new fact (Devin's folder is a PC's own on a PC): the folder that a card has on a PC is the one in `HOME_ON_A_PC` where its card has two, and its `default_home_rel` where it has
// one; on a PC the card says that same folder itself.
#[test]
fn the_places_of_a_card_on_windows_keep_its_own_home_and_its_mcp_file_where_it_names_them() {
    for id in VendorId::ALL {
        let spec = id.spec();
        if spec.windows.places.is_empty() {
            continue;
        }
        let own = spec.default_home_rel.replace('/', "\\");
        let home = HOME_ON_A_PC.iter().find(|(listed, _)| *listed == id).map_or(own.as_str(), |(_, folder)| *folder);
        if cfg!(windows) {
            assert_eq!(own, home, "{id:?}: on a PC the card has the folder that the slice has");
        } else {
            assert_eq!(own != home, HOME_ON_A_PC.iter().any(|(listed, _)| *listed == id), "{id:?}: it is on the list of the cards that have another folder on a PC if and only if the folders differ");
        }
        assert!(spec.windows.places.contains(&home), "{id:?}: its home folder {home} is among its places on Windows {:?}", spec.windows.places);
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

// Mended to the new fact (build264, item 1): a card may also say where to look in the place of a line (`install_words`: Cursor Agent, and since the Antigravity pack its
// twelfth card, each with a line for a Unix shell only; Droid's card says it too), and then Windows shows no line. Claude Code now names its npm line, as Codex and OpenCode do.
#[test]
fn on_windows_a_card_shows_the_line_it_names_for_it_one_that_says_where_to_look_or_has_no_native_way_shows_none_and_every_other_card_is_as_it_was() {
    let names = |lines: &[InstallWay]| lines.iter().map(|way| (way.label, way.line)).collect::<Vec<_>>();
    for id in VendorId::ALL {
        let spec = id.spec();
        assert_eq!(names(install_for(spec, false)), names(spec.install), "{id:?}: another system has the card's lines");
        let on_windows = names(install_for(spec, true));
        match (spec.windows.install_with, spec.windows.install_words) {
            (Some(label), None) => {
                assert_eq!(on_windows.len(), 1, "{id:?}: a card names ONE line for Windows: {on_windows:?}");
                assert_eq!(on_windows[0].0, label, "{id:?}");
                assert!(names(spec.install).contains(&on_windows[0]), "{id:?}: the line is one the card holds, word for word");
            }
            (None, Some(_)) => assert!(on_windows.is_empty(), "{id:?}: a card that says where to look has no line for Windows, and none is made up: {on_windows:?}"),
            (None, None) => assert_eq!(on_windows, names(spec.install), "{id:?}: a card that names no line is as it was on Windows too"),
            (Some(_), Some(_)) => panic!("{id:?}: a card names a line for Windows or says where to look, not both"),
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
    // Words that say where to look stand in the place of a line, whatever else the slice says: nothing is shown beside them, and every other system has the lines.
    card.windows = OnWindows { install_with: Some("npm"), install_words: Some("Look there."), ..OnWindows::NATIVE };
    assert!(install_for(&card, true).is_empty(), "words in the place of a line, so no line");
    assert_eq!(card.windows.words(), Some("Look there."));
    assert_eq!(names(install_for(&card, false)), names(card.install), "and every other system has the card's lines");
}

/// On Windows no card shows a line that only a Unix shell runs (`... | bash`, `brew ...`): `curl` there is the PowerShell command that fetches a page, and Homebrew is not there. Cursor's card has one such
/// line and no other, and the line of its own installer for Windows could not be read, so none is made up for it: its card says where to look in the place of a line (`install_words`) and Windows
/// shows it no line. Antigravity's card is the same (`curl ... | bash` is its one line, and no page that was read has one for a PC). A card that gets such a line fails here.
#[test]
fn no_card_shows_a_line_on_windows_that_only_a_unix_shell_runs() {
    for id in VendorId::ALL {
        let lines = install_for(id.spec(), true);
        let unix_only = lines.iter().any(|way| way.line.contains("| bash") || way.line.contains("| sh") || way.line.starts_with("brew "));
        // Mended to the new fact (build264, item 1): Cursor's card was the one exception here, its line for a Unix shell being shown on Windows; it now says where to look in the place of that
        // line, so no card is an exception any more.
        assert!(!unix_only, "{id:?}: {lines:?}");
    }
}

// Mended to the new fact (build264, item 1): the card of Claude Code names its npm line for Windows, so the first screen offers Claude Code that line there and the first
// line of its card (`curl ... | bash`) on every other system; Codex's card has one line, npm, which every system is shown.
#[test]
fn the_first_screen_offers_codex_the_npm_line_of_its_card_on_windows_as_everywhere_and_claude_that_line_there_and_the_first_of_its_card_elsewhere() {
    let codex = crate::firstrun::install_line(Agent::Codex);
    let claude = crate::firstrun::install_line(Agent::Claude);
    let claude_card = VendorId::Claude.spec();
    let wanted = if cfg!(windows) { claude_card.install.iter().find(|way| way.label == "npm").map(|way| way.line) } else { Some(claude_card.install[0].line) };
    assert_eq!(claude, wanted, "an agent that names its line for Windows is offered that one there, and the first line of its card elsewhere");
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
        // Mended to the new fact (build264, item 1): every card of the nine has a way of its own, or none that a page says; Cursor Agent's card says where to look on
        // Windows (it has no line there), and the note of its row on the Agents page starts with those words there.
        let wanted = spec.windows.install_words.filter(|_| cfg!(windows));
        assert_eq!(super::windows::words_here(spec), wanted, "{}", spec.display_name);
        // Mended to the new fact (the Antigravity pack, item 4): the twelfth card says where to look on Windows too, its one line being the installer of a Unix shell and no page that was read
        // having one for a PC. A Mac reads `wanted` as none for every card, so this line is the one that a Windows build of the tests holds the cards to. Mended to the new fact (the card of
        // Droid, which says where to look on Windows since its own pack but was left out of this line, for a Mac never reads it): Droid is the third.
        // Mended to the new fact (the card of Devin CLI): its two lines are for a Unix shell too (`curl ... | bash`, `brew`), and no page that was read says how it is put on a PC, so its card says
        // where to look as Cursor Agent's does.
        // Mended to the new fact (the real look of 2026-11-21): Hermes Agent's card says where its installer for Windows is, in the place of its line (`curl ... | bash` refuses Windows), so it is the fifth.
        assert_eq!(
            wanted.is_some(),
            (id == VendorId::Cursor || id == VendorId::Droid || id == VendorId::Hermes || id == VendorId::Antigravity || id == VendorId::Devin) && cfg!(windows),
            "{}: only Cursor Agent, Droid, Hermes Agent, Antigravity and Devin say where to look",
            spec.display_name
        );
        if let Some(words) = wanted {
            assert!(entry.notes.starts_with(words), "{}: the note of its row on the Agents page: {:?}", spec.display_name, entry.notes);
        }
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
    let local = home.join("AppData").join("Local");
    assert_eq!(
        program_dirs_under(home, &local, &cards),
        vec![home.join(".local").join("bin"), local.join("cursor-agent")],
        "only Claude Code's page and the installer of Cursor Agent name a folder, in the order of the cards"
    );
    let twice = [VendorId::Claude.spec(), VendorId::Claude.spec()];
    assert_eq!(program_dirs_under(home, &local, &twice).len(), 1, "a folder is listed once");
}

/// An account whose `%LOCALAPPDATA%` is not under its profile (an administrator moved it, or the profile is on another drive): the folder that the installer of Cursor Agent makes is in the
/// folder that the variable names, and a folder that a card writes under the profile itself stays under the profile.
#[test]
fn a_folder_below_the_local_app_data_of_a_card_is_in_the_folder_that_the_account_has_for_it() {
    let (home, local) = if cfg!(windows) { (Path::new("C:\\Users\\Ann Lee"), Path::new("D:\\Local Data")) } else { (Path::new("/home/ann"), Path::new("/data/local")) };
    let cards = [VendorId::Claude.spec(), VendorId::Cursor.spec()];
    assert_eq!(program_dirs_under(home, local, &cards), vec![home.join(".local").join("bin"), local.join("cursor-agent")]);
    assert_eq!(program_dirs_under(home, local, &[VendorId::Cursor.spec()]), vec![local.join("cursor-agent")], "nothing of it is under the profile");
}

/// The installer of Cursor Agent puts `cursor-agent.cmd` and `cursor-agent.ps1` in `AppData\Local\cursor-agent` under the profile and that folder on the person's
/// PATH (seen on a real PC, 2026-11-14). A window that was open before the install has the PATH it began with and never sees the folder, as it never saw
/// `%APPDATA%\npm`, so the card names it. The list is the same on every system (a Unix reads it and never searches it: `agents::search_dirs` adds it on Windows).
#[test]
fn the_card_of_cursor_agent_names_the_folder_its_installer_makes_under_the_local_app_data() {
    let home = Path::new(if cfg!(windows) { "C:\\Users\\a" } else { "/home/a" });
    assert_eq!(program_dirs_under(home, &home.join("AppData").join("Local"), &[VendorId::Cursor.spec()]), vec![home.join("AppData").join("Local").join("cursor-agent")]);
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

#[test]
fn on_windows_claude_shows_the_npm_line_of_its_card_and_not_the_one_for_a_unix_shell() {
    let shown = |windows: bool| install_for(VendorId::Claude.spec(), windows).iter().map(|way| (way.label, way.line)).collect::<Vec<_>>();
    // `curl ... | bash` is a line for a Unix shell: PowerShell reads `curl` as another command and has no `bash`, so the first screen that showed it gave a person nothing that runs.
    assert_eq!(shown(true), [("npm", "npm install -g @anthropic-ai/claude-code")], "the one line of the card that Windows runs");
    // Every other system has both lines of the card, the first as it was.
    assert_eq!(shown(false).iter().map(|(label, _)| *label).collect::<Vec<_>>(), ["curl", "npm"]);
}
