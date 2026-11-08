//! What `far_path` says of a path of another computer. The functions of `Style` are the same on every system; the ones that take a `Path` leave a path of this
//! system's own kind to `Path`, so each of those tests names, by `cfg!(windows)`, the kind that is the other one here: the root of a Mac on Windows, and
//! the root of a Windows computer on a Mac or a Linux.

use super::*;

/// A root of the kind that `Path` of this system reads as it is meant, and one of the other kind.
fn own() -> &'static str {
    if cfg!(windows) { r"C:\Users\x\proj" } else { "/Users/x/proj" }
}

fn other() -> &'static str {
    if cfg!(windows) { "/Users/x/proj" } else { r"C:\Users\x\proj" }
}

#[test]
fn a_path_says_which_system_wrote_it_and_a_relative_one_says_nothing() {
    for (path, style) in [
        (r"C:\Users\x\proj", Some(Style::Windows)),
        ("c:/work/app", Some(Style::Windows)),
        (r"D:\", Some(Style::Windows)),
        (r"\\box\share\x", Some(Style::Windows)),
        (r"\\?\C:\x", Some(Style::Windows)),
        ("/Users/x/proj", Some(Style::Posix)),
        ("/", Some(Style::Posix)),
        ("", None),
        ("proj", None),
        ("src/main.rs", None),
        (r"src\main.rs", None),
        ("C:", None),
        ("C:x", None),
        (r"1:\x", None),
        ("~/x", None),
        (r".\x", None),
    ] {
        assert_eq!(Style::of(path), style, "{path:?}");
    }
}

#[test]
fn a_name_is_put_in_a_folder_with_the_one_separator_that_every_system_reads_and_none_is_doubled() {
    assert_eq!(Style::Posix.join("/Users/x/proj", "src"), "/Users/x/proj/src");
    assert_eq!(Style::Posix.join("/", "etc"), "/etc");
    assert_eq!(Style::Posix.join("/work/", "app"), "/work/app");
    assert_eq!(Style::Posix.join(r"/work/a\", "b"), r"/work/a\/b", "a backslash is a letter of a name where a Mac or a Linux is");
    assert_eq!(Style::Windows.join(r"C:\Users\x\proj", "src"), r"C:\Users\x\proj/src", "Windows takes a / as it takes a \\");
    assert_eq!(Style::Windows.join(r"C:\", "x"), r"C:\x");
    assert_eq!(Style::Windows.join(r"C:\x\", "y"), r"C:\x\y");
    assert_eq!(Style::Windows.join("C:/x/", "y"), "C:/x/y");
    assert_eq!(Style::Windows.join(r"\\box\share", "x"), r"\\box\share/x");
}

#[test]
fn a_folder_of_another_kind_of_computer_is_joined_so_and_one_of_this_kind_as_path_does() {
    assert!(is_foreign(Path::new(other())) && !is_foreign(Path::new(own())));
    // The other kind: the folder and the name, with the `/` that a Mac reads as one, and that Windows does.
    let joined = if cfg!(windows) { "/Users/x/proj/src" } else { r"C:\Users\x\proj/src" };
    assert_eq!(join(Path::new(other()), "src"), PathBuf::from(joined));
    // Folders of this kind, and ones that say nothing, are left to `Path`.
    assert_eq!(join(Path::new(own()), "src"), Path::new(own()).join("src"));
    assert_eq!(join(Path::new("src"), "a.rs"), Path::new("src").join("a.rs"));
    assert_eq!(join(Path::new(""), "a.rs"), Path::new("").join("a.rs"));
    // A path as git spells it is put there name by name.
    let spelled = if cfg!(windows) { "/Users/x/proj/src/ui/a.rs" } else { r"C:\Users\x\proj/src/ui/a.rs" };
    assert_eq!(join_git(Path::new(other()), "src/ui/a.rs"), PathBuf::from(spelled));
    assert_eq!(join_git(Path::new(other()), "src//ui/"), PathBuf::from(if cfg!(windows) { "/Users/x/proj/src/ui" } else { r"C:\Users\x\proj/src/ui" }));
    assert_eq!(join_git(Path::new(own()), "src/ui/a.rs"), Path::new(own()).join("src/ui/a.rs"));
}

#[test]
fn the_names_below_a_folder_are_told_by_the_rules_of_its_system() {
    let below = |style: Style, root: &str, path: &str| style.below(root, path).map(|names| names.join(" "));
    assert_eq!(below(Style::Windows, r"C:\Users\x\proj", r"C:\Users\x\proj\src\a.rs").as_deref(), Some("src a.rs"));
    assert_eq!(below(Style::Windows, r"C:\Users\x\proj", "C:/Users/x/proj/src").as_deref(), Some("src"), "either separator");
    assert_eq!(below(Style::Windows, r"C:\Users\x\proj", r"c:\users\X\PROJ\Src").as_deref(), Some("Src"), "a Windows disk does not tell the case");
    assert_eq!(below(Style::Windows, r"C:\Users\x\proj", r"C:\Users\x\proj").as_deref(), Some(""), "a folder is in itself");
    assert_eq!(below(Style::Windows, r"C:\Users\x\proj", r"C:\Users\x\project"), None, "the name that begins as another is another");
    assert_eq!(below(Style::Windows, r"C:\Users\x\proj", r"D:\Users\x\proj\src"), None, "the drive is a name");
    assert_eq!(below(Style::Windows, r"C:\", r"C:\x").as_deref(), Some("x"));
    assert_eq!(below(Style::Posix, "/Users/x/proj", "/Users/x/proj/src/a.rs").as_deref(), Some("src a.rs"));
    assert_eq!(below(Style::Posix, "/Users/x/proj", "/users/x/proj/src"), None, "a Mac or a Linux may tell the case");
    assert_eq!(below(Style::Posix, "/Users/x/proj", r"/Users/x/proj\src"), None, "a backslash is a letter there");
    assert_eq!(below(Style::Posix, "/", "/etc").as_deref(), Some("etc"));
}

#[test]
fn the_folders_down_to_a_path_of_another_kind_of_computer_are_told_by_its_system() {
    let folders = |root: &str, path: &str| folders_down(Path::new(root), Path::new(path)).map(|list| list.iter().map(|dir| dir.to_string_lossy().into_owned()).collect::<Vec<_>>());
    // Each folder from the root to the path, in the way that `join` puts them, so that what is open is what a listing of it names.
    if cfg!(windows) {
        assert_eq!(folders("/Users/x/proj", "/Users/x/proj/src/ui").unwrap(), ["/Users/x/proj", "/Users/x/proj/src", "/Users/x/proj/src/ui"]);
        assert_eq!(folders("/Users/x/proj", "/Users/x/proj").unwrap(), ["/Users/x/proj"]);
        assert_eq!(folders("/Users/x/proj", "/etc").unwrap(), Vec::<String>::new(), "not in it: none is opened");
        assert_eq!(folders("/Users/x/proj", r"C:\Users\x\proj\src").unwrap(), Vec::<String>::new(), "a path of the other system is not in it");
        assert_eq!(folders("/Users/x/proj", "src").unwrap(), Vec::<String>::new(), "a path that says nothing is not in it");
    } else {
        assert_eq!(folders(r"C:\Users\x\proj", r"C:\Users\x\proj\src\ui").unwrap(), [r"C:\Users\x\proj", r"C:\Users\x\proj/src", r"C:\Users\x\proj/src/ui"]);
        assert_eq!(folders(r"C:\Users\x\proj", r"c:\users\x\proj\Src").unwrap(), [r"C:\Users\x\proj", r"C:\Users\x\proj/Src"], "the disk does not tell the case");
        assert_eq!(folders(r"C:\Users\x\proj", r"C:\Users\x\proj").unwrap(), [r"C:\Users\x\proj"]);
        assert_eq!(folders(r"C:\Users\x\proj", r"C:\Users\x\project").unwrap(), Vec::<String>::new());
        assert_eq!(folders(r"C:\Users\x\proj", "/etc").unwrap(), Vec::<String>::new(), "a path of the other system is not in it");
    }
    // A root of this system's kind is `Path`'s: nothing is said, and the caller does what it always did.
    assert_eq!(folders(own(), own()), None);
    assert_eq!(folders("", "src"), None);
}

#[test]
fn a_path_is_reached_from_a_folder_in_the_words_of_its_own_computer() {
    let (posix, windows) = (Style::Posix, Style::Windows);
    assert_eq!(posix.relative("/work/app", "/work/app/src/main.rs").as_deref(), Some("src/main.rs"));
    assert_eq!(posix.relative("/work/app/src/ui", "/work/app/README.md").as_deref(), Some("../../README.md"));
    assert_eq!(posix.relative("/work/app/src/ui", "/work/app/src/main.rs").as_deref(), Some("../main.rs"));
    assert_eq!(posix.relative("/work/app/src/ui", "/work/app/src/ui/view.rs").as_deref(), Some("view.rs"));
    assert_eq!(posix.relative("/work/app", "/etc/hosts"), None, "only the disk is shared");
    assert_eq!(posix.relative("/work/x/y/z/w/v/u", "/work/app/a.rs"), None, "too far up");
    assert_eq!(posix.relative("/work/app", "/work/app"), None, "itself is said whole");
    assert_eq!(windows.relative(r"C:\Users\x\proj", r"C:\Users\x\proj\src\main.rs").as_deref(), Some(r"src\main.rs"));
    assert_eq!(windows.relative(r"C:\Users\x\proj", "C:/Users/x/proj/src/main.rs").as_deref(), Some(r"src\main.rs"), "whichever separator it was written with");
    assert_eq!(windows.relative(r"C:\Users\x\proj\src\ui", r"C:\Users\x\proj\README.md").as_deref(), Some(r"..\..\README.md"));
    assert_eq!(windows.relative(r"C:\Users\x\proj", r"D:\x\a.rs"), None, "another drive");
    assert_eq!(windows.relative(r"C:\work\a", r"C:\other\b"), None, "the drive alone is shared");
    // The ones that take a `Path` say it only of a path of the other kind, from a folder of that kind.
    let file = if cfg!(windows) { "/Users/x/proj/src/a.rs" } else { r"C:\Users\x\proj\src\a.rs" };
    let said = if cfg!(windows) { "src/a.rs" } else { r"src\a.rs" };
    assert_eq!(relative(Path::new(other()), Path::new(file)).as_deref(), Some(said));
    assert_eq!(relative(Path::new(own()), Path::new(file)), None, "not from a folder of the other kind");
    assert_eq!(relative(Path::new(other()), Path::new(own())), None);
}

#[test]
fn the_same_place_written_two_ways_is_the_same_place_where_the_path_is_of_the_other_kind() {
    if cfg!(windows) {
        assert!(same(Path::new("/Users/x/proj/src"), Path::new("/Users/x/proj/src/")));
        assert!(!same(Path::new("/Users/x/proj/src"), Path::new("/users/x/proj/src")), "a Mac or a Linux may tell the case");
    } else {
        assert!(same(Path::new(r"C:\Users\x\proj/src"), Path::new(r"C:\Users\x\proj\src")), "what `join` made, and what the computer wrote");
        assert!(same(Path::new(r"C:\Users\x\proj\src"), Path::new(r"c:\users\x\PROJ\Src")));
        assert!(!same(Path::new(r"C:\Users\x\proj\src"), Path::new(r"C:\Users\x\proj\src\ui")));
    }
    assert!(same(Path::new("/a/b"), Path::new("/a/b")));
    assert!(!same(Path::new(own()), Path::new(other())));
}

#[test]
fn a_windows_disk_has_no_name_with_a_backslash_or_a_colon_and_any_other_name_is_what_it_is() {
    for name in ["a.rs", "my notes.md", "it's", "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}", ".hidden"] {
        assert!(Style::Windows.keeps(name) && Style::Posix.keeps(name), "{name}");
    }
    for way_out in [r"..\..\x", r"a\b", "C:", "a:b", "file:stream"] {
        assert!(!Style::Windows.keeps(way_out), "{way_out}");
    }
    // They are names of files on a Mac or a Linux, but for the `\` in a window that cuts its own paths at one: it would be two names there.
    assert!(Style::Posix.keeps("a:b") && Style::Posix.keeps("C:") && Style::Posix.keeps("file:stream"));
    assert_eq!(Style::Posix.keeps(r"a\b"), !cfg!(windows));
}

#[cfg(windows)]
#[test]
fn a_path_of_a_mac_that_a_windows_window_joined_with_its_own_backslash_is_read_as_the_mac_wrote_it() {
    // `Path::join` of Windows puts a `\` in `/Users/x/proj` (`/Users/x/proj\src`): what a Mac never wrote, and what is read here as it was meant.
    let joined = Path::new("/Users/x/proj").join("src");
    assert_eq!(join(&joined, "ui").to_string_lossy(), "/Users/x/proj/src/ui");
    assert!(same(&joined, Path::new("/Users/x/proj/src")));
    assert_eq!(relative(Path::new("/Users/x/proj"), &joined).as_deref(), Some("src"));
    let down = folders_down(Path::new("/Users/x/proj"), &joined.join("ui")).unwrap();
    let texts: Vec<String> = down.iter().map(|dir| dir.to_string_lossy().into_owned()).collect();
    assert_eq!(texts, ["/Users/x/proj", "/Users/x/proj/src", "/Users/x/proj/src/ui"]);
}
