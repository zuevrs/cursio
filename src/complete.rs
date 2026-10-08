//! What Tab offers at a prompt: the words the shell would complete the line
//! with, with what each is for, to be chosen from a list.
//!
//! Nothing is put in the shell for this. The line that is typed is read off the
//! screen (see `suggest`), and zsh is asked what it would offer for it, in a
//! shell of its own: `capture.zsh` runs the completion system there and says
//! what comes out of it, which is the same that Tab gives in the pane (the
//! subcommands of `git`, the flags of `cargo build`, the folders for `cd`) with
//! the words the completions have for each. So it knows as much as zsh does,
//! and has nothing of its own to keep up with the commands.
//!
//! zsh only. Another shell, or a pane on another computer, keeps its own Tab.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The script that asks zsh. It is given the folder, the file zsh keeps what
/// it knows of the completions in, and the line.
const CAPTURE: &str = include_str!("capture.zsh");

/// How many words are kept of what zsh offers: a list longer than this is not
/// one to choose from by looking.
const LIMIT: usize = 400;

/// How long zsh has to answer. Some completions ask a program (a branch of a
/// repository, a container) which can be slow, and then Tab is the shell's.
const PATIENCE: Duration = Duration::from_millis(3500);

/// How many rows of the list show at once.
pub const ROWS: usize = 8;

/// One word that the line could be completed with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// The word as it stands when it is taken: it takes the place of the word that
    /// is typed, from where that begins (so for a path it has the folders of it).
    pub word: String,
    /// What it is for, in the words of the completion (`switch branches`).
    pub note: String,
    /// It is a folder.
    pub dir: bool,
    /// The group the completion put it in (`main porcelain commands`): what
    /// is alike goes together. Empty for the common one.
    pub group: String,
    /// The completion has an order for the group that is not to be sorted.
    ordered: bool,
}

impl Candidate {
    #[cfg(test)]
    pub fn new(word: &str, note: &str) -> Candidate {
        Candidate { word: word.to_string(), note: note.to_string(), dir: word.ends_with('/'), group: String::new(), ordered: false }
    }

    /// What is shown for it: for a path the last step of it, since the steps before it
    /// are what was typed.
    pub fn label(&self) -> &str {
        let body = self.word.strip_suffix('/').unwrap_or(&self.word);
        match body.rfind('/') {
            Some(at) => &self.word[at + 1..],
            None => &self.word,
        }
    }
}

/// What the script said, as candidates.
pub fn parse(output: &str) -> Vec<Candidate> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let word = fields.next()?.trim_end();
            if word.is_empty() {
                return None;
            }
            let note = fields.next().unwrap_or("").trim().to_string();
            let dir = fields.next().unwrap_or("").contains('d');
            let group = match fields.next().unwrap_or("") {
                // What a completion that names no group is put in.
                "-default-" => "",
                named => named,
            };
            let ordered = fields.next().unwrap_or("") == "u";
            Some(Candidate {
                word: word.to_string(),
                note,
                dir: dir || word.ends_with('/'),
                group: group.replace('_', " "),
                ordered,
            })
        })
        .collect()
}

/// The words to choose from: one of each (the one with a note says more),
/// the groups in the order they came and each in the order of the alphabet,
/// unless the completion has an order of its own for it.
pub fn arrange(found: Vec<Candidate>) -> Vec<Candidate> {
    let mut kept: Vec<Candidate> = Vec::new();
    for candidate in found {
        match kept.iter_mut().find(|known| known.word == candidate.word) {
            Some(known) => {
                if known.note.is_empty() {
                    known.note = candidate.note;
                }
                known.dir |= candidate.dir;
            }
            None => kept.push(candidate),
        }
    }
    let mut groups: Vec<String> = Vec::new();
    for candidate in &kept {
        if !groups.contains(&candidate.group) {
            groups.push(candidate.group.clone());
        }
    }
    let rank = |candidate: &Candidate| groups.iter().position(|group| *group == candidate.group).unwrap_or(0);
    kept.sort_by(|a, b| {
        rank(a).cmp(&rank(b)).then_with(|| {
            if a.ordered {
                std::cmp::Ordering::Equal
            } else {
                a.word.to_lowercase().cmp(&b.word.to_lowercase())
            }
        })
    });
    kept.truncate(LIMIT);
    kept
}

/// Where the word that is being typed begins in a line: after the last space
/// that is not escaped nor inside quotes.
pub fn word_start(line: &str) -> usize {
    let mut start = 0;
    let mut escaped = false;
    let mut quote: Option<char> = None;
    for (at, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match (ch, quote) {
            ('\\', None | Some('"')) => escaped = true,
            ('\'' | '"', None) => quote = Some(ch),
            (open, Some(shut)) if open == shut => quote = None,
            (space, None) if space.is_whitespace() => start = at + space.len_utf8(),
            _ => {}
        }
    }
    start
}

/// What is typed to the shell to take `candidate` in place of the word that is
/// typed: the rest of it, when the word is the beginning of it, else the word
/// is erased and it is typed whole. A word that is not to be followed by more
/// of itself (a folder, a flag that takes a value) is not followed by a space.
pub fn insertion(typed: &str, candidate: &Candidate) -> String {
    let mut text = String::new();
    match candidate.word.strip_prefix(typed) {
        Some(rest) => text.push_str(rest),
        None => {
            text.extend(std::iter::repeat_n('\u{7f}', typed.chars().count()));
            text.push_str(&candidate.word);
        }
    }
    if !candidate.word.ends_with(['/', '=', '@', ':', ',']) {
        text.push(' ');
    }
    text
}

/// A list to choose from, narrowed by what is typed after it was made.
#[derive(Clone, Debug)]
pub struct Choices {
    all: Vec<Candidate>,
    /// The word as it is typed now.
    word: String,
    /// How long the word was when the list was made: with less typed than
    /// that the list is not for the line.
    from: usize,
    picked: usize,
    first: usize,
}

impl Choices {
    pub fn new(all: Vec<Candidate>, word: &str) -> Choices {
        Choices { all, word: word.to_string(), from: word.chars().count(), picked: 0, first: 0 }
    }

    pub fn word(&self) -> &str {
        &self.word
    }

    /// The words that are left of the list, which begin as the word that is
    /// typed does.
    pub fn shown(&self) -> Vec<&Candidate> {
        self.all.iter().filter(|candidate| candidate.word.starts_with(&self.word)).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.shown().is_empty()
    }

    pub fn len(&self) -> usize {
        self.shown().len()
    }

    /// Which of the words that are shown is chosen.
    pub fn picked(&self) -> usize {
        self.picked
    }

    /// Which of them is the first that is in view.
    pub fn first(&self) -> usize {
        self.first
    }

    /// Chooses the one that is `by` before or after the one that is chosen,
    /// and goes round at the ends.
    pub fn step(&mut self, by: isize) {
        let count = self.len() as isize;
        if count == 0 {
            return;
        }
        let at = self.picked as isize + by;
        // One step goes round; a page stops at the ends.
        let at = if by.abs() == 1 { at.rem_euclid(count) } else { at.clamp(0, count - 1) };
        self.pick(at as usize);
    }

    pub fn pick(&mut self, index: usize) {
        let count = self.len();
        if count == 0 {
            return;
        }
        self.picked = index.min(count - 1);
        if self.picked < self.first {
            self.first = self.picked;
        } else if self.picked >= self.first + ROWS {
            self.first = self.picked + 1 - ROWS;
        }
    }

    /// Text is typed after the word. Whether there is anything left to choose
    /// from: a space ends the word, and what no word begins with is not on
    /// the list.
    pub fn type_text(&mut self, text: &str) -> bool {
        if text.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
            return false;
        }
        self.word.push_str(text);
        self.picked = 0;
        self.first = 0;
        !self.is_empty()
    }

    /// A letter of the word is erased. Whether the list is still for the line:
    /// it was made for a word of some length, and is not for a shorter.
    pub fn erase(&mut self) -> bool {
        if self.word.pop().is_none() || self.word.chars().count() < self.from {
            return false;
        }
        self.picked = 0;
        self.first = 0;
        true
    }

    /// What to type to take the one that is chosen.
    pub fn take(&self) -> Option<String> {
        self.take_at(self.picked)
    }

    pub fn take_at(&self, index: usize) -> Option<String> {
        self.shown().get(index).map(|candidate| insertion(&self.word, candidate))
    }
}

// ---- asking zsh ----------------------------------------------------------

/// The zsh to ask: the user's, when it is that, else the system's.
fn zsh() -> Option<PathBuf> {
    let theirs = std::env::var_os("SHELL").map(PathBuf::from).filter(|shell| shell.file_name().is_some_and(|name| name == "zsh"));
    theirs
        .into_iter()
        .chain(["/bin/zsh", "/usr/bin/zsh", "/usr/local/bin/zsh", "/opt/homebrew/bin/zsh"].map(PathBuf::from))
        .find(|path| path.is_file())
}

/// Whether there is a zsh to ask.
pub fn available() -> bool {
    zsh().is_some()
}

/// Where the programs are that the completions run (`git` for the branches, `brew`):
/// a window that was started from the Dock has a short path, and the shell
/// the pane runs adds what the user keeps theirs in.
fn path() -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut dirs: Vec<String> = std::env::var("PATH").unwrap_or_default().split(':').filter(|dir| !dir.is_empty()).map(String::from).collect();
    for extra in [
        "/opt/homebrew/bin".to_string(),
        "/opt/homebrew/sbin".to_string(),
        "/usr/local/bin".to_string(),
        format!("{home}/.cargo/bin"),
        format!("{home}/.local/bin"),
        format!("{home}/.bun/bin"),
        format!("{home}/go/bin"),
        "/usr/bin".to_string(),
        "/bin".to_string(),
    ] {
        if !dirs.contains(&extra) {
            dirs.push(extra);
        }
    }
    dirs.join(":")
}

/// What zsh would complete `line` with, typed at a prompt in `dir`.
pub fn candidates(dir: &Path, line: &str) -> Result<Vec<Candidate>, String> {
    let data = crate::config::data_dir();
    let _ = std::fs::create_dir_all(&data);
    ask(dir, line, &data.join("zcompdump"), None)
}

/// The same, with the file zsh keeps what it knows of the completions in, and a
/// home for it (`None`: the user's).
fn ask(dir: &Path, line: &str, cache: &Path, home: Option<&Path>) -> Result<Vec<Candidate>, String> {
    if line.chars().any(char::is_control) {
        return Ok(Vec::new());
    }
    let shell = zsh().ok_or("zsh is not here")?;
    let mut command = Command::new(shell);
    command
        .args(["-f", "-c", CAPTURE, "cursio"])
        .arg(dir)
        .arg(cache)
        .arg(line)
        .env("PATH", path())
        .env("TERM", "dumb")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(home) = home {
        command.env("HOME", home);
    }
    if std::env::var_os("LC_ALL").is_none() && std::env::var_os("LANG").is_none() {
        command.env("LC_CTYPE", if cfg!(target_os = "macos") { "UTF-8" } else { "C.UTF-8" });
    }
    let mut child = command.spawn().map_err(|problem| problem.to_string())?;
    let mut out = child.stdout.take().ok_or("no output")?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = out.read_to_end(&mut bytes);
        bytes
    });
    let deadline = Instant::now() + PATIENCE;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(4)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    let bytes = reader.join().unwrap_or_default();
    let mut found = arrange(parse(&String::from_utf8_lossy(&bytes)));
    let own_home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    mark_folders(dir, home.unwrap_or(&own_home), line, &mut found);
    Ok(found)
}

/// A path zsh offers without saying it is a folder (`cd ../` does that) is one
/// when it is: it is shown as one and does not get a space after it. Only where
/// the word typed is a path, since `git checkout` offers names that are not.
fn mark_folders(dir: &Path, home: &Path, line: &str, found: &mut [Candidate]) {
    if !line[word_start(line)..].starts_with(['/', '~', '.']) {
        return;
    }
    for candidate in found.iter_mut().filter(|candidate| !candidate.dir) {
        let plain = unescaped(&candidate.word);
        let path = match plain.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => dir.join(&plain),
        };
        if path.is_dir() {
            candidate.dir = true;
            candidate.word.push('/');
        }
    }
}

/// A word as it is on disk: the backslashes that quote it for the line taken out.
fn unescaped(word: &str) -> String {
    let mut plain = String::with_capacity(word.len());
    let mut chars = word.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => plain.extend(chars.next()),
            other => plain.push(other),
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[Candidate]) -> Vec<&str> {
        list.iter().map(|candidate| candidate.word.as_str()).collect()
    }

    #[test]
    fn what_the_script_says_is_read_a_candidate_to_a_line() {
        let found = parse(
            "checkout\t switch branches\t\tmain_porcelain_commands\t\n\
             docs/\t\td\t-default-\t\n\
             \t\t\t\t\n\
             --all\tstage all\t\t-default-\tu\n",
        );
        assert_eq!(found.len(), 3, "a line with no word is left out");
        assert_eq!(found[0].word, "checkout");
        assert_eq!(found[0].note, "switch branches", "the space the completion puts before it is trimmed");
        assert_eq!(found[0].group, "main porcelain commands");
        assert!(found[1].dir && found[1].group.is_empty(), "-default- is no group");
        assert!(found[2].ordered && !found[2].dir);
    }

    #[test]
    fn a_word_is_listed_once_groups_keep_their_order_and_the_rest_is_alphabetical() {
        let mut main = Candidate::new("push", "update remote");
        main.group = "main".into();
        let mut other = Candidate::new("add", "stage");
        other.group = "other".into();
        let mut earlier = Candidate::new("commit", "");
        earlier.group = "main".into();
        let mut again = Candidate::new("commit", "record changes");
        again.group = "other".into();
        let list = arrange(vec![main, other, earlier, again]);
        assert_eq!(words(&list), ["commit", "push", "add"]);
        assert_eq!(list[0].note, "record changes", "the one with a note says more");
    }

    #[test]
    fn a_group_with_an_order_of_its_own_is_left_in_it() {
        let mut one = Candidate::new("zeta", "");
        one.ordered = true;
        let mut two = Candidate::new("alpha", "");
        two.ordered = true;
        assert_eq!(words(&arrange(vec![one, two])), ["zeta", "alpha"]);
    }

    #[test]
    fn no_more_than_the_limit_is_kept() {
        let many: Vec<Candidate> = (0..LIMIT + 50).map(|n| Candidate::new(&format!("w{n:04}"), "")).collect();
        assert_eq!(arrange(many).len(), LIMIT);
    }

    #[test]
    fn a_word_begins_after_the_last_space_that_is_not_escaped_or_quoted() {
        let begins = |line: &str| line[word_start(line)..].to_string();
        assert_eq!(begins("git ch"), "ch");
        assert_eq!(begins("ls "), "");
        assert_eq!(begins("cd my\\ dir/su"), "my\\ dir/su");
        assert_eq!(begins("echo 'a b"), "'a b");
        assert_eq!(begins("git commit -m \"hello wor"), "\"hello wor");
        assert_eq!(begins("echo 'a b' c"), "c");
        assert_eq!(begins("cargo"), "cargo");
        assert_eq!(begins("a\tb"), "b");
    }

    #[test]
    fn taking_a_word_types_the_rest_of_it_or_puts_it_in_place_of_what_is_typed() {
        let checkout = Candidate::new("checkout", "");
        assert_eq!(insertion("ch", &checkout), "eckout ");
        assert_eq!(insertion("checkout", &checkout), " ", "a word that is typed whole only gets its space");
        // A folder is followed by more of the path.
        assert_eq!(insertion("sr", &Candidate::new("src/", "")), "c/");
        // A flag that takes a value is not followed by a space.
        assert_eq!(insertion("--au", &Candidate::new("--author=", "")), "thor=");
        // What does not begin as the word is typed does: it takes its place.
        assert_eq!(insertion("Doc", &Candidate::new("~/Documents/", "")), "\u{7f}\u{7f}\u{7f}~/Documents/");
    }

    #[test]
    fn what_is_shown_of_a_path_is_its_last_step() {
        assert_eq!(Candidate::new("src/main.rs", "").label(), "main.rs");
        assert_eq!(Candidate::new("~/proj/src/", "").label(), "src/");
        assert_eq!(Candidate::new("checkout", "").label(), "checkout");
        assert_eq!(Candidate::new("docs/", "").label(), "docs/");
    }

    fn list() -> Choices {
        Choices::new(
            vec![
                Candidate::new("checkout", "switch"),
                Candidate::new("cherry", "find"),
                Candidate::new("cherry-pick", "apply"),
                Candidate::new("clone", "copy"),
            ],
            "c",
        )
    }

    #[test]
    fn what_is_typed_narrows_the_list_and_a_space_or_nothing_left_ends_it() {
        let mut choices = list();
        assert_eq!(choices.len(), 4);
        assert!(choices.type_text("h"));
        assert_eq!(choices.word(), "ch");
        assert_eq!(choices.len(), 3);
        assert!(choices.type_text("e"));
        assert_eq!(choices.len(), 3);
        assert!(!choices.type_text("z"), "nothing begins so");
        let mut spaced = list();
        assert!(!spaced.type_text(" "), "a space ends the word");
    }

    #[test]
    fn erasing_widens_the_list_back_to_the_word_it_was_made_for_and_no_further() {
        let mut choices = list();
        assert!(choices.type_text("h"));
        assert!(choices.erase());
        assert_eq!(choices.len(), 4);
        assert!(!choices.erase(), "the list was made for the word as it was: with less it is not for the line");
    }

    #[test]
    fn a_step_goes_round_a_page_stops_and_the_view_follows_the_choice() {
        let many: Vec<Candidate> = (0..20).map(|n| Candidate::new(&format!("w{n:02}"), "")).collect();
        let mut choices = Choices::new(many, "w");
        choices.step(-1);
        assert_eq!(choices.picked(), 19, "from the first, back goes to the last");
        assert_eq!(choices.first(), 20 - ROWS);
        choices.step(1);
        assert_eq!((choices.picked(), choices.first()), (0, 0), "and forward from the last goes to the first");
        choices.step(ROWS as isize);
        assert_eq!(choices.picked(), ROWS);
        assert_eq!(choices.first(), 1, "the chosen one is the last in view");
        choices.step(100);
        assert_eq!(choices.picked(), 19, "a page does not go round");
    }

    #[test]
    fn what_is_taken_is_the_chosen_word_in_place_of_what_is_typed() {
        let mut choices = list();
        choices.type_text("h");
        choices.step(1);
        assert_eq!(choices.take().as_deref(), Some("erry "), "cherry, after ch");
        assert_eq!(choices.take_at(0).as_deref(), Some("eckout "));
        assert_eq!(choices.take_at(9), None);
    }

    /// What zsh offers in a folder with a few things in it: it needs a zsh, and
    /// is left out where there is none.
    #[test]
    fn zsh_is_asked_what_it_would_offer() {
        if !available() {
            return;
        }
        let home = std::env::temp_dir().join(format!("cursio-complete-test-{}", std::process::id()));
        let work = home.join("work");
        std::fs::create_dir_all(work.join("beta")).unwrap();
        std::fs::write(work.join("alpha.txt"), "").unwrap();
        std::fs::write(work.join("album one.txt"), "").unwrap();
        // A home of its own, so that nothing of the user's is read or written.
        let cache = home.join("zcompdump");
        let ask = |line: &str| ask(&work, line, &cache, Some(&home)).unwrap();

        let files = ask("ls al");
        let files = words(&files);
        assert!(files.contains(&"alpha.txt"), "{files:?}");
        assert!(files.contains(&"album\\ one.txt"), "a name with a space comes quoted for the line: {files:?}");
        let folders = ask("cd ");
        assert_eq!(words(&folders), ["beta/"], "cd offers folders only");
        assert!(folders[0].dir);
        assert!(words(&ask("echo $HO")).contains(&"$HOME"));
        assert!(ask("ls \u{1}").is_empty(), "a line with a control character is not asked");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_path_that_is_a_folder_is_marked_as_one_where_the_word_is_a_path() {
        let top = std::env::temp_dir().join(format!("cursio-folders-test-{}", std::process::id()));
        let here = top.join("here");
        std::fs::create_dir_all(top.join("some dir")).unwrap();
        std::fs::create_dir_all(top.join("proj")).unwrap();
        std::fs::create_dir_all(&here).unwrap();
        std::fs::write(top.join("file"), "").unwrap();
        let found = || {
            vec![
                Candidate::new("../proj", ""),
                Candidate::new("../some\\ dir", ""),
                Candidate::new("../file", ""),
                Candidate::new("../none", ""),
                Candidate::new("../done/", ""),
            ]
        };

        let mut marked = found();
        mark_folders(&here, &top, "cd ../", &mut marked);
        assert_eq!(words(&marked), ["../proj/", "../some\\ dir/", "../file", "../none", "../done/"]);
        assert_eq!(marked.iter().map(|candidate| candidate.dir).collect::<Vec<_>>(), [true, true, false, false, true]);

        // The home is `~`.
        let mut home = vec![Candidate::new("~/proj", "")];
        mark_folders(&here, &top, "ls ~/", &mut home);
        assert_eq!(words(&home), ["~/proj/"]);

        // A word that is not a path is not looked up: `git checkout proj` is a branch, not a folder.
        let mut names = vec![Candidate::new("proj", "")];
        mark_folders(&top, &top, "git checkout ", &mut names);
        assert_eq!(words(&names), ["proj"]);
        assert!(!names[0].dir);
        let _ = std::fs::remove_dir_all(&top);
    }
}
