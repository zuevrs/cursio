//! The one search finds the sessions of every project that the window lists, and not only those of the recent few, and the row of a session says which project
//! it is of (`read_goto_sessions`). It used to read only the project in front and the latest others, so a session of any other project was not found.

use super::*;
use crate::sessions::Product;
use std::fs::File;
use std::io::Write;
use std::time::{Duration, UNIX_EPOCH};

/// A Claude Code session that began in `cwd` and was last written to at `at`, filed the way that agent files it (by the folder of the project it was in).
fn write_claude_session(homes: &sessions::Homes, filed_in: &Path, cwd: &Path, id: &str, text: &str, at: SystemTime) {
    let folder: String = filed_in.to_string_lossy().chars().map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' }).collect();
    let dir = homes.claude.join("projects").join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{id}.jsonl"));
    let mut file = File::create(&path).unwrap();
    writeln!(file, r#"{{"type":"user","cwd":{:?},"message":{{"content":{:?}}}}}"#, cwd.to_string_lossy(), text).unwrap();
    file.set_modified(at).unwrap();
}

/// A window with three projects: `app` is the one in front, `api` and `docs` are listed too and were not worked in lately. Each has one session, the newest
/// in `app` (two minutes ago), then `api` (three days ago), then `docs` (ten days ago).
struct Window {
    dir: PathBuf,
    homes: sessions::Homes,
    data: PathBuf,
    app: PathBuf,
    api: PathBuf,
    docs: PathBuf,
    now: SystemTime,
}

impl Window {
    fn new(name: &str) -> Window {
        let dir = std::env::temp_dir().join(format!("cursio-goto-everywhere-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let [app, api, docs] = ["app", "api", "docs"].map(|folder| dir.join(folder));
        for root in [&app, &api, &docs] {
            std::fs::create_dir_all(root).unwrap();
        }
        let data = dir.join("data");
        std::fs::create_dir_all(&data).unwrap();
        let homes = sessions::Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
        let now = UNIX_EPOCH + Duration::from_secs(2_000_000);
        write_claude_session(&homes, &app, &app, "app-1", "wire the palette", now - Duration::from_secs(120));
        write_claude_session(&homes, &api, &api, "api-1", "write a migration for the users table", now - Duration::from_secs(3 * 86_400));
        write_claude_session(&homes, &docs, &docs, "docs-1", "fix the readme", now - Duration::from_secs(10 * 86_400));
        Window { dir, homes, data, app, api, docs, now }
    }

    /// What the one search reads when `recent` are the projects read one by one and `listed` the projects that the window lists.
    fn read(&self, recent: &[&PathBuf], listed: &[&PathBuf], all: usize) -> Vec<Heard> {
        let recent: Vec<PathBuf> = recent.iter().map(|root| root.to_path_buf()).collect();
        let listed: Vec<PathBuf> = listed.iter().map(|root| root.to_path_buf()).collect();
        read_goto_sessions(&recent, &listed, &self.homes, &self.data, SESSIONS_EACH, all, self.now)
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn ids(heard: &[Heard]) -> Vec<&str> {
    heard.iter().map(|found| found.past.id.as_str()).collect()
}

#[test]
fn a_session_of_a_listed_project_that_is_not_among_the_recent_ones_is_found_and_its_row_says_the_project() {
    let window = Window::new("found");
    let heard = window.read(&[&window.app], &[&window.app, &window.api, &window.docs], SESSIONS_ALL);
    assert_eq!(ids(&heard), ["app-1", "api-1", "docs-1"], "the newest first, whichever project it is of");
    assert_eq!(heard[1].root, window.api, "a session is given to the project that holds its folder");
    assert_eq!(heard[2].root, window.docs);
    assert!(heard.iter().all(|found| found.past.product == Product::Claude));

    // The row says the project it was given, for a session of the project in front as for the others.
    let entries = session_entries_of(&heard, |_| Given::default(), |root| format!("<{}>", root.file_name().unwrap().to_string_lossy()), window.now);
    for (entry, project) in entries.iter().zip(["<app>", "<api>", "<docs>"]) {
        assert!(entry.detail.as_deref().is_some_and(|detail| detail.contains(project)), "{:?} is a row of {project}", entry.title);
    }
}

#[test]
fn a_project_that_the_window_does_not_list_has_no_session_in_the_search() {
    let window = Window::new("unlisted");
    // `docs` was taken out of the list, or was never one: nothing of it is offered.
    let heard = window.read(&[&window.app], &[&window.app, &window.api], SESSIONS_ALL);
    assert_eq!(ids(&heard), ["app-1", "api-1"]);
    // With no project listed, only the ones that are read one by one are there, as before.
    let heard = window.read(&[&window.app], &[], SESSIONS_ALL);
    assert_eq!(ids(&heard), ["app-1"]);
}

#[test]
fn a_session_that_both_reads_find_is_one_row() {
    let window = Window::new("once");
    let heard = window.read(&[&window.app, &window.api], &[&window.app, &window.api, &window.docs], SESSIONS_ALL);
    assert_eq!(ids(&heard), ["app-1", "api-1", "docs-1"]);
}

#[test]
fn a_session_in_a_folder_inside_a_project_is_the_projects_and_the_deepest_project_that_holds_the_folder_has_it() {
    let window = Window::new("inside");
    let (tools, web) = (window.api.join("tools"), window.api.join("web"));
    for folder in [&tools, &web] {
        std::fs::create_dir_all(folder.join("src")).unwrap();
    }
    write_claude_session(&window.homes, &tools, &tools.join("src"), "api-tools", "tidy the scripts", window.now - Duration::from_secs(600));
    write_claude_session(&window.homes, &web, &web.join("src"), "web-1", "restyle the form", window.now - Duration::from_secs(900));
    // `web` is a project of its own, kept inside `api`.
    let heard = window.read(&[&window.app], &[&window.app, &window.api, &web, &window.docs], SESSIONS_ALL);
    let root_of = |id: &str| heard.iter().find(|found| found.past.id == id).map(|found| found.root.clone());
    assert_eq!(root_of("api-tools"), Some(window.api.clone()), "a folder of a project that no other project holds is the project's");
    assert_eq!(root_of("web-1"), Some(web), "the project kept inside another is the one that has its own folders");
}

#[test]
fn what_the_search_keeps_is_the_newest_of_all_the_projects() {
    let window = Window::new("newest");
    let heard = window.read(&[&window.app], &[&window.app, &window.api, &window.docs], 2);
    assert_eq!(ids(&heard), ["app-1", "api-1"]);
}
