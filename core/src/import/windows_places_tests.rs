//! Where a PC keeps the settings of the terminals that it has. Alacritty on Windows reads one file only, `%APPDATA%\alacritty\alacritty.toml` (the
//! roaming `AppData`, which is below the home as the system puts it), and not the `.config` folder of a Unix: an import that looks only at the
//! places of a Unix never finds the settings of an Alacritty that a PC has.

use super::*;

/// Where Alacritty of a PC keeps `name`.
fn roaming(home: &Path, name: &str) -> PathBuf {
    home.join("AppData").join("Roaming").join("alacritty").join(name)
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn found_alacritty(home: &Path) -> Option<PathBuf> {
    found_in(home, None).into_iter().find(|found| found.source == Source::Alacritty).map(|found| found.path)
}

#[test]
fn the_alacritty_of_a_pc_is_found_in_its_roaming_app_data_and_is_read_from_there() {
    let home = tests_folder("alacritty-roaming");
    assert_eq!(found_alacritty(&home), None, "no file is there yet");
    let file = roaming(&home, "alacritty.toml");
    put(&file, "[font]\nsize = 11\n");
    assert_eq!(found_alacritty(&home), Some(file.clone()));
    let imported = load(Source::Alacritty, &file, &home).expect("a file that is TOML is read");
    assert_eq!(imported.font_size, Some(11.0));
    // The file of YAML that Alacritty read there before it changed to TOML is found where it is the only one.
    let old_home = tests_folder("alacritty-roaming-yaml");
    let old = roaming(&old_home, "alacritty.yml");
    put(&old, "font:\n  size: 12\n");
    assert_eq!(found_alacritty(&old_home), Some(old));
}

#[test]
fn where_a_pc_has_a_file_in_its_roaming_app_data_and_one_in_a_dot_config_the_first_is_the_one_that_is_taken() {
    let home = tests_folder("alacritty-both");
    let (here, there) = (roaming(&home, "alacritty.toml"), home.join(".config").join("alacritty").join("alacritty.toml"));
    put(&there, "[font]\nsize = 9\n");
    assert_eq!(found_alacritty(&home), Some(there), "it is the one that there is");
    put(&here, "[font]\nsize = 11\n");
    assert_eq!(found_alacritty(&home), Some(here), "it is the one that Alacritty reads on Windows");
}

#[test]
fn the_places_that_a_unix_has_are_where_they_were_and_in_the_order_they_were() {
    let home = Path::new("/home/anna");
    let places = Source::Alacritty.places(home, Some(Path::new("/xdg")));
    let at = |path: PathBuf| places.iter().position(|place| *place == path).unwrap_or_else(|| panic!("{path:?} is not a place of Alacritty"));
    let (xdg, dot) = (Path::new("/xdg").join("alacritty").join("alacritty.toml"), home.join(".alacritty.toml"));
    assert!(at(xdg) < at(dot), "the folder of XDG comes before the dot file");
    let (old_xdg, old_dot) = (Path::new("/xdg").join("alacritty").join("alacritty.yml"), home.join(".alacritty.yml"));
    assert!(at(old_xdg) < at(old_dot), "and so do the old files");
    assert!(at(home.join(".alacritty.toml")) < at(Path::new("/xdg").join("alacritty").join("alacritty.yml")), "TOML is looked for before YAML");
}
