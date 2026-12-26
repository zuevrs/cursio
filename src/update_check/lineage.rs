//! A path can name a different installation by the time the update card is used.
//! Remember the directory and its program before any background work starts.
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Origin {
    folder: (u64, u64),
    program: (u64, u64),
    relative: std::path::PathBuf,
    size: u64,
    modified: std::time::SystemTime,
}

fn identity(path: &Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let meta = path.symlink_metadata().ok()?;
        Some((meta.dev(), meta.ino()))
    }
    #[cfg(windows)]
    {
        crate::os_query::file_identity(path)
    }
}

impl Origin {
    pub(crate) fn read(folder: &Path, program: &Path) -> Option<Self> {
        let meta = program.symlink_metadata().ok()?;
        let relative = program.strip_prefix(folder).ok()?;
        let mut parents = program.ancestors().skip(1).take_while(|path| path.starts_with(folder));
        if !meta.is_file() || !parents.all(|path| path.symlink_metadata().is_ok_and(|meta| meta.is_dir())) {
            return None;
        }
        Some(Self { folder: identity(folder)?, program: identity(program)?, relative: relative.into(), size: meta.len(), modified: meta.modified().ok()? })
    }

    pub(crate) fn program_in(&self, folder: &Path) -> std::path::PathBuf {
        folder.join(&self.relative)
    }

    pub(crate) fn same_folder(&self, path: &Path) -> bool {
        identity(path) == Some(self.folder) && path.symlink_metadata().is_ok_and(|meta| meta.is_dir())
    }

    pub(crate) fn matches(&self, folder: &Path, program: &Path) -> bool {
        Self::read(folder, program).as_ref() == Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_the_original_can_resume_after_a_move() {
        let area = crate::testkit::scratch::Scratch::new("update-origin");
        let root = area.create();
        for relative in ["Éditeur.app/Contents/MacOS/editor", "Programs & apps/3.2.7-beta.8/editor.exe"] {
            let (name, suffix) = relative.split_once('/').unwrap();
            let folder = root.join(name);
            let exe = folder.join(suffix);
            fs::create_dir_all(exe.parent().unwrap()).unwrap();
            fs::write(&exe, b"build").unwrap();
            let origin = Origin::read(&folder, &exe).unwrap();
            let moved = folder.with_extension("elsewhere");
            fs::rename(&folder, &moved).unwrap();
            assert!(origin.matches(&moved, &origin.program_in(&moved)));
            assert!(origin.same_folder(&moved));
            fs::create_dir_all(exe.parent().unwrap()).unwrap();
            fs::write(&exe, b"build").unwrap();
            assert!(!origin.matches(&folder, &exe));
            fs::rename(&folder, folder.with_extension("other")).unwrap();
            fs::rename(&moved, &folder).unwrap();
            assert!(origin.matches(&folder, &exe));
            fs::write(&exe, b"a later build in the same file").unwrap();
            assert!(!origin.matches(&folder, &exe));
            fs::rename(&exe, exe.with_extension("saved")).unwrap();
            fs::write(&exe, b"build").unwrap();
            assert!(!origin.matches(&folder, &exe));
        }
    }
}
