//! The line `system` of `about.txt`, which a problem report is first read for. On Windows it was empty (`/usr/bin/sw_vers` and `uname` are a Mac's and a Unix's), so that a report from a
//! Windows PC said which Cursio it was and nothing of what it ran on.

use super::*;

/// The text after `system` on its line of the about file.
#[cfg(windows)]
fn system_said() -> String {
    let text = about(0);
    let line = text.lines().find(|line| line.starts_with("system")).expect("the about file has a line `system`");
    line.trim_start_matches("system").trim().to_string()
}

#[cfg(windows)]
#[test]
fn the_about_file_of_a_windows_pc_says_which_windows_it_is() {
    let said = system_said();
    assert!(said.starts_with("Windows"), "the line `system` says what the report was made on: {said:?}");
    assert!(said.chars().any(|letter| letter.is_ascii_digit()), "and its version: {said:?}");
}

#[test]
fn the_system_line_of_a_windows_is_made_of_the_number_that_ver_prints_in_any_language() {
    assert_eq!(windows_system("Microsoft Windows [Version 10.0.26200.6584]", "x86_64"), "Windows 11 (10.0.26200.6584 x86_64)");
    assert_eq!(windows_system("Microsoft Windows [Version 10.0.19045.5198]", "x86_64"), "Windows (10.0.19045.5198 x86_64)", "a build before 22000 is a Windows 10, which says 10.0 too");
    assert_eq!(windows_system("Microsoft Windows [Версия 10.0.22631.4602]", "aarch64"), "Windows 11 (10.0.22631.4602 aarch64)", "the word before the number is not read");
    assert_eq!(windows_system("", "x86_64"), "Windows (the version was not told; x86_64)", "a system that says no number is still named");
}