//! Whether a chat keeps the files at each turn is asked with the folder it works in (`build59_project_settings`): a project may say its
//! own `checkpoints`, and the general switch holds in every other folder. Nothing is kept here: it is the question that is tested.

use super::*;
use crate::config::Config;

#[cfg_attr(windows, ignore = "the test writes the folder's Windows path into a TOML key as raw text, where its backslashes read as escapes and the file does not parse")]
#[test]
fn a_chat_keeps_the_files_as_the_project_of_its_folder_says_and_as_the_general_switch_says_elsewhere() {
    let base = crate::os_fs::canonical(&std::env::temp_dir()).unwrap().join(format!("cursio-acp-keep-by-folder-{}", std::process::id()));
    let (project, other) = (base.join("project"), base.join("other"));
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let keeps = |config: &Config, folder: &Path| checkpoints_in(config, folder).is_some();
    // The general switch is not said (a chat keeps them) and the project turns them off.
    let config = Config::parse(&format!("[projects.\"{}\"]\ncheckpoints = false\n", project.display())).unwrap();
    assert!(!keeps(&config, &project) && !keeps(&config, &project.join("src")), "the project's own, and a folder in it");
    assert!(keeps(&config, &other), "the general one holds elsewhere");
    // The general switch is off and the project turns them on.
    let config = Config::parse(&format!("checkpoints = false\n\n[projects.\"{}\"]\ncheckpoints = true\n", project.display())).unwrap();
    assert!(keeps(&config, &project) && !keeps(&config, &other));
    // The limits are the config's, in the project's folder as in any other.
    let config = Config::parse(&format!("checkpoints_max_files = 7\n\n[projects.\"{}\"]\ncheckpoints = true\n", project.display())).unwrap();
    assert_eq!(checkpoints_in(&config, &project).map(|limits| limits.max_files), Some(7));
    let _ = std::fs::remove_dir_all(&base);
}
