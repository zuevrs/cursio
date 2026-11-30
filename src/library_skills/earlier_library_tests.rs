//! The links that earlier Cursio windows left in an agent's folder of skills (`earlier_library`): one that leads to the library of a window that is gone is made again to this
//! library's copy without a question, one whose copy is still there is another Cursio's and stays, and one that is not shaped like a library's skill is the person's own and stays.
//! Every link here is made in a folder of the test's own; no agent's real folder is looked at.

// The links of these tests are symbolic links, which a Unix gives and an account of Windows may be refused, so the tests that make one (and what only they use) are a Unix's: Windows would
// count them unused. `earlier_junction_tests` runs each of them on Windows with the link that an account is given there. The test of the names makes no link, and runs on every system.
use super::*;
use crate::testkit::scratch::Scratch;

/// This window's library with the built-in skill made in it, the folders of the agents under a home of the test's own (Claude Code is here, its folder of skills is made), and the
/// scratch folder, where the libraries of other windows are put.
fn world(name: &str) -> (Scratch, Library, Folders, PathBuf) {
    let root = Scratch::new(name);
    root.create();
    let library = Library::at(root.join("library"));
    library.ensure_builtin_skill("cursio").expect("the built-in skill");
    let folders = Folders::under(root.path());
    let dir = folders.skills_dir(Agent::Claude).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    (root, library, folders, dir)
}

#[cfg(unix)]
fn install(library: &Library, folders: &Folders) -> Plan {
    skills_plan(library, Agent::Claude, folders, &["cursio".to_string()], false)
}

/// A copy of the skill in another Cursio's library, as that window left it.
#[cfg(unix)]
fn copy_in(library_of_another: &Path) -> PathBuf {
    let skill = library_of_another.join("skills/cursio");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "theirs").unwrap();
    skill
}

#[cfg(unix)]
#[test]
fn a_link_to_the_library_of_a_window_that_is_gone_is_made_again_to_this_one_and_says_so() {
    let (root, library, folders, dir) = world("earlier-gone");
    // The window's folder was thrown away: nothing is at the end of the link.
    let old = root.join("gone-cursio-window/home/library/skills/cursio");
    std::os::unix::fs::symlink(&old, dir.join("cursio")).unwrap();
    assert_eq!(state_in(&library, &dir, "cursio"), State::Not, "the agent has nothing from a link that leads nowhere");

    let plan = install(&library, &folders);
    assert!(matches!(&plan.steps[..], [Step::Relink { .. }]), "{:?}", plan.steps);
    assert!(plan.changes() && !plan.left_alone() && plan.touches().contains(&dir.join("cursio")), "{plan:?}");
    // The dry run says what would be done and does nothing.
    let dry = plan.text();
    assert!(dry.iter().any(|line| line.text.contains("would re-link") && !line.bad), "{dry:?}");
    assert_eq!(std::fs::read_link(dir.join("cursio")).unwrap(), old, "a dry run leaves the old link");

    let lines = apply(&plan);
    assert!(lines.iter().all(|line| !line.bad), "no failure: {lines:?}");
    assert!(lines.iter().any(|line| line.text.contains("re-linked: the old link led to a library that is gone")), "{lines:?}");
    assert_eq!(std::fs::read_link(dir.join("cursio")).unwrap(), library.skill_dir("cursio"), "the link leads to this library's copy now");
    assert_eq!(state_in(&library, &dir, "cursio"), State::Installed);
    assert!(dir.join("cursio/SKILL.md").is_file());
    let again = install(&library, &folders);
    assert!(matches!(&again.steps[..], [Step::Keep { .. }]), "nothing is left to do: {:?}", again.steps);
}

#[cfg(unix)]
#[test]
fn a_link_with_a_relative_target_is_read_as_the_agent_would_follow_it() {
    let (root, library, folders, dir) = world("earlier-relative");
    // `<home>/.claude/skills/cursio` -> `../../old-cursio-window/library/skills/cursio`: shaped like a library's skill, and nothing there.
    std::os::unix::fs::symlink("../../old-cursio-window/library/skills/cursio", dir.join("cursio")).unwrap();
    assert!(matches!(&install(&library, &folders).steps[..], [Step::Relink { .. }]));
    // The same link where the copy is: it is another Cursio's and stays.
    copy_in(&root.join("old-cursio-window/library"));
    let plan = install(&library, &folders);
    assert!(matches!(&plan.steps[..], [Step::Refuse { cause: Refusal::LeftAlone, .. }]), "{:?}", plan.steps);
}

#[cfg(unix)]
#[test]
fn a_link_to_another_cursios_copy_that_is_still_there_is_left_alone_and_is_no_fault() {
    let (root, library, folders, dir) = world("earlier-there");
    let theirs = copy_in(&root.join("other-cursio/library"));
    std::os::unix::fs::symlink(&theirs, dir.join("cursio")).unwrap();
    let State::Different(why) = state_in(&library, &dir, "cursio") else { panic!("another Cursio's copy is not how a skill stands here") };
    assert!(why.contains("another Cursio's copy"), "{why}");

    let plan = install(&library, &folders);
    assert!(matches!(&plan.steps[..], [Step::Refuse { cause: Refusal::LeftAlone, .. }]), "{:?}", plan.steps);
    assert!(plan.left_alone() && !plan.changes());
    // The command line says it as it always said a thing that is in the way, and nothing of that Cursio's is touched.
    let lines = apply(&plan);
    assert!(lines.iter().all(|line| line.bad && line.text.contains("left alone")), "{lines:?}");
    assert_eq!(std::fs::read_link(dir.join("cursio")).unwrap(), theirs);
    assert_eq!(std::fs::read_to_string(theirs.join("SKILL.md")).unwrap(), "theirs");
    // Taking Cursio out leaves it too: it is not a link of this library's.
    let removal = skills_plan(&library, Agent::Claude, &folders, &["cursio".to_string()], true);
    assert!(matches!(&removal.steps[..], [Step::Refuse { cause: Refusal::LeftAlone, .. }]), "{:?}", removal.steps);
    assert!(apply(&removal).iter().all(|line| line.bad));
    assert_eq!(std::fs::read_link(dir.join("cursio")).unwrap(), theirs);
}

#[cfg(unix)]
#[test]
fn a_link_that_is_not_shaped_like_a_library_is_the_persons_own_whether_or_not_it_leads_anywhere() {
    let (root, library, folders, dir) = world("earlier-own");
    let own = root.join("x/other");
    std::fs::create_dir_all(&own).unwrap();
    let cases = [
        // A folder of the person's, there; the same link where nothing is; a library's shape for another skill; and a folder that is not called `library`.
        ("there", own.clone()),
        ("nowhere", root.join("x/gone")),
        ("another skill", root.join("old/library/skills/notes")),
        ("another folder", root.join("old/lib/skills/cursio")),
    ];
    for (what, target) in cases {
        let link = dir.join("cursio");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let State::Different(why) = state_in(&library, &dir, "cursio") else { panic!("{what}: a link of the person's own is not how a skill stands here") };
        assert!(why.contains("somewhere else"), "{what}: {why}");
        let plan = install(&library, &folders);
        assert!(matches!(&plan.steps[..], [Step::Refuse { cause: Refusal::LeftAlone, .. }]), "{what}: {:?}", plan.steps);
        assert!(plan.left_alone() && !plan.changes(), "{what}");
        assert!(apply(&plan).iter().all(|line| line.bad), "{what}");
        assert_eq!(std::fs::read_link(&link).unwrap(), target, "{what}: the link is left as it is");
    }
}

#[cfg(unix)]
#[test]
fn a_link_of_this_librarys_own_that_does_not_lead_to_the_skill_is_a_fault_and_not_left_alone() {
    let (_root, library, folders, dir) = world("earlier-ours");
    // This library's own link, whose copy was taken out of the library: Cursio made it, and it is broken.
    std::os::unix::fs::symlink(library.skill_dir("cursio"), dir.join("cursio")).unwrap();
    std::fs::remove_dir_all(library.skill_dir("cursio")).unwrap();
    assert!(matches!(state_in(&library, &dir, "cursio"), State::Different(why) if why.contains("gone")));
    let plan = install(&library, &folders);
    assert!(matches!(&plan.steps[..], [Step::Refuse { cause: Refusal::Fault, .. }]), "{:?}", plan.steps);
    assert!(!plan.left_alone(), "a broken link of Cursio's own is not the agent's own: the first screen says it");
    // Taking Cursio out takes it away, as it did.
    let removal = skills_plan(&library, Agent::Claude, &folders, &["cursio".to_string()], true);
    assert!(matches!(&removal.steps[..], [Step::Unlink { .. }]), "{:?}", removal.steps);
}

#[test]
fn a_name_that_no_skill_can_have_and_a_skill_the_library_does_not_have_are_faults() {
    let (_root, library, folders, _dir) = world("earlier-faults");
    // A name of the other kind of path (`..\escape`), and the names that Windows keeps for devices (a skill of such a name is a fault there, and one that the library does not have elsewhere).
    for name in ["../escape", r"..\escape", "no-such-skill", "aux", "nul"] {
        let plan = skills_plan(&library, Agent::Claude, &folders, &[name.to_string()], false);
        assert!(matches!(&plan.steps[..], [Step::Refuse { cause: Refusal::Fault, .. }]), "{name}: {:?}", plan.steps);
        assert!(!plan.left_alone(), "{name}");
    }
}

#[cfg(unix)]
#[test]
fn the_old_link_is_taken_away_only_while_it_still_leads_to_a_library_that_is_gone() {
    let (root, library, folders, dir) = world("earlier-recheck");
    std::os::unix::fs::symlink(root.join("gone-cursio-window/library/skills/cursio"), dir.join("cursio")).unwrap();
    let plan = install(&library, &folders);
    assert!(matches!(&plan.steps[..], [Step::Relink { .. }]));
    // Before its turn comes the person puts a folder of their own where the link was.
    std::fs::remove_file(dir.join("cursio")).unwrap();
    std::fs::create_dir_all(dir.join("cursio")).unwrap();
    std::fs::write(dir.join("cursio/SKILL.md"), "mine").unwrap();
    let lines = apply(&plan);
    assert!(lines.iter().any(|line| line.bad), "{lines:?}");
    assert_eq!(std::fs::read_to_string(dir.join("cursio/SKILL.md")).unwrap(), "mine", "what the person put there is not taken away");
}

#[cfg(unix)]
#[test]
fn a_link_into_a_library_shaped_folder_that_no_cursio_is_named_for_is_the_persons_own_even_when_nothing_is_at_its_end() {
    let (root, library, folders, dir) = world("earlier-unnamed");
    // `~/.claude/skills/cursio` -> `<a place of the person's>/library/skills/cursio`: shaped like a library's skill, nothing there, and Cursio in none of the two names above `library`.
    let own = root.join("x/mine/library/skills/cursio");
    std::os::unix::fs::symlink(&own, dir.join("cursio")).unwrap();
    let State::Different(_) = state_in(&library, &dir, "cursio") else { panic!("a link of the person's own is not how a skill stands here") };
    let plan = install(&library, &folders);
    assert!(matches!(&plan.steps[..], [Step::Refuse { cause: Refusal::LeftAlone, .. }]), "{:?}", plan.steps);
    assert!(plan.left_alone() && !plan.changes());
    assert!(apply(&plan).iter().all(|line| line.bad));
    assert_eq!(std::fs::read_link(dir.join("cursio")).unwrap(), own, "the link is left as it is");
    // The folders that a window keeps its data in are named for Cursio: the data folder (`Cursio` on a Mac, `cursio` elsewhere), and a trial window's `home` in a folder that is.
    for named in [".cursio-trial-r12/home", "Library/Application Support/Cursio", ".local/state/cursio", "elsewhere/CURSIO-copy"] {
        let link = dir.join("cursio");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(root.join("y").join(named).join("library/skills/cursio"), &link).unwrap();
        assert!(matches!(&install(&library, &folders).steps[..], [Step::Relink { .. }]), "{named}: a leftover of a window of Cursio's is made again");
    }
}
