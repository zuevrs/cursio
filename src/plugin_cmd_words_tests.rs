//! The words of `cursio plugin list`, `doctor`, `update` and `rollback` that tell the truth about the last build and about a plugin that was
//! copied from a folder (fix132 r3, F20, F21, F22), and the one spelling `catalog`. Each is a table with the rows that matter: the build
//! that failed, that timed out, that never ran, that went well, and no record; a plugin from a folder, from git, and from nowhere.

use super::*;
use std::path::{Path, PathBuf};

fn build(ok: bool, state: Option<&str>) -> BuildStatus {
    BuildStatus { ok, when: Some(1), message: Some("what the build said".into()), binary: None, seconds: Some(1.0), error: None, state: state.map(str::to_string) }
}

fn plugin(status: PluginStatus, last_build: Option<BuildStatus>) -> PluginSummary {
    PluginSummary { id: "demo".into(), status, last_build, ..Default::default() }
}

fn update(old: &str, new: &str, manifest: bool, program: bool) -> UpdateOutcome {
    UpdateOutcome { id: "demo".into(), old_rev: old.into(), new_rev: new.into(), manifest_changed: manifest, program_changed: program }
}

#[test]
fn list_says_build_failed_for_a_plugin_that_is_off_because_its_last_build_failed_and_for_no_other() {
    let failed = || Some(build(false, Some("failed")));
    let table: Vec<(&str, PluginSummary, &str)> = vec![
        ("off, the last build failed", plugin(PluginStatus::Off, failed()), "build failed"),
        ("off, the last build timed out", plugin(PluginStatus::Off, Some(build(false, Some("timeout")))), "build timed out"),
        ("off, an old record that has no state and says it did not go well", plugin(PluginStatus::Off, Some(build(false, None))), "build failed"),
        ("off, never built", plugin(PluginStatus::Off, Some(build(false, Some("not built")))), "off"),
        ("off, built", plugin(PluginStatus::Off, Some(build(true, Some("ok")))), "off"),
        ("off, nothing to build", plugin(PluginStatus::Off, None), "off"),
        ("running, an old record says failed", plugin(PluginStatus::Running, failed()), "running"),
        ("building", plugin(PluginStatus::Building, failed()), "building"),
        ("needs approval", plugin(PluginStatus::NeedsApproval, failed()), "needs approval"),
        ("failed, in its own words", plugin(PluginStatus::Failed("it stopped".into()), failed()), "failed: it stopped"),
        ("invalid, in its own words", plugin(PluginStatus::Invalid("no run line".into()), failed()), "invalid: no run line"),
        ("safe mode", plugin(PluginStatus::SafeMode, failed()), "safe mode"),
    ];
    for (what, p, words) in table {
        assert_eq!(status_words(&p), words, "{what}");
    }
}

#[test]
fn doctor_names_the_log_and_the_way_on_for_an_off_plugin_whose_last_build_failed_and_does_not_send_it_to_enable() {
    let data = Path::new("/scratch/cursio-data");
    let log = "/scratch/cursio-data/plugins/demo/build.log";
    let (ok, words) = diagnose_plugin_in(&plugin(PluginStatus::Off, Some(build(false, Some("failed")))), data);
    assert!(!ok, "a plugin that cannot be built is not well");
    assert_eq!(words, format!("the last build failed (see {log}): fix the source and run cursio plugin build demo"));
    assert!(!words.contains("enable"), "enable builds it again and fails again: {words}");

    let (ok, words) = diagnose_plugin_in(&plugin(PluginStatus::Off, Some(build(false, Some("timeout")))), data);
    assert!(!ok);
    assert_eq!(words, format!("the last build did not end in time (see {log}): run cursio plugin build demo again"));

    // What never failed keeps the old words, and enable is the way on.
    for (what, last) in [("never built", Some(build(false, Some("not built")))), ("built", Some(build(true, Some("ok")))), ("nothing to build", None)] {
        let (ok, words) = diagnose_plugin_in(&plugin(PluginStatus::Off, last), data);
        assert!(ok, "{what}");
        assert_eq!(words, "off (run `cursio plugin enable demo` to turn it on)", "{what}");
    }

    // A plugin that is not off says what it said before, whatever the old record is.
    let (ok, words) = diagnose_plugin_in(&plugin(PluginStatus::Running, Some(build(false, Some("failed")))), data);
    assert!(ok);
    assert_eq!(words, "running");
}

#[test]
fn the_doctors_words_come_from_the_record_and_start_no_build_and_write_nothing() {
    let nowhere = std::env::temp_dir().join(format!("cursio-doctor-words-{}-{}", std::process::id(), std::time::UNIX_EPOCH.elapsed().map_or(0, |gone| gone.as_nanos())));
    assert!(!nowhere.exists());
    let (_, words) = diagnose_plugin_in(&plugin(PluginStatus::Off, Some(build(false, Some("failed")))), &nowhere);
    assert!(words.starts_with("the last build failed (see "), "{words}");
    assert!(words.contains(&format!("{}", nowhere.join("plugins").join("demo").join("build.log").display())), "the log that `plugin build` writes: {words}");
    assert!(!nowhere.exists(), "the words are read from the record: nothing was built and nothing was made");
}

#[test]
fn update_of_a_folder_says_where_from_and_that_nothing_is_versioned_and_git_keeps_its_two_revisions() {
    let table: Vec<(&str, UpdateOutcome, &str)> = vec![
        ("a folder", update("folder", "folder", false, false), "demo: updated from the folder (nothing is versioned there)"),
        (
            "a folder that changed what an approval pins",
            update("folder", "folder", true, true),
            "demo: updated from the folder (nothing is versioned there) (plugin.toml and the program it runs changed; needs approval)",
        ),
        ("git", update("0123456789abcdef", "fedcba9876543210", false, false), "demo: updated 0123456 -> fedcba9"),
        (
            "git, the program changed",
            update("0123456789abcdef", "fedcba9876543210", false, true),
            "demo: updated 0123456 -> fedcba9 (the program it runs changed; needs approval)",
        ),
        ("git, nothing new upstream", update("0123456789abcdef", "0123456789abcdef", false, false), "demo: updated 0123456 -> 0123456"),
        ("a record that named no revision", update("", "fedcba9876543210", false, false), "demo: updated to fedcba9"),
    ];
    for (what, out, line) in table {
        assert_eq!(update_line(&out), line, "{what}");
        assert!(!update_line(&out).contains("folder -> folder"), "{what}");
    }
}

#[test]
fn rollback_of_a_folder_names_the_day_of_the_copy_and_git_names_the_revision() {
    // Noon in Greenwich: the day is the same on a computer anywhere from 12 hours behind to 11 ahead, and the test says the day as the
    // command does, from the same moment.
    let moment: u64 = 1_793_275_200_000;
    let day = crate::project::threads::day_of(std::time::UNIX_EPOCH + std::time::Duration::from_millis(moment));
    assert!(day.len() == 10 && day.starts_with("2026-10-"), "a date as 2026-10-29: {day}");
    let table: Vec<(&str, &str, Option<u64>, String)> = vec![
        ("a folder", "folder", Some(moment), format!("demo: rolled back to the copy of {day}")),
        ("a record with no revision", "", Some(moment), format!("demo: rolled back to the copy of {day}")),
        ("a folder whose copy has no moment", "folder", None, "demo: rolled back to the copy that was kept before the last update".to_string()),
        ("git", "0123456789abcdef", Some(moment), "demo: rolled back to 0123456".to_string()),
        ("git, short", "abc12", None, "demo: rolled back to abc12".to_string()),
    ];
    for (what, rev, copy_made, line) in table {
        assert_eq!(rollback_line("demo", rev, copy_made), line, "{what}");
        assert!(!rollback_line("demo", rev, copy_made).ends_with("to folder"), "{what}");
    }
}

#[test]
fn the_copy_that_a_rollback_brings_back_is_the_newest_snapshot_and_its_moment_is_the_name_of_its_folder() {
    let data: PathBuf = std::env::temp_dir().join(format!("cursio-snapshot-ms-{}-{}", std::process::id(), std::time::UNIX_EPOCH.elapsed().map_or(0, |gone| gone.as_nanos())));
    assert_eq!(crate::plugin_install::newest_snapshot_ms(&data, "demo"), None, "no snapshot, no moment");
    let base = crate::plugin_install::snapshots_dir_for(&data, "demo");
    for name in ["1793275100000", "1793275200000", "1793275000000"] {
        std::fs::create_dir_all(base.join(name)).unwrap();
    }
    // A file that is not a snapshot's folder is not one.
    std::fs::write(base.join("9999999999999"), b"not a folder").unwrap();
    assert_eq!(crate::plugin_install::newest_snapshot_ms(&data, "demo"), Some(1_793_275_200_000));
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn the_words_of_the_plugin_commands_and_the_docs_spell_it_catalog() {
    // The config key is `catalogs` and the code says catalog; the sentences said `catalogue` (F22). Only comments may explain the old
    // spelling, and the docs may not use it for this.
    let spoken = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .filter(|line| line.to_lowercase().contains("catalogue"))
            .map(str::to_string)
            .collect()
    };
    for (name, text) in [
        ("src/plugin_install.rs", include_str!("plugin_install.rs")),
        ("src/plugin_cmd.rs", include_str!("plugin_cmd.rs")),
        ("src/plugin_scaffold.rs", include_str!("plugin_scaffold.rs")),
        ("src/plugin_host.rs", include_str!("plugin_host.rs")),
    ] {
        assert_eq!(spoken(text), Vec::<String>::new(), "{name} says `catalogue` in a sentence");
    }
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs");
    for entry in std::fs::read_dir(&docs).unwrap().flatten().filter(|entry| entry.path().extension().is_some_and(|ext| ext == "md")) {
        let text = std::fs::read_to_string(entry.path()).unwrap();
        let found: Vec<String> = text.lines().filter(|line| line.to_lowercase().contains("catalogue")).map(str::to_string).collect();
        assert_eq!(found, Vec::<String>::new(), "{} says `catalogue`", entry.path().display());
    }
}
