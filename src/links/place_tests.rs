//! The file that a path written in a pane's output names, looked for in the pane's folder and the project's (`resolve`), where the folder is spelled as Windows spells a place that it does not
//! tell apart: the drive in either case, the letters of a Cyrillic name in either case, the `/` of a Git Bash for the `\`. `resolve` asked whether the path began with the folder letter for
//! letter, so a program that wrote `C:\Users\Me\App\a.rs` for a pane that is in `c:\users\me\app` had no link.

use super::paths::resolve;
use crate::testkit::odd::Odd;
use std::path::Path;

#[test]
fn a_path_is_in_the_folder_whatever_the_case_of_its_letters_and_whichever_the_slash_the_folder_is_given_with() {
    let odd = Odd::new("links-case");
    let project = odd.project();
    let file = odd.file(&project, "Файл.rs", "fn main() {}\n");
    let whole = file.to_string_lossy().into_owned();
    // The folder of a pane as a shell says it: the drive in the other case, the Cyrillic letters in the other case, the slash of a Git Bash.
    let folders = [project.to_string_lossy().to_lowercase(), project.to_string_lossy().to_uppercase(), project.to_string_lossy().replace('\\', "/")];
    for folder in folders {
        let found = resolve(&whole, Some(Path::new(&folder)), None);
        assert_eq!(found.as_deref(), Some(file.as_path()), "the path {whole:?} written whole, in the folder {folder:?}");
        let found = resolve("Файл.rs", Some(Path::new(&folder)), None);
        assert!(found.is_some_and(|path| crate::os_fs::same_place(&path, &file)), "the name alone, in the folder {folder:?}");
    }
    // Another folder is another folder, whatever the case.
    let other = odd.path().join("Другая папка");
    std::fs::create_dir_all(&other).unwrap();
    assert_eq!(resolve(&whole, Some(&other), None), None, "a path that is not under the folder is not found by the folder's name");
}
