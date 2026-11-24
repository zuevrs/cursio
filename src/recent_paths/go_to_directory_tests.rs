//! The line that makes a shell that waits for a command go to a folder (`Go to recent folder...`): what it puts away, what it says and how it ends, that a folder on another drive is
//! gone to in `cmd` as well, and that a name that could cut the line short or run a second command gives none.

use super::*;
use crate::os_shell::form_of;
use crate::testkit::whole;

/// What the line is made of apart from the folder: the key that puts the typed line away, the words that the shell of a new pane has for going into a folder, and Return. The words are the
/// shell's own (`os_shell::Typed::enter`): `cd ` for a POSIX shell, which is all that a Unix types into, `cd /d ` for `cmd` and `Set-Location -LiteralPath ` for PowerShell, which a window on
/// Windows types into by the shell that its panes start with. (This was `cd ` for every shell; it is mended to the shell's spelling.)
fn around(folder: &str) -> String {
    format!("\u{15}{}\r", crate::os_shell::typed_form().enter(folder))
}

#[test]
fn the_line_puts_away_what_was_being_typed_then_changes_the_folder_whole_and_ends_with_return() {
    let plain = PathBuf::from(whole("/Users/me/work/app"));
    assert_eq!(cd_input(&plain), Some(around(&typed(&plain, false))), "the path is quoted as the list of recent paths quotes it, and not typed twice");
    let blank = PathBuf::from(whole("/Users/me/work app"));
    let line = cd_input(&blank).expect("a name with a blank is typed");
    assert_eq!(line, around(&typed(&blank, false)));
    assert_ne!(typed(&blank, false), blank.display().to_string(), "a blank is kept in one word by the quotes, so the shell does not go to `/Users/me/work`");
}

#[test]
fn a_name_with_a_mark_of_the_shell_in_it_is_one_word_and_the_line_has_no_key_but_the_two_it_needs() {
    let tricky = PathBuf::from(whole("/tmp/it's a $(touch x) `y` ; z & w"));
    let line = cd_input(&tricky).expect("quotes keep it whole");
    let keys: Vec<char> = line.chars().filter(|ch| ch.is_control()).collect();
    assert_eq!(keys, ['\u{15}', '\r'], "the key that puts the line away and Return, and no key of the name's: {line:?}");
    assert!(line.starts_with('\u{15}') && line.ends_with('\r'));
}

#[test]
fn a_name_that_holds_a_key_gives_no_line() {
    for hostile in ["/tmp/a\nrm -rf x", "/tmp/a\rb", "/tmp/a\u{3}b", "/tmp/a\u{1b}b", "/tmp/a\u{7f}b", "/tmp/a\u{15}b"] {
        assert_eq!(cd_input(Path::new(&whole(hostile))), None, "{hostile:?}: it would reach the shell as a key");
    }
}

#[test]
fn a_folder_on_another_drive_is_gone_to_in_cmd_with_the_switch_that_changes_the_drive_and_powershell_reads_the_folder_as_a_literal_path() {
    // `cd` alone in `cmd` sets the folder that the other drive keeps and leaves the shell on the drive it was on, so the line says `/d`. PowerShell has no `/d` (a switch there is read as a name),
    // and a plain `cd` there reads `[` and `]` of a folder's name as a wildcard: it is given the folder as a literal path. The POSIX shells change drive and folder with `cd` itself.
    // (Mended with the hunt's `Typed::enter` for this line: this was the line of `Typed::cd`, which said a plain `cd` for PowerShell, and `Typed::cd` is gone.)
    let folder = r"D:\work app";
    let line = |shell: &str| {
        let form = form_of(Path::new(shell));
        form.enter(&form.quote(folder).expect("a name with no control character"))
    };
    assert_eq!(line("C:\\Windows\\System32\\cmd.exe"), "cd /d \"D:\\work app\"");
    assert_eq!(line("pwsh"), "Set-Location -LiteralPath 'D:\\work app'", "PowerShell 7 has no switch and reads the folder as it is");
    assert_eq!(line("powershell.exe"), "Set-Location -LiteralPath 'D:\\work app'", "Windows PowerShell has no switch and reads the folder as it is");
    assert_eq!(line("/bin/zsh"), "cd 'D:\\work app'", "a POSIX shell has no switch");
    assert!(!line("/bin/bash").contains("/d "), "and no other shell is given one");
}
