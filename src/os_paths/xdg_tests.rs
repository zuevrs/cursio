//! A freedesktop variable that is empty or names no whole folder is no answer, so that the settings of a person whose shell exports
//! `XDG_CONFIG_HOME=` are not looked for in the folder that the program happens to run in (the fault that OpenCode mended for an empty
//! `XDG_STATE_HOME`). The functions that take the environment as an argument are the ones asked, so that no test reads or sets a variable.

use super::*;

/// A folder that is whole on any system, with nothing in it: the temporary one, under a name of this test.
fn whole(name: &str) -> PathBuf {
    std::env::temp_dir().join(name)
}

#[test]
fn a_variable_that_is_not_set_is_empty_or_names_a_folder_that_is_not_whole_says_nothing() {
    assert_eq!(xdg_folder(None), None);
    assert_eq!(xdg_folder(Some(OsString::new())), None);
    assert_eq!(xdg_folder(Some(OsString::from("config"))), None);
    assert_eq!(xdg_folder(Some(OsString::from("./config"))), None);
}

#[test]
fn a_variable_that_names_a_whole_folder_is_that_folder() {
    let folder = whole("the-folder-of-the-settings");
    assert_eq!(xdg_folder(Some(folder.clone().into_os_string())), Some(folder));
}

#[test]
fn the_folder_of_the_settings_is_dot_config_in_the_home_where_the_variable_is_empty_or_not_whole() {
    let home = whole("home-of-a-person");
    for said in [None, Some(OsString::new()), Some(OsString::from("cfg"))] {
        assert_eq!(config_dir_in(said, &home), home.join(".config"));
    }
    let named = whole("the-folder-that-the-variable-names");
    assert_eq!(config_dir_in(Some(named.clone().into_os_string()), &home), named);
}

#[test]
fn what_cursio_keeps_on_a_unix_that_is_no_mac_is_below_dot_local_state_where_the_variable_is_empty_or_not_whole() {
    let home = whole("home-of-a-person");
    for said in [None, Some(OsString::new()), Some(OsString::from("state"))] {
        assert_eq!(data_dir_in(false, said, &home), home.join(".local").join("state").join("cursio"));
    }
    let named = whole("the-state-folder-that-the-variable-names");
    assert_eq!(data_dir_in(false, Some(named.clone().into_os_string()), &home), named.join("cursio"));
    // A Mac keeps it in Application Support, whatever the variable says.
    assert_eq!(data_dir_in(true, Some(OsString::new()), &home), home.join("Library").join("Application Support").join("Cursio"));
}
