//! Which folder is shown as being read (`Look::waiting`, the ring in the place of its picture): the rows say it, and the rows alone. How the ring looks is not pinned here.

use super::*;
use crate::files::Entry;

fn row(path: &str, dir: bool, depth: usize, open: bool) -> Row {
    let name = path.rsplit('/').next().unwrap().to_string();
    Row::Item { entry: Entry { path: PathBuf::from(path), name, dir, link: false, target: None, ignored: false }, depth, open }
}

fn waiting(looks: &HashMap<SharedString, Look>, path: &str) -> bool {
    looks.get(&id_of(Path::new(path))).is_some_and(|look| look.waiting)
}

#[test]
fn a_folder_that_is_open_and_has_not_been_read_is_waiting_and_no_other_row_is() {
    let rows = vec![
        // Open, and the note that it is being read stands under it.
        row("/p/a", true, 0, true),
        Row::Waiting { depth: 1 },
        // Open, and read: its files are under it.
        row("/p/b", true, 0, true),
        row("/p/b/x.rs", false, 1, false),
        // Shut.
        row("/p/c", true, 0, false),
        // Open, read, and empty: nothing is under it and no note.
        row("/p/d", true, 0, true),
        // A file.
        row("/p/e.rs", false, 0, false),
    ];
    let looks = super::looks(&Files::far(PathBuf::from("/p")), &rows);
    assert!(waiting(&looks, "/p/a"), "the folder that is being read is waiting");
    for done in ["/p/b", "/p/b/x.rs", "/p/c", "/p/d", "/p/e.rs"] {
        assert!(!waiting(&looks, done), "{done} is not being read");
    }
}

#[test]
fn a_folder_inside_a_folder_that_is_being_read_waits_by_itself() {
    // The inner folder was open the last time it was seen, and it is being read again as the outer one is: each has its own note.
    let rows = vec![row("/p/a", true, 0, true), row("/p/a/x", true, 1, true), Row::Waiting { depth: 2 }, row("/p/a/y.rs", false, 1, false)];
    let looks = super::looks(&Files::far(PathBuf::from("/p")), &rows);
    assert!(!waiting(&looks, "/p/a"), "its files are under it");
    assert!(waiting(&looks, "/p/a/x"));
    assert!(!waiting(&looks, "/p/a/y.rs"));
}
