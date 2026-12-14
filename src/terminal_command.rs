//! The setting `terminal_command` (build104, t5): the program that a NEW Terminal pane runs in place of the login shell. The text is split into
//! words as a shell would split it (spaces, single and double quotes, a backslash, a leading `~`), and the program is started from those
//! words as they are: NO shell is started to read it, so `$HOME`, `*`, `;`, `|`, `&&` and a backquote are ordinary letters of a word and nothing
//! is expanded, run or piped. Empty (or only spaces) is the login shell, as before.
//!
//! The window looks at the words BEFORE it asks for a pane (`prepare`): a program that is not there, a text with a quote that is never closed or one
//! that is far too long is not a dead pane, it is the login shell and one line that says why (`Why::words`). Where a program is found is where
//! `agents::search_dirs` looks (the PATH of this process, which for an app opened from the Dock is bare, and the places tools install to).

// What the tests make their files with: a mode, which a Windows file has not.
#[cfg(all(test, unix))]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The most characters of the setting that are read; a longer text is refused whole (a setting is a program and a few words, never a script).
pub const MOST: usize = 4096;

/// The most words, the program and its arguments.
pub const MOST_WORDS: usize = 256;

/// Why the setting is not run as it says, and the login shell starts instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    TooLong,
    TooManyWords,
    /// A quote that is opened and never closed.
    OpenQuote,
    /// A new line or another control character: it is no text that a person types as a command.
    Control,
    /// The program is nowhere: not in the folders that are looked in, or no file at the path that was given.
    NotFound(String),
    /// A folder, or a file that cannot run.
    NotAProgram(String),
}

impl Why {
    /// The one line for the window, in its words: what was wrong, and what started in its place.
    pub fn words(&self) -> String {
        match self {
            Why::TooLong => tr!("The terminal command is too long, so your login shell started").to_string(),
            Why::TooManyWords => tr!("The terminal command has too many words, so your login shell started").to_string(),
            Why::OpenQuote => tr!("The terminal command has a quote that is never closed, so your login shell started").to_string(),
            Why::Control => tr!("The terminal command has a character that cannot be typed, so your login shell started").to_string(),
            Why::NotFound(name) => tr_f!("Terminal command {} was not found, so your login shell started", shown(name)),
            Why::NotAProgram(name) => tr_f!("Terminal command {} is not a program that can run, so your login shell started", shown(name)),
        }
    }
}

/// A name as the line shows it: cut whole at a few letters (never in the middle of a cluster), and with nothing in it that moves the line.
fn shown(name: &str) -> String {
    let clean: String = name.chars().filter(|letter| !letter.is_control()).collect();
    let head = crate::graphemes::head(&clean, 40);
    if head.len() < clean.len() { format!("{head}\u{2026}") } else { head.to_string() }
}

/// The words of `text` as a shell would split them, with nothing expanded but a leading `~` (`~` and `~/...`, unquoted, to `home` when it is
/// known). Single quotes keep everything as it is; double quotes keep everything but a backslash before `"`, `\`, `$` or a backquote; a backslash
/// outside quotes makes the next letter an ordinary one, and one that ends the text is itself. A pair of quotes with nothing in it is an empty word.
/// Only a space and a tab separate words (a no-break space is a letter, as it is for a shell). No words at all is `Ok` with an empty list.
/// On Windows a backslash outside quotes is an ordinary letter (`split_by`).
pub fn split(text: &str, home: Option<&str>) -> Result<Vec<String>, Why> {
    split_by(text, home, !cfg!(windows))
}

/// `split`, where `escapes` says whether a backslash outside quotes makes the next letter an ordinary one: it does for the shells of a Unix, and
/// it does not on Windows, where a backslash is what a place is written with (`C:\tools\agent.exe`, which would be `C:toolsagent.exe`) and a
/// word with a space in it is quoted.
fn split_by(text: &str, home: Option<&str>, escapes: bool) -> Result<Vec<String>, Why> {
    if text.len() > MOST * 4 || text.chars().count() > MOST {
        return Err(Why::TooLong);
    }
    if text.chars().any(|letter| letter.is_control() && letter != '\t') {
        return Err(Why::Control);
    }
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    // A word has begun: a pair of empty quotes makes one, and a space ends it.
    let mut begun = false;
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            ' ' | '\t' => {
                if begun {
                    words.push(std::mem::take(&mut word));
                    begun = false;
                }
            }
            '\'' => {
                begun = true;
                loop {
                    match letters.next() {
                        Some('\'') => break,
                        Some(inside) => word.push(inside),
                        None => return Err(Why::OpenQuote),
                    }
                }
            }
            '"' => {
                begun = true;
                loop {
                    match letters.next() {
                        Some('"') => break,
                        Some('\\') => match letters.peek().copied() {
                            Some(next) if matches!(next, '"' | '\\' | '$' | '`') => {
                                word.push(next);
                                letters.next();
                            }
                            _ => word.push('\\'),
                        },
                        Some(inside) => word.push(inside),
                        None => return Err(Why::OpenQuote),
                    }
                }
            }
            '\\' if escapes => {
                begun = true;
                word.push(letters.next().unwrap_or('\\'));
            }
            '~' if !begun => {
                begun = true;
                let at_the_end = match letters.peek().copied() {
                    None | Some(' ') | Some('\t') | Some('/') => true,
                    Some('\\') => !escapes,
                    _ => false,
                };
                match home {
                    Some(home) if at_the_end => word.push_str(home),
                    _ => word.push('~'),
                }
            }
            other => {
                begun = true;
                word.push(other);
            }
        }
        if words.len() > MOST_WORDS {
            return Err(Why::TooManyWords);
        }
    }
    if begun {
        words.push(word);
    }
    if words.len() > MOST_WORDS {
        return Err(Why::TooManyWords);
    }
    Ok(words)
}

/// Whether a path is a file that can run: a file (a link is followed) with an execute bit, or with the extension of a program on Windows,
/// which has no such bit (`os_fs::is_executable`).
fn runs(path: &Path) -> bool {
    crate::os_fs::is_executable(path)
}

/// The path that a name with a slash says: as it is from the root, else from the folder the pane starts in.
fn way_of(program: &str, cwd: Option<&Path>) -> PathBuf {
    let given = PathBuf::from(program);
    if given.is_absolute() { given } else { cwd.map_or(given.clone(), |dir| dir.join(&given)) }
}

/// Where the program is: a name with a slash is the path it says (from the folder the pane starts in when it is not from the root), a bare name is
/// the first of `dirs` that has it. A folder, a file that cannot run and a link to nothing are not programs.
pub fn resolve(program: &str, cwd: Option<&Path>, dirs: &[PathBuf]) -> Result<PathBuf, Why> {
    if program.is_empty() {
        return Err(Why::NotFound(String::new()));
    }
    if !crate::os_exec::has_separator(program) {
        return crate::agents::find(program, dirs).ok_or_else(|| Why::NotFound(program.to_string()));
    }
    let path = way_of(program, cwd);
    // Where programs are run by their ending (Windows), a way that has none is the file that one of the endings makes of it (`agent` is `agent.cmd`).
    let path = crate::os_exec::program_names(&path.to_string_lossy()).into_iter().map(PathBuf::from).find(|file| runs(file)).unwrap_or(path);
    match std::fs::metadata(&path) {
        Err(_) => Err(Why::NotFound(program.to_string())),
        Ok(_) if runs(&path) => Ok(path),
        Ok(_) => Err(Why::NotAProgram(program.to_string())),
    }
}

/// What a new Terminal pane runs: the program (as the path that was found, so that the server starts exactly that) and its words, or `None` where
/// the text is empty and the login shell is wanted. An `Err` is the login shell and the one line of `Why::words`.
pub fn prepare(text: &str, home: Option<&str>, cwd: Option<&Path>, dirs: &[PathBuf]) -> Result<Option<Vec<String>>, Why> {
    prepare_by(text, home, |program| resolve(program, cwd, dirs))
}

/// `prepare` for a line that a draw of the window says (the row in Settings), which waits for no disk (`resolve_kept`).
pub fn prepare_kept(text: &str, home: Option<&str>, cwd: Option<&Path>) -> Result<Option<Vec<String>>, Why> {
    prepare_by(text, home, |program| resolve_kept(program, cwd))
}

fn prepare_by(text: &str, home: Option<&str>, resolve: impl FnOnce(&str) -> Result<PathBuf, Why>) -> Result<Option<Vec<String>>, Why> {
    let mut words = split(text, home)?;
    if words.is_empty() {
        return Ok(None);
    }
    let found = resolve(&words[0])?;
    words[0] = found.to_string_lossy().into_owned();
    Ok(Some(words))
}

/// `resolve` for a draw of the window, which waits for no disk: a bare name is where the window last heard of it (`agents::kept_find`), and a way that the person typed is asked of its own folder for a blink
/// (`stuck_disk::looked_in`). What is not known yet, or what a folder that does not answer holds, is the program as it was typed, which is what the line says of it; the window is drawn again when it is known.
pub fn resolve_kept(program: &str, cwd: Option<&Path>) -> Result<PathBuf, Why> {
    if program.is_empty() {
        return Err(Why::NotFound(String::new()));
    }
    if !crate::os_exec::has_separator(program) {
        return match crate::agents::kept_find(program) {
            crate::agents::Seen::At(path) => Ok(path),
            crate::agents::Seen::Missing => Err(Why::NotFound(program.to_string())),
            crate::agents::Seen::NotKnownYet => Ok(PathBuf::from(program)),
        };
    }
    let path = way_of(program, cwd);
    let (asked, from) = (program.to_string(), cwd.map(Path::to_path_buf));
    crate::stuck_disk::looked_in("terminal-command", &path, move || resolve(&asked, from.as_deref(), &[])).unwrap_or(Ok(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words as a shell of a Unix splits them, which is what `split` is on every system but Windows (`split_by`), so that these pins hold on all of them.
    fn words(text: &str) -> Vec<String> {
        split_by(text, Some("/Users/me"), true).expect("a text that splits")
    }

    #[test]
    fn nothing_and_spaces_are_no_words_and_that_is_the_login_shell() {
        for text in ["", " ", "     ", "\t", " \t \t "] {
            assert_eq!(words(text), Vec::<String>::new(), "{text:?}");
            assert_eq!(prepare(text, Some("/Users/me"), None, &[]), Ok(None), "{text:?}");
        }
    }

    #[test]
    fn a_program_and_its_words_split_as_a_shell_would() {
        assert_eq!(words("fish"), ["fish"]);
        assert_eq!(words("  fish   -l  "), ["fish", "-l"]);
        assert_eq!(words("tmux new -A -s main"), ["tmux", "new", "-A", "-s", "main"]);
        assert_eq!(words("nu\t--login"), ["nu", "--login"]);
    }

    #[cfg(unix)]
    #[test]
    fn quotes_keep_what_they_hold_as_a_shell_keeps_it() {
        assert_eq!(words(r#"sh -c "echo hi there""#), ["sh", "-c", "echo hi there"]);
        assert_eq!(words("sh -c 'echo \"hi\" there'"), ["sh", "-c", "echo \"hi\" there"]);
        assert_eq!(words(r#"a"b c"d"#), ["ab cd"], "quotes join what touches them");
        assert_eq!(words("a 'b'\"c\" d"), ["a", "bc", "d"]);
        assert_eq!(words("prog '' x"), ["prog", "", "x"], "a pair of empty quotes is an empty word");
        assert_eq!(words(r#"prog "" "#), ["prog", ""]);
        assert_eq!(words(r#"echo "a \"b\" \\ \$ \` \n""#), ["echo", r#"a "b" \ $ ` \n"#], "only four letters are escaped inside double quotes");
        assert_eq!(words(r"echo 'a\b'"), ["echo", r"a\b"], "nothing is escaped inside single quotes");
    }

    #[test]
    fn a_backslash_outside_quotes_makes_the_next_letter_an_ordinary_one() {
        assert_eq!(words(r"my\ shell --flag"), ["my shell", "--flag"]);
        assert_eq!(words(r"a\'b \"), ["a'b", "\\"], "a backslash that ends the text is itself");
        assert_eq!(words(r"a\\b"), [r"a\b"]);
    }

    #[test]
    fn where_a_backslash_is_a_letter_a_path_of_windows_stays_whole_and_quotes_keep_a_space_in_it() {
        let words = |text: &str| split_by(text, Some(r"C:\Users\me"), false).expect("a text that splits");
        assert_eq!(words(r"C:\tools\agent.exe --flag"), [r"C:\tools\agent.exe", "--flag"]);
        assert_eq!(words(r#""C:\Program Files\agent\agent.exe" -l"#), [r"C:\Program Files\agent\agent.exe", "-l"]);
        assert_eq!(words(r"~\bin\agent.exe"), [r"C:\Users\me\bin\agent.exe"], "a tilde is the home folder before either slash");
        assert_eq!(words(r"a\ b"), [r"a\", "b"], "a space still ends a word");
        assert_eq!(words(r#"echo "a \"b\"""#), ["echo", r#"a "b""#], "inside double quotes a quote is still escaped");
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_a_path_that_is_typed_with_backslashes_is_the_path_it_says() {
        assert_eq!(split(r"C:\tools\agent.exe --flag", None), Ok(vec![r"C:\tools\agent.exe".to_string(), "--flag".to_string()]));
        assert_eq!(split(r"~\bin\agent.exe", Some(r"C:\Users\me")), Ok(vec![r"C:\Users\me\bin\agent.exe".to_string()]));
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_a_program_is_found_by_the_ending_it_is_run_with_and_a_way_with_backslashes_is_a_way() {
        let folder = crate::testkit::scratch::fresh("terminal-command-windows");
        std::fs::write(folder.join("agent.cmd"), "@echo off\r\n").unwrap();
        std::fs::write(folder.join("notes.txt"), "text").unwrap();
        let text = |name: &str| folder.join(name).to_string_lossy().into_owned();
        assert_eq!(resolve("agent", None, std::slice::from_ref(&folder)), Ok(folder.join("agent.cmd")), "a bare name, by its ending");
        assert_eq!(resolve(&text("agent"), None, &[]), Ok(folder.join("agent.cmd")), "a way with no ending");
        assert_eq!(resolve(&text("agent.cmd"), None, &[]), Ok(folder.join("agent.cmd")), "a way with backslashes that names the file");
        assert!(matches!(resolve(&text("notes.txt"), None, &[]), Err(Why::NotAProgram(_))));
        assert!(matches!(resolve(&text("missing"), None, &[]), Err(Why::NotFound(_))));
    }

    #[test]
    fn a_path_with_spaces_stays_one_word_when_it_is_quoted_or_escaped() {
        assert_eq!(words(r#""/Users/me/My Programs/fish" -l"#), ["/Users/me/My Programs/fish", "-l"]);
        assert_eq!(words("'/Applications/My Shell.app/Contents/bin/sh'"), ["/Applications/My Shell.app/Contents/bin/sh"]);
        assert_eq!(words(r"/Users/me/My\ Programs/fish"), ["/Users/me/My Programs/fish"]);
    }

    #[test]
    fn a_leading_tilde_is_the_home_folder_only_where_a_shell_would_make_it_so() {
        assert_eq!(words("~/bin/fish"), ["/Users/me/bin/fish"]);
        assert_eq!(words("~"), ["/Users/me"]);
        assert_eq!(words("fish ~/notes ~"), ["fish", "/Users/me/notes", "/Users/me"], "every word, as a shell does");
        assert_eq!(words(r#""~/bin/fish""#), ["~/bin/fish"], "quoted, it is a letter");
        assert_eq!(words("'~'"), ["~"]);
        assert_eq!(words(r"\~/x"), ["~/x"]);
        assert_eq!(words("~root/x"), ["~root/x"], "another person's home is not looked up");
        assert_eq!(words("a~ b~/c"), ["a~", "b~/c"], "a tilde that does not begin a word is a letter");
        assert_eq!(split("~/bin/fish", None), Ok(vec!["~/bin/fish".to_string()]), "with no home known it stays as it is");
        assert_eq!(words("~/'my dir'/x"), ["/Users/me/my dir/x"]);
    }

    #[test]
    fn nothing_is_expanded_or_run_because_no_shell_reads_it() {
        assert_eq!(words("echo $HOME `id` $(whoami) *"), ["echo", "$HOME", "`id`", "$(whoami)", "*"]);
        assert_eq!(words("fish; rm -rf /"), ["fish;", "rm", "-rf", "/"], "a semicolon is a letter of the word");
        assert_eq!(words("a | b && c > d < e & f"), ["a", "|", "b", "&&", "c", ">", "d", "<", "e", "&", "f"]);
        assert_eq!(words("FOO=bar fish"), ["FOO=bar", "fish"], "no variable is set: the first word is the program");
        assert_eq!(words("#not a comment"), ["#not", "a", "comment"]);
    }

    #[test]
    fn writing_of_any_kind_stays_whole() {
        // Letters of every kind are only letters: an emoji family, a flag, an accent that is two code points, a right-to-left word, a no-break space.
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let flag = "\u{1f1e8}\u{1f1ed}";
        let accent = "cafe\u{301}";
        let hebrew = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
        let text = format!("prog \"{family} {flag}\" {accent} {hebrew} a\u{a0}b");
        assert_eq!(words(&text), ["prog".to_string(), format!("{family} {flag}"), accent.to_string(), hebrew.to_string(), "a\u{a0}b".to_string()]);
    }

    #[test]
    fn a_quote_that_is_never_closed_is_refused_not_guessed() {
        for text in ["fish 'a", "fish \"a", "'", "\"", "fish \"a\\\"", "a 'b\"c"] {
            assert_eq!(split(text, None), Err(Why::OpenQuote), "{text:?}");
        }
    }

    #[test]
    fn a_new_line_or_a_control_letter_is_refused_and_a_tab_is_a_space() {
        for text in ["fish\n-l", "fish\r", "fish\u{0}", "fish \u{1b}[31m", "fish\u{7f}", "fish\u{85}"] {
            assert_eq!(split(text, None), Err(Why::Control), "{text:?}");
        }
        assert_eq!(words("a\tb"), ["a", "b"]);
    }

    #[test]
    fn a_text_that_is_far_too_long_or_has_too_many_words_is_refused_and_one_at_the_limit_is_not() {
        assert_eq!(split(&"x".repeat(MOST + 1), None), Err(Why::TooLong));
        assert_eq!(split(&"\u{1f600}".repeat(MOST + 1), None), Err(Why::TooLong));
        assert_eq!(words(&"x".repeat(MOST)).len(), 1, "at the limit it is read");
        let many = vec!["a"; MOST_WORDS + 1].join(" ");
        assert_eq!(split(&many, None), Err(Why::TooManyWords));
        assert_eq!(words(&vec!["a"; MOST_WORDS].join(" ")).len(), MOST_WORDS);
    }

    // ---- where the program is ---------------------------------------------------------------------------------------------------------------

    /// A folder of the test's own, with an executable, a file that cannot run, a folder, a link to nothing, and a program in a folder with a space in its name.
    #[cfg(unix)]
    struct Place {
        root: PathBuf,
    }

    #[cfg(unix)]
    impl Place {
        #[cfg(unix)]
        fn new(name: &str) -> Place {
            let root = std::env::temp_dir().join(format!("cursio-terminal-command-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("bin")).unwrap();
            std::fs::create_dir_all(root.join("My Programs")).unwrap();
            std::fs::create_dir_all(root.join("a-folder")).unwrap();
            for (path, mode) in [("bin/standin", 0o755), ("bin/plain", 0o644), ("My Programs/standin", 0o755)] {
                std::fs::write(root.join(path), "#!/bin/sh\nexit 0\n").unwrap();
                std::fs::set_permissions(root.join(path), std::fs::Permissions::from_mode(mode)).unwrap();
            }
            std::os::unix::fs::symlink(root.join("nowhere"), root.join("bin/dangling")).unwrap();
            std::os::unix::fs::symlink(root.join("bin/standin"), root.join("bin/linked")).unwrap();
            Place { root }
        }

        fn bin(&self) -> Vec<PathBuf> {
            vec![self.root.join("bin")]
        }
    }

    #[cfg(unix)]
    impl Drop for Place {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_bare_name_is_found_in_the_folders_that_are_looked_in_and_only_there() {
        let place = Place::new("bare");
        assert_eq!(resolve("standin", None, &place.bin()), Ok(place.root.join("bin/standin")));
        assert_eq!(resolve("linked", None, &place.bin()), Ok(place.root.join("bin/linked")), "a link that leads to a program is one");
        for name in ["plain", "dangling", "nothing", "a-folder", ""] {
            assert!(matches!(resolve(name, None, &place.bin()), Err(Why::NotFound(_))), "{name:?}");
        }
        assert!(matches!(resolve("standin", None, &[]), Err(Why::NotFound(_))), "no folder, no program");
        assert!(matches!(resolve("standin", None, &[PathBuf::from("relative/bin")]), Err(Why::NotFound(_))), "a folder that is not from the root is no place");
    }

    #[cfg(unix)]
    #[test]
    fn a_path_is_the_file_it_says_and_a_folder_or_a_file_that_cannot_run_is_not_a_program() {
        let place = Place::new("path");
        let at = |relative: &str| place.root.join(relative).to_string_lossy().into_owned();
        assert_eq!(resolve(&at("bin/standin"), None, &[]), Ok(place.root.join("bin/standin")));
        assert_eq!(resolve(&at("My Programs/standin"), None, &[]), Ok(place.root.join("My Programs/standin")), "a path with spaces");
        assert!(matches!(resolve(&at("bin/plain"), None, &[]), Err(Why::NotAProgram(_))));
        assert!(matches!(resolve(&at("a-folder"), None, &[]), Err(Why::NotAProgram(_))));
        assert!(matches!(resolve(&at("bin/dangling"), None, &[]), Err(Why::NotFound(_))));
        assert!(matches!(resolve(&at("bin/missing"), None, &[]), Err(Why::NotFound(_))));
        // A path that is not from the root is from the folder the pane starts in.
        assert_eq!(resolve("bin/standin", Some(&place.root), &[]), Ok(place.root.join("bin/standin")));
        assert!(matches!(resolve("bin/standin", None, &[]), Err(Why::NotFound(_))), "with no folder it is from wherever this program is, which has none");
    }

    #[cfg(unix)]
    #[test]
    fn prepare_gives_the_found_program_first_and_its_words_after_it() {
        let place = Place::new("prepare");
        let home = place.root.to_string_lossy().into_owned();
        let got = prepare("standin -l 'two words'", Some(&home), None, &place.bin()).unwrap().unwrap();
        assert_eq!(got, [place.root.join("bin/standin").to_string_lossy().into_owned(), "-l".to_string(), "two words".to_string()]);
        let tilde = prepare("'~/My Programs/standin'", Some(&home), None, &[]);
        assert!(matches!(tilde, Err(Why::NotFound(_))), "quoted, a tilde is not the home folder: {tilde:?}");
        let tilde = prepare("~/'My Programs'/standin x", Some(&home), None, &[]).unwrap().unwrap();
        assert_eq!(tilde, [place.root.join("My Programs/standin").to_string_lossy().into_owned(), "x".to_string()], "a leading tilde, then a quoted folder with a space");
        assert!(matches!(prepare("nosuchprogram", Some(&home), None, &place.bin()), Err(Why::NotFound(name)) if name == "nosuchprogram"));
        assert_eq!(prepare("standin 'open", Some(&home), None, &place.bin()), Err(Why::OpenQuote));
    }

    #[test]
    fn the_line_says_what_was_wrong_in_one_line_and_what_started_instead() {
        for why in [
            Why::TooLong,
            Why::TooManyWords,
            Why::OpenQuote,
            Why::Control,
            Why::NotFound("nosuch".to_string()),
            Why::NotAProgram("/tmp".to_string()),
            Why::NotFound("line\nbreak\u{1b}[31m".to_string()),
        ] {
            let line = why.words();
            assert!(!line.contains('\n') && !line.chars().any(char::is_control), "{line:?}");
            assert!(line.ends_with("so your login shell started"), "{line}");
        }
        assert_eq!(Why::NotFound("nosuch".to_string()).words(), "Terminal command nosuch was not found, so your login shell started");
        // A long name is cut whole, never in the middle of a cluster, and says that it was cut.
        let long = format!("{}x", "\u{1f1e8}\u{1f1ed}".repeat(60));
        let line = Why::NotFound(long).words();
        assert!(line.contains('\u{2026}') && line.chars().count() < 120, "{line}");
        assert!(line.contains(&"\u{1f1e8}\u{1f1ed}".repeat(20)), "whole flags: {line}");
    }
}

#[cfg(test)]
mod kept_answer_tests;
