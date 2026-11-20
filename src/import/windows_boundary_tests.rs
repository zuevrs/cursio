//! What an import may read on Windows: a file below the home folder, whichever way the path to it is written there (`/` or `\`, `~`, and the letters of the
//! folders in another case, as Windows reads them all alike), and nothing that is not below it: another drive, a share, a path that has a root and no drive,
//! a drive and no root. Those are turned away from the letters of the path alone, before the system is asked about them (asking about a share is a call to
//! another computer).

use super::alacritty::read_import_noting;
use super::*;

const NORD: &str = "[colors.primary]\nbackground = '#2e3440'\n";

fn colour_file(name: &str) -> (PathBuf, PathBuf) {
    let home = tests_folder(name);
    let file = home.join(".config").join("alacritty").join("themes").join("nord.toml");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, NORD).unwrap();
    (home, file)
}

fn read(home: &Path, named: &str) -> Option<String> {
    read_import_noting(home, named, &|_| {})
}

#[cfg(windows)]
#[test]
fn a_file_below_the_home_folder_is_read_whichever_way_its_path_is_written() {
    let (home, file) = colour_file("windows-import-forms");
    let shown = file.to_string_lossy().into_owned();
    let rest = shown[home.to_string_lossy().len()..].to_string();
    assert!(rest.starts_with('\\'), "{rest}");
    for named in [
        shown.clone(),
        shown.replace('\\', "/"),
        format!("~{rest}"),
        format!("~{}", rest.replace('\\', "/")),
        format!("~{}", rest.to_uppercase()),
    ] {
        assert_eq!(read(&home, &named).as_deref(), Some(NORD), "{named}");
    }
}

#[cfg(windows)]
#[test]
fn a_file_below_the_home_folder_is_read_when_the_folders_are_written_in_other_letters_than_the_system_has_them() {
    let (home, file) = colour_file("windows-import-case");
    let shown = file.to_string_lossy().into_owned();
    for named in [shown.to_lowercase(), shown.to_lowercase().replace('\\', "/"), shown.to_uppercase(), shown.to_uppercase().replace('\\', "/")] {
        assert_eq!(read(&home, &named).as_deref(), Some(NORD), "{named}");
    }
}

#[cfg(windows)]
#[test]
fn what_is_not_below_the_home_folder_is_not_read_whichever_way_it_is_written() {
    let (home, _) = colour_file("windows-import-refused");
    let (_, outside) = colour_file("windows-import-outside");
    let outside = outside.to_string_lossy().into_owned();
    for named in [
        outside.clone(),
        outside.replace('\\', "/"),
        outside.to_lowercase(),
        format!("~/{outside}"),
        format!("~/{}", outside.replace('\\', "/")),
        r"\Windows\win.ini".to_string(),
        "C:win.ini".to_string(),
        r"..\nord.toml".to_string(),
        r"~\..\nord.toml".to_string(),
        "~/../nord.toml".to_string(),
        r".config\alacritty\themes\nord.toml".to_string(),
        r"\\cursio-test.invalid\share\nord.toml".to_string(),
        r"\\?\C:\Windows\win.ini".to_string(),
        "//cursio-test.invalid/share/nord.toml".to_string(),
    ] {
        assert_eq!(read(&home, &named), None, "{named}");
    }
}

/// A Unix reads the same file by the same ways it has: with `~`, and by the path whole.
#[cfg(not(windows))]
#[test]
fn on_a_unix_a_file_below_the_home_folder_is_read_by_its_path_or_by_a_tilde_and_one_outside_is_not() {
    let (home, file) = colour_file("unix-import-forms");
    let shown = file.to_string_lossy().into_owned();
    let rest = shown[home.to_string_lossy().len()..].to_string();
    for named in [shown.clone(), format!("~{rest}")] {
        assert_eq!(read(&home, &named).as_deref(), Some(NORD), "{named}");
    }
    let (_, outside) = colour_file("unix-import-outside");
    for named in [outside.to_string_lossy().into_owned(), format!("~/{}", outside.display()), "/etc/passwd".to_string(), "~/../nord.toml".to_string()] {
        assert_eq!(read(&home, &named), None, "{named}");
    }
    // A letter in another case is another file there.
    assert_eq!(read(&home, &shown.to_uppercase()), None);
}
