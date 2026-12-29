//! What the second hostile pass over the sessions left (b1591): the pid files of running sessions that are far more than a person has. In the cells of that pass (`hostile_night2_tests`, which this is a part of, so that its lab and its lines are the same).

use super::*;
use std::time::Duration;

#[test]
fn only_the_newest_markers_of_running_sessions_are_read_where_a_folder_has_hundreds() {
    let scratch = Scratch::new("claude-many-markers");
    let home = scratch.create().to_path_buf();
    let folder = home.join("sessions");
    std::fs::create_dir_all(&folder).unwrap();
    let (pid, now) = (std::process::id(), SystemTime::now());
    // Four hundred markers of a program that is there (this one), each with an id of its own: the first is the newest.
    for n in 0..400_u64 {
        let path = folder.join(format!("{}.json", 10_000 + n));
        std::fs::write(&path, format!(r#"{{"pid": {pid}, "sessionId": "live-{n}"}}"#)).unwrap();
        crate::os_fs::set_modified(&path, now - Duration::from_secs(60 + n)).unwrap();
    }
    let live = crate::vendors::claude::claude_live(&home);
    let most = crate::vendors::claude::MOST_PID_FILES;
    assert_eq!(live.len(), most, "the newest {most} markers are read and no more");
    assert!(live.contains("live-0") && live.contains(&format!("live-{}", most - 1)), "the newest are the ones that are read");
    assert!(!live.contains(&format!("live-{most}")) && !live.contains("live-399"), "the older ones are not");
}
