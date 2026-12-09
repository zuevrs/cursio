//! What a window's start takes away from the folder of the adapters (`put_ahead`, which `install_ahead` runs on its own thread): the folders of older versions whose day is over, for every agent, also where
//! nothing is installed and where no Thread of the agent starts again, and never a folder that starts, is on trial, is younger than a day or is no adapter's. Nothing is installed and no program runs.

use super::*;
use crate::testkit::scratch::Scratch;

const DAY: Duration = Duration::from_secs(24 * 3600);

/// A folder of an adapter in `home` that was last written `age` before `now`, with the `node_modules` that a package leaves in it.
fn made(home: &Path, name: &str, age: Duration, now: SystemTime) {
    let path = home.join(name);
    fs::create_dir_all(path.join("node_modules")).unwrap();
    crate::os_fs::set_modified(&path, now - age).unwrap();
}

#[test]
fn a_window_start_takes_away_the_old_folders_of_every_agent_and_nothing_that_starts_or_is_young_or_is_no_adapters() {
    let scratch = Scratch::new("adapters-sweep-all");
    let home = scratch.create().to_path_buf();
    let w = Where { home: home.clone(), path: OsString::new() };
    let now = SystemTime::now();
    let names: Vec<&str> = known().iter().map(|adapter| adapter.name).collect();
    assert!(["claude", "codex", "pi"].iter().all(|name| names.contains(name)), "{names:?}");
    // Claude Code: the folder that starts, and an older one that a move left beside it.
    made(&home, "claude-0.100.0", 3 * DAY, now);
    made(&home, "claude-0.115.1", 3 * DAY, now);
    write_pointer(&home, "claude", "current", "claude-0.115.1").unwrap();
    // Codex: nothing starts from any of its folders (its program was taken off and its Thread never started again), and the folders are days old.
    made(&home, "codex-0.5.0", 3 * DAY, now);
    made(&home, "codex-0.6.0", 2 * DAY, now);
    // pi: one is on trial, one was written an hour ago and one is old and nobody's.
    made(&home, "pi-0.0.8", 3 * DAY, now);
    write_pointer(&home, "pi", "next", "pi-0.0.8").unwrap();
    made(&home, "pi-0.0.9", Duration::from_secs(3600), now);
    made(&home, "pi-0.0.7", 3 * DAY, now);
    // What is no adapter of a card is not touched, old as it is. An install that crashed left a folder: an old one goes, one that is under way stays.
    made(&home, "elsewhere-1.0.0", 3 * DAY, now);
    made(&home, "notes", 3 * DAY, now);
    made(&home, ".claude-installing-9", Duration::from_secs(2 * 3600), now);
    made(&home, ".claude-installing-10", Duration::from_secs(60), now);

    // `been_here` says no agent is here, so nothing is to be put on the computer: the sweep is all that runs.
    assert!(put_ahead(&w, &|_| false).is_empty());

    let there = |name: &str| home.join(name).is_dir();
    assert!(there("claude-0.115.1") && !there("claude-0.100.0"), "the one that starts stays, the older one goes");
    assert!(!there("codex-0.5.0") && !there("codex-0.6.0"), "an agent that nothing starts from has no folder to keep");
    assert!(there("pi-0.0.8") && there("pi-0.0.9") && !there("pi-0.0.7"), "the one on trial and the one of the last day stay");
    assert!(there("elsewhere-1.0.0") && there("notes"), "what is no adapter's is left where it is");
    assert!(!there(".claude-installing-9") && there(".claude-installing-10"), "an install that crashed goes, one that is under way stays");
    assert_eq!(read_folder(&home, "claude", "current").as_deref(), Some("claude-0.115.1"), "the pointers are as they were");
    assert_eq!(read_folder(&home, "pi", "next").as_deref(), Some("pi-0.0.8"));
    // A second start finds nothing more to do.
    assert!(put_ahead(&w, &|_| false).is_empty());
    assert!(there("claude-0.115.1") && there("pi-0.0.8") && there("pi-0.0.9"));
}
