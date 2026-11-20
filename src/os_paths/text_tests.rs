use super::*;

// ---- a place below another, written with `/` between its names -------------------------------------------------------------

/// The names that a table or the program writes with `/` are added a name at a time, whatever the base is: the same name as `Path::join`
/// gives on a Unix, and on Windows a place with one kind of separator.
#[test]
fn a_place_written_with_slashes_is_added_a_name_at_a_time() {
    let place = below_by_names(Path::new("base"), "a//b/c/");
    assert_eq!(place, Path::new("base").join("a").join("b").join("c"));
    assert_eq!(below_by_names(Path::new("base"), ""), PathBuf::from("base"));
}

#[test]
#[cfg(windows)]
fn the_default_folders_of_the_agents_are_one_kind_of_separator_on_windows() {
    let home = Path::new(r"C:\Users\me");
    assert_eq!(below(home, ".config/opencode").to_string_lossy(), r"C:\Users\me\.config\opencode");
    for id in crate::vendors::all() {
        let folder = id.spec().default_home_in(home);
        assert!(!folder.to_string_lossy().contains('/'), "{id:?} keeps its folder at {}", folder.display());
    }
}

#[test]
#[cfg(windows)]
fn the_folders_that_the_agents_are_found_in_by_default_are_one_kind_of_separator_on_windows() {
    let home = Path::new(r"C:\Users\me");
    let homes = crate::sessions::Homes::of(home, None, None, None, None);
    for folder in [&homes.claude, &homes.codex, &homes.omp, &homes.pi] {
        assert!(!folder.to_string_lossy().contains('/'), "a folder with two kinds of separator: {}", folder.display());
    }
    assert_eq!(homes.omp, Path::new(r"C:\Users\me\.omp\agent"));
}

#[test]
#[cfg(windows)]
fn a_verbatim_place_takes_its_names_with_the_backslash_only() {
    let home = Path::new(r"\\?\C:\Users\me");
    assert_eq!(below(home, ".omp/agent").to_string_lossy(), r"\\?\C:\Users\me\.omp\agent");
}

#[test]
#[cfg(unix)]
fn a_unix_place_below_a_folder_is_what_join_says() {
    assert_eq!(below(Path::new("/home/me"), ".config/opencode"), Path::new("/home/me").join(".config/opencode"));
    assert_eq!(join_text("/home/me", ".cargo/bin"), "/home/me/.cargo/bin");
    // An empty folder is the root here, as `format!("{}/{}")` always made it.
    assert_eq!(join_text("", ".cargo/bin"), "/.cargo/bin");
}

#[test]
#[cfg(windows)]
fn a_place_made_of_text_below_a_folder_has_one_kind_of_separator_on_windows() {
    assert_eq!(join_text(r"C:\Users\me", ".cargo/bin"), r"C:\Users\me\.cargo\bin");
    assert_eq!(join_text("", ".cargo/bin"), r".cargo\bin");
}

// ---- the last name of a place that is written as text ----------------------------------------------------------------------

#[test]
fn the_last_part_of_a_place_is_what_follows_its_last_separator() {
    assert_eq!(last_part("/a/b/c.rs"), "c.rs");
    assert_eq!(last_part("c.rs"), "c.rs");
    assert_eq!(last_part("/a/b/"), "");
    assert_eq!(last_part(""), "");
    assert_eq!(name_of("/home/me/code/"), "code");
    assert_eq!(name_of("/home/me/code"), "code");
    assert_eq!(name_of("code"), "code");
    assert_eq!(name_of("/"), "");
}

#[test]
#[cfg(windows)]
fn the_last_part_of_a_windows_place_is_found_with_either_separator() {
    assert_eq!(last_part(r"C:\a\b\c.rs"), "c.rs");
    assert_eq!(last_part(r"C:\a/b\c.rs"), "c.rs");
    assert_eq!(last_part(r"C:\Windows\System32\cmd.exe"), "cmd.exe");
    assert_eq!(name_of(r"C:\Users\me\code\"), "code");
    assert_eq!(name_of(r"C:\"), "C:");
}

#[test]
#[cfg(unix)]
fn a_backslash_is_a_letter_of_a_name_on_a_unix() {
    assert_eq!(last_part(r"/a/b\c.rs"), r"b\c.rs");
    assert_eq!(name_of(r"/a/b\c/"), r"b\c");
}

// ---- a place that is said from the home folder -----------------------------------------------------------------------------

#[test]
fn what_follows_the_tilde_and_a_slash_is_the_place_below_the_home_folder() {
    assert_eq!(tilde_below("~/code/app"), Some("code/app"));
    assert_eq!(tilde_below("~/"), Some(""));
    // `~` alone is the home folder itself, and `~name` is another person's.
    assert_eq!(tilde_below("~"), None);
    assert_eq!(tilde_below("~me/code"), None);
    assert_eq!(tilde_below("code/~/app"), None);
    assert_eq!(tilde_below(""), None);
}

#[test]
#[cfg(windows)]
fn what_follows_the_tilde_and_a_backslash_is_the_place_below_the_home_folder_on_windows() {
    assert_eq!(tilde_below(r"~\code\app"), Some(r"code\app"));
    assert_eq!(tilde_below(r"~\"), Some(""));
    assert_eq!(tilde_below(r"~me\code"), None);
}

#[test]
#[cfg(unix)]
fn a_backslash_after_the_tilde_is_a_letter_of_a_name_on_a_unix() {
    assert_eq!(tilde_below(r"~\code"), None);
}

#[test]
fn a_place_below_the_home_folder_is_said_with_a_tilde_and_one_kind_of_slash() {
    let home = Path::new(if cfg!(windows) { r"C:\Users\me" } else { "/home/me" });
    let below = home.join("code").join("app");
    assert_eq!(tilde_form(below.strip_prefix(home).unwrap()), "~/code/app");
    assert_eq!(tilde_form(home.join(".config").strip_prefix(home).unwrap()), "~/.config");
}

#[test]
#[cfg(windows)]
fn a_windows_place_below_the_home_folder_with_a_cyrillic_name_is_said_with_slashes() {
    let home = Path::new(r"C:\Users\Иван");
    let below = home.join("Проекты").join("app");
    assert_eq!(tilde_form(below.strip_prefix(home).unwrap()), "~/Проекты/app");
}

// ---- where a place starts ---------------------------------------------------------------------------------------------------

#[test]
fn a_place_with_a_slash_in_front_starts_at_a_root_everywhere() {
    assert!(is_rooted("/"));
    assert!(is_rooted("/home/me"));
    assert!(!is_rooted(""));
    assert!(!is_rooted("src/main.rs"));
    assert!(!is_rooted("./src"));
    assert!(!is_rooted("~/code"));
}

#[test]
fn the_places_that_start_at_a_root_of_windows_are_told_by_their_first_letters() {
    for rooted in [r"C:\", r"C:\Users\me", "C:/Users/me", r"c:\x", r"\\host\share", r"\\?\C:\Users\me", r"\\?\UNC\host\share\x"] {
        assert!(windows_root(rooted), "{rooted}");
    }
    for loose in ["", "C:", "C:x", r"C:Users\me", "Users/me", r"src\a.rs", r"\Users", "1:\\x", "/x"] {
        assert!(!windows_root(loose), "{loose}");
    }
}

#[test]
#[cfg(windows)]
fn a_drive_and_a_share_are_roots_on_windows() {
    assert!(is_rooted(r"C:\Users\me"));
    assert!(is_rooted("D:/work"));
    assert!(is_rooted(r"\\host\share\x"));
    assert!(is_rooted(r"\\?\C:\Users\me"));
    assert!(!is_rooted(r"C:Users"));
    assert!(!is_rooted(r"src\main.rs"));
}

#[test]
#[cfg(unix)]
fn a_drive_is_no_root_on_a_unix() {
    assert!(!is_rooted(r"C:\Users\me"));
    assert!(!is_rooted("D:/work"));
}

// ---- what is inside a folder --------------------------------------------------------------------------------------------------

#[test]
fn what_follows_a_folder_in_a_place_inside_it_is_told_without_the_separator() {
    assert_eq!(inside("/work/app/src/a.rs", "/work/app"), Some("src/a.rs"));
    assert_eq!(inside("/work/app/src/a.rs", "/work/app/"), Some("src/a.rs"));
    assert_eq!(inside("/work/app/a.rs", "/work/app//"), Some("a.rs"));
    assert_eq!(inside("/work/app", "/work/app"), None);
    assert_eq!(inside("/work/app/", "/work/app"), Some(""));
    assert_eq!(inside("/work/apple/a.rs", "/work/app"), None);
    assert_eq!(inside("/elsewhere/a.rs", "/work/app"), None);
    assert_eq!(inside("/a.rs", "/"), Some("a.rs"));
}

#[test]
#[cfg(windows)]
fn what_follows_a_folder_is_told_the_same_with_the_separator_of_windows() {
    assert_eq!(inside(r"C:\work\app\src\a.rs", r"C:\work\app"), Some(r"src\a.rs"));
    assert_eq!(inside(r"C:\work\app\src\a.rs", r"C:\work\app\"), Some(r"src\a.rs"));
    assert_eq!(inside(r"C:\work\app/src/a.rs", r"C:\work\app"), Some("src/a.rs"));
    assert_eq!(inside(r"C:\work\apple\a.rs", r"C:\work\app"), None);
}

/// The same words on a Unix, where the answer has not changed: `/` is the only separator, and the capital and the small letter of a name are two.
#[test]
#[cfg(unix)]
fn what_follows_a_folder_is_found_by_the_exact_words_on_a_unix() {
    assert_eq!(inside("/work/app/a.rs", "/work/app"), Some("a.rs"));
    assert_eq!(inside("/work/App/a.rs", "/work/App/"), Some("a.rs"));
    assert_eq!(inside("/Work/App/a.rs", "/work/app"), None);
    assert_eq!(inside(r"/work/app\a.rs", "/work/app"), None, "a backslash is a letter of a name there");
    assert_eq!(inside("/work/app/a.rs", r"/work\app"), None);
}

/// The row of the audit: a folder opened as `c:\work\App` and a shell that reports `C:\Work\app` are one place to Windows, so a path in the one is
/// shown relative to the other. What follows keeps the spelling it was written in.
#[test]
#[cfg(windows)]
fn what_follows_a_folder_is_found_when_windows_calls_the_two_spellings_one_place() {
    assert_eq!(inside(r"C:\Work\app\src\a.rs", r"c:\work\App"), Some(r"src\a.rs"));
    // `/` and `\` alike, in the path, in the folder and mixed in one.
    assert_eq!(inside("C:/Work/app/src/a.rs", r"C:\work\app"), Some("src/a.rs"));
    assert_eq!(inside(r"C:\work\app\src\a.rs", "C:/work/app"), Some(r"src\a.rs"));
    assert_eq!(inside(r"C:\work/app\src/a.rs", "c:/WORK\\app"), Some("src/a.rs"));
    // The drive letter in either case, and the folder with a separator at its end, or with two.
    assert_eq!(inside(r"c:\work\app\a.rs", r"C:\work\app\"), Some("a.rs"));
    assert_eq!(inside(r"C:\work\app\a.rs", r"c:\work\app\\"), Some("a.rs"));
    // The root of a drive keeps its separator, and a path with nothing after it is not inside it.
    assert_eq!(inside(r"c:\a.rs", r"C:\"), Some("a.rs"));
    assert_eq!(inside(r"C:\", r"c:\"), Some(""));
    assert_eq!(inside("C:", r"C:\"), None);
    // The folder itself, another drive, a name that only begins as the folder's, and one in the other case.
    assert_eq!(inside(r"C:\WORK\app", r"c:\work\app"), None);
    assert_eq!(inside(r"D:\work\app\a.rs", r"C:\work\app"), None);
    assert_eq!(inside(r"C:\WORK\Apple\a.rs", r"c:\work\app"), None);
    // A share, by its server and its name; a path made whole with `\\?\`, in front of either; one on a share made whole with `\\?\UNC\`.
    assert_eq!(inside(r"\\Server\Share\dir\a.rs", r"\\server\share\DIR"), Some("a.rs"));
    assert_eq!(inside(r"\\server\share2\a.rs", r"\\server\share"), None);
    assert_eq!(inside(r"\\?\C:\work\app\a.rs", r"c:\work\app"), Some("a.rs"));
    assert_eq!(inside(r"C:\work\app\a.rs", r"\\?\c:\WORK\app"), Some("a.rs"));
    assert_eq!(inside(r"\\?\UNC\server\share\dir\a.rs", r"\\SERVER\share\dir"), Some("a.rs"));
    // A Russian name: its capital and small letters are one name here, as they are on the disk.
    assert_eq!(inside(r"C:\Работа\Проект\Файл.txt", r"c:\РАБОТА\проект"), Some("Файл.txt"));
    assert_eq!(inside(r"C:\Работа\Проектор\Файл.txt", r"c:\РАБОТА\проект"), None);
}

// ---- a word that looks like a place, and the colon of a place in a file ---------------------------------------------------------

#[test]
fn a_word_with_a_separator_in_it_looks_like_a_place_on_every_system_and_a_name_does_not() {
    for word in ["src/a.rs", "./run", "../x", "/etc/hosts", "~/code", "a/", "/"] {
        assert!(looks_like_a_path(word), "{word}");
    }
    for word in ["Cargo.toml", "main.rs:42", "agent_start", "Starting", "", "C:"] {
        assert!(!looks_like_a_path(word), "{word}");
    }
    // An address has separators in it: the caller that reads one as something else turns it away first.
    assert!(looks_like_a_path("https://x.org/a"));
}

/// What only Windows reads as a separator is one there, and a letter of a name on every other system.
#[test]
fn a_backslash_makes_a_word_a_place_where_the_system_reads_it_as_a_separator() {
    for word in [r"src\a.rs", r".\run", r"..\x", r"\Users\me", r"\\host\share", r"C:\work", "d:/work"] {
        assert_eq!(looks_like_a_path(word), cfg!(windows) || word.contains('/'), "{word}");
    }
}

#[test]
fn the_drive_that_begins_a_text_is_told_with_the_separator_that_follows_it() {
    for (text, drive) in [
        (r"C:\work\a.rs", 2),
        ("d:/work/a.rs", 2),
        (r"\\?\C:\work\a.rs", 6),
        (r"\\?\d:/work", 6),
        // A letter and a colon that no separator follows may be a file of one letter and a line (`a:12`), and a text that begins otherwise has no drive.
        ("a:12", 0),
        ("C:", 0),
        (r"C:a.rs", 0),
        (r"\\?\UNC\host\share", 0),
        (r"\\host\share", 0),
        (r"1:\work", 0),
        ("src/a.rs:4", 0),
        ("", 0),
    ] {
        assert_eq!(drive_len(text), drive, "{text}");
    }
}

#[test]
fn the_colon_that_ends_a_place_is_the_first_one_that_is_no_drives() {
    // A place in a file is the same everywhere: the first colon.
    assert_eq!(position_colon("src/a.rs:42"), Some(8));
    assert_eq!(position_colon("src/a.rs:42:7"), Some(8));
    assert_eq!(position_colon("src/a.rs"), None);
    assert_eq!(position_colon("a:12"), Some(1));
    assert_eq!(position_colon(""), None);
    // A drive has a colon that is none of it. A Unix has no drive, and a name that begins `C:` has its colon there.
    let (drive_first, with_place, verbatim) = if cfg!(windows) { (None, Some(12), Some(16)) } else { (Some(1), Some(1), Some(5)) };
    assert_eq!(position_colon(r"C:\work\a.rs"), drive_first);
    assert_eq!(position_colon(r"C:\work\a.rs:42:7"), with_place);
    assert_eq!(position_colon("C:/work/a.rs:42"), with_place);
    assert_eq!(position_colon(r"\\?\C:\work\a.rs:42"), verbatim);
}