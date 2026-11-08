//! A session is looked up by its id in every folder its agent files sessions in, and not only in the folders that are named after the
//! folder of a Thread: omp files a Thread that was begun in the home folder under `--private-tmp--` (it moves itself to `/tmp`, and its
//! header says `/tmp`), and the Thread, which knows the session by its id, was told that nothing was written in it, so the other form
//! began an empty session («на омп просто пусто», 2026-11-02). The lists of a project keep to the folder, as they always did.

use super::live::{has_content, past_of, written_of};
use super::*;
use std::io::Write;

/// The session of his picture: a Thread of `/Users/zuevrs` that omp filed under `--private-tmp--`.
pub(super) const ID: &str = "01a19dcf-67d4-73f2-8379-f6fc06616d7e";

pub(super) fn home(name: &str) -> (PathBuf, Homes) {
    let dir = crate::testkit::scratch::fresh(&format!("where-filed-{name}"));
    let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
    (dir, homes)
}

/// A file of lines that was last written `age` seconds ago.
pub(super) fn put(path: &Path, lines: &[String], age: u64) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = File::create(path).unwrap();
    for line in lines {
        writeln!(file, "{line}").unwrap();
    }
    file.set_modified(SystemTime::now() - Duration::from_secs(age)).unwrap();
}

/// `text` as it stands inside the quotes of a JSON string: a path of Windows has backslashes, which JSON reads as the start of an escape.
pub(super) fn json_in(text: &str) -> String {
    let quoted = serde_json::to_string(text).unwrap();
    quoted[1..quoted.len() - 1].to_string()
}

/// What omp 18.14 wrote for his session (the shape of `.par/ref/owner_2026-11-02b/omp_session_18_14_shape_masked.jsonl`, the words masked):
/// the empty `title` record, the header on the second line with the folder omp moved itself to, a user message and an answer.
pub(super) fn omp_lines(id: &str, cwd: &str, asked: bool) -> Vec<String> {
    let mut lines = vec![
        r#"{"type":"title","v":1,"title":"","updatedAt":"2026-11-02T19:49:37.876Z"}"#.to_string(),
        format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-11-02T19:49:37.876Z","cwd":"{cwd}"}}"#, cwd = json_in(cwd)),
        r#"{"type":"model_change","id":"d1890947","parentId":null,"model":"llm-router/model"}"#.to_string(),
    ];
    if asked {
        lines.push(
            r#"{"type":"message","id":"1b7e9452","parentId":"d1890947","message":{"role":"user","content":[{"type":"text","text":"what is in this folder"}],"attribution":"user"}}"#
                .to_string(),
        );
        lines.push(
            r#"{"type":"message","id":"22cc0a64","parentId":"1b7e9452","message":{"role":"assistant","content":[{"type":"text","text":"a few files"}],"usage":{"input":900,"output":40,"cacheRead":0,"cacheWrite":0}}}"#.to_string(),
        );
    }
    lines
}

pub(super) fn omp_file(homes: &Homes, folder: &str, id: &str, cwd: &str, asked: bool, age: u64) -> PathBuf {
    let path = homes.omp.join("sessions").join(folder).join(format!("2026-11-02T19-49-37-876Z_{id}.jsonl"));
    put(&path, &omp_lines(id, cwd, asked), age);
    path
}

/// Whether the list of earlier sessions of a folder (`earlier`, what the Sessions card shows for it) has the session.
pub(super) fn in_the_list(homes: &Homes, folder: &Path, id: &str) -> bool {
    earlier(folder, homes, 100, SystemTime::now()).iter().any(|past| past.id == id)
}

/// A folder that is written as a path of a Unix, as a whole path of this system: Codex keeps the folder of a session only when it is one, and
/// `/tmp` has no drive on Windows (the same text with `C:` before it has). A Unix says the folder as it was written.
fn whole(folder: &str) -> String {
    if cfg!(windows) { format!("C:{folder}") } else { folder.to_string() }
}

fn rollout(id: &str, cwd: &str, asked: bool) -> Vec<String> {
    let mut lines = vec![format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{cwd}"}}}}"#, cwd = json_in(cwd))];
    if asked {
        lines.push(r#"{"type":"event_msg","payload":{"type":"user_message","message":"what is in this folder"}}"#.to_string());
    }
    lines
}

fn claude_lines(cwd: &str, asked: bool) -> Vec<String> {
    let mut lines = vec![format!(r#"{{"type":"summary","cwd":"{cwd}"}}"#, cwd = json_in(cwd))];
    if asked {
        lines.push(format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"what is in this folder"}}}}"#, cwd = json_in(cwd)));
    }
    lines
}

#[test]
fn omp_files_a_thread_of_the_home_folder_under_the_private_tmp_and_the_thread_finds_it_by_its_id() {
    let (dir, homes) = home("omp");
    // The Thread was begun in the home folder; omp moved to /tmp and filed the session where /tmp is.
    let thread_folder = dir.join("Users").join("zuevrs");
    std::fs::create_dir_all(&thread_folder).unwrap();
    let file = omp_file(&homes, "--private-tmp--", ID, "/tmp", true, 3600);
    assert!(written_of(Product::Omp, Some(&homes), &thread_folder, ID), "the session was written, in the folder omp moved to");
    assert!(has_content(Product::Omp, &homes, &thread_folder, ID));
    let past = past_of(Product::Omp, &homes, &thread_folder, ID).expect("the session, by its id");
    assert_eq!((past.id.as_str(), past.file.as_deref(), past.cwd.as_path()), (ID, Some(file.as_path()), Path::new("/tmp")));
    // The lists of a project keep to the project's folder, and what is filed elsewhere is not in them.
    assert!(!in_the_list(&homes, &thread_folder, ID), "the list of the Thread's folder keeps to that folder");
    // Where it is looked for first it is found as before.
    let own = omp_file(&homes, &omp_folder(&thread_folder), "own-1", thread_folder.to_str().unwrap(), true, 3600);
    assert!(has_content(Product::Omp, &homes, &thread_folder, "own-1"));
    assert!(own.exists());
}

#[test]
fn a_session_that_nothing_was_asked_in_is_not_written_wherever_it_is_filed() {
    let (dir, homes) = home("header");
    let thread_folder = dir.join("Users").join("zuevrs");
    std::fs::create_dir_all(&thread_folder).unwrap();
    omp_file(&homes, "--private-tmp--", ID, "/tmp", false, 3600);
    assert!(!written_of(Product::Omp, Some(&homes), &thread_folder, ID), "begun, and nothing asked: a header and no more");
    assert!(past_of(Product::Omp, &homes, &thread_folder, ID).is_none());
    // Nor is one that no file tells of, and no part of an id and no longer id is the id.
    omp_file(&homes, "--private-tmp--", &format!("x{ID}"), "/tmp", true, 3600);
    omp_file(&homes, "--private-tmp--", "01a19dcf", "/tmp", true, 3600);
    assert!(!written_of(Product::Omp, Some(&homes), &thread_folder, ID), "the id is the whole end of a name");
    assert!(!written_of(Product::Omp, Some(&homes), &thread_folder, "01a19dcf-67d4"), "and a part of one is no session");
    assert!(!written_of(Product::Omp, Some(&homes), &thread_folder, "never-was"));
}

#[test]
fn every_agent_that_keeps_files_is_looked_up_by_the_name_of_its_file_in_every_folder_it_files_in() {
    let (dir, homes) = home("four");
    let thread_folder = dir.join("proj");
    std::fs::create_dir_all(&thread_folder).unwrap();
    // Claude Code filed it under a folder that is not named after the Thread's, and the file says another folder as well.
    put(&homes.claude.join("projects/-somewhere-else").join(format!("{ID}.jsonl")), &claude_lines("/somewhere/else", true), 3600);
    put(&homes.claude.join("projects/-nothing").join("only-a-header.jsonl"), &claude_lines("/nothing", false), 3600);
    // Codex files by the day, and its file says where the session was.
    put(&homes.codex.join(format!("sessions/2026/11/02/rollout-2026-11-02T19-49-37-{ID}.jsonl")), &rollout(ID, &whole("/tmp"), true), 3600);
    put(&homes.codex.join("sessions/2026/11/02/rollout-2026-11-02T19-49-37-header-only.jsonl"), &rollout("header-only", &whole("/tmp"), false), 3600);
    // omp and pi, each under the folder it moved to, in a home of its own.
    omp_file(&homes, "--private-tmp--", ID, "/tmp", true, 3600);
    let pi = homes.pi.join("sessions/--private-tmp--").join(format!("2026-11-02T19-49-37-876Z_{ID}.jsonl"));
    put(&pi, &omp_lines(ID, "/tmp", true)[1..], 3600);
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
        assert!(written_of(product, Some(&homes), &thread_folder, ID), "{product:?}: written, in a folder that is not the Thread's");
        assert!(past_of(product, &homes, &thread_folder, ID).is_some_and(|past| past.id == ID), "{product:?}");
    }
    assert!(!in_the_list(&homes, &thread_folder, ID), "a list keeps to the folder, for every agent");
    assert!(!written_of(Product::Claude, Some(&homes), &thread_folder, "only-a-header"), "Claude: a header and nothing asked");
    assert!(!written_of(Product::Codex, Some(&homes), &thread_folder, "header-only"), "Codex: a header and nothing asked");
    // Agents that say what they have are asked, and what they have is not read from files here.
    for product in [Product::Cursor, Product::OpenCode] {
        assert!(past_of(product, &homes, &thread_folder, ID).is_none(), "{product:?} keeps no file of its own");
    }
}

#[test]
fn pi_in_the_folder_of_omp_is_as_it_was_and_an_id_that_could_walk_out_of_a_folder_is_not_looked_up() {
    let (dir, homes) = home("pi");
    let thread_folder = dir.join("proj");
    std::fs::create_dir_all(&thread_folder).unwrap();
    omp_file(&homes, "--private-tmp--", ID, "/tmp", true, 3600);
    let same = Homes { pi: homes.omp.clone(), ..homes.clone() };
    // One folder for the two: whose is which cannot be said, and pi goes back as it did.
    assert!(written_of(Product::Pi, Some(&same), &thread_folder, "never-written"));
    assert!(!has_content(Product::Pi, &same, &thread_folder, ID), "omp's file is not pi's");
    assert!(past_of(Product::Pi, &same, &thread_folder, ID).is_none());
    // A name that has a slash or two dots in it is made into no path.
    put(&dir.join("secret.jsonl"), &claude_lines("/x", true), 10);
    for odd in ["../secret", "..", "a/b", "-rf", ""] {
        assert!(!has_content(Product::Claude, &homes, &thread_folder, odd), "{odd:?}");
        assert!(!written_of(Product::Omp, Some(&homes), &thread_folder, odd), "{odd:?}");
    }
}

#[test]
fn an_id_is_looked_up_through_a_home_of_three_thousand_files_by_their_names_alone() {
    let (dir, homes) = home("many");
    let thread_folder = dir.join("proj");
    std::fs::create_dir_all(&thread_folder).unwrap();
    // 3,000 files of each agent, in thirty folders (days, for Codex), none of them the one that is wanted.
    for n in 0..3000u32 {
        let (folder, name) = (n % 30, n / 30);
        let id = format!("{name:04}-{folder:02}");
        std::fs::create_dir_all(homes.omp.join(format!("sessions/--folder-{folder}--"))).unwrap();
        std::fs::write(homes.omp.join(format!("sessions/--folder-{folder}--/2026-10-01T10-00-00-000Z_{id}.jsonl")), "{}\n").unwrap();
        std::fs::create_dir_all(homes.claude.join(format!("projects/-folder-{folder}"))).unwrap();
        std::fs::write(homes.claude.join(format!("projects/-folder-{folder}/{id}.jsonl")), "{}\n").unwrap();
        std::fs::create_dir_all(homes.codex.join(format!("sessions/2026/10/{:02}", folder + 1))).unwrap();
        std::fs::write(homes.codex.join(format!("sessions/2026/10/{:02}/rollout-2026-10-01T10-00-00-{id}.jsonl", folder + 1)), "{}\n").unwrap();
    }
    omp_file(&homes, "--private-tmp--", ID, "/tmp", true, 3600);
    // A session that is not there is the worst case: every name is looked at, and none is opened. The time is printed (0.2 to 7 ms for 3,000 files of
    // each agent on the mini, `fix174` t1); what is held is the gate's own bound on a measured time (a quarter of a second of the thread's CPU clock), which only
    // a lookup that opens the files, or reads each one more than once, would pass the target by.
    for product in [Product::Claude, Product::Codex, Product::Omp] {
        let began = crate::testkit::mutate::thread_cpu_time();
        let found = written_of(product, Some(&homes), &thread_folder, "not-in-any-folder");
        let took = crate::testkit::mutate::thread_cpu_time().saturating_sub(began);
        eprintln!("by id, not found, {product:?}, 3,000 files: {took:?}");
        assert!(!found);
        assert!(took < Duration::from_millis(250), "{product:?}: {took:?} of CPU time for 3,000 files");
    }
    let began = crate::testkit::mutate::thread_cpu_time();
    let found = written_of(Product::Omp, Some(&homes), &thread_folder, ID);
    let took = crate::testkit::mutate::thread_cpu_time().saturating_sub(began);
    eprintln!("by id, found, Omp, 3,000 files: {took:?}");
    assert!(found);
    assert!(took < Duration::from_millis(250), "{took:?} of CPU time for 3,000 files");
}
