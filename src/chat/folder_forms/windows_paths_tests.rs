//! The texts that name the folder of a Thread, on Windows: the folder is `C:\Users\me\proj`, an agent writes a path under it with `\` (or `/`),
//! and the row says the file from the folder (`src\lib.rs`) as it does on a Unix (build179 t1).

#[cfg(windows)]
use super::*;

#[test]
#[cfg(windows)]
fn a_path_under_the_folder_is_cut_to_what_follows_it_on_windows() {
    let folder = Path::new(r"C:\Users\me\proj");
    let forms = Forms::build("", &[folder], |_| None);
    assert_eq!(forms.under(r"C:\Users\me\proj\src\lib.rs"), r"src\lib.rs");
    assert_eq!(forms.under(r"C:\Users\me\proj/src/lib.rs"), "src/lib.rs", "either separator after the folder");
    assert_eq!(forms.under(r"C:\Users\me\projx\a.rs"), r"C:\Users\me\projx\a.rs", "a folder that shares the letters is another folder");
    assert_eq!(forms.under(r"C:\Users\me\proj"), r"C:\Users\me\proj", "the folder itself is no cut");
    assert_eq!(forms.under(r"C:\Users\me\proj\..\x"), r"C:\Users\me\proj\..\x", "a path that climbs out is no cut");
    assert_eq!(forms.under(r"relative\a.rs"), r"relative\a.rs");
}

#[test]
#[cfg(windows)]
fn the_words_of_an_engine_are_a_form_when_they_are_a_whole_path_or_the_home_folder_of_windows() {
    let words_only = Forms::build(r"D:\work\app\", &[], |_| None);
    assert_eq!(words_only.under(r"D:\work\app\a.rs"), "a.rs");
    let home = Forms::build(r"~\proj", &[], |_| None);
    assert_eq!(home.under(r"~\proj\a.rs"), "a.rs");
    let nowhere = Forms::build(r"proj", &[], |_| None);
    assert_eq!(nowhere.under(r"proj\a.rs"), r"proj\a.rs", "`proj` is read from nowhere");
}
