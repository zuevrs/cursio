//! The second pass of the audit `night_hostile_sessions` on the row of what an agent said it has (`asked::load`), for the places that the cells of the
//! first pass (`hostile_more_tests`: a link, a mode and a hole, which are a Unix's) do not reach on Windows: a folder where the file is, a file that another
//! program holds (Windows), the answer of another computer, and a folder of what is remembered whose name is not text. A cell passes when nothing panics,
//! a place that is not a file is no answer (the agent is asked again), and the file beside it is read as it was.

use super::*;
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;

const AGENT: &str = "Cursor Agent";

fn said(id: &str) -> Said {
    Said { agent: String::new(), id: id.into(), cwd: "/w/app".into(), title: Some(format!("Fix {id}")), at: Some(1_700_000_000) }
}

fn cache_of(root: &str) -> Cache {
    Cache { agent: AGENT.into(), root: root.into(), machine: None, when: 1_700_000_000, sessions: vec![said("s-1"), said("s-2")] }
}

/// A folder of what is remembered with the good file of `/w/other` in it (the file beside the damaged one), and the place of the damaged one.
fn remembered(scratch: &Scratch) -> (PathBuf, PathBuf) {
    let dir = scratch.create().to_path_buf();
    save(&dir, &cache_of("/w/other")).unwrap();
    let file = cache_file(&dir, None, AGENT, Path::new("/w/app"));
    (dir, file)
}

/// What every cell asks once the place of the answer about `/w/app` is damaged: there is no answer, the agent is to be asked again, and what lies
/// beside it is read as it was.
fn no_answer_and_the_rest_read(dir: &Path) -> Result<(), String> {
    if let Some(read) = load(dir, None, AGENT, Path::new("/w/app")) {
        return Err(format!("what is not a file reads as {read:?}"));
    }
    if has_content(dir, AGENT, Path::new("/w/app"), "s-1") {
        return Err("a place that is not a file is said to have the session".into());
    }
    if !older_than_pane(dir, AGENT, Path::new("/w/app"), SystemTime::now()) {
        return Err("a place that is not a file is believed to be an answer".into());
    }
    match load(dir, None, AGENT, Path::new("/w/other")) {
        Some(beside) if beside.sessions.len() == 2 && beside.sessions.iter().all(|said| said.agent == AGENT) => Ok(()),
        other => Err(format!("the file beside it reads as {other:?}")),
    }
}

/// A name that is not text: half of a pair of UTF-16 letters where a Windows has one (its names are 16-bit), bytes of no letter where a Unix has.
fn not_text() -> std::ffi::OsString {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt as _;
        std::ffi::OsString::from_wide(&[0x68, 0xD800, 0x69])
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt as _;
        std::ffi::OsString::from_vec(b"h\xff\xfei".to_vec())
    }
}

#[test]
fn what_an_agent_said_it_has_is_none_where_the_place_is_a_folder_or_is_held_and_is_the_answer_of_its_own_computer_only() {
    let mut matrix = Matrix::new("asked places, second pass");
    matrix.cell("a folder where the file is", 0, || {
        let scratch = Scratch::new("night2-asked");
        let (dir, file) = remembered(&scratch);
        std::fs::create_dir_all(&file).unwrap();
        no_answer_and_the_rest_read(&dir)
    });
    #[cfg(windows)]
    matrix.cell("a file that another program holds and shares with none", 0, || {
        use std::os::windows::fs::OpenOptionsExt as _;
        let scratch = Scratch::new("night2-asked");
        let (dir, file) = remembered(&scratch);
        std::fs::write(&file, serde_json::to_vec(&cache_of("/w/app")).unwrap()).unwrap();
        let _held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&file).map_err(|error| format!("the stand-in cannot hold it: {error}"))?;
        no_answer_and_the_rest_read(&dir)
    });
    matrix.cell("the answer of another computer in the place of this one's", 0, || {
        // What a computer that is not this one said of the same folder is another file, and is not read as this one's.
        let scratch = Scratch::new("night2-asked");
        let (dir, _) = remembered(&scratch);
        let mut far = cache_of("/w/app");
        far.machine = Some("build-box".into());
        save(&dir, &far).unwrap();
        match (load(&dir, None, AGENT, Path::new("/w/app")), load(&dir, Some("build-box"), AGENT, Path::new("/w/app"))) {
            (None, Some(far)) if far.machine.as_deref() == Some("build-box") => Ok(()),
            other => Err(format!("{other:?}")),
        }
    });
    matrix.cell("a folder of what is remembered whose name is not text", 0, || {
        let scratch = Scratch::new("night2-asked");
        let dir = scratch.create().join(not_text());
        // A disk that does not let a name like that be made (a Mac's) has no such folder.
        if std::fs::create_dir_all(&dir).is_err() {
            return Ok(());
        }
        save(&dir, &cache_of("/w/app")).map_err(|error| format!("cannot keep it: {}", crate::io_words::why(&error)))?;
        match load(&dir, None, AGENT, Path::new("/w/app")) {
            Some(read) if read.sessions.len() == 2 => Ok(()),
            other => Err(format!("it is read back as {other:?}")),
        }
    });
    matrix.end();
}
