//! Which file a path that an agent named is, for the chips of the files that the field offers (`Files` over the field): ONE rule for drawing a chip, for asking the disk about it and for pressing it.
//! A path that is whole is itself. A path that is not is below the folder that the Thread works in and below no other: where the Thread has no folder that is a whole path (the one it said is not
//! there to be read as one, or none was said) the path names no file, and it is never read against the folder that Cursio was started in, which is no place of the Thread. A share or a device
//! of Windows that the folder is not on is no file of this computer, and the disk is not asked about it (`os_fs::is_far_from`). `turn::open_target`, which says which file an answer's chip or
//! link opens, refuses the same two.

use super::*;

/// The folder that a Thread works in, where it is a whole path: one that is empty or not whole is no folder, and nothing is read against it.
fn whole_folder(base: Option<&Path>) -> Option<&Path> {
    base.filter(|base| base.is_absolute())
}

/// The file that `said`, a path that an agent named, is for a Thread that works in `base`: the path itself where it is whole, and below `base` where it is not. None for words that name no file here: no
/// words, a path that is not whole where the Thread has no folder (or one that is not whole), a path that has a drive or a root and not both, and a share or a device of Windows that `base` is not on.
/// No disk is asked.
pub(in crate::chat_ui) fn file_named(said: &str, base: Option<&Path>) -> Option<PathBuf> {
    let said = said.trim();
    if said.is_empty() {
        return None;
    }
    let base = whole_folder(base);
    let path = Path::new(said);
    let whole = if path.is_absolute() {
        path.to_path_buf()
    } else if path.has_root() || matches!(path.components().next(), Some(std::path::Component::Prefix(_))) {
        // `\notes.md` and `C:notes.md` of Windows are read against the drive or the folder that the program was started in, whatever `join` of a folder makes of them.
        return None;
    } else {
        base?.join(path)
    };
    (!crate::os_fs::is_far_from(&whole, base)).then_some(whole)
}

/// The folder that the question about `whole` is asked under (`stuck_disk::files_among`): the folder of the Thread where the file is below it, so that all the files of a Thread are one place and
/// one question, and the folder that holds the file where it is not: a share that is gone holds the look at its own files and no other.
fn place_folder(whole: &Path, base: Option<&Path>) -> PathBuf {
    match base {
        Some(base) if crate::os_fs::is_within(whole, base) => base.to_path_buf(),
        _ => whole.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(whole).to_path_buf(),
    }
}

/// Which of `candidates`, paths that the agent named (whole, or from `base`), are files that are there: asked of the disk ONCE for all of them, the places of a look together, on threads of their own and
/// waited for one moment for all of them (`stuck_disk::files_among`), at each frame that draws the chips of the files it offers. A folder that does not answer has none of its files known to be
/// there, and a path that names no file here (`file_named`) is none that is there, and is not asked about.
pub(in crate::chat_ui) fn files_there(candidates: &[&str], base: Option<&Path>) -> Vec<bool> {
    let base = whole_folder(base);
    let mut groups: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    // Where the file of each candidate stands among the groups, for those that name one.
    let mut stands: Vec<Option<(usize, usize)>> = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        let Some(whole) = file_named(candidate, base) else {
            stands.push(None);
            continue;
        };
        let folder = place_folder(&whole, base);
        let group = match groups.iter().position(|(held, _)| *held == folder) {
            Some(group) => group,
            None => {
                groups.push((folder, Vec::new()));
                groups.len() - 1
            }
        };
        groups[group].1.push(whole);
        stands.push(Some((group, groups[group].1.len() - 1)));
    }
    if groups.is_empty() {
        return vec![false; candidates.len()];
    }
    let said = crate::stuck_disk::files_among("suggest", &groups, Path::is_file);
    stands.into_iter().map(|stand| stand.and_then(|(group, at)| said[group][at]).unwrap_or(false)).collect()
}
