//! What the window says when a plugin was updated or rolled back (b407, i8 c): where the plugin stands now, in a name a person knows.
//!
//! The toast used to say `Updated notes to a1b2c3d` and, for a plugin that was copied from a folder, `Updated notes to folder` and
//! `Rolled back notes to folder`: the word the record keeps where a folder has no revision (`plugin_install::FOLDER_REV`) was printed as if it
//! were one. A revision of git is not a name; the branch or tag that the record follows is, and for a folder it is the folder's own name.
//! The command line says the same thing in its own words (`plugin_cmd::update_line`, `rollback_line`).

use crate::plugin_install::FOLDER_REV;
use crate::plugin_proto::{PluginSource, short_rev, shown};

/// The most letters of a branch, a tag or a folder's name that the toast shows: the record is a file, and a toast is one line.
const NAME_AT_MOST: usize = 40;

/// The folder that a plugin was copied from, by the last part of its path, when the record says one.
fn folder_name(source: Option<&PluginSource>) -> Option<String> {
    let url = source?.url.trim();
    let name = std::path::Path::new(url).file_name()?.to_string_lossy();
    let name = shown(&name, NAME_AT_MOST);
    (!name.is_empty()).then_some(name)
}

/// The branch or the tag that the record follows, when it names one.
fn branch_name(source: Option<&PluginSource>) -> Option<String> {
    let name = shown(source?.reference.as_deref()?.trim(), NAME_AT_MOST);
    (!name.is_empty()).then_some(name)
}

/// The toast of an update that went through: the branch it follows with the revision beside it, the folder for a plugin that was copied from
/// one, and the revision alone where the record names no branch. `source` is the record after the update, `new_rev` the revision it came to.
pub fn updated(id: &str, source: Option<&PluginSource>, new_rev: &str) -> String {
    let new_rev = new_rev.trim();
    if new_rev == FOLDER_REV {
        return match folder_name(source) {
            Some(name) => tr_f!("Updated {id} from the folder {name}", id = id, name = name),
            None => tr_f!("Updated {id} from its folder", id = id),
        };
    }
    // The revision is git's hex where git wrote it and a file's word where it did not: it is made fit to be shown before it is cut.
    let cleaned = shown(new_rev, NAME_AT_MOST);
    let short = short_rev(&cleaned);
    match (branch_name(source), short.is_empty()) {
        (Some(branch), false) => tr_f!("Updated {id} to {branch} ({short})", id = id, branch = branch, short = short),
        (Some(branch), true) => tr_f!("Updated {id} to {branch}", id = id, branch = branch),
        (None, false) => tr_f!("Updated {id} to {short}", id = id, short = short),
        (None, true) => tr_f!("Updated {id}", id = id),
    }
}

/// The toast of a rollback that went through, from the record that was brought back: the revision it stands at and the branch that it is on,
/// the folder's name for a plugin that was copied from one (it has no revisions, only the version kept before the update).
pub fn rolled_back(id: &str, back_to: &PluginSource) -> String {
    let rev = back_to.rev.trim();
    if rev == FOLDER_REV {
        return match folder_name(Some(back_to)) {
            Some(name) => tr_f!("Rolled back {id} to the earlier version from the folder {name}", id = id, name = name),
            None => tr_f!("Rolled back {id} to the version from before the last update", id = id),
        };
    }
    let cleaned = shown(rev, NAME_AT_MOST);
    let short = short_rev(&cleaned);
    match (short.is_empty(), branch_name(Some(back_to))) {
        (false, Some(branch)) => tr_f!("Rolled back {id} to {short} on {branch}", id = id, short = short, branch = branch),
        (false, None) => tr_f!("Rolled back {id} to {short}", id = id, short = short),
        (true, _) => tr_f!("Rolled back {id}", id = id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(url: &str, reference: Option<&str>, rev: &str) -> PluginSource {
        PluginSource { url: url.to_string(), reference: reference.map(str::to_string), rev: rev.to_string(), ..PluginSource::default() }
    }

    #[test]
    fn an_update_from_git_says_the_branch_it_follows_and_the_revision_beside_it() {
        let git = record("https://example.com/me/notes.git", Some("main"), "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678");
        assert_eq!(updated("notes", Some(&git), &git.rev), "Updated notes to main (a1b2c3d)");
        let tagged = record("https://example.com/me/notes.git", Some("v1.2"), "0123456789abcdef");
        assert_eq!(updated("notes", Some(&tagged), &tagged.rev), "Updated notes to v1.2 (0123456)");
    }

    #[test]
    fn an_update_from_git_with_no_branch_in_its_record_says_the_revision_as_it_did() {
        let git = record("https://example.com/me/notes.git", None, "a1b2c3d4e5f60718");
        assert_eq!(updated("notes", Some(&git), &git.rev), "Updated notes to a1b2c3d");
        assert_eq!(updated("notes", None, "a1b2c3d4e5f60718"), "Updated notes to a1b2c3d");
        assert_eq!(updated("notes", None, "  "), "Updated notes");
    }

    #[test]
    fn an_update_of_a_plugin_from_a_folder_says_the_folders_name_and_never_the_word_folder_as_a_place() {
        let from = record("/Users/me/dev/my-notes", None, FOLDER_REV);
        let said = updated("notes", Some(&from), FOLDER_REV);
        assert_eq!(said, "Updated notes from the folder my-notes");
        assert!(!said.contains("to folder"), "{said}");
        // A record that names no place, or one whose path has no last part, still does not say `to folder`.
        assert_eq!(updated("notes", None, FOLDER_REV), "Updated notes from its folder");
        assert_eq!(updated("notes", Some(&record("/", None, FOLDER_REV)), FOLDER_REV), "Updated notes from its folder");
        assert_eq!(updated("notes", Some(&record("", None, FOLDER_REV)), FOLDER_REV), "Updated notes from its folder");
    }

    #[test]
    fn a_rollback_says_the_revision_on_its_branch_and_for_a_folder_the_folders_name() {
        let git = record("https://example.com/me/notes.git", Some("main"), "9f8e7d6c5b4a39281706f5e4d3c2b1a098765432");
        assert_eq!(rolled_back("notes", &git), "Rolled back notes to 9f8e7d6 on main");
        let bare = record("https://example.com/me/notes.git", None, "9f8e7d6c5b4a3928");
        assert_eq!(rolled_back("notes", &bare), "Rolled back notes to 9f8e7d6");
        let folder = record("/Users/me/dev/my-notes", None, FOLDER_REV);
        let said = rolled_back("notes", &folder);
        assert_eq!(said, "Rolled back notes to the earlier version from the folder my-notes");
        assert!(!said.contains("to folder"), "{said}");
        assert_eq!(rolled_back("notes", &record("", None, FOLDER_REV)), "Rolled back notes to the version from before the last update");
        assert_eq!(rolled_back("notes", &record("x", None, "")), "Rolled back notes");
    }

    #[test]
    fn a_name_that_a_file_gave_is_made_fit_to_be_shown_before_it_is_put_in_a_toast() {
        // The record is a file: a branch with a line break, a mark that turns the text round, or a folder with a very long name.
        let branch = "ma\nin\u{202e}x".to_string();
        let git = record("https://example.com/me/notes.git", Some(&branch), "a1b2c3d4e5f6");
        let said = updated("notes", Some(&git), &git.rev);
        assert!(!said.contains('\n') && !said.contains('\u{202e}'), "{said:?}");
        let long = format!("/work/{}", "d".repeat(500));
        let said = updated("notes", Some(&record(&long, None, FOLDER_REV)), FOLDER_REV);
        assert!(said.chars().count() < 100 && said.ends_with('\u{2026}'), "{said}");
    }

    #[test]
    fn a_revision_that_a_file_gave_is_made_fit_to_be_shown_before_it_is_cut_and_put_in_a_toast() {
        // The record is a file, and its revision is hex only where git wrote it: a line break, a bell or a mark that turns the text round must not reach the toast.
        let said = updated("notes", None, "a1b\n2c3\u{202e}d4e5");
        assert_eq!(said, "Updated notes to a1b 2c3");
        let git = record("https://example.com/me/notes.git", Some("main"), "9f8\u{7}e7d6c5b4a");
        assert_eq!(rolled_back("notes", &git), "Rolled back notes to 9f8 e7d on main");
    }
}
