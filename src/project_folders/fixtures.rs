//! Tests only: Projects and folders made on a scratch disk, with the data folder of the test beside them.

use super::{Folder, Store};
use std::path::{Path, PathBuf};

/// A scratch place with a Project in it (`shop/app`, a folder with a `.git`), folders of its own to add beside it, and the file of the folders in a data folder of its own.
pub struct Scene {
    /// The scratch folder, as the system really has it (`/var` on this Mac is a link to `/private/var`).
    pub top: PathBuf,
    /// The folder of the Project.
    pub project: PathBuf,
}

impl Scene {
    pub fn new(tag: &str) -> Scene {
        let top = crate::os_fs::canonical(crate::testkit::scratch::fresh(&format!("project-folders-{tag}"))).unwrap();
        let project = top.join("shop").join("app");
        std::fs::create_dir_all(project.join(".git")).unwrap();
        Scene { top, project }
    }

    /// A folder `name` (a path under the scratch place, `shop/web` or `elsewhere/api`), made with a file in it, and its real place.
    pub fn folder(&self, name: &str) -> PathBuf {
        let place = self.top.join(name);
        std::fs::create_dir_all(&place).unwrap();
        std::fs::write(place.join("README"), format!("the folder {name}\n")).unwrap();
        place
    }

    /// The file of the folders of this test.
    pub fn file(&self) -> PathBuf {
        super::file::place_in(&self.top.join("data"))
    }

    pub fn store(&self) -> Store {
        Store::at(self.file()).with_clock(|| 1_000)
    }

    /// The folders that the Project keeps now, as the file says.
    pub fn kept(&self) -> Vec<Folder> {
        self.store().read().folders_of("", &self.project).to_vec()
    }

    /// Adds `name` to the Project and says the folder that was added.
    pub fn add(&self, name: &str) -> Folder {
        self.store().add("", &self.project, &self.folder(name), None).unwrap_or_else(|fault| panic!("{name} was not added: {fault:?}"))
    }
}

/// Another name for the folder `to`: a link at `from` that leads to it.
#[cfg(unix)]
pub fn link(to: &Path, from: &Path) {
    std::os::unix::fs::symlink(to, from).unwrap();
}

/// A folder that stands where `place` stood and is not the one that stood there: made first under another name, so that the two never had the same number, then put in the place that was left.
pub fn replace_by_another(place: &Path) {
    let other = place.with_file_name(format!("{}-other", place.file_name().unwrap().to_string_lossy()));
    std::fs::create_dir_all(&other).unwrap();
    std::fs::remove_dir_all(place).unwrap();
    std::fs::rename(&other, place).unwrap();
}
