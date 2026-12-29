//! The file that the aliases of the person's zsh are kept in for the shell that completes, when the person keeps their dotfiles in a
//! repository and the file is a link into it: it is a link after the aliases are kept again, and the file that it points at has them.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;

#[cfg(unix)]
#[test]
fn a_link_at_the_file_of_aliases_stays_a_link_when_the_aliases_are_kept_again() {
    // With this set the aliases are asked of a zsh in a pseudo terminal, which is not what is looked at here (and is not run on this Mac).
    if std::env::var_os("CURSIO_PTY_COMPLETE").is_some() {
        return;
    }
    let dir = kit::folder("aliases-links");
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join(".zshrc"), "alias go='cd'\n").unwrap();
    let kept = dir.join("data").join("aliases.zsh");
    kit::links_stay_links(&kept, b"alias older='true'\n", || {
        let _ = keep_aliases(&kept, Some(&home));
    });
    let _ = std::fs::remove_dir_all(&dir);
}
