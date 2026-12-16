//! A plugin that is only installed does nothing. Whatever its manifest says, the engine starts a program for a plugin only while it is both turned on and approved for what its files are now, and a change
//! that comes after the approval puts it back to asking. The program of the fixtures is an inert stand-in that leaves a mark where it runs, and the test runs exactly the programs that the engine's effects name,
//! so that a mark is there if and only if the engine asked for the program.

use super::*;
use crate::testkit::scratch::Scratch;

fn manifest(capabilities: &str) -> String {
    format!(
        "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\ndescription = \"A plugin of a test\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\ncapabilities = {capabilities}\n"
    )
}

/// A folder of plugins with one, `demo`, whose program leaves a mark, and the folder of Cursio's data beside it.
struct World {
    root: Scratch,
}

#[cfg_attr(not(unix), allow(dead_code))]
impl World {
    fn new(name: &str, capabilities: &str) -> World {
        let root = Scratch::new(name);
        root.create();
        let world = World { root };
        std::fs::create_dir_all(world.dir()).unwrap();
        std::fs::create_dir_all(world.data().join("plugins")).unwrap();
        std::fs::write(world.dir().join("plugin.toml"), manifest(capabilities)).unwrap();
        std::fs::write(world.dir().join("run.sh"), format!("touch '{}'\n", world.mark().display())).unwrap();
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

    /// Where the program of `demo` leaves its mark when it runs.
    fn mark(&self) -> PathBuf {
        self.root.join("ran")
    }

    fn engine(&self) -> Engine {
        Engine::new(Budgets::default(), self.data(), None, false)
    }

    /// What the person's turning the plugin on writes: the manifest and the files as they are now.
    fn approve(&self, approvals: &mut ApprovalStore) {
        let found = discover_one("demo", &self.dir());
        approvals.approve("demo", found.manifest_sha256.as_deref().unwrap(), "cli", 1);
        approvals.look_at_files("demo", found.manifest_sha256.as_deref(), found.run_sha256.as_deref());
    }

    /// One look of the engine at the folder, with `demo` on the list of the plugins that are turned on or not, and the programs that its effects name run.
    fn look(&self, engine: &mut Engine, on_the_list: bool, approvals: &ApprovalStore, now: Instant) -> Vec<EngineEffect> {
        let enabled = if on_the_list { HashSet::from(["demo".to_string()]) } else { HashSet::new() };
        let effects = engine.sync(discover_plugins(&self.plugins()), &enabled, approvals, &BTreeMap::new(), now);
        #[cfg(unix)]
        for effect in &effects {
            if let EngineEffect::Spawn { dir, program, args, .. } = effect {
                std::process::Command::new(program).args(args).current_dir(dir).status().expect("the stand-in runs");
            }
        }
        effects
    }

    fn ran(&self) -> bool {
        self.mark().exists()
    }
}

#[cfg_attr(not(unix), allow(dead_code))]
fn starts_a_program(effects: &[EngineEffect]) -> bool {
    effects.iter().any(|effect| matches!(effect, EngineEffect::Spawn { .. } | EngineEffect::BuildAndStart { .. }))
}

#[cfg(unix)]
#[test]
fn a_plugin_that_is_only_installed_starts_nothing_whatever_its_manifest_declares() {
    for (n, capabilities) in ["[]", "[\"panes.read\"]", "[\"places\", \"panes.read\", \"ui.panel\"]"].into_iter().enumerate() {
        let world = World::new(&format!("activation-installed-{n}"), capabilities);
        let (mut engine, approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
        // Installed: in the folder, on nobody's list of what is on, and with no approval; the engine looks at it as it does every two seconds.
        for tick in 0..3 {
            let effects = world.look(&mut engine, false, &approvals, t0 + Duration::from_secs(2 * tick));
            assert!(!starts_a_program(&effects), "{capabilities}: {effects:?}");
            assert_eq!(engine.slots["demo"].status, PluginStatus::Off, "{capabilities}");
            assert!(engine.slots["demo"].run_id.is_none());
        }
        assert!(!world.ran(), "{capabilities}: the program of a plugin that was only installed ran");
    }
}

#[cfg(unix)]
#[test]
fn a_name_on_the_list_of_what_is_on_is_not_a_yes_without_an_approval_for_the_files_that_are_there() {
    let world = World::new("activation-stale", "[\"panes.read\"]");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    // The list names it (a plugin that was turned on, then taken away and put back, or a list that was copied) and nobody approved these files.
    let effects = world.look(&mut engine, true, &approvals, t0);
    assert!(!starts_a_program(&effects), "{effects:?}");
    assert_eq!(engine.slots["demo"].status, PluginStatus::NeedsApproval);
    assert!(!world.ran());

    // An approval that is for other files does not carry over either: it pins the manifest and the program that it was given for.
    world.approve(&mut approvals);
    std::fs::write(world.dir().join("run.sh"), format!("touch '{}'\necho changed\n", world.mark().display())).unwrap();
    let effects = world.look(&mut engine, true, &approvals, t0 + Duration::from_secs(2));
    assert!(!starts_a_program(&effects), "{effects:?}");
    assert_eq!(engine.slots["demo"].status, PluginStatus::NeedsApproval);
    assert!(!world.ran(), "a program that was written after the approval ran on it");
}

#[cfg(unix)]
#[test]
fn an_approval_alone_starts_nothing_while_the_plugin_is_off_and_a_yes_starts_it_once() {
    let world = World::new("activation-yes", "[\"panes.read\"]");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    world.approve(&mut approvals);
    // Approved and turned off (as a plugin that was turned on and then off is): nothing starts.
    let effects = world.look(&mut engine, false, &approvals, t0);
    assert!(!starts_a_program(&effects), "{effects:?}");
    assert_eq!(engine.slots["demo"].status, PluginStatus::Off);
    assert!(!world.ran());

    // Turned on: the one look that starts it names the program once, and the looks after it start nothing more.
    let effects = world.look(&mut engine, true, &approvals, t0 + Duration::from_secs(2));
    assert_eq!(effects.iter().filter(|effect| matches!(effect, EngineEffect::Spawn { .. })).count(), 1, "{effects:?}");
    assert!(world.ran(), "a plugin that is on and approved runs: the stand-in is what makes the check above mean something");
    let effects = world.look(&mut engine, true, &approvals, t0 + Duration::from_secs(4));
    assert!(!starts_a_program(&effects), "{effects:?}");
}

#[cfg(unix)]
#[test]
fn a_manifest_that_asks_for_more_after_the_approval_is_a_change_that_stops_the_plugin_and_asks_again() {
    let world = World::new("activation-more", "[\"panes.read\"]");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    world.approve(&mut approvals);
    world.look(&mut engine, true, &approvals, t0);
    assert_eq!(engine.slots["demo"].status, PluginStatus::Running);
    assert!(engine.slots["demo"].run_id.is_some());
    std::fs::remove_file(world.mark()).unwrap();

    // The manifest now declares a place of the window besides: that is another plugin than the one that was approved.
    std::fs::write(world.dir().join("plugin.toml"), manifest("[\"panes.read\", \"places\"]")).unwrap();
    let effects = world.look(&mut engine, true, &approvals, t0 + Duration::from_secs(2));
    assert_eq!(engine.slots["demo"].status, PluginStatus::NeedsApproval);
    assert!(effects.iter().any(|effect| matches!(effect, EngineEffect::Kill { .. })), "the one that ran is stopped: {effects:?}");
    assert!(!starts_a_program(&effects) && engine.slots["demo"].run_id.is_none(), "{effects:?}");
    assert!(!world.ran());
    // And it stays so for as long as nobody says yes to the new words.
    let effects = world.look(&mut engine, true, &approvals, t0 + Duration::from_secs(4));
    assert!(!starts_a_program(&effects) && !world.ran(), "{effects:?}");

    world.approve(&mut approvals);
    let effects = world.look(&mut engine, true, &approvals, t0 + Duration::from_secs(6));
    assert!(starts_a_program(&effects) && world.ran(), "a yes to the new words starts it");
}

#[cfg(unix)]
#[test]
fn a_restart_keeps_what_the_person_said_and_invents_none() {
    let world = World::new("activation-restart", "[\"panes.read\"]");
    let (mut approvals, t0) = (ApprovalStore::default(), Instant::now());
    world.approve(&mut approvals);
    approvals.save(&world.data()).unwrap();

    // A new process reads the table from its file: the plugin that was turned on is on again.
    let kept = ApprovalStore::load(&world.data());
    let mut engine = world.engine();
    let effects = world.look(&mut engine, true, &kept, t0);
    assert!(starts_a_program(&effects) && world.ran(), "{effects:?}");

    // A process that finds no table (a data folder that was cleared, a Mac that was set up again) finds a plugin that nobody approved: it asks, and starts nothing.
    std::fs::remove_file(world.mark()).unwrap();
    std::fs::remove_file(ApprovalStore::path(&world.data())).unwrap();
    let lost = ApprovalStore::load(&world.data());
    let mut engine = world.engine();
    let effects = world.look(&mut engine, true, &lost, t0 + Duration::from_secs(10));
    assert!(!starts_a_program(&effects) && !world.ran(), "{effects:?}");
    assert_eq!(engine.slots["demo"].status, PluginStatus::NeedsApproval);
}

#[test]
fn the_summary_tells_a_manifest_with_no_list_of_what_it_uses_from_one_with_an_empty_list() {
    let text = |extra: &str| format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n{extra}");
    let (no_list, empty, named) = (
        parse_manifest(&text(""), "demo").unwrap(),
        parse_manifest(&text("capabilities = []\n"), "demo").unwrap(),
        parse_manifest(&text("capabilities = [\"panes.read\"]\n"), "demo").unwrap(),
    );
    assert_eq!([no_list.declares_said, empty.declares_said, named.declares_said], [false, true, true]);
    assert!(no_list.capabilities.is_empty() && empty.capabilities.is_empty(), "the two have the same words, which is why the key is what tells them apart");

    // The engine's summary of a plugin says the same, so that the page can.
    let world = World::new("activation-summary", "[]");
    let mut engine = world.engine();
    let t0 = Instant::now();
    world.look(&mut engine, false, &ApprovalStore::default(), t0);
    assert!(engine.slots["demo"].summary().declares_said);
    std::fs::write(world.dir().join("plugin.toml"), manifest("[]").replace("capabilities = []\n", "")).unwrap();
    world.look(&mut engine, false, &ApprovalStore::default(), t0 + Duration::from_secs(2));
    assert!(!engine.slots["demo"].summary().declares_said);
}
