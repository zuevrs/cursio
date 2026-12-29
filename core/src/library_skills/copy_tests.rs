//! The skill that is copied where no link can be made (`place_skill`): a Windows account without Developer Mode, where a junction cannot be
//! made either. The refusal is given to `place_skill` as a function, so these say the same on every system and make no link at all.

use super::*;
use crate::testkit::scratch::Scratch;

const NEEDS_PRIVILEGE: &str = "needs Developer Mode or an administrator on Windows";

fn refused(_: &Path, _: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, NEEDS_PRIVILEGE))
}

/// A library with the skill `pdf`, and the folder of skills of an agent that has none yet; the scratch folder goes away with the test.
fn world(name: &str) -> (Scratch, Library, PathBuf) {
    let root = Scratch::new(name);
    root.create();
    let library = Library::at(root.join("lib"));
    library.add_skill("pdf", "Make a PDF", "Step one", false).unwrap();
    let skills = root.join("agent").join("skills");
    std::fs::create_dir_all(&skills).unwrap();
    (root, library, skills)
}

#[test]
fn a_refused_link_is_a_copy_where_that_is_asked_for_and_a_refusal_where_it_is_not() {
    let (_root, library, skills) = world("copy-asked");
    let (target, link) = (library.skill_dir("pdf"), skills.join("pdf"));

    assert!(matches!(place_skill(&target, &link, true, &refused), Ok(Placed::Copied)), "Windows gives a copy of the folder");
    let meta = std::fs::symlink_metadata(&link).unwrap();
    assert!(meta.is_dir() && !meta.file_type().is_symlink(), "a folder of its own, that no agent can tell from a linked one");
    assert_eq!(std::fs::read(link.join("SKILL.md")).unwrap(), std::fs::read(target.join("SKILL.md")).unwrap());
    assert!(link.join(MARKER).is_file(), "with the mark that tells it for Cursio's");
    assert_eq!(state_in(&library, &skills, "pdf"), State::Installed, "a copy that is the library's is how a skill stands when it is set up");

    let other = skills.join("other");
    let error = place_skill(&target, &other, false, &refused).unwrap_err();
    assert_eq!((error.kind(), error.to_string().as_str()), (std::io::ErrorKind::PermissionDenied, NEEDS_PRIVILEGE), "a Unix keeps its failure as it was");
    assert!(std::fs::symlink_metadata(&other).is_err(), "and makes nothing");

    let error = place_skill(&target, &link, true, &refused).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied, "what stands there is not written over");
}

#[test]
fn a_link_that_is_made_is_no_copy_and_a_skill_that_is_not_a_folder_is_not_copied() {
    let (_root, library, skills) = world("copy-not-needed");
    let (target, link) = (library.skill_dir("pdf"), skills.join("pdf"));
    let made = place_skill(&target, &link, true, &|original, link| crate::os_fs::link_folder(original, link)).unwrap();
    assert_eq!(made, Placed::Linked, "a copy is the last of the ways, and a link is made first where one can be");
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert_eq!(copied(&link, &target), Copied::NotOurs, "a link is no copy, though it leads to the same files");

    let file = skills.join("a-file");
    std::fs::write(&file, "x").unwrap();
    assert!(place_skill(&file, &skills.join("to-a-file"), true, &refused).is_err(), "there is no copy of what is not a folder");
    assert!(std::fs::symlink_metadata(skills.join("to-a-file")).is_err());
}

#[test]
fn a_copy_that_cannot_be_made_leaves_nothing_and_says_what_came_first_and_why_the_copy_failed_too() {
    let (_root, library, skills) = world("copy-fails");
    let target = library.skill_dir("pdf");
    // Where the folder of skills is a file, no folder can be made under it.
    let blocked = skills.join("blocked");
    std::fs::write(&blocked, "x").unwrap();
    let error = place_skill(&target, &blocked.join("pdf"), true, &refused).unwrap_err();
    let said = error.to_string();
    assert!(said.starts_with(NEEDS_PRIVILEGE) && said.contains("a copy of the folder could not be made either"), "{said}");
    assert!(std::fs::read_to_string(&blocked).is_ok(), "what was there is as it was");
}

#[test]
fn a_copy_of_the_skill_is_told_from_the_persons_own_folder_and_from_a_copy_the_library_has_left_behind() {
    let (_root, library, skills) = world("copy-states");
    let (target, link) = (library.skill_dir("pdf"), skills.join("pdf"));
    place_skill(&target, &link, true, &refused).unwrap();
    assert_eq!(copied(&link, &target), Copied::Same);

    library.add_skill("pdf", "Make a PDF", "Step one, and a new step two", true).unwrap();
    assert_eq!(copied(&link, &target), Copied::Stale, "the library's skill was changed after it was copied");
    let State::Different(why) = state_in(&library, &skills, "pdf") else { panic!("a stale copy is not how a skill stands when it is set up") };
    assert!(why.contains("is a copy of the skill that is not what the library has today"), "{why}");

    std::fs::write(link.join("notes.txt"), "mine").unwrap();
    assert_eq!(copied(&link, &target), Copied::NotOurs, "a file that the person put in it makes it theirs");
    assert!(matches!(state_in(&library, &skills, "pdf"), State::Different(why) if why.contains("a folder of its own")));

    let own = skills.join("own");
    std::fs::create_dir(&own).unwrap();
    std::fs::write(own.join("SKILL.md"), "mine").unwrap();
    assert_eq!(copied(&own, &target), Copied::NotOurs, "a folder with no mark of Cursio's is the person's");
}

#[test]
fn a_file_the_person_changed_in_a_copy_makes_it_theirs_and_neither_set_up_nor_take_out_touches_it() {
    let root = Scratch::new("copy-edited");
    root.create();
    let library = Library::at(root.join("lib"));
    library.add_skill("pdf", "Make a PDF", "Step one", false).unwrap();
    std::fs::create_dir_all(root.join(".claude")).unwrap();
    let folders = Folders::under(root.path());
    let skills = folders.skills_dir(Agent::Claude).unwrap();
    std::fs::create_dir_all(&skills).unwrap();
    let (target, link) = (library.skill_dir("pdf"), skills.join("pdf"));
    place_skill(&target, &link, true, &refused).unwrap();
    assert!(link.join(WRITTEN).is_file(), "the copy says what it was written with");
    assert_eq!(copied(&link, &target), Copied::Same, "and that file is none of the skill's");

    // The person mends the skill where the agent reads it, and the library's own skill moves on meanwhile.
    let as_written = std::fs::read(link.join("SKILL.md")).unwrap();
    std::fs::write(link.join("SKILL.md"), "Step one, as I like it").unwrap();
    library.add_skill("pdf", "Make a PDF", "Step one, and a new step two", true).unwrap();
    assert_eq!(copied(&link, &target), Copied::NotOurs, "a change of theirs makes the copy theirs");
    assert!(matches!(state_in(&library, &skills, "pdf"), State::Different(why) if why.contains("a folder of its own")));
    for remove in [false, true] {
        let plan = skills_plan(&library, Agent::Claude, &folders, &["pdf".to_string()], remove);
        assert!(matches!(&plan.steps[0], Step::Refuse { .. }), "remove {remove}: {:?}", plan.steps);
        apply(&plan);
        assert_eq!(std::fs::read_to_string(link.join("SKILL.md")).unwrap(), "Step one, as I like it", "remove {remove}: their change is still there");
    }

    // A file put back as it was written is no change: the library's skill has moved on from the copy, and the copy is put right as it was.
    std::fs::write(link.join("SKILL.md"), &as_written).unwrap();
    assert_eq!(copied(&link, &target), Copied::Stale, "nothing of theirs is left in it");
    // A copy that is the library's skill file for file is the same, whoever brought it there.
    std::fs::write(link.join("SKILL.md"), std::fs::read(target.join("SKILL.md")).unwrap()).unwrap();
    assert_eq!(copied(&link, &target), Copied::Same);
}

#[test]
fn a_copy_left_as_written_is_stale_when_the_library_moves_on_and_one_made_before_the_record_is_told_by_the_library_alone() {
    let (root, library, skills) = world("copy-no-record");
    let (target, link) = (library.skill_dir("pdf"), skills.join("pdf"));
    place_skill(&target, &link, true, &refused).unwrap();
    // A touch that writes the same bytes is no change.
    std::fs::write(link.join("SKILL.md"), std::fs::read(link.join("SKILL.md")).unwrap()).unwrap();
    library.add_skill("pdf", "Make a PDF", "Step one, and a new step two", true).unwrap();
    assert_eq!(copied(&link, &target), Copied::Stale, "nobody changed the copy: the library did");

    std::fs::remove_file(link.join(WRITTEN)).unwrap();
    std::fs::write(link.join("SKILL.md"), "mine").unwrap();
    assert_eq!(copied(&link, &target), Copied::Stale, "a copy with no record has nothing to tell its owner's change by, and is put right as it always was");

    // A skill with no mark of its own, as a plugin's has none, is given one that says where it came from, and the record covers that file as well.
    let plugin = root.join("plugin").join("deploy");
    std::fs::create_dir_all(&plugin).unwrap();
    std::fs::write(plugin.join("SKILL.md"), "Deploy").unwrap();
    let copy = skills.join("deploy");
    place_skill(&plugin, &copy, true, &refused).unwrap();
    assert_eq!(copied(&copy, &plugin), Copied::Same);
    std::fs::write(copy.join("SKILL.md"), "Deploy my way").unwrap();
    std::fs::write(plugin.join("SKILL.md"), "Deploy, new").unwrap();
    assert_eq!(copied(&copy, &plugin), Copied::NotOurs, "their change to a plugin's copy is theirs");
    std::fs::write(copy.join("SKILL.md"), "Deploy").unwrap();
    assert_eq!(copied(&copy, &plugin), Copied::Stale, "put back as it was written, it is a copy that the plugin has moved on from");
}

#[test]
fn set_up_again_puts_a_stale_copy_right_and_take_out_removes_a_copy_that_cursio_made_and_nothing_else() {
    let root = Scratch::new("copy-plans");
    root.create();
    let library = Library::at(root.join("lib"));
    library.add_skill("pdf", "Make a PDF", "Step one", false).unwrap();
    std::fs::create_dir_all(root.join(".claude")).unwrap();
    let folders = Folders::under(root.path());
    let skills = folders.skills_dir(Agent::Claude).unwrap();
    std::fs::create_dir_all(&skills).unwrap();
    let (target, link) = (library.skill_dir("pdf"), skills.join("pdf"));
    place_skill(&target, &link, true, &refused).unwrap();

    let again = skills_plan(&library, Agent::Claude, &folders, &["pdf".to_string()], false);
    assert!(matches!(&again.steps[0], Step::Keep { why, .. } if why == "already linked"), "a copy that is the library's is set up");

    library.add_skill("pdf", "Make a PDF", "Step one, and a new step two", true).unwrap();
    let again = skills_plan(&library, Agent::Claude, &folders, &["pdf".to_string()], false);
    assert!(matches!(&again.steps[0], Step::Link { .. }), "a stale copy is made again: {:?}", again.steps);
    assert!(apply(&again).iter().all(|line| !line.bad));
    assert_eq!(state_in(&library, &skills, "pdf"), State::Installed, "what stands there is today's skill, copied or linked as the system lets");
    assert!(std::fs::read_to_string(link.join("SKILL.md")).unwrap().contains("a new step two"));

    // A copy is taken away as a link is, and what it was copied from stays.
    std::fs::remove_dir_all(&link).unwrap();
    place_skill(&target, &link, true, &refused).unwrap();
    let out = skills_plan(&library, Agent::Claude, &folders, &["pdf".to_string()], true);
    assert!(matches!(&out.steps[0], Step::Unlink { .. }), "{:?}", out.steps);
    let lines = apply(&out);
    assert!(lines.iter().all(|line| !line.bad) && lines[0].text.contains("took away the copy"), "{lines:?}");
    assert!(std::fs::symlink_metadata(&link).is_err());
    assert!(library.skill("pdf").is_ok(), "the library's skill is as it was");

    // A folder of the person's own, with the same name, is neither written over nor taken away.
    std::fs::create_dir(&link).unwrap();
    std::fs::write(link.join("SKILL.md"), "mine").unwrap();
    for remove in [false, true] {
        let plan = skills_plan(&library, Agent::Claude, &folders, &["pdf".to_string()], remove);
        assert!(matches!(&plan.steps[0], Step::Refuse { .. }), "remove {remove}: {:?}", plan.steps);
    }
    assert_eq!(std::fs::read_to_string(link.join("SKILL.md")).unwrap(), "mine");
}

#[test]
fn a_folder_of_the_persons_own_that_is_file_for_file_the_skill_is_not_a_copy_that_cursio_made_and_is_never_taken_away() {
    let root = Scratch::new("copy-own-identical");
    root.create();
    let library = Library::at(root.join("lib"));
    library.add_skill("pdf", "Make a PDF", "Step one", false).unwrap();
    // A skill that was put into the library by hand has no mark of Cursio's, and a folder of the person's can be file for file the same as it.
    let by_hand = library.skill_dir("hand");
    std::fs::create_dir_all(&by_hand).unwrap();
    std::fs::write(by_hand.join("SKILL.md"), "---\nname: hand\ndescription: By hand\n---\nBody\n").unwrap();
    std::fs::create_dir_all(root.join(".claude")).unwrap();
    let folders = Folders::under(root.path());
    let skills = folders.skills_dir(Agent::Claude).unwrap();
    std::fs::create_dir_all(&skills).unwrap();

    // The person's own clone of a skill's repository: the library's files, and a `.git` that no copy of Cursio's has (`copy_tree` leaves it out, and `tree_of` does not count it).
    let (target, clone) = (library.skill_dir("pdf"), skills.join("pdf"));
    crate::library::copy_tree(&target, &clone).unwrap();
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::write(clone.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    assert_eq!(copied(&clone, &target), Copied::NotOurs, "a folder with a git of its own is the person's, whatever its files are");
    // The same where the git is deeper in the folder.
    std::fs::remove_dir_all(clone.join(".git")).unwrap();
    std::fs::create_dir_all(clone.join("scripts/.git")).unwrap();
    std::fs::write(clone.join("scripts/.git/HEAD"), "ref: refs/heads/main\n").unwrap();
    assert_eq!(copied(&clone, &target), Copied::NotOurs, "a git of a folder inside it too");
    std::fs::remove_dir_all(clone.join("scripts/.git")).unwrap();
    assert_eq!(copied(&clone, &target), Copied::Same, "and with no git in it a copy that is the library's file for file is the copy that Cursio made");
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::write(clone.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();

    // A folder without the mark of Cursio's: the person's own, though its files are the library's.
    let (hand, own) = (library.skill_dir("hand"), skills.join("hand"));
    crate::library::copy_tree(&hand, &own).unwrap();
    assert!(!own.join(MARKER).exists(), "the premise: there is no mark to copy");
    assert_eq!(copied(&own, &hand), Copied::NotOurs, "no mark of Cursio's: the person's own folder");

    // Neither is written over or taken away, by the plain plan or by the taking out.
    for name in ["pdf", "hand"] {
        for remove in [false, true] {
            let plan = skills_plan(&library, Agent::Claude, &folders, &[name.to_string()], remove);
            assert!(matches!(&plan.steps[..], [Step::Refuse { .. }]), "{name}, remove {remove}: {:?}", plan.steps);
            assert!(apply(&plan).iter().all(|line| line.bad), "{name}, remove {remove}");
        }
    }
    assert_eq!(std::fs::read_to_string(clone.join(".git/HEAD")).unwrap(), "ref: refs/heads/main\n", "the clone is there with its git");
    assert!(clone.join("SKILL.md").is_file() && own.join("SKILL.md").is_file(), "both folders are as they were");
}
