//! The sessions that agents had in every folder, and not in one project: what the list of sessions shows under "All folders".
//!
//! Each agent keeps its sessions by folder, so the files are looked at newest first across all of them, and only the heads of
//! the newest few are read (the same heads `earlier` reads for a project: where it was and what was asked first). Claude Code,
//! Codex, omp and pi keep files; Cursor Agent and OpenCode do not, and are listed only for what they were asked about.

use super::*;

/// How many more files than the list is to have are looked into: some have no title, or are not a session.
const SLACK: usize = 3;

/// A file that may be a session, and what it is the file of.
struct Candidate {
    at: SystemTime,
    product: Product,
    path: PathBuf,
}

/// The sessions that are over, in any folder, the newest first, at most `most` of them. A session that is going on right
/// now is left out, as it is for a project.
pub fn earlier_everywhere(homes: &Homes, most: usize, now: SystemTime) -> Vec<Past> {
    let mut candidates = Vec::new();
    claude_files(&homes.claude, &mut candidates);
    omp_files(Product::Omp, &homes.omp, &mut candidates);
    if homes.pi != homes.omp {
        omp_files(Product::Pi, &homes.pi, &mut candidates);
    }
    candidates.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.path.cmp(&b.path)));
    let live = claude_live(&homes.claude);
    let mut found = Vec::new();
    for candidate in candidates.into_iter().take(most.saturating_mul(SLACK).max(most + 8)) {
        // A one-off session of `Write for me` is not counted: the list is of what a person did.
        if let Some(past) = read_head(&candidate, &live, now).filter(|past| !one_off::hidden(past)) {
            found.push(past);
        }
        if found.len() >= most {
            break;
        }
    }
    // Codex lists its own, as it does for a project: its files, the names it shows, and what its database says (what it put
    // away is left out).
    found.extend(codex::all(&homes.codex, most, None, now, false));
    found.retain(|past| !one_off::hidden(past));
    found.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    found.truncate(most);
    found
}

/// The session a file tells of, when it tells of one that is over.
fn read_head(candidate: &Candidate, live: &HashSet<String>, now: SystemTime) -> Option<Past> {
    let (path, at) = (&candidate.path, candidate.at);
    // Written to a moment ago: that session is going on.
    let going = now.duration_since(at).is_ok_and(|ago| ago < LIVE);
    let product = candidate.product;
    match product.spec().session.format {
        Some(crate::sessions::SessionFormat::Claude) => {
            let id = path.file_stem()?.to_str()?.to_string();
            if live.contains(&id) {
                return None;
            }
            let head = claude_head(path)?;
            let (title, named) = head.shown()?;
            let cwd = head.cwd.filter(|cwd| cwd.is_absolute())?;
            Some(Past { product, id, title, cwd, at, file: Some(path.clone()), archived: false, named })
        }
        // Read by `codex::all`, which knows what Codex Desktop names its sessions.
        Some(crate::sessions::SessionFormat::Codex) => None,
        Some(crate::sessions::SessionFormat::Omp) => {
            if going {
                return None;
            }
            let head = omp_head(path, product)?;
            Some(Past { product, id: head.id?, cwd: head.cwd?, title: head.title?, at, file: Some(path.clone()), archived: false, named: false })
        }
        // Their sessions are not in files, or are read where they are (dsh's are read by `digest`).
        Some(crate::sessions::SessionFormat::Dsh) | None => None,
    }
}

/// The `.jsonl` files directly in each folder of `dir`, with when each was written to.
fn files_in_folders(dir: &Path, product: Product, into: &mut Vec<Candidate>) {
    let Ok(folders) = std::fs::read_dir(dir) else { return };
    for folder in folders.flatten() {
        let Ok(files) = std::fs::read_dir(folder.path()) else { continue };
        let mut mine: Vec<Candidate> = files
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("jsonl"))
            .filter_map(|entry| Some(Candidate { at: entry.metadata().ok()?.modified().ok()?, product, path: entry.path() }))
            .collect();
        // A folder with more than a project's share does not crowd out the others.
        mine.sort_by_key(|candidate| std::cmp::Reverse(candidate.at));
        mine.truncate(MOST_FILES);
        into.extend(mine);
    }
}

fn claude_files(home: &Path, into: &mut Vec<Candidate>) {
    files_in_folders(&home.join("projects"), Product::Claude, into);
}

fn omp_files(product: Product, home: &Path, into: &mut Vec<Candidate>) {
    files_in_folders(&home.join("sessions"), product, into);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        crate::testkit::scratch::fresh(&format!("everywhere-{name}"))
    }

    /// Writes a file with these lines and makes it this old.
    fn write(path: &Path, lines: &[&str], age: u64, now: SystemTime) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, lines.join("\n") + "\n").unwrap();
        let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_modified(now - Duration::from_secs(age)).unwrap();
    }

    fn claude_line(cwd: &str, said: &str) -> String {
        format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"{said}"}}}}"#)
    }

    /// A folder written from the root as a Unix writes it, made whole for the system that runs the test (a path with no drive is no whole path on Windows, and
    /// a session in one is left out) and spelled as the text of a JSON string, where a `\` is written twice.
    fn in_json(folder: &str) -> String {
        crate::testkit::whole(folder).replace('\\', "\\\\")
    }

    #[test]
    fn the_sessions_of_every_folder_are_listed_together_newest_first_with_the_folder_each_was_in() {
        let dir = folder("all");
        let now = SystemTime::now();
        let homes = Homes::of(&dir, None, None, None, None);
        // Claude: two projects, one session each, and one that has no title and is not listed.
        write(&homes.claude.join("projects/-work-app/c1.jsonl"), &[&claude_line(&in_json("/work/app"), "Fix the loader")], 500, now);
        write(&homes.claude.join("projects/-work-lib/c2.jsonl"), &[&claude_line(&in_json("/work/lib"), "Add the cache")], 300, now);
        write(&homes.claude.join("projects/-work-lib/c3.jsonl"), &[r#"{"type":"summary"}"#], 100, now);
        // Codex, in a folder that Claude has not seen.
        let codex = [
            format!(r#"{{"type":"session_meta","payload":{{"id":"x1","cwd":"{}"}}}}"#, in_json("/other/place")),
            r#"{"type":"event_msg","payload":{"type":"user_message","message":"Write the changelog"}}"#.to_string(),
        ];
        write(&homes.codex.join("sessions/2026/10/01/rollout-2026-10-01T10-00-00-x1.jsonl"), &[&codex[0], &codex[1]], 200, now);
        // omp: the second line is the header, the first the title.
        let omp = [r#"{"type":"title","title":"Tune the build"}"#.to_string(), format!(r#"{{"type":"session","id":"o1","cwd":"{}"}}"#, in_json("/work/app"))];
        write(&homes.omp.join("sessions/--work-app--/20261001_o1.jsonl"), &[&omp[0], &omp[1]], 400, now);
        // One that is being written to right now is going on, and is not an earlier session.
        write(&homes.omp.join("sessions/--work-app--/20261002_o2.jsonl"), &[&omp[0], &format!(r#"{{"type":"session","id":"o2","cwd":"{}"}}"#, in_json("/work/app"))], 2, now);

        let all = earlier_everywhere(&homes, 10, now);
        let told: Vec<(Product, &str, String)> =
            all.iter().map(|past| (past.product, past.title.as_str(), crate::testkit::spelled_as_unix(past.cwd.to_str().unwrap()))).collect();
        assert_eq!(
            told,
            [
                (Product::Codex, "Write the changelog", "/other/place".to_string()),
                (Product::Claude, "Add the cache", "/work/lib".to_string()),
                (Product::Omp, "Tune the build", "/work/app".to_string()),
                (Product::Claude, "Fix the loader", "/work/app".to_string()),
            ]
        );
        // The newest few only.
        let two = earlier_everywhere(&homes, 2, now);
        assert_eq!(two.iter().map(|past| past.id.as_str()).collect::<Vec<_>>(), ["x1", "c2"]);
        // Nothing where the agents have kept nothing.
        assert!(earlier_everywhere(&Homes::of(&folder("none"), None, None, None, None), 10, now).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_claude_session_that_is_going_on_is_not_listed() {
        let dir = folder("live");
        let now = SystemTime::now();
        let homes = Homes::of(&dir, None, None, None, None);
        write(&homes.claude.join("projects/-work-app/live1.jsonl"), &[&claude_line(&in_json("/work/app"), "Still at it")], 5, now);
        write(&homes.claude.join("sessions/1.json"), &[&format!(r#"{{"pid":{},"sessionId":"live1"}}"#, std::process::id())], 5, now);
        assert!(earlier_everywhere(&homes, 10, now).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
