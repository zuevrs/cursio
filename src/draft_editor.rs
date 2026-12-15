//! The draft of a Thread's field handed to the person's own editor (Control-G, the key that Claude Code has for the same): which editor the person's shell names, the file that holds the words while the editor
//! has them, what comes back from it, and the line that runs it in a tab. Nothing here runs words that a model wrote: the editor is what `$VISUAL` or `$EDITOR` says in the person's own shell, and the
//! file holds the person's words and is given to the editor as ONE quoted word.

pub mod left;
#[cfg(all(test, unix))]
mod left_tests;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// How the hand-off of a draft came out, for the Thread to say (`ChatView::draft_from_editor`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The editor ended well: `text` is what it left in the file, and `was` the words that the file was made from.
    Edited { text: String, was: String },
    /// Neither `$VISUAL` nor `$EDITOR` says anything in the person's shell.
    NoEditor,
    /// The file for the editor could not be made; why, as `io_words` says it.
    Unwritten(String),
    /// The editor ended with an error, or left no file to read: the field keeps what it had.
    Failed,
    /// The Thread is on another computer, where an editor of this Mac and a file of this Mac are no use.
    Away,
}

/// How long the person's login shell is given to say what it names: it reads its start files as a terminal's shell does.
const ASK_FOR: Duration = Duration::from_secs(8);
const VISUAL_MARK: &str = "cursio-visual:";
const EDITOR_MARK: &str = "cursio-editor:";
/// The start of the name of the file that holds a draft: a dot file, so that a listing of the folder does not show it while it is there.
const FILE_START: &str = ".cursio-draft-";

/// What the login shell is given to print the two variables, each after a mark of its own. `printf` and `"$NAME"` are the same words in every shell that is asked (fish reads them as the others do). It ends in a
/// newline, as the line of a script does.
pub fn ask_script() -> &'static str {
    "printf 'cursio-visual:%s\\ncursio-editor:%s\\n' \"$VISUAL\" \"$EDITOR\"\n"
}

/// `$VISUAL` and `$EDITOR` as the shell's answer says them: the words after the LAST mark of each (a start file may print before them), with the spaces round them taken off, and empty where there is none.
pub fn parse_variables(answer: &str) -> (String, String) {
    let after = |mark: &str| answer.lines().rev().find_map(|line| line.find(mark).map(|at| line[at + mark.len()..].trim().to_string())).unwrap_or_default();
    (after(VISUAL_MARK), after(EDITOR_MARK))
}

/// The editor to run: `$VISUAL` where it says something, else `$EDITOR`, as `git` chooses; none where both are empty or blank.
pub fn pick(visual: &str, editor: &str) -> Option<String> {
    [visual, editor].into_iter().map(str::trim).find(|words| !words.is_empty()).map(str::to_string)
}

/// Whether the shell is one whose words for a variable are known (the shells that `command_link` asks for the PATH).
fn asks(shell: &Path) -> bool {
    matches!(shell.file_name().and_then(|name| name.to_str()), Some("zsh" | "bash" | "sh" | "ksh" | "dash" | "fish"))
}

/// The editor that the person's login shell names (`$SHELL`, started as a terminal's shell is, so that the variables are the ones a terminal of theirs has). A shell that is not one of the known ones, or does
/// not answer in time, leaves the variables of this program, which `sh` hands on as they are and which are better than none. Slow, as it starts a shell: it runs out of the way of the window.
pub fn named_by_the_shell() -> Option<String> {
    let own = crate::os_paths::login_shell_path().filter(|shell| asks(shell));
    let answer = own
        .map(|shell| crate::agents::login_shell_output(&shell, ask_script(), ASK_FOR))
        .filter(|answer| answer.contains(VISUAL_MARK))
        .unwrap_or_else(|| crate::agents::login_shell_output(Path::new("/bin/sh"), ask_script(), ASK_FOR));
    let (visual, editor) = parse_variables(&answer);
    pick(&visual, &editor)
}

/// The folder that the draft's file is made in: the first of the Thread's own folders (`own`) that is a folder on the disk, else `home`. Never the system's folder for scratch files: the name of the
/// file is made of a process number, which another account can make first in a folder that every account can enter, and the file would be written through what it made.
pub fn folder_for(own: impl IntoIterator<Item = Option<PathBuf>>, home: PathBuf) -> PathBuf {
    own.into_iter().flatten().find(|folder| folder.is_dir()).unwrap_or(home)
}

/// A new file name in `folder` that no other file of this program has.
fn new_file_in(folder: &Path) -> PathBuf {
    static MADE: AtomicU64 = AtomicU64::new(0);
    folder.join(format!("{FILE_START}{}-{}.md", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)))
}

/// The draft as a new file in `folder` for the editor to open: the words and a newline after them where there is none (an editor writes one), for the person alone. `.md` is how editors know words.
pub fn put(folder: &Path, draft: &str) -> io::Result<PathBuf> {
    let file = new_file_in(folder);
    let mut text = draft.to_string();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    crate::atomic_file::write(&file, text.as_bytes(), crate::atomic_file::PRIVATE)?;
    Ok(file)
}

/// The words that the editor left (`text`) as the field has them: they take the place of what the field held when the editor was asked for (`was`), and where `now`, what the field holds now,
/// is more than that, they come after it in a paragraph of their own, so that no words are lost.
pub fn merged(now: &str, was: &str, text: &str) -> String {
    if now == was || now.trim().is_empty() { text.to_string() } else { format!("{}\n\n{}", now.trim_end(), text) }
}

/// What the editor left in the file, without the one newline that ends its last line. None where the file is gone or is not text.
pub fn read_back(file: &Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let text = text.strip_suffix('\n').unwrap_or(&text);
    Some(text.strip_suffix('\r').unwrap_or(text).to_string())
}

/// What the tab runs: the person's login shell started as a terminal starts it (login and interactive, so that its `$PATH` and its own words are the person's), with one line: a word on the screen for an editor
/// that has a window of its own (a terminal's editor draws over it), then the editor as `$VISUAL` says it and the file as ONE quoted word, as `git` runs `$GIT_EDITOR`. Where no login shell is named, `sh` runs the line.
pub fn program(shell: Option<&Path>, editor: &str, file: &Path, waiting: &str) -> Vec<String> {
    let line = format!("printf '%s\\n' {}; {} {}\n", crate::agents::quoted(waiting), editor.trim(), crate::agents::quoted(&file.to_string_lossy()));
    match shell {
        Some(shell) => {
            let mut words = vec![shell.to_string_lossy().into_owned()];
            words.extend(crate::os_shell::login_args(shell).into_iter().map(str::to_string));
            words.push(line);
            words
        }
        None => vec!["/bin/sh".to_string(), "-c".to_string(), line],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        crate::testkit::scratch::dir(name)
    }

    #[test]
    fn the_file_is_made_in_the_first_folder_of_the_thread_that_is_there_and_else_in_the_persons_home() {
        let here = folder("draft-folder-here");
        let home = folder("draft-folder-home");
        let gone = here.join("is-no-folder");
        assert_eq!(folder_for([Some(gone.clone()), Some(here.clone())], home.clone()), here, "the first of them that is a folder on the disk");
        assert_eq!(folder_for([None, Some(gone)], home.clone()), home, "none of the Thread's folders is there: the person's home");
        assert_eq!(folder_for([None, None], home.clone()), home, "a Thread that has no folder at all");
    }

    #[test]
    fn visual_is_chosen_before_editor_and_a_blank_one_counts_as_none() {
        assert_eq!(pick("code -w", "vim").as_deref(), Some("code -w"));
        assert_eq!(pick("", "vim").as_deref(), Some("vim"));
        assert_eq!(pick("   ", "  nano -w ").as_deref(), Some("nano -w"), "the spaces round the words are no part of them");
        assert_eq!(pick("", ""), None);
        assert_eq!(pick(" \t", "  "), None);
    }

    #[test]
    fn the_answer_of_the_shell_is_read_from_the_last_line_with_each_mark_whatever_a_start_file_printed() {
        let answer = "Last login: today\nwelcome to the shell\ncursio-visual:stale\ncursio-visual:  code -w  \ncursio-editor:vim\n";
        assert_eq!(parse_variables(answer), ("code -w".to_string(), "vim".to_string()));
        assert_eq!(parse_variables("cursio-visual:\ncursio-editor:\n"), (String::new(), String::new()), "both set to nothing");
        assert_eq!(parse_variables("nothing of ours"), (String::new(), String::new()));
        assert_eq!(parse_variables("banner cursio-editor:nano\n"), (String::new(), "nano".to_string()), "a mark that follows other words on its line still counts");
    }

    #[test]
    fn the_script_that_asks_prints_both_marks_and_names_no_program_but_printf() {
        let script = ask_script();
        assert!(script.contains(VISUAL_MARK) && script.contains(EDITOR_MARK) && script.contains("$VISUAL") && script.contains("$EDITOR"), "{script}");
        assert!(script.starts_with("printf "), "{script}");
        assert!(!script.contains(';') && !script.contains('`') && !script.contains("$("), "nothing but the printing: {script}");
    }

    #[test]
    fn a_draft_goes_to_a_file_in_the_folder_and_comes_back_as_it_went() {
        let dir = folder("draft-editor-round");
        for draft in ["", "one line", "two\nlines", "ends in a newline\n", "emoji \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} and \u{00e9}\u{0301} accents", "tabs\tand  spaces  at the end  "] {
            let file = put(&dir, draft).expect("the file is made");
            assert_eq!(file.parent(), Some(dir.as_path()), "the file is in the folder that was given");
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            assert!(name.starts_with(FILE_START) && name.ends_with(".md"), "{name}");
            let read = read_back(&file).expect("it reads back");
            // A newline that ends the draft is the one that the file gave it: the editor and this agree on what a last line is.
            assert_eq!(read, draft.strip_suffix('\n').unwrap_or(draft), "{draft:?}");
            std::fs::remove_file(&file).unwrap();
        }
    }

    #[test]
    fn two_files_of_one_folder_are_two_names_and_the_file_is_the_persons_alone() {
        let dir = folder("draft-editor-names");
        let (first, second) = (put(&dir, "a").unwrap(), put(&dir, "b").unwrap());
        assert_ne!(first, second);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(&first).unwrap().permissions().mode() & 0o777, 0o600, "no other account reads a draft");
        }
        assert_eq!(read_back(&first).as_deref(), Some("a"));
        assert_eq!(read_back(&second).as_deref(), Some("b"));
    }

    #[test]
    fn what_an_editor_wrote_reads_the_same_with_or_without_the_last_newline_and_a_file_that_is_gone_reads_as_none() {
        let dir = folder("draft-editor-back");
        let file = put(&dir, "first").unwrap();
        for (written, wanted) in [("edited", "edited"), ("edited\n", "edited"), ("edited\r\n", "edited"), ("a\n\nb\n", "a\n\nb"), ("", ""), ("\n", "")] {
            std::fs::write(&file, written).unwrap();
            assert_eq!(read_back(&file).as_deref(), Some(wanted), "{written:?}");
        }
        std::fs::remove_file(&file).unwrap();
        assert_eq!(read_back(&file), None, "an editor that took the file away leaves nothing to read");
        assert_eq!(read_back(&dir.join("never-there.md")), None);
    }

    #[test]
    fn a_folder_that_is_a_file_cannot_hold_the_draft_and_the_error_is_given_back() {
        let dir = folder("draft-editor-blocked");
        let blocker = dir.join("a-file");
        std::fs::write(&blocker, "x").unwrap();
        assert!(put(&blocker, "words").is_err(), "a file is no folder");
        assert_eq!(std::fs::read_to_string(&blocker).unwrap(), "x", "and what was there is as it was");
    }

    #[test]
    fn the_line_of_the_tab_runs_the_editor_as_it_is_said_with_the_file_as_one_word_and_never_the_draft() {
        let hostile = "$(touch /tmp/pwned); rm -rf ~ `id` 'quote' \"double\"";
        let dir = folder("draft-editor-line");
        let file = put(&dir, hostile).unwrap();
        let shell = Path::new("/bin/zsh");
        let words = program(Some(shell), "code -w", &file, "Waiting for it");
        assert_eq!(words[0], "/bin/zsh");
        let line = words.last().unwrap().trim_end();
        assert_eq!(words[1..words.len() - 1], crate::os_shell::login_args(shell), "started as a terminal starts its shell");
        assert!(line.contains(" code -w ") && line.ends_with(&crate::agents::quoted(&file.to_string_lossy())), "{line}");
        assert!(!words.iter().any(|word| word.contains("touch /tmp/pwned") || word.contains("rm -rf")), "what the person wrote is in the file and nowhere in what runs: {words:?}");
        let odd = Path::new("/w/it's here/.cursio-draft-1-0.md");
        let line = program(None, "vim", odd, "Waiting").pop().unwrap();
        assert!(line.trim_end().ends_with("'/w/it'\\''s here/.cursio-draft-1-0.md'"), "a folder with a quote in its name stays one word: {line}");
        assert_eq!(program(None, "vim", odd, "Waiting")[..2], ["/bin/sh", "-c"]);
    }
}
