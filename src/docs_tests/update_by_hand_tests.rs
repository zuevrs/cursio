//! How to update Cursio by hand is written where a person looks for it (`fix293_update_by_hand`, his A679: he did not know how to update the app while the
//! repository is closed and Cursio offers nothing). With no page of releases to read there is no mark, no card and no download (`update_check.rs`), so section 7 of
//! `docs/INSTALL.md` has a part, `By hand`, with the steps for a Mac and for Windows (on Windows they are also what is left when the download of the card is refused: since
//! build238 the card of Windows fetches the zip and does the steps itself, and `update_in_window_tests.rs` holds what is said of that), and the `Read me first.txt`
//! that stands beside the app in the dmg and the one in the Windows zip say the same in a few lines. The headings of the page are held (other pages say
//! `section 7` and link `#7-update`), and each fact in the steps is held to the file that makes it true, so a changed key, file name or folder fails here and
//! says which text to mend. Only text is read: `keymap` is a window module, and these tests run headless too.

use super::{root, section};
use crate::win_install::{CURRENT, EXE, LAUNCHER, STUB};

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}"))
}

/// The part of section 7 that is for updating by hand, from its heading to the end of the section.
fn by_hand(install: &str) -> &str {
    let update = section(install, "7. Update");
    let at = update.find("\n### By hand\n").expect("section 7 of docs/INSTALL.md has no part `### By hand`");
    &update[at + 1..]
}

/// The line of a source file that starts with `start`, so that a key is read from the row that binds it and not from a word somewhere else in the file.
fn line_of(source: &str, file: &str, start: &str) -> String {
    source.lines().find(|line| line.trim_start().starts_with(start)).unwrap_or_else(|| panic!("{file} has no line that starts with `{start}`")).to_string()
}

/// Every `##` heading of the install page, in order. The other pages name a section by its number and link to it (`#4-the-first-screen`, `#6-what-leaves-your-mac`,
/// `#7-update`, `#8-remove`; `docs/check_links.sh` holds that the anchors are there), so a section that is added or moved changes what `section 7` means.
#[test]
fn the_install_page_keeps_its_sections_in_order_and_section_7_has_a_part_for_updating_by_hand() {
    let install = read("docs/INSTALL.md");
    let headings: Vec<&str> = install.lines().filter_map(|line| line.strip_prefix("## ")).collect();
    assert_eq!(
        headings,
        [
            "1. Download",
            "2. Install",
            "3. Open it the first time",
            "4. The first screen",
            "5. What it asks for, and when",
            "6. What leaves your Mac",
            "7. Update",
            "8. Remove",
            "Licences",
        ],
        "the `##` headings of docs/INSTALL.md changed: the numbers are named by the other pages (`section 7`, `#7-update`)"
    );
    let update = section(&install, "7. Update");
    assert_eq!(update.matches("\n### ").count(), 1, "section 7 has ONE part, `### By hand`");
    let part = by_hand(&install);
    let mac = part.find("\n**On a Mac**\n").expect("the part has no `**On a Mac**` block");
    let windows = part.find("\n**On Windows**\n").expect("the part has no `**On Windows**` block");
    assert!(mac < windows, "the Mac comes first, as everywhere on the page");
    // The page says in the paragraph above the part that there is one, for a person who read only that paragraph.
    let before = &update[..update.find("\n### By hand\n").unwrap()];
    assert!(before.contains("**By hand**"), "the paragraph of section 7 does not point to the part `By hand`");
}

/// The steps of a Mac: quit so that the server ends too, replace the app from the dmg, open it and allow it again. Each key and file is the one the app has.
#[test]
fn the_by_hand_steps_for_a_mac_are_the_ones_the_app_has() {
    let install = read("docs/INSTALL.md");
    let part = by_hand(&install);
    let (_, rest) = part.split_once("\n**On a Mac**\n").expect("no `**On a Mac**` block");
    let (mac, _) = rest.split_once("\n**On Windows**\n").expect("no `**On Windows**` block after the Mac's");
    let steps: Vec<&str> = mac.lines().filter(|line| line.starts_with(|ch: char| ch.is_ascii_digit())).collect();
    assert_eq!(steps.len(), 4, "the Mac's steps are four: check, quit, replace, open: {steps:?}");
    assert!(steps[1].contains("Quit and End All Panes") && steps[1].contains("(⌥⌘Q)") && steps[1].contains("(⌘Q)"), "step 2 says which quit ends the server: {}", steps[1]);
    // The old app ends the old server, BEFORE the replacement: once the new version runs, an older server of another version refuses its `--kill-server` too
    // (`server.rs`: the refusal of a Hello of another `wire::VERSION`, and `ask_at` takes it for an error).
    assert!(
        steps[1].contains("/Applications/Cursio.app/Contents/MacOS/cursio --kill-server") && steps[1].contains("before step 3") && steps[1].contains("with the old app"),
        "step 2 says how to end an old server that a ⌘Q left, and that the old app does it before the replacement: {}",
        steps[1]
    );
    assert!(steps[2].contains("Applications") && steps[2].contains("**Replace**"), "step 3 is the drag onto Applications and Replace: {}", steps[2]);
    assert!(steps[3].contains("Open Anyway") && steps[3].contains("section 3"), "step 4 sends to the first-time steps of section 3: {}", steps[3]);
    assert!(mac.contains("~/.config/cursio") && mac.contains("~/Library/Application Support/Cursio"), "the Mac's folders of settings and of what Cursio keeps");

    // The menu item, the two keys and the verb are the app's own.
    let menu = read("src/app.rs");
    // The words of the menu stand behind the language layer, so the item is `tr!("...")` in the code; its words and its action are the same as they were.
    assert!(menu.contains("MenuItem::action(tr!(\"Quit and End All Panes\"), QuitAndEndSessions)"), "src/app.rs has no menu item `Quit and End All Panes`");
    let table = read("src/keymap/table.rs");
    assert!(line_of(&table, "src/keymap/table.rs", "row(\"quit-and-end-sessions\"").contains("\"alt-cmd-q\""), "Quit and End All Panes is no longer ⌥⌘Q");
    assert!(line_of(&table, "src/keymap/table.rs", "row(\"quit\"").contains("\"cmd-q\""), "Quit Cursio is no longer ⌘Q");
    assert!(crate::help().contains("--kill-server"), "`cursio --kill-server` is not in the help of the program");
    // The Mac folders are the ones section 8 names for the same two things.
    let remove = section(&install, "8. Remove");
    assert!(remove.contains("~/.config/cursio") && remove.contains("~/Library/Application Support/Cursio"), "section 8 names other folders than the by-hand part");
}

/// The steps of Windows: close so that the server ends too, unpack the zip over the old folder, start `cursio-launch.exe` (what a double-click starts; `cursio.cmd` does
/// the same in a terminal), delete the old folder of a version. The zip holds what the part says it holds, and the keys and folders are the app's own.
#[test]
fn the_by_hand_steps_for_windows_are_the_ones_the_zip_and_the_app_have() {
    let install = read("docs/INSTALL.md");
    let part = by_hand(&install);
    let (_, windows) = part.split_once("\n**On Windows**\n").expect("no `**On Windows**` block");
    let steps: Vec<&str> = windows.lines().filter(|line| line.starts_with(|ch: char| ch.is_ascii_digit())).collect();
    assert_eq!(steps.len(), 5, "the steps for Windows are five: check, close, unpack, start, delete the old folder: {steps:?}");
    assert!(steps[1].contains("Alt+Shift+Q") && steps[1].contains("Ctrl+Shift+Q") && steps[1].contains(&format!("`{LAUNCHER} --kill-server`")), "step 2: {}", steps[1]);
    assert!(steps[2].contains("same folder as the old one") && steps[2].contains("say yes"), "step 3 unpacks over the old folder: {}", steps[2]);
    assert!(
        steps[3].contains("SmartScreen") && steps[3].contains(&format!("`{STUB}`")) && steps[3].contains(&format!("`{LAUNCHER}`")) && steps[3].contains(&format!("`{CURRENT}`")),
        "step 4: {}",
        steps[3]
    );
    assert!(steps[4].contains("delete the folder of the old one"), "step 5: {}", steps[4]);
    // What the zip holds is what `package.ps1` writes at its root and in the folder of the version.
    let script = read("release/windows/package.ps1");
    for name in [LAUNCHER, STUB, "Read me first.txt", CURRENT] {
        assert!(script.contains(&format!("(Join-Path $Stage '{name}')")), "package.ps1 puts no `{name}` at the root of the zip");
        assert!(steps[2].contains(&format!("`{name}`")), "step 3 does not name `{name}`, which the zip holds");
    }
    assert!(steps[2].contains(&format!("`{EXE}`")), "step 3 does not say that the folder of the version holds `{EXE}`");
    for name in ["LICENSE-APACHE", "LICENSE-MIT", "NOTICES.md"] {
        assert!(script.contains(name), "package.ps1 does not write {name} into the folder of the version");
    }
    // The keys of Windows, and the folders that are not in the program's folder (`os_paths`'s own test holds both spellings).
    let keys = read("src/keymap/windows.rs");
    assert!(line_of(&keys, "src/keymap/windows.rs", "keys(\"quit-and-end-sessions\"").contains("\"alt-shift-q\""), "Quit and end all panes is no longer Alt+Shift+Q");
    assert!(line_of(&keys, "src/keymap/windows.rs", "keys(\"quit\"").contains("\"ctrl-shift-q\""), "Quit is no longer Ctrl+Shift+Q");
    assert!(windows.contains(r"%APPDATA%\cursio\config.toml") && windows.contains(r"%LOCALAPPDATA%\cursio"), "the settings and the data folder of Windows");
    assert!(read("src/os_paths.rs").contains(r"%APPDATA%\cursio\config.toml") && read("src/os_paths.rs").contains(r"%LOCALAPPDATA%\cursio"), "os_paths no longer spells the two folders so");
}

/// The two `Read me first.txt` files say the same in a few lines: that the app is updated by hand (Cursio never replaces itself), that the new one REPLACEs the old,
/// and what ends the server. The Windows one is plain ASCII with the names of the files in it (`win_image_tests` holds that it is ASCII and is copied with CRLF).
#[test]
fn the_two_read_me_texts_say_how_to_update_and_to_replace() {
    let mac = read("release/Read me first.txt");
    let windows = read("release/windows/Read me first.txt");
    for (name, text) in [("release/Read me first.txt", &mac), ("release/windows/Read me first.txt", &windows)] {
        let lower = text.to_lowercase();
        assert!(lower.contains("update"), "{name} does not say how to update");
        assert!(lower.contains("replace"), "{name} does not say that the new one replaces the old");
        assert!(lower.contains("server"), "{name} does not say that the quit must end the session server");
        assert!(lower.contains("settings"), "{name} does not say that the settings stay");
    }
    assert!(mac.contains("Option-Command-Q") && mac.contains("Quit and End All Panes") && mac.contains("Command-Q"), "the Mac's read-me names the two quits and their keys");
    // Mended to the new fact: the image has one icon and no Applications to drag onto, so the read-me ends in opening the new image, which replaces the old copy in Applications.
    assert!(mac.contains("Double-click Cursio in the new disk image") && mac.contains("replaces the old one in") && mac.contains("Applications"), "the Mac's read-me ends in opening the new disk image, which replaces the old copy in Applications");
    assert!(mac.contains("INSTALL.md") && mac.contains("By hand"), "the Mac's read-me points to the part of INSTALL.md");
    assert!(windows.contains("Alt+Shift+Q") && windows.contains(&format!("{LAUNCHER} --kill-server")), "the Windows read-me names the key and the command");
    for name in [LAUNCHER, STUB, CURRENT] {
        assert!(windows.contains(name), "the Windows read-me does not name {name}");
    }
    assert!(windows.contains(r"%APPDATA%\cursio\config.toml") && windows.contains(r"%LOCALAPPDATA%\cursio"), "the Windows read-me names the folders that stay");
    assert!(windows.is_ascii(), "the Windows read-me is plain ASCII (a PC reads it in a code page of its own)");
}
