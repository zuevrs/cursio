//! How the browser of the agents stands on a computer (`standing_in`): which of the five answers it is, from what a person named, what
//! is installed and which system this is. Every place that talks about the browser asks this one function, so the tests give it
//! folders of their own and never look at the computer they run on.

use super::standing::{found_among, name_of, place_of, standing_in};
use super::{Found, Standing, WINDOWS_BROWSER_PORTED};
use std::ffi::{OsStr, OsString};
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

/// A place that `place_of` puts together from the parts of a path (an app is cut at its `.app`): the system joins the parts, so a Windows says them with `\`, the root too.
fn rebuilt(place: &str) -> String {
    if cfg!(windows) { place.replace('/', "\\") } else { place.to_string() }
}

/// What `standing_in` says for a computer that is neither a Mac nor Windows, whose PATH is `folders`, where nothing is named.
fn on_linux(folders: &[&Path]) -> Standing {
    standing_in(None, None, Some(Path::new("/nowhere")), Some(&joined(folders)), false, false)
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
    assert_eq!(standing_in(None, None, None, None, false, false), Standing::NotFound, "no PATH and no home");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_browser_that_a_person_named_is_chosen_when_it_is_there_and_missing_when_it_is_not_and_nothing_else_is_looked_at() {
    let dir = scratch("named");
    let bin = dir.join("bin");
    let chrome = file(&bin.join("google-chrome"));
    let mine = file(&dir.join("mine/chrome"));
    let path = joined(&[&bin]);
    let named = |text: &Path| standing_in(None, Some(OsString::from(text)), Some(Path::new("/nowhere")), Some(&path), false, false);
    assert_eq!(named(&mine), Standing::Chosen { path: mine.clone() });
    // The one that is named is the one: a missing file is not given up for the Chrome that stands on the PATH.
    let gone = dir.join("mine/gone");
    assert_eq!(named(&gone), Standing::ChosenMissing { path: gone.clone() });
    // A folder is no program either.
    assert_eq!(named(&dir.join("mine")), Standing::ChosenMissing { path: dir.join("mine") });
    // An empty name is no name.
    let nothing = standing_in(None, Some(OsString::new()), Some(Path::new("/nowhere")), Some(&path), false, false);
    assert_eq!(nothing, ready("Google Chrome", &chrome));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn windows_is_told_what_is_there_by_its_own_names_and_says_not_on_this_system_yet_only_while_the_port_is_off() {
    let dir = scratch("windows");
    let chrome = file(&dir.join("bin/google-chrome"));
    let exe = file(&dir.join("bin/chrome.exe"));
    let path = joined(&[&dir.join("bin")]);
    let here = |named: Option<OsString>| standing_in(None, named, Some(Path::new("/nowhere")), Some(&path), false, true);
    if WINDOWS_BROWSER_PORTED {
        // A Windows has its own names, with the ending: the program of another system that stands on its PATH is none of its browsers.
        assert_eq!(here(None), ready("Google Chrome", &exe));
        assert_eq!(here(Some(OsString::from(&exe))), Standing::Chosen { path: exe.clone() });
        assert_eq!(here(Some(OsString::from("/missing"))), Standing::ChosenMissing { path: PathBuf::from("/missing") });
        std::fs::remove_file(&exe).unwrap();
        assert_eq!(here(None), Standing::NotFound, "a Windows with only `google-chrome` on its PATH has no browser");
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
    // The port to Windows gave its programs their names (this said `chrome` for `chrome.exe` while nothing of Windows was looked at).
    assert_eq!(name_of(&at("C:/Browsers/chrome.exe")), "Google Chrome", "the program of Windows is told by what it is");
    assert_eq!(name_of(&at("C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe")), "Microsoft Edge");
    assert_eq!(name_of(&at("C:/Users/me/AppData/Local/BraveSoftware/Brave-Browser/Application/brave.exe")), "Brave");
    assert_eq!(name_of(&at("C:/Program Files/Chromium/Application/chromium.exe")), "Chromium");
    assert_eq!(name_of(&at("C:/Browsers/mybrowser.exe")), "mybrowser", "an unknown program is told by its file, without the .exe");
}

/// What `standing_in` says where the config's `browser_path` is `chosen` and `CURSIO_BROWSER` is `named`, on a computer with `bin` for a PATH.
fn chosen_and_named(chosen: Option<&str>, named: Option<&Path>, bin: &Path) -> Standing {
    standing_in(chosen, named.map(OsString::from), Some(Path::new("/nowhere")), Some(&joined(&[bin])), false, false)
}

#[test]
fn the_browser_chosen_in_the_config_comes_before_what_the_environment_names_and_before_anything_found() {
    let dir = scratch("chosen");
    let bin = dir.join("bin");
    let chrome = file(&bin.join("google-chrome"));
    let mine = file(&dir.join("mine/chrome"));
    let other = file(&dir.join("other/chromium"));
    let text = |path: &Path| path.to_str().unwrap().to_string();
    assert_eq!(chosen_and_named(Some(&text(&mine)), Some(&other), &bin), Standing::Chosen { path: mine.clone() }, "the config before CURSIO_BROWSER");
    let gone = dir.join("mine/gone");
    assert_eq!(
        chosen_and_named(Some(&text(&gone)), Some(&other), &bin),
        Standing::ChosenMissing { path: gone.clone() },
        "a choice that is missing is not given up for the named one or for the Chrome on the PATH"
    );
    assert_eq!(chosen_and_named(Some("  "), Some(&other), &bin), Standing::Chosen { path: other.clone() }, "blanks are no choice: what the environment names is");
    assert_eq!(chosen_and_named(Some(""), None, &bin), ready("Google Chrome", &chrome));
    assert_eq!(chosen_and_named(None, None, &bin), ready("Google Chrome", &chrome));
    // The blanks round a choice are not part of it.
    assert_eq!(chosen_and_named(Some(&format!("  {}  ", text(&mine))), None, &bin), Standing::Chosen { path: mine.clone() });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_choice_that_begins_with_the_home_sign_is_in_the_home() {
    let dir = scratch("tilde");
    let mine = file(&dir.join("browsers/chrome"));
    let path = joined(&[]);
    let said = |text: &str, home: Option<&Path>| standing_in(Some(text), None, home, Some(&path), false, false);
    assert_eq!(said("~/browsers/chrome", Some(&dir)), Standing::Chosen { path: mine });
    assert_eq!(said("~/browsers/gone", Some(&dir)), Standing::ChosenMissing { path: dir.join("browsers/gone") });
    // With no home the sign is only a character: the path is what it says.
    assert_eq!(said("~/browsers/chrome", None), Standing::ChosenMissing { path: PathBuf::from("~/browsers/chrome") });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn on_a_mac_an_app_that_was_chosen_is_run_by_the_program_inside_it() {
    let dir = scratch("app");
    let brave = dir.join("Brave Browser.app");
    let program = file(&brave.join("Contents/MacOS/Brave Browser"));
    let odd = dir.join("Odd Name.app");
    let odd_program = file(&odd.join("Contents/MacOS/odd-binary"));
    let empty = dir.join("Empty.app");
    std::fs::create_dir_all(empty.join("Contents/MacOS")).unwrap();
    let two = dir.join("Two.app");
    file(&two.join("Contents/MacOS/one"));
    file(&two.join("Contents/MacOS/another"));
    let said = |app: &Path, mac: bool| standing_in(app.to_str(), None, Some(Path::new("/nowhere")), Some(OsStr::new("")), mac, false);
    assert_eq!(said(&brave, true), Standing::Chosen { path: program });
    assert_eq!(said(&odd, true), Standing::Chosen { path: odd_program }, "the one program that is in it");
    assert_eq!(said(&empty, true), Standing::ChosenMissing { path: empty.clone() }, "an app with no program in it is not there");
    assert_eq!(said(&two, true), Standing::ChosenMissing { path: two.clone() }, "two programs and none of the app's name: nobody can tell which");
    assert_eq!(said(&brave, false), Standing::ChosenMissing { path: brave.clone() }, "a folder is a program nowhere but on a Mac");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn each_state_has_one_plain_sentence_that_names_the_browser_by_its_place() {
    let chrome = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
    let ready = Standing::Ready { name: "Google Chrome".to_string(), path: PathBuf::from(chrome) };
    assert_eq!(ready.sentence(), format!("Google Chrome is used: {}", rebuilt("/Applications/Google Chrome.app")));
    assert_eq!(Standing::NotFound.sentence(), "No Chromium browser was found on this computer");
    assert_eq!(Standing::NotOnThisSystemYet.sentence(), "The Browser is not on Windows yet: it comes in a later build");
    assert_eq!(Standing::Chosen { path: PathBuf::from("/opt/brave/brave") }.sentence(), "The browser you chose is used: /opt/brave/brave");
    assert_eq!(Standing::ChosenMissing { path: PathBuf::from("/gone/chrome") }.sentence(), "The browser you chose is not there: /gone/chrome");
    // The same words in every place: the card, the pane and what an agent is told say this one.
    assert_eq!(Standing::NotFound.to_string(), Standing::NotFound.sentence());
}

#[test]
fn a_place_is_the_app_on_a_mac_and_the_program_anywhere_else() {
    assert_eq!(place_of(Path::new("/Applications/Brave Browser.app/Contents/MacOS/Brave Browser")), rebuilt("/Applications/Brave Browser.app"));
    assert_eq!(place_of(Path::new("/Users/me/Applications/Chromium.app")), rebuilt("/Users/me/Applications/Chromium.app"));
    // A program that is in no app is said as it was given, with the `/` it has.
    assert_eq!(place_of(Path::new("/usr/bin/chromium")), "/usr/bin/chromium");
}

#[test]
fn only_a_state_with_something_to_do_asks_for_attention() {
    let at = |name: &str| PathBuf::from(format!("/x/{name}"));
    assert!(!Standing::Ready { name: "Chrome".to_string(), path: at("chrome") }.needs_attention());
    assert!(!Standing::Chosen { path: at("chrome") }.needs_attention());
    assert!(Standing::NotFound.needs_attention());
    assert!(Standing::NotOnThisSystemYet.needs_attention());
    assert!(Standing::ChosenMissing { path: at("chrome") }.needs_attention());
}

#[test]
fn what_an_agent_is_told_is_the_sentence_and_what_to_do_in_one_line_and_never_a_bare_refusal() {
    let ready = Standing::Ready { name: "Google Chrome".to_string(), path: PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome") };
    assert_eq!(ready.problem(), None, "where there is a browser nothing is wrong");
    assert_eq!(Standing::Chosen { path: PathBuf::from("/opt/brave/brave") }.problem(), None);
    let gone = Standing::ChosenMissing { path: PathBuf::from("/gone/chrome") };
    let told = [
        (Standing::NotFound, vec!["No Chromium browser was found on this computer", "Install Google Chrome", "Settings, Tools, Browser", "CURSIO_BROWSER=/path/to/it"]),
        (gone, vec!["The browser you chose is not there: /gone/chrome", "Choose another in Settings, Tools, Browser", "take the choice out"]),
        (Standing::NotOnThisSystemYet, vec!["The Browser is not on Windows yet: it comes in a later build"]),
    ];
    for (standing, words) in told {
        let said = standing.problem().expect("there is nothing to run, so there is something to say");
        assert!(!said.contains('\n'), "one line: {said:?}");
        assert!(said.starts_with(&standing.sentence()), "it begins with the sentence that the card and the panel say: {said:?}");
        for word in words {
            assert!(said.contains(word), "{word:?} in {said:?}");
        }
        assert!(!said.contains("not available"), "never a bare refusal: {said:?}");
    }
}
