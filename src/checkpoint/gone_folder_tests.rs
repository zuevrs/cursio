//! The shadow store of a folder that is only out of sight is not taken away with the stores of folders that are gone (`prune_shadows_in`): a drive that is not plugged in, a share that is not
//! mounted, a link whose target is away and a place that this program may not look into are not a folder that a person deleted, and the checkpoints in the store are what is wanted back with
//! the folder. The stores are made by hand: the pruning reads nothing of a store but the marker that says whose it is.

use super::*;

/// A folder of the test's own, taken away when the test is over.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join(format!("cursio-gone-folder-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("here")).unwrap();
        Place(dir)
    }

    fn shadows(&self) -> PathBuf {
        self.0.join("shadows")
    }

    /// A store in the shadow folder that says it is the store of `root`.
    fn store(&self, name: &str, root: &Path) -> PathBuf {
        let store = self.shadows().join(format!("{name}.git"));
        std::fs::create_dir_all(&store).unwrap();
        std::fs::write(store.join("cursio-root"), root.to_string_lossy().as_bytes()).unwrap();
        store
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_store_goes_only_where_its_folder_was_taken_from_a_place_that_is_there() {
    let place = Place::new("table");
    let kept_folder = place.0.join("here").join("kept");
    std::fs::create_dir_all(&kept_folder).unwrap();
    let alive = place.store("alive", &kept_folder);
    // The folder was deleted from a place that is there: the checkpoints have nothing to come back to.
    let deleted = place.store("deleted", &place.0.join("here").join("deleted"));
    // The place itself is not there: a drive that is not plugged in, a share that is not mounted.
    let unplugged = place.store("unplugged", &place.0.join("volumes").join("disk").join("project"));

    assert_eq!(prune_shadows_in(&place.shadows()), 1);
    assert!(!deleted.exists(), "the store of a folder that was deleted is taken away");
    assert!(unplugged.is_dir(), "the store of a folder on a drive that is not there stays with its checkpoints");
    assert!(alive.is_dir(), "and the store of a folder that is there stays");
}

#[cfg(unix)]
#[test]
fn a_store_stays_when_its_folder_is_behind_a_link_whose_target_is_away() {
    let place = Place::new("link");
    let link = place.0.join("here").join("project");
    std::os::unix::fs::symlink(place.0.join("volumes").join("disk").join("project"), &link).unwrap();
    let kept = place.store("linked", &link);
    assert_eq!(prune_shadows_in(&place.shadows()), 0);
    assert!(kept.is_dir(), "a link that points at a drive that is not there is not a deleted folder");
}

#[cfg(unix)]
#[test]
fn a_store_stays_when_its_folder_is_in_a_place_that_this_program_may_not_look_into() {
    let place = Place::new("denied");
    let denied = place.0.join("denied");
    std::fs::create_dir_all(&denied).unwrap();
    let kept = place.store("denied", &denied.join("project"));
    crate::os_fs::set_mode(&denied, 0o000).unwrap();
    // Whoever may look anywhere (a test run as root) cannot show the case: the place is then simply there and the folder is not.
    let can_look = std::fs::read_dir(&denied).is_ok();
    let pruned = if can_look { None } else { Some(prune_shadows_in(&place.shadows())) };
    crate::os_fs::set_mode(&denied, 0o755).unwrap();
    if can_look {
        println!("SKIPPED: the folder can be looked into whatever its mode is (run as root)");
        return;
    }
    assert_eq!(pruned, Some(0), "a folder that cannot be looked at is not a folder that is gone");
    assert!(kept.is_dir(), "its store stays");
}
