//! The folder an agent made for a project is found by its name, and on Windows a name is the same name in either case of its letters (`build228` t5): the drive letter of a
//! place is as the terminal that the agent ran in gave it (`c:` or `C:`), the disk keeps the folder under the case that was first written, and the name that Cursio makes of
//! the project's place has the case that the place was opened by. The sessions of Claude Code, omp and Pi, and the chats that Cursor Agent filed, are looked for in them.

use super::project_bound_tests::{folder, write};
use super::*;

/// A name with its first letter in the other case: the drive letter of a place, which is the first letter of the name that an agent makes of it.
fn other_case(name: &str) -> String {
    let at = name.find(|letter: char| letter.is_ascii_alphabetic()).expect("a name that has a letter");
    let flipped = if name[at..].starts_with(|letter: char| letter.is_ascii_uppercase()) { name[at..=at].to_ascii_lowercase() } else { name[at..=at].to_ascii_uppercase() };
    format!("{}{flipped}{}", &name[..at], &name[at + 1..])
}

#[test]
fn the_sessions_of_a_project_are_found_in_the_folder_that_the_agent_named_with_the_drive_letter_in_the_other_case() {
    let dir = folder("drive-case");
    let (now, root) = (SystemTime::now(), dir.join("proj"));
    std::fs::create_dir_all(&root).unwrap();
    let cwd = serde_json::to_string(&root.display().to_string()).unwrap();
    // Claude Code: its folder is the place with every other letter a dash, written under the case that its terminal gave the drive.
    let claude = dir.join("claude");
    let asked = format!(r#"{{"type":"user","cwd":{cwd},"message":{{"role":"user","content":"asked in c"}}}}"#);
    write(&claude.join("projects").join(other_case(&claude_folder(&root))).join("c-1.jsonl"), &[asked], 30, now);
    let found = claude_sessions(std::slice::from_ref(&root), &claude, true, Reach::ALL);
    assert_eq!(found.iter().map(|past| past.id.as_str()).collect::<Vec<_>>(), ["c-1"], "Claude Code: {}", claude_folder(&root));
    // omp and Pi: the place between two pairs of dashes.
    let omp = dir.join("omp");
    let lines = [
        r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string(),
        format!(r#"{{"type":"session","version":3,"id":"o-1","timestamp":"2026-09-20T10:00:00Z","cwd":{cwd}}}"#),
        r#"{"type":"message","id":"m1","message":{"role":"user","content":[{"type":"text","text":"asked in o"}]}}"#.to_string(),
    ];
    write(&omp.join("sessions").join(other_case(&omp_folder(&root))).join("2026-10-12T10-00-00-000Z_o-1.jsonl"), &lines, 30, now);
    for product in [Product::Omp, Product::Pi] {
        let found = omp_sessions(product, std::slice::from_ref(&root), &omp, now, true, Reach::ALL);
        assert_eq!(found.iter().map(|past| past.id.as_str()).collect::<Vec<_>>(), ["o-1"], "{product:?}: {}", omp_folder(&root));
    }
    // Cursor Agent: the folder that its own screen made for the project says the project as its terminal gave it, and that is the folder the chats are filed in.
    let base = dir.join(".cursor");
    let theirs = "0123456789abcdef0123456789abcdef";
    let chat = crate::cursor_store::chat_dir(&base, theirs, "d55f0a3e-7c1b-4f1e-9d52-0a1b2c3d4e5f");
    std::fs::create_dir_all(&chat).unwrap();
    std::fs::write(chat.join("meta.json"), serde_json::json!({ "schemaVersion": 1, "cwd": other_case(&root.display().to_string()) }).to_string()).unwrap();
    assert_eq!(crate::cursor_store::chat_hash(&base, &root), theirs, "Cursor Agent: the screen's own folder for {}", root.display());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_name_that_is_the_other_case_of_the_drive_letter_is_made_by_flipping_the_first_letter() {
    assert_eq!(other_case("C--Users-me-proj"), "c--Users-me-proj");
    assert_eq!(other_case("--c--work--"), "--C--work--");
    assert_eq!(other_case(r"D:\work\app"), r"d:\work\app");
}
