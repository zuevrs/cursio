//! A path that begins with `~/` is below the home folder (`turn::open_target`): an answer that links `[~/.zshrc](~/.zshrc)` means that file of the person, and not a name `~` in the folder of the Thread
//! (which is no file, so the press did nothing).

#[cfg(unix)]
use super::*;

#[cfg(unix)]
#[test]
fn a_path_with_a_tilde_and_a_slash_in_front_is_below_the_home_folder() {
    let (cwd, home) = (Path::new("/work/alpha"), Path::new("/Users/me"));
    assert_eq!(open_target_from(cwd, "~/.zshrc", home), Some((PathBuf::from("/Users/me/.zshrc"), None)));
    assert_eq!(open_target_from(cwd, "~/notes/a.md:12", home), Some((PathBuf::from("/Users/me/notes/a.md"), Some(12))));
    assert_eq!(open_target_from(cwd, "`~/.config/app.toml`", home), Some((PathBuf::from("/Users/me/.config/app.toml"), None)));
    assert_eq!(open_target_from(Path::new(""), "~/a.rs", home), Some((PathBuf::from("/Users/me/a.rs"), None)), "a path below the home folder needs no folder of the Thread");
    assert_eq!(open_target_from(cwd, "~/../other/a.rs", home), Some((PathBuf::from("/Users/other/a.rs"), None)), "the dots are taken in as for any path");
}

#[cfg(unix)]
#[test]
fn a_tilde_that_is_not_the_front_of_a_slash_stays_a_name_in_the_folder_and_a_home_that_is_not_whole_is_no_home() {
    let (cwd, home) = (Path::new("/work/alpha"), Path::new("/Users/me"));
    assert_eq!(open_target_from(cwd, "~user/a.rs", home), Some((PathBuf::from("/work/alpha/~user/a.rs"), None)));
    assert_eq!(open_target_from(cwd, "~", home), Some((PathBuf::from("/work/alpha/~"), None)));
    assert_eq!(open_target_from(cwd, "~/", home), Some((PathBuf::from("/work/alpha/~"), None)), "nothing after the slash names no file below the home folder");
    // A home folder that is no whole path (a variable that is empty or says a relative place) is not trusted: the words are what they were, a name in the folder.
    for home in ["", "relative/home"] {
        assert_eq!(open_target_from(cwd, "~/a.rs", Path::new(home)), Some((PathBuf::from("/work/alpha/~/a.rs"), None)), "{home:?}");
    }
}
