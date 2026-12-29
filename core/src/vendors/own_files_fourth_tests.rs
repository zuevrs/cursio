//! Which files are an agent's own (`own_files`) when the path is a share or a device of Windows (the fourth pass of the hostile-agent audit): the words are looked at first, and the disk after, for a link on the
//! way. The path is what an agent wrote, and a card asks about it at every frame, so the disk is not to be the network (with the name of the person) for each new one.

use super::own_files::{Disk, Places, owns_in, places_under};
use std::path::{Path, PathBuf};

/// A home of its own for one test, and the places that the cards name under it.
fn world(name: &str) -> (PathBuf, Places) {
    let home = crate::testkit::scratch::fresh(name);
    let places = Places::new(places_under(&home), &home);
    (home, places)
}

fn owns(places: &Places, home: &Path, path: &str, cwd: &str) -> bool {
    owns_in(path, cwd, home, places, &mut Disk::default())
}

fn text(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

/// A plan in the home of an agent, named by the namespace of devices (`\\.\C:\...`), is a file of this computer that the disk answers for, and leads into the place by the way that the disk follows it, so that what
/// was done with the name is seen without the network: it was said to be the agent's own. A device is no place that a path of an agent may name, and nothing is asked about it (it is the person's to see among the
/// files that the turn changed, and no more than that); the same plan by its drive and by the long spelling is the agent's own as before. A Unix has no namespace of devices.
#[cfg(windows)]
#[test]
fn a_plan_that_is_named_by_the_namespace_of_devices_is_not_asked_for_and_by_its_drive_is_the_agents_own() {
    let (home, places) = world("own-device");
    let plan = home.join(".claude/plans/x.md");
    std::fs::create_dir_all(plan.parent().unwrap()).unwrap();
    std::fs::write(&plan, "# plan\n").unwrap();
    let device = format!(r"\\.\{}", plan.display());
    assert!(Path::new(&device).is_file(), "{device} is the plan, by the namespace of devices");
    assert!(owns(&places, &home, &text(plan.clone()), ""), "by its drive");
    assert!(owns(&places, &home, &format!(r"\\?\{}", plan.display()), ""), "by the long spelling, which the disk follows to its drive");
    assert!(!owns(&places, &home, &device, ""), "by the namespace of devices: nothing is asked about it");
    assert!(!owns(&places, &home, &device, &text(home.join("work"))), "with a folder of the Thread as well");
}

/// A share is as far: a name of a host and a share that no computer answers is no agent's own, at once and whichever way it is spelled, with a folder of the Thread or none (the disk, asked, takes the time that
/// the network takes to say that there is no such host). A Unix has no share: the names are not there, and the answer is the same.
#[test]
fn a_share_that_is_not_the_folder_of_the_thread_is_nobodys_agent_and_is_not_asked_for() {
    let (home, places) = world("own-share");
    let took = std::time::Instant::now();
    for path in [r"\\evil.example\share\a.rs", "//evil.example/share/a.rs", r"\\?\UNC\evil.example\share\a.rs"] {
        assert!(!owns(&places, &home, path, ""), "{path}");
        assert!(!owns(&places, &home, path, &text(home.join("work"))), "{path} in a folder of the Thread");
    }
    assert!(took.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "the names were asked of the disk for {:?}", took.elapsed());
}
