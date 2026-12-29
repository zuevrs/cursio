//! What an approval pins (fix108 `o2`, the first of the questions that `fix103` left): the manifest AND the files that its `run` line
//! names inside the plugin's folder. A program that is written again after the approval is `Needs approval` as an edited `plugin.toml` is,
//! an approval that an older Cursio wrote (the manifest's hash only) is not asked for again but takes the files as they are at its first
//! look (trust on first use), and a program that was not built when the person turned the plugin on is pinned at the first look after its
//! build. Nothing here starts a program: the engine's states are read, and the one supervisor that runs is in safe mode.

use super::*;
use crate::testkit::scratch::Scratch;

const MANIFEST: &str = "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\ndescription = \"A plugin of a test\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n";

/// A folder of plugins with one, `demo`, whose program is the `run.sh` that holds `program`, and the folder of Cursio's data beside it.
struct World {
    root: Scratch,
}

impl World {
    fn new(name: &str, program: &str) -> World {
        let root = Scratch::new(name);
        root.create();
        let world = World { root };
        std::fs::create_dir_all(world.dir()).unwrap();
        std::fs::create_dir_all(world.data()).unwrap();
        std::fs::write(world.dir().join("plugin.toml"), MANIFEST).unwrap();
        world.write_program(program);
        world
    }

    fn plugins(&self) -> PathBuf {
        self.root.join("plugins")
    }

    fn dir(&self) -> PathBuf {
        self.plugins().join("demo")
    }

    fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    fn write_program(&self, text: &str) {
        std::fs::write(self.dir().join("run.sh"), text).unwrap();
    }

    fn found(&self) -> DiscoveredPlugin {
        discover_one("demo", &self.dir())
    }

    /// What the person's turning the plugin on writes: the manifest and the files as they are now.
    fn approve(&self, approvals: &mut ApprovalStore) {
        let found = self.found();
        approvals.approve("demo", found.manifest_sha256.as_deref().unwrap(), "cli", 1);
        approvals.look_at_files("demo", found.manifest_sha256.as_deref(), found.run_sha256.as_deref());
    }

    /// What an older Cursio wrote: the manifest's hash and nothing else.
    fn approve_manifest_only(&self, approvals: &mut ApprovalStore) {
        approvals.approve("demo", self.found().manifest_sha256.as_deref().unwrap(), "cli", 1);
    }

    /// One look of the engine at the folder, with `demo` turned on: the status it shows.
    fn status(&self, engine: &mut Engine, approvals: &ApprovalStore, now: Instant) -> PluginStatus {
        engine.sync(discover_plugins(&self.plugins()), &HashSet::from(["demo".to_string()]), approvals, &BTreeMap::new(), now);
        engine.slots["demo"].status.clone()
    }

    fn engine(&self) -> Engine {
        Engine::new(Budgets::default(), self.data(), None, false)
    }
}

#[test]
fn a_program_that_was_written_again_after_the_approval_needs_approval_as_a_changed_manifest_does() {
    let world = World::new("approval-files-changed", "echo one\n");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    world.approve(&mut approvals);
    assert!(approvals.plugins["demo"].run_sha256.is_some(), "the person's turning it on pins the program that is there");
    assert_eq!(world.status(&mut engine, &approvals, t0), PluginStatus::Running);
    assert!(engine.slots["demo"].run_id.is_some());

    // An update that leaves the manifest as it was, or an agent that edited the program of a plugin that was turned on.
    world.write_program("echo two\n");
    assert_eq!(world.status(&mut engine, &approvals, t0 + Duration::from_secs(2)), PluginStatus::NeedsApproval, "the new program did not run on the old approval");
    assert!(engine.slots["demo"].run_id.is_none(), "and the one that ran was stopped");

    // Turning it on again approves what is there now.
    world.approve(&mut approvals);
    assert_eq!(world.status(&mut engine, &approvals, t0 + Duration::from_secs(4)), PluginStatus::Running);
}

#[test]
fn a_manifest_that_changed_is_still_a_change_and_a_file_that_run_does_not_name_is_not() {
    let world = World::new("approval-files-manifest", "echo one\n");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    world.approve(&mut approvals);
    std::fs::write(world.dir().join("notes.txt"), "not a program").unwrap();
    assert_eq!(world.status(&mut engine, &approvals, t0), PluginStatus::Running, "a file that run does not name is not pinned");
    std::fs::write(world.dir().join("plugin.toml"), format!("{MANIFEST}# edited\n")).unwrap();
    assert_eq!(world.status(&mut engine, &approvals, t0 + Duration::from_secs(2)), PluginStatus::NeedsApproval);
}

#[test]
fn an_approval_that_pins_the_manifest_only_is_not_asked_again_and_takes_the_program_at_its_first_look() {
    let world = World::new("approval-files-old", "echo one\n");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    world.approve_manifest_only(&mut approvals);
    assert_eq!(world.status(&mut engine, &approvals, t0), PluginStatus::Running, "the upgrade does not ask for the approvals that were given");
    let enabled = HashSet::from(["demo".to_string()]);

    assert!(first_look(&engine, &mut approvals, &discover_plugins(&world.plugins()), &enabled, &world.data()), "the first look writes the digest of the program");
    let kept = approvals.plugins["demo"].run_sha256.clone().expect("the record pins the program from now on");
    assert_eq!(ApprovalStore::load(&world.data()).plugins["demo"].run_sha256, Some(kept), "and the table is saved");
    assert!(!first_look(&engine, &mut approvals, &discover_plugins(&world.plugins()), &enabled, &world.data()), "a second look has nothing to write");

    world.write_program("echo two\n");
    assert_eq!(world.status(&mut engine, &approvals, t0 + Duration::from_secs(2)), PluginStatus::NeedsApproval, "after the first look a change is a change");
}

#[test]
fn what_changed_before_the_first_look_is_what_the_first_look_takes() {
    let world = World::new("approval-files-trust", "echo one\n");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    world.approve_manifest_only(&mut approvals);
    world.write_program("echo two\n");
    assert_eq!(world.status(&mut engine, &approvals, t0), PluginStatus::Running, "trust on first use: nothing was pinned to differ from");
    first_look(&engine, &mut approvals, &discover_plugins(&world.plugins()), &HashSet::from(["demo".to_string()]), &world.data());
    assert_eq!(world.status(&mut engine, &approvals, t0 + Duration::from_secs(2)), PluginStatus::Running);
    world.write_program("echo three\n");
    assert_eq!(world.status(&mut engine, &approvals, t0 + Duration::from_secs(4)), PluginStatus::NeedsApproval);
}

#[test]
fn the_first_look_leaves_alone_what_is_not_turned_on_what_is_not_approved_and_what_is_being_built() {
    let world = World::new("approval-files-left", "echo one\n");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    let enabled = HashSet::from(["demo".to_string()]);
    let look = |engine: &Engine, approvals: &mut ApprovalStore, enabled: &HashSet<String>| first_look(engine, approvals, &discover_plugins(&world.plugins()), enabled, &world.data());

    assert!(!look(&engine, &mut approvals, &enabled), "no approval, nothing to pin the program to");
    world.approve_manifest_only(&mut approvals);
    assert!(!look(&engine, &mut approvals, &HashSet::new()), "a plugin that is off is not looked at");
    world.status(&mut engine, &approvals, t0);
    engine.slots.get_mut("demo").unwrap().status = PluginStatus::Building;
    assert!(!look(&engine, &mut approvals, &enabled), "what a build has half written is not the program");
    engine.slots.get_mut("demo").unwrap().status = PluginStatus::Running;
    assert!(look(&engine, &mut approvals, &enabled));

    // An approval of another manifest does not take the files of this one.
    let mut other = ApprovalStore::default();
    other.approve("demo", "not-the-hash-of-this-manifest", "cli", 1);
    assert!(!look(&engine, &mut other, &enabled));
    assert!(other.plugins["demo"].run_sha256.is_none());
}

#[test]
fn a_program_that_is_taken_away_is_a_change_and_one_that_is_not_built_yet_is_pinned_once_it_is() {
    let world = World::new("approval-files-built", "echo one\n");
    let manifest = MANIFEST.replace("[\"sh\", \"run.sh\"]", "[\"./bin/demo\"]");
    std::fs::write(world.dir().join("plugin.toml"), manifest).unwrap();
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    let enabled = HashSet::from(["demo".to_string()]);

    // The person turns the plugin on before it is built: there is no program to pin yet.
    world.approve(&mut approvals);
    assert!(approvals.plugins["demo"].run_sha256.is_none());
    assert!(!first_look(&engine, &mut approvals, &discover_plugins(&world.plugins()), &enabled, &world.data()));

    // The build writes it; the first look after that pins it.
    std::fs::create_dir_all(world.dir().join("bin")).unwrap();
    std::fs::write(world.dir().join("bin/demo"), "built one").unwrap();
    assert!(first_look(&engine, &mut approvals, &discover_plugins(&world.plugins()), &enabled, &world.data()));
    assert_ne!(world.status(&mut engine, &approvals, t0), PluginStatus::NeedsApproval);

    // Written again: a change. Taken away: also a change.
    std::fs::write(world.dir().join("bin/demo"), "built two").unwrap();
    assert_eq!(world.status(&mut engine, &approvals, t0 + Duration::from_secs(2)), PluginStatus::NeedsApproval);
    world.approve(&mut approvals);
    assert_ne!(world.status(&mut engine, &approvals, t0 + Duration::from_secs(4)), PluginStatus::NeedsApproval);
    std::fs::remove_file(world.dir().join("bin/demo")).unwrap();
    assert_eq!(world.status(&mut engine, &approvals, t0 + Duration::from_secs(6)), PluginStatus::NeedsApproval, "a program that is gone is not the one that was approved");
}

#[test]
fn the_table_of_an_older_version_is_read_and_the_digest_of_the_files_is_written_only_when_there_is_one() {
    let world = World::new("approval-files-table", "echo one\n");
    let path = ApprovalStore::path(&world.data());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, r#"{"plugins":{"demo":{"sha256":"aa11","approved_at":5,"via":"window"}}}"#).unwrap();
    let mut store = ApprovalStore::load(&world.data());
    assert_eq!(store.plugins["demo"].run_sha256, None, "a record that has no digest of the files is read as one");
    assert!(store.is_approved("demo", Some("aa11"), None) && store.is_approved("demo", Some("aa11"), Some("whatever")), "and it asks nothing of the files");

    store.save(&world.data()).unwrap();
    assert!(!std::fs::read_to_string(&path).unwrap().contains("run_sha256"), "none is not written");
    assert!(store.look_at_files("demo", Some("aa11"), Some("beef")));
    store.save(&world.data()).unwrap();
    let reread = ApprovalStore::load(&world.data());
    assert_eq!(reread.plugins["demo"].run_sha256.as_deref(), Some("beef"));
    assert!(reread.is_approved("demo", Some("aa11"), Some("beef")));
    assert!(!reread.is_approved("demo", Some("aa11"), Some("not-beef")), "another program is not approved");
    assert!(!reread.is_approved("demo", Some("aa11"), None), "a program that is gone is not either");
    assert!(!reread.is_approved("demo", Some("bb22"), Some("beef")), "nor is another manifest");
}

// ---- a supervisor on a thread of its own, in safe mode: it looks at the files and starts nothing ----------

/// A backend that keeps which plugins are on and says nothing to anybody.
#[derive(Default)]
pub(super) struct Quiet {
    pub(super) enabled: Mutex<HashSet<String>>,
}

impl HostBackend for Arc<Quiet> {
    fn handle_call(&self, _plugin_id: &str, _call: HostCall) -> Result<Value, (String, String)> {
        Ok(json!({ "ok": true }))
    }
    fn broadcast_plugins(&self, _plugins: Vec<PluginSummary>) {}
    fn broadcast_toast(&self, _plugin: String, _level: String, _title: String, _sub: Option<String>) {}
    fn load_config(&self) -> (HashSet<String>, BTreeMap<String, PluginUserConfig>) {
        (self.enabled.lock().unwrap().clone(), BTreeMap::new())
    }
    fn set_enabled_in_config(&self, id: &str, on: bool) -> Result<(), String> {
        let mut enabled = self.enabled.lock().unwrap();
        if on {
            enabled.insert(id.to_string());
        } else {
            enabled.remove(id);
        }
        Ok(())
    }
    fn set_setting_in_config(&self, _id: &str, _key: &str, _value: &Value) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn the_host_pins_the_program_of_an_old_approval_at_its_first_look_and_that_of_a_plugin_that_a_person_turns_on() {
    let world = World::new("approval-files-host", "echo one\n");
    // A second plugin, `fresh`, that nobody has approved.
    let fresh = world.plugins().join("fresh");
    std::fs::create_dir_all(&fresh).unwrap();
    std::fs::write(fresh.join("plugin.toml"), MANIFEST.replace("demo", "fresh")).unwrap();
    std::fs::write(fresh.join("run.sh"), "echo fresh\n").unwrap();
    // What an older Cursio left for `demo`: the manifest's hash and nothing else, and `demo` is turned on.
    let mut old = ApprovalStore::default();
    world.approve_manifest_only(&mut old);
    old.save(&world.data()).unwrap();
    let quiet = Arc::new(Quiet::default());
    quiet.enabled.lock().unwrap().insert("demo".to_string());

    let setup = Setup {
        plugins_dir: world.plugins(),
        data_dir: world.data(),
        sock_path: world.root.join("cursio.sock"),
        machine: None,
        safe_mode: true,
        budgets: Budgets::default(),
        backend: Box::new(Arc::clone(&quiet)),
    };
    let (tx, rx) = mpsc::channel();
    let tx_loop = tx.clone();
    let checkers = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counting = Arc::clone(&checkers);
    let thread = std::thread::spawn(move || run_supervisor(setup, rx, tx_loop, counting));
    let host = Handle { tx, checkers };

    // The host answers `list` after its first look. One that is slow to start (a disk that scans what is written) is asked again: `list` gives up after 3 s and says nothing.
    let asked = Instant::now();
    while host.list().is_empty() && asked.elapsed() < crate::testkit::slack_for(Duration::from_secs(60)) {}
    let table = ApprovalStore::load(&world.data());
    assert!(table.plugins["demo"].run_sha256.is_some(), "the host's first look pinned the program of the old approval");
    assert!(!table.plugins.contains_key("fresh"), "and approved nothing that nobody approved");

    host.set_enabled("fresh", true, false, "cli").expect("a person turns it on");
    let table = ApprovalStore::load(&world.data());
    assert!(table.plugins["fresh"].run_sha256.is_some(), "turning a plugin on pins the program that is there, at once");
    assert_eq!(table.plugins["fresh"].via, "cli");

    host.shutdown();
    let _ = thread.join();
}
