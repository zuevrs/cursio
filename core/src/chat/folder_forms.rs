//! The folder a Thread works in, in the texts in which an agent may write a path under it (b777, `fix189` t1).
//!
//! One folder has more than one text. A folder reached through a link is `/var/x/proj` to the window and `/private/var/x/proj` to an agent that asks the
//! system where it is (`getcwd`: Python's `os.getcwd()`, Node's `process.cwd()`, Rust's `current_dir()`: every link resolved), and an agent of omp's kind
//! writes the home folder as `~`. A row of a call says its file from the Thread's folder (`src/lib.rs`) when the path the agent said lies under ANY of
//! these texts, and says the whole path when it lies under none of them (`Forms::under`): the folder is left out of the words only where it is the Thread's.
//!
//! The disk is asked (`canonicalize`) ONCE for a folder, when the Thread is made or its folder changes (`ChatView::folder_forms_sync`, which asks it on a thread of its own and waits a blink: `stuck_disk`),
//! never for a row or a frame; `under` is a few comparisons of text and asks nothing. The words of a card that asks leave
//! (its title) are the agent's own and are never cut by this: they say what was asked. Since fix193 t2 (b818) the head of a diff of a row and the
//! first line of the block of such a card say their file from the folder too (`rich::head_file`, `ask_card::files_from_folder`): both said the agent's whole path,
//! the head cut it at its end and lost the name of the file, and the card said in its block the very words of its title.

use std::path::{Path, PathBuf};

/// The texts that name the folder of a Thread, each without a closing slash. `/` is none of them (every path would be under it and a whole path would be
/// told as a relative one), nor is a text that is no whole path. Cheap to keep and to ask: a Thread holds one and every row of its list asks it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Forms {
    texts: Vec<String>,
}

impl Forms {
    /// The forms of the folder that a Thread works in. `words` is what its engine said (`~/proj`), `folders` the folders of the disk that name where it
    /// works (the one `ChatLog::folder` makes of the words, and the pane's own), and `real` the form of a folder with every link resolved, or none where
    /// that cannot be said (the folder is not there, or the link points at nothing). The first text that holds a path is the one it is cut by.
    pub fn build(words: &str, folders: &[&Path], real: impl Fn(&Path) -> Option<PathBuf>) -> Forms {
        let mut texts: Vec<String> = Vec::new();
        let mut add = |text: &str| {
            let text = text.trim().trim_end_matches(crate::os_paths::separators());
            if !text.is_empty() && !texts.iter().any(|known| known == text) {
                texts.push(text.to_string());
            }
        };
        // The engine's words are a form only where they are a whole path or the home (`real_folder` says the same): `proj` is read from nowhere.
        let words = words.trim();
        let home_form = words.strip_prefix('~').is_some_and(|rest| rest.is_empty() || rest.starts_with(crate::os_paths::separators()));
        if crate::os_paths::is_rooted(words) || home_form {
            add(words);
        }
        for folder in folders {
            add(&folder.to_string_lossy());
            if let Some(real) = real(folder) {
                add(&real.to_string_lossy());
            }
        }
        Forms { texts }
    }

    /// `build` with the real forms read from the disk, which is asked here, once for each folder, by the thread that asks: the way of a test (the window asks through `stuck_disk`).
    #[cfg(any(test, test_support))]
    pub fn of_disk(words: &str, folders: &[&Path]) -> Forms {
        Forms::build(words, folders, |folder| crate::os_fs::canonical(folder).ok())
    }

    /// The path from the Thread's folder: `src/lib.rs` for `/Users/me/proj/src/lib.rs` where one of the texts is `/Users/me/proj`. The path itself where it
    /// lies under none of them: a folder that only shares the letters of one (`/tmp/projx/a.rs` for `/tmp/proj`), the folder itself, a path that climbs
    /// out of it (`/tmp/proj/../x`), and a path that is already relative. The quotes the agent put round a path (`` `a.rs` ``) are not part of it, and
    /// go with it when it is cut; a line (`:42`) stays.
    pub fn under<'a>(&self, path: &'a str) -> &'a str {
        let bare = path.trim_matches(|c: char| matches!(c, '`' | '\'' | '"'));
        for folder in &self.texts {
            let Some(rest) = crate::os_paths::inside(bare, folder) else {
                continue;
            };
            let rest = rest.trim_start_matches(crate::os_paths::separators());
            if rest.is_empty() || rest.split(crate::os_paths::separators()).any(|part| part == "..") {
                continue;
            }
            return rest;
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use crate::testkit::scratch::Scratch;

    /// The forms of `/tmp/proj` as the window says it, with no disk and no real form.
    fn of(folder: &str) -> Forms {
        Forms::build("", &[Path::new(folder)], |_| None)
    }

    /// The forms of a folder whose real form is `real`.
    fn linked(said: &str, real: &str) -> Forms {
        Forms::build("", &[Path::new(said)], |_| Some(PathBuf::from(real)))
    }

    #[test]
    fn a_path_under_the_folder_is_said_from_it() {
        let forms = of("/tmp/proj");
        assert_eq!(forms.under("/tmp/proj/src/lib.rs"), "src/lib.rs");
        assert_eq!(forms.under("/tmp/proj/lib.rs"), "lib.rs", "a file directly in it");
        assert_eq!(forms.under("/tmp/proj/src/lib.rs:42"), "src/lib.rs:42", "the line stays");
        assert_eq!(forms.under("/tmp/proj//src//lib.rs"), "src//lib.rs", "a doubled slash after the folder is not part of the way");
        assert_eq!(forms.under("`/tmp/proj/src/lib.rs`"), "src/lib.rs", "the quotes the agent put round it go with the folder");
    }

    #[test]
    fn a_path_that_is_not_under_it_is_told_whole_as_the_agent_said_it() {
        let forms = of("/tmp/proj");
        for path in ["/tmp/projx/a.rs", "/tmp/proj-old/a.rs", "/tmp/pro/a.rs", "/tmp/other/a.rs", "/tmp/proj.rs", "/etc/hosts", "src/lib.rs", "lib.rs", "~/proj/a.rs", "`/tmp/projx/a.rs`", ""] {
            assert_eq!(forms.under(path), path, "{path:?} is not under /tmp/proj and says what it said");
        }
    }

    #[test]
    fn a_path_that_only_shares_the_letters_of_the_folder_is_not_under_it() {
        // The cut is at a slash, never inside a name: `/tmp/projx/a.rs` is not `x/a.rs` of `/tmp/proj`.
        assert_eq!(of("/tmp/proj").under("/tmp/projx/a.rs"), "/tmp/projx/a.rs");
        assert_eq!(of("/tmp/projx").under("/tmp/proj/a.rs"), "/tmp/proj/a.rs");
        assert_eq!(of("/tmp/pro j").under("/tmp/pro jx/a.rs"), "/tmp/pro jx/a.rs");
    }

    #[test]
    fn the_folder_itself_and_a_path_that_climbs_out_of_it_are_told_whole() {
        let forms = of("/tmp/proj");
        assert_eq!(forms.under("/tmp/proj"), "/tmp/proj", "the folder is no file in it");
        assert_eq!(forms.under("/tmp/proj/"), "/tmp/proj/", "with its slash either");
        assert_eq!(forms.under("/tmp/proj//"), "/tmp/proj//");
        assert_eq!(forms.under("/tmp/proj/../other/a.rs"), "/tmp/proj/../other/a.rs", "it is not in the folder, though it begins with it");
        assert_eq!(forms.under("/tmp/proj/src/../../x"), "/tmp/proj/src/../../x");
        assert_eq!(forms.under("/tmp/proj/src/..hidden/a.rs"), "src/..hidden/a.rs", "a name that begins with dots is a name");
    }

    #[test]
    fn a_slash_at_the_end_of_the_folder_or_of_the_path_changes_nothing() {
        assert_eq!(of("/tmp/proj/").under("/tmp/proj/src/lib.rs"), "src/lib.rs", "the folder says it with a slash");
        assert_eq!(of("/tmp/proj//").under("/tmp/proj/src/lib.rs"), "src/lib.rs");
        assert_eq!(of("/tmp/proj").under("/tmp/proj/src/"), "src/", "the path is a folder, said with its slash");
    }

    #[test]
    fn the_root_is_no_folder_of_a_thread() {
        // Every whole path is under `/`, and `etc/hosts` for `/etc/hosts` would tell a whole path as a relative one.
        for folder in ["/", "//", "", "   "] {
            let forms = of(folder);
            assert!(forms.texts.is_empty(), "{folder:?} names no folder");
            assert_eq!(forms.under("/etc/hosts"), "/etc/hosts");
            assert_eq!(forms.under("/"), "/");
        }
    }

    #[test]
    fn a_folder_with_a_space_and_letters_that_are_not_ascii_is_cut_whole() {
        let name = "/Users/\u{418}\u{432}\u{430}\u{43d} \u{44d}/\u{fc}ber proj\u{e9}";
        let forms = of(name);
        assert_eq!(forms.under(&format!("{name}/src/m\u{e4}in.rs")), "src/m\u{e4}in.rs");
        assert_eq!(forms.under(&format!("{name}\u{301}/src/main.rs")), format!("{name}\u{301}/src/main.rs"), "a mark that follows the last letter is another name");
        assert_eq!(forms.under(&format!("{name}x/a.rs")), format!("{name}x/a.rs"));
    }

    #[test]
    fn a_path_under_the_real_text_of_a_folder_reached_through_a_link_is_said_from_it() {
        // The window says `/var/x/proj`, the agent says what `getcwd` says.
        let forms = linked("/var/x/proj", "/private/var/x/proj");
        assert_eq!(forms.under("/private/var/x/proj/src/lib.rs"), "src/lib.rs", "the real text");
        assert_eq!(forms.under("/var/x/proj/src/lib.rs"), "src/lib.rs", "the window's text, as before");
        assert_eq!(forms.under("/private/var/x/projx/src/lib.rs"), "/private/var/x/projx/src/lib.rs", "a neighbour of the real folder");
        assert_eq!(forms.under("/private/var/y/proj/src/lib.rs"), "/private/var/y/proj/src/lib.rs", "another folder under the same links");
    }

    #[test]
    fn a_link_that_points_nowhere_leaves_the_text_that_was_said_and_no_second_one() {
        // The disk cannot say what the folder is: the window's text is all there is.
        let forms = Forms::build("", &[Path::new("/tmp/gone-link/proj")], |_| None);
        assert_eq!(forms.texts, vec!["/tmp/gone-link/proj".to_string()]);
        assert_eq!(forms.under("/tmp/gone-link/proj/a.rs"), "a.rs");
        assert_eq!(forms.under("/private/tmp/elsewhere/proj/a.rs"), "/private/tmp/elsewhere/proj/a.rs");
    }

    #[test]
    fn the_words_of_an_engine_are_a_form_where_they_are_a_whole_path_and_nowhere_else() {
        let by_words = |words: &str| Forms::build(words, &[], |_| None);
        assert_eq!(by_words("~/proj").under("~/proj/src/lib.rs"), "src/lib.rs", "omp says the home folder as `~`");
        assert_eq!(by_words("/srv/app").under("/srv/app/a.rs"), "a.rs");
        assert_eq!(by_words("~").under("~/notes.md"), "notes.md", "a Thread in the home folder");
        assert!(by_words("proj").texts.is_empty(), "a relative word is read from nowhere");
        assert!(by_words("./proj").texts.is_empty());
        assert!(by_words("../proj").texts.is_empty());
        assert!(by_words("~root/proj").texts.is_empty(), "`~name` is another person's home");
        assert!(by_words("").texts.is_empty());
        assert_eq!(by_words("proj").under("proj/a.rs"), "proj/a.rs");
    }

    #[test]
    fn a_form_that_two_sources_say_is_kept_once_and_the_first_cuts() {
        let forms = Forms::build("/tmp/proj", &[Path::new("/tmp/proj"), Path::new("/tmp/proj/")], |folder| Some(folder.to_path_buf()));
        assert_eq!(forms.texts, vec!["/tmp/proj".to_string()]);
        // Two folders, one inside the other: the one that the engine said first cuts first.
        let forms = Forms::build("/tmp/proj", &[Path::new("/tmp/proj/sub")], |_| None);
        assert_eq!(forms.under("/tmp/proj/sub/a.rs"), "sub/a.rs");
    }

    #[cfg(unix)]
    #[test]
    fn the_real_text_of_a_folder_that_is_there_comes_from_the_disk_once_and_is_what_an_agent_says() {
        let base = Scratch::new("folder-forms");
        let path = base.create().to_path_buf();
        std::fs::create_dir_all(path.join("real/proj/src")).unwrap();
        crate::os_fs::symlink(path.join("real"), path.join("link")).unwrap();
        let said = path.join("link/proj");
        let real = crate::os_fs::canonical(path.join("real/proj")).unwrap();
        let forms = Forms::of_disk("", &[&said]);
        assert_eq!(forms.under(&format!("{}/src/lib.rs", real.display())), "src/lib.rs", "what the system says of the folder");
        assert_eq!(forms.under(&format!("{}/src/lib.rs", said.display())), "src/lib.rs", "what the window said");
        assert_eq!(forms.under(&format!("{}x/src/lib.rs", real.display())), format!("{}x/src/lib.rs", real.display()), "a neighbour is not under it");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_points_nowhere_and_a_folder_that_is_not_there_are_no_trouble_to_the_disk() {
        let base = Scratch::new("folder-forms-gone");
        let path = base.create().to_path_buf();
        crate::os_fs::symlink(path.join("nowhere"), path.join("dangling")).unwrap();
        let dangling = path.join("dangling");
        let forms = Forms::of_disk("", &[&dangling, &path.join("not-made/at-all")]);
        assert_eq!(forms.texts.len(), 2, "the two texts that were said, and no real form for either: {forms:?}");
        assert_eq!(forms.under(&format!("{}/a.rs", dangling.display())), "a.rs");
        assert_eq!(Forms::of_disk("", &[]).under("/tmp/a.rs"), "/tmp/a.rs", "no folder is no cut");
    }
}

#[cfg(test)]
mod windows_paths_tests;
