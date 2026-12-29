//! The aliases of the person's zsh are kept for the shell that completes, for the person alone: an alias can carry a token.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

#[cfg(unix)]
#[test]
fn the_aliases_of_the_persons_zsh_are_kept_for_the_person_alone() {
    // With this set the aliases are asked of a zsh in a pseudo terminal, which is not what is looked at here (and is not run on this Mac).
    if std::env::var_os("CURSIO_PTY_COMPLETE").is_some() {
        return;
    }
    let dir = kit::folder("aliases-mode");
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join(".zshrc"), "alias deploy='API_TOKEN=abc ./deploy'\n").unwrap();
    let kept = dir.join("data").join("aliases.zsh");
    assert!(keep_aliases(&kept, Some(&home)));
    assert_eq!(std::fs::metadata(&kept).unwrap().permissions().mode() & 0o777, 0o600);
    let _ = std::fs::remove_dir_all(&dir);
}
