//! The sessions that agents had in every folder, and not in one project: what the list of sessions shows under "All folders".
//!
//! Each agent keeps its sessions by folder, so the files are looked at newest first across all of them, and only the heads of
//! the newest few are read (the same heads `earlier` reads for a project: where it was and what was asked first). Claude Code,
//! Codex, omp and pi keep files; Cursor Agent and OpenCode do not, and are listed only for what they were asked about.

use super::*;

/// How many more files than the list is to have are looked into: some have no title, or are not a session.
const SLACK: usize = 3;

/// A file that may be a session, and what it is the file of.
pub(super) struct Candidate {
    pub(super) at: SystemTime,
    pub(super) product: Product,
    pub(super) path: PathBuf,
}

/// The sessions that are over, in any folder, the newest first, at most `most` of them. A session that is going on right
/// now is left out, as it is for a project.
pub fn earlier_everywhere(homes: &Homes, most: usize, now: SystemTime) -> Vec<Past> {
    fair_cut(everywhere_found(homes, most, most, now), most)
}

/// `earlier_everywhere`, and whether there are more sessions than the `most` that it returns: the files are read until one more than `most` rows is found, once, where a second read
/// for `most + 1` rows used to be asked to tell it.
pub fn earlier_everywhere_counted(homes: &Homes, most: usize, now: SystemTime) -> (Vec<Past>, bool) {
    let found = everywhere_found(homes, most, most + 1, now);
    let more = found.len() > most;
    (fair_cut(found, most), more)
}

/// The rows of the files, newest first until `stop_at` rows are found and then as far as each agent needs for its newest `PER_AGENT`, and what Codex lists: not yet cut to `most`.
fn everywhere_found(homes: &Homes, most: usize, stop_at: usize, now: SystemTime) -> Vec<Past> {
    let mut candidates = Vec::new();
    claude_files(&homes.claude, &mut candidates);
    omp_files(Product::Omp, &homes.omp, &mut candidates);
    if homes.pi != homes.omp {
        omp_files(Product::Pi, &homes.pi, &mut candidates);
    }
    candidates.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.path.cmp(&b.path)));
    let live = claude_live(&homes.claude);
    let limit = stop_at.saturating_mul(SLACK).max(stop_at + 8);
    // A one-off session of `Write for me` is not counted: the list is of what a person did.
    let read = |candidate: &Candidate| read_head(candidate, &live, now).filter(|past| !one_off::hidden(past));
    let mut found = Vec::new();
    let mut looked_at: HashMap<Product, usize> = HashMap::new();
    for candidate in candidates.iter().take(limit) {
        *looked_at.entry(candidate.product).or_default() += 1;
        found.extend(read(candidate));
        if found.len() >= stop_at {
            break;
        }
    }
    // The cut keeps the newest rows of each agent whatever the times of the others are (`fair_cut`). An agent that is at work every day has the newest files, and they fill
    // the list before a file of another agent is looked at: that agent is read on from where its files were left, until it has as many rows as the cut can keep for it.
    let wanted = PER_AGENT.min(most);
    for product in [Product::Claude, Product::Omp, Product::Pi] {
        let mut have = found.iter().filter(|past| past.product == product).count();
        let done = looked_at.get(&product).copied().unwrap_or(0);
        for candidate in candidates.iter().filter(|candidate| candidate.product == product).skip(done).take(limit) {
            if have >= wanted {
                break;
            }
            if let Some(past) = read(candidate) {
                found.push(past);
                have += 1;
            }
        }
    }
    // Codex lists its own, as it does for a project: its files, the names it shows, and what its database says (what it put
    // away is left out).
    found.extend(codex::all(&homes.codex, most, None, now, false));
    found.retain(|past| !one_off::hidden(past));
    found.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    // What the heads said of the files is written down for the next list (`head_index`).
    super::head_index::flush();
    found
}

/// The session a file tells of, when it tells of one that is over.
pub(super) fn read_head(candidate: &Candidate, live: &HashSet<String>, now: SystemTime) -> Option<Past> {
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

pub(super) fn claude_files(home: &Path, into: &mut Vec<Candidate>) {
    files_in_folders(&home.join("projects"), Product::Claude, into);
}

pub(super) fn omp_files(product: Product, home: &Path, into: &mut Vec<Candidate>) {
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

    /// A session of omp, or of pi (which files its sessions the same way) in `home`, begun in `/work/app` and written `age` seconds ago.
    fn omp_session(home: &Path, id: &str, age: u64, now: SystemTime) {
        let title = format!(r#"{{"type":"title","title":"asked {id}"}}"#);
        let header = format!(r#"{{"type":"session","id":"{id}","cwd":"{}"}}"#, in_json("/work/app"));
        write(&home.join(format!("sessions/--work-app--/20261001_{id}.jsonl")), &[&title, &header], age, now);
    }

    #[test]
    fn one_busy_agent_does_not_push_two_quiet_ones_out_of_the_list_of_every_folder() {
        let dir = folder("fair");
        let now = SystemTime::now();
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
        // Claude Code was at work all day: 60 sessions in six folders, 100 to 159 seconds old. omp and pi were used last week: three sessions each, five and
        // six days old. The list is asked to be 30 long.
        for n in 0..60u64 {
            let (id, place) = (format!("c{n:02}"), n % 6);
            let file = homes.claude.join(format!("projects/-work-app{place}/{id}.jsonl"));
            write(&file, &[&claude_line(&in_json(&format!("/work/app{place}")), &format!("asked {id}"))], 100 + n, now);
        }
        for (n, id) in ["o1", "o2", "o3"].into_iter().enumerate() {
            omp_session(&homes.omp, id, 5 * 86_400 + n as u64, now);
        }
        for (n, id) in ["p1", "p2", "p3"].into_iter().enumerate() {
            omp_session(&homes.pi, id, 6 * 86_400 + n as u64, now);
        }
        let found = earlier_everywhere(&homes, 30, now);
        let ids: Vec<&str> = found.iter().map(|past| past.id.as_str()).collect();
        assert_eq!(found.len(), 30, "the list is as long as it was asked to be");
        assert_eq!(ids[24..], ["o1", "o2", "o3", "p1", "p2", "p3"], "the three of omp and the three of pi are in it, at the end: the order is still by time");
        assert!(ids[..24].iter().enumerate().all(|(n, id)| *id == format!("c{n:02}")), "and the rest are the newest of Claude Code, in order: {ids:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_quiet_agent_with_many_sessions_has_its_newest_25_in_the_list_of_every_folder_and_the_rest_of_the_places_go_by_time() {
        let dir = folder("fair-many");
        let now = SystemTime::now();
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
        // Claude Code: 100 sessions, 100 to 199 seconds old. omp: 30 sessions, a week old. The list is asked to be 60 long, and two agents share it.
        for n in 0..100u64 {
            let id = format!("c{n:02}");
            let file = homes.claude.join(format!("projects/-work-app/{id}.jsonl"));
            write(&file, &[&claude_line(&in_json("/work/app"), &format!("asked {id}"))], 100 + n, now);
        }
        for n in 0..30u64 {
            omp_session(&homes.omp, &format!("o{n:02}"), 7 * 86_400 + n, now);
        }
        let found = earlier_everywhere(&homes, 60, now);
        let ids: Vec<&str> = found.iter().map(|past| past.id.as_str()).collect();
        assert_eq!(found.len(), 60, "the list is as long as it was asked to be");
        let omp: Vec<&str> = ids.iter().copied().filter(|id| id.starts_with('o')).collect();
        assert_eq!(omp.len(), 25, "omp keeps its newest 25, which is what the cut keeps for an agent, and no more: {ids:?}");
        assert!(omp.iter().enumerate().all(|(n, id)| *id == format!("o{n:02}")), "and they are its newest: {omp:?}");
        assert!(ids[..35].iter().enumerate().all(|(n, id)| *id == format!("c{n:02}")), "the other 35 places go by time, to the newest of Claude Code: {ids:?}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
