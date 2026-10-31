//! The `config.toml` of another build: what each build of the last weeks said it reads (its own sample config with every example line
//! switched on, `fixtures/config_<commit>.toml`: the first commit of 2026-10-07 with its `[[rig]]`, the day `[[machine]]` got more, the
//! day of `[[schedule]]`, the day rigs were taken out) must be read by this one, and a config of a newer build costs what it costs and
//! says so in a line. The tabs do not depend on any of it: `state.json` is read on its own (`restore_state_tests.rs`).

use super::*;

const HISTORY: &[(&str, &str)] = &[
    ("6ef31307", include_str!("fixtures/config_6ef31307.toml")),
    ("cb27c947", include_str!("fixtures/config_cb27c947.toml")),
    ("53eae9e0", include_str!("fixtures/config_53eae9e0.toml")),
    ("8b049152", include_str!("fixtures/config_8b049152.toml")),
    ("fb333c45", include_str!("fixtures/config_fb333c45.toml")),
    ("930eb9b7", include_str!("fixtures/config_930eb9b7.toml")),
    ("89f50485", include_str!("fixtures/config_89f50485.toml")),
    ("db93963a", include_str!("fixtures/config_db93963a.toml")),
    ("a0ab3d85", include_str!("fixtures/config_a0ab3d85.toml")),
];

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-restore-config-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_sample_config_of_every_build_of_the_last_weeks_is_read_by_this_one() {
    let dir = folder("history");
    for (commit, text) in HISTORY {
        let config = Config::parse(text).unwrap_or_else(|error| panic!("{commit}: {}", Config::mistake_in(text, &error)));
        // Its computer is still there, and its `[[rig]]` tables are what they were: counted for `cursio doctor`, and nothing more.
        assert!(config.machines.iter().any(|machine| machine.name == "devbox"), "{commit}: the computer is gone");
        assert_eq!(config.legacy_rig_tables, text.matches("[[rig]]").count(), "{commit}");
        // A rule of the days of rigs (`rig = "review"`) cannot start anything now: it is left out and told by name, and the rest stay.
        let rigs = text.lines().filter(|line| line.starts_with("rig = ")).count();
        assert_eq!(config.schedules.problems.len(), rigs, "{commit}: {:?}", config.schedules.problems);
        assert!(
            config.schedules.problems.iter().all(|problem| problem.ends_with("this rule starts a rig, and rigs are gone: choose an agent or a command")),
            "{commit}: {:?}",
            config.schedules.problems
        );
        // The same through the file: no problem line, which is what a window shows at its top.
        let path = dir.join(format!("config-{commit}.toml"));
        std::fs::write(&path, text).unwrap();
        let (loaded, problem) = Config::load_from(&path);
        assert_eq!(problem, None, "{commit}");
        assert_eq!(loaded.machines.len(), config.machines.len(), "{commit}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_config_of_a_newer_build_with_keys_and_tables_that_this_one_has_not_is_read_with_what_it_knows() {
    let text = r#"
theme = "dark"
glass_tint = 0.4
future_switch = true

[font]
family = "Menlo"
ligature_set = "calt"

[a_table_of_a_newer_build]
x = 1

[[machine]]
name = "devbox"
host = "me@devbox.example.com"
jump = "bastion"
"#;
    let config = Config::parse(text).expect("keys that are not known are not a mistake");
    assert_eq!(config.font.family, "Menlo");
    assert_eq!(config.machines.len(), 1);
}

#[test]
fn a_word_of_a_newer_build_costs_that_key_and_not_the_file_and_that_is_said_in_one_line_with_the_place() {
    // Mended to the new fact (`fix150`, b460; it was "not mended, and by design", the whole file went to the defaults): a word that is not
    // one of the words of its key is left out and the person is told which line and which key. What the file held (the computers, the
    // agents, the rules that repeat) is used while the word waits to be mended.
    let dir = folder("newer-word");
    let path = dir.join("config.toml");
    std::fs::write(&path, "[[machine]]\nname = \"devbox\"\nhost = \"me@devbox.example.com\"\n\n[rail]\nside = \"top\"\n").unwrap();
    let (config, problem) = Config::load_from(&path);
    let problem = problem.expect("the file was said to be fine");
    assert!(problem.contains("line 6") && problem.contains("top") && problem.contains("rail.side"), "{problem}");
    assert!(!problem.contains('\n'), "{problem}");
    assert_eq!(config.machines.len(), 1, "the computer of the file is used");
    assert_eq!(config.rail.side, Config::default().rail.side, "the word that is not known has the default");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_schedule_with_a_key_of_a_newer_build_is_left_out_and_said_and_the_others_still_run() {
    let text = r#"
[[schedule]]
name = "nightly"
when = "daily 03:00"
command = "echo nightly"
retry = 3

[[schedule]]
name = "hourly"
when = "every 1h"
command = "echo hourly"
"#;
    let config = Config::parse(text).unwrap();
    assert_eq!(config.schedules.list.iter().map(|schedule| schedule.name.as_str()).collect::<Vec<_>>(), ["hourly"]);
    assert_eq!(config.schedules.problems.len(), 1);
    assert!(config.schedules.problems[0].starts_with("schedule \"nightly\": "), "{:?}", config.schedules.problems);
    assert!(config.schedules.problems[0].contains("retry"), "{:?}", config.schedules.problems);
}
