//! Which panes are in a folder (b2467): the folder is as git or `canonical` says it, and a pane's folder is as its shell says it. Windows reads the case of the letters, the slash that leans the
//! other way and the `\\?\` of a real path as nothing, so a pane whose shell said `c:\users\me\work\fix\src` is in the task `C:\Users\Me\work\fix`: it is closed with the task and it is the agent
//! that taking the task away would cut short. A Unix tells the letters apart, as it always did.

use super::*;

#[test]
fn a_pane_is_in_the_folder_of_a_task_when_its_shell_says_the_folder_or_one_in_it_and_on_windows_in_any_spelling_the_system_reads_alike() {
    let root = Path::new(if cfg!(windows) { r"C:\Users\Me\work\fix" } else { "/Users/Me/work/fix" });
    let beside = Path::new(if cfg!(windows) { r"C:\Users\Me\work\fix2" } else { "/Users/Me/work/fix2" });
    assert!(pane_in(Some(root), root));
    assert!(pane_in(Some(&root.join("src").join("deep")), root));
    assert!(!pane_in(None, root), "a pane that has not said where it is is in no folder");
    assert!(!pane_in(root.parent(), root), "the folder above is not in it");
    assert!(!pane_in(Some(beside), root), "a folder whose name begins with the same letters is another folder");
    #[cfg(windows)]
    {
        for said in [r"c:\users\me\work\fix\src", "C:/Users/Me/work/fix/src", r"\\?\C:\Users\Me\work\fix\src", r"C:\USERS\ME\WORK\FIX", r"C:\Users\Me\work\fix\"] {
            assert!(pane_in(Some(Path::new(said)), root), "{said}");
        }
        assert!(!pane_in(Some(Path::new(r"c:\users\me\work\fix2")), root));
        assert!(!pane_in(Some(Path::new(r"D:\Users\Me\work\fix")), root), "the same names on another drive");
    }
    #[cfg(not(windows))]
    {
        assert!(!pane_in(Some(Path::new("/users/me/work/fix/src")), root), "a letter of another case is another folder");
    }
}
