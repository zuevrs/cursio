//! The brief names the files that were changed from the folder the work was in: on Windows the folder is `C:\Users\me\proj` and a file in it
//! is `src\lib.rs` there, and a file elsewhere keeps its whole path (build179 t1).

use super::*;

fn origin_in(folder: &str) -> Origin {
    Origin { product: "Claude Code".into(), session: Some("abc-123".into()), folder: folder.into(), branch: Some("main".into()) }
}

#[test]
#[cfg(windows)]
fn a_file_in_the_folder_of_a_brief_is_told_from_that_folder_on_windows() {
    let changed = [r"C:\Users\me\proj\src\lib.rs".to_string(), r"D:\other\x.rs".to_string(), r"C:\Users\me\project\y.rs".to_string()];
    let brief = Builder::new().finish(origin_in(r"C:\Users\me\proj\"), &changed);
    assert_eq!(brief.touched, [r"src\lib.rs", r"D:\other\x.rs", r"C:\Users\me\project\y.rs"]);
}

#[test]
fn a_file_in_the_folder_of_a_brief_is_told_from_that_folder() {
    let changed = ["/work/proj/src/lib.rs".to_string(), "/elsewhere/x.rs".to_string(), "/work/project/y.rs".to_string()];
    let brief = Builder::new().finish(origin_in("/work/proj/"), &changed);
    assert_eq!(brief.touched, ["src/lib.rs", "/elsewhere/x.rs", "/work/project/y.rs"]);
}
