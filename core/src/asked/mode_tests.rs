//! What an agent said it has in a project is kept for the person alone: the titles of its sessions are what the person first asked.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

#[cfg(unix)]
#[test]
fn what_agents_said_they_have_is_kept_for_the_person_alone() {
    let dir = crate::atomic_file::kit::folder("asked-mode");
    let cache = Cache {
        agent: "cursor".to_string(),
        root: "/work/project".to_string(),
        machine: None,
        when: 1,
        sessions: vec![Said { agent: String::new(), id: "one".to_string(), cwd: "/work/project".to_string(), title: Some("rotate the key of the staging bucket".to_string()), at: None }],
    };
    save(&dir, &cache).expect("kept");
    let file = cache_file(&dir, None, "cursor", Path::new("/work/project"));
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    let _ = std::fs::remove_dir_all(&dir);
}
