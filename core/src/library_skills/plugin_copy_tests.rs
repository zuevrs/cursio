//! The skill of a plugin, given to an agent as a copy where no link can be made (a Windows account that may make neither a symbolic link nor a junction). The plugin's folder has no
//! mark of Cursio's in it, so a copy of it has none to take along: the copy has to be marked as it is made, or it reads as the person's own folder, is never taken away, and is not
//! told from one when the plugin is turned off or taken away. The refusal is given to `place_skill` as a function, so these say the same on every system.

use super::*;
use crate::testkit::scratch::Scratch;

fn refused(_: &Path, _: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "needs Developer Mode or an administrator on Windows"))
}

/// A library of two views of one plugin, `linear`, that has the skill `triage` (turned on, and turned off), the folders of Claude Code and Codex, and the folder of skills of
/// Claude Code.
fn world(name: &str) -> (Scratch, Library, Library, Folders, PathBuf) {
    let root = Scratch::new(name);
    root.create();
    let plugins = root.join("plugins");
    let skill = plugins.join("linear").join("skills").join("triage");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: triage\ndescription: Triage Linear issues\n---\nSteps to triage.\n").unwrap();
    std::fs::create_dir_all(skill.join("notes")).unwrap();
    std::fs::write(skill.join("notes").join("more.md"), "More steps.\n").unwrap();
    for folder in [".claude", ".codex"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let folders = Folders::under(root.path());
    let on = Library::at(root.join("lib")).with_plugins(&plugins, ["linear"]);
    let off = Library::at(root.join("lib")).with_plugins(&plugins, Vec::<String>::new());
    let dir = folders.skills_dir(Agent::Claude).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    (root, on, off, folders, dir)
}

fn gone(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_err()
}

#[test]
fn a_copy_of_a_plugin_skill_has_the_mark_and_stands_as_set_up() {
    let (_root, on, _off, folders, dir) = world("plugin-copy-state");
    let (target, link) = (target_of(&on, "triage"), dir.join("triage"));
    assert!(target.join("SKILL.md").is_file(), "the skill of the plugin is where the library says it is");

    assert!(matches!(place_skill(&target, &link, true, &refused), Ok(Placed::Copied)));
    assert!(link.join(MARKER).is_file(), "the copy is marked as Cursio's: the plugin's folder has no mark to take along");
    assert_eq!(state_in(&on, &dir, "triage"), State::Installed, "a copy that is the plugin's skill, file for file, is how a skill stands when it is set up");
    let again = skills_plan(&on, Agent::Claude, &folders, &["triage".to_string()], false);
    assert!(matches!(&again.steps[..], [Step::Keep { .. }]), "nothing is left to do: {:?}", again.steps);

    // What the person says in the Library, take it away: the copy goes, and a link is not what is asked for.
    let plan = skills_plan(&on, Agent::Claude, &folders, &["triage".to_string()], true);
    assert!(matches!(&plan.steps[..], [Step::Unlink { .. }]), "{:?}", plan.steps);
    let lines = apply(&plan);
    assert!(lines.iter().all(|line| !line.bad), "{lines:?}");
    assert!(gone(&link), "the copy is taken away");
}

#[test]
fn a_copy_of_a_plugin_skill_that_the_plugin_has_changed_since_is_made_again() {
    let (_root, on, _off, folders, dir) = world("plugin-copy-stale");
    let (target, link) = (target_of(&on, "triage"), dir.join("triage"));
    place_skill(&target, &link, true, &refused).unwrap();

    std::fs::write(target.join("SKILL.md"), "---\nname: triage\ndescription: Triage Linear issues\n---\nNew steps.\n").unwrap();
    assert!(matches!(state_in(&on, &dir, "triage"), State::Different(_)), "a copy that is not today's skill is not how a skill stands");
    let plan = skills_plan(&on, Agent::Claude, &folders, &["triage".to_string()], false);
    assert!(matches!(&plan.steps[..], [Step::Link { .. }]), "a copy that Cursio made is put right by being made again: {:?}", plan.steps);
    let lines = apply(&plan);
    assert!(lines.iter().all(|line| !line.bad), "{lines:?}");
    assert_eq!(std::fs::read_to_string(link.join("SKILL.md")).unwrap(), std::fs::read_to_string(target.join("SKILL.md")).unwrap(), "today's");
    assert_eq!(state_in(&on, &dir, "triage"), State::Installed);
}

#[test]
fn a_folder_of_the_persons_own_that_is_the_plugin_skill_file_for_file_is_left_alone() {
    let (_root, on, off, folders, dir) = world("plugin-copy-own");
    let (target, own) = (target_of(&on, "triage"), dir.join("triage"));
    // The person copied the folder by hand, as a file manager does: it has no mark, and it is theirs.
    crate::library::copy_tree(&target, &own).unwrap();
    assert!(!own.join(MARKER).exists());

    assert!(matches!(state_in(&on, &dir, "triage"), State::Different(_)), "a folder of its own, not a link to the library");
    let plan = skills_plan(&on, Agent::Claude, &folders, &["triage".to_string()], true);
    assert!(matches!(&plan.steps[..], [Step::Refuse { .. }]), "{:?}", plan.steps);
    assert!(apply(&plan).iter().all(|line| line.bad), "nothing is taken away");
    let forgotten = forget_plugin_skills(&off, &folders, "linear");
    let pruned = prune_disabled_plugin_skills(&off, &folders);
    assert!(forgotten.is_empty() && pruned.is_empty(), "{forgotten:?} {pruned:?}");
    assert!(own.join("SKILL.md").is_file() && own.join("notes").join("more.md").is_file(), "the person's folder is as it was");
}

#[test]
fn a_copy_of_a_plugin_skill_goes_when_the_plugin_is_turned_off_and_a_folder_of_the_persons_own_stays() {
    let (root, on, off, folders, dir) = world("plugin-copy-off");
    let target = target_of(&on, "triage");
    let copy = dir.join("triage");
    place_skill(&target, &copy, true, &refused).unwrap();
    // Codex has a folder of the person's own with the same name.
    let codex = folders.skills_dir(Agent::Codex).unwrap();
    std::fs::create_dir_all(codex.join("triage")).unwrap();
    std::fs::write(codex.join("triage").join("SKILL.md"), "mine").unwrap();

    let lines = forget_plugin_skills(&off, &folders, "linear");
    assert!(lines.iter().all(|line| !line.bad), "{lines:?}");
    assert!(gone(&copy), "the copy of a skill of a plugin that is off is not left in the agent's folder: {lines:?}");
    assert_eq!(std::fs::read_to_string(codex.join("triage").join("SKILL.md")).unwrap(), "mine");
    drop(root);
}

#[test]
fn a_copy_of_a_skill_of_a_plugin_that_is_not_enabled_is_taken_away_at_the_start_and_one_of_a_plugin_that_is_enabled_stays() {
    let (_root, on, off, folders, dir) = world("plugin-copy-prune");
    let target = target_of(&on, "triage");
    let copy = dir.join("triage");
    place_skill(&target, &copy, true, &refused).unwrap();

    assert!(prune_disabled_plugin_skills(&on, &folders).is_empty(), "the plugin is on: its skill stays where it was put");
    assert!(copy.join("SKILL.md").is_file());
    let lines = prune_disabled_plugin_skills(&off, &folders);
    assert!(lines.iter().all(|line| !line.bad), "{lines:?}");
    assert!(gone(&copy), "{lines:?}");
}

/// The same on Windows with the real link: where the folder's name has a `%` (which `cmd` would read as a variable, so no junction is made) and the account may make no symbolic link, the
/// copy is what the person is given; an account that may make a link is given one, and there is nothing to see.
#[cfg(windows)]
#[test]
fn where_windows_gives_a_copy_it_is_marked_and_goes_with_the_plugin() {
    let (root, on, off, _folders, _dir) = world("plugin-copy-real");
    let home = root.join("100%");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    let folders = Folders::under(&home);
    let dir = folders.skills_dir(Agent::Claude).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    let link = dir.join("triage");

    let lines = apply(&skills_plan(&on, Agent::Claude, &folders, &["triage".to_string()], false));
    assert!(lines.iter().all(|line| !line.bad), "{lines:?}");
    if std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink() {
        return;
    }
    assert!(link.join(MARKER).is_file(), "a copy that has no mark reads as the person's own: {lines:?}");
    assert_eq!(state_in(&on, &dir, "triage"), State::Installed);
    let lines = forget_plugin_skills(&off, &folders, "linear");
    assert!(gone(&link), "{lines:?}");
}
