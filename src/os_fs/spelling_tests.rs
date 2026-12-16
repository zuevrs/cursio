//! Places of Windows told by their words alone: the root of a drive and the drive by itself, a share in each of its spellings and the shares that are named almost as it is, and names with spaces and of other alphabets.
//! Nothing here asks a disk, and the computers and shares are made up (`srv`, `share`): no name in a test is ever looked up.

use super::*;

#[test]
fn the_root_of_a_drive_the_drive_by_itself_and_a_folder_of_it_are_three_places_in_every_spelling() {
    for root in [r"C:\", "c:/", r"\\?\C:\", r"\\?\c:/"] {
        assert_eq!(place_key(root), r"c:\", "{root}");
    }
    for drive in ["C:", "c:", r"\\?\C:"] {
        assert_eq!(place_key(drive), "c:", "{drive}: the drive by itself is the folder that it is in, and no root");
    }
    for folder in [r"C:\a", "c:/a", r"C:\a\", "C:/a//", r"\\?\C:\a"] {
        assert_eq!(place_key(folder), r"c:\a", "{folder}");
    }
    // What is inside the root is told from what is not, with either separator and either letter of the drive.
    assert_eq!(inside_text(r"C:\a\b", "c:/"), Some(r"a\b"));
    assert_eq!(inside_text("C:/a", r"\\?\C:\"), Some("a"));
    assert_eq!(inside_text(r"D:\a", r"C:\"), None, "another drive");
    assert_eq!(inside_text("C:", r"C:\"), None, "the drive by itself is no folder of its root");
    #[cfg(windows)]
    {
        assert!(same_place(Path::new(r"C:\"), Path::new("c:/")));
        assert!(!same_place(Path::new("C:"), Path::new(r"C:\")));
        assert!(is_within(Path::new("c:/a/b"), Path::new(r"\\?\C:\")));
        assert!(!is_within(Path::new(r"D:\a"), Path::new(r"C:\")));
    }
}

#[test]
fn a_share_is_one_place_in_every_spelling_and_a_share_that_is_named_almost_as_it_is_another() {
    let share = r"\\srv\share";
    for spelling in [share, "//srv/share", r"\\SRV\Share", r"\\srv\share\", r"\\?\UNC\srv\share", r"\\?\UNC\SRV\SHARE\\"] {
        assert_eq!(place_key(spelling), share, "{spelling}");
    }
    // A share or a server with a letter more or less, a sign, a dot or a space at its end, a domain after the server; and the same words as the folders of a drive and of the root of the drive that is current.
    let others = [
        r"\\srv\share2",
        r"\\srv\shar",
        r"\\srv\share$",
        r"\\srv\share.",
        r"\\srv\share ",
        r"\\srv2\share",
        r"\\sr\share",
        r"\\srv.corp\share",
        r"\\srv\_share",
        r"C:\srv\share",
        r"\srv\share",
    ];
    let keys: std::collections::BTreeSet<String> = others.iter().copied().chain([share]).map(place_key).collect();
    assert_eq!(keys.len(), others.len() + 1, "no two of these are one place");
    for other in others {
        assert_eq!(inside_text(&format!(r"{other}\app"), r"\\SRV\share"), None, "{other}: a folder of it is no folder of the share");
        assert_eq!(inside_text(r"\\srv\share\app", other), None, "{other}: a folder of the share is no folder of it");
    }
    // The share itself, as the one place, holds what is below it, whichever way it and what is below it are written.
    assert_eq!(inside_text(r"\\srv\share\app\x", r"\\SRV\share"), Some(r"app\x"));
    assert_eq!(inside_text("//srv/share/app", r"\\?\UNC\srv\share"), Some("app"));
    assert_eq!(inside_text(r"\\?\UNC\srv\share\app", r"\\srv\share\"), Some("app"));
    #[cfg(windows)]
    {
        assert!(same_place(Path::new(r"\\srv\share\app"), Path::new(r"\\?\UNC\SRV\share\app\")));
        assert!(!same_place(Path::new(r"\\srv\share\app"), Path::new(r"\\srv\share2\app")));
        assert!(is_within(Path::new(r"\\srv\share\app\x"), Path::new("//SRV/share/app")));
        assert!(!is_within(Path::new(r"\\srv\share2\app"), Path::new(share)));
        // A share and a device are far from the disks of this computer in every spelling; a drive is not, in the short spelling or the long one.
        for far in [share, "//srv/share/app", r"\\?\UNC\srv\share\app", r"\\.\pipe\x", r"\\?\GLOBALROOT\Device\x"] {
            assert!(is_far(Path::new(far)), "{far}");
        }
        for near in [r"C:\srv\share", r"\\?\C:\srv\share", r"D:\", "c:/a"] {
            assert!(!is_far(Path::new(near)), "{near}");
        }
    }
}

#[test]
fn names_with_spaces_and_of_other_alphabets_are_told_by_their_letters_and_cut_at_the_separators_only() {
    // The capital and the small letter of Cyrillic and of Latin with accents are one name, as on the disk; a script with no case and an emoji are what they are.
    assert_eq!(place_key(r"C:\Users\Мария\Проекты"), place_key("c:/users/МАРИЯ/проекты"));
    assert_eq!(place_key(r"C:\Café\Ünï"), place_key(r"c:\CAFÉ\ÜNÏ"));
    assert_eq!(place_key(r"D:\名前\プロジェクト"), r"d:\名前\プロジェクト");
    assert_eq!(place_key(r"C:\w\😀 app"), r"c:\w\😀 app");
    // A space is a letter of a name: two are not one, and a name with one is not the name without it, or with another sign.
    assert_ne!(place_key(r"C:\my app"), place_key(r"C:\my  app"));
    assert_ne!(place_key(r"C:\my app"), place_key(r"C:\myapp"));
    assert_ne!(place_key(r"C:\my app"), place_key(r"C:\my_app"));
    // A folder ends at a separator and nowhere else, whatever the letters of its name.
    assert_eq!(inside_text(r"C:\Users\Мария Иванова\мой проект\src", r"c:\users\мария иванова"), Some(r"мой проект\src"));
    assert_eq!(inside_text(r"C:\Users\Мария Иванова2\x", r"C:\Users\Мария Иванова"), None);
    assert_eq!(inside_text(r"C:\w\😀 app\src", r"C:\w\😀 app"), Some("src"));
    assert_eq!(inside_text(r"C:\w\😀 apps\src", r"C:\w\😀 app"), None);
    assert_eq!(inside_text(r"\\srv\share\Ünï\app", r"\\srv\share\ünï"), Some("app"));
}
