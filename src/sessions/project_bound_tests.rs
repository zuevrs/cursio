//! How far a list of the earlier sessions of ONE project reaches (build164 s2): the bound of 800 files is for the project and not for each
//! folder under it. The helpers are shared with `one_off_cut_tests` (build164 s5).

use super::*;
use std::io::Write;

/// A folder of its own for one test, by its real path (a temporary folder on a Mac is behind a link, and an agent says its folder without it).
pub(super) fn folder(name: &str) -> PathBuf {
    let dir = crate::os_fs::canonical(&std::env::temp_dir()).unwrap().join(format!("cursio-bound-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A path as a JSON string, its quotes included: a path of Windows has backslashes, which a bare `"{}"` would leave as escapes.
fn json_text(path: &Path) -> String {
    serde_json::to_string(&path.display().to_string()).unwrap()
}

pub(super) fn homes_in(dir: &Path) -> Homes {
    Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") }
}

/// A file of lines that was last written `age` seconds before `now`.
pub(super) fn write(path: &Path, lines: &[String], age: u64, now: SystemTime) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = File::create(path).unwrap();
    for line in lines {
        writeln!(file, "{line}").unwrap();
    }
    file.set_modified(now - Duration::from_secs(age)).unwrap();
}

/// A session of Claude Code in `folder` (the folder it was begun in), asked `asked` first, written `age` seconds ago.
pub(super) fn claude_file(home: &Path, folder: &Path, id: &str, asked: &str, age: u64, now: SystemTime) {
    let line = format!(r#"{{"type":"user","cwd":{},"message":{{"role":"user","content":"{asked}"}}}}"#, json_text(folder));
    write(&home.join("projects").join(claude_folder(folder)).join(format!("{id}.jsonl")), &[line], age, now);
}

/// The same of omp (and of pi, which files its sessions the same way).
pub(super) fn omp_file(home: &Path, folder: &Path, id: &str, asked: &str, age: u64, now: SystemTime) {
    let lines = [
        r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string(),
        format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00Z","cwd":{}}}"#, json_text(folder)),
        format!(r#"{{"type":"message","id":"m1","message":{{"role":"user","content":[{{"type":"text","text":"{asked}"}}]}}}}"#),
    ];
    write(&home.join("sessions").join(omp_folder(folder)).join(format!("2026-10-12T10-00-00-000Z_{id}.jsonl")), &lines, age, now);
}

/// A project at a parent folder, `parent` in `dir`, with three folders under it that each have 300 sessions: 900 in all, each a different age (10
/// to 909 seconds, the folders interleaved), so that "the newest 800" is one set of ids whichever folder they are in. `make` writes one session:
/// the folder it was begun in, its id and how long ago it was written. Gives the project's folder and the ids of the newest 800.
pub(super) fn nine_hundred(dir: &Path, make: &dyn Fn(&Path, &str, u64)) -> (PathBuf, HashSet<String>) {
    let root = dir.join("parent");
    let mut ages: Vec<(u64, String)> = Vec::new();
    for sub in 0..3u64 {
        let inside = root.join(format!("s{sub}"));
        for n in 0..300u64 {
            let (id, age) = (format!("s{sub}-{n}"), 10 + 3 * n + sub);
            make(&inside, &id, age);
            ages.push((age, id));
        }
    }
    ages.sort();
    (root, ages.into_iter().take(800).map(|(_, id)| id).collect())
}

#[test]
fn a_project_at_a_parent_folder_reads_at_most_800_heads() {
    let dir = folder("claude-parent");
    let (now, home) = (SystemTime::now(), dir.join("claude"));
    let (root, newest) = nine_hundred(&dir, &|inside, id, age| claude_file(&home, inside, id, &format!("asked {id}"), age, now));
    let found = claude_sessions(std::slice::from_ref(&root), &home, true, Reach::ALL);
    assert_eq!(found.len(), 800, "the bound is for the project: 800 heads, and not 800 in each of its three folders");
    let ids: HashSet<String> = found.into_iter().map(|past| past.id).collect();
    assert_eq!(ids, newest, "and they are the newest 800 of the whole project, whichever folder they are in");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_project_at_a_parent_folder_reads_at_most_800_heads_of_omp_and_pi() {
    let dir = folder("omp-parent");
    let (now, home) = (SystemTime::now(), dir.join("omp"));
    let (root, newest) = nine_hundred(&dir, &|inside, id, age| omp_file(&home, inside, id, &format!("asked {id}"), age, now));
    for product in [Product::Omp, Product::Pi] {
        let found = omp_sessions(product, std::slice::from_ref(&root), &home, now, true, Reach::ALL);
        assert_eq!(found.len(), 800, "{product:?}: 800 heads for the project, and not for each folder");
        let ids: HashSet<String> = found.into_iter().map(|past| past.id).collect();
        assert_eq!(ids, newest, "{product:?}: the newest 800 of the whole project");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
