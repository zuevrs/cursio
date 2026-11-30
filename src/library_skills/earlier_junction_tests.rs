//! The links that Cursio puts in an agent's folder of skills, as a Windows makes them: an account that may make no symbolic link is given a junction
//! (`os_fs::link_folder`), and a junction is a link to a folder that is there; it leads nowhere when the folder is taken away after. `earlier_library_tests` and
//! the tests of `library_skills` make their links with `symlink`, which such an account is refused, so each of them is run here with the link this account is given.
//! Every link is made in a folder of the test's own; no agent's real folder is looked at.

use super::*;
use crate::os_fs::link_folder;
use crate::testkit::scratch::Scratch;

/// This window's library with the built-in skill made in it, the folders of the agents under a home of the test's own (Claude Code is here, its folder of skills
/// is made), and the scratch folder, where the libraries of other windows are put.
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

fn install(library: &Library, folders: &Folders) -> Plan {
    skills_plan(library, Agent::Claude, folders, &["cursio".to_string()], false)
}

fn take_out(library: &Library, folders: &Folders) -> Plan {
    skills_plan(library, Agent::Claude, folders, &["cursio".to_string()], true)
}

/// A link at `link` to a skill that stands in the folder `target`, which is made for it; with `there` false the folder is taken away after, which is how a link
/// comes to lead nowhere where a link to a folder that is not there is not made.
fn link_to(target: &Path, link: &Path, there: bool) {
    std::fs::create_dir_all(target).unwrap();
    std::fs::write(target.join("SKILL.md"), "theirs").unwrap();
    link_folder(target, link).unwrap_or_else(|error| panic!("no link to {} was made: {error}", target.display()));
    if !there {
        std::fs::remove_dir_all(target).unwrap();
    }
}

fn is_a_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

#[test]
fn a_link_to_the_library_of_a_window_that_is_gone_is_made_again_to_this_one_and_says_so() {
    let (root, library, folders, dir) = world("earlier-junction-gone");
    let link = dir.join("cursio");
    // The window's folder was thrown away: nothing is at the end of the link.
    link_to(&root.join("gone-cursio-window/home/library/skills/cursio"), &link, false);
    assert!(is_a_link(&link) && !link.exists(), "a link that leads nowhere");
    assert_eq!(state_in(&library, &dir, "cursio"), State::Not, "the agent has nothing from a link that leads nowhere");

    let plan = install(&library, &folders);
    assert!(matches!(&plan.steps[..], [Step::Relink { .. }]), "{:?}", plan.steps);
    assert!(plan.changes() && !plan.left_alone() && plan.touches().contains(&link), "{plan:?}");
    // The dry run says what would be done and does nothing.
    let dry = plan.text();
    assert!(dry.iter().any(|line| line.text.contains("would re-link") && !line.bad), "{dry:?}");
    assert!(is_a_link(&link) && !link.exists(), "a dry run leaves the old link");

    let lines = apply(&plan);
    assert!(lines.iter().all(|line| !line.bad), "no failure: {lines:?}");
    assert!(lines.iter().any(|line| line.text.contains("re-linked: the old link led to a library that is gone")), "{lines:?}");
    assert_eq!(state_in(&library, &dir, "cursio"), State::Installed);
    assert!(link.join("SKILL.md").is_file(), "the link leads to this library's copy now");
    let again = install(&library, &folders);
    assert!(matches!(&again.steps[..], [Step::Keep { .. }]), "nothing is left to do: {:?}", again.steps);
}

#[test]
fn a_link_to_another_cursios_copy_that_is_still_there_is_left_alone_and_is_no_fault() {
    let (root, library, folders, dir) = world("earlier-junction-there");
    let link = dir.join("cursio");
    let theirs = root.join("other-cursio/library/skills/cursio");
    link_to(&theirs, &link, true);
    let State::Different(why) = state_in(&library, &dir, "cursio") else { panic!("another Cursio's copy is not how a skill stands here") };
    assert!(why.contains("another Cursio's copy"), "{why}");

    let plan = install(&library, &folders);
    assert!(matches!(&plan.steps[..], [Step::Refuse { cause: Refusal::LeftAlone, .. }]), "{:?}", plan.steps);
    assert!(plan.left_alone() && !plan.changes());
    let lines = apply(&plan);
    assert!(lines.iter().all(|line| line.bad && line.text.contains("left alone")), "{lines:?}");
    assert!(is_a_link(&link));
    assert_eq!(std::fs::read_to_string(theirs.join("SKILL.md")).unwrap(), "theirs");
    // Taking Cursio out leaves it too: it is not a link of this library's, and what it leads to is not touched.
    let removal = take_out(&library, &folders);
    assert!(matches!(&removal.steps[..], [Step::Refuse { cause: Refusal::LeftAlone, .. }]), "{:?}", removal.steps);
    assert!(apply(&removal).iter().all(|line| line.bad));
    assert!(is_a_link(&link));
    assert_eq!(std::fs::read_to_string(theirs.join("SKILL.md")).unwrap(), "theirs");
}

#[test]
fn a_link_that_is_not_shaped_like_a_library_is_the_persons_own_whether_or_not_it_leads_anywhere() {
    let (root, library, folders, dir) = world("earlier-junction-own");
    let link = dir.join("cursio");
    // A folder of the person's, there; the same link where nothing is; a library's shape for another skill; and a folder that is not called `library`.
    let cases = [
        ("there", root.join("x/other"), true),
        ("nowhere", root.join("x/gone"), false),
        ("another skill", root.join("old/library/skills/notes"), true),
        ("another folder", root.join("old/lib/skills/cursio"), true),
    ];
    for (what, target, there) in cases {
        link_to(&target, &link, there);
        let State::Different(why) = state_in(&library, &dir, "cursio") else { panic!("{what}: a link of the person's own is not how a skill stands here") };
        assert!(why.contains("somewhere else"), "{what}: {why}");
        let plan = install(&library, &folders);
        assert!(matches!(&plan.steps[..], [Step::Refuse { cause: Refusal::LeftAlone, .. }]), "{what}: {:?}", plan.steps);
        assert!(plan.left_alone() && !plan.changes(), "{what}");
        assert!(apply(&plan).iter().all(|line| line.bad), "{what}");
        assert!(is_a_link(&link), "{what}: the link is left as it is");
        if there {
            assert_eq!(std::fs::read_to_string(target.join("SKILL.md")).unwrap(), "theirs", "{what}: what it leads to is left as it is");
        }
        crate::os_fs::remove_link(&link).unwrap();
    }
}

#[test]
fn a_link_of_this_librarys_own_that_does_not_lead_to_the_skill_is_a_fault_and_is_taken_away_as_a_link() {
    let (_root, library, folders, dir) = world("earlier-junction-ours");
    let link = dir.join("cursio");
    // This library's own link, whose copy was taken out of the library: Cursio made it, and it is broken.
    link_folder(&library.skill_dir("cursio"), &link).unwrap();
    std::fs::remove_dir_all(library.skill_dir("cursio")).unwrap();
    assert!(matches!(state_in(&library, &dir, "cursio"), State::Different(why) if why.contains("gone")));
    let plan = install(&library, &folders);
    assert!(matches!(&plan.steps[..], [Step::Refuse { cause: Refusal::Fault, .. }]), "{:?}", plan.steps);
    assert!(!plan.left_alone(), "a broken link of Cursio's own is not the agent's own: the first screen says it");
    // Taking Cursio out takes it away, and the folder of skills is as it was.
    let removal = take_out(&library, &folders);
    assert!(matches!(&removal.steps[..], [Step::Unlink { .. }]), "{:?}", removal.steps);
    let lines = apply(&removal);
    assert!(lines.iter().all(|line| !line.bad), "{lines:?}");
    assert!(std::fs::symlink_metadata(&link).is_err(), "the link is gone");
    assert!(dir.is_dir());
}

#[test]
fn a_link_that_leads_into_the_library_is_taken_away_and_the_skill_in_the_library_stays() {
    let (_root, library, folders, dir) = world("earlier-junction-live");
    let link = dir.join("cursio");
    let lines = apply(&install(&library, &folders));
    assert!(lines.iter().all(|line| !line.bad), "{lines:?}");
    assert!(is_a_link(&link) || link.join("SKILL.md").is_file(), "linked or, where no link can be made, copied: {lines:?}");
    assert_eq!(state_in(&library, &dir, "cursio"), State::Installed);
    let skill = library.skill_dir("cursio").join("SKILL.md");
    let text = std::fs::read(&skill).unwrap();
    let lines = apply(&take_out(&library, &folders));
    assert!(lines.iter().all(|line| !line.bad), "{lines:?}");
    assert!(std::fs::symlink_metadata(&link).is_err(), "nothing is left at the place of the link");
    assert_eq!(std::fs::read(&skill).unwrap(), text, "the library's own copy is as it was");
}

#[test]
fn the_old_link_is_taken_away_only_while_it_still_leads_to_a_library_that_is_gone() {
    let (root, library, folders, dir) = world("earlier-junction-recheck");
    let link = dir.join("cursio");
    link_to(&root.join("gone-cursio-window/library/skills/cursio"), &link, false);
    let plan = install(&library, &folders);
    assert!(matches!(&plan.steps[..], [Step::Relink { .. }]));
    // Before its turn comes the person puts a folder of their own where the link was.
    crate::os_fs::remove_link(&link).unwrap();
    std::fs::create_dir_all(&link).unwrap();
    std::fs::write(link.join("SKILL.md"), "mine").unwrap();
    let lines = apply(&plan);
    assert!(lines.iter().any(|line| line.bad), "{lines:?}");
    assert_eq!(std::fs::read_to_string(link.join("SKILL.md")).unwrap(), "mine", "what the person put there is not taken away");
}
