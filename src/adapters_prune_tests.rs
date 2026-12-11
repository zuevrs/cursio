//! The old versions of the adapters (`adapters_prune.rs`): which of the folders of a home nothing wants, and that a program running from one keeps it. Each test has a home of its own under the
//! temporary folder; no adapter is installed and no real agent is started (the one program that runs is a `sh` that sleeps).

#[cfg(feature = "gui")]
use crate::storage::old_adapter_bytes;
use super::prune::{old_folders, rank};
use super::*;
use crate::testkit::scratch::Scratch;

/// A folder of an adapter in `home` with a file in it, as a package leaves one.
fn made(home: &Path, name: &str) {
    let path = home.join(name).join("node_modules");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("index.js"), vec![7u8; 4096]).unwrap();
}

/// The names of the folders that `old_folders` gives, sorted.
fn old_names(home: &Path, used: &[&str]) -> Vec<String> {
    let used = used.iter().map(|name| name.to_string()).collect();
    old_folders(home, &used).iter().map(|path| path.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

#[test]
fn versions_are_ranked_by_their_numbers_and_a_release_comes_after_its_pre_release() {
    assert!(rank("0.99.0") < rank("0.102.0"), "numbers, not letters: 99 is before 102");
    assert!(rank("2.6.0") < rank("2.12.1") && rank("2.12.1") < rank("2.13.0"));
    assert!(rank("1.0.0-beta.2") < rank("1.0.0"), "the release is after its pre-release");
    assert!(rank("1.0") < rank("1.0.1"), "a shorter version is before a longer one that starts the same");
}

#[cfg(unix)]
#[test]
fn a_word_of_a_command_line_names_the_folder_of_the_adapters_it_is_in_and_no_other() {
    use super::prune::folder_in;
    let prefixes = vec!["/h/adapters/".to_string(), "/private/h/adapters/".to_string()];
    assert_eq!(folder_in("/h/adapters/claude-0.9.0/node_modules/x/index.js", &prefixes).as_deref(), Some("claude-0.9.0"));
    assert_eq!(folder_in("--require=/h/adapters/codex-2.1.0/hook.js", &prefixes).as_deref(), Some("codex-2.1.0"));
    assert_eq!(folder_in("/private/h/adapters/pi-0.0.3", &prefixes).as_deref(), Some("pi-0.0.3"), "the path as the system has it");
    assert_eq!(folder_in("/h/adapters-elsewhere/claude-0.9.0/x.js", &prefixes), None, "another folder that starts with the same letters");
    assert_eq!(folder_in("/h/adapters/", &prefixes), None, "no folder named");
    assert_eq!(folder_in("node", &prefixes), None);
}

#[test]
fn of_each_adapter_the_version_that_starts_the_one_on_trial_and_the_newest_stay_and_the_others_are_old() {
    let scratch = Scratch::new("adapters-old-folders");
    let home = scratch.create().to_path_buf();
    // Claude Code: four versions that a chain of copies left, the newest is the one that starts.
    for name in ["claude-7.99.0", "claude-7.102.0", "claude-7.113.0", "claude-7.115.1"] {
        made(&home, name);
    }
    write_pointer(&home, "claude", "current", "claude-7.115.1").unwrap();
    // Codex: the one that starts is not the newest, the newest is on trial, and numbers decide which is newest (7.13 is after 7.6).
    for name in ["codex-7.3.0", "codex-7.6.0", "codex-7.12.1", "codex-7.13.0"] {
        made(&home, name);
    }
    write_pointer(&home, "codex", "current", "codex-7.6.0").unwrap();
    write_pointer(&home, "codex", "next", "codex-7.13.0").unwrap();
    // pi: nothing is said by a pointer, so the newest alone stays.
    for name in ["pi-7.0.34", "pi-7.0.35"] {
        made(&home, name);
    }
    // What is no adapter's is never named, and neither is a file that looks like a version.
    made(&home, "elsewhere-1.0.0");
    made(&home, "notes");
    fs::write(home.join("claude-7.1.0"), b"a file").unwrap();

    assert_eq!(
        old_names(&home, &[]),
        ["claude-7.102.0", "claude-7.113.0", "claude-7.99.0", "codex-7.12.1", "codex-7.3.0", "pi-7.0.34"],
        "every version but the one that starts, the one on trial and the newest"
    );
}

#[test]
fn a_version_that_a_program_runs_from_is_not_old_and_this_cursios_own_pin_is_not_either() {
    let scratch = Scratch::new("adapters-old-in-use");
    let home = scratch.create().to_path_buf();
    for name in ["claude-7.99.0", "claude-7.113.0", "claude-7.115.1"] {
        made(&home, name);
    }
    write_pointer(&home, "claude", "current", "claude-7.115.1").unwrap();
    assert_eq!(old_names(&home, &[]), ["claude-7.113.0", "claude-7.99.0"]);
    assert_eq!(old_names(&home, &["claude-7.99.0"]), ["claude-7.113.0"], "a session that still runs from it keeps it");
    assert_eq!(old_names(&home, &["claude-7.99.0", "claude-7.113.0"]), Vec::<String>::new());
    // The version that this Cursio pins is the one it puts in place next: it stays whatever the pointers say, though it is older than the newest.
    let claude = known().into_iter().find(|adapter| adapter.name == "claude").expect("the card of Claude Code runs through a package");
    if let Some(pin) = claude.pin.as_deref() {
        made(&home, &format!("claude-{pin}"));
        assert!(!old_names(&home, &[]).contains(&format!("claude-{pin}")), "the pinned version is wanted");
    }
}

#[test]
fn a_home_with_one_version_of_each_has_nothing_old_and_a_home_that_is_not_there_has_nothing() {
    let scratch = Scratch::new("adapters-old-none");
    let home = scratch.create().to_path_buf();
    made(&home, "claude-7.115.1");
    made(&home, "codex-7.13.0");
    assert!(old_names(&home, &[]).is_empty());
    assert!(old_names(&home.join("not-here"), &[]).is_empty());
    assert_eq!(remove_old(&home), 0, "nothing to take");
    assert!(home.join("claude-7.115.1").is_dir() && home.join("codex-7.13.0").is_dir());
}

#[cfg(unix)]
#[test]
fn old_versions_go_but_the_one_that_a_running_program_was_started_from_stays_with_its_mark_of_a_first_run() {
    let scratch = Scratch::new("adapters-remove-old");
    let home = scratch.create().to_path_buf();
    for name in ["claude-7.99.0", "claude-7.113.0", "claude-7.115.1", "codex-7.3.0", "codex-7.13.0"] {
        made(&home, name);
    }
    write_pointer(&home, "claude", "current", "claude-7.115.1").unwrap();
    write_pointer(&home, "codex", "current", "codex-7.13.0").unwrap();
    // The mark of a first run of a folder that goes goes with it.
    write_pointer(&home, "codex", "warmed", "codex-7.3.0").unwrap();
    // A program that runs from an old version: its command line names a file of that folder, as `node FILE` does.
    let entry = home.join("claude-7.99.0").join("node_modules").join("index.js");
    // (`; :` keeps the shell itself: a shell that has one command only starts it in its own place and the path is gone from the command line.)
    let mut running = std::process::Command::new("sh").arg("-c").arg("sleep 10; :").arg(&entry).spawn().expect("a program that sleeps");
    // It is listed once it has started, a moment after the call that made it.
    let seen = (0..150).any(|_| {
        let listed = super::prune::in_use(&home).is_some_and(|used| used.contains("claude-7.99.0"));
        if !listed {
            std::thread::sleep(Duration::from_millis(20));
        }
        listed
    });
    assert!(seen, "the program that sleeps is seen to run from the folder of the old version");
    let gone = remove_old(&home);
    let _ = running.kill();
    let _ = running.wait();

    let there = |name: &str| home.join(name).is_dir();
    assert!(there("claude-7.99.0"), "the program that runs from it keeps it");
    assert!(!there("claude-7.113.0") && !there("codex-7.3.0"), "the old ones go");
    assert!(there("claude-7.115.1") && there("codex-7.13.0"), "the ones that start stay");
    assert_eq!(gone, 2);
    assert_eq!(read_folder(&home, "codex", "warmed"), None, "the mark of the first run goes with its folder");
    assert_eq!(read_folder(&home, "claude", "current").as_deref(), Some("claude-7.115.1"), "the pointers are as they were");
    // With the program gone nothing runs from the old version any more, and the next start takes it.
    assert_eq!(remove_old(&home), 1);
    assert!(!there("claude-7.99.0"));
}

#[cfg(feature = "gui")]
#[test]
fn the_disk_that_would_be_given_back_is_the_old_folders_alone() {
    let scratch = Scratch::new("adapters-old-bytes");
    let home = scratch.create().to_path_buf();
    for name in ["claude-7.99.0", "claude-7.115.1"] {
        made(&home, name);
        fs::write(home.join(name).join("big"), vec![1u8; 512 * 1024]).unwrap();
    }
    write_pointer(&home, "claude", "current", "claude-7.115.1").unwrap();
    let old = old_adapter_bytes(&home);
    let whole = crate::storage::measure_up_to(&home, usize::MAX).total;
    assert!(old >= 512 * 1024 && old < whole, "one of two folders: {old} of {whole}");
    remove_old(&home);
    assert_eq!(old_adapter_bytes(&home), 0, "nothing is left to take");
}
