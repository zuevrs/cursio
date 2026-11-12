//! How the browser of the agents stands on a computer (`standing_in`): which of the five answers it is, from what a person named, what
//! is installed and which system this is. Every place that talks about the browser asks this one function, so the tests give it
//! folders of their own and never look at the computer they run on.

use super::standing::{found_among, name_of, standing_in};
use super::{Found, Standing, WINDOWS_BROWSER_PORTED};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// A folder of this test's own, empty.
fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-browser-standing-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// An empty file (a program that is there), with the folders over it.
fn file(path: &Path) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "x").unwrap();
    path.to_path_buf()
}

/// The folders of a PATH, joined as the system joins them.
fn joined(folders: &[&Path]) -> OsString {
    std::env::join_paths(folders).unwrap()
}

/// What `standing_in` says for a computer that is neither a Mac nor Windows, whose PATH is `folders`, where nothing is named.
fn on_linux(folders: &[&Path]) -> Standing {
    standing_in(None, Some(Path::new("/nowhere")), Some(&joined(folders)), false, false)
}

fn ready(name: &str, path: &Path) -> Standing {
    Standing::Ready { name: name.to_string(), path: path.to_path_buf() }
}

#[test]
fn a_browser_on_the_path_is_ready_under_the_name_a_person_calls_it_and_the_first_name_that_is_looked_for_wins() {
    let dir = scratch("ready");
    let (bin, other) = (dir.join("bin"), dir.join("other"));
    std::fs::create_dir_all(&other).unwrap();
    let brave = file(&bin.join("brave-browser"));
    assert_eq!(on_linux(&[&other, &bin]), ready("Brave", &brave));
    let chromium = file(&other.join("chromium"));
    assert_eq!(on_linux(&[&other, &bin]), ready("Chromium", &chromium), "chromium is looked for before brave-browser, wherever the folder stands");
    let chrome = file(&bin.join("google-chrome-stable"));
    assert_eq!(on_linux(&[&other, &bin]), ready("Google Chrome", &chrome));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn no_browser_anywhere_is_not_found_and_a_folder_that_has_a_browser_name_is_not_a_browser() {
    let dir = scratch("none");
    let bin = dir.join("bin");
    std::fs::create_dir_all(bin.join("chromium")).unwrap();
    assert_eq!(on_linux(&[&bin]), Standing::NotFound);
    assert_eq!(on_linux(&[]), Standing::NotFound);
    assert_eq!(standing_in(None, None, None, false, false), Standing::NotFound, "no PATH and no home");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_browser_that_a_person_named_is_chosen_when_it_is_there_and_missing_when_it_is_not_and_nothing_else_is_looked_at() {
    let dir = scratch("named");
    let bin = dir.join("bin");
    let chrome = file(&bin.join("google-chrome"));
    let mine = file(&dir.join("mine/chrome"));
    let path = joined(&[&bin]);
    let named = |text: &Path| standing_in(Some(OsString::from(text)), Some(Path::new("/nowhere")), Some(&path), false, false);
    assert_eq!(named(&mine), Standing::Chosen { path: mine.clone() });
    // The one that is named is the one: a missing file is not given up for the Chrome that stands on the PATH.
    let gone = dir.join("mine/gone");
    assert_eq!(named(&gone), Standing::ChosenMissing { path: gone.clone() });
    // A folder is no program either.
    assert_eq!(named(&dir.join("mine")), Standing::ChosenMissing { path: dir.join("mine") });
    // An empty name is no name.
    let nothing = standing_in(Some(OsString::new()), Some(Path::new("/nowhere")), Some(&path), false, false);
    assert_eq!(nothing, ready("Google Chrome", &chrome));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn windows_says_not_on_this_system_yet_whatever_is_installed_or_named_until_the_port_turns_the_constant() {
    let dir = scratch("windows");
    let chrome = file(&dir.join("bin/google-chrome"));
    let path = joined(&[&dir.join("bin")]);
    let here = |named: Option<OsString>| standing_in(named, Some(Path::new("/nowhere")), Some(&path), false, true);
    if WINDOWS_BROWSER_PORTED {
        assert_eq!(here(None), ready("Google Chrome", &chrome));
    } else {
        assert_eq!(here(None), Standing::NotOnThisSystemYet);
        assert_eq!(here(Some(OsString::from(&chrome))), Standing::NotOnThisSystemYet, "a program that was named cannot be run there either");
        assert_eq!(here(Some(OsString::from("/missing"))), Standing::NotOnThisSystemYet);
    }
    // The other systems are never `NotOnThisSystemYet`.
    assert_eq!(on_linux(&[&dir.join("bin")]), ready("Google Chrome", &chrome));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn only_what_runs_is_a_program_to_run() {
    assert_eq!(ready("Chromium", Path::new("/usr/bin/chromium")).program(), Some(PathBuf::from("/usr/bin/chromium")));
    assert_eq!(Standing::Chosen { path: PathBuf::from("/mine/chrome") }.program(), Some(PathBuf::from("/mine/chrome")));
    for none in [Standing::NotFound, Standing::NotOnThisSystemYet, Standing::ChosenMissing { path: PathBuf::from("/mine/gone") }] {
        assert_eq!(none.program(), None, "{none:?}");
    }
}

#[test]
fn the_browsers_among_some_places_are_the_programs_that_are_there_one_for_each_name_in_the_order_they_are_run() {
    let dir = scratch("among");
    let (apps, home_apps, bin) = (dir.join("Applications"), dir.join("home/Applications"), dir.join("bin"));
    let app = |folder: &Path, name: &str| folder.join(format!("{name}.app/Contents/MacOS/{name}"));
    file(&app(&apps, "Brave Browser"));
    file(&app(&home_apps, "Google Chrome"));
    file(&app(&home_apps, "Brave Browser"));
    // A folder with the name of an app and no program in it is not a browser.
    std::fs::create_dir_all(apps.join("Arc.app/Contents/MacOS")).unwrap();
    file(&bin.join("chromium"));
    let places = [
        app(&apps, "Google Chrome"),
        app(&home_apps, "Google Chrome"),
        app(&apps, "Brave Browser"),
        app(&home_apps, "Brave Browser"),
        app(&apps, "Arc"),
        dir.join("nothing/chromium"),
        bin.join("chromium"),
    ];
    let found = found_among(places);
    let names: Vec<&str> = found.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Google Chrome", "Brave Browser", "Chromium"], "one for each name, in the order of the places");
    assert_eq!(found[0].path, app(&home_apps, "Google Chrome"), "the first place that has it");
    assert_eq!(found[1].path, app(&apps, "Brave Browser"));
    assert_eq!(found[2], Found { name: "Chromium".to_string(), path: bin.join("chromium") });
    assert!(found_among(Vec::new()).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn what_a_person_calls_a_browser_comes_from_its_program() {
    let at = |text: &str| PathBuf::from(text);
    assert_eq!(name_of(&at("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")), "Google Chrome");
    assert_eq!(name_of(&at("/Users/me/Applications/Brave Browser.app/Contents/MacOS/Brave Browser")), "Brave Browser");
    assert_eq!(name_of(&at("/usr/bin/google-chrome")), "Google Chrome", "the program of another system is told by what it is");
    assert_eq!(name_of(&at("/usr/bin/microsoft-edge")), "Microsoft Edge");
    assert_eq!(name_of(&at("/opt/mine/chrome-headless-shell")), "chrome-headless-shell", "an unknown program is told by its file");
    assert_eq!(name_of(&at("C:/Browsers/chrome.exe")), "chrome", "without the .exe");
}
