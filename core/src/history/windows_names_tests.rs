//! The shell that a program is, told by the name at the end of its place, whichever way the place is written.

use super::*;

#[test]
fn a_shell_is_known_by_the_name_at_the_end_of_its_place_and_a_login_shell_by_the_dash_before_it() {
    assert_eq!(Kind::of("/bin/zsh"), Some(Kind::Zsh));
    assert_eq!(Kind::of("-zsh"), Some(Kind::Zsh));
    assert_eq!(Kind::of("/usr/local/bin/fish"), Some(Kind::Fish));
    assert_eq!(Kind::of("sh"), Some(Kind::Bash));
    assert_eq!(Kind::of("/bin/nu"), None);
}

#[cfg(windows)]
#[test]
fn on_windows_a_shell_is_known_by_its_name_with_either_slash_and_without_its_ending() {
    assert_eq!(Kind::of(r"C:\Program Files\Git\bin\bash.exe"), Some(Kind::Bash));
    assert_eq!(Kind::of("C:/Program Files/Git/usr/bin/bash.exe"), Some(Kind::Bash));
    assert_eq!(Kind::of("/usr/bin/zsh"), Some(Kind::Zsh));
    assert_eq!(Kind::of(r"C:\Windows\System32\cmd.exe"), None);
}