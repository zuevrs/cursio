//! What a person says about a project beside the settings that may differ (`config/project.rs`, `About`): the name it is drawn by, the logo before the name, and whether Cursio left it
//! out of its lists. They are the project's own table (`[projects."/folder"]`, keys `name`, `logo`, `removed`), read as the other keys of it are: what is wrong with one key is told and
//! does not take the others with it; a folder that has no table, or says none of them, is drawn by its folder's name, as it always was.

use super::project::{self, About};
use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{self, Pick};
use std::path::{Path, PathBuf};
use unicode_segmentation::UnicodeSegmentation;

/// A folder of the test's own, spelled as the disk has it.
fn place(name: &str) -> PathBuf {
    crate::os_fs::canonical(kit::folder(name)).unwrap()
}

/// The folder as the text of the file writes it between double quotes.
fn written(folder: &Path) -> String {
    crate::testkit::in_toml(folder)
}

fn parsed(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|error| panic!("{error}\n{text}"))
}

#[test]
fn a_project_is_drawn_by_the_name_and_the_logo_its_table_gives_it_and_by_its_folder_where_it_gives_none() {
    let (given, plain, other) = (place("about-given"), place("about-plain"), place("about-other"));
    let text = format!(
        "[projects.\"{}\"]\nname = \"  Daily pages  \"\nlogo = \"\u{1f680}\"\n\n[projects.\"{}\"]\ncheckpoints = false\nchat_tools = \"read\"\n",
        written(&given),
        written(&plain)
    );
    let config = parsed(&text);
    assert_eq!(config.project_name(&given), "Daily pages", "the name is what was typed, without the spaces round it");
    assert_eq!(config.project_logo(&given), Some("\u{1f680}"));
    assert_eq!(config.project_label(&given), "\u{1f680} Daily pages", "the logo stands before the name");
    assert_eq!(config.project_about(&given), About { name: Some("Daily pages".into()), logo: Some("\u{1f680}".into()), removed: false });
    // What gave no name is drawn as it always was: by its folder, with no logo.
    for folder in [&plain, &other] {
        assert_eq!(config.project_name(folder), crate::projects::name_of(folder), "{folder:?}");
        assert_eq!(config.project_logo(folder), None);
        assert_eq!(config.project_label(folder), crate::projects::name_of(folder));
        assert_eq!(config.project_about(folder), About::default());
    }
    // A name is the project's own: the folders under it are not it.
    assert_eq!(config.project_name(&given.join("src")), "src");
    // A name with no logo, a logo with no name.
    let name_only = parsed(&format!("[projects.\"{}\"]\nname = \"Notes\"\n", written(&given)));
    assert_eq!(name_only.project_label(&given), "Notes");
    let logo_only = parsed(&format!("[projects.\"{}\"]\nlogo = \"N\"\n", written(&given)));
    assert_eq!(logo_only.project_label(&given), format!("N {}", crate::projects::name_of(&given)));
    // No table at all: nothing is looked at, and every folder is its own name.
    assert_eq!(Config::default().project_label(&given), crate::projects::name_of(&given));
    assert!(Config::default().projects_removed().is_empty());
}

#[test]
fn a_name_a_logo_or_a_removal_that_is_wrong_is_told_and_left_out_and_never_takes_the_rest_of_the_file_down() {
    let folder = place("about-wrong");
    let text = format!(
        "chat_tools = \"read\"\n\n[projects.\"{}\"]\nname = 5\nlogo = \"\"\nremoved = \"yes\"\ncheckpoints = false\n",
        written(&folder)
    );
    let config = parsed(&text);
    assert_eq!(config.project_about(&folder), About::default(), "a key that is wrong is the folder's own way");
    assert_eq!(config.project_label(&folder), crate::projects::name_of(&folder));
    assert!(!config.project_removed(&folder));
    assert_eq!(config.chat_tools(), ChatTools::Read, "the general settings of the file hold");
    assert!(config.for_folder(&folder).is_set(project::Key::Checkpoints), "the other keys of the table hold");
    let told = config.projects.problems.join("\n");
    for key in ["name", "logo", "removed"] {
        assert!(told.contains(&format!(".{key} ")), "`{key}` is not told: {told}");
    }
    assert!(!told.contains("not a setting that a project can change"), "name, logo and removed are keys of a project: {told}");
    // A name of a line that is too long is cut at the most; one with a line break in it is no name.
    let long = "x".repeat(project::NAME_MOST + 25);
    let cut = parsed(&format!("[projects.\"{}\"]\nname = \"{long}\"\nlogo = \"abcdefghij\"\n", written(&folder)));
    assert_eq!(cut.project_name(&folder).graphemes(true).count(), project::NAME_MOST);
    assert_eq!(cut.project_logo(&folder).unwrap().graphemes(true).count(), project::LOGO_MOST);
    let broken = parsed(&format!("[projects.\"{}\"]\nname = \"two\\nlines\"\n", written(&folder)));
    assert_eq!(broken.project_name(&folder), crate::projects::name_of(&folder));
}

#[test]
fn a_project_that_says_it_is_taken_out_is_in_the_list_of_the_taken_out_and_one_that_says_no_is_not() {
    let (gone, kept, said_no) = (place("about-gone"), place("about-kept"), place("about-no"));
    let config = parsed(&format!(
        "[projects.\"{}\"]\nremoved = true\nname = \"Old\"\n\n[projects.\"{}\"]\nname = \"Kept\"\n\n[projects.\"{}\"]\nremoved = false\n",
        written(&gone),
        written(&kept),
        written(&said_no)
    ));
    assert!(config.project_removed(&gone) && !config.project_removed(&kept) && !config.project_removed(&said_no));
    assert_eq!(config.projects_removed(), vec![gone.clone()]);
    // A project that was taken out keeps its name: putting it back gives it as it was.
    assert_eq!(config.project_name(&gone), "Old");
}

#[test]
fn what_is_written_for_the_name_the_logo_and_the_removal_goes_in_the_projects_table_and_the_folders_own_way_is_the_key_taken_out() {
    let folder = place("about-write").display().to_string();
    let text = "# my config\ntheme = \"dark\"\n";
    let named = config_edit::apply(text, &Pick::ProjectName(folder.clone(), Some("  Daily pages ".into())).changes()).unwrap();
    let marked = config_edit::apply(&named, &Pick::ProjectLogo(folder.clone(), Some("\u{1f680}".into())).changes()).unwrap();
    let taken = config_edit::apply(&marked, &Pick::ProjectRemoved(folder.clone(), true).changes()).unwrap();
    assert!(taken.starts_with(text), "what the file said before is left as it was:\n{taken}");
    let back = parsed(&taken);
    let at = Path::new(&folder);
    assert_eq!(back.project_about(at), About { name: Some("Daily pages".into()), logo: Some("\u{1f680}".into()), removed: true }, "{taken}");
    // Each key goes by itself, and the table goes with the last one: the file is as it was.
    let listed = config_edit::apply(&taken, &Pick::ProjectRemoved(folder.clone(), false).changes()).unwrap();
    assert!(!parsed(&listed).project_removed(at) && parsed(&listed).project_name(at) == "Daily pages");
    let unmarked = config_edit::apply(&listed, &Pick::ProjectLogo(folder.clone(), None).changes()).unwrap();
    assert_eq!(parsed(&unmarked).project_logo(at), None);
    let bare = config_edit::apply(&unmarked, &Pick::ProjectName(folder.clone(), None).changes()).unwrap();
    assert_eq!(bare, text, "with its last key out the table is gone, and the file is what it was");
    // A name of nothing but spaces is no name: it takes the key out.
    let blank = config_edit::apply(&named, &Pick::ProjectName(folder, Some("   ".into())).changes()).unwrap();
    assert_eq!(blank, text);
}

#[test]
fn the_keys_a_person_says_of_a_project_are_three_each_with_a_reason_and_none_of_them_is_a_setting_that_may_differ() {
    assert_eq!(project::ABOUT.len(), 3);
    for (key, reason) in project::ABOUT {
        assert!(!reason.is_empty(), "`{key}` has no reason");
        assert!(
            project::ALLOWED.iter().all(|row| row.name != key || !row.table.is_empty()),
            "`{key}` is a fact about the project, and not one of the settings that may differ: it is not on the list of those"
        );
    }
}
