//! What the second hostile pass left of a shell's history (b1591): the 4 MiB that are read were held as a list of a string for each line, so two million
//! tiny lines were some 110 MB at once. The commands are now read from the end, and only what is listed (`KEEP` of them, each once) and how often
//! each was run is held. The first way, which read the lines from the top and held them all, stands below as the reference that the new one equals.

use super::*;
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;

// ---- the first way: the lines from the top, all held, then cleaned, then the newest of each ---------------------------------------------------------

fn old_clean(commands: Vec<String>) -> Vec<String> {
    commands.into_iter().map(|command| command.trim().to_string()).filter(|command| worth_looking_for(command)).collect()
}

fn old_parse(kind: Kind, bytes: &[u8]) -> Vec<String> {
    match kind {
        Kind::Zsh => {
            let text = String::from_utf8_lossy(&unmetafy(bytes)).into_owned();
            let mut commands = Vec::new();
            let mut lines = text.lines();
            while let Some(line) = lines.next() {
                let command = extended(line).unwrap_or(line);
                if continues(command) {
                    for next in lines.by_ref() {
                        if !continues(next) {
                            break;
                        }
                    }
                    continue;
                }
                if command.trim().is_empty() {
                    continue;
                }
                commands.push(command.to_string());
            }
            old_clean(commands)
        }
        Kind::Bash => {
            let text = String::from_utf8_lossy(bytes);
            old_clean(
                text.lines()
                    .filter(|line| {
                        let stamp = line.len() >= 10 && line.starts_with('#') && line[1..].bytes().all(|byte| byte.is_ascii_digit());
                        !(stamp || line.trim().is_empty())
                    })
                    .map(str::to_string)
                    .collect(),
            )
        }
        Kind::Fish => {
            let text = String::from_utf8_lossy(bytes);
            old_clean(text.lines().filter_map(|line| line.strip_prefix("- cmd: ")).filter_map(unescape_fish).collect())
        }
        Kind::PowerShell => {
            let text = String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes));
            let mut commands = Vec::new();
            let mut before = "";
            for line in text.lines() {
                if !(line.ends_with('`') || before.ends_with('`') || line.trim().is_empty()) {
                    commands.push(line.to_string());
                }
                before = line;
            }
            old_clean(commands)
        }
    }
}

/// The newest `KEEP` distinct commands, and how often each was in all of them.
fn old_counted(commands: Vec<String>) -> (Vec<String>, Counts) {
    let mut kept: Vec<String> = Vec::new();
    for command in commands.iter().rev() {
        if kept.len() < KEEP && !kept.contains(command) {
            kept.push(command.clone());
        }
    }
    let counts = kept.iter().map(|command| (command.clone(), commands.iter().filter(|other| *other == command).count() as u32)).collect();
    (kept, counts)
}

// ---- files of any shape ------------------------------------------------------------------------------------------------------------------------

/// A small generator that gives the same files on every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most as u64) as usize
    }
}

/// The lines that a shell's file can have in it, the ones that matter to each reader and the damaged: a line that goes on, one that goes on with its
/// backslash escaped, a blank, a stamp, a paste of a page, a command that only leaves, bytes that are no letter, the mark that zsh puts before the
/// bytes it means something by.
fn pieces(kind: Kind) -> Vec<Vec<u8>> {
    let common: Vec<&[u8]> = vec![b"ls -la", b"git status", b"cargo test", b"  padded  ", b"", b"   ", b"exit", b"clear", b"echo \xe9\xff", "ёжик 🦀".as_bytes(), b"x"];
    let mut all: Vec<Vec<u8>> = common.iter().map(|piece| piece.to_vec()).collect();
    all.push(vec![b'p'; 700]);
    match kind {
        Kind::Zsh => {
            for piece in [&b": 1700000000:0;cargo test"[..], b": 1700000012:3;ls -la", b": 12:0;", b": x:y;bad", b"echo a\\", b"echo b\\\\", b"\\", b": 5:0;more \\", b": 9:0;exit", b"a\x83\x20b", b"\x83"] {
                all.push(piece.to_vec());
            }
        }
        Kind::Bash => {
            for piece in [&b"#1700000000"[..], b"#12", b"# a note", b"#1234567890123", b"git log --oneline"] {
                all.push(piece.to_vec());
            }
        }
        Kind::Fish => {
            all = all.into_iter().map(|piece| [&b"- cmd: "[..], &piece].concat()).collect();
            for piece in [&b"  when: 1700000000"[..], b"  paths:", b"- cmd: a\\nb", b"- cmd: a\\\\b", b"- cmd: a\\tb", b"- cmd: trailing\\", b"- cmd: "] {
                all.push(piece.to_vec());
            }
        }
        // PSReadLine: one command to a line, a command of more lines has a backtick at the end of each but the last, and the file may begin with a mark.
        Kind::PowerShell => {
            for piece in [&b"Get-ChildItem -Recurse"[..], b"git status `", b"echo a`", b"`", b"``", b"\xef\xbb\xbfGet-Date", b"cd C:\\Users\\x", b"Write-Host 'a`b'"] {
                all.push(piece.to_vec());
            }
        }
    }
    all
}

fn file_of(kind: Kind, dice: &mut Dice) -> Vec<u8> {
    let pieces = pieces(kind);
    let mut bytes = Vec::new();
    for _ in 0..dice.below(120) {
        bytes.extend_from_slice(&pieces[dice.below(pieces.len())]);
        bytes.extend_from_slice(if dice.below(9) == 0 { b"\r\n" } else { b"\n" });
    }
    // The last line has its end or has not.
    if dice.below(3) == 0 {
        bytes.pop();
    }
    bytes
}

#[test]
fn the_commands_read_from_the_end_are_the_commands_that_were_read_from_the_top_for_any_file() {
    for kind in [Kind::Zsh, Kind::Bash, Kind::Fish, Kind::PowerShell] {
        let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
        for round in 0..600 {
            let bytes = file_of(kind, &mut dice);
            let old = old_parse(kind, &bytes);
            assert_eq!(parse(kind, &bytes), old, "{} round {round}: {:?}", kind.name(), String::from_utf8_lossy(&bytes));
            let (kept, counts) = counted_of(kind, &bytes);
            let (old_kept, old_counts) = old_counted(old);
            assert_eq!((kept, counts), (old_kept, old_counts), "{} round {round}: {:?}", kind.name(), String::from_utf8_lossy(&bytes));
        }
    }
}

#[test]
fn only_the_newest_distinct_commands_are_kept_and_all_of_a_kept_command_are_counted() {
    // 6,000 different commands and the first of them run again at the end: the 5,000 newest are kept, and the first is among them with its two runs.
    let mut text = String::new();
    for n in 0..6_000 {
        text.push_str(&format!("command {n}\n"));
    }
    text.push_str("command 0\ncommand 0\n");
    let (kept, counts) = counted_of(Kind::Bash, text.as_bytes());
    assert_eq!(kept.len(), KEEP);
    assert_eq!(kept[0], "command 0");
    assert_eq!(counts["command 0"], 3);
    assert_eq!(kept[1], "command 5999");
    assert!(!kept.iter().any(|command| command == "command 1000"), "the oldest are not kept");
    assert_eq!(counts.len(), KEEP, "a count is held for what is kept and for no other");
}

// ---- the 4 MiB of tiny lines ------------------------------------------------------------------------------------------------------------------

/// A file of exactly `TAIL` bytes (what a long history is cut to), made of `unit` over and over.
fn full_of(unit: &[u8]) -> Vec<u8> {
    let mut bytes = unit.repeat(TAIL as usize / unit.len());
    bytes.resize(TAIL as usize, b'\n');
    bytes
}

#[test]
fn a_history_of_millions_of_tiny_lines_is_read_with_no_more_held_than_the_file_and_what_is_kept() {
    let mut matrix = Matrix::new("history tiny lines");
    for (kind, unit) in [(Kind::Zsh, &b"x\n"[..]), (Kind::Bash, b"x\n"), (Kind::Fish, b"- cmd: x\n")] {
        let bytes = full_of(unit);
        let lines = (bytes.len() / unit.len()) as u32;
        matrix.cell(&format!("{} of one tiny command, as {}", bytes.len(), kind.name()), bytes.len() as u64, || {
            let scratch = Scratch::new("leftovers-history");
            let path = scratch.create().join("history");
            std::fs::write(&path, &bytes).unwrap();
            let (commands, counts) = load_counted(kind, &path).map_err(|error| format!("cannot read: {}", crate::io_words::why(&error)))?;
            if commands != ["x"] || counts.get("x").copied() != Some(lines) {
                return Err(format!("read {} commands and {:?} runs of x, wanted one and {lines}", commands.len(), counts.get("x")));
            }
            Ok(())
        });
    }
    for kind in [Kind::Zsh, Kind::Bash, Kind::Fish] {
        let mut text = String::new();
        let mut n = 0_u32;
        while text.len() < TAIL as usize + (64 << 10) {
            text.push_str(&if matches!(kind, Kind::Fish) { format!("- cmd: {n}\n") } else { format!("{n}\n") });
            n += 1;
        }
        let bytes = text.into_bytes();
        matrix.cell(&format!("{} different tiny commands, as {}", n, kind.name()), TAIL, || {
            let scratch = Scratch::new("leftovers-history");
            let path = scratch.create().join("history");
            std::fs::write(&path, &bytes).unwrap();
            let (commands, counts) = load_counted(kind, &path).map_err(|error| format!("cannot read: {}", crate::io_words::why(&error)))?;
            let newest = (n - 1).to_string();
            if commands.len() != KEEP || commands[0] != newest || counts.len() != KEEP || counts.values().any(|times| *times != 1) {
                return Err(format!("read {} commands, the first {:?}, with {} counts", commands.len(), commands.first(), counts.len()));
            }
            Ok(())
        });
    }
    matrix.end();
}
