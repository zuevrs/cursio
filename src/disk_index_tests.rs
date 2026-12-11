use super::*;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

fn temp_tree(tag: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cursio-disk-index-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_index_holds_100_000_files() {
    assert_eq!(INDEXED, 100_000);

    let root = temp_tree("cap");
    for ix in 0..80 {
        let sub = root.join(format!("mod_{:02}", ix / 10));
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join(format!("file_{ix:03}.rs")), b"fn main() {}\n").unwrap();
    }
    // Ignored directories (`.gitignore` rules and `.git`) never count against the cap.
    fs::write(root.join(".gitignore"), b"target/\n").unwrap();
    fs::create_dir_all(root.join("target")).unwrap();
    fs::write(root.join("target/ignored.rs"), b"").unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join(".git/HEAD"), b"ref: refs/heads/main\n").unwrap();

    let capped = index_up_to(&root, 50);
    assert_eq!(capped.len(), 50);
    assert!(capped.windows(2).all(|pair| pair[0] <= pair[1]), "paths are sorted");
    assert!(capped.iter().all(|p| !p.starts_with("target/") && !p.starts_with(".git/")));

    let all = index_up_to(&root, 100);
    assert_eq!(all.len(), 81); // 80 source files + .gitignore
    assert_eq!(index(&root).len(), 81);
    assert_eq!(index_up_to(&root, 0).len(), 0);

    let _ = fs::remove_dir_all(&root);
}

#[cfg(feature = "gui")]
#[test]
fn the_first_look_keeps_the_files_near_the_root_and_the_package_folders_are_left_out_of_both_lists() {
    let root = temp_tree("near");
    for path in ["a.txt", "x/b.txt", "x/y/c.txt", "x/y/z/d.txt", "x/y/z/w/e.txt", "node_modules/p.js", "node_modules/q/r.js"] {
        let at = root.join(path);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(&at, b"x\n").unwrap();
    }
    assert_eq!(index_near(&root), ["a.txt", "x/b.txt", "x/y/c.txt"], "the first three levels, and no package folder");
    assert_eq!(index_for_mentions(&root), ["a.txt", "x/b.txt", "x/y/c.txt", "x/y/z/d.txt", "x/y/z/w/e.txt"], "the whole walk has every level and no package folder");
    assert_eq!(index_up_to(&root, 100).len(), 7, "the other lists of the app are not told to leave the package folder out");
    let _ = fs::remove_dir_all(&root);
}
