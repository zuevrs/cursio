//! Tells the program which build it is (`cursio --build`): the commit it was
//! built from, and, when the tree had changes that were not committed, a short
//! hash of them. Two builds that say the same thing are the same program, which
//! is how a window says whether the Cursio on another computer is this one or
//! needs to be brought up to date. Where there is no git (a tarball), the build
//! is `unknown`, and `CURSIO_BUILD` in the environment says what it is instead.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::process::Command;

// What is built into the two programs of Windows (their icon, and as the next commits add them their version block and their manifest). It is a
// host of Windows that has a resource compiler, so the module and its call are for that host and for no other: on a Mac or on Linux this file
// is what it was, and a program that is not for Windows is left alone even on a Windows host (`resource::embed` ends first).
#[cfg(windows)]
#[path = "release/windows/resource.rs"]
mod resource;

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn id() -> String {
    if let Some(said) = std::env::var("CURSIO_BUILD").ok().map(|said| said.trim().to_string()).filter(|said| !said.is_empty()) {
        return said;
    }
    let Some(head) = git(&["rev-parse", "--short=9", "HEAD"]).map(|head| head.trim().to_string()).filter(|head| !head.is_empty())
    else {
        return "unknown".to_string();
    };
    // What was changed and not committed makes it another build than the commit.
    match git(&["diff", "HEAD"]).filter(|diff| !diff.is_empty()) {
        Some(diff) => {
            let mut hasher = DefaultHasher::new();
            diff.hash(&mut hasher);
            format!("{head}+{:07x}", hasher.finish() & 0x0fff_ffff)
        }
        None => head,
    }
}

fn main() {
    println!("cargo:rerun-if-env-changed=CURSIO_BUILD");
    // What the program is made of: the id is made again when any of it changes.
    for path in ["build.rs", "Cargo.toml", "Cargo.lock", "src", "assets", "extensions"] {
        println!("cargo:rerun-if-changed={path}");
    }
    // And when a commit is made or another one is checked out.
    for path in [".git/HEAD", ".git/refs", ".git/packed-refs"] {
        if Path::new(path).exists() {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    println!("cargo:rustc-env=CURSIO_BUILD={}", id());
    #[cfg(windows)]
    resource::embed();
}
