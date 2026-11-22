//! The look into the text of files where a place can be spelled with `\\?\` in front, which takes no `/` between its names: the paths that a look tells have `/` between
//! the names (`Hits::path`), and the read of each file is made with the separator of the system.

use super::*;

#[test]
fn a_project_whose_root_is_spelled_with_the_verbatim_prefix_is_looked_through_in_its_folders_too() {
    let odd = crate::testkit::odd::Odd::new("text-find-verbatim");
    let project = odd.project();
    let src = project.join("src").join("deep");
    std::fs::create_dir_all(&src).unwrap();
    odd.file(&project, "top.txt", "a needle on the top\n");
    odd.file(&src, "main.rs", "fn main() { let needle = 1; }\n");
    let plain = find(&project, "needle", &|| false);
    let mut names: Vec<&str> = plain.files.iter().map(|file| file.path.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["src/deep/main.rs", "top.txt"], "{plain:?}");
    let found = find(&crate::testkit::odd::verbatim(&project), "needle", &|| false);
    assert_eq!(found, plain, "the files of the folders are read where the root is spelled with the \\\\?\\ in front");
}
