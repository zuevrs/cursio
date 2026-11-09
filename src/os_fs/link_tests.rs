//! The link that Cursio puts in an agent's folder of skills (`link_folder`, `remove_link`): what a Windows account that may not make a
//! symbolic link is given instead (a junction made by `cmd`), and that taking it away leaves the folder it led to as it was.

use super::*;
use crate::testkit::scratch::Scratch;

#[test]
fn the_line_that_makes_a_junction_quotes_both_places_and_refuses_what_cmd_would_read_otherwise() {
    assert_eq!(
        mklink_junction_line(r"C:\data\library\skills\cursio", r"C:\Users\me\.cursor\skills\cursio").as_deref(),
        Some(r#"mklink /J "C:\Users\me\.cursor\skills\cursio" "C:\data\library\skills\cursio""#),
        "the link first and what it leads to second, each in quotes, and the line starts with the command so that cmd /C keeps the quotes"
    );
    assert!(mklink_junction_line(r"C:\a b\c & d", r"C:\x (1)\y ^ z").is_some(), "a space, `&`, brackets and `^` are plain letters inside quotes");
    for odd in [r"C:\100%\a", r"C:\Hello!\a", "C:\\a\"b", "C:\\a\nb", ""] {
        assert!(mklink_junction_line(odd, r"C:\x").is_none(), "{odd:?} as the folder that is led to");
        assert!(mklink_junction_line(r"C:\x", odd).is_none(), "{odd:?} as the link");
    }
}

#[test]
fn a_link_to_a_folder_is_made_by_whatever_the_account_may_and_is_taken_away_alone() {
    let root = Scratch::new("os-fs-folder-link");
    root.create();
    let (folder, link) = (root.join("folder"), root.join("link"));
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("SKILL.md"), "the skill").unwrap();

    link_folder(&folder, &link).expect("a Windows account without Developer Mode is given a junction, and a Unix a symbolic link");
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "std tells it for a link, so that `is_our_link` reads it");
    assert_eq!(std::fs::read_to_string(link.join("SKILL.md")).unwrap(), "the skill", "the folder is read through the link");
    let led_to = std::fs::read_link(&link).expect("where it leads can be read");
    assert_eq!(canonical(&led_to).unwrap(), canonical(&folder).unwrap(), "and it is the folder that was given");
    assert!(link_folder(&folder, &link).is_err(), "a name that is taken is not made over");

    remove_link(&link).expect("a link to a folder is taken away as a folder is on Windows");
    assert!(std::fs::symlink_metadata(&link).is_err(), "the link is gone");
    assert_eq!(std::fs::read_to_string(folder.join("SKILL.md")).unwrap(), "the skill", "and what it led to is as it was");
}

#[test]
fn a_real_folder_is_never_taken_away_as_if_it_were_a_link() {
    let root = Scratch::new("os-fs-not-a-link");
    root.create();
    let empty = root.join("empty");
    std::fs::create_dir(&empty).unwrap();
    assert!(remove_link(&empty).is_err(), "an empty folder is no link, and `remove_link` is for links");
    assert!(empty.is_dir());
}

#[cfg(windows)]
#[test]
fn a_junction_is_made_with_no_right_at_all_and_one_is_not_made_for_what_cmd_would_read_otherwise() {
    let root = Scratch::new("os-fs-junction");
    root.create();
    let (folder, link, file) = (root.join("folder with a space & more"), root.join("link (1)"), root.join("file"));
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("SKILL.md"), "the skill").unwrap();
    std::fs::write(&file, "x").unwrap();

    junction(&folder, &link).expect("cmd makes a junction to a folder of a local disk");
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read_to_string(link.join("SKILL.md")).unwrap(), "the skill");
    assert!(junction(&folder, &link).is_err(), "cmd does not make a junction where there is one");

    assert!(junction(&file, &root.join("to-a-file")).is_err(), "a junction leads to a folder");
    assert!(std::fs::symlink_metadata(root.join("to-a-file")).is_err(), "and nothing is left of the try");
    assert!(junction(&folder, &root.join("100%")).is_err(), "a place with a `%` in it is refused before cmd reads it");
    assert!(std::fs::symlink_metadata(root.join("100%")).is_err());

    remove_link(&link).unwrap();
    assert!(std::fs::symlink_metadata(&link).is_err());
    assert_eq!(std::fs::read_to_string(folder.join("SKILL.md")).unwrap(), "the skill", "the folder that it led to is still whole");
}
