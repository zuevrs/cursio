//! The file of a session that a Windows program wrote or edited: lines that end with CR LF give the brief that lines that end with LF
//! give, and a mark of UTF-8 in front of the first line does not take what that line says out of it.

use super::*;
use crate::testkit::scratch::Scratch;

fn origin() -> Origin {
    Origin { product: "Claude Code".into(), session: Some("abc-123".into()), folder: "/work/proj".into(), branch: Some("main".into()) }
}

const LINES: [&str; 4] = [
    r#"{"type":"user","cwd":"/work/proj","message":{"role":"user","content":"Fix the build"}}"#,
    r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"On it."},{"type":"tool_use","name":"Edit","input":{"file_path":"/work/proj/Cargo.toml"}}]}}"#,
    r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"And run the tests"}]}}"#,
    r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Build is green."}]}}"#,
];

/// The brief of `bytes` saved as the file of a Claude session.
fn brief_of(name: &str, bytes: &[u8]) -> Brief {
    let root = Scratch::new(name);
    root.create();
    let file = root.join("s.jsonl");
    std::fs::write(&file, bytes).unwrap();
    read_file(Product::Claude, &file, origin(), &[]).unwrap()
}

#[test]
fn a_session_file_with_cr_lf_line_ends_gives_the_brief_that_one_with_lf_gives() {
    let lf = brief_of("handoff-lf", LINES.join("\n").as_bytes());
    let crlf = brief_of("handoff-crlf", format!("{}\r\n", LINES.join("\r\n")).as_bytes());
    assert_eq!(lf.asked, ["Fix the build", "And run the tests"]);
    assert_eq!(crlf.asked, lf.asked);
    assert_eq!(crlf.touched, lf.touched);
    assert_eq!(crlf.last, "Build is green.");
}

#[cfg(windows)]
#[test]
fn a_session_file_with_a_mark_in_front_of_its_first_line_keeps_what_that_line_says() {
    let mut bytes = b"\xEF\xBB\xBF".to_vec();
    bytes.extend(LINES.join("\r\n").as_bytes());
    let brief = brief_of("handoff-mark", &bytes);
    assert_eq!(brief.asked, ["Fix the build", "And run the tests"], "the first line is what the person asked first");
}
