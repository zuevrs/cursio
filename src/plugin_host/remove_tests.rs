//! Taking a plugin away (`cursio plugin remove`, the Remove button of Settings -> Plugins): what `remove_files` takes and leaves, the words of what
//! it took, and a supervisor that stops the plugin before its folder goes and does not keep it in its list. The one supervisor that runs here
//! starts `sh` scripts that the test wrote, and nothing else.

use super::remove::{Kept, kept, remove_files};
// Only the tests that run a shell script start a host (they are for a Unix).
#[cfg(unix)]
use super::wait_tests::{budgets, run_host, wait_until};
use super::*;
use crate::testkit::scratch::Scratch;

const MANIFEST: &str = "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n";

/// A folder of plugins with `demo` and `other`, and the folder of Cursio's data beside it: each plugin has what a plugin leaves there (its store,
/// its log, the record of its last build and of where it came from, and a snapshot).
struct World {
    root: Scratch,
}

impl World {
    fn new(name: &str) -> World {
        let root = Scratch::new(name);
        root.create();
        let world = World { root };
        for id in ["demo", "other"] {
            let dir = world.plugins().join(id);
            std::fs::create_dir_all(dir.join("src")).unwrap();
            std::fs::write(dir.join("plugin.toml"), MANIFEST.replace("demo", id)).unwrap();
            std::fs::write(dir.join("run.sh"), "echo hi\n").unwrap();
            std::fs::write(dir.join("src").join("main.rs"), "fn main() {}\n").unwrap();
            let data = plugin_data_dir(&world.data(), id);
            std::fs::create_dir_all(&data).unwrap();
            for file in ["kv.json", "log.txt", "build.log", "build.json", "source.json"] {
                std::fs::write(data.join(file), "{}\n").unwrap();
            }
            let snapshot = crate::plugin_install::snapshots_dir_for(&world.data(), id).join("20260101T000000Z");
            std::fs::create_dir_all(&snapshot).unwrap();
            std::fs::write(snapshot.join("plugin.toml"), "old\n").unwrap();
        }
        world
    }

    fn plugins(&self) -> PathBuf {
        self.root.join("plugins")
    }

    fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    /// The table with both plugins approved, and on the disk.
    fn approvals(&self) -> ApprovalStore {
        let mut approvals = ApprovalStore::default();
        for id in ["demo", "other"] {
            approvals.approve(id, &format!("sha-{id}"), "cli", 1);
        }
        approvals.save(&self.data()).unwrap();
        approvals
    }
}

#[test]
fn a_removal_takes_every_place_that_kept_the_plugin_and_nothing_of_another() {
    let world = World::new("remove-all");
    let mut approvals = world.approvals();
    let before = kept(&world.plugins(), &world.data(), "demo", &approvals);
    assert_eq!(before, Kept { folder: true, approval: true, data: true, snapshots: true, ..Kept::default() });

    let taken = remove_files(&world.plugins(), &world.data(), "demo", &mut approvals).expect("it is taken away");
    assert_eq!(taken, before, "it says what it took");
    assert!(!world.plugins().join("demo").exists(), "the folder");
    assert!(!plugin_data_dir(&world.data(), "demo").exists(), "the store, the log, the records of its build and of its source");
    assert!(!crate::plugin_install::snapshots_dir_for(&world.data(), "demo").exists(), "the snapshots");
    assert!(!approvals.plugins.contains_key("demo"), "the approval in memory");
    assert!(!ApprovalStore::load(&world.data()).plugins.contains_key("demo"), "and on the disk, so that a folder of the same name that comes later is not run on it");
    assert_eq!(kept(&world.plugins(), &world.data(), "demo", &approvals), Kept::default());

    assert!(world.plugins().join("other").join("plugin.toml").is_file(), "another plugin is as it was: its folder");
    assert!(plugin_data_dir(&world.data(), "other").join("log.txt").is_file(), "its log");
    assert!(crate::plugin_install::snapshots_dir_for(&world.data(), "other").is_dir(), "its snapshots");
    assert!(ApprovalStore::load(&world.data()).plugins.contains_key("other"), "and its approval");
}

#[cfg(unix)]
#[test]
fn a_plugin_that_is_a_link_to_a_folder_of_work_is_unlinked_and_the_work_stays() {
    let world = World::new("remove-link");
    let work = world.root.join("work");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("plugin.toml"), MANIFEST).unwrap();
    std::fs::write(work.join("notes.txt"), "my work\n").unwrap();
    std::fs::remove_dir_all(world.plugins().join("demo")).unwrap();
    std::os::unix::fs::symlink(&work, world.plugins().join("demo")).unwrap();
    let mut approvals = world.approvals();

    let taken = remove_files(&world.plugins(), &world.data(), "demo", &mut approvals).expect("it is taken away");
    assert!(taken.folder, "the link counted as the plugin's folder");
    assert!(std::fs::symlink_metadata(world.plugins().join("demo")).is_err(), "the link is gone");
    assert_eq!(std::fs::read_to_string(work.join("notes.txt")).unwrap(), "my work\n", "what it pointed to is whole");
    assert!(work.join("plugin.toml").is_file());
}

#[test]
fn an_id_that_is_not_a_plugin_id_is_refused_before_it_is_made_into_a_path() {
    let world = World::new("remove-bad-id");
    let mut approvals = world.approvals();
    for id in ["", "..", "../plugins/demo", "demo/..", "a/b", "Demo", "demo ", ".snapshots", ".hidden"] {
        let refused = remove_files(&world.plugins(), &world.data(), id, &mut approvals).unwrap_err();
        assert!(refused.contains("is not a valid plugin id"), "{id:?}: {refused}");
    }
    assert!(world.plugins().join("demo").join("plugin.toml").is_file() && world.plugins().join("other").join("plugin.toml").is_file(), "no folder was touched");
    assert!(plugin_data_dir(&world.data(), "demo").is_dir() && plugin_data_dir(&world.data(), "other").is_dir(), "no data folder was touched");
    assert_eq!(approvals.plugins.len(), 2, "no approval was touched");
}

#[test]
fn what_is_left_of_a_plugin_whose_folder_is_gone_is_still_taken_and_a_second_removal_finds_nothing() {
    let world = World::new("remove-leftovers");
    std::fs::remove_dir_all(world.plugins().join("demo")).unwrap();
    let mut approvals = world.approvals();
    let had = kept(&world.plugins(), &world.data(), "demo", &approvals);
    assert_eq!(had, Kept { approval: true, data: true, snapshots: true, ..Kept::default() }, "a person who deleted the folder by hand left these");

    assert_eq!(remove_files(&world.plugins(), &world.data(), "demo", &mut approvals).unwrap(), had);
    assert_eq!(kept(&world.plugins(), &world.data(), "demo", &approvals), Kept::default());
    let again = remove_files(&world.plugins(), &world.data(), "demo", &mut approvals).unwrap();
    assert!(!again.anything(), "a second removal has nothing to take: {again:?}");
}

#[test]
fn what_was_taken_is_said_in_a_line_that_names_each_place_once() {
    let all = Kept { folder: true, approval: true, settings: true, data: true, snapshots: true };
    assert_eq!(all.words(), "its folder, its approval, its settings, its stored data and its snapshots");
    assert_eq!(Kept { folder: true, ..Kept::default() }.words(), "its folder");
    assert_eq!(Kept { approval: true, data: true, ..Kept::default() }.words(), "its approval and its stored data");
    assert_eq!(Kept::default().words(), "nothing");
}

// ---- a supervisor on a thread of its own ------------------------------------------------------------------

/// Whether the process is there. Only the tests that run a shell script ask it (they are for a Unix), so a build for a PC has no use for it.
#[cfg(unix)]
fn alive(pid: u32) -> bool {
    crate::os_process::exists(pid as crate::os_process::Pid)
}

#[cfg(unix)]
#[test]
fn a_plugin_that_runs_is_stopped_before_its_folder_goes_and_the_list_forgets_it() {
    let name = "removefirst";
    // The folder that `run_host` makes for this name, so that the script can name its own files.
    let dir = std::env::temp_dir().join(format!("cursio-plugin-wait-host-{name}-{}", std::process::id()));
    let here = dir.display();
    // On its end the plugin writes `present` if its own manifest is still there to be read: a plugin that is stopped first sees it, one whose
    // folder is deleted under it first does not.
    let script = format!("trap 'test -f {here}/plugins/demo/plugin.toml && echo present > {here}/mark; exit 0' TERM; echo ready > {here}/ready; sleep 30 & wait");
    let running = run_host(name, &[("demo", script.as_str()), ("other", "sleep 30")], Budgets { kill_grace: Duration::from_secs(10), ..budgets(Duration::from_millis(300)) });
    running.host.set_enabled("demo", true, false, "cli").expect("a person turns it on");
    running.host.set_enabled("other", true, false, "cli").expect("a person turns the other on");
    assert!(wait_until(Duration::from_secs(30), || dir.join("ready").is_file()), "the plugin ran and put its trap in place");
    let list = running.host.list();
    let pid_of = |id: &str| list.iter().find(|plugin| plugin.id == id).and_then(|plugin| plugin.pid).unwrap_or_else(|| panic!("{id} runs: {list:?}"));
    let (demo, other) = (pid_of("demo"), pid_of("other"));

    let after = running.host.remove("demo", false).expect("a person removes it");

    assert!(after.iter().all(|plugin| plugin.id != "demo"), "the list that answers does not have it: {after:?}");
    assert!(after.iter().any(|plugin| plugin.id == "other" && plugin.status == PluginStatus::Running), "and the other plugin goes on");
    assert_eq!(std::fs::read_to_string(dir.join("mark")).unwrap_or_default().trim(), "present", "it was stopped while its folder was still there");
    assert!(!alive(demo), "its process is gone");
    assert!(alive(other), "the other's is not");
    assert!(!dir.join("plugins").join("demo").exists(), "its folder is gone");
    let table = ApprovalStore::load(&dir.join("data"));
    assert!(!table.plugins.contains_key("demo") && table.plugins.contains_key("other"), "its approval is gone and the other's is not");
    assert!(running.host.list().iter().all(|plugin| plugin.id != "demo"), "a later list does not bring it back");
    assert!(
        running.probe.statuses("demo").last().is_none_or(|(_, status)| *status != PluginStatus::Running),
        "and nobody was told that it runs after it was removed"
    );
    running.stop();
}

#[cfg(unix)]
#[test]
fn a_removal_from_an_agent_pane_is_refused_and_takes_nothing_and_what_is_not_there_is_said() {
    let running = run_host("removerefused", &[("demo", "sleep 30")], budgets(Duration::from_millis(300)));
    let dir = running.dir.clone();
    running.host.set_enabled("demo", true, false, "cli").expect("a person turns it on");

    let refused = running.host.remove("demo", true).unwrap_err();
    assert!(refused.contains("only a person outside an agent pane may remove a plugin"), "{refused}");
    assert!(dir.join("plugins").join("demo").join("plugin.toml").is_file(), "the folder stays");
    assert!(ApprovalStore::load(&dir.join("data")).plugins.contains_key("demo"), "and the approval");
    assert!(running.host.list().iter().any(|plugin| plugin.id == "demo" && plugin.status == PluginStatus::Running), "and it still runs");

    let missing = running.host.remove("ghost", false).unwrap_err();
    assert_eq!(missing, "no plugin is called `ghost`");
    let odd = running.host.remove("../demo", false).unwrap_err();
    assert!(odd.contains("is not a valid plugin id"), "{odd}");
    assert!(dir.join("plugins").join("demo").join("plugin.toml").is_file(), "a path that was asked for took nothing");
    running.stop();
}
