//! The second pass of `night_restore_old_state`, for `config.toml`: the file as a Windows editor leaves it (the line ends of Windows, a
//! byte-order mark in front, UTF-16 where the `>` of PowerShell wrote it), with a word of a look that was taken out since the first pass
//! (`agent_icons = "tile"`) and a computer in it. The computers are what a saved layout names (`State::machines`): a config that is not
//! read leaves the layout with a computer that is not there.

use super::*;

const MARK: [u8; 3] = [0xEF, 0xBB, 0xBF];

const SAID: &str = "agent_icons = \"tile\"\n\n[[machine]]\nname = \"devbox\"\nhost = \"me@devbox.example.com\"\n";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-restore-config2-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `bytes` as the config file of a folder of its own, loaded as the window loads it.
fn load(name: &str, bytes: &[u8]) -> (Config, Option<String>) {
    let dir = folder(name);
    let path = dir.join("config.toml");
    std::fs::write(&path, bytes).unwrap();
    let loaded = Config::load_from(&path);
    let _ = std::fs::remove_dir_all(dir);
    loaded
}

fn read_as_said(what: &str, (config, problem): (Config, Option<String>)) {
    assert_eq!(problem, None, "{what}");
    assert_eq!(config.agent_icons, AgentIcons::Colour, "{what}: a word of an older look is read as the look that is nearest");
    let names: Vec<_> = config.machines.iter().map(|machine| machine.name.as_str()).collect();
    assert_eq!(names, ["devbox"], "{what}: the computer is gone");
}

#[test]
fn the_config_of_the_newest_commit_since_the_first_pass_is_read_key_by_key() {
    let (config, problem) = load("newest", include_str!("fixtures/config_73d0e275.toml").as_bytes());
    assert_eq!(problem, None, "a key of that day was left out");
    assert_eq!((config.check_updates, config.retry_failed_turns, config.search_threads_mb), (Some(true), Some(false), Some(64)));
    assert_eq!((config.secure_keyboard_entry, config.agents_name_tabs, config.tell_where), (true, true, false));
    // `brand` was a look of its own and is read as the nearest that is left.
    assert_eq!((config.tabs_side, config.agent_icons), (TabsSide::Right, AgentIcons::Colour));
    // The older `padding` is an optional key now (b3455): the file of that day says it, and it says 8.
    assert_eq!((config.terminal.scroll_speed, config.terminal.smooth_scroll, config.terminal.padding), (2.0, false, Some(8.0)));
    // `error_badge` was a switch of two words and is one of three now: a file that says `true` still says it.
    assert_eq!((config.notifications.banner_buttons, config.notifications.error_badge), (false, Some(true)));
    assert_eq!(config.machines.len(), 1);
}

#[test]
fn a_config_with_the_line_ends_of_windows_is_read_as_it_says() {
    read_as_said("lines that end as Windows ends them", load("crlf", SAID.replace('\n', "\r\n").as_bytes()));
}

#[test]
fn a_config_that_a_windows_editor_put_a_byte_order_mark_in_front_of_is_read_as_it_says() {
    read_as_said("with the mark", load("mark", &[&MARK[..], SAID.as_bytes()].concat()));
    read_as_said("with the mark and the line ends of Windows", load("mark-crlf", &[&MARK[..], SAID.replace('\n', "\r\n").as_bytes()].concat()));
}

#[test]
fn a_config_that_powershell_saved_with_its_own_arrow_is_told_and_the_defaults_are_used() {
    // `>` and `Out-File` of Windows PowerShell 5.1 write UTF-16: a mark of two bytes, and two bytes for each letter.
    let mut bytes = vec![0xFF, 0xFE];
    for unit in SAID.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    let (config, problem) = load("utf16", &bytes);
    let problem = problem.expect("a file that is not text is said, and not read as if it were empty");
    assert!(config.machines.is_empty(), "the defaults are used");
    if cfg!(windows) {
        assert!(problem.contains(crate::import::UTF16_WORDS), "{problem}");
    }
}
