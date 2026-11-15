//! What the second hostile pass over `asked` left (b1592): what an agent said of a project whose folder is not text is read back (the file's `root`
//! is the lossy text of the folder, which `Path::new` of it is not).

use super::*;
use crate::testkit::scratch::Scratch;

const AGENT: &str = "Cursor Agent";

/// A folder whose name is not text: half of a pair of UTF-16 letters where a Windows has one (its names are 16-bit), bytes of no letter where a
/// Unix has.
fn odd_root() -> PathBuf {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt as _;
        PathBuf::from(std::ffi::OsString::from_wide(&[b'C' as u16, b':' as u16, b'\\' as u16, 0x68, 0xD800, 0x69]))
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt as _;
        PathBuf::from(std::ffi::OsString::from_vec(b"/w/h\xff\xfei".to_vec()))
    }
}

#[test]
fn what_an_agent_said_of_a_project_whose_folder_is_not_text_is_read_back() {
    let root = odd_root();
    assert!(root.to_str().is_none(), "the stand-in folder is one whose name is not text");
    let scratch = Scratch::new("asked-odd-root");
    let dir = scratch.create().to_path_buf();
    let said = |id: &str| Said { agent: String::new(), id: id.into(), cwd: root.to_string_lossy().into_owned(), title: Some(format!("Fix {id}")), at: Some(1_700_000_000) };
    // What `keep` writes: the folder as lossy text, so that the file is JSON.
    let kept = Cache { agent: AGENT.into(), root: root.to_string_lossy().into_owned(), machine: None, when: 1_700_000_000, sessions: vec![said("s-1")] };
    save(&dir, &kept).unwrap();
    let read = load(&dir, None, AGENT, &root).expect("what was kept for a folder whose name is not text is read back, not asked for again for ever");
    assert_eq!(read.sessions.len(), 1);
    assert!(has_content(&dir, AGENT, &root, "s-1"), "the session that the agent said it has is found for that folder");
    // A folder that merely resembles it is another project.
    let other = root.with_extension("other");
    assert!(load(&dir, None, AGENT, &other).is_none());
}

#[test]
fn a_folder_that_is_text_reads_back_exactly_as_it_did() {
    let scratch = Scratch::new("asked-text-root");
    let dir = scratch.create().to_path_buf();
    let kept = Cache { agent: AGENT.into(), root: "/w/app".into(), machine: None, when: 1_700_000_000, sessions: Vec::new() };
    save(&dir, &kept).unwrap();
    assert!(load(&dir, None, AGENT, Path::new("/w/app")).is_some());
    assert!(load(&dir, None, AGENT, Path::new("/w/other")).is_none(), "another folder is another project");
    assert!(load(&dir, None, "Another Agent", Path::new("/w/app")).is_none(), "another agent is not asked of");
    assert!(load(&dir, Some("laptop"), AGENT, Path::new("/w/app")).is_none(), "what another computer says is not this one's");
}
