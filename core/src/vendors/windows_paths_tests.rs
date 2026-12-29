//! Windows writes a place with a drive and `\`: the folder that an agent put in its own session file is read that way, and a place that a card
//! names with `/` below a folder is added a name at a time (build179 t1).

use super::*;
#[cfg(windows)]
use crate::sessions::Product;
#[cfg(windows)]
use crate::testkit::scratch::Scratch;

/// A session file of its own with these lines, and the folder that holds it.
#[cfg(windows)]
fn session_file(name: &str, lines: &[&str]) -> (Scratch, PathBuf) {
    let dir = Scratch::new(name);
    dir.create();
    let file = dir.join("session.jsonl");
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    (dir, file)
}

#[test]
#[cfg(windows)]
fn the_folder_that_claude_wrote_in_a_session_file_is_kept_when_it_starts_with_a_drive() {
    let (_dir, file) = session_file("claude-drive", &[r#"{"type":"user","cwd":"C:\\Users\\me\\proj","message":{"content":"hello"}}"#]);
    let head = claude::claude_head(&file).expect("a head");
    assert_eq!(head.cwd, Some(PathBuf::from(r"C:\Users\me\proj")));
    let (_dir, relative) = session_file("claude-relative", &[r#"{"type":"user","cwd":"proj\\app","message":{"content":"hello"}}"#]);
    assert_eq!(claude::claude_head(&relative).expect("a head").cwd, None, "a folder with no root is no full path");
}

#[test]
#[cfg(windows)]
fn the_folder_that_omp_wrote_in_a_session_file_is_kept_when_it_starts_with_a_drive() {
    let (_dir, file) = session_file("omp-drive", &[r#"{"type":"session","id":"abc","cwd":"D:\\work\\app"}"#]);
    let head = omp::omp_head(&file, Product::Omp).expect("a head");
    assert_eq!(head.id.as_deref(), Some("abc"));
    assert_eq!(head.cwd, Some(PathBuf::from(r"D:\work\app")));
}

#[test]
fn a_card_names_its_places_below_the_home_folder_with_one_kind_of_separator() {
    let home = if cfg!(windows) { Path::new(r"C:\Users\me") } else { Path::new("/home/me") };
    for id in all() {
        let card = id.spec();
        let mut places = vec![card.default_home_in(home)];
        places.extend(card.mcp_file_under_home(home));
        places.extend(card.own_places.iter().map(|rel| crate::os_paths::below(home, rel)));
        for place in places {
            assert!(place.starts_with(home), "{id:?}: {}", place.display());
            if cfg!(windows) {
                assert!(!place.to_string_lossy().contains('/'), "{id:?} names {} with two kinds of separator", place.display());
            }
        }
    }
}