// The one rule for "is this program Cursio's own" (`is_cursio_program`, b104), which every place that asks of a program's name takes: the
// wait of `agent start` and `agent prompt` for a Thread (`control::is_thread_program`), the walk up from a hook to its agent
// (`outside::is_launcher`), what is a status line of Cursio's (`limits::is_ours`) and the program that is made the Codex of a
// Thread's adapter (`acp::cli`). Each of those has its own test of what it does with the rule; these are of the rule.

use super::*;

/// The forms of an id that `build.rs` writes: the commit's short hash and, when the tree had changes that were not committed,
/// `+` and seven digits of a hash of them. A repository where 9 digits do not tell a commit from another object gets 10 or more.
const IDS: [&str; 6] = ["9d8b40f12", "9d8b40f12+0f0f0f0", "0123456789", "0123456789+abcdef0", "0123456789ab", "0123456789ab+0000000"];

#[test]
fn cursio_and_the_file_of_a_build_are_cursios_own_names() {
    assert!(is_cursio_program("cursio"));
    for id in IDS {
        // The name is the one that an update gives the build's file, not a second way of writing it.
        let file = file_of(id).unwrap();
        assert!(is_cursio_program(&file), "{file}");
        assert_eq!(build_of(&file), Some(id), "{file}");
    }
}

#[test]
fn the_name_of_a_process_that_a_system_cut_is_still_cursios() {
    // Linux names a process by 15 characters of its file's name, a Mac by 15 or 16 when it cannot read the arguments, and the file of a
    // build is longer: `cursio-9d8b40f1` is what is left of `cursio-9d8b40f12`, and of the same build with changes, as well.
    for id in IDS {
        let file = file_of(id).unwrap();
        for kept in [15, 16] {
            let cut = &file[..kept.min(file.len())];
            assert!(is_cursio_program(cut), "{cut} of {file}");
        }
    }
}

#[test]
fn a_name_that_is_not_the_file_of_a_build_is_not_cursios() {
    for name in [
        // Only the word in it, or a start that is not the program's.
        "cursiox", "my-cursio", "xcursio-9d8b40f12", "cursi", "Cursio", "", "-",
        // `file_of` would write `cursio-notes`, but no build of ours has an id that is not a hash, and a person's own program may be
        // called so. (`cursio-par` is what the pipeline's builds would make, and they are never run on a Computer; the programs that
        // `bundle.sh` makes for a kind of computer are sent and given the name of a build there, and nothing runs under their own.)
        "cursio-", "cursio-notes", "cursio-par", "cursio-1.2.3", "cursio-linux-x86_64", "cursio-linux-aarch64",
        // A hash that is too short for a cut of a build's, or in capitals (git writes them small), or with a change that is not seven digits.
        "cursio-9d8b40f", "cursio-9D8B40F12", "cursio-9d8b40f12+", "cursio-9d8b40f12+0f0f0f", "cursio-9d8b40f12+0f0f0f00", "cursio-9d8b40f12+0f0f0f0+1",
        // The file of a build that is being sent or is gone, and a name that cannot be the file of one.
        "cursio-9d8b40f12.part", "cursio-9d8b40f12 (deleted)", "cursio--9d8b40f12", "cursio-.9d8b40f12", "cursio-9d8b40f12/x",
    ] {
        assert!(!is_cursio_program(name), "{name}");
    }
    // Nothing that a program of another kind is called.
    for name in ["zsh", "claude", "codex", "node", "omp", "opencode", "cursor-agent"] {
        assert!(!is_cursio_program(name), "{name}");
    }
}

#[test]
fn the_test_binary_of_cargo_is_not_cursio_and_would_run_the_tests_again_if_it_were() {
    // Cargo names a test binary `<crate>-<16 digits of a hash>`: it must never be taken for the program that is run as Cursio (made the
    // Codex of an adapter it would run the tests, as its `app-server`; and written as a status line it would be run by Claude Code).
    assert!(!is_cursio_program("cursio-585a734bdabb9712"));
    // The binary that runs this very test, whatever cargo called it today.
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap().to_string_lossy().into_owned();
    if name.starts_with("cursio-") {
        assert!(!is_cursio_program(&name), "{name}");
    }
}

#[test]
fn the_numbers_of_the_rule_are_the_ones_that_build_rs_writes() {
    // The commit is 9 digits (`--short=9`) and the changes 7 (`{:07x}`): the rule takes 8 to 12 of the first and 7 of the second. If
    // `build.rs` writes another number, the file of a build that is run is no longer known by its name, and this says so.
    let writes = include_str!("../build.rs");
    assert!(writes.contains(r#""--short=9""#), "build.rs does not ask for 9 digits of the commit any more");
    assert!(writes.contains(r#"format!("{head}+{:07x}""#), "build.rs does not write 7 digits of the changes any more");
}
