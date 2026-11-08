//! What the completion takes from the PATH. The one it makes for the shells that it asks (and reads back for the programs that it offers) is cut
//! by the letter that the system cuts a PATH by, and a program that it offers is a file that the system runs: on Windows one that has the
//! ending of a program, and not a text or a library in the same folder.

use super::*;

#[test]
fn the_path_that_the_completion_makes_has_the_folders_of_the_path_it_started_from_first_and_whole() {
    let own = std::env::var_os("PATH").unwrap_or_default();
    let kept = crate::agents::path_dirs(&own);
    let made = path();
    let read = crate::agents::path_dirs(std::ffi::OsStr::new(&made));
    let first: Vec<PathBuf> = read.into_iter().take(kept.len()).collect();
    assert_eq!(first, kept, "the PATH that was made is {made:?}");
}

#[cfg(windows)]
#[test]
fn a_program_is_offered_by_the_ending_that_it_is_run_with_and_a_text_or_a_library_beside_it_is_not() {
    let bin = crate::testkit::scratch::fresh("complete-windows-programs");
    for name in ["tool.exe", "tool.cmd", "tool.dll", "tool.txt"] {
        std::fs::write(bin.join(name), "x").unwrap();
    }
    let path = bin.display().to_string();
    let offered: Vec<String> = complete_commands(&bin, "tool", &HashMap::new(), Some(&path)).into_iter().map(|candidate| candidate.word).collect();
    assert!(offered.contains(&"tool.exe".to_string()) && offered.contains(&"tool.cmd".to_string()), "{offered:?}");
    assert!(!offered.iter().any(|word| word.ends_with(".txt") || word.ends_with(".dll")), "{offered:?}");
}