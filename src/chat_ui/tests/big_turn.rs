//! What the card at the end of a turn that changed thousands of files costs: it is made again at every frame while it is in sight, so a
//! loop in it that runs once for each pair of files is a window that is slow at rest (2,000 files: 98 ms a frame, night_big_inputs). The tests
//! count what the work did, never time.

use super::*;

/// What `cursor::dirs_shown` says by its plain definition: the folder of a file, when another file has the same bare name.
fn plain_dirs_shown(paths: &[&str]) -> Vec<String> {
    let bare = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    paths
        .iter()
        .map(|path| {
            let name = bare(path);
            if paths.iter().filter(|other| bare(other) == name).count() > 1 { path[..path.len() - name.len()].to_string() } else { String::new() }
        })
        .collect()
}

#[test]
fn the_folders_that_tell_two_files_apart_are_found_with_one_look_at_each_name() {
    let paths: Vec<String> = (0..3_000).map(|n| format!("src/gen/dir_{}/file_{n}.rs", n % 50)).collect();
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    cursor::BARE_CALLS.with(|calls| calls.set(0));
    let shown = cursor::dirs_shown(&refs);
    let looked = cursor::BARE_CALLS.with(|calls| calls.get());
    assert!(shown.iter().all(String::is_empty), "no two of them have the same name");
    assert!(looked <= 2 * refs.len(), "{looked} names were taken out for {} paths: each was compared with every other", refs.len());
}

#[test]
fn the_folders_that_tell_two_files_apart_are_the_ones_the_plain_definition_gives() {
    // Every seventh file is called mod.rs and every eleventh lib.rs, each in a folder of its own; a few have no folder at all.
    let paths: Vec<String> = (0..400)
        .map(|n| match (n % 7, n % 11) {
            (0, _) => format!("src/part_{n}/mod.rs"),
            (_, 0) => format!("crates/c{n}/lib.rs"),
            _ if n % 13 == 0 => format!("note_{}.md", n % 3),
            _ => format!("src/file_{n}.rs"),
        })
        .collect();
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let shown = cursor::dirs_shown(&refs);
    assert_eq!(shown, plain_dirs_shown(&refs));
    assert!(shown.iter().any(|dir| dir == "src/part_0/") && shown.iter().any(|dir| dir.is_empty()), "the set has both kinds");
}
