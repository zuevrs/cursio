//! A link in the listing of a folder (`disk::list_with`, `Entry::link`): a symbolic link, and on Windows a junction, is listed as what it is. One that leads to a folder is a folder in the
//! listing (`Entry::dir`, so it opens one level at a time) with where it points in `Entry::target`, unless it leads back to a folder that its listing is in or under: that one would
//! go round for ever, and stays a row that does not open. A link to a file, or to nothing, does not open either. The row of the Files panel is marked by this.

use super::*;
use crate::testkit::odd::Odd;

/// What the listing of `dir` says of the entry `name`: whether it is a folder, and whether it is a link (none when it is not listed).
fn said_of(dir: &Path, name: &str) -> Option<(bool, bool)> {
    list(dir).entries.iter().find(|entry| entry.name == name).map(|entry| (entry.dir, entry.link))
}

/// What the listing of `dir` says of where the entry `name` points (none when it is not listed; `Some(None)` when it points nowhere because it is no link).
fn target_of(dir: &Path, name: &str) -> Option<Option<String>> {
    list(dir).entries.into_iter().find(|entry| entry.name == name).map(|entry| entry.target)
}

// MENDED to the new fact (the choice b5874: a link to a folder opens one level at a time, as a folder does): this test said that a link to a folder is "no folder" in the listing and
// stands after the files, as a file does. It is a folder now, among the folders and in their order, and it is still a link.
#[test]
fn a_link_to_a_folder_is_listed_as_a_folder_that_opens_and_a_link_and_nothing_else_is_a_link() {
    let odd = Odd::new("disk-link-folder");
    let project = odd.project();
    std::fs::create_dir_all(project.join("real").join("inside")).unwrap();
    std::fs::write(project.join("a.txt"), "x").unwrap();
    // A junction on Windows, which asks for no right, and a symbolic link elsewhere: the system calls both a link.
    if !odd.link(&project.join("real"), &project.join("to-real")) {
        return;
    }
    assert_eq!(said_of(&project, "real"), Some((true, false)), "a folder is a folder and no link");
    assert_eq!(said_of(&project, "a.txt"), Some((false, false)), "a file is no link");
    assert_eq!(said_of(&project, "to-real"), Some((true, true)), "a link to a folder opens as a folder does, and says it is a link");
    // It stands among the folders, by its own name, before the files.
    let names: Vec<String> = list(&project).entries.into_iter().map(|entry| entry.name).collect();
    let at = |name: &str| names.iter().position(|listed| listed == name).unwrap_or_else(|| panic!("{name} is listed: {names:?}"));
    assert!(at("real") < at("to-real") && at("to-real") < at("a.txt"), "{names:?}");
    // It is read where it leads, one level: what is in the folder is what the link has in it.
    let inside: Vec<String> = list(&project.join("to-real")).entries.into_iter().map(|entry| entry.name).collect();
    assert_eq!(inside, ["inside"], "the link is opened as the folder it leads to");
    // A link whose end is gone is a link still, and no folder: the row says what the system says, and there is nothing to open.
    std::fs::remove_dir_all(project.join("real")).unwrap();
    assert_eq!(said_of(&project, "to-real"), Some((false, true)));
    assert_eq!(said_of(&project, "real"), None);
}

#[test]
fn a_link_to_a_file_is_a_link_too() {
    let odd = Odd::new("disk-link-file");
    let project = odd.project();
    std::fs::write(project.join("real.txt"), "x").unwrap();
    // Windows makes a link to a file only where Developer Mode is on or the account is an administrator: there this test says so and is left undone.
    if !odd.link(&project.join("real.txt"), &project.join("to-real.txt")) {
        return;
    }
    assert_eq!(said_of(&project, "real.txt"), Some((false, false)));
    assert_eq!(said_of(&project, "to-real.txt"), Some((false, true)));
}

#[test]
fn a_link_says_where_it_leads_as_it_was_written_and_what_is_no_link_says_nothing() {
    let odd = Odd::new("disk-link-target");
    let project = odd.project();
    std::fs::create_dir_all(project.join("real")).unwrap();
    std::fs::write(project.join("a.txt"), "x").unwrap();
    if !odd.link(&project.join("real"), &project.join("to-real")) {
        return;
    }
    let led_to = target_of(&project, "to-real").expect("the link is listed").expect("a link that is read says where it leads");
    assert!(Path::new(&led_to).ends_with("real"), "the target is the place that the link was made for: {led_to}");
    assert_eq!(target_of(&project, "real"), Some(None), "a folder has no target");
    assert_eq!(target_of(&project, "a.txt"), Some(None), "nor has a file");
    // A link that leads nowhere any more still says what was written in it.
    std::fs::remove_dir_all(project.join("real")).unwrap();
    let gone = target_of(&project, "to-real").expect("it is listed still").expect("and it says where it led");
    assert!(Path::new(&gone).ends_with("real"), "{gone}");
}

#[test]
fn a_link_that_leads_back_to_a_folder_it_is_in_or_under_does_not_open_and_one_that_leads_aside_does() {
    let odd = Odd::new("disk-link-loop");
    let project = odd.project();
    std::fs::create_dir_all(project.join("real")).unwrap();
    if odd.link_to_parent(&project).is_none() || !odd.link(&project, &project.join("to-self")) || !odd.link(&project.join("real"), &project.join("to-real")) {
        return;
    }
    assert_eq!(said_of(&project, "to-parent"), Some((false, true)), "a link to the folder above would show the project in the project, for ever");
    assert_eq!(said_of(&project, "to-self"), Some((false, true)), "a link to its own folder goes round at once");
    assert_eq!(said_of(&project, "to-real"), Some((true, true)), "a link to a folder beside is the folder it leads to, and opens");
    // The refused ones are links still, and say where they lead: the row shows it, and it does not open.
    assert!(target_of(&project, "to-parent").flatten().is_some() && target_of(&project, "to-self").flatten().is_some());
}

#[test]
fn a_link_that_leads_back_to_a_folder_the_way_here_went_through_does_not_open_either() {
    let odd = Odd::new("disk-link-round");
    let project = odd.project();
    let (one, two) = (project.join("one"), project.join("two"));
    std::fs::create_dir_all(&one).unwrap();
    std::fs::create_dir_all(&two).unwrap();
    // `one/to-two` leads to `two`, and `two/to-one` leads to `one`: each opens from its own folder, and not for ever.
    if !odd.link(&two, &one.join("to-two")) || !odd.link(&one, &two.join("to-one")) {
        return;
    }
    assert_eq!(said_of(&one, "to-two"), Some((true, true)), "from `one` the way to `two` is new");
    assert_eq!(said_of(&two, "to-one"), Some((true, true)), "and from `two` the way to `one` is");
    // Opened through the link, `two` is a folder under `one`: its link to `one` leads back to where the way began.
    assert_eq!(said_of(&one.join("to-two"), "to-one"), Some((false, true)), "the way here went through `one`, and a link back to it goes round");
    // And the other way round.
    assert_eq!(said_of(&two.join("to-one"), "to-two"), Some((false, true)));
}
