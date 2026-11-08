//! Each of the folders that a person's files are in is asked of `os_paths`, or of what it asks, and of no variable that a place reads on its own:
//! the folder of the settings, the one that Cursio keeps what it needs between runs in, its log, the folders where the agents keep their
//! sessions, and the folders of the agents' settings, where the hooks are put. A test for each, with the same words on every system, and where a
//! Windows account has no home named, the folder that Windows has for it.

use super::*;
use crate::sessions::Homes;

/// A folder that is whole on any system, with nothing in it: the temporary one, under a name of this test.
fn whole(name: &str) -> PathBuf {
    std::env::temp_dir().join(name)
}

#[test]
fn the_settings_are_config_toml_in_a_cursio_folder_of_the_folder_of_the_settings() {
    // A person's own word for it (`CURSIO_CONFIG`) wins, and is not what is looked at here.
    if std::env::var_os("CURSIO_CONFIG").is_some() {
        return;
    }
    let path = crate::config::config_path();
    assert_eq!(path, config_dir().join("cursio").join("config.toml"));
    #[cfg(windows)]
    {
        // Where Windows keeps the settings of a program that go with the account, and not a `.config` that only a Unix has.
        let roaming = windows_folder(std::env::var_os("APPDATA"), &home_dir(), "AppData/Roaming");
        assert!(path.starts_with(&roaming), "{path:?} is not in {roaming:?}");
    }
}

#[test]
fn what_cursio_keeps_between_runs_is_in_the_data_folder_and_the_server_is_found_by_the_name_the_system_gives_it() {
    let data = crate::config::data_dir();
    assert!(data.is_absolute(), "{data:?}");
    assert_eq!(runtime_dir(), data, "the server's file lives where Cursio's other files do");
    assert_eq!(crate::config::state_path(), data.join("state.json"));
    #[cfg(unix)]
    assert_eq!(crate::config::socket_path(), data.join("cursio.sock"));
    #[cfg(windows)]
    assert_eq!(crate::config::socket_path(), data.join("server.json"), "a file that holds the port and the key, where no address is a file");
}

#[test]
fn the_log_of_the_server_is_server_log_in_the_logs_folder_that_is_the_data_folder_but_on_windows() {
    let log = crate::config::log_path();
    // Windows keeps the logs in `logs` below the data folder (t7 of build183); a Mac and Linux keep them in the data folder, as they always did.
    let logs = if cfg!(windows) { crate::config::data_dir().join("logs") } else { crate::config::data_dir() };
    assert_eq!(log, logs.join("server.log"));
    assert!(log.is_absolute(), "{log:?}");
}

#[test]
fn the_folders_of_the_sessions_of_the_agents_are_in_the_home_unless_a_variable_names_a_whole_folder() {
    let (home, named) = (whole("os-paths-sessions-home"), whole("os-paths-sessions-named"));
    let claude = crate::vendors::claude::SPEC.default_home_rel;
    let homes = Homes::of(&home, None, None, None, None);
    for (found, below) in [
        (&homes.claude, claude),
        (&homes.codex, crate::vendors::codex::SPEC.default_home_rel),
        (&homes.omp, crate::vendors::omp::SPEC.default_home_rel),
        (&homes.pi, crate::vendors::pi::SPEC.default_home_rel),
    ] {
        assert_eq!(found, &home.join(below));
        assert!(found.is_absolute(), "{found:?}");
    }
    assert_eq!(Homes::of(&home, Some(named.clone()), None, None, None).claude, named, "a folder that a variable names, whole, is the one");
    assert_eq!(Homes::of(&home, Some(PathBuf::from("agents")), None, None, None).claude, home.join(claude), "a name that is not whole is no folder");
}

#[test]
fn the_folders_where_the_hooks_are_put_are_the_agents_own_in_the_home_unless_a_variable_moves_one() {
    use crate::install::agent_folder_in;
    let (home, moved) = (whole("os-paths-hooks-home"), whole("os-paths-hooks-moved"));
    assert_eq!(agent_folder_in(None, Some(home.clone()), ".claude"), home.join(".claude"));
    assert_eq!(agent_folder_in(Some(OsString::new()), Some(home.clone()), ".codex"), home.join(".codex"), "a variable that is empty names no folder");
    assert_eq!(agent_folder_in(Some(moved.clone().into_os_string()), Some(home.clone()), ".claude"), moved);
    // A folder is always the folder of some home: with none named it is the account's, and never a bare `.claude` in the folder that the
    // program was started in (the folder of the project that an agent was working in).
    let nowhere = agent_folder_in(None, crate::procinfo::home_from(None), ".claude");
    #[cfg(windows)]
    assert!(nowhere.is_absolute(), "{nowhere:?}");
    #[cfg(unix)]
    assert_eq!(nowhere, PathBuf::from(".claude"), "a Unix with no HOME is what it was");
}

#[test]
fn a_home_that_the_environment_does_not_name_is_the_folder_of_the_account_on_windows_and_none_on_a_unix() {
    use crate::procinfo::home_from;
    let named = whole("os-paths-named-home").into_os_string();
    assert_eq!(home_from(Some(named.clone())), Some(PathBuf::from(&named)));
    #[cfg(unix)]
    {
        assert_eq!(home_from(None), None);
        assert_eq!(home_from(Some(OsString::new())), Some(PathBuf::new()), "an empty HOME was a home that was named, as it always was");
    }
    #[cfg(windows)]
    for none in [None, Some(OsString::new())] {
        let home = home_from(none.clone()).expect("a Windows account has a home, if only one that nothing can be written in");
        assert!(home.is_absolute(), "{none:?}: {home:?}");
    }
}
