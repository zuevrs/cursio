// The one rule for "is this program Cursio's own" (`is_cursio_program`, b104), which every place that asks of a program's name takes: the
// wait of `agent start` and `agent prompt` for a Thread (`control::is_thread_program`), the walk up from a hook to its agent
// (`outside::is_launcher`), what is a status line of Cursio's (`limits::is_ours`) and the program that is made the Codex of a
// Thread's adapter (`acp::cli`). Each of those has its own test of what it does with the rule; these are of the rule. `is_cursio_path`
// (b129) is the same rule for a place that has a path, with the link `current` of a Mac Computer's Cursio added to it.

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
    // the id that `build.rs` writes has another number, the file of a build that is run is no longer known by its name, and this says so.
    // The id is made in `release/stamp.rs` now (`build.rs` takes it from there, so that a test can make it on a repository of its own).
    let writes = include_str!("../../release/stamp.rs");
    assert!(writes.contains(r#""--short=9""#), "release/stamp.rs does not ask for 9 digits of the commit any more");
    assert!(writes.contains(r#"format!("{head}+{:07x}""#), "release/stamp.rs does not write 7 digits of the changes any more");
}

#[test]
fn a_path_is_cursios_by_the_name_of_its_file_in_any_folder_and_by_the_link_of_an_update_in_the_folder_that_makes_it() {
    // The rule for a path is the rule for a name over its last part: whatever is Cursio's by name is so wherever it is.
    for id in IDS {
        let file = file_of(id).unwrap();
        for dir in ["", "/", "./", "/usr/local/bin/", "/home/me/.cursio/bin/", "~/.cursio/bin/", "$HOME/.cursio/bin/", "/Users/my name/.cursio/bin/"] {
            assert!(is_cursio_path(format!("{dir}{file}")), "{dir}{file}");
        }
    }
    for dir in ["", "/", "/usr/local/bin/", "/Applications/Cursio.app/Contents/MacOS/"] {
        assert!(is_cursio_path(format!("{dir}cursio")), "{dir}cursio");
    }
    // The link of an update is what a Mac tells a program of itself (`current_exe`, the first argument of its process), and it is Cursio's
    // by the folder it is in, `CURRENT`, written out from a home, the shell's or by a relative path.
    for path in [
        "/Users/me/.cursio/bin/current",
        "/home/me/.cursio/bin/current",
        "/Users/my name/.cursio/bin/current",
        "~/.cursio/bin/current",
        "$HOME/.cursio/bin/current",
        ".cursio/bin/current",
        "./.cursio/bin/current",
        "/.cursio/bin/current",
    ] {
        assert!(is_cursio_path(path), "{path}");
    }
}

#[test]
fn a_program_that_is_only_called_current_is_no_ones_but_its_owners_and_neither_is_a_path_that_is_not_the_link() {
    for path in [
        // The name alone, and the name in another folder than the one that an update makes.
        "current",
        "./current",
        "/usr/local/bin/current",
        "/Users/me/.cursio/current",
        "/Users/me/cursio/bin/current",
        "/Users/me/.cursio/bin2/current",
        "/Users/me/x.cursio/bin/current",
        // What goes on past the link, another name in its folder, a name that only ends or begins like it, and the case it was not written in.
        "/Users/me/.cursio/bin/current/x",
        "/Users/me/.cursio/bin/previous",
        "/Users/me/.cursio/bin/current2",
        "/Users/me/.cursio/bin/xcurrent",
        "/Users/me/.cursio/bin/Current",
        // No file at all, and what is not the file of a build.
        "",
        "/",
        "..",
        "/Users/me/.cursio/bin/cursio-notes",
        "/work/target/release/deps/cursio-585a734bdabb9712",
    ] {
        assert!(!is_cursio_path(path), "{path:?}");
    }
}
