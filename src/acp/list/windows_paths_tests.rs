//! A folder that an agent on Windows tells of starts with a drive (`C:\Users\me\proj`), and that is a full path: a list that took only a `/` at the
//! front for one dropped every session of such an agent without a word (build179 t1).

use super::*;

#[test]
#[cfg(windows)]
fn a_session_in_a_folder_that_starts_with_a_drive_is_listed_on_windows() {
    let result = json!({"sessions": [
        {"sessionId": "ses_drive", "cwd": r"C:\Users\me\proj", "title": "on a drive"},
        {"sessionId": "ses_slash", "cwd": "D:/work/app", "title": "with slashes"},
        {"sessionId": "ses_share", "cwd": r"\\host\share\proj", "title": "on a share"},
        {"sessionId": "ses_unix", "cwd": "/work/app", "title": "told by a far computer"},
        {"sessionId": "ses_relative", "cwd": r"proj\app", "title": "no full path"},
        {"sessionId": "ses_letter", "cwd": "C:proj", "title": "a drive with no root"},
    ]});
    let (listed, _) = page_of(&result, "session/load");
    let ids: Vec<&str> = listed.iter().map(|one| one.session_id.as_str()).collect();
    assert_eq!(ids, ["ses_drive", "ses_slash", "ses_share", "ses_unix"], "{listed:?}");
    assert_eq!(listed[0].cwd, r"C:\Users\me\proj");
}

#[test]
#[cfg(unix)]
fn a_session_in_a_folder_that_starts_with_a_drive_is_no_full_path_on_a_unix() {
    let result = json!({"sessions": [
        {"sessionId": "ses_drive", "cwd": r"C:\Users\me\proj"},
        {"sessionId": "ses_unix", "cwd": "/work/app"},
    ]});
    let (listed, _) = page_of(&result, "session/load");
    assert_eq!(listed.iter().map(|one| one.session_id.as_str()).collect::<Vec<_>>(), ["ses_unix"]);
}

#[test]
#[cfg(windows)]
fn a_folder_that_an_agent_says_in_another_spelling_is_in_the_project_and_one_beside_it_is_not() {
    let roots = [PathBuf::from(r"C:\Users\me\proj")];
    for said in [r"C:\Users\me\proj", r"c:\users\me\PROJ\src", "C:/Users/me/proj/src", r"\\?\C:\Users\me\proj\src", r"C:\Users\me\proj\"] {
        assert!(in_project(&roots, said), "{said}");
    }
    for other in [r"C:\Users\me\project", r"C:\Users\me", r"D:\Users\me\proj", r"proj\src"] {
        assert!(!in_project(&roots, other), "{other}");
    }
}
