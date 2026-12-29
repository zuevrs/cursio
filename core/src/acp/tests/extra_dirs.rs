//! The folders that an agent in a Task's Worktree is told are its to write (b444, fix148).
//!
//! A linked Worktree keeps its index, its head and the objects of what it commits in the git folders of the clone it was made from, and those lie
//! outside the folder the agent works in. An agent that is shut to its folder (Codex's sandbox) or asks before it writes outside it (Claude) could
//! not commit there. The protocol has a field for it, `additionalDirectories`, on `session/new`, `session/load` and `session/resume`, which an
//! agent says it takes in `sessionCapabilities`; Claude 0.99 and Codex 2.3 both do (their recorded handshakes). What goes in it is read from the
//! files that `git worktree add` leaves, never from git, so that nothing is started.

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

/// A clone and a Worktree of it, made as `git worktree add` makes them: the clone's git folder with the Worktree's own folder in `worktrees/`
/// (which says in `commondir` where the clone's is), and the Worktree's `.git` FILE, which says where its own folder is.
struct Scene {
    base: PathBuf,
    clone: PathBuf,
    task: PathBuf,
    admin: PathBuf,
}

impl Scene {
    fn make(name: &str) -> Scene {
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
        // The real path, as git writes it into the file: `/var` on this Mac is a link to `/private/var`.
        let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap().join(format!("cursio-extra-dirs-{name}-{}-{serial}", std::process::id()));
        let (clone, task) = (base.join("clone"), base.join("task"));
        // Parts of the path, joined as the system joins them: what is told to the agent is the path as the disk spells it, with the separator of the system.
        let admin = clone.join(".git").join("worktrees").join("task");
        std::fs::create_dir_all(&admin).unwrap();
        std::fs::create_dir_all(&task).unwrap();
        std::fs::write(clone.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(admin.join("commondir"), "../..\n").unwrap();
        std::fs::write(admin.join("gitdir"), format!("{}\n", task.join(".git").display())).unwrap();
        std::fs::write(task.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
        Scene { base, clone, task, admin }
    }

    /// The git folder of the clone: the one that holds the objects and the branches that a commit of the Worktree writes.
    fn common(&self) -> PathBuf {
        self.clone.join(".git")
    }

    /// What a Worktree's agent is to be told: its own folder in the clone's, and the clone's.
    fn roots(&self) -> Value {
        json!([self.admin.to_string_lossy(), self.common().to_string_lossy()])
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// What an agent that takes the field says in `initialize`.
fn takes_dirs() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"additionalDirectories": {}, "resume": {}}})
}

/// A Thread in `cwd` of an agent that said `capabilities`, with what it sent first.
fn begun(cwd: &Path, capabilities: Value, options: Options) -> Talk {
    let mut talk = Talk::new(Options { cwd: cwd.to_path_buf(), ..options });
    up_with(&mut talk, capabilities);
    talk
}

fn request_of<'a>(talk: &'a Talk, method: &str) -> &'a Value {
    talk.sent.iter().find(|line| line["method"] == method).unwrap_or_else(|| panic!("no {method} was sent; sent: {:?}", talk.sent_methods()))
}

#[test]
fn session_new_of_a_task_names_its_git_dirs_in_additional_directories() {
    let scene = Scene::make("new");
    let talk = begun(&scene.task, takes_dirs(), options(true));
    let new = request_of(&talk, "session/new");
    assert_eq!(new["params"]["cwd"], scene.task.to_string_lossy().as_ref(), "the folder it works in is still the Worktree's");
    assert_eq!(new["params"]["additionalDirectories"], scene.roots(), "{new}");
}

#[test]
fn the_folder_of_the_clone_is_never_among_the_folders_that_are_told() {
    // The Worktree is isolated from the person's own checkout on purpose: its git folders are shared, its files are not.
    let scene = Scene::make("not-the-clone");
    let talk = begun(&scene.task, takes_dirs(), options(true));
    let told = request_of(&talk, "session/new")["params"]["additionalDirectories"].as_array().cloned().unwrap_or_default();
    assert!(!told.is_empty(), "the Worktree's git folders are told");
    assert!(!told.iter().any(|dir| dir == scene.clone.to_string_lossy().as_ref()), "{told:?}");
}

#[test]
fn an_agent_that_does_not_say_it_takes_the_field_is_sent_none() {
    let scene = Scene::make("no-capability");
    for capabilities in [json!({}), json!({"sessionCapabilities": {"resume": {}}}), json!({"sessionCapabilities": {"additionalDirectories": null}})] {
        let talk = begun(&scene.task, capabilities.clone(), options(true));
        let new = request_of(&talk, "session/new");
        assert!(new["params"].get("additionalDirectories").is_none(), "{capabilities}: {new}");
    }
}

#[test]
fn a_clone_and_a_folder_that_is_none_are_sent_none() {
    // A clone's own `.git` is a folder inside the folder the agent works in, and it is the agent's to write already.
    let scene = Scene::make("clone");
    let talk = begun(&scene.clone, takes_dirs(), options(true));
    assert!(request_of(&talk, "session/new")["params"].get("additionalDirectories").is_none());
    // A folder that is no repository at all (the tests' own `/work/project` is not even there).
    let talk = begun(Path::new("/work/project"), takes_dirs(), options(true));
    assert!(request_of(&talk, "session/new")["params"].get("additionalDirectories").is_none());
}

#[test]
fn a_folder_inside_a_worktree_is_told_the_git_dirs_of_that_worktree() {
    // An agent may be started in a folder below the Worktree's root: it commits to the same git folders.
    let scene = Scene::make("below");
    let below = scene.task.join("crates/app");
    std::fs::create_dir_all(&below).unwrap();
    let talk = begun(&below, takes_dirs(), options(true));
    assert_eq!(request_of(&talk, "session/new")["params"]["additionalDirectories"], scene.roots());
}

#[test]
fn a_file_that_names_no_folder_is_told_nothing_and_the_start_goes_on() {
    let scene = Scene::make("stale");
    std::fs::write(scene.task.join(".git"), "gitdir: /nowhere/at/all\n").unwrap();
    let talk = begun(&scene.task, takes_dirs(), options(true));
    assert!(request_of(&talk, "session/new")["params"].get("additionalDirectories").is_none());
    std::fs::write(scene.task.join(".git"), "this is not what git writes\n").unwrap();
    let talk = begun(&scene.task, takes_dirs(), options(true));
    assert!(request_of(&talk, "session/new")["params"].get("additionalDirectories").is_none());
}

#[test]
fn session_load_and_session_resume_of_a_task_are_told_the_same_folders() {
    let scene = Scene::make("back");
    // The agent can load: `session/load`, with the complete list again (the list of a loaded session is what the request says).
    let talk = begun(&scene.task, takes_dirs(), Options { resume: Some("old".into()), ..options(true) });
    let load = request_of(&talk, "session/load");
    assert_eq!(load["params"]["additionalDirectories"], scene.roots(), "{load}");
    // The agent can only go on from it: `session/resume`.
    let capabilities = json!({"sessionCapabilities": {"additionalDirectories": {}, "resume": {}}});
    let talk = begun(&scene.task, capabilities, Options { resume: Some("old".into()), ..options(true) });
    let resume = request_of(&talk, "session/resume");
    assert_eq!(resume["params"]["additionalDirectories"], scene.roots(), "{resume}");
}

#[test]
fn the_recorded_claude_and_codex_handshakes_say_they_take_the_field_and_are_told_it() {
    // The words of the real agents (`wires/*-handshake.jsonl`), not words that somebody made up: both advertise it in `sessionCapabilities`.
    for name in ["claude-0.99.0-handshake", "codex-2.3.0-handshake"] {
        let wire = super::cassette::Cassette::load(name);
        let hello = wire
            .lines
            .iter()
            .filter(|line| line.d == '<')
            .filter_map(|line| serde_json::from_str::<Value>(&line.text).ok())
            .find(|value| value["id"] == 1)
            .unwrap_or_else(|| panic!("{name} has no answer to initialize"));
        let capabilities = hello["result"]["agentCapabilities"].clone();
        let scene = Scene::make("recorded");
        let talk = begun(&scene.task, capabilities, options(true));
        let new = request_of(&talk, "session/new");
        assert_eq!(new["params"]["additionalDirectories"], scene.roots(), "{name}: {new}");
    }
}

// ---- the folders that the line adds (`--add-dir`, `Add folder…` in the Thread's menu) ----------------------------------------------------------------------------

/// A Thread whose line named `added` (`--add-dir`), in `cwd`, of an agent that said `capabilities`.
fn begun_with_added(cwd: &Path, added: &[&Path], capabilities: Value, options: Options) -> Talk {
    crate::acp::options::remember_parsed_dirs(added.iter().map(|dir| dir.to_path_buf()).collect());
    begun(cwd, capabilities, options)
}

#[test]
fn a_folder_that_the_person_added_is_told_to_an_agent_that_takes_the_field() {
    let scene = Scene::make("added");
    let shared = scene.base.join("shared");
    std::fs::create_dir_all(&shared).unwrap();
    // A folder that is no Worktree has no git folders to tell: the folder that was added is all there is.
    let talk = begun_with_added(&scene.clone, &[shared.as_path()], takes_dirs(), options(true));
    assert_eq!(request_of(&talk, "session/new")["params"]["additionalDirectories"], json!([shared.to_string_lossy()]));
    // Under a Worktree it comes after the git folders that a commit there writes.
    let talk = begun_with_added(&scene.task, &[shared.as_path()], takes_dirs(), options(true));
    assert_eq!(request_of(&talk, "session/new")["params"]["additionalDirectories"], json!([scene.admin.to_string_lossy(), scene.common().to_string_lossy(), shared.to_string_lossy()]));
}

#[test]
fn a_folder_that_is_added_is_never_told_to_an_agent_that_does_not_say_it_takes_the_field() {
    let scene = Scene::make("added-no-capability");
    let shared = scene.base.join("shared");
    for capabilities in [json!({}), json!({"sessionCapabilities": {"resume": {}}})] {
        let talk = begun_with_added(&scene.clone, &[shared.as_path()], capabilities.clone(), options(true));
        assert!(request_of(&talk, "session/new")["params"].get("additionalDirectories").is_none(), "{capabilities}");
    }
}

#[test]
fn the_folder_the_agent_works_in_and_a_folder_named_twice_are_told_once_or_not_at_all() {
    let scene = Scene::make("added-twice");
    let shared = scene.base.join("shared");
    let talk = begun_with_added(&scene.clone, &[scene.clone.as_path()], takes_dirs(), options(true));
    assert!(request_of(&talk, "session/new")["params"].get("additionalDirectories").is_none(), "its own folder is its own already");
    let talk = begun_with_added(&scene.clone, &[shared.as_path(), shared.as_path()], takes_dirs(), options(true));
    assert_eq!(request_of(&talk, "session/new")["params"]["additionalDirectories"], json!([shared.to_string_lossy()]));
}

#[test]
fn a_session_that_is_gone_back_to_is_told_the_added_folder_as_well() {
    let scene = Scene::make("added-back");
    let shared = scene.base.join("shared");
    // An agent that can load goes back with `session/load` (the list of a loaded session is what the request says), one that can only go on with `session/resume`: both are told it.
    let talk = begun_with_added(&scene.clone, &[shared.as_path()], takes_dirs(), Options { resume: Some("old".into()), ..options(true) });
    assert_eq!(request_of(&talk, "session/load")["params"]["additionalDirectories"], json!([shared.to_string_lossy()]));
    let capabilities = json!({"sessionCapabilities": {"additionalDirectories": {}, "resume": {}}});
    let talk = begun_with_added(&scene.clone, &[shared.as_path()], capabilities, Options { resume: Some("old".into()), ..options(true) });
    assert_eq!(request_of(&talk, "session/resume")["params"]["additionalDirectories"], json!([shared.to_string_lossy()]));
}

#[test]
fn the_line_names_the_folders_by_absolute_path_and_the_engine_is_given_them_once() {
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
    let shared = std::env::temp_dir().join("cursio-added-folder");
    let line = format!("--add-dir {0} --add-dir {0} -- claude", shared.display());
    crate::acp::parse_args(&words(&line), false, false, 80).expect("a line with a folder that is added");
    assert_eq!(crate::acp::options::take_parsed_dirs(), vec![shared], "a folder that is named twice is one");
    assert!(crate::acp::options::take_parsed_dirs().is_empty(), "and what was taken is not given to another engine");
    let error = crate::acp::parse_args(&words("--add-dir relative/docs -- claude"), false, false, 80).unwrap_err();
    assert!(error.contains("absolute") && error.contains("relative/docs"), "{error}");
}
