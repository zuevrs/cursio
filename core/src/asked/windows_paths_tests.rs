//! What another computer tells of its sessions is believed when the folder is a full path of its own system: on Windows that is a drive
//! (`D:\work\app`) as well as a `/` at the front (build179 t1).

use super::*;

fn told(id: &str, cwd: &str) -> Listed {
    Listed { session_id: id.into(), cwd: cwd.into(), title: Some("a title".into()), updated_at: None, resume: "session/load".into() }
}

#[test]
#[cfg(windows)]
fn a_session_in_a_folder_with_a_drive_is_believed_on_windows() {
    assert_eq!(believed(told("ses_1", r"D:\work\app")).map(|listed| listed.cwd), Some(r"D:\work\app".to_string()));
    assert_eq!(believed(told("ses_2", "D:/work/app")).map(|listed| listed.cwd), Some("D:/work/app".to_string()));
    assert_eq!(believed(told("ses_3", "/work/app")).map(|listed| listed.cwd), Some("/work/app".to_string()));
    assert!(believed(told("ses_4", r"work\app")).is_none(), "a folder with no root is no full path");
}

#[test]
#[cfg(unix)]
fn a_session_in_a_folder_with_a_drive_is_not_believed_on_a_unix() {
    assert!(believed(told("ses_1", r"D:\work\app")).is_none());
    assert!(believed(told("ses_2", "/work/app")).is_some());
}

#[test]
#[cfg(windows)]
fn a_session_in_a_folder_of_the_project_is_shown_in_whatever_spelling_the_agent_said_the_folder() {
    let roots = [PathBuf::from(r"C:\Users\me\proj")];
    let said = |id: &str, cwd: &str| Said { agent: "agent".into(), id: id.into(), cwd: cwd.into(), title: None, at: Some(5) };
    let cache = Cache {
        agent: "agent".into(),
        root: r"C:\Users\me\proj".into(),
        machine: None,
        when: 1,
        sessions: vec![
            said("plain", r"C:\Users\me\proj"),
            said("lower", r"c:\users\me\PROJ\src"),
            said("slashes", "C:/Users/me/proj/src"),
            said("long", r"\\?\C:\Users\me\proj"),
            said("beside", r"C:\Users\me\project"),
            said("another-drive", r"D:\Users\me\proj"),
        ],
    };
    let mut ids: Vec<String> = shown(&[cache], &roots, &HashSet::new(), 100).rows.into_iter().map(|row| row.id).collect();
    ids.sort();
    assert_eq!(ids, ["long", "lower", "plain", "slashes"]);
}
