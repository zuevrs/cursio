//! What turning a script plugin on approves: its manifest, the program that `run` names, and the script files that stand with the program (`cursio plugin new --python` and `--node` copy the SDK
//! in beside it, `src/main.py` loads `src/cursio_plugin.py`). An edit of the SDK's copy, or a script that appears beside the program, is `Needs approval` as an edit of the program is; what
//! is not a script of the program's language is not pinned; a folder with more script files than a program is invalid in words and is never pinned in part. Nothing here starts a program: the
//! engine's states are read, and `run` names `sh` so that no interpreter is needed.

use super::*;
use crate::testkit::scratch::Scratch;

const MANIFEST: &str = "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\ndescription = \"A plugin of a test\"\nprotocol = 1\nrun = [\"sh\", \"src/main.py\"]\n";

/// A folder of plugins with one, `demo`, whose program is `src/main.py` and which has the SDK's copy beside it, and the folder of Cursio's data.
struct World {
    root: Scratch,
}

impl World {
    fn new(name: &str) -> World {
        let root = Scratch::new(name);
        root.create();
        let world = World { root };
        std::fs::create_dir_all(world.dir().join("src")).unwrap();
        std::fs::create_dir_all(world.data()).unwrap();
        std::fs::write(world.dir().join("plugin.toml"), MANIFEST).unwrap();
        world.write("src/main.py", "echo one\n");
        world.write("src/cursio_plugin.py", "# cursio-plugin-sdk: 1.1\nsdk = 1\n");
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

    fn write(&self, rel: &str, text: &str) {
        let path = self.dir().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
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
fn an_edit_of_the_copy_of_the_sdk_beside_the_program_needs_approval_as_an_edit_of_the_program_does() {
    let world = World::new("script-approval-sdk");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    world.approve(&mut approvals);
    assert_eq!(world.status(&mut engine, &approvals, t0), PluginStatus::Running);

    world.write("src/cursio_plugin.py", "# cursio-plugin-sdk: 1.1\nsdk = 2\n");
    assert_eq!(world.status(&mut engine, &approvals, t0 + Duration::from_secs(2)), PluginStatus::NeedsApproval, "an agent that edited the SDK's copy of a plugin that was on");
    assert!(engine.slots["demo"].run_id.is_none(), "and what ran was stopped");

    world.approve(&mut approvals);
    assert_eq!(world.status(&mut engine, &approvals, t0 + Duration::from_secs(4)), PluginStatus::Running, "turning it on again approves what is there");
}

#[test]
fn a_script_that_appears_beside_the_program_after_the_approval_is_asked_for() {
    let world = World::new("script-approval-new");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    world.approve(&mut approvals);
    world.write("src/util/helpers.py", "def help(): pass\n");
    assert_eq!(world.status(&mut engine, &approvals, t0), PluginStatus::NeedsApproval, "a module that the program can import is part of what runs");
}

#[test]
fn a_file_that_is_no_script_of_the_program_is_not_pinned() {
    let world = World::new("script-approval-other");
    let (mut engine, mut approvals, t0) = (world.engine(), ApprovalStore::default(), Instant::now());
    world.approve(&mut approvals);
    for (rel, text) in [("notes.txt", "n\n"), ("src/data.json", "{}\n"), ("src/app.mjs", "a\n"), ("README.md", "r\n"), ("src/node_modules/dep/x.py", "d\n"), ("src/__pycache__/main.py", "c\n")] {
        world.write(rel, text);
    }
    assert_eq!(world.status(&mut engine, &approvals, t0), PluginStatus::Running, "data, a script of another language and what a package manager made are not the program");
}

#[test]
fn a_folder_with_more_script_files_than_a_program_is_invalid_in_words_and_valid_again_when_they_are_gone() {
    let world = World::new("script-approval-many");
    for at in 0..513 {
        world.write(&format!("src/gen/m{at}.py"), "x = 1\n");
    }
    let found = world.found();
    let why = found.manifest.as_ref().expect_err("a program of five hundred files is no program");
    assert!(why.contains("at most 512 script files"), "{why}");
    assert_eq!(found.run_sha256, None, "nothing is pinned in part");

    let (mut engine, approvals) = (world.engine(), ApprovalStore::default());
    assert!(matches!(world.status(&mut engine, &approvals, Instant::now()), PluginStatus::Invalid(_)));

    std::fs::remove_dir_all(world.dir().join("src/gen")).unwrap();
    assert!(world.found().manifest.is_ok(), "and the folder is a plugin again");
    assert!(world.found().run_sha256.is_some());
}
