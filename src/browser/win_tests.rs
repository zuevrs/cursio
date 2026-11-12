//! The browser on Windows: where one is looked for (the order is a plain function, so every system holds it), and what the system itself says of it.

use super::*;
use crate::testkit::{spelled_as_unix, whole};

/// Where a Windows has its folders of programs, spelled as a whole path of the system that runs the test.
fn folders() -> Vec<PathBuf> {
    ["/pf", "/pf86", "/local"].iter().map(|folder| PathBuf::from(whole(folder))).collect()
}

/// What a list of places says, as a Unix writes them again, so that a list is read the same on every system.
fn unix(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|path| spelled_as_unix(&path.to_string_lossy())).collect()
}

#[test]
fn windows_looks_for_chrome_edge_brave_chromium_and_vivaldi_in_that_order_in_each_folder_then_on_the_path_then_in_the_registry() {
    let places = win::Places { folders: folders(), registered: vec![PathBuf::from(whole("/there/chrome.exe"))] };
    let path = std::env::join_paths([whole("/bin/a"), whole("/bin/b")]).expect("a list of two folders");
    let all = candidates_in(None, None, Some(&path), false, Some(&places));
    assert_eq!(
        unix(&all),
        [
            // Each program in the three folders (every user, a 32-bit program, the person) before the next program is looked for.
            "/pf/Google/Chrome/Application/chrome.exe",
            "/pf86/Google/Chrome/Application/chrome.exe",
            "/local/Google/Chrome/Application/chrome.exe",
            "/pf/Microsoft/Edge/Application/msedge.exe",
            "/pf86/Microsoft/Edge/Application/msedge.exe",
            "/local/Microsoft/Edge/Application/msedge.exe",
            "/pf/BraveSoftware/Brave-Browser/Application/brave.exe",
            "/pf86/BraveSoftware/Brave-Browser/Application/brave.exe",
            "/local/BraveSoftware/Brave-Browser/Application/brave.exe",
            "/pf/Chromium/Application/chrome.exe",
            "/pf86/Chromium/Application/chrome.exe",
            "/local/Chromium/Application/chrome.exe",
            "/pf/Vivaldi/Application/vivaldi.exe",
            "/pf86/Vivaldi/Application/vivaldi.exe",
            "/local/Vivaldi/Application/vivaldi.exe",
            // Then the names of the PATH, with the ending that a program of Windows has, in the same order.
            "/bin/a/chrome.exe",
            "/bin/b/chrome.exe",
            "/bin/a/msedge.exe",
            "/bin/b/msedge.exe",
            "/bin/a/brave.exe",
            "/bin/b/brave.exe",
            "/bin/a/chromium.exe",
            "/bin/b/chromium.exe",
            "/bin/a/vivaldi.exe",
            "/bin/b/vivaldi.exe",
            // Last, what the registry names.
            "/there/chrome.exe",
        ]
    );
}

#[test]
fn windows_looks_for_no_name_that_another_system_has_and_a_program_of_windows_is_never_named_without_its_ending() {
    let places = win::Places { folders: folders(), registered: Vec::new() };
    let path = std::env::join_paths([whole("/bin/a")]).expect("a list of one folder");
    let all = candidates_in(None, Some(Path::new(&whole("/home/me"))), Some(&path), false, Some(&places));
    assert!(!all.is_empty());
    for found in &all {
        let name = found.file_name().and_then(|name| name.to_str()).expect("a name");
        assert!(name.ends_with(".exe"), "{found:?}");
        assert!(!name.contains("google-chrome") && !name.contains("brave-browser") && !name.contains("microsoft-edge"), "{found:?}");
    }
    // Not a Mac's applications, and not what a tool downloaded into a home.
    assert!(all.iter().all(|found| !found.to_string_lossy().contains(".app")), "{all:?}");
}

#[test]
fn a_windows_that_names_no_folder_and_has_no_path_and_no_registry_entry_has_no_place_to_look() {
    assert!(candidates_in(None, None, None, false, Some(&win::Places::default())).is_empty());
    // A folder that the PATH names with no drive is no folder from the root: it is left out, as everywhere.
    let path = std::env::join_paths(["bin"]).expect("a list of one folder");
    assert!(candidates_in(None, None, Some(&path), false, Some(&win::Places::default())).is_empty());
}

#[test]
fn a_browser_that_was_named_is_the_only_one_on_windows_and_an_empty_name_is_no_name() {
    let places = win::Places { folders: folders(), registered: Vec::new() };
    let named = std::ffi::OsString::from(whole("/mine/msedge.exe"));
    assert_eq!(candidates_in(Some(named.clone()), None, None, false, Some(&places)), [PathBuf::from(named)]);
    let none = candidates_in(None, None, None, false, Some(&places));
    assert_eq!(none.len(), 5 * 3, "five programs in each of three folders");
    assert_eq!(candidates_in(Some(std::ffi::OsString::new()), None, None, false, Some(&places)), none);
}

#[test]
fn a_path_that_the_registry_says_is_taken_out_of_its_quotes_and_a_word_with_nothing_in_it_names_nothing() {
    let path = r"C:\Program Files\Google\Chrome\Application\chrome.exe";
    assert_eq!(win::registered_path(path), Some(PathBuf::from(path)));
    assert_eq!(win::registered_path(&format!("\"{path}\"")), Some(PathBuf::from(path)));
    assert_eq!(win::registered_path(&format!("  \"{path}\"  ")), Some(PathBuf::from(path)));
    for nothing in ["", "   ", "\"\"", "\" \""] {
        assert_eq!(win::registered_path(nothing), None, "{nothing:?}");
    }
}

#[cfg(windows)]
#[test]
fn the_registry_has_no_path_for_a_program_that_it_does_not_know_and_the_folders_are_the_ones_the_variables_name() {
    assert!(win::registered("no-browser-of-anyone-at-all.exe").is_empty());
    let here = win::Places::here();
    // Every Windows names its folder of programs, and each folder is there once.
    let program_files = PathBuf::from(std::env::var_os("ProgramFiles").expect("Windows names its folder of programs"));
    assert_eq!(here.folders.first(), Some(&program_files));
    for (at, folder) in here.folders.iter().enumerate() {
        assert!(!here.folders[..at].contains(folder), "{folder:?} twice");
    }
    for path in &here.registered {
        assert!(!path.as_os_str().is_empty());
    }
}
