//! The folders that a Thread was started with besides the one it works in (`Add folder…`, which puts `--add-dir FOLDER` among the words of the line that starts the Thread):
//! read back from that line, so that the head of the Thread and the tip of its path can name them. They live as long as the Thread does: the line of a Thread that goes back to an
//! earlier session has none, and so has a pane that the server held, as the folders are the Thread's and of no other (`agents::fresh_chat_command`).
//!
//! A folder is named by its last word (`docs`), and where two of them end in the same word each is named by its path as the head says a folder (`~/work/docs`), so that no two
//! names are the same.

use std::path::{Path, PathBuf};

/// The folders that `command` names with `--add-dir` among Cursio's own words (before the ` -- ` that begins the agent), in the order that they stand and each once. A line that is not
/// a chat of Cursio's, one with no such word and one whose words cannot be split (a quote that is never closed) have none.
pub fn in_line(command: &str) -> Vec<PathBuf> {
    if crate::agents::acp_command_of(command).is_none() {
        return Vec::new();
    }
    let at = command.find(" -- ").unwrap_or(command.len());
    let Some(words) = crate::vendors::hermes_hooks::command_words(&command[..at]) else {
        return Vec::new();
    };
    let mut folders: Vec<PathBuf> = Vec::new();
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        let named = if word == "--add-dir" { words.next() } else { word.strip_prefix("--add-dir=").map(str::to_string) };
        if let Some(folder) = named.filter(|folder| !folder.is_empty()).map(PathBuf::from)
            && !folders.contains(&folder)
        {
            folders.push(folder);
        }
    }
    folders
}

/// The last word of a folder, or the folder itself where it has none (the root).
fn last_word(folder: &Path) -> String {
    folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// A folder as the head says one: `~` for the home folder and `~/` and the rest under it, the whole path elsewhere.
fn shown(folder: &Path) -> String {
    if let Some(home) = crate::procinfo::home()
        && let Ok(rest) = folder.strip_prefix(&home)
    {
        return if rest.as_os_str().is_empty() { "~".to_string() } else { crate::os_paths::tilde_form(rest) };
    }
    folder.display().to_string()
}

/// What each folder is called, in the order given: its last word, or its path where another folder of the list ends in the same word.
pub fn names(folders: &[PathBuf]) -> Vec<String> {
    folders
        .iter()
        .map(|folder| {
            let word = last_word(folder);
            if folders.iter().filter(|other| last_word(other) == word).count() > 1 { shown(folder) } else { word }
        })
        .collect()
}

/// The folder of the head's quiet line with the names of the added folders after it (`~/projects/alpha + docs, tools`): the folder alone where none was added, and none where the Thread
/// has no folder to say. The head cuts it to the room it has, and what it had no room for is the tile's tooltip, so the names are there when the line is cut.
pub fn head_place(place: Option<String>, folders: &[PathBuf]) -> Option<String> {
    let place = place?;
    if folders.is_empty() {
        return Some(place);
    }
    Some(format!("{place} + {}", names(folders).join(", ")))
}

/// The part of the tip of the Thread's path that names the added folders, none where there are none.
pub fn tip_words(folders: &[PathBuf]) -> Option<String> {
    if folders.is_empty() {
        return None;
    }
    let names = names(folders);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    Some(tr_f!("Also works in {folders}", folders = crate::firstrun::and_list(&names)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders(of: &[&str]) -> Vec<PathBuf> {
        of.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn the_folders_of_a_start_line_are_the_words_after_each_add_dir_before_the_agent() {
        let line = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --add-dir /w/docs --add-dir '/w/my tools' -- claude --add-dir /w/not-ours";
        assert_eq!(in_line(line), folders(&["/w/docs", "/w/my tools"]), "the agent's own words after the `--` are the agent's, not ours");
    }

    #[test]
    fn the_equals_form_counts_and_a_folder_named_twice_is_one() {
        let line = "\"$CURSIO_BIN\" acp --add-dir=/w/docs --add-dir /w/docs --add-dir /w/more -- claude";
        assert_eq!(in_line(line), folders(&["/w/docs", "/w/more"]));
    }

    #[test]
    fn a_line_that_is_no_chat_of_cursios_or_cannot_be_split_has_none() {
        assert!(in_line("claude --add-dir /w/docs").is_empty(), "a plain program's flag is not a folder that was given to a Thread");
        assert!(in_line("\"$CURSIO_BIN\" acp --add-dir '/w/docs -- claude").is_empty(), "a quote that is never closed");
        assert!(in_line("\"$CURSIO_BIN\" acp -- claude").is_empty());
        assert!(in_line("").is_empty());
        assert!(in_line("\"$CURSIO_BIN\" acp --add-dir -- claude").is_empty(), "a flag with no folder after it names none");
    }

    #[test]
    fn what_with_extra_folders_writes_is_what_in_line_reads_back() {
        let given = folders(&["/w/docs", "/w/my tools", "/w/it's here"]);
        let line = crate::agents::with_extra_folders("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude", &given);
        assert_eq!(in_line(&line), given, "{line}");
    }

    #[test]
    fn a_folder_is_named_by_its_last_word_and_two_that_end_alike_by_their_paths() {
        assert_eq!(names(&folders(&["/w/docs", "/w/tools/"])), ["docs", "tools"]);
        assert_eq!(names(&folders(&["/a/docs", "/b/docs", "/b/tools"])), ["/a/docs", "/b/docs", "tools"]);
        assert_eq!(names(&folders(&["/"])), ["/"], "the root has no last word and is named as it is");
    }

    #[test]
    fn the_head_says_the_names_after_the_folder_and_nothing_where_none_were_added() {
        assert_eq!(head_place(Some("~/projects/alpha".to_string()), &[]).as_deref(), Some("~/projects/alpha"));
        assert_eq!(head_place(Some("~/projects/alpha".to_string()), &folders(&["/w/docs", "/w/tools"])).as_deref(), Some("~/projects/alpha + docs, tools"));
        assert_eq!(head_place(None, &folders(&["/w/docs"])), None, "a Thread with no folder of its own has no place to put them after");
    }

    #[test]
    fn the_tip_names_them_all_and_says_nothing_where_there_are_none() {
        assert_eq!(tip_words(&[]), None);
        let said = tip_words(&folders(&["/w/docs", "/w/tools", "/w/notes"])).expect("a tip");
        for name in ["docs", "tools", "notes"] {
            assert!(said.contains(name), "{said}");
        }
    }
}
