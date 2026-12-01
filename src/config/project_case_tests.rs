//! The table of a project is held for its folder where the key writes the folder in the other case of its name, on Windows: the disk does not tell the cases apart there, and no inode
//! says that two spellings are one folder (`project::identity` has none), so the words of the two are what is compared, as `os_fs::same_place` compares them.

use super::*;
use crate::atomic_file::kit;
use std::path::Path;

#[test]
fn a_table_written_in_the_other_case_of_its_folder_holds_for_the_folder_on_windows() {
    let base = crate::os_fs::canonical(kit::folder("proj-case")).unwrap();
    let real = base.join("Real");
    std::fs::create_dir_all(real.join("src")).unwrap();
    std::fs::create_dir_all(base.join("Real-two")).unwrap();
    let typed = real.display().to_string();
    let holds = |config: &Config, dir: &Path| config.for_folder_at(dir, Some(&base)).project_key().is_some();
    for key in [typed.to_lowercase(), typed.to_uppercase(), typed.replace('\\', "/").to_lowercase(), format!("{}\\", typed.to_lowercase())] {
        let config = Config::parse(&format!("[projects.\"{}\"]\nchat_tools = \"none\"\n", crate::testkit::in_toml(Path::new(&key)))).unwrap();
        assert!(holds(&config, &real) && holds(&config, &real.join("src")), "{key}: the folder, and what is below it, are the project");
        assert!(!holds(&config, &base.join("Real-two")) && !holds(&config, &base), "{key}: a folder that is named alike, and the one above it, are not");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The same disk that holds a table for the folder in the other case holds the home folder in it too: a key that writes the home folder in the other case is the home folder, which is no
/// project and whose table would be the table of every pane below it. A Unix has two folders where the cases differ, and the key in the other case is another folder there, a project.
#[test]
fn the_home_folder_is_no_project_in_whatever_case_a_key_writes_it() {
    let home = crate::os_fs::canonical(kit::folder("proj-case-home")).unwrap();
    let typed = home.display().to_string();
    for key in [typed.clone(), typed.to_lowercase(), typed.to_uppercase(), typed.replace('\\', "/").to_lowercase(), format!("{}\\", typed.to_uppercase())] {
        let table = format!("[projects.\"{}\"]\nchat_tools = \"none\"\n", crate::testkit::in_toml(Path::new(&key)));
        let value: toml::Value = toml::from_str(&table).unwrap();
        let projects = super::project::Projects::read(value.get("projects"), Some(&home));
        let is_home = cfg!(windows) || key.trim_end_matches('\\') == typed;
        assert_eq!(projects.is_empty(), is_home, "{key}: {:?}", projects.problems);
        assert_eq!(projects.problems.len(), usize::from(is_home), "{key}: {:?}", projects.problems);
    }
    let _ = std::fs::remove_dir_all(&home);
}
