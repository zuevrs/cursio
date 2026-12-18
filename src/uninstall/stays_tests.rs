//! Tests only: the block `What stays` of `cursio uninstall`, from the one table `PLACES`: which rows are named, what a folder is measured as, and the line that takes it away. What
//! section 8 of `docs/INSTALL.md` says of each row, and that every place a home really has left over is a row, is `agent_files_tests::removal_leaves_tests`.
//!
//! The two tests that are given their home by `steps_tests::world` are for a Unix only, as that is (it says why there).

#[cfg(unix)]
use super::steps_tests::world;
use super::*;
use crate::testkit::scratch::Scratch;

/// The English ladder of `figures`, which is how the line that the command prints says a size.
fn english(bytes: u64) -> String {
    crate::figures::size_words_in_english(bytes)
}

fn write_bytes(path: &Path, count: usize) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![b'x'; count]).unwrap();
}

#[cfg(unix)]
fn stays(host: &Host) -> String {
    let mut out = Vec::new();
    say_what_stays(host, &mut out);
    String::from_utf8(out).unwrap()
}

#[test]
fn a_folder_is_the_bytes_of_its_files_with_links_not_followed_and_a_walk_that_stops_says_so() {
    let scratch = Scratch::new("uninstall-measure");
    let dir = scratch.create();
    write_bytes(&dir.join("a"), 100);
    write_bytes(&dir.join("deep").join("er").join("b"), 250);
    assert_eq!(measure(dir, 100), (350, true));
    // A link to a big folder counts as the link, not as the folder.
    #[cfg(unix)]
    {
        let big = Scratch::new("uninstall-measure-big");
        write_bytes(&big.create().join("huge"), 50_000);
        std::os::unix::fs::symlink(big.create(), dir.join("link")).unwrap();
        let (bytes, whole) = measure(dir, 100);
        assert!(whole && (350..2000).contains(&bytes), "{bytes}: the link was followed");
    }
    // Five entries and a walk that stops after two: a part, and not all of it, and the words say so.
    let stopped = Scratch::new("uninstall-measure-stop");
    let folder = stopped.create();
    for name in ["1", "2", "3", "4", "5"] {
        write_bytes(&folder.join(name), 10);
    }
    let (bytes, whole) = measure(folder, 2);
    assert!(!whole && bytes <= 20, "{bytes} {whole}");
    assert_eq!(size_said(measure(folder, MOST_ENTRIES), english), "50 B");
    // Mended to the new fact over this line: it pinned `more than 1.5 KB`; a folder that was not read to its end says `at least`, the words of Storage.
    assert_eq!(size_said((1500, false), english), "at least 1.5 KB");
    assert_eq!(size_said((1500, true), english), "1.5 KB");
    // A folder that is not there holds nothing.
    assert_eq!(measure(&folder.join("nothing"), 10), (0, true));
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_read_is_unknown_and_a_part_that_cannot_be_read_makes_it_at_least_what_was_seen() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new("uninstall-measure-shut");
    let dir = scratch.create();
    write_bytes(&dir.join("open").join("a"), 100);
    write_bytes(&dir.join("shut").join("b"), 4096);
    let shut = dir.join("shut");
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o000)).unwrap();
    // An account that is let into every folder (root) reads this one, and there is nothing to say of it here.
    let letting_in = std::fs::read_dir(&shut).is_ok();
    let part = measure(dir, 100);
    let none = measure(&shut, 100);
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o755)).unwrap();
    if letting_in {
        return;
    }
    assert_eq!(part, (100, false), "what was seen is counted and the rest is not said to be nothing");
    assert_eq!(size_said(part, english), "at least 100 B");
    assert_eq!(none, (0, false));
    assert_eq!(size_said(none, english), "unknown", "a folder that cannot be read is not a size of nothing");
    // The window says it in its own words, and a size that was read says the figure.
    assert_eq!(size_said_in_window((0, false), crate::figures::size_words), "unknown");
    assert_eq!(size_said_in_window((1500, false), crate::figures::size_words), "at least 1.5 KB");
    assert_eq!(size_said_in_window((1500, true), crate::figures::size_words), "1.5 KB");
}

#[cfg(unix)]
#[test]
fn what_stays_names_each_row_that_stays_with_the_size_of_each_folder_and_the_line_that_takes_it_away() {
    let (_scratch, host, _link) = world("uninstall-stays");
    write_bytes(&host.settings.join("config.toml"), 1500);
    write_bytes(&host.data.join("logs").join("server.log"), 2_000_000);
    write_bytes(&host.app.clone().unwrap().join("Contents").join("MacOS").join("data"), 123);
    let said = stays(&host);
    assert!(said.starts_with("\nWhat stays. This command touches none of it:\n"), "{said}");
    // A folder: its name, its size, and the line that removes it (the path whole, in quotes).
    assert!(said.contains(&format!("  Your settings and plugins: ~/.config/cursio (1.5 KB)\n      To take it away: rm -r '{}'\n", host.settings.display())), "{said}");
    let state = PLACES.iter().find(|row| row.key == "state").unwrap().what;
    // Mended to the new fact: a size is on the ladder that Storage reads it by, 1,024 apart, so 2,000,000 bytes are `1.9 MB` and no longer the `2.0 MB` of thousands.
    assert!(said.contains(&format!("  {state}: {} (1.9 MB)\n      To take it away: rm -r '{}'\n", host.data.display(), host.data.display())), "{said}");
    // The app is named with its size, and is not given a line that deletes it.
    assert!(said.contains("The app: ") && said.contains("Cursio.app"), "{said}");
    assert!(said.contains(&format!("      To take it away: {}\n", app_away())), "{said}");
    assert!(!said.contains(&format!("rm -r '{}'", host.app.clone().unwrap().display())), "the command offers a line that deletes the app:\n{said}");
    // What has no folder to measure is named with how to take it away by hand.
    for row in PLACES.iter().filter(|row| row.after == After::Stays && matches!(row.place, Place::Spread) && (!row.on_a_mac_only || cfg!(target_os = "macos"))) {
        assert!(said.contains(&format!("  {}\n      To take it away: {}\n", row.what, row.how)), "the row `{}` is not said:\n{said}", row.key);
    }
}

#[cfg(unix)]
#[test]
fn the_same_bytes_read_the_same_in_what_stays_as_in_storage() {
    // 2,000,000 bytes are `1.9 MB` on the ladder of Storage and `2.0 MB` on a ladder of thousands: the two readings of one folder must be one.
    let (_scratch, host, _link) = world("uninstall-stays-ladder");
    write_bytes(&host.data.join("logs").join("server.log"), 2_000_000);
    let state = PLACES.iter().find(|row| row.key == "state").unwrap().what;
    let sheet = super::stays(&host);
    let sized = sheet.iter().find(|place| place.what == state).and_then(|place| place.size.clone());
    assert_eq!(sized, Some(crate::figures::size_words(2_000_000_u64)), "the sheet of the window");
    assert_eq!(sized.as_deref(), Some("1.9 MB"));
    // Said in Russian, the sheet reads the same bytes as Storage does, in the language of the window.
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let sheet = super::stays(&host);
    let sized = sheet.iter().find(|place| place.what == state).and_then(|place| place.size.clone());
    assert_eq!(sized, Some(crate::figures::size_words(2_000_000_u64)), "the sheet of the window, in Russian");
    // The command prints English whatever the window speaks.
    assert!(stays(&host).contains(&format!("{state}: {} (1.9 MB)", host.data.display())));
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_not_there_is_not_listed_and_what_the_command_takes_away_is_not_said_to_stay() {
    let (_scratch, host, _link) = world("uninstall-stays-absent");
    let said = stays(&host);
    // `world` makes neither the settings, the folder of the pictures nor the link folder of the panes.
    assert!(!said.contains("Your settings and plugins"), "{said}");
    assert!(!said.contains("The link that Cursio's own panes use"), "{said}");
    assert!(!said.contains("Pictures from Point at the screen"), "{said}");
    // What the command takes away is not in the list of what stays.
    for row in PLACES.iter().filter(|row| row.after == After::Taken) {
        assert!(!said.contains(row.what), "`{}` is taken away and is said to stay:\n{said}", row.key);
    }
}

#[test]
fn the_line_that_takes_a_folder_away_quotes_a_name_with_a_quote_in_it() {
    #[cfg(unix)]
    assert_eq!(take_folder_away(Path::new("/Users/me/it's here/cursio")), "rm -r '/Users/me/it'\\''s here/cursio'");
    #[cfg(windows)]
    assert_eq!(take_folder_away(Path::new(r"C:\Users\me\it's\cursio")), r"Remove-Item -Recurse -Force -LiteralPath 'C:\Users\me\it''s\cursio'");
}

#[test]
fn the_line_of_a_windows_names_the_folder_as_a_literal_path_so_that_a_name_with_brackets_is_found_by_its_own_name() {
    let line = take_folder_away_in(true, Path::new(r"C:\Users\me\[old]\cursio"));
    assert_eq!(line, r"Remove-Item -Recurse -Force -LiteralPath 'C:\Users\me\[old]\cursio'", "`-Path` reads the brackets as a pattern");
    assert!(!line.contains(" -Path "), "{line}");
    assert_eq!(take_folder_away_in(false, Path::new("/Users/me/[old]/cursio")), "rm -r '/Users/me/[old]/cursio'");
}

#[test]
fn the_table_is_whole_each_row_says_what_it_is_and_what_stays_says_how_to_take_it_away() {
    let mut keys: Vec<&str> = PLACES.iter().map(|row| row.key).collect();
    keys.sort_unstable();
    let count = keys.len();
    keys.dedup();
    assert_eq!(keys.len(), count, "two rows have one key");
    for row in PLACES {
        assert!(!row.says.is_empty() && row.says.iter().all(|piece| !piece.is_empty()), "the row `{}` says nothing of itself in the page", row.key);
        assert!(!row.what.is_empty(), "{}", row.key);
        match (row.after, row.place) {
            (After::Stays, Place::Spread) => assert!(!row.how.is_empty(), "the row `{}` stays and says no way to take it away", row.key),
            (After::Stays, Place::Folder(_) | Place::App) => {}
            (After::Taken, place) => assert!(matches!(place, Place::Spread) && row.how.is_empty(), "a row that is taken is not measured and says no way of its own: `{}`", row.key),
        }
        for way in row.way_words {
            assert!(way.starts_with("cursio ") || way.starts_with("--") || way.starts_with("tccutil "), "`{way}` of `{}` is not a command or its flags", row.key);
        }
    }
    // The three folders of Cursio's own come first, and the app is the last line.
    assert_eq!(PLACES.iter().take(3).map(|row| row.key).collect::<Vec<_>>(), ["settings", "state", "panes"]);
    assert_eq!(PLACES.last().map(|row| row.key), Some("app"));
}

/// The line that takes the app away is the one of the system that runs the command. A copy that Windows Setup put in place has an uninstaller that takes away what Setup wrote besides the
/// folder, so a PC is not told to delete the folder alone (the entry of Apps, the Start menu, the menu of Explorer and the PATH would be left pointing at nothing); a copy from a zip has no
/// uninstaller, and the line says that its folder is deleted by hand.
#[test]
fn the_line_that_takes_the_app_away_is_the_one_of_the_system_that_runs_the_command() {
    let away = app_away();
    assert!(away.starts_with("quit Cursio with Quit and End All Panes and "), "{away}");
    if cfg!(target_os = "macos") {
        assert!(away.ends_with("drag it from Applications to the Trash by hand"), "{away}");
    } else if cfg!(windows) {
        assert!(away.contains("under Settings, Apps") && away.contains("uninstaller"), "a copy of Setup is taken out by its uninstaller: {away}");
        assert!(away.contains("unpacked from a zip") && away.ends_with("its folder is deleted by hand"), "a copy from a zip is its folder: {away}");
        assert!(!away.contains("delete the folder of the program by hand"), "the folder alone is not the advice for a copy of Setup: {away}");
    } else {
        assert!(away.ends_with("delete the folder of the program by hand"), "{away}");
    }
}
