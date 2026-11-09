//! The extension file that Cursio puts in an agent's folder (`plugins::write`, for pi and OpenCode): when the person keeps the agent's
//! folder in a repository of their dotfiles the file is a link, and it is a link after it is written again, with the extension in the
//! file that it points at: the way that every other file of an agent is written (`install::rewrite`), b55. Every file is in a folder
//! of the test's own.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;

#[cfg(unix)]
#[test]
fn a_link_at_the_extension_file_stays_a_link_and_the_file_it_points_at_has_the_extension() {
    for &which in Which::all() {
        let dir = kit::folder(&format!("plugins-links-{}", which.word()));
        let file = which.file_in(&dir);
        kit::links_stay_links(&file, b"// cursio-extension: 0\nold\n", || {
            let _ = write(&file, which.source());
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(unix)]
#[test]
fn a_file_that_is_not_there_is_made_with_the_usual_mode_and_the_folder_it_needs() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;
    let dir = kit::folder("plugins-plain");
    let file = Which::Pi.file_in(&dir);
    std::fs::write(dir.join("plain"), "x").unwrap();
    write(&file, Which::Pi.source()).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), Which::Pi.source());
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&file), mode(&dir.join("plain")), "the mode that a plain file is given, as it was");
    let left: Vec<_> = std::fs::read_dir(file.parent().unwrap()).unwrap().flatten().collect();
    assert_eq!(left.len(), 1, "no piece of the write is left beside it");
    let _ = std::fs::remove_dir_all(&dir);
}
