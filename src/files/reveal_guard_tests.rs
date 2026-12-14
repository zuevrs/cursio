//! `Tree::reveal`: the folders that are opened down to a path are the project's own. A path that climbs out of the root (`app/../secret`) has the root's words at its front and is no path of
//! the tree: it opens nothing, least of all the folder above the root; and where a disk does not tell `Src` from `src` (Windows) a path in the other case is the same folder.

use super::*;
use crate::testkit::scratch;

fn names(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            Row::Item { entry, depth, open } => format!("{}{}{}", "  ".repeat(*depth), entry.name, if entry.dir { if *open { "/-" } else { "/" } } else { "" }),
            Row::More { count, depth } => format!("{}+{count}", "  ".repeat(*depth)),
            Row::Waiting { depth } => format!("{}...", "  ".repeat(*depth)),
            Row::Shut { depth, .. } => format!("{}(shut)", "  ".repeat(*depth)),
        })
        .collect()
}

#[test]
fn a_path_that_climbs_out_of_the_root_opens_nothing_outside_it() {
    let dir = scratch::fresh("reveal-guard-up");
    let (root, secret) = (dir.join("app"), dir.join("secret"));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(secret.join("keys")).unwrap();
    std::fs::write(secret.join("note.txt"), "").unwrap();
    let mut tree = Tree::new(root.clone());
    let before = tree.revision();

    tree.reveal(&root.join("..").join("secret").join("keys"));
    assert!(!tree.is_open(&root.join("..")), "the folder above the root is not opened");
    assert!(!tree.is_open(&root.join("..").join("secret")), "nor is a folder beside the project");
    assert!(!tree.is_open(&dir), "nor the one that those lead to");
    assert_eq!(names(&tree.rows()), ["src/"], "what the tree shows is what it showed");
    assert_eq!(tree.revision(), before, "and nothing changed in it");

    // Where it climbs and comes back into the tree it is the folder that it names.
    tree.reveal(&root.join("src").join("..").join("src"));
    assert!(tree.is_open(&root.join("src")));
    assert_eq!(names(&tree.rows()), ["src/-"]);
}

/// The path that a program reports of its folder may be in other letters than the project's root (`C:\Users\Me\App` and `c:\users\me\app`), and so may any name of it.
#[cfg(windows)]
#[test]
fn a_path_in_other_letters_is_revealed_as_the_same_folders_where_a_disk_does_not_tell_the_case() {
    let dir = scratch::fresh("reveal-guard-case");
    let root = dir.join("App");
    std::fs::create_dir_all(root.join("src").join("deep")).unwrap();
    std::fs::write(root.join("src").join("deep").join("a.txt"), "").unwrap();
    let mut tree = Tree::new(root.clone());

    let shouted = PathBuf::from(root.join("src").join("deep").to_string_lossy().to_uppercase());
    tree.reveal(&shouted);
    // MENDED to the new fact (`Tree::compacted`): a folder with one folder in it is the one line of the chain, `src/deep`, which is the last folder that opens and shuts.
    assert_eq!(names(&tree.rows()), ["src/deep/-", "  a.txt"], "the folders are the ones that the disk lists, as it names them");
    assert!(tree.is_open(&root.join("src")) && tree.is_open(&root.join("src").join("deep")));
}
