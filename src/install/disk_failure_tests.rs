//! The engine that changes a person's OWN files (an agent's `settings.json`, its hooks, the `config.toml` of Cursio) against what a disk
//! and a folder do to it: a size limit that cuts the new file or the copy that is kept beside it, a piece that a crash left, a file of
//! 40 MB, a folder that is a file or a link to nowhere, a config with a key twice or a key of another type. The ask of each: what the
//! person has is whole afterwards (bytes compared) or is the new file whole and never half, nothing is left beside it, and the line that
//! tells the person says what happened in words and that nothing was changed. The limit is the child's (`kit::run_child`).

use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{Change, save_in};

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

const OLD: &str = "{\n  \"model\": \"opus\",\n  \"theirs\": [1, 2, 3]\n}\n";

#[cfg(unix)]
fn padded(letter: &str, bytes: usize) -> String {
    format!("{{\"padding\": \"{}\"}}\n", letter.repeat(bytes))
}

#[cfg(unix)]
#[test]
fn a_size_limit_that_cuts_the_new_file_leaves_the_settings_whole_and_says_nothing_was_changed() {
    if let Some(dir) = kit::child_folder() {
        let path = dir.join("settings.json");
        std::fs::write(&path, OLD).unwrap();
        kit::limit_files_to(16 * 1024);

        let big = padded("x", 64 * 1024);
        let error = rewrite(&path, |_| Ok(Some(big.clone()))).expect_err("the limit cuts the write");
        assert_eq!(error, format!("cannot write {}: file too large; nothing was changed", path.display()));
        assert!(std::fs::read_to_string(&path).unwrap() == OLD, "the settings are whole");
        assert_eq!(names_in(&dir), ["settings.json"], "no new file and no copy is left");

        // The same through the one that keeps the first copy only: and a change that fits is made after the failure.
        let error = rewrite_keeping_first(&path, |_| Ok(Some(big.clone()))).expect_err("the limit cuts the write");
        assert!(error.ends_with("file too large; nothing was changed"), "{error}");
        assert_eq!(names_in(&dir), ["settings.json"]);
        rewrite(&path, |_| Ok(Some("{\"model\": \"sonnet\"}\n".to_string()))).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"model\": \"sonnet\"}\n");
        assert_eq!(std::fs::read_to_string(backup_path(&path)).unwrap(), OLD, "and the copy is what the person had");
        return;
    }
    let dir = kit::folder("install-fsize-new");
    kit::run_child_to_pass("install::disk_failure_tests::a_size_limit_that_cuts_the_new_file_leaves_the_settings_whole_and_says_nothing_was_changed", &dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_copy_that_a_size_limit_cuts_stops_the_change_and_leaves_the_settings_and_the_folder_as_they_were() {
    if let Some(dir) = kit::child_folder() {
        let path = dir.join("settings.json");
        let old = padded("o", 40 * 1024);
        std::fs::write(&path, &old).unwrap();
        kit::limit_files_to(16 * 1024);

        // The new file is small and is made; the copy of the old one is bigger than the limit and is not: the change is not made.
        let error = rewrite(&path, |_| Ok(Some("{\"model\": \"sonnet\"}\n".to_string()))).expect_err("the limit cuts the copy");
        assert_eq!(error, format!("cannot write {}: file too large; nothing was changed", path.display()));
        assert!(std::fs::read_to_string(&path).unwrap() == old, "the settings are whole and are not the new file");
        assert_eq!(names_in(&dir), ["settings.json"], "neither the new file nor a piece of the copy is left");
        return;
    }
    let dir = kit::folder("install-fsize-copy");
    kit::run_child_to_pass("install::disk_failure_tests::a_copy_that_a_size_limit_cuts_stops_the_change_and_leaves_the_settings_and_the_folder_as_they_were", &dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_file_and_a_copy_that_a_crash_left_beside_the_settings_are_replaced_and_not_written_into() {
    let dir = kit::folder("install-crash");
    let path = dir.join("settings.json");
    std::fs::write(&path, OLD).unwrap();
    // The new file that a crash cut off (a piece of a process that is gone: no program has the number 3999999), and a copy of an earlier change.
    std::fs::write(dir.join("settings.json.3999999-1.part"), "{\"half\": ").unwrap();
    std::fs::write(backup_path(&path), "an older copy").unwrap();

    let wrote = rewrite(&path, |text| Ok(Some(text.unwrap().replace("opus", "sonnet")))).unwrap();
    assert!(matches!(wrote, Wrote::Changed { backup: Some(_) }), "{wrote:?}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), OLD.replace("opus", "sonnet"));
    assert_eq!(std::fs::read_to_string(backup_path(&path)).unwrap(), OLD, "the copy is what the person had, and the older one is gone");
    assert_eq!(names_in(&dir), ["settings.json", "settings.json.cursio-backup"], "the cut file was taken away by the first write of the file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_file_that_another_writer_is_making_beside_the_settings_is_not_taken_away_or_written_into() {
    let dir = kit::folder("install-other-writer");
    let path = dir.join("settings.json");
    std::fs::write(&path, OLD).unwrap();
    // A Cursio of an earlier build (and the writer of the MCP lists, until each of its writes had a name of its own) makes its new file at `settings.json.cursio-new`. One that is there is
    // half written by a writer that is at work now: a writer that goes on with no turn (its wait is over, or the folder cannot be locked)
    // must neither take it away nor put it in place, or the other one's change is lost and it says that it was written.
    let theirs = dir.join("settings.json.cursio-new");
    std::fs::write(&theirs, "{\"half\": ").unwrap();

    rewrite(&path, |text| Ok(Some(text.unwrap().replace("opus", "sonnet")))).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), OLD.replace("opus", "sonnet"));
    assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "{\"half\": ", "the other writer's new file is as it left it");
    assert_eq!(names_in(&dir), ["settings.json", "settings.json.cursio-backup", "settings.json.cursio-new"], "and this writer left no piece of its own");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_settings_file_of_forty_megabytes_is_changed_whole_in_a_bounded_time_and_never_half() {
    let dir = kit::folder("install-forty-megabytes");
    let path = dir.join("settings.json");
    let big = format!("{{\"model\": \"opus\", \"padding\": \"{}\"}}\n", "p".repeat(40 * 1024 * 1024));
    std::fs::write(&path, &big).unwrap();

    let started = std::time::Instant::now();
    let wrote = rewrite(&path, |text| crate::vendors::claude::claude_add(text).map(|done| done.map(|(text, _)| text)));
    let took = started.elapsed();
    eprintln!("a change of a settings file of {} MB took {took:?}", big.len() >> 20);
    assert!(took < crate::testkit::slack_for(std::time::Duration::from_secs(30)), "forty megabytes took {took:?}");
    // Either the hooks are in it and it is JSON, or it is refused in words and is the file it was: never half of either.
    match wrote {
        Ok(Wrote::Changed { .. }) => {
            let now: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).expect("what was written is JSON");
            assert!(now.get("hooks").is_some() && now["padding"].as_str().is_some_and(|text| text.len() == 40 * 1024 * 1024));
            assert!(std::fs::read_to_string(backup_path(&path)).unwrap() == big, "the copy is the file as it was");
        }
        Err(said) => {
            assert!(std::fs::read_to_string(&path).unwrap() == big, "refused, and whole: {said}");
        }
        Ok(Wrote::Nothing) => panic!("a file with no hooks in it had nothing to change"),
    }
    assert!(!names_in(&dir).iter().any(|name| name.ends_with(".cursio-new") || name.ends_with(".part")), "no new file is left");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_a_file_or_a_link_to_nowhere_is_told_as_that_and_nothing_is_made() {
    let dir = kit::folder("install-folders");
    // The agent's folder is a file.
    let afile = dir.join("agent-folder");
    std::fs::write(&afile, "this is a file").unwrap();
    let inside = afile.join("settings.json");
    let said = rewrite(&inside, |_| Ok(Some("{}\n".to_string()))).unwrap_err();
    assert_eq!(said, format!("cannot read {}: part of the path is not a folder", inside.display()));
    assert_eq!(std::fs::read_to_string(&afile).unwrap(), "this is a file");

    // The agent's folder is a link to a folder that is gone (a dotfiles repository that was taken away): nothing is made where it points.
    let nowhere = dir.join("dotfiles").join("agent");
    let link = dir.join("agent-link");
    crate::os_fs::symlink(&nowhere, &link).unwrap();
    let inside = link.join("settings.json");
    let said = rewrite(&inside, |_| Ok(Some("{}\n".to_string()))).unwrap_err();
    assert_eq!(said, format!("cannot write {}: it is not there; nothing was changed", inside.display()));
    assert!(!dir.join("dotfiles").exists(), "no folder was made where the link points");
    assert!(std::fs::read_link(&link).is_ok_and(|to| to == nowhere), "the link is as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_config_with_a_key_twice_or_a_key_of_another_type_is_refused_in_words_and_left_as_it_was() {
    let dir = kit::folder("install-config-shapes");
    let path = dir.join("config.toml");
    let change = || [Change::AddProgram("my-agent".to_string())];

    // A key twice: the line is named, and the file is not touched, not copied, not made again.
    let twice = "# mine\ntheme = \"dark\"\nfont_size = 14\ntheme = \"light\"\n";
    std::fs::write(&path, twice).unwrap();
    let said = save_in(&path, &change()).unwrap_err();
    assert!(said.contains("has a mistake at line 4"), "{said}");
    assert!(said.ends_with("it is left as it is"), "{said}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), twice);
    assert_eq!(names_in(&dir), ["config.toml"], "no copy and no new file");

    // A key of the wrong type: the key is named, and the file is as it was.
    let wrong = "# mine\nagent_programs = \"my-agent\"\ntheme = \"dark\"\n";
    std::fs::write(&path, wrong).unwrap();
    let said = save_in(&path, &change()).unwrap_err();
    assert!(said.contains("`agent_programs` is not a list"), "{said}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), wrong);
    assert_eq!(names_in(&dir), ["config.toml"]);

    // A file with nothing in it is a config with nothing set: the change is made, and the file has the change and the template's notes.
    std::fs::write(&path, "").unwrap();
    save_in(&path, &change()).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("agent_programs = [\"my-agent\"]"));
    let _ = std::fs::remove_dir_all(&dir);
}
