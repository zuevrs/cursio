//! Tests only: `--dry-run` of the writers that change a file of an agent (`install::change`) says what the real run will say. It used to say
//! "would change" of a file that the real run refuses (a link to nowhere, a file that its owner made read only), and a person who had
//! looked at what would happen was then refused by the very command that they had looked at.

use super::states::links_allowed;
use crate::os_fs::symlink;

use crate::testkit::install::change;
use crate::testkit::scratch::Scratch;

fn says(done: Result<crate::install::Done, String>) -> Option<String> {
    done.err()
}

#[test]
fn a_dry_run_of_a_link_to_nowhere_is_refused_in_the_words_of_the_real_run() {
    if !links_allowed() {
        eprintln!("NOT RUN: no right to make a symbolic link here");
        return;
    }
    let scratch = Scratch::new("agent-files-dry-link");
    let home = scratch.create().to_path_buf();
    let link = home.join("settings.json");
    let nowhere = home.join("gone").join("settings.json");
    symlink(&nowhere, &link).unwrap();
    let edit = |_: Option<&str>| -> Result<Option<String>, String> { Ok(Some("{}\n".to_string())) };

    let dry = says(change(&link, true, edit));
    let real = says(change(&link, false, edit));
    assert!(real.as_deref().is_some_and(|why| why.contains("is a link to a file that is not there")), "{real:?}");
    assert_eq!(dry, real, "the dry run and the real run do not say the same");
    assert!(!nowhere.exists(), "something was made where the link points");
}

#[test]
fn a_dry_run_of_a_read_only_file_is_refused_in_the_words_of_the_real_run_when_there_is_something_to_change_and_not_when_there_is_not() {
    let scratch = Scratch::new("agent-files-dry-readonly");
    let home = scratch.create().to_path_buf();
    let file = home.join("settings.json");
    let text = "{\n  \"model\": \"opus\"\n}\n";
    std::fs::write(&file, text).unwrap();
    crate::os_fs::set_mode(&file, 0o444).unwrap();
    let edit = |_: Option<&str>| -> Result<Option<String>, String> { Ok(Some("{\n  \"model\": \"sonnet\"\n}\n".to_string())) };
    let nothing = |_: Option<&str>| -> Result<Option<String>, String> { Ok(None) };

    let dry = says(change(&file, true, edit));
    let real = says(change(&file, false, edit));
    assert!(real.as_deref().is_some_and(|why| why.contains("is read only")), "{real:?}");
    assert_eq!(dry, real, "the dry run and the real run do not say the same");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "a read-only file was changed");

    // Nothing to change: a file that is read only is no trouble to either.
    assert_eq!(says(change(&file, true, nothing)), None);
    assert_eq!(says(change(&file, false, nothing)), None);
}

#[test]
fn a_dry_run_of_a_link_into_another_folder_reads_where_the_link_points_and_changes_nothing() {
    if !links_allowed() {
        eprintln!("NOT RUN: no right to make a symbolic link here");
        return;
    }
    let scratch = Scratch::new("agent-files-dry-through");
    let home = scratch.create().to_path_buf();
    let theirs = home.join("dotfiles").join("settings.json");
    std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    std::fs::write(&theirs, "{}\n").unwrap();
    let link = home.join("settings.json");
    symlink(&theirs, &link).unwrap();
    let edit = |text: Option<&str>| -> Result<Option<String>, String> {
        assert_eq!(text, Some("{}\n"), "the dry run did not read the file that the link points at");
        Ok(Some("{\n  \"a\": 1\n}\n".to_string()))
    };
    let told = change(&link, true, edit).ok().map(|done| done.says(&link, "did", "nothing"));
    // Mended to the new fact: one line `becomes` three, and no longer `1 lines become 3`.
    assert!(told.is_some_and(|words| words.contains("1 line becomes 3")), "the dry run did not say what it would change");
    assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "{}\n");
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
}

#[test]
fn a_dry_run_says_its_verb_by_the_count_of_the_lines_it_began_with() {
    // The counts where a rule for plurals goes wrong: none, the one count that takes the one form, and two, five, eleven and twenty-one.
    for (before, said) in [(0, "0 lines become 3"), (1, "1 line becomes 3"), (2, "2 lines become 3"), (5, "5 lines become 3"), (11, "11 lines become 3"), (21, "21 lines become 3")] {
        let words = crate::install::Done::Would(Some((before, 3))).says(std::path::Path::new("settings.json"), "did", "nothing");
        assert!(words.ends_with(&format!(": {said} (nothing was written)")), "{before}: {words}");
    }
}
