//! `cursio sessions --find WORDS` on the names that a Windows person's computer has: the Threads of a home and a project with spaces, an apostrophe, an ampersand and Cyrillic letters in their names are found,
//! say the folder as the agent wrote it, and a second call, which finds the index as the first left it, gives the same rows. How long the first call and the ones after it take is measured by a test that is
//! small in a plain run and big where `CURSIO_TIMING` asks for it: a time is no fact of the code and is not the same twice, so it prints what it saw and asserts none. Every file is in a folder of
//! the test's own (`testkit::odd`), and what the agents wrote there is made up.

use super::*;
use crate::session_index;
use crate::testkit::odd::Odd;
use serde_json::json;
use std::io::Write as _;
use std::time::Instant;

/// A Thread of Claude Code that was begun in `folder` (as its agent wrote the folder), kept where Claude keeps those of that folder: what the person said and what the agent answered, last written at `at`.
fn claude_thread(homes: &Homes, folder: &Path, id: &str, said: &str, answer: &str, at: SystemTime) {
    let dir = homes.claude.join("projects").join(crate::vendors::claude::project_folder(folder));
    std::fs::create_dir_all(&dir).unwrap();
    let mut file = std::fs::File::create(dir.join(format!("{id}.jsonl"))).unwrap();
    for line in [
        json!({"type": "user", "cwd": folder.to_string_lossy(), "message": {"role": "user", "content": said}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": answer}]}}),
    ] {
        writeln!(file, "{line}").unwrap();
    }
    file.set_modified(at).unwrap();
}

/// What `--find words` says as rows, with the index of the words kept in `index`.
fn find(homes: &Homes, index: &Path, now: SystemTime, words: &str) -> Vec<Value> {
    let args: Vec<String> = ["--find", words, "--json", "--limit", "1000"].iter().map(|arg| arg.to_string()).collect();
    let said = list(&args, homes, now, || Ok(PathBuf::from(".")), || WordsAt { file: index.to_path_buf(), limit: session_index::limit_of(8) }).unwrap();
    serde_json::from_str(&said).unwrap()
}

fn ids_of(rows: &[Value]) -> Vec<String> {
    rows.iter().map(|row| row["id"].as_str().unwrap().to_string()).collect()
}

/// The Threads of a home and a project whose names are odd are found by the words that they say, each with its folder as its agent wrote it and the line that says the words; a second call, which finds the
/// index that the first left and every file as it was, gives the same rows, and words that are in no Thread give none.
#[test]
fn the_threads_of_a_home_and_a_project_with_spaces_and_cyrillic_letters_are_found_with_their_folders_and_a_second_call_gives_the_same_rows() {
    let odd = Odd::new("find-odd");
    let (home, project, other) = (odd.home(), odd.project(), odd.path().join("Другой проект"));
    std::fs::create_dir_all(&other).unwrap();
    let homes = Homes::of(&home, None, None, None, None);
    let (now, day) = (SystemTime::now(), Duration::from_secs(86_400));
    claude_thread(&homes, &project, "11111111-aaaa", "regenerate the lockfile please", "the lockfile is regenerated", now - day);
    claude_thread(&homes, &other, "22222222-bbbb", "why is the lockfile ignored", "it is in the gitignore", now - 3 * day);
    claude_thread(&homes, &project, "33333333-cccc", "write the changelog", "the changelog has the release notes", now - 2 * day);
    let index = odd.path().join("data").join(session_index::FILE);

    let first = find(&homes, &index, now, "lockfile");
    assert_eq!(ids_of(&first), ["11111111-aaaa", "22222222-bbbb"], "the newer first, and the Thread that does not say the words is not there");
    for (row, folder) in first.iter().zip([&project, &other]) {
        let wrote = folder.to_string_lossy().into_owned();
        assert_eq!((row["product"].as_str(), row["cwd"].as_str()), (Some("claude"), Some(wrote.as_str())), "{row}");
        assert!(row["said"].as_str().unwrap().contains("lockfile"), "{row}");
    }
    assert!(index.is_file(), "the index is kept where it was asked to be: {index:?}");
    assert_eq!(find(&homes, &index, now, "lockfile"), first, "a second call finds the same");
    assert_eq!(ids_of(&find(&homes, &index, now, "changelog")), ["33333333-cccc"]);
    assert!(find(&homes, &index, now, "zebra").is_empty());
}

/// How long `f` takes, and what it gave.
fn timed<R>(f: impl FnOnce() -> R) -> (Duration, R) {
    let began = Instant::now();
    let given = f();
    (began.elapsed(), given)
}

/// The first call of `--find` (which reads the files of the Threads into the index) and the ones after it (which find the index as it was) over the same made-up Threads in a home and a project with plain names and in
/// ones with odd names, as it is printed: what the two cost in each. Nothing is asserted of the time, only that the rows are the same in both. A plain run has a dozen Threads; the 300 whose times are the ones
/// to read are asked for by setting `CURSIO_TIMING` (`-- --nocapture` shows what was measured).
#[test]
fn the_first_and_the_warm_calls_of_find_over_plain_names_and_over_odd_names_are_timed() {
    let (threads_count, warm_calls): (usize, usize) = if std::env::var_os("CURSIO_TIMING").is_some() { (300, 7) } else { (12, 2) };
    let odd = Odd::new("find-timing");
    let (now, mut rows) = (SystemTime::now(), Vec::new());
    for (label, home, project) in [("plain", odd.path().join("plainhome"), odd.path().join("plainproject")), ("odd", odd.home(), odd.project())] {
        let homes = Homes::of(&home, None, None, None, None);
        for number in 0..threads_count {
            let folder = project.join(format!("app{}", number % 20));
            std::fs::create_dir_all(&folder).unwrap();
            let at = now - Duration::from_secs(60 * number as u64);
            claude_thread(&homes, &folder, &format!("{number:08}-aaaa"), &format!("regenerate the lockfile {number}"), "the lockfile is regenerated", at);
        }
        let index = odd.path().join(format!("data-{label}")).join(session_index::FILE);
        let (first, found) = timed(|| find(&homes, &index, now, "lockfile"));
        let warm: Vec<Duration> = (0..warm_calls).map(|_| timed(|| find(&homes, &index, now, "lockfile")).0).collect();
        let (best, worst) = (warm.iter().min().unwrap(), warm.iter().max().unwrap());
        println!("TIMING find over {label} names: {threads_count} Threads, {} rows, the first call {first:?}, the warm calls {best:?} at best and {worst:?} at worst of {warm_calls}", found.len());
        rows.push(found.len());
    }
    assert_eq!(rows, [threads_count, threads_count], "the same Threads are found over both");
}
