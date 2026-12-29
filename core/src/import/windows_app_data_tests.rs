//! A Windows account keeps its app data where `%APPDATA%` and `%LOCALAPPDATA%` say, which is below the home as the system puts it until a person or a company moves it (a redirected folder, a roaming
//! profile on a server). The settings of a terminal are looked for where the environment says, and below the home for what it does not name.

use super::*;

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn what_the_environment_does_not_name_or_names_as_nothing_is_below_the_home() {
    let home = Path::new("/home/anna");
    assert_eq!(AppData::named(home, None, None), AppData::below(home));
    assert_eq!(AppData::named(home, Some("".into()), Some("".into())), AppData::below(home), "a variable that is empty names nothing");
    let moved = AppData::named(home, Some("/redirected/Roaming".into()), None);
    assert_eq!(moved.roaming, Path::new("/redirected/Roaming"));
    assert_eq!(moved.local, home.join("AppData").join("Local"), "what is not named is where the system puts it");
}

#[test]
fn alacritty_is_looked_for_first_in_the_roaming_folder_that_the_environment_names() {
    let home = Path::new("/home/anna");
    let moved = AppData::named(home, Some("/redirected/Roaming".into()), None);
    let places = Source::Alacritty.places_with(home, None, &moved);
    assert_eq!(places[0], Path::new("/redirected/Roaming").join("alacritty").join("alacritty.toml"));
    assert!(places.contains(&Path::new("/redirected/Roaming").join("alacritty").join("alacritty.yml")), "and so is the file that Alacritty read before TOML");
    assert!(!places.iter().any(|place| place.starts_with(home.join("AppData"))), "no place is left below the home for a folder that was moved: {places:?}");
}

#[test]
fn windows_terminal_is_looked_for_in_the_local_folder_that_the_environment_names() {
    let home = Path::new("/home/anna");
    let moved = AppData::named(home, None, Some("/redirected/Local".into()));
    let places = Source::WindowsTerminal.places_with(home, None, &moved);
    assert_eq!(places.len(), 4, "the three packages and a copy that is not a package");
    assert!(places.iter().all(|place| place.starts_with("/redirected/Local")), "{places:?}");
}

#[test]
fn a_file_in_a_roaming_folder_that_was_moved_is_found_and_read_and_the_same_file_below_the_home_is_not_looked_for_then() {
    let home = tests_folder("alacritty-moved");
    let moved = home.join("somewhere").join("Roaming");
    let file = moved.join("alacritty").join("alacritty.toml");
    put(&file, "[font]\nsize = 13\n");
    let app_data = AppData::named(&home, Some(moved.clone().into_os_string()), None);
    let found = found_with(&home, None, &app_data);
    assert_eq!(found.iter().find(|found| found.source == Source::Alacritty).map(|found| found.path.clone()), Some(file.clone()));
    assert_eq!(load(Source::Alacritty, &file, &home).expect("a file that is TOML is read").font_size, Some(13.0));
    // Below the home there is none, so a look that kept to the home would find nothing.
    assert!(found_in(&home, None).iter().all(|found| found.source != Source::Alacritty));
}
