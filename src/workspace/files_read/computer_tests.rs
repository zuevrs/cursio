//! What a read of the files of a project comes to on a Computer: the list that it sends, or why there is none. A Computer that cannot be reached is not a project with no file, which is what the
//! read used to make of it. The far end is a thread of this test's own, and its files are those of a folder made for the test.

use super::*;
use crate::far::Line;
use crate::testkit::scratch::Scratch;
use std::sync::atomic::{AtomicBool, Ordering};

/// A far end in this process for the Computer `name`: it answers from this test's folders while `up` is true, and cannot be reached while it is not.
fn computer(name: &str, up: Arc<AtomicBool>) -> Arc<Far> {
    let place: Arc<dyn Fn() -> crate::asked::Place + std::marker::Send + Sync> = Arc::new(|| crate::asked::Place { candidates: Vec::new(), found: Default::default(), exe: PathBuf::new() });
    Far::over(
        name.to_string(),
        Duration::from_millis(50),
        Arc::new(move || {
            if !up.load(Ordering::SeqCst) {
                return Err(std::io::Error::other("no route to the computer"));
            }
            let (far_reads, window_writes) = std::io::pipe()?;
            let (window_reads, far_writes) = std::io::pipe()?;
            let place = place.clone();
            std::thread::spawn(move || {
                let _ = crate::far::serve_in(far_reads, far_writes, place);
            });
            Ok(Line { input: Box::new(window_writes), output: Box::new(window_reads), said: Arc::default(), hang_up: Box::new(|| {}) })
        }),
    )
}

/// A folder with `early.rs` at its top and `sub/later.rs` under it.
fn project(tag: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(tag);
    let root = scratch.create().to_path_buf();
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("early.rs"), "text\n").unwrap();
    std::fs::write(root.join("sub").join("later.rs"), "text\n").unwrap();
    (scratch, root)
}

#[test]
fn a_computer_that_cannot_be_reached_is_why_there_is_no_list_and_not_a_list_with_nothing_in_it() {
    let (_scratch, root) = project("files-read-computer");
    let up = Arc::new(AtomicBool::new(false));
    let far = computer("build-box", up.clone());
    let told = read_files(Some(&far), &root);
    assert!(told.as_ref().is_err_and(|why| why.contains("no route")), "the Computer cannot be reached, and says why: {told:?}");
    // It comes back: once its pause is out, the list that it sends is the project's.
    up.store(true, Ordering::SeqCst);
    let mut told = read_files(Some(&far), &root);
    for _ in 0..100 * crate::testkit::slack() {
        if told.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
        told = read_files(Some(&far), &root);
    }
    let mut sent = told.expect("the Computer was reached once it was back");
    sent.sort();
    assert_eq!(sent, ["early.rs", "sub/later.rs"], "the list that the Computer sends");
}

#[test]
fn the_files_of_a_folder_on_this_disk_are_a_list_whether_they_are_few_or_none() {
    let (_scratch, root) = project("files-read-local");
    let mut told = read_files(None, &root).expect("this disk is read");
    told.sort();
    assert_eq!(told, ["early.rs", "sub/later.rs"]);
    let empty = Scratch::new("files-read-local-empty");
    let none = empty.create().to_path_buf();
    assert_eq!(read_files(None, &none), Ok(Vec::new()), "a folder with no file is a list with nothing in it, and that is what it says");
}
