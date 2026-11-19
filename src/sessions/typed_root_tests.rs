//! The folder of a project, typed as a prompt completes it (`cursio sessions --root .\proj\`): with a separator at its end, two of them, a `.` after it, or a doubled one in
//! it. It is the one place, and the folder that an agent made for its sessions is named after the place without them, so the sessions of the project are listed all the same.

use super::project_bound_tests::{claude_file, folder, homes_in, omp_file};
use super::*;

/// The same place written in the ways that a person types it. A Windows prompt completes a folder with a `\`, a Unix one with a `/`, and the places are the same ones for a
/// program that compares them as paths (`Path` takes no notice of a separator at the end, of a doubled one, or of a `.` after it).
fn spellings(root: &Path) -> Vec<(&'static str, PathBuf)> {
    let (text, sep) = (root.display().to_string(), std::path::MAIN_SEPARATOR);
    let (parent, name) = (root.parent().unwrap().display().to_string(), root.file_name().unwrap().to_str().unwrap().to_string());
    vec![
        ("a separator at its end", PathBuf::from(format!("{text}{sep}"))),
        ("two separators at its end", PathBuf::from(format!("{text}{sep}{sep}"))),
        ("a dot after the last separator", PathBuf::from(format!("{text}{sep}."))),
        ("a doubled separator in it", PathBuf::from(format!("{parent}{sep}{sep}{name}"))),
    ]
}

#[test]
fn the_sessions_of_a_project_are_listed_for_its_folder_typed_with_a_separator_at_its_end_a_doubled_one_or_a_dot() {
    let dir = folder("typed-root");
    let (now, root) = (SystemTime::now(), dir.join("proj"));
    std::fs::create_dir_all(&root).unwrap();
    let homes = homes_in(&dir);
    claude_file(&homes.claude, &root, "c-1", "asked in claude", 30, now);
    omp_file(&homes.omp, &root, "o-1", "asked in omp", 40, now);
    let ids = |typed: &Path| {
        let mut ids: Vec<String> = earlier(typed, &homes, usize::MAX, now).into_iter().map(|past| past.id).collect();
        ids.sort();
        ids
    };
    assert_eq!(ids(&root), ["c-1", "o-1"], "the folder as it is");
    for (how, typed) in spellings(&root) {
        assert_eq!(ids(&typed), ["c-1", "o-1"], "the folder typed with {how}: {}", typed.display());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
