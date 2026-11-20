//! A rate limit rotates the active profile: the store is written with the next one active, and the Thread is told which profile it is
//! on now. When the store cannot be written the next start is on the profile that was active, so nothing may be told of a switch: the
//! rotation gives back no profile (b102), and since b114 it gives back why, where it gave back what "no other profile" gives. Every file
//! is in a folder of the test's own.

use super::*;
use crate::atomic_file::kit;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

/// What puts a folder that nobody may write in right again, so that the test's folder can be taken away even when an assertion fails.
#[cfg(unix)]
struct Shut(PathBuf);

#[cfg(unix)]
impl Drop for Shut {
    fn drop(&mut self) {
        let _ = crate::os_fs::set_mode(&self.0, 0o755);
    }
}

/// The super-user writes where a folder says nobody may, so a refused write cannot be shown by one.
#[cfg(unix)]
fn is_super_user() -> bool {
    // SAFETY: `geteuid` only reads the credentials of this process.
    unsafe { libc::geteuid() == 0 }
}

fn active(base: &Path, product: Product) -> Option<String> {
    list_in(base, Some(product), 1_000).into_iter().find(|info| info.active).map(|info| info.profile)
}

#[test]
fn a_rotation_whose_store_cannot_be_written_switched_nothing_and_gives_back_why() {
    let base = kit::folder("accounts-refused");
    add_in(&base, Product::Claude, "work", 100).unwrap();
    add_in(&base, Product::Claude, "team", 100).unwrap();
    // A folder where the file of the accounts should be: the store cannot be written, and the profiles are found by their folders.
    std::fs::remove_file(state_file(&base)).unwrap();
    std::fs::create_dir(state_file(&base)).unwrap();
    assert!(save_store(&base, &Store::default()).is_err());
    // Mended to the new fact (b114): this said `.is_none()`, which is also what there being no other profile gives (b102); the failure
    // is what comes back now, with its cause, and no profile.
    assert_eq!(
        rotate_on_limit_in(&base, Product::Claude, "work", 101),
        Err("it is a folder, not a file".to_string()),
        "a switch that was not stored was given back as made, or as if there were no other profile"
    );
    // The same when there is no other profile at all: the store is what stops it first, and nothing else came of it.
    std::fs::remove_dir_all(base.join("claude").join("team")).unwrap();
    assert_eq!(rotate_on_limit_in(&base, Product::Claude, "work", 102), Err("it is a folder, not a file".to_string()));
    assert!(state_file(&base).is_dir(), "nothing was made in the place of the store");
    let _ = std::fs::remove_dir_all(&base);
}

#[cfg(unix)]
#[test]
fn the_note_of_a_rate_limit_does_not_say_that_a_profile_was_switched_to_when_the_store_could_not_be_written() {
    if is_super_user() {
        return;
    }
    let base = kit::folder("accounts-refused-note");
    add_in(&base, Product::Claude, "work", 100).unwrap();
    add_in(&base, Product::Claude, "team", 100).unwrap();
    set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    // The store is read through a link into a folder that nobody may write in: it reads as it was, and nothing is written over it.
    let shut = base.join("shut");
    std::fs::create_dir(&shut).unwrap();
    std::fs::rename(state_file(&base), shut.join(STATE_FILE)).unwrap();
    std::os::unix::fs::symlink(shut.join(STATE_FILE), state_file(&base)).unwrap();
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o555)).unwrap();
    let put_right = Shut(shut);
    assert_eq!(active(&base, Product::Claude).as_deref(), Some("work"));

    let outcome = on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", 101).unwrap();
    assert_eq!(outcome.exhausted_profile, "work");
    assert!(outcome.next_profile.is_none() && outcome.handoff_env.is_none(), "a profile that was not switched to was handed over: {outcome:?}");
    assert!(!outcome.auto_rotated, "the Thread was told that the active profile was rotated");
    // Mended to the new fact (b114): the store could not take the change, and the line says that and why, where it said that there was no
    // other profile, which was not true (there is `team`).
    assert_eq!(outcome.note(), "Rate limit reached on profile work; could not save the change: permission was denied");
    assert_eq!(active(&base, Product::Claude).as_deref(), Some("work"), "the next start is on the profile it was on");
    drop(put_right);
    let _ = std::fs::remove_dir_all(&base);
}

/// The same where the accounts cannot make a folder that nobody may write in: the file of the accounts is marked read-only, which it is read through and which a write
/// that puts a new file in its place is refused by.
#[cfg(windows)]
#[test]
fn the_note_of_a_rate_limit_does_not_say_that_a_profile_was_switched_to_when_the_store_is_marked_read_only() {
    let base = kit::folder("accounts-refused-note-read-only");
    add_in(&base, Product::Claude, "work", 100).unwrap();
    add_in(&base, Product::Claude, "team", 100).unwrap();
    set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    crate::os_fs::set_mode(&state_file(&base), 0o444).unwrap();
    assert_eq!(active(&base, Product::Claude).as_deref(), Some("work"));

    let outcome = on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", 101).unwrap();
    assert_eq!(outcome.exhausted_profile, "work");
    assert!(outcome.next_profile.is_none() && outcome.handoff_env.is_none(), "a profile that was not switched to was handed over: {outcome:?}");
    assert!(!outcome.auto_rotated, "the Thread was told that the active profile was rotated");
    assert!(outcome.note().starts_with("Rate limit reached on profile work; could not save the change: "), "{}", outcome.note());
    assert_eq!(active(&base, Product::Claude).as_deref(), Some("work"), "the next start is on the profile it was on");
    let _ = crate::os_fs::set_mode(&state_file(&base), 0o644);
    let _ = std::fs::remove_dir_all(&base);
}