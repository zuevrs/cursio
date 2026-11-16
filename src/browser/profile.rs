//! Where the person's own browsing is kept, apart from the agent's. The agent's Chromium has a profile folder of its own (`browser::profile_dir`, under `browser/` in the data folder) and
//! nothing the person does in the native page goes into it; the native page's logins live in the system's store, named after THIS folder (`native::model::store_identifier`), and the
//! pages visited are a file in it. A copy of Cursio with a data folder of its own (a trial window, a test) has a folder, a store and a history of its own.

use std::path::PathBuf;

/// The folder: `person-web` in the data folder, a sibling of `browser/` and never inside it.
pub fn root() -> PathBuf {
    crate::config::data_dir().join("person-web")
}

/// The file of the pages visited.
pub fn history_file() -> PathBuf {
    root().join("history.json")
}

/// The folder, made if it was not there and, where the system keeps modes (not Windows, whose per-user folders are the person's alone), closed to everyone but the person (0700) even
/// when it was made earlier with the default.
pub fn ensure() -> std::io::Result<PathBuf> {
    let root = root();
    std::fs::create_dir_all(&root)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_persons_folder_is_beside_the_agents_and_never_inside_it() {
        let agent = crate::config::data_dir().join("browser");
        assert!(!root().starts_with(&agent), "{:?} is inside {:?}", root(), agent);
        assert!(!agent.starts_with(root()), "{:?} is inside {:?}", agent, root());
        assert_eq!(history_file().parent(), Some(root().as_path()));
    }

    #[test]
    fn the_folder_is_made_for_the_person_alone() {
        let made = ensure().expect("the folder is made");
        assert!(made.is_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&made).expect("it is there").permissions().mode() & 0o777;
            assert_eq!(mode & 0o077, 0, "{mode:o}");
        }
    }
}
