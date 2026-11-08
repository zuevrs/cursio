//! The glob that an event waits on is written with `/` between folders on every system (`schedule::glob_matches`), and on Windows the folder of
//! the project and the files that are walked have `\`: the glob is made with `/`, and a path is held against it with `/` too (build179 t1).

use super::*;

fn schedule_in(project: &str) -> ScheduleConfig {
    toml::from_str(&format!("name = 'watch'\nwhen = 'every 1m'\nproject = '{project}'\n")).expect("a schedule")
}

#[test]
#[cfg(windows)]
fn a_glob_is_made_with_slashes_and_a_glob_with_a_drive_is_not_put_under_the_project() {
    let schedule = schedule_in(r"C:\proj\");
    assert_eq!(watch_glob(&schedule, r"D:\data\*.log"), "D:/data/*.log");
    assert_eq!(watch_glob(&schedule, "src/**/*.rs"), "C:/proj/src/**/*.rs");
    assert_eq!(watch_glob(&schedule, "./src/*.rs"), "C:/proj/src/*.rs");
    assert_eq!(watch_glob(&schedule, "/data/*.log"), "/data/*.log", "a glob that a far computer wrote stays as it is");
}

#[test]
#[cfg(unix)]
fn a_glob_is_put_under_the_project_unless_it_starts_at_the_root_on_a_unix() {
    let schedule = schedule_in("/work/proj/");
    assert_eq!(watch_glob(&schedule, "src/**/*.rs"), "/work/proj/src/**/*.rs");
    assert_eq!(watch_glob(&schedule, "./src/*.rs"), "/work/proj/src/*.rs");
    assert_eq!(watch_glob(&schedule, "/data/*.log"), "/data/*.log");
}

#[test]
#[cfg(windows)]
fn the_files_that_a_glob_with_slashes_names_are_found_on_windows() {
    let dir = crate::testkit::scratch::Scratch::new("watch-glob");
    dir.create();
    std::fs::write(dir.join("a.log"), "x").unwrap();
    std::fs::write(dir.join("b.txt"), "x").unwrap();
    let glob = format!("{}/*.log", dir.to_string_lossy().replace('\\', "/"));
    let found = snapshot(&glob);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found.keys().all(|path| path.ends_with("a.log")), "{found:?}");
}
