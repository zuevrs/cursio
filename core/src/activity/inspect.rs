//! What a shell command is once the shell that was put round it and the folder it goes to first are taken away
//! (`/bin/zsh -lc 'cd /p && rg -n "x" src'` is `rg -n "x" src`), and the commands that only look: a cat, a head, an ls, an rg. A row of the
//! Thread says such a command as what it looks at (`Read src/main.rs`, `Listed files in src`, `Searched x in src`), quietly, as the row of a
//! read or a search that the agent makes with a tool of its own is said, and keeps the command itself for the card it opens to.

use super::{LONGEST_SEARCH, grep_words, shell_words, takes_a_value};

/// What a command that only looks does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Looks {
    /// A file, or a part of one, is read: `cat`, `head`, `tail`, `nl`, `sed -n '1,40p'`.
    Read,
    /// A folder is listed: `ls`, `find` with no name to look for, `rg --files`.
    List,
    /// Files are searched for a pattern or a name: `rg`, `grep`, `find -name`.
    Search,
}

/// How many places a row names before it says only how many there are.
const NAMED: usize = 3;

// ---- the shell round a command and the folder before it --------------------------------------------------------------------

/// The script of a shell that was started only to run it (`/bin/zsh -lc 'ls'`, `bash -c "cargo test"`, `sh -c ls`): the one word that follows
/// the `-c`, when it is a slice of the line as it stands (quotes of one kind, no escape in it) and nothing comes after it. Any other shell line
/// (a script that takes arguments, a quote that is put together from pieces) is left as it is, whole: a row that says it wrongly is worse than
/// one that says the wrapper.
pub(super) fn unwrapped(line: &str) -> Option<&str> {
    let (program, mut rest) = line.trim().split_once(char::is_whitespace)?;
    if !matches!(crate::os_paths::last_part(program), "sh" | "bash" | "zsh" | "dash" | "ksh" | "fish") {
        return None;
    }
    // The flags that come before the script: `-lc`, `-l -c`, `-ic`. The letters that are known (`l` login, `i` interactive, `c` the script
    // follows) are read; any other flag is a shell that does something else and is not unwrapped.
    loop {
        rest = rest.trim_start();
        let (flag, after) = rest.split_once(char::is_whitespace)?;
        let letters = flag.strip_prefix('-').filter(|letters| !letters.is_empty() && !letters.starts_with('-'))?;
        if !letters.chars().all(|letter| matches!(letter, 'l' | 'i' | 'c')) {
            return None;
        }
        rest = after;
        if letters.contains('c') {
            break;
        }
    }
    quoted_word(rest.trim())
}

/// The inside of a word that is quoted (or that has nothing to quote), where the word is all that `text` holds and the inside is the same
/// characters as the line has them: a double quote with a backslash in it is not.
fn quoted_word(text: &str) -> Option<&str> {
    let open = text.chars().next()?;
    match open {
        '\'' => text[1..].strip_suffix('\'').filter(|inner| !inner.contains('\'')),
        '"' => text[1..].strip_suffix('"').filter(|inner| !inner.contains(['"', '\\'])),
        _ => (!text.contains(char::is_whitespace) && !text.contains(['\'', '"', '\\'])).then_some(text),
    }
}

/// What follows `cd DIR &&` (or `cd DIR;`) when `text` begins with that: a command that is sent to a folder first says what it does there, and
/// the folder is in the card that the row opens to. `cd` with no `&&` or `;` after its folder is the whole command and is not read here.
pub(super) fn after_cd(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("cd")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    let end = match rest.chars().next()? {
        quote @ ('\'' | '"') => 1 + rest[1..].find(quote)? + 1,
        _ => rest.find(|c: char| c.is_whitespace() || matches!(c, ';' | '&')).unwrap_or(rest.len()),
    };
    if end == 0 {
        return None;
    }
    let after = rest[end..].trim_start();
    let after = after.strip_prefix("&&").or_else(|| after.strip_prefix(';'))?;
    Some(after.trim_start())
}

// ---- the commands that only look ---------------------------------------------------------------------------------------------

/// What a command only looks at, if that is all it does: what it does, and the words that say what it is done to (a path, `files in src`,
/// `pattern in places`). The command may be the line of a shell as the agent worded it; the wrapper and the folder before it are taken away
/// first (`command_words`). One command and plain: a pipe, a list of commands, a redirection, a substitution or a line break outside quotes
/// is a script, and so is a flag that makes the command do more than look (`sed -i`, `find -exec`, `tail -f`), and a command that reads no
/// file of its own (`cat` with none) reads what another sends it; these are none, and the row says the command as it always did.
pub fn inspection(command: &str) -> Option<(Looks, String)> {
    let line = super::command_words(command);
    if line.len() > LONGEST_SEARCH || !is_plain(line) {
        return None;
    }
    let words = shell_words(line)?;
    let (program, args) = words.split_first()?;
    let name = crate::os_paths::last_part(&program.0);
    let is_flag = |(word, quoted): &(String, bool)| !quoted && word.len() > 1 && word.starts_with('-') && word != "--";
    let others = |args: &[(String, bool)]| args.iter().filter(|word| !is_flag(word) && (word.1 || word.0 != "--")).map(|word| word.0.clone()).collect::<Vec<String>>();
    match name {
        "cat" | "nl" => read_of(&others(args)),
        "head" | "tail" => {
            let mut files = Vec::new();
            let mut at = 0;
            while let Some(word) = args.get(at) {
                at += 1;
                if !is_flag(word) {
                    files.push(word.0.clone());
                } else if name == "tail" && !word.0.starts_with("--") && word.0[1..].contains(['f', 'F']) || matches!(word.0.as_str(), "--follow" | "--retry") {
                    // A tail that goes on for ever is not a look at a file.
                    return None;
                } else if matches!(word.0.as_str(), "-n" | "-c" | "--lines" | "--bytes") {
                    at += 1;
                }
            }
            read_of(&files)
        }
        "sed" => sed_read(args),
        "ls" => Some((Looks::List, folder_words(&others(args)))),
        "rg" | "grep" | "egrep" | "fgrep" => {
            if args.iter().any(|word| !word.1 && matches!(word.0.as_str(), "--help" | "--version" | "--type-list" | "-V")) {
                return None;
            }
            let after = line[line.find(char::is_whitespace)?..].trim_start();
            if name == "rg" && args.iter().any(|word| !word.1 && word.0 == "--files") {
                let (mut places, mut at) = (Vec::new(), 0);
                while let Some(word) = args.get(at) {
                    at += 1;
                    if is_flag(word) {
                        at += usize::from(takes_a_value(&word.0));
                    } else {
                        places.push(word.0.clone());
                    }
                }
                return Some((Looks::List, folder_words(&places)));
            }
            grep_words(after).map(|said| (Looks::Search, said))
        }
        "find" => find_look(args),
        _ => None,
    }
}

/// A read of the files named: their names where there are few, how many where there are more.
fn read_of(files: &[String]) -> Option<(Looks, String)> {
    match files.len() {
        0 => None,
        1..=NAMED => Some((Looks::Read, files.join(", "))),
        many => Some((Looks::Read, format!("{many} files"))),
    }
}

/// What a listing says: the folders it lists, or only `files` for the folder it was started in (`ls`, `ls .`).
fn folder_words(places: &[String]) -> String {
    let places: Vec<&str> = places.iter().map(String::as_str).filter(|place| !matches!(*place, "." | "./")).collect();
    match places.len() {
        0 => "files".to_string(),
        1..=NAMED => format!("files in {}", places.join(", ")),
        many => format!("files in {many} folders"),
    }
}

/// `sed -n '1,40p' FILE`: a read of a part of a file. A `sed` that edits in place, or has a script of its own (`-e`, `-f`, anything that is not
/// the printing of lines) is the command it is.
fn sed_read(args: &[(String, bool)]) -> Option<(Looks, String)> {
    let (mut quiet, mut script, mut files) = (false, None::<&str>, Vec::new());
    for word in args {
        let (text, quoted) = (word.0.as_str(), word.1);
        if !quoted && text.len() > 1 && text.starts_with('-') && text != "--" {
            match text {
                "--quiet" | "--silent" => quiet = true,
                _ if text.starts_with("--") => return None,
                _ => {
                    let letters = &text[1..];
                    if letters.contains(['i', 'e', 'f']) || !letters.chars().all(|letter| matches!(letter, 'n' | 'E' | 'r' | 's')) {
                        return None;
                    }
                    quiet |= letters.contains('n');
                }
            }
        } else if script.is_none() {
            script = Some(text);
        } else {
            files.push(text.to_string());
        }
    }
    let prints_lines = script.is_some_and(|script| {
        let script = script.trim();
        script.ends_with('p') && script.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '$' | '+' | '~' | 'p' | ';' | ' '))
    });
    if quiet && prints_lines { read_of(&files) } else { None }
}

/// `find PLACES [-name PATTERN]`: a search for a name where a name is asked for, else a listing. A `find` that acts on what it finds
/// (`-exec`, `-delete`, a file that it writes) is the command it is.
fn find_look(args: &[(String, bool)]) -> Option<(Looks, String)> {
    const ACTS: [&str; 9] = ["-exec", "-execdir", "-ok", "-okdir", "-delete", "-fprint", "-fprint0", "-fprintf", "-fls"];
    const NAMES: [&str; 7] = ["-name", "-iname", "-path", "-ipath", "-wholename", "-regex", "-iregex"];
    if args.iter().any(|word| !word.1 && ACTS.contains(&word.0.as_str())) {
        return None;
    }
    let tests = args.iter().position(|word| !word.1 && (word.0.starts_with('-') || matches!(word.0.as_str(), "(" | "!"))).unwrap_or(args.len());
    let places: Vec<String> = args[..tests].iter().map(|word| word.0.clone()).collect();
    let asked = args[tests..].windows(2).find_map(|pair| (!pair[0].1 && NAMES.contains(&pair[0].0.as_str())).then(|| pair[1].0.clone()));
    match asked {
        Some(pattern) => {
            let places: Vec<&str> = places.iter().map(String::as_str).filter(|place| !matches!(*place, "." | "./")).collect();
            Some((Looks::Search, if places.is_empty() { pattern } else { format!("{pattern} in {}", places.join(", ")) }))
        }
        None => Some((Looks::List, folder_words(&places))),
    }
}

/// Whether a line is one command and plain: outside quotes it has no pipe, `&`, `;`, redirection, bracket, substitution, brace, backtick or line
/// break, and inside double quotes no substitution (`$name`, `$(`, a backtick). A `$` that ends a pattern in quotes (`"fn main$"`) is a pattern.
/// A backslash outside quotes in front of what a name begins with (a letter, a digit, `_` or `.`) is no plain line either: it is the separator of a PC's path
/// (`src\main.rs`, `src\.env`), which a shell takes for an escape and drops (`srcmain.rs`) and the PC's own shells do not, so the line is left whole and the row
/// does not name a file that nothing named. A backslash that escapes a space, a quote, a backslash or a character of the shell's own is read as it was.
fn is_plain(line: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(open), _) if ch == open => quote = None,
            (None, '\\') if chars.peek().is_some_and(|next| next.is_alphanumeric() || matches!(next, '_' | '.')) => return false,
            (Some('"') | None, '\\') => {
                chars.next();
            }
            (Some('"'), '`') => return false,
            (Some('"'), '$') => {
                if chars.peek().is_some_and(|next| next.is_alphanumeric() || matches!(next, '_' | '(' | '{' | '@' | '*' | '?' | '#' | '!' | '$')) {
                    return false;
                }
            }
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(ch),
            (None, '|' | '&' | ';' | '<' | '>' | '(' | ')' | '`' | '$' | '{' | '}' | '\n' | '\r') => return false,
            _ => {}
        }
    }
    quote.is_none()
}
