//! The hook of an agent in a terminal keeps the files of a turn as the project of its folder says (`checkpoints`), and as the general
//! switch says in every other folder (`build59_project_settings`). No folder of these is there, so nothing is read or made: what the hook
//! tells is whether it went on (a folder that is no project is refused with `NotARepo`) or stood aside (`None`).

use super::*;

#[cfg_attr(windows, ignore = "the test writes the folder's Windows path into a TOML key as raw text, where its backslashes read as escapes and the file does not parse")]
#[test]
fn a_hook_keeps_the_files_where_the_project_of_the_folder_says_so_and_stands_aside_where_it_says_no() {
    let wait = Duration::from_secs(60);
    let base = std::env::temp_dir().join(format!("cursio-hook-by-folder-{}", std::process::id()));
    let (yes, no) = (base.join("yes"), base.join("no"));
    let tables = format!("[projects.\"{}\"]\ncheckpoints = true\n\n[projects.\"{}\"]\ncheckpoints = false\n", yes.display(), no.display());
    let went_on = |config: &Config, folder: &Path| hook_with(config, 7, folder.to_str(), Edge::Start, wait).is_some();
    // The general switch is off, as it is unless asked: only the project that says yes goes on.
    let general_off = Config::parse(&tables).unwrap();
    assert!(went_on(&general_off, &yes) && went_on(&general_off, &yes.join("src")), "the project that says yes, and a folder in it");
    assert!(!went_on(&general_off, &no) && !went_on(&general_off, &base.join("elsewhere")), "the project that says no, and a folder of none");
    // The general switch is on: every folder goes on, but one whose project says no.
    let general_on = Config::parse(&format!("checkpoints = true\n\n{tables}")).unwrap();
    assert!(went_on(&general_on, &base.join("elsewhere")) && went_on(&general_on, &yes), "the general switch, and the project's yes");
    assert!(!went_on(&general_on, &no.join("src")), "a folder in the project that says no");
}
