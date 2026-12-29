//! What a chosen folder is on the disk, and what may be chosen: real folders in a scratch place, and the changes that a disk goes through after a folder was approved.

use super::*;
use crate::project_folders::fixtures::{replace_by_another, Scene};
use crate::project_folders::store::ID_WORD;

fn id(n: usize) -> String {
    format!("{ID_WORD}{n:032x}")
}

fn admitted(scene: &Scene, listed: &[Folder], chosen: &Path) -> Result<Folder, Refused> {
    admit(&scene.project, listed, chosen, None, id(listed.len() + 1), 5)
}

#[test]
fn a_folder_is_kept_as_it_really_lies_with_what_the_system_calls_it() {
    let scene = Scene::new("admit");
    let web = scene.folder("shop/web");
    let folder = admitted(&scene, &[], &web).unwrap();
    assert_eq!(folder.path, web.to_str().unwrap());
    assert_eq!(folder.chosen, "", "what was chosen is the place itself");
    assert!(folder.folder.is_some(), "the system numbers a folder");
    assert_eq!(folder.since, 5);
    assert_eq!(look(&folder), Standing::Here(web));
}

#[cfg(unix)]
#[test]
fn a_link_to_a_folder_is_added_as_the_folder_that_it_leads_to_and_the_link_is_kept_as_the_name_that_was_chosen() {
    let scene = Scene::new("alias");
    let web = scene.folder("data/web");
    let alias = scene.top.join("shop").join("web-link");
    crate::project_folders::fixtures::link(&web, &alias);
    let folder = admitted(&scene, &[], &alias).unwrap();
    assert_eq!(folder.path, web.to_str().unwrap(), "what is kept is where the folder really lies");
    assert_eq!(folder.chosen, alias.to_str().unwrap(), "and what the person chose is kept beside it, so that the page can say both");
}

#[test]
fn a_place_that_is_not_there_and_a_file_are_refused() {
    let scene = Scene::new("missing");
    assert_eq!(admitted(&scene, &[], &scene.top.join("nowhere")), Err(Refused::Missing));
    let file = scene.top.join("a-file");
    std::fs::write(&file, "text").unwrap();
    assert_eq!(admitted(&scene, &[], &file), Err(Refused::Missing), "a file is no folder");
}

#[test]
fn the_home_folder_what_holds_it_and_the_root_of_a_disk_are_too_wide() {
    let home = crate::testkit::home::ThrowawayHome::new("project-folders-home");
    let project = home.path().join("work").join("app");
    std::fs::create_dir_all(&project).unwrap();
    for wide in [home.path().to_path_buf(), home.path().parent().unwrap().to_path_buf(), PathBuf::from(std::path::MAIN_SEPARATOR_STR)] {
        assert_eq!(admit(&project, &[], &wide, None, id(1), 1), Err(Refused::TooWide), "{wide:?}");
    }
    let beside = home.path().join("work").join("web");
    std::fs::create_dir_all(&beside).unwrap();
    assert!(admit(&project, &[], &beside, None, id(1), 1).is_ok(), "a folder inside the home folder is as narrow as a folder can be");
}

#[test]
fn the_project_itself_and_what_is_inside_or_around_it_are_not_added() {
    let scene = Scene::new("own");
    assert_eq!(admitted(&scene, &[], &scene.project), Err(Refused::ProjectItself));
    assert_eq!(admitted(&scene, &[], &scene.project.join(".").join("..").join("app")), Err(Refused::ProjectItself), "however it is spelled");
    let inside = scene.project.join("packages").join("ui");
    std::fs::create_dir_all(&inside).unwrap();
    assert_eq!(admitted(&scene, &[], &inside), Err(Refused::InsideProject), "a Thread works in the Project's folder already");
    assert_eq!(admitted(&scene, &[], &scene.top.join("shop")), Err(Refused::HoldsProject), "the folder above would give a Thread whatever lies beside the Project");
}

#[cfg(unix)]
#[test]
fn another_name_for_the_project_is_the_project() {
    let scene = Scene::new("own-link");
    let alias = scene.top.join("app-link");
    crate::project_folders::fixtures::link(&scene.project, &alias);
    assert_eq!(admitted(&scene, &[], &alias), Err(Refused::ProjectItself));
}

#[test]
fn a_folder_that_is_added_twice_by_any_name_is_one() {
    let scene = Scene::new("twice");
    let web = scene.folder("shop/web");
    let first = admitted(&scene, &[], &web).unwrap();
    let listed = [first.clone()];
    let spelled = [PathBuf::from(format!("{}{}", web.display(), std::path::MAIN_SEPARATOR)), web.join("..").join("web"), web.join(".")];
    for name in spelled {
        assert_eq!(admitted(&scene, &listed, &name), Err(Refused::Already(first.id.clone())), "{name:?}");
    }
    #[cfg(unix)]
    {
        let alias = scene.top.join("web-link");
        crate::project_folders::fixtures::link(&web, &alias);
        assert_eq!(admitted(&scene, &listed, &alias), Err(Refused::Already(first.id.clone())), "a link to it is it");
    }
}

#[test]
fn a_folder_inside_or_around_one_that_was_added_is_refused_with_the_one_in_the_way() {
    let scene = Scene::new("nested");
    let web = scene.folder("mono/web");
    let first = admitted(&scene, &[], &web).unwrap();
    let listed = [first.clone()];
    let inside = web.join("src");
    std::fs::create_dir_all(&inside).unwrap();
    assert_eq!(admitted(&scene, &listed, &inside), Err(Refused::InsideOther(first.path.clone())));
    assert_eq!(admitted(&scene, &listed, &scene.top.join("mono")), Err(Refused::HoldsOther(first.path.clone())), "what holds one that was chosen gives more than was chosen");
    let name_that_only_begins_alike = scene.folder("mono/web-two");
    assert!(admitted(&scene, &listed, &name_that_only_begins_alike).is_ok(), "a folder is not inside another that only begins as its name does");
}

#[test]
fn a_project_keeps_at_most_eight_folders_beside_its_own() {
    let scene = Scene::new("most");
    let mut listed: Vec<Folder> = Vec::new();
    for n in 0..MOST_FOLDERS {
        let folder = admitted(&scene, &listed, &scene.folder(&format!("many/f{n}"))).unwrap();
        listed.push(folder);
    }
    assert_eq!(admitted(&scene, &listed, &scene.folder("many/one-more")), Err(Refused::TooMany));
}

#[test]
fn a_folder_that_is_another_folder_than_the_one_that_was_looked_at_is_not_added() {
    let scene = Scene::new("expect");
    let web = scene.folder("shop/web");
    let shown = admitted(&scene, &[], &web).unwrap().folder;
    assert!(admit(&scene.project, &[], &web, shown, id(1), 1).is_ok(), "the folder that was looked at is added");
    replace_by_another(&web);
    assert_eq!(admit(&scene.project, &[], &web, shown, id(1), 1), Err(Refused::Changed), "the folder was swapped between the look and the answer");
}

#[test]
fn a_folder_that_was_renamed_is_missing_and_nothing_beside_it_is_taken_for_it() {
    let scene = Scene::new("renamed");
    let web = scene.folder("shop/web");
    let folder = admitted(&scene, &[], &web).unwrap();
    std::fs::rename(&web, scene.top.join("shop").join("web-old")).unwrap();
    // A folder with the same name and the same files lies beside it now, and so do others: none of them was chosen.
    scene.folder("shop/web-new");
    scene.folder("shop/web2");
    assert_eq!(look(&folder), Standing::Missing);
    assert_eq!(look_all_within(&[folder], std::time::Duration::from_secs(5)), vec![Standing::Missing]);
}

#[test]
fn a_folder_that_was_taken_away_and_made_again_is_another_folder() {
    let scene = Scene::new("made-again");
    let web = scene.folder("shop/web");
    let folder = admitted(&scene, &[], &web).unwrap();
    replace_by_another(&web);
    assert_eq!(look(&folder), Standing::Changed, "the name is the same and the folder is not the one that was approved");
}

#[cfg(unix)]
#[test]
fn a_link_that_takes_the_place_of_a_folder_is_followed_to_where_it_leads() {
    let scene = Scene::new("swapped-link");
    let web = scene.folder("shop/web");
    let folder = admitted(&scene, &[], &web).unwrap();
    let other = scene.folder("elsewhere/secret");
    std::fs::remove_dir_all(&web).unwrap();
    crate::project_folders::fixtures::link(&other, &web);
    assert_eq!(look(&folder), Standing::Changed, "the place leads to a folder that nobody chose");
    // The same folder, moved away with a link left where it stood, is the same folder.
    std::fs::remove_file(&web).unwrap();
    std::fs::rename(&other, &web).unwrap();
    let kept = admitted(&scene, &[], &web).unwrap();
    let moved = scene.top.join("elsewhere").join("moved-web");
    std::fs::rename(&web, &moved).unwrap();
    crate::project_folders::fixtures::link(&moved, &web);
    assert_eq!(look(&kept), Standing::Here(moved), "what the system calls it is the same");
}

#[cfg(unix)]
#[test]
fn a_place_that_the_disk_will_not_show_is_unreadable_and_is_not_taken_for_gone() {
    use std::os::unix::fs::PermissionsExt as _;
    // A shut folder is shut to everyone but the owner of the machine: the check is no check there.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let scene = Scene::new("shut");
    let web = scene.folder("closed/web");
    let folder = admitted(&scene, &[], &web).unwrap();
    let closed = scene.top.join("closed");
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
    let seen = look(&folder);
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(seen, Standing::Unreadable(_)), "{seen:?}");
}

#[test]
fn every_folder_is_asked_alone_and_one_that_does_not_answer_holds_up_none_of_the_others() {
    let scene = Scene::new("slow");
    let (web, api) = (scene.folder("shop/web"), scene.folder("shop/api"));
    let first = admitted(&scene, &[], &web).unwrap();
    let second = admitted(&scene, std::slice::from_ref(&first), &api).unwrap();
    let place = crate::stuck_disk::place_of("project_folder", Path::new(&first.path));
    let release = crate::stuck_disk::hold_out(&place);
    let started = std::time::Instant::now();
    let looked = look_all_within(&[first.clone(), second.clone()], crate::stuck_disk::patience());
    assert_eq!(looked, vec![Standing::Slow, Standing::Here(api)], "the folder that does not answer is slow and the other is there");
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(2)), "a question that is out for a folder is turned away at once");
    drop(release);
    crate::stuck_disk::until_back(&place);
    assert_eq!(look_all(&[first]), vec![Standing::Here(web)], "and it is asked again when it has come back");
}

#[cfg(windows)]
#[test]
fn a_drive_letter_in_the_other_case_and_the_other_slash_name_the_same_folder() {
    let scene = Scene::new("drive");
    let web = scene.folder("shop/web");
    let first = admitted(&scene, &[], &web).unwrap();
    let text = web.to_string_lossy().into_owned();
    let lowered = PathBuf::from(format!("{}{}", text[..1].to_lowercase(), &text[1..]));
    assert_eq!(admitted(&scene, &[first.clone()], &lowered), Err(Refused::Already(first.id.clone())));
    let forward = PathBuf::from(text.replace('\\', "/"));
    assert_eq!(admitted(&scene, &[first.clone()], &forward), Err(Refused::Already(first.id)));
}
