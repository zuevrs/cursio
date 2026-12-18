//! The folders that a Project is given besides its own, on a Windows disk: the tests of `standing_tests` and `store_tests` that make a link are run by a Unix only. Here the link is one that an
//! account of Windows can make with no right of its own, a junction to a folder, and a folder is told in the other letters that Windows does not tell apart. Real folders in a scratch place; no
//! share and no other computer is looked at. A folder whose path is longer than old programs of Windows can hold is a folder like any other.

use super::Folder;
use super::fixtures::Scene;
use super::standing::{Refused, Standing, admit, look};
use super::store::ID_WORD;
use std::path::{Path, PathBuf};

fn id(n: usize) -> String {
    format!("{ID_WORD}{n:032x}")
}

/// A link at `at` to the folder `to`, as an account makes one with no right of its own: a junction, where a symbolic link is refused.
fn link(to: &Path, at: &Path) {
    crate::os_fs::link_folder(to, at).expect("a link to a folder needs no right: a junction where a symbolic link is refused");
}

fn admitted(scene: &Scene, listed: &[Folder], chosen: &Path) -> Result<Folder, Refused> {
    admit(&scene.project, listed, chosen, None, id(listed.len() + 1), 5)
}

#[test]
fn a_junction_to_a_folder_is_added_as_the_folder_that_it_leads_to_and_the_name_that_was_chosen_is_kept() {
    let scene = Scene::new("win-alias");
    // The place as the system says it: the folder is made with a `/` in its name, and the system has a `\` there.
    let web = crate::os_fs::canonical(scene.folder("data/web")).unwrap();
    let alias = scene.top.join("shop").join("web-link");
    link(&web, &alias);
    let folder = admitted(&scene, &[], &alias).unwrap();
    assert_eq!(folder.path, web.to_str().unwrap(), "what is kept is where the folder really lies");
    assert_eq!(folder.chosen, alias.to_str().unwrap(), "and what the person chose is kept beside it, so that the page can say both");
    assert!(folder.folder.is_some(), "the volume says which folder it is: the number that Windows gives it");
    assert_eq!(look(&folder), Standing::Here(web.clone()));
    std::fs::remove_dir(&alias).unwrap();
    assert_eq!(look(&folder), Standing::Here(web), "the folder is where it was, whether or not the link to it is");
}

#[test]
fn another_name_for_the_project_by_a_junction_is_the_project() {
    let scene = Scene::new("win-own-link");
    let alias = scene.top.join("app-link");
    link(&scene.project, &alias);
    assert_eq!(admitted(&scene, &[], &alias), Err(Refused::ProjectItself));
    assert_eq!(admitted(&scene, &[], &alias.join(".git").join("..")), Err(Refused::ProjectItself), "however it is spelled");
}

#[test]
fn a_folder_that_is_added_twice_by_a_junction_or_in_other_letters_is_one() {
    let scene = Scene::new("win-twice");
    let web = scene.folder("shop/web");
    let first = admitted(&scene, &[], &web).unwrap();
    let listed = [first.clone()];
    let alias = scene.top.join("web-link");
    link(&web, &alias);
    assert_eq!(admitted(&scene, &listed, &alias), Err(Refused::Already(first.id.clone())), "a link to it is it");
    let letters = scene.top.join("SHOP").join("WEB");
    assert_eq!(admitted(&scene, &listed, &letters), Err(Refused::Already(first.id.clone())), "the other letters of the names are the same folder: {letters:?}");
    let slashes = PathBuf::from(web.to_string_lossy().replace('\\', "/"));
    assert_eq!(admitted(&scene, &listed, &slashes), Err(Refused::Already(first.id.clone())), "and so are the other slashes: {slashes:?}");
    let inside = alias.join("src");
    std::fs::create_dir_all(&inside).unwrap();
    assert_eq!(admitted(&scene, &listed, &inside), Err(Refused::InsideOther(first.path.clone())), "a folder in it, reached through the link, is in it");
}

#[test]
fn a_junction_that_takes_the_place_of_a_folder_is_followed_to_where_it_leads() {
    let scene = Scene::new("win-swapped-link");
    let web = scene.folder("shop/web");
    let folder = admitted(&scene, &[], &web).unwrap();
    let other = scene.folder("elsewhere/secret");
    std::fs::remove_dir_all(&web).unwrap();
    link(&other, &web);
    assert_eq!(look(&folder), Standing::Changed, "the place leads to a folder that nobody chose");
    // The same folder, moved away with a link left where it stood, is the same folder.
    std::fs::remove_dir(&web).unwrap();
    assert!(other.join("README").exists(), "taking the link away takes the link and not the folder it led to");
    std::fs::rename(&other, &web).unwrap();
    let kept = admitted(&scene, &[], &web).unwrap();
    let moved = scene.top.join("elsewhere").join("moved-web");
    std::fs::rename(&web, &moved).unwrap();
    link(&moved, &web);
    assert_eq!(look(&kept), Standing::Here(moved), "what the system calls it is the same");
}

#[test]
fn a_project_is_found_by_a_junction_to_its_folder_too() {
    let scene = Scene::new("win-project-link");
    let added = scene.add("shop/web");
    let alias = scene.top.join("app-link");
    link(&scene.project, &alias);
    let seen = scene.store().read();
    assert!(seen.folders_of("", &alias).is_empty(), "the words of the place do not say it");
    assert_eq!(seen.folders_for("", &alias), [added], "the place that the link leads to does");
}

#[test]
fn a_folder_whose_path_is_past_the_old_limit_is_added_found_where_it_lies_and_is_one_when_added_twice() {
    let scene = Scene::new("win-deep");
    let mut chosen = scene.top.join("elsewhere");
    // Six folders of forty letters: the path is far past the 260 characters that old programs of Windows can hold.
    for n in 1..=6 {
        chosen = chosen.join(format!("{}{n}", "d".repeat(40)));
    }
    std::fs::create_dir_all(&chosen).unwrap();
    std::fs::write(chosen.join("README"), "x\n").unwrap();
    assert!(chosen.to_string_lossy().chars().count() > 300, "the way to the folder is long: {chosen:?}");
    let folder = admitted(&scene, &[], &chosen).unwrap();
    assert!(folder.folder.is_some(), "the volume says which folder it is, however long the way to it is");
    assert!(matches!(look(&folder), Standing::Here(_)), "the folder is found where it lies");
    assert_eq!(admitted(&scene, std::slice::from_ref(&folder), &chosen), Err(Refused::Already(folder.id.clone())), "and told again it is the same folder");
    std::fs::remove_dir_all(&chosen).unwrap();
    assert_eq!(look(&folder), Standing::Missing, "taken away, it is gone");
}
