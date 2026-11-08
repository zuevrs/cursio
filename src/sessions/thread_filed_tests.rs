//! A session that an agent filed under another folder than the one a Thread began it in is the project's all the same (`fix174`, t6). A Thread
//! that Cursio began in the home folder runs omp, which moves itself to `/tmp` and files the session under `--private-tmp--` with `/tmp` in its
//! header: the Sessions card, which lists by the folder, did not show it under the folder the person worked in, and what it used was not told for
//! that folder either. The Thread knows better: when its agent says what it used, it records the session and the folder it was begun in
//! (`thread-usage.json`, `{product, session, cwd}`), and that record is what ties the file to the project. The lists keep to the folder for every
//! session that no Thread recorded, as they always did.

use super::where_agents_file_it_tests::{ID, home, in_the_list, omp_file, put, omp_lines};
use super::*;
use crate::thread_usage;

/// What the Thread recorded when its agent said what the session used, in the folder the Thread was begun in.
fn recorded(product: Product, id: &str, cwd: &Path) {
    let mut before = None;
    thread_usage::record_update(product, id, cwd, Some("llm-router/model"), &serde_json::json!({"used": 1200}), &mut before, SystemTime::now());
}

fn folder_of_the_person(dir: &Path, name: &str) -> PathBuf {
    let folder = dir.join("Users").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_session_that_omp_filed_under_the_private_tmp_is_listed_under_the_folder_that_the_thread_was_begun_in() {
    let _store = thread_usage::use_test_dir("t6-listed");
    let (dir, homes) = home("t6-listed");
    let begun_in = folder_of_the_person(&dir, "zuevrs");
    let file = omp_file(&homes, "--private-tmp--", ID, "/tmp", true, 3600);
    // No Thread said it: the list keeps to the folder, as it did.
    assert!(!in_the_list(&homes, &begun_in, ID), "nothing ties the file to the folder yet");
    recorded(Product::Omp, ID, &begun_in);
    let now = SystemTime::now();
    let past = earlier(&begun_in, &homes, 20, now).into_iter().find(|past| past.id == ID).expect("the session is in the list of the folder the Thread was begun in");
    // The row says the folder that the agent really works in (`/tmp`, where omp moved itself), so that going back to it from the card is
    // the way the agent finds its own file; what ties it to the project is the Thread's record.
    assert_eq!((past.product, past.cwd.as_path(), past.file.as_deref()), (Product::Omp, Path::new("/tmp"), Some(file.as_path())));
    assert_eq!(past.title, "what is in this folder");
    assert!(earlier_listed(&begun_in, &homes, 20, now).iter().any(|past| past.id == ID), "and so it is on the Sessions card");
    // What it said last is told for that folder as well (the file is read for it: the record of the Thread holds what it used and no words).
    let told = used_in(&homes, std::slice::from_ref(&begun_in), 20, None, now);
    assert!(told.iter().any(|row| row.id == ID && row.recap.as_deref() == Some("a few files")), "{told:?}");
}

#[cfg_attr(windows, ignore = "the session files written for a folder are not found by the listing on Windows, where a path has a drive or the verbatim prefix")]
#[test]
fn only_the_folder_the_thread_was_begun_in_has_it_and_a_session_that_is_not_there_is_no_row() {
    let _store = thread_usage::use_test_dir("t6-others");
    let (dir, homes) = home("t6-others");
    let (begun_in, elsewhere) = (folder_of_the_person(&dir, "zuevrs"), folder_of_the_person(&dir, "other"));
    omp_file(&homes, "--private-tmp--", ID, "/tmp", true, 3600);
    recorded(Product::Omp, ID, &begun_in);
    // A record of a session whose file is gone is no row, and a record that is another folder's is that folder's.
    recorded(Product::Omp, "gone-1", &begun_in);
    assert!(in_the_list(&homes, &begun_in, ID));
    assert!(!in_the_list(&homes, &elsewhere, ID), "the other folder keeps to what it had");
    let ids: Vec<String> = earlier(&begun_in, &homes, 20, SystemTime::now()).into_iter().map(|past| past.id).collect();
    assert_eq!(ids, [ID], "no row for a session with no file: {ids:?}");
    // One that was in the folder's own list already is listed once.
    let own = omp_file(&homes, &crate::sessions::omp_folder(&begun_in), "own-1", begun_in.to_str().unwrap(), true, 7200);
    recorded(Product::Omp, "own-1", &begun_in);
    let ids: Vec<String> = earlier(&begun_in, &homes, 20, SystemTime::now()).into_iter().map(|past| past.id).collect();
    assert_eq!(ids.iter().filter(|id| id.as_str() == "own-1").count(), 1, "{ids:?}");
    assert_eq!(ids.len(), 2, "{ids:?}");
    assert!(own.exists());
}

#[test]
fn the_agents_that_file_under_the_folder_they_work_in_are_not_given_more_than_their_folder_and_pi_beside_omp_is_as_it_was() {
    let _store = thread_usage::use_test_dir("t6-agents");
    let (dir, homes) = home("t6-agents");
    let begun_in = folder_of_the_person(&dir, "zuevrs");
    // Claude Code's file is where Claude Code was run: a record does not move it into another project's list.
    put(&homes.claude.join("projects/-somewhere-else").join(format!("{ID}.jsonl")), &[r#"{"type":"user","cwd":"/somewhere/else","message":{"role":"user","content":"q"}}"#.to_string()], 3600);
    recorded(Product::Claude, ID, &begun_in);
    assert!(!in_the_list(&homes, &begun_in, ID), "Claude Code is looked for in the folder of the project, by its own rule");
    // pi and omp in ONE folder: whose is which cannot be said, and a record of pi's does not list omp's file.
    let same = Homes { pi: homes.omp.clone(), ..homes.clone() };
    omp_file(&homes, "--private-tmp--", "omp-1", "/tmp", true, 3600);
    recorded(Product::Pi, "omp-1", &begun_in);
    assert!(!in_the_list(&same, &begun_in, "omp-1"));
    // pi in a home of its own is listed by its record, as omp is.
    let pi = homes.pi.join("sessions/--private-tmp--").join("2026-11-02T19-49-37-876Z_pi-1.jsonl");
    put(&pi, &omp_lines("pi-1", "/tmp", true)[1..], 3600);
    recorded(Product::Pi, "pi-1", &begun_in);
    assert!(earlier(&begun_in, &homes, 20, SystemTime::now()).iter().any(|past| past.id == "pi-1" && past.product == Product::Pi));
}

#[test]
fn listing_the_recorded_sessions_costs_one_name_by_name_pass_through_three_thousand_files() {
    let _store = thread_usage::use_test_dir("t6-time");
    let (dir, homes) = home("t6-time");
    let begun_in = folder_of_the_person(&dir, "zuevrs");
    for n in 0..3000u32 {
        let (folder, name) = (n % 30, n / 30);
        let id = format!("{name:04}-{folder:02}");
        std::fs::create_dir_all(homes.omp.join(format!("sessions/--folder-{folder}--"))).unwrap();
        std::fs::write(homes.omp.join(format!("sessions/--folder-{folder}--/2026-10-01T10-00-00-000Z_{id}.jsonl")), "{}\n").unwrap();
    }
    // Thirty Threads of the person's, each filed under the private tmp.
    for n in 0..30 {
        let id = format!("01a19dcf-0000-7000-8000-{n:012}");
        omp_file(&homes, "--private-tmp--", &id, "/tmp", true, 3600);
        recorded(Product::Omp, &id, &begun_in);
    }
    let measure = |label: &str| {
        let began = crate::testkit::mutate::thread_cpu_time();
        let found = earlier(&begun_in, &homes, 100, SystemTime::now()).len();
        let took = crate::testkit::mutate::thread_cpu_time().saturating_sub(began);
        eprintln!("the list of a folder with 30 recorded sessions, {label}, 3,030 files: {took:?}, {found} rows");
        (found, took)
    };
    let (found, took) = measure("first");
    assert_eq!(found, 30, "every recorded session, and none of the 3,000 others");
    assert!(took < Duration::from_millis(250), "{took:?} of CPU time");
}
