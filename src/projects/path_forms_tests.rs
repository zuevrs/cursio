//! The path of a project as it is said to a person and taken back, and as it is told apart from the path of another project, by words alone: no disk is asked and no share is reached.
//! What is said names the place that the path is, and what is taken back from it is that place, in the spelling that was said: the path that was given is the path that is kept.

use super::*;
use crate::os_fs::{place_key, same_place};

/// What `tell_apart` says of folders that all have the one label `app`, as texts (nothing is the empty text).
#[cfg(windows)]
fn told_apart(roots: &[&str], home: Option<&Path>) -> Vec<String> {
    let list: Vec<Named<'_>> = roots.iter().map(|root| Named { label: "app", root: Path::new(root), computer: None }).collect();
    tell_apart(&list, home).into_iter().map(Option::unwrap_or_default).collect()
}

#[test]
fn a_folder_below_the_home_folder_is_said_with_its_own_names_and_taken_back_as_the_same_path() {
    let home = Path::new(if cfg!(windows) { r"C:\Users\me" } else { "/Users/me" });
    // The names that a person gives a folder: spaces, another alphabet, an emoji, a dot in front, a tilde, an accent, letters with no case.
    for below in ["code", "code/app", "my app", "Проекты/приложение", "😀", "a b/c d", "~/x", ".git", "naïve café/Ünï", "名前/プロジェクト"] {
        let path = below.split('/').fold(home.to_path_buf(), |path, name| path.join(name));
        let said = shown(&path, Some(home));
        assert_eq!(said, format!("~/{below}"), "{path:?}");
        let back = expand_root(&said, Some(home)).unwrap();
        assert_eq!(back.to_string_lossy(), path.to_string_lossy(), "{said}: what is said gives back the path as it was written");
        assert!(same_place(&back, &path), "{said}");
    }
    assert_eq!(shown(home, Some(home)), "~");
}

#[test]
fn a_folder_that_is_not_below_the_home_folder_is_said_in_full_and_taken_back_as_the_same_place() {
    // No home folder is given, so nothing is shortened and no disk is asked: the disk is asked about a path that is not below the home, and a share is a name of the network that a test never reaches for.
    let home = Path::new(if cfg!(windows) { r"C:\Users\me" } else { "/Users/me" });
    let paths: &[&str] = if cfg!(windows) {
        &[
            r"D:\work\app",
            r"D:\",
            r"C:\Users\me2\app",
            r"d:\Work\App",
            "D:/work/app",
            r"\\srv\share\app",
            "//srv/share/app",
            r"\\?\C:\work\app",
            r"\\?\UNC\srv\share\app",
            r"D:\Проекты\мой проект",
            r"\\srv\share\😀 app",
        ]
    } else {
        &["/work/app", "/", "/Users/me2/app", "/srv/share/app", "/Проекты/мой проект", "/work/😀 app"]
    };
    for text in paths {
        let said = shown(Path::new(text), None);
        assert_eq!(place_key(&said), place_key(text), "{text}: what is said is the place that was given");
        let back = expand_root(&said, Some(home)).unwrap();
        assert_eq!(back, PathBuf::from(&said), "{text}: what is taken back is as it was said");
        assert!(same_place(&back, Path::new(text)), "{text}: {said}");
    }
}

#[test]
#[cfg(windows)]
fn the_home_folder_is_known_in_each_spelling_that_windows_reads_as_one_and_not_by_a_name_that_only_begins_as_it_does() {
    let path = Path::new(r"C:\Users\me\code\app");
    for home in [r"C:\Users\me", r"C:\Users\me\", "C:/Users/me", r"c:\Users\me"] {
        assert_eq!(shown(path, Some(Path::new(home))), "~/code/app", "{home}");
    }
    // A name that only begins as the home folder's is no folder of it, and with no home folder nothing is shortened.
    assert_eq!(shown(Path::new(r"C:\Users\me2\code"), None), r"C:\Users\me2\code");
    assert_eq!(expand_root("~/code/app", Some(Path::new(r"C:\Users\me\"))), Some(PathBuf::from(r"C:\Users\me\code\app")));
}

#[test]
#[cfg(windows)]
fn the_root_of_a_drive_is_a_folder_to_name_and_the_drive_by_itself_is_not() {
    let home = Some(Path::new(r"C:\Users\me"));
    assert_eq!(expand_root(r"D:\", home), Some(PathBuf::from(r"D:\")));
    assert_eq!(expand_root("D:/", home), Some(PathBuf::from("D:/")));
    assert_eq!(expand_root(r"\\?\D:\code", home), Some(PathBuf::from(r"\\?\D:\code")));
    assert_eq!(expand_root("D:", home), None, "a drive with no root is the folder that the drive is in, and no place to name");
    assert_eq!(expand_root(r"\code", home), None, "a root with no drive is the drive that is current");
    // What a root is called: its own words where it has no name, and a share by its computer and its name.
    assert_eq!(name_of(Path::new(r"D:\")), r"D:\");
    assert_eq!(name_of(Path::new(r"D:\code\app.git")), "app");
    assert_eq!(name_of(Path::new(r"\\srv\share\code")), "code");
    assert_eq!(name_of(Path::new(r"\\srv\share")), r"\\srv\share");
}

#[test]
#[cfg(windows)]
fn projects_of_one_name_on_shares_that_are_named_almost_alike_are_told_apart_by_their_shares() {
    let home = Some(Path::new(r"C:\Users\me"));
    // A letter more in the share, a letter more in the server, a folder of a drive: each is a place of its own and is told by what makes it so.
    assert_eq!(
        told_apart(&[r"\\srv\share\app", r"\\srv\share2\app", r"\\srv2\share\app", r"C:\work\app"], home),
        [r"\\srv\share", r"\\srv\share2", r"\\srv2\share", "work"]
    );
    assert_eq!(told_apart(&[r"\\srv\a\x\app", r"\\srv\b\x\app"], home), [r"\\srv\a\x", r"\\srv\b\x"]);
    assert_eq!(told_apart(&[r"C:\Users\me\app", r"C:\Users\me\code\app", r"\\srv\share\app"], home), ["~", "code", r"\\srv\share"]);
    // A project that has no other of its name has nothing to be told from, and says nothing.
    assert_eq!(told_apart(&[r"\\srv\share\app"], home), [""]);
}

#[test]
#[cfg(windows)]
fn a_path_too_long_for_the_short_spelling_is_said_in_the_long_one_and_taken_back_as_it_was() {
    let home = Some(Path::new(r"C:\Users\me"));
    // 250 letters, and 125 emoji that are as many units as Windows counts: 253 with the drive, where the short spelling cannot make a folder.
    for letters in ["a".repeat(250), "😀".repeat(125)] {
        let long = format!(r"\\?\C:\{letters}");
        let said = shown(Path::new(&long), None);
        assert_eq!(said, long);
        assert_eq!(expand_root(&said, home), Some(PathBuf::from(&long)));
    }
}
