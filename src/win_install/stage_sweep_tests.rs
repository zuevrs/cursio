//! The folders that killed tries to open a zip left beside the builds (`STAGE`): the next try takes away those that are a day old or more and no other
//! entry, never a younger folder, which may be the try of a second window at another build (`b1613`). The clock is the test's own, so that the rule
//! runs here and not only on Windows, where the folders come from; each test has a folder of its own.

use super::*;
use crate::testkit::scratch::fresh;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[test]
fn only_a_stage_folder_that_is_more_than_a_day_old_is_stale() {
    let now = SystemTime::now();
    let ago = |by: Duration| Some(now - by);
    assert!(is_stale_stage(".stage-v1", ago(DAY + Duration::from_secs(1)), now), "a day and a second");
    assert!(is_stale_stage(".stage-0.1.0-alpha.3", ago(40 * DAY), now), "a try of long ago");
    assert!(!is_stale_stage(".stage-v1", ago(DAY), now), "a day exactly is not more than a day");
    assert!(!is_stale_stage(".stage-v1", ago(DAY - Duration::from_secs(1)), now), "a little younger");
    assert!(!is_stale_stage(".stage-v1", ago(Duration::ZERO), now), "this moment: the try of a second window");
    assert!(!is_stale_stage(".stage-v1", Some(now + DAY), now), "a clock that was set back");
    assert!(!is_stale_stage(".stage-v1", None, now), "a time that cannot be read");
    // Only the folders of tries: a build's, the pointers, the launcher and what is only like a stage are never taken.
    for name in ["0.1.0-alpha.3", "current", "previous", "cursio.cmd", "cursio-launch.exe", "stage-v1", "x.stage-v1", ".stage", ".kept"] {
        assert!(!is_stale_stage(name, ago(400 * DAY), now), "{name} is no stage");
    }
}

/// A folder of the builds with two folders of tries, each with a build opened in it half way, and what is kept beside them: a build, the pointer and the launcher.
fn root_with_two_stages(name: &str) -> PathBuf {
    let root = fresh(name);
    for stage in [".stage-8.8.8", ".stage-8.8.9"] {
        let half = root.join(stage).join("9.0.0");
        std::fs::create_dir_all(&half).unwrap();
        std::fs::write(half.join(EXE), vec![7u8; 4096]).unwrap();
    }
    std::fs::create_dir_all(root.join("1.0.0")).unwrap();
    std::fs::write(root.join("1.0.0").join(EXE), b"program").unwrap();
    std::fs::write(root.join(CURRENT), pointer_text("1.0.0").unwrap()).unwrap();
    std::fs::write(root.join("cursio.cmd"), b"launcher").unwrap();
    root
}

#[test]
fn a_sweep_a_day_and_more_after_takes_every_old_stage_and_nothing_else() {
    let root = root_with_two_stages("stage-sweep-old");
    let mut gone = sweep_old_stages(&root, SystemTime::now() + DAY + Duration::from_secs(60));
    gone.sort();
    assert_eq!(gone, [".stage-8.8.8", ".stage-8.8.9"]);
    assert!(!root.join(".stage-8.8.8").exists() && !root.join(".stage-8.8.9").exists());
    for kept in ["1.0.0", CURRENT, "cursio.cmd"] {
        assert!(root.join(kept).exists(), "{kept} stays");
    }
    assert!(root.join("1.0.0").join(EXE).is_file(), "the build is whole");
}

#[test]
fn a_sweep_at_once_takes_nothing_for_every_folder_of_a_try_is_young() {
    let root = root_with_two_stages("stage-sweep-young");
    assert!(sweep_old_stages(&root, SystemTime::now()).is_empty());
    for stage in [".stage-8.8.8", ".stage-8.8.9"] {
        assert!(root.join(stage).join("9.0.0").join(EXE).is_file(), "{stage} is whole");
    }
    // A folder of the builds that is not there is no error, and nothing is made.
    let missing = root.join("not-there");
    assert!(sweep_old_stages(&missing, SystemTime::now() + 40 * DAY).is_empty());
    assert!(!missing.exists());
}

/// Makes the folder at `path` older: a folder that is open is given its time as a file is.
#[cfg(unix)]
fn age(path: &Path, by: Duration) {
    let folder = std::fs::File::open(path).unwrap();
    folder.set_modified(SystemTime::now() - by).unwrap();
}

#[cfg(unix)]
#[test]
fn a_sweep_takes_the_stage_of_three_days_ago_and_leaves_the_one_of_this_minute() {
    let root = root_with_two_stages("stage-sweep-mixed");
    age(&root.join(".stage-8.8.8"), 3 * DAY);
    let gone = sweep_old_stages(&root, SystemTime::now());
    assert_eq!(gone, [".stage-8.8.8"]);
    assert!(root.join(".stage-8.8.9").join("9.0.0").join(EXE).is_file(), "the younger try is whole");
}

#[cfg(unix)]
#[test]
fn a_link_that_is_named_as_a_stage_is_not_followed_out_of_the_folder() {
    let root = fresh("stage-sweep-link");
    let outside = fresh("stage-sweep-outside");
    std::fs::write(outside.join("precious"), b"a person's file").unwrap();
    crate::os_fs::symlink(&outside, &root.join(".stage-link")).unwrap();
    assert!(sweep_old_stages(&root, SystemTime::now() + 400 * DAY).is_empty());
    assert!(outside.join("precious").is_file(), "what the link leads to is not touched");
}

// The zip is opened by the `tar` of the system, so this runs where that reads a zip, and where a folder's time is set as a file's: a Mac.
#[cfg(target_os = "macos")]
#[test]
fn a_try_to_open_a_zip_takes_away_the_old_stages_of_other_builds_and_not_a_younger_one() {
    use super::zip_tests::{release, write_zip};
    let world = fresh("stage-sweep-zip");
    let root = world.join("Programs").join("Cursio");
    for stage in [".stage-8.8.8", ".stage-8.8.9"] {
        std::fs::create_dir_all(root.join(stage).join("9.0.0")).unwrap();
        std::fs::write(root.join(stage).join("9.0.0").join(EXE), vec![7u8; 4096]).unwrap();
    }
    age(&root.join(".stage-8.8.8"), 3 * DAY);
    let install = Install::at(&root);
    let zip = write_zip(&world, "cursio-9.9.9-windows-x64.zip", &release("9.9.9", b"the program"));
    let exe = install.stage_zip("9.9.9", &zip).expect("a release zip opens");
    assert!(exe.is_file());
    assert!(!root.join(".stage-8.8.8").exists(), "the try of three days ago is taken away by the next one");
    assert!(root.join(".stage-8.8.9").join("9.0.0").join(EXE).is_file(), "the try of this minute is a second window's, and stays");
    assert!(!root.join(".stage-9.9.9").exists(), "and the folder of this try is gone, as it always was");
}
