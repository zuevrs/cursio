//! A home with an apostrophe, an ampersand, a space and Cyrillic letters in its name (a person's own name and the firm's): what Cursio keeps in it between runs, by the places that the
//! system gives it. The test runs itself again as a program of its own whose environment is the account of that home (`USERPROFILE`, `APPDATA`, `LOCALAPPDATA` and `CURSIO_HOME`, which are
//! the child's alone: a process has one environment for all its tests), and in it the settings are read from the folder of the account, the layout is kept and read back, the log is cut
//! to its tail, and the socket of the session server, which on Windows is a file with a port and a key in it, is made and found by that name.

use super::*;
use crate::testkit::odd::Odd;
use std::io::{Read, Write};
use std::process::Command;

/// Set for the program that runs `inside_the_home`: the home it is in.
const HOME_OF_THE_CHILD: &str = "CURSIO_ODD_HOME_OF_THE_CHILD";

#[test]
fn a_home_with_cyrillic_letters_an_apostrophe_an_ampersand_and_a_space_keeps_the_settings_the_layout_the_log_and_the_socket_where_it_says() {
    let odd = Odd::new("odd-home");
    let home = odd.home();
    let kept = home.join("AppData").join("Local").join("cursio");
    let ran = Command::new(std::env::current_exe().expect("the test program"))
        .args(["--exact", "config::odd_home_tests::inside_the_home", "--test-threads=1", "--nocapture"])
        .env(HOME_OF_THE_CHILD, &home)
        .env("USERPROFILE", &home)
        .env("APPDATA", home.join("AppData").join("Roaming"))
        .env("LOCALAPPDATA", home.join("AppData").join("Local"))
        .env("CURSIO_HOME", &kept)
        .env_remove("CURSIO_CONFIG")
        .output()
        .expect("the test program runs");
    let (said, told) = (String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
    assert!(ran.status.success() && said.contains("1 passed; 0 failed"), "in a home of {}:\n{said}\n{told}", home.display());
    // What the child made is in the home, and the home takes it away.
    let names: Vec<_> = std::fs::read_dir(&kept).map(|names| names.flatten().map(|entry| entry.file_name()).collect()).unwrap_or_default();
    assert!(kept.join("state.json").is_file() && kept.join("server.json").is_file(), "{names:?}");
}

/// What the program of the account does in the home it was given. It is no test where `HOME_OF_THE_CHILD` is not set.
#[test]
fn inside_the_home() {
    let Some(home) = std::env::var_os(HOME_OF_THE_CHILD).map(PathBuf::from) else { return };
    let (roaming, kept) = (home.join("AppData").join("Roaming"), home.join("AppData").join("Local").join("cursio"));
    assert_eq!(crate::os_paths::home_dir(), home);
    assert_eq!(crate::procinfo::home().as_deref(), Some(home.as_path()));
    assert_eq!(crate::sessions::Homes::of(&home, None, None, None, None).claude, home.join(".claude"), "an agent's folder is below the home that the account says");

    // The settings are in the roaming folder of the account, `cursio\config.toml`, and are read from there.
    assert_eq!(config_path(), roaming.join("cursio").join("config.toml"));
    assert_eq!(crate::os_paths::shown(&config_path()), r"%APPDATA%\cursio\config.toml", "told as the system names it, and not as the person's name is spelled");
    std::fs::create_dir_all(config_path().parent().unwrap()).unwrap();
    std::fs::write(config_path(), "language = \"ru\"\n").unwrap();
    let (loaded, problem) = Config::load();
    assert_eq!(problem, None);
    assert_eq!(loaded.language, Language::Ru);

    // What Cursio keeps between runs: the layout, written through the thread that writes it and read back.
    assert_eq!(data_dir(), kept);
    assert_eq!((state_path(), logs_dir(), socket_path()), (kept.join("state.json"), kept.join("logs"), kept.join("server.json")));
    let layout = State { font_size: Some(17.5), ..State::default() };
    layout.save_for(None).unwrap_or_else(|why| panic!("the layout is kept in {}: {why}", state_path().display()));
    assert_eq!(State::load().font_size, Some(17.5));
    let pieces = std::fs::read_dir(&kept).unwrap().flatten().filter(|entry| entry.file_name().to_string_lossy().contains(".part")).count();
    assert_eq!(pieces, 0, "no piece of the write is left");

    // The log: a file that grew past its most is cut to its tail, as one that is in an ordinary folder is.
    std::fs::create_dir_all(logs_dir()).unwrap();
    let lines: String = (0..60).map(|n| format!("line {n:02} of the server's log\n")).collect();
    std::fs::write(log_path(), &lines).unwrap();
    assert!(crate::log_tidy::tidy(&log_path(), 400, 200).unwrap_or_else(|why| panic!("the log is cut: {why}")), "a log of {} bytes is over 400", lines.len());
    let tail = std::fs::read_to_string(log_path()).unwrap();
    assert!(tail.len() <= 200 && tail.ends_with("line 59 of the server's log\n") && !tail.contains("line 00"), "{tail:?}");

    // The socket of the session server: a file at that name with the port and the key in it; a client that reads it connects.
    let listener = crate::os_socket::Listener::bind(socket_path()).unwrap_or_else(|why| panic!("the socket is made at {}: {why}", socket_path().display()));
    let served = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("a client that said the key");
        let mut word = [0_u8; 4];
        stream.read_exact(&mut word).unwrap();
        stream.write_all(&word).unwrap();
        word
    });
    let mut client = crate::os_socket::Stream::connect(socket_path()).unwrap_or_else(|why| panic!("the socket is found at {}: {why}", socket_path().display()));
    client.write_all(b"ping").unwrap();
    let mut back = [0_u8; 4];
    client.read_exact(&mut back).unwrap();
    assert_eq!((&back, &served.join().unwrap()), (b"ping", b"ping"));
}

/// A path that a person copies from Explorer into a setting: `C:\Users\Роман\...` in a string that TOML reads with escapes, where a backslash begins one. The whole file is then not TOML:
/// the person is told where (the line and the column) and what, and the defaults are used; the same path in a string with single quotes is read as it is written.
#[test]
fn a_path_with_single_backslashes_in_a_setting_is_told_by_its_line_and_a_literal_string_takes_it_whole() {
    let odd = Odd::new("config-backslash");
    let broken = odd.file(odd.path(), "broken.toml", "language = \"ru\"\n[font]\nfamily = \"C:\\Users\\Роман\\шрифт\"\n");
    let (config, said) = Config::load_from(&broken);
    println!("a path with single backslashes in a string: {said:?}");
    let said = said.expect("a file that is not TOML is told");
    assert!(said.contains("line 3") && !said.contains("os error"), "{said}");
    // Mended to the new fact (b2462): it was told in TOML's words (`too few unicode value digits`), and it says now that a backslash begins an escape there, and what to write.
    assert!(said.contains("line 3, column 13: a backslash begins an escape") && !said.contains("unicode"), "{said}");
    assert_eq!(config.language, Config::default().language, "nothing of a file that is not read is used");
    let literal = odd.file(odd.path(), "literal.toml", "language = \"ru\"\n[font]\nfamily = 'C:\\Users\\Роман\\шрифт'\n");
    let (config, said) = Config::load_from(&literal);
    assert_eq!(said, None);
    assert_eq!(config.language, Language::Ru);
}
