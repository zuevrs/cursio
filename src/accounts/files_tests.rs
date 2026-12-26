//! The accounts store (`accounts.json`: which profile is active, whether to rotate, what each profile's quota says): one that cannot be
//! read is kept beside the one that replaces it, and one that can is not copied.

use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-accounts-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_store_that_cannot_be_read_is_kept_beside_the_one_that_replaces_it() {
    for (name, unread) in [
        ("cut", "{\"products\": {\"codex\": {\"active\": \"alpha\", \"profiles\": {\"alpha\": {\"status\": "),
        ("shape", "[1, 2]"),
        ("text", "not json"),
    ] {
        let base = folder(name);
        std::fs::write(base.join(STATE_FILE), unread).unwrap();
        add_in(&base, Product::Codex, "beta", 1_760_000_000).unwrap();
        assert_eq!(
            std::fs::read_to_string(base.join("accounts.json.bad")).unwrap_or_default(),
            unread,
            "{name}: what could not be read was thrown away"
        );
        let kept = std::fs::read_to_string(base.join(STATE_FILE)).unwrap();
        assert!(kept.contains("beta"), "{name}: {kept}");
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[test]
fn a_store_that_cannot_be_read_is_kept_for_the_person_alone_and_is_on_the_disk_before_the_new_one_takes_its_place() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let base = folder("kept-private");
    std::fs::write(base.join(STATE_FILE), "[1, 2]").unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(base.join(STATE_FILE), std::fs::Permissions::from_mode(0o644)).unwrap();
    let before = crate::atomic_file::kit::synced_here();
    add_in(&base, Product::Codex, "beta", 1_760_000_000).unwrap();
    let copy = base.join("accounts.json.bad");
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[1, 2]");
    // A mode is a Unix's: a Windows has none to read back.
    #[cfg(unix)]
    assert_eq!(std::fs::metadata(&copy).unwrap().permissions().mode() & 0o777, 0o600, "the copy is the person's alone, whoever could read the file");
    // Two waits, the copy's (made first, in `put_store`) and the store's own: `add_in` is not a click in the window, so since `save_store`
    // waits for the disk (`sync_tests.rs`) the store is waited for as well. This was 1 when only the copy waited; the pin is mended to the
    // new fact and not loosened, it still says the copy is on the disk.
    assert_eq!(crate::atomic_file::kit::synced_here() - before, 2, "the copy is on the disk before the store is written over, and the store is waited for too");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_store_that_can_be_read_is_not_copied() {
    let base = folder("whole");
    add_in(&base, Product::Codex, "alpha", 1_760_000_000).unwrap();
    add_in(&base, Product::Codex, "beta", 1_760_000_000).unwrap();
    assert!(!base.join("accounts.json.bad").exists());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn failed_selection_preserves_the_store_and_a_fresh_reader_can_retry() {
    let base = folder("switch-recovery");
    for product in [Product::Codex, Product::Claude] {
        for name in ["one", "two"] {
            add_in(&base, product, name, 0).unwrap();
        }
        use_profile_in(&base, product, "one", 0).unwrap();
    }
    let file = state_file(&base);
    let saved = std::fs::read(&file).unwrap();
    std::fs::write(&file, b"{").unwrap();
    assert!(use_profile_in(&base, Product::Codex, "two", 0).is_err());
    assert!(cycle_profile_in(&base, Product::Codex, 0).is_err());
    assert_eq!(std::fs::read(&file).unwrap(), b"{");
    std::fs::write(&file, saved).unwrap();
    assert!(use_profile_in(&base, Product::Codex, "missing", 0).is_err());
    for name in ["one", "two", "one", "two"] {
        use_profile_in(&base, Product::Codex, name, 0).unwrap();
        for (product, expected) in [(Product::Codex, name), (Product::Claude, "one")] {
            assert!(profile_matches(&base, product, None, Some(&profile_dir_in(&base, product, expected))));
        }
    }
    std::fs::remove_dir_all(base).unwrap();
}
