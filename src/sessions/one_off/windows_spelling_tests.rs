//! The one-off sessions of "Write for me" where Windows does not tell one spelling of a folder from another. An agent says the folder it was in as
//! it likes: with the drive in lower case (a terminal of an editor gives `c:\`), with `/` between the names, or with the `\\?\` that
//! `canonicalize` puts in front. The folder is the same one and the question's session is still the question's (build179 t7).

use super::*;
use crate::testkit::scratch::Scratch;
use serde_json::json;
use std::io::Write as _;

/// The ways that a folder is said: as it is, in lower case, in upper case (one of the two is not how the folder is written, whatever it is
/// written like), with `/`, and as `canonicalize` says it.
fn spellings(folder: &Path) -> [String; 5] {
    let plain = folder.to_string_lossy().into_owned();
    [plain.clone(), plain.to_lowercase(), plain.to_uppercase(), plain.replace('\\', "/"), format!(r"\\?\{plain}")]
}

#[test]
fn a_throwaway_folder_is_told_by_its_place_in_every_spelling_that_windows_reads_alike() {
    let temp = std::env::temp_dir();
    for spelling in spellings(&temp) {
        let folder = PathBuf::from(&spelling).join("cursio-write-123-0");
        assert!(throwaway(&folder), "{spelling}");
    }
    for other in [temp.join("other").join("cursio-write-1-2"), temp.join("cursio-write-1-2").join("sub"), PathBuf::from(r"C:\w\app\cursio-write-1-2")] {
        assert!(!throwaway(&other), "{other:?}");
    }
}

/// The session file that Codex writes for a session `id` that was in `cwd` and was first asked `asked`, last written two minutes ago.
fn codex_session(home: &Path, id: &str, cwd: &str, asked: &str) -> PathBuf {
    let path = home.join("sessions/2026/10/28").join(format!("rollout-2026-10-28T10-00-00-{id}.jsonl"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = File::create(&path).unwrap();
    writeln!(file, "{}", json!({"type": "session_meta", "payload": {"id": id, "cwd": cwd}})).unwrap();
    writeln!(file, "{}", json!({"type": "event_msg", "payload": {"type": "user_message", "message": asked}})).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(120)).unwrap();
    path
}

#[test]
fn the_session_of_a_one_off_goes_in_every_spelling_of_its_folder_and_the_session_of_a_person_beside_it_stays() {
    let scratch = Scratch::new("one-off-windows-spelling");
    let dir = scratch.create();
    let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
    let folder = std::env::temp_dir().join(format!("{FOLDER}-{}-77", std::process::id()));
    let began = SystemTime::now() - Duration::from_secs(600);
    let asked = "[Cursio one-off] Write a git commit message.";
    let one_offs: Vec<PathBuf> =
        spellings(&folder).iter().enumerate().map(|(n, said)| codex_session(&homes.codex, &format!("one-off-{n}"), said, asked)).collect();
    let person = codex_session(&homes.codex, "person-1", &folder.to_string_lossy().to_lowercase(), "Fix the login bug");
    let elsewhere = codex_session(&homes.codex, "elsewhere-1", r"c:\w\app", asked);

    let mut gone: Vec<PathBuf> = sweep(&folder, &homes, began).into_iter().map(|(_, file)| file).collect();
    gone.sort();
    let mut wanted = one_offs.clone();
    wanted.sort();
    assert_eq!(gone, wanted);
    for kept in [&person, &elsewhere] {
        assert!(kept.exists(), "{kept:?} stays");
    }
}
