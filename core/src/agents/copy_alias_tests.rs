//! One copy of an agent's program named two ways, and two copies that are named alike (`copies::same_file`, the rule that asks whether a copy is still the selected one). A PC does not tell `C:\Users\Анна\npm\codex.cmd`
//! from `c:/users/АННА/NPM/CODEX.CMD`, and a copy that was taken for another because a PATH spelled its folder in other capitals had its answer let go of and its version read again for nothing. The places here
//! are made up and no file is there: the rule says it by the words of the places alone. A Unix keeps every spelling apart, as it always did.

use super::copies::same_file;
use std::path::Path;

/// The script that npm leaves for Codex in the folder of an account whose name is in another alphabet and has a space in it.
const WRAPPER: &str = r"C:\Users\Анна Иванова\AppData\Roaming\npm\codex.cmd";

/// The program of the agent's own installer, in a folder of its own under the same account.
const EXE: &str = r"C:\Users\Анна Иванова\AppData\Local\Programs\Codex\codex.exe";

/// `place` as a PC may spell it another time: in capitals, in small letters, with `/` between the folders, and in the long form that `canonicalize` gives.
fn respelled(place: &str) -> Vec<String> {
    vec![place.to_uppercase(), place.to_lowercase(), place.replace('\\', "/"), format!(r"\\?\{place}")]
}

#[test]
fn a_pc_takes_two_spellings_of_one_place_for_one_copy_and_a_unix_keeps_every_spelling_apart() {
    // What `==` says of one place that is spelled another way, which is what a copy was told by: on a PC a capital and the long form make another path, and only the separators do not.
    if cfg!(windows) {
        assert_ne!(Path::new(WRAPPER), Path::new(&WRAPPER.to_uppercase()));
        assert_ne!(Path::new(WRAPPER), Path::new(&format!(r"\\?\{WRAPPER}")));
        assert_eq!(Path::new(WRAPPER), Path::new(&WRAPPER.replace('\\', "/")));
    }
    for (copy, name) in [(WRAPPER, "the script"), (EXE, "the program")] {
        for spelling in respelled(copy) {
            let is_one = same_file(Path::new(copy), Path::new(&spelling));
            assert_eq!(is_one, cfg!(windows), "{name} as {spelling}: one copy on a PC, another on a Unix");
            assert_eq!(same_file(Path::new(&spelling), Path::new(copy)), is_one, "{name} as {spelling}: the other way round says the same");
        }
        assert!(same_file(Path::new(copy), Path::new(copy)), "{name}: a copy is itself, on every system");
    }
}

#[test]
fn two_places_that_only_begin_alike_or_end_alike_are_two_copies_on_every_system() {
    let others = [
        // The program of the installer is another file than the script of npm, in either folder.
        EXE,
        r"C:\Users\Анна Иванова\AppData\Roaming\npm\codex.exe",
        r"C:\Users\Анна Иванова\AppData\Local\Programs\Codex\codex.cmd",
        // Another folder that begins with the name of the folder, another account, another disk.
        r"C:\Users\Анна Иванова\AppData\Roaming\npm2\codex.cmd",
        r"C:\Users\Анна\AppData\Roaming\npm\codex.cmd",
        r"D:\Users\Анна Иванова\AppData\Roaming\npm\codex.cmd",
        // The same name under another folder of the folder, and a name that only ends like it.
        r"C:\Users\Анна Иванова\AppData\Roaming\npm\bin\codex.cmd",
        r"C:\Users\Анна Иванова\AppData\Roaming\npm\mycodex.cmd",
    ];
    for other in others {
        assert!(!same_file(Path::new(WRAPPER), Path::new(other)), "{other} is not the script of npm");
        assert!(!same_file(Path::new(other), Path::new(WRAPPER)), "and the script of npm is not {other}");
        for spelling in respelled(other) {
            assert!(!same_file(Path::new(WRAPPER), Path::new(&spelling)), "{spelling} is not the script of npm either, in whatever capitals");
        }
    }
}
