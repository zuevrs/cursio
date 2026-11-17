//! The earlier sessions of a project whose folder has an odd name: Cyrillic letters, a space, an apostrophe and an ampersand, as a PC's own folders have them. Each agent files a session
//! as its card says (Claude Code in a folder named by the place with every letter that is no ASCII letter or digit a dash; Codex by date; omp and Pi in a folder that keeps the letters and
//! makes dashes of the slashes and the colon), and writes into the first lines of it the folder it was in, which is what tells one project from another when two share a folder's name.
//! The names that the cards say are written out here a second time, apart from the program's own rule, so that a rule that drifts is told.

use super::project_bound_tests::{claude_file, homes_in, omp_file, write};
use super::*;
use crate::testkit::odd::Odd;

/// Claude Code's name for the folder of a project's sessions: every letter of the place that is not an ASCII letter or digit is a dash (so `Тест` is four dashes).
fn claude_says(place: &Path) -> String {
    place.to_string_lossy().chars().map(|letter| if letter.is_ascii_alphanumeric() { letter } else { '-' }).collect()
}

/// omp's and Pi's: the place without the slash that begins it, its slashes and colons as dashes, and two dashes on each side. The letters stay as they are.
fn pi_says(place: &Path) -> String {
    let text = place.to_string_lossy();
    format!("--{}--", text.trim_start_matches(['/', '\\']).replace(['/', '\\', ':'], "-"))
}

/// A session of Codex in `folder`, filed as the agent files it: `sessions/YYYY/MM/DD/rollout-<time>-<id>.jsonl`, the `session_meta` that says where it was first.
fn codex_file(home: &Path, folder: &Path, id: &str, asked: &str, age: u64, now: SystemTime) {
    let cwd = serde_json::to_string(&folder.display().to_string()).unwrap();
    let rollout = [
        format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":{cwd}}}}}"#),
        format!(r#"{{"type":"event_msg","payload":{{"type":"user_message","message":"{asked}"}}}}"#),
    ];
    write(&home.join(format!("sessions/2026/10/12/rollout-2026-10-12T10-00-00-{id}.jsonl")), &rollout, age, now);
}

fn ids(found: Vec<Past>) -> Vec<String> {
    found.into_iter().map(|past| past.id).collect()
}

#[test]
fn the_sessions_that_each_agent_filed_for_a_folder_of_cyrillic_letters_spaces_and_marks_are_the_sessions_of_that_project() {
    let odd = Odd::new("sessions-odd");
    let now = SystemTime::now();
    for (at, folder) in [odd.project(), odd.home()].iter().enumerate() {
        let project = crate::os_fs::canonical(folder).unwrap();
        let homes = homes_in(&odd.path().join(format!("agents-{at}")));
        // What the cards say the folders are, before the helpers make them by the program's own rule.
        assert_eq!(claude_folder(&project), claude_says(&project), "Claude Code's name of {}", project.display());
        assert_eq!(omp_folder(&project), pi_says(&project), "omp's and Pi's name of {}", project.display());
        claude_file(&homes.claude, &project, "claude-1", "asked of claude", 30, now);
        codex_file(&homes.codex, &project, "codex-1", "asked of codex", 40, now);
        omp_file(&homes.omp, &project, "omp-1", "asked of omp", 50, now);
        omp_file(&homes.pi, &project, "pi-1", "asked of pi", 60, now);
        assert!(homes.claude.join("projects").join(claude_says(&project)).is_dir());
        assert!(homes.omp.join("sessions").join(pi_says(&project)).is_dir());
        let found = earlier(&project, &homes, 20, now);
        assert_eq!(ids(found.clone()), ["claude-1", "codex-1", "omp-1", "pi-1"], "{}", project.display());
        for past in &found {
            assert_eq!(past.title, format!("asked of {}", past.id.split('-').next().unwrap()), "what each row says it was asked");
            assert!(crate::os_fs::same_place(&past.cwd, &project), "{} says the folder it was in, {}", past.id, past.cwd.display());
        }
    }
}

#[test]
fn two_projects_whose_names_differ_only_in_letters_that_claude_code_writes_as_dashes_share_its_folder_and_each_is_told_its_own_sessions() {
    let odd = Odd::new("sessions-one-folder");
    let now = SystemTime::now();
    let make = |name: &str| {
        let folder = odd.path().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        crate::os_fs::canonical(&folder).unwrap()
    };
    let (a, b) = (make("Тест А"), make("Тест Б"));
    assert_eq!(claude_says(&a), claude_says(&b), "one folder of Claude Code's for both: Cyrillic letters are all the same dash");
    let home = odd.path().join("claude");
    claude_file(&home, &a, "of-a", "asked in a", 30, now);
    claude_file(&home, &b, "of-b", "asked in b", 40, now);
    for (project, own) in [(&a, "of-a"), (&b, "of-b")] {
        let roots = [project.clone()];
        assert_eq!(ids(claude_sessions(&roots, &home, true, Reach::ALL)), [own], "the folder says whose a session is, and the name of the folder does not");
    }
    // omp keeps the letters in the name of the folder, and the two are told apart by it as well.
    let omp = odd.path().join("omp");
    omp_file(&omp, &a, "o-a", "asked in a", 30, now);
    omp_file(&omp, &b, "o-b", "asked in b", 40, now);
    for (project, own) in [(&a, "o-a"), (&b, "o-b")] {
        let roots = [project.clone()];
        assert_eq!(ids(omp_sessions(Product::Omp, &roots, &omp, now, true, Reach::ALL)), [own]);
    }
}

#[cfg(windows)]
#[test]
fn a_session_file_that_the_agent_holds_open_is_listed_and_read_all_the_same() {
    let odd = Odd::new("sessions-held");
    let now = SystemTime::now();
    let project = crate::os_fs::canonical(odd.project()).unwrap();
    let home = odd.path().join("claude");
    claude_file(&home, &project, "held-1", "asked in a held file", 30, now);
    let file = home.join("projects").join(claude_folder(&project)).join("held-1.jsonl");
    // The agent that is at work in a session has its file open, and lets it be read and written to by others and not taken away.
    let _held = crate::testkit::odd::hold(&file);
    let found = claude_sessions(std::slice::from_ref(&project), &home, true, Reach::ALL);
    assert_eq!(found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect::<Vec<_>>(), [("held-1", "asked in a held file")]);
}

#[test]
fn the_sessions_omp_filed_by_the_path_below_a_home_with_cyrillic_letters_an_apostrophe_an_ampersand_and_a_space_are_the_projects() {
    let odd = Odd::new("sessions-odd-home");
    let home = crate::os_fs::canonical(odd.home()).unwrap();
    let _pinned = crate::procinfo::pin_home_in_test(home.clone());
    let project = home.join("Проекты").join("Мой проект");
    std::fs::create_dir_all(&project).unwrap();
    let homes = Homes::of(&home, None, None, None, None);
    let (now, sessions) = (SystemTime::now(), homes.omp.join("sessions"));
    let cwd = serde_json::to_string(&project.display().to_string()).unwrap();
    let lines = [
        r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string(),
        format!(r#"{{"type":"session","version":3,"id":"p1","timestamp":"2026-11-10T10:00:00Z","cwd":{cwd}}}"#),
        r#"{"type":"message","id":"m1","message":{"role":"user","content":[{"type":"text","text":"asked in p1"}]}}"#.to_string(),
    ];
    // omp 18.20 and later: a dash, and the path below home with its separators as dashes and its letters as they are.
    write(&sessions.join("-Проекты-Мой проект").join("2026-11-10T10-00-00-000Z_p1.jsonl"), &lines, 100, now);
    assert_eq!(crate::vendors::omp::home_folder(&project, &home).as_deref(), Some("-Проекты-Мой проект"));
    let roots = [project.clone()];
    assert_eq!(ids(omp_sessions(Product::Omp, &roots, &homes.omp, now, true, Reach::ALL)), ["p1"], "a folder of omp's for a place under a home with such a name");
    assert_eq!(ids(earlier(&home, &homes, 20, now)), ["p1"], "and the home itself holds every folder below it");
}
