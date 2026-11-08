//! A folder is remembered with a run when it is a full path of this system: on Windows a drive as well as a `/` at the front, or no run
//! of a Windows folder was ever remembered (build179 t1).

use super::*;

#[test]
#[cfg(windows)]
fn a_folder_that_starts_with_a_drive_is_one_to_be_remembered_on_windows() {
    assert!(fit_folder(r"C:\Users\me\proj"));
    assert!(fit_folder("D:/work/app"));
    assert!(fit_folder(r"\\host\share\proj"));
    assert!(fit_folder("/work/app"));
    assert!(!fit_folder(r"proj\app"));
    assert!(!fit_folder("C:"));
    assert!(!fit_folder("C:proj"));
    assert!(!fit_folder("C:\\proj\nx"), "a control character is still refused");
}

#[test]
#[cfg(unix)]
fn a_folder_that_starts_with_a_drive_is_no_full_path_on_a_unix() {
    assert!(!fit_folder(r"C:\Users\me\proj"));
    assert!(fit_folder("/work/app"));
}
