//! Tells the program which build it is (`cursio --build`): the commit it was
//! built from, and, when the tree had changes that were not committed, a short
//! hash of them. Two builds that say the same thing are the same program, which
//! is how a window says whether the Cursio on another computer is this one or
//! needs to be brought up to date. Where there is no git (a tarball), the build
//! is `unknown`, and `CURSIO_BUILD` in the environment says what it is instead.
//! What git is asked, and which of its files are watched so that it is asked
//! again after a commit (in a worktree too, where `.git` is a file), is in
//! `release/stamp.rs`, which `src/build_stamp_tests.rs` includes to try it.

use std::path::PathBuf;

#[path = "release/stamp.rs"]
mod stamp;

// What is built into the two programs of Windows (their icon, and as the next commits add them their version block and their manifest). It is a
// host of Windows that has a resource compiler, so the module and its call are for that host and for no other: on a Mac or on Linux this file
// is what it was, and a program that is not for Windows is left alone even on a Windows host (`resource::embed` ends first).
#[cfg(windows)]
#[path = "release/windows/resource.rs"]
mod resource;

/// What the environment says the build is: the id that a script of the package names, or one that is given to a build outside git.
fn said_by_the_environment() -> Option<String> {
    std::env::var("CURSIO_BUILD").ok().map(|said| said.trim().to_string()).filter(|said| !said.is_empty())
}

fn main() {
    println!("cargo:rerun-if-env-changed=CURSIO_BUILD");
    // What the program is made of: the id is made again when any of it changes.
    for path in ["build.rs", "Cargo.toml", "Cargo.lock", "src", "assets", "extensions"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let root = std::env::var_os("CARGO_MANIFEST_DIR").map_or_else(|| PathBuf::from("."), PathBuf::from);
    let said = said_by_the_environment();
    // And when a commit is made or another one is checked out: git is asked where it keeps that, because in a worktree `.git` is a file and has no
    // `HEAD` or `refs` in it. An id that the environment gives is not git's, so nothing of git is watched then.
    if said.is_none() {
        for path in stamp::watched(&root) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    println!("cargo:rustc-env=CURSIO_BUILD={}", said.unwrap_or_else(|| stamp::id(&root)));
    #[cfg(windows)]
    resource::embed();
}
