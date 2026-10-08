//! The commands that were run in a shell before, read from the file the shell
//! keeps them in, so that they can be searched and put on the command line
//! again.
//!
//! Nothing is installed in the shell for this: its own file is read, as `fc`
//! or `history` would. A shell writes that file when it ends, unless it is told
//! to write each command as it is run, which is why Cursio starts zsh that way
//! (see `pty`); bash and fish do what they are set to do.

use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// The shells whose history files are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Zsh,
    Bash,
    Fish,
}

impl Kind {
    /// From the name of a program, as it is in a process list or in `$SHELL`:
    /// `zsh`, `-zsh` (a login shell), `/bin/zsh`.
    pub fn of(program: &str) -> Option<Kind> {
        let name = program.trim().trim_start_matches('-');
        match name.rsplit('/').next()? {
            "zsh" => Some(Kind::Zsh),
            // The system's `sh` is bash on a Mac, and keeps its commands there.
            "bash" | "sh" => Some(Kind::Bash),
            "fish" => Some(Kind::Fish),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Zsh => "zsh",
            Kind::Bash => "bash",
            Kind::Fish => "fish",
        }
    }
}

/// What decides where the files are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Env {
    pub home: Option<PathBuf>,
    /// Where zsh looks for its files instead of `home`.
    pub zdotdir: Option<PathBuf>,
    /// Where fish keeps its data instead of `home/.local/share`.
    pub data_home: Option<PathBuf>,
}

impl Env {
    pub fn current() -> Env {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        Env {
            home: var("HOME"),
            zdotdir: var("ZDOTDIR"),
            data_home: var("XDG_DATA_HOME"),
        }
    }
}

/// The file the shell of this kind writes its commands to, where the shell
/// puts it unless it was told elsewhere.
pub fn file_for(kind: Kind, env: &Env) -> Option<PathBuf> {
    Some(match kind {
        Kind::Zsh => env.zdotdir.as_ref().or(env.home.as_ref())?.join(".zsh_history"),
        Kind::Bash => env.home.as_ref()?.join(".bash_history"),
        Kind::Fish => env
            .data_home
            .clone()
            .or_else(|| env.home.as_ref().map(|home| home.join(".local/share")))?
            .join("fish/fish_history"),
    })
}

/// How much of the end of a file is read: the commands of years are not
/// wanted, and the file of someone who never clears it may be large.
const TAIL: u64 = 4 << 20;
/// How many different commands are kept.
const KEEP: usize = 5000;
/// A command longer than this is a paste of something else, not one to be
/// found again by a few letters.
const LONGEST: usize = 600;

/// The commands in the file of a shell, the latest first, each one once.
pub fn load(kind: Kind, path: &Path) -> std::io::Result<Vec<String>> {
    let mut file = std::fs::File::open(path)?;
    let length = file.metadata()?.len();
    let mut bytes = Vec::new();
    if length > TAIL {
        file.seek(SeekFrom::Start(length - TAIL))?;
        file.take(TAIL).read_to_end(&mut bytes)?;
        // The first line is probably cut: it is not trusted.
        if let Some(at) = bytes.iter().position(|&byte| byte == b'\n') {
            bytes.drain(..=at);
        }
    } else {
        file.read_to_end(&mut bytes)?;
    }
    Ok(latest_first(parse(kind, &bytes)))
}

/// The commands of a file as the shell wrote it, the oldest first, and as
/// often as they were run. A command of more than one line is left out: put
/// on a command line it could not be told from being run.
pub fn parse(kind: Kind, bytes: &[u8]) -> Vec<String> {
    match kind {
        Kind::Zsh => parse_zsh(bytes),
        Kind::Bash => parse_bash(bytes),
        Kind::Fish => parse_fish(bytes),
    }
}

/// zsh writes the bytes that mean something to it (those from 0x83 to 0xa2,
/// which are the second bytes of most Cyrillic letters) as a marker and the
/// byte changed: they are put back.
fn unmetafy(bytes: &[u8]) -> Vec<u8> {
    const META: u8 = 0x83;
    let mut out = Vec::with_capacity(bytes.len());
    let mut bytes = bytes.iter().copied();
    while let Some(byte) = bytes.next() {
        if byte == META {
            if let Some(next) = bytes.next() {
                out.push(next ^ 32);
            }
        } else {
            out.push(byte);
        }
    }
    out
}

fn parse_zsh(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(&unmetafy(bytes)).into_owned();
    let mut commands = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        // `: 1700000000:0;command`, when the history has times.
        let command = extended(line).unwrap_or(line);
        // A line that ends in a backslash goes on in the next one: a command of
        // more than one line, which is left out, with all its lines.
        if continues(command) {
            for next in lines.by_ref() {
                if !continues(next) {
                    break;
                }
            }
            continue;
        }
        commands.push(command.to_string());
    }
    clean(commands)
}

/// Whether a line ends in a backslash that is not itself escaped.
fn continues(line: &str) -> bool {
    (line.len() - line.trim_end_matches('\\').len()) % 2 == 1
}

/// The command of a line of the form `: <time>:<seconds>;<command>`.
fn extended(line: &str) -> Option<&str> {
    let rest = line.strip_prefix(": ")?;
    let (stamp, command) = rest.split_once(';')?;
    let (time, seconds) = stamp.split_once(':')?;
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    (digits(time) && digits(seconds)).then_some(command)
}

fn parse_bash(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    clean(
        text.lines()
            // `#1700000000`, which a bash set to keep times writes before each
            // command.
            .filter(|line| {
                !(line.len() >= 10 && line.starts_with('#') && line[1..].bytes().all(|byte| byte.is_ascii_digit()))
            })
            .map(str::to_string)
            .collect(),
    )
}

fn parse_fish(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    clean(
        text.lines()
            .filter_map(|line| line.strip_prefix("- cmd: "))
            .filter_map(unescape_fish)
            .collect(),
    )
}

/// fish writes a backslash as two and a line break as `\n`. A command with a
/// line break in it is not given.
fn unescape_fish(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('n') => return None,
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    Some(out)
}

/// Takes out what is nothing to look for: an empty line, a paste of a page,
/// and the commands that only leave.
fn clean(commands: Vec<String>) -> Vec<String> {
    commands
        .into_iter()
        .map(|command| command.trim().to_string())
        .filter(|command| {
            !command.is_empty()
                && command.chars().count() <= LONGEST
                && !matches!(command.as_str(), "exit" | "logout" | "clear")
        })
        .collect()
}

/// The commands newest first, each only as it was last run.
pub fn latest_first(commands: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for command in commands.into_iter().rev() {
        if seen.insert(command.clone()) {
            out.push(command);
            if out.len() == KEEP {
                break;
            }
        }
    }
    out
}

/// A path as a person would say it: `~/.zsh_history`.
pub fn shown(path: &Path, env: &Env) -> String {
    if let Some(home) = &env.home
        && let Ok(rest) = path.strip_prefix(home)
    {
        return format!("~/{}", rest.display());
    }
    path.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|text| text.to_string()).collect()
    }

    #[test]
    fn a_shell_is_known_by_its_name() {
        assert_eq!(Kind::of("zsh"), Some(Kind::Zsh));
        assert_eq!(Kind::of("-zsh"), Some(Kind::Zsh));
        assert_eq!(Kind::of("/bin/zsh"), Some(Kind::Zsh));
        assert_eq!(Kind::of("/opt/homebrew/bin/fish"), Some(Kind::Fish));
        assert_eq!(Kind::of("-bash"), Some(Kind::Bash));
        assert_eq!(Kind::of("/bin/sh"), Some(Kind::Bash));
        assert_eq!(Kind::of("nu"), None);
        assert_eq!(Kind::of("claude"), None);
        assert_eq!(Kind::of(""), None);
    }

    #[test]
    fn each_shell_keeps_its_commands_where_it_does() {
        let env = Env {
            home: Some("/Users/me".into()),
            ..Env::default()
        };
        assert_eq!(file_for(Kind::Zsh, &env), Some("/Users/me/.zsh_history".into()));
        assert_eq!(file_for(Kind::Bash, &env), Some("/Users/me/.bash_history".into()));
        assert_eq!(
            file_for(Kind::Fish, &env),
            Some("/Users/me/.local/share/fish/fish_history".into())
        );
        let moved = Env {
            home: Some("/Users/me".into()),
            zdotdir: Some("/Users/me/.config/zsh".into()),
            data_home: Some("/data".into()),
        };
        assert_eq!(file_for(Kind::Zsh, &moved), Some("/Users/me/.config/zsh/.zsh_history".into()));
        assert_eq!(file_for(Kind::Fish, &moved), Some("/data/fish/fish_history".into()));
        // Without a home there is nowhere to look, unless told.
        assert_eq!(file_for(Kind::Bash, &Env::default()), None);
        assert_eq!(file_for(Kind::Zsh, &Env::default()), None);
    }

    #[test]
    fn zsh_with_and_without_times() {
        let plain = parse(Kind::Zsh, b"ls -la\ngit status\n");
        assert_eq!(plain, strings(&["ls -la", "git status"]));
        let timed = parse(Kind::Zsh, b": 1700000000:0;ls -la\n: 1700000012:3;git status\n");
        assert_eq!(timed, plain);
        // A command that only looks like the form is kept as it is.
        assert_eq!(parse(Kind::Zsh, b": hello; world\n"), strings(&[": hello; world"]));
    }

    #[test]
    fn zsh_puts_back_what_it_changed() {
        // "чудо": the second bytes of ч and у are 0x87 and 0x83, and zsh writes
        // those as a marker and the byte with bit 5 flipped.
        let text = "echo чудо";
        let mut written = Vec::new();
        for byte in text.bytes() {
            if (0x83..=0xa2).contains(&byte) {
                written.push(0x83);
                written.push(byte ^ 32);
            } else {
                written.push(byte);
            }
        }
        assert_ne!(written, text.as_bytes(), "the sample has to have such bytes");
        written.push(b'\n');
        assert_eq!(parse(Kind::Zsh, &written), strings(&[text]));
    }

    #[test]
    fn zsh_commands_of_several_lines_are_left_out_whole() {
        let file = b": 1:0;echo before\n: 2:0;for f in a b; do\\\n  echo $f\\\ndone\n: 3:0;echo after\n";
        assert_eq!(parse(Kind::Zsh, file), strings(&["echo before", "echo after"]));
        // A backslash that is itself escaped ends the line.
        assert_eq!(parse(Kind::Zsh, b"echo a\\\\\nnext\n"), strings(&["echo a\\\\", "next"]));
    }

    #[test]
    fn bash_leaves_out_the_times() {
        let file = b"#1700000000\nls\n#1700000005\ngit log --oneline\n# a note\n";
        assert_eq!(parse(Kind::Bash, file), strings(&["ls", "git log --oneline", "# a note"]));
    }

    #[test]
    fn fish_commands_are_the_cmd_lines() {
        let file = b"- cmd: git status\n  when: 1700000000\n- cmd: echo a\\\\b\n  when: 1700000001\n  paths:\n    - a.txt\n- cmd: for x in 1 2\\n echo $x\\nend\n  when: 3\n- cmd: ls\n";
        assert_eq!(parse(Kind::Fish, file), strings(&["git status", "echo a\\b", "ls"]));
    }

    #[test]
    fn what_is_nothing_to_look_for_is_left_out() {
        let long = "x".repeat(LONGEST + 1);
        let file = format!("\n   \nexit\nclear\nlogout\n{long}\n  ls  \n");
        assert_eq!(parse(Kind::Bash, file.as_bytes()), strings(&["ls"]));
    }

    #[test]
    fn the_latest_comes_first_and_each_is_there_once() {
        let all = strings(&["a", "b", "a", "c", "b"]);
        assert_eq!(latest_first(all), strings(&["b", "c", "a"]));
        let many: Vec<String> = (0..KEEP + 50).map(|n| format!("command {n}")).collect();
        let kept = latest_first(many);
        assert_eq!(kept.len(), KEEP);
        assert_eq!(kept[0], format!("command {}", KEEP + 49));
    }

    #[test]
    fn a_file_is_read_from_its_end_and_a_missing_one_is_told() {
        let dir = std::env::temp_dir().join(format!("cursio-history-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(".bash_history");
        std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
        assert_eq!(load(Kind::Bash, &path).unwrap(), strings(&["three", "two", "one"]));
        // A file longer than what is read: the end of it is, from a whole line.
        let line = "a".repeat(99);
        let count = (TAIL as usize) / 100 + 10;
        let mut big = String::new();
        for n in 0..count {
            big.push_str(&format!("{n}{line}\n"));
        }
        assert!(big.len() as u64 > TAIL);
        std::fs::write(&path, &big).unwrap();
        let commands = load(Kind::Bash, &path).unwrap();
        assert_eq!(commands[0], format!("{}{line}", count - 1));
        assert_eq!(commands.len(), KEEP);
        assert!(commands.iter().all(|command| command.ends_with(&line)));
        assert!(load(Kind::Bash, &dir.join("missing")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_path_is_shown_from_home() {
        let env = Env {
            home: Some("/Users/me".into()),
            ..Env::default()
        };
        assert_eq!(shown(Path::new("/Users/me/.zsh_history"), &env), "~/.zsh_history");
        assert_eq!(shown(Path::new("/etc/zsh_history"), &env), "/etc/zsh_history");
    }
}
