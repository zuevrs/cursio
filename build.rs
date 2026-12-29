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

/// What cargo is told to watch when the environment says the id (`CURSIO_BUILD`, as the scripts that check the package do): what the script and the
/// package are made of, and neither the sources nor git. An id that is said is the same whatever the tree is, so an edit of a source file or a commit
/// cannot change it, and a cache of builds that keys the units of the package on what this script watches took the edit of one file under `src` for a
/// reason to build the units again, also those of the build with no window, which never read a window file: the same edit made in a second checkout
/// missed the cache for every one of them.
const WATCHED_WHEN_SAID: &[&str] = &["build.rs", "Cargo.toml", "Cargo.lock", "assets", "extensions"];

/// What cargo is told to watch when git is asked for the id: what the program is made of (the id is made again when any of it changes). The files of
/// git that change when a commit is made or another one is checked out are not in this list, because `stamp::watched` asks git where it keeps them: in
/// a worktree `.git` is a file and has no `HEAD` or `refs` in it. A build of a person's own says no id, so for it the sources are watched as they were.
const WATCHED_WHEN_ASKED: &[&str] = &["build.rs", "Cargo.toml", "Cargo.lock", "src", "assets", "extensions"];

/// What the environment says the build is: the id that a script of the package names, or one that is given to a build outside git.
fn said_by_the_environment() -> Option<String> {
    std::env::var("CURSIO_BUILD").ok().map(|said| said.trim().to_string()).filter(|said| !said.is_empty())
}

fn main() {
    // The scripted binary and the engine's test library share the strict protocol checks.
    println!("cargo:rustc-check-cfg=cfg(test_support)");
    println!("cargo:rerun-if-env-changed=CURSIO_BUILD");
    let root = std::env::var_os("CARGO_MANIFEST_DIR").map_or_else(|| PathBuf::from("."), PathBuf::from);
    // A Mac run straight from the checkout has no Resources folder. Never put the builder's path in a release.
    println!("cargo:rerun-if-env-changed=CURSIO_RELEASE_REPO");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") && std::env::var_os("CURSIO_RELEASE_REPO").is_none() {
        println!("cargo:rustc-env=CURSIO_DEV_ROOT={}", root.display());
    }
    // Asked once, so that what is watched and the id that is stamped cannot disagree about whether the environment gave the id.
    let said = said_by_the_environment();
    // What the program is made of: the id is made again when any of it changes (an id that is said is not made of the tree, so then no source is watched).
    let watched = if said.is_some() { WATCHED_WHEN_SAID } else { WATCHED_WHEN_ASKED };
    for &path in watched {
        println!("cargo:rerun-if-changed={path}");
    }
    // And when a commit is made or another one is checked out: git is asked where it keeps that, because in a worktree `.git` is a file and has no
    // `HEAD` or `refs` in it. An id that the environment gives is not git's, so nothing of git is watched then.
    if said.is_none() {
        // Missing paths would make every build dirty before the workspace split.
        for folder in ["core", "testkit", "crates"] {
            if root.join(folder).is_dir() {
                println!("cargo:rerun-if-changed={folder}");
            }
        }
        for path in stamp::watched(&root) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    println!("cargo:rustc-env=CURSIO_BUILD={}", said.unwrap_or_else(|| stamp::id(&root)));
    #[cfg(windows)]
    resource::embed();
}
