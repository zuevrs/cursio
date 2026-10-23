//! The file of marks when two windows change it at the same time: each change is made on what the file says now, so a pin made in
//! one window and another made in the other both stay.

use super::*;

#[test]
fn two_windows_that_change_the_marks_at_once_keep_every_change() {
    let dir = std::env::temp_dir().join(format!("cursio-marks-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(FILE);
    let windows: Vec<_> = ["a", "b"]
        .into_iter()
        .map(|window| {
            let path = path.clone();
            std::thread::spawn(move || {
                for n in 0..25u64 {
                    let (_, saved) = edit(&path, &format!("claude:{window}{n}"), &Edit::Pin(true), 1_000 + n);
                    saved.unwrap();
                }
            })
        })
        .collect();
    for window in windows {
        window.join().unwrap();
    }
    let marks = load(&path);
    for window in ["a", "b"] {
        for n in 0..25 {
            assert!(marks.pinned(&format!("claude:{window}{n}")), "the pin of {window}{n} was erased by the other window's write");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
