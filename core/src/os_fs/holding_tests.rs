//! Which folder of a Thread holds a file that its words name (`first_holding`), told by the words alone: no disk is asked, and the computers, shares and drives are made up (`probe-host`, `Z:`): no name in a test is
//! ever looked up. The chips of an answer ask the disk about a path only below one of these folders, so what is held here is all that a share or a drive that the Thread has no part in is kept out by.

use super::*;

/// The folder of a Thread, in the spelling that this system has.
const HOME: &str = if cfg!(windows) { r"C:\Work\Alpha" } else { "/work/alpha" };
const BESIDE: &str = if cfg!(windows) { r"C:\Work\Beta" } else { "/work/beta" };

/// Which of `folders` holds `path`, as text.
fn holding<'a>(path: &str, folders: &[&'a str]) -> Option<&'a str> {
    let found = first_holding(Path::new(path), folders.iter().map(|folder| Path::new(*folder)))?;
    folders.iter().copied().find(|folder| Path::new(folder) == found)
}

#[test]
fn a_folder_holds_what_is_below_it_and_the_first_folder_that_does_is_the_one_told() {
    assert_eq!(holding(&format!("{HOME}/src/a.rs"), &[HOME]), Some(HOME));
    assert_eq!(holding(HOME, &[HOME]), Some(HOME), "the folder itself is its own");
    assert_eq!(holding(&format!("{BESIDE}/src/a.rs"), &[HOME]), None, "a folder beside it is not below it");
    assert_eq!(holding(&format!("{BESIDE}/src/a.rs"), &[HOME, BESIDE]), Some(BESIDE), "the one that has it, of several");
    let inside = format!("{HOME}/vendor/lib");
    assert_eq!(holding(&format!("{inside}/a.rs"), &[HOME, &inside]), Some(HOME), "the first that holds it is told, the Thread's own among them");
    assert_eq!(holding(&format!("{inside}/a.rs"), &[&inside, HOME]), Some(inside.as_str()));
    assert_eq!(holding(&format!("{HOME}-old/a.rs"), &[HOME]), None, "a folder that only begins as its name does is another folder");
    assert_eq!(holding(&format!("{HOME}x/a.rs"), &[HOME]), None);
    assert_eq!(holding(&format!("{HOME}/a.rs"), &[]), None, "no folder, no file of it");
}

#[test]
fn a_folder_that_is_empty_holds_nothing_though_everything_is_below_it_by_the_words() {
    assert_eq!(holding(&format!("{HOME}/a.rs"), &[""]), None);
    assert_eq!(holding(&format!("{HOME}/a.rs"), &["", HOME]), Some(HOME), "and the folders after it are asked as they were");
    assert_eq!(holding("", &[""]), None);
    let everything = if cfg!(windows) { r"D:\anywhere\a.rs" } else { "/anywhere/a.rs" };
    assert_eq!(holding(everything, &[""]), None, "a Thread that has no folder has no file below it");
}

/// A drive and a folder of it, in the spelling that an agent writes and the one that a program prints: one place, which Windows does not tell apart and `Path::starts_with` does.
#[cfg(windows)]
#[test]
fn a_drive_and_a_folder_in_any_of_their_spellings_are_one_place() {
    let folder = r"C:\Work\Alpha";
    for path in [r"C:\Work\Alpha\src\a.rs", r"c:\work\alpha\src\a.rs", "C:/Work/Alpha/src/a.rs", r"C:\WORK\ALPHA\SRC\A.RS", r"\\?\C:\Work\Alpha\src\a.rs", r"\\?\c:\work\ALPHA\src\a.rs", r"C:\Work\Alpha\"] {
        assert_eq!(holding(path, &[folder]), Some(folder), "{path}");
    }
    for spelled in [r"c:\work\alpha", "C:/Work/Alpha/", r"\\?\C:\Work\Alpha", r"C:\Work\Alpha\\"] {
        assert_eq!(holding(r"C:\Work\Alpha\src\a.rs", &[spelled]), Some(spelled), "the folder as {spelled}");
    }
    for path in [r"C:\Work\Alpha-old\a.rs", r"C:\Work\Alphabet\a.rs", r"D:\Work\Alpha\a.rs", r"Z:\Work\Alpha\a.rs", r"C:\Work\a.rs", r"C:\a.rs", r"\\probe-host\share\Work\Alpha\a.rs", r"\\?\D:\Work\Alpha\a.rs"] {
        assert_eq!(holding(path, &[folder]), None, "{path}");
    }
}

/// A folder on a share is a folder of the computer that is named, and no other share of it, no other computer and no drive is below it, however the share is spelled.
#[cfg(windows)]
#[test]
fn a_folder_on_a_share_holds_what_is_on_that_share_below_it_in_any_spelling_and_nothing_of_another_share_or_a_drive() {
    let folder = r"\\probe-host\Share\Proj";
    for path in [r"\\probe-host\Share\Proj\src\a.rs", r"\\PROBE-HOST\share\proj\src\a.rs", "//probe-host/share/proj/src/a.rs", r"\\?\UNC\probe-host\share\proj\src\a.rs", r"\\?\UNC\PROBE-HOST\Share\Proj\a.rs"] {
        assert_eq!(holding(path, &[folder]), Some(folder), "{path}");
    }
    for path in [
        r"\\probe-host\Share\Proj-2\a.rs",
        r"\\probe-host\Share\a.rs",
        r"\\probe-host\Other\Proj\a.rs",
        r"\\probe-host2\Share\Proj\a.rs",
        r"\\probe-other\Share\Proj\a.rs",
        r"\\?\UNC\probe-other\share\proj\a.rs",
        r"C:\probe-host\Share\Proj\a.rs",
        r"Z:\Proj\a.rs",
        r"\\.\pipe\probe-host\Share\Proj",
    ] {
        assert_eq!(holding(path, &[folder]), None, "{path}");
    }
    // The folder that is the share itself holds the files of the share and no other share of the computer.
    assert_eq!(holding(r"\\probe-host\Share\a.rs", &[r"\\probe-host\share"]), Some(r"\\probe-host\share"));
    assert_eq!(holding(r"\\probe-host\Share2\a.rs", &[r"\\probe-host\share"]), None);
}

/// The Thread's own folder is local and its agent has a folder that is on a share, or on a drive that is mapped to one (which no word tells from a disk of this computer): each holds what is below it, and the share of
/// another computer that no one gave the Thread holds nothing.
#[cfg(windows)]
#[test]
fn a_folder_that_the_agent_has_on_a_share_or_a_mapped_drive_holds_its_own_files_and_the_one_it_was_not_given_holds_none() {
    let (own, share, mapped) = (r"C:\Work\Alpha", r"\\probe-host\Share\Docs", r"Z:\Shared");
    let given = [own, share, mapped];
    assert_eq!(holding(r"C:\Work\Alpha\a.rs", &given), Some(own));
    assert_eq!(holding(r"//PROBE-HOST/share/docs/a.md", &given), Some(share));
    assert_eq!(holding(r"z:/shared/a.md", &given), Some(mapped));
    for path in [r"\\probe-host\Share\Other\a.md", r"\\probe-other\Share\Docs\a.md", r"Y:\Shared\a.md", r"Z:\Other\a.md", r"Z:\SharedToo\a.md", r"D:\Work\Alpha\a.rs"] {
        assert_eq!(holding(path, &given), None, "{path}");
    }
}
