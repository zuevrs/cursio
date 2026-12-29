//! What the engine does with a plugin of kind `luau` (b2707): nothing is started in its name and nothing is tried again, and the approval of its files is the one that the other plugins have.
//! A plugin that is on and approved is listed as running in a build that has the engine, because the window runs the code (b2711; it was `Failed` with `NO_ENGINE` in every build
//! until then, and these lines were mended to the new fact), and as `Failed` with `NO_ENGINE` in a build that has none. Nothing here starts a program: the engine's states and effects are read.

use super::luau_kind::NO_ENGINE;
use super::*;
use crate::plugin_proto::LUAU_SINCE;
use crate::testkit::scratch::Scratch;

/// What the slot of an approved Luau plugin says in this build: the window runs the code, so a build that has the engine lists it as running, and one that has none says why not.
fn on() -> PluginStatus {
    if cfg!(feature = "luau") { PluginStatus::Running } else { PluginStatus::Failed(NO_ENGINE.to_string()) }
}

/// A folder of plugins with one, `demo`, that is Luau code (`init.luau` and `lib/util.luau`), and the folder of Cursio's data beside it.
struct World {
    root: Scratch,
}

impl World {
    fn new(name: &str) -> World {
        let root = Scratch::new(name);
        root.create();
        let world = World { root };
        std::fs::create_dir_all(world.dir().join("lib")).unwrap();
        std::fs::create_dir_all(world.data()).unwrap();
        let manifest = format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n");
        std::fs::write(world.dir().join("plugin.toml"), manifest).unwrap();
        std::fs::write(world.dir().join("init.luau"), "return 1").unwrap();
        std::fs::write(world.dir().join("lib/util.luau"), "return 2").unwrap();
        world
    }

    fn dir(&self) -> PathBuf {
        self.root.join("plugins").join("demo")
    }

    fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    fn engine(&self) -> Engine {
        Engine::new(Budgets::default(), self.data(), None, false)
    }

    /// What the person's turning the plugin on writes: the manifest and the Luau files as they are now.
    fn approve(&self, approvals: &mut ApprovalStore) {
        let found = discover_one("demo", &self.dir());
        approvals.approve("demo", found.manifest_sha256.as_deref().unwrap(), "cli", 1);
        approvals.look_at_files("demo", found.manifest_sha256.as_deref(), found.run_sha256.as_deref());
    }

    /// One look of the engine at the folder, with `demo` turned on or off.
    fn look(&self, engine: &mut Engine, approvals: &ApprovalStore, on: bool, now: Instant) -> Vec<EngineEffect> {
        let enabled = if on { HashSet::from(["demo".to_string()]) } else { HashSet::new() };
        engine.sync(discover_plugins(&self.root.join("plugins")), &enabled, approvals, &BTreeMap::new(), now)
    }
}

fn spawns(effects: &[EngineEffect]) -> usize {
    effects.iter().filter(|effect| matches!(effect, EngineEffect::Spawn { .. })).count()
}

#[test]
fn a_luau_plugin_that_is_on_and_approved_is_listed_as_running_where_the_engine_is_and_starts_no_program() {
    let world = World::new("luau-slot-on");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    world.approve(&mut approvals);
    assert!(approvals.plugins["demo"].run_sha256.is_some(), "the person's turning it on pins the Luau files that are there");

    let first = world.look(&mut engine, &approvals, true, t0);
    assert_eq!(engine.slots["demo"].status, on());
    assert_eq!(spawns(&first), 0, "no program is started for code: {first:?}");
    assert!(engine.slots["demo"].run_id.is_none() && engine.slots["demo"].restart_at.is_none(), "and none is waited for");

    // It is not tried again: the looks that come after, and the engine's own clock, start nothing and change nothing.
    for seconds in [1, 30, 600] {
        let again = world.look(&mut engine, &approvals, true, t0 + Duration::from_secs(seconds));
        assert_eq!(spawns(&again), 0, "{again:?}");
        let ticked = engine.tick(t0 + Duration::from_secs(seconds));
        assert_eq!(spawns(&ticked), 0, "{ticked:?}");
        assert_eq!(engine.slots["demo"].status, on());
    }

    let summary = engine.slots["demo"].summary();
    assert_eq!(summary.kind, PluginKind::Luau);
    assert_eq!(summary.status, on());
}

#[test]
fn a_luau_plugin_that_is_off_or_not_approved_is_what_any_plugin_is() {
    let world = World::new("luau-slot-off");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());

    world.look(&mut engine, &approvals, false, t0);
    assert_eq!(engine.slots["demo"].status, PluginStatus::Off);
    world.look(&mut engine, &approvals, true, t0 + Duration::from_secs(1));
    assert_eq!(engine.slots["demo"].status, PluginStatus::NeedsApproval, "turned on and never approved");

    world.approve(&mut approvals);
    world.look(&mut engine, &approvals, true, t0 + Duration::from_secs(2));
    assert_eq!(engine.slots["demo"].status, on());
    world.look(&mut engine, &approvals, false, t0 + Duration::from_secs(3));
    assert_eq!(engine.slots["demo"].status, PluginStatus::Off, "turned off again, it is off and not failed");
}

#[test]
fn a_luau_file_that_was_written_again_after_the_approval_needs_approval_as_a_changed_program_does() {
    let world = World::new("luau-slot-changed");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    world.approve(&mut approvals);
    world.look(&mut engine, &approvals, true, t0);
    assert_eq!(engine.slots["demo"].status, on());

    std::fs::write(world.dir().join("lib/util.luau"), "return os").unwrap();
    world.look(&mut engine, &approvals, true, t0 + Duration::from_secs(1));
    assert_eq!(engine.slots["demo"].status, PluginStatus::NeedsApproval, "a file of the code that nobody approved");

    world.approve(&mut approvals);
    assert!(approvals.plugins["demo"].run_sha256.is_some());
    world.look(&mut engine, &approvals, true, t0 + Duration::from_secs(2));
    assert_eq!(engine.slots["demo"].status, on(), "approved as it is now");

    // A file that is no code is not what was approved, so it does not ask again.
    std::fs::write(world.dir().join("notes.md"), "words").unwrap();
    world.look(&mut engine, &approvals, true, t0 + Duration::from_secs(3));
    assert_eq!(engine.slots["demo"].status, on());
}

#[test]
fn a_folder_that_lost_its_entry_is_invalid_and_says_which_file_is_missing() {
    let world = World::new("luau-slot-no-entry");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    world.approve(&mut approvals);
    std::fs::remove_file(world.dir().join("init.luau")).unwrap();
    world.look(&mut engine, &approvals, true, t0);
    let PluginStatus::Invalid(why) = engine.slots["demo"].status.clone() else {
        panic!("a Luau plugin that cannot start has no way to be on: {:?}", engine.slots["demo"].status);
    };
    assert!(why.contains("init.luau"), "{why}");
}
