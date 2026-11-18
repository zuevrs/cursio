//! What a scripted run says a pane runs: the step `procs` (b949).
//!
//! Under the golden check the window never looks at the machine for the programs of a pane (`cached_pane_procs`), so the card of a pane's
//! programs, the word in its head and the card of its tab have nothing to show. A scene that left the golden clock to let the window look
//! drew what the machine had at that moment, a memory word that moves between two draws of one scene (`4 MB`, then `13 MB`), and so it
//! could not be a golden picture twice the same. A scene gives the sample as words instead, and the window reads it as it reads a real
//! one: the same names for the same arguments (`friendly_name`, `command_words`), the same rows (`proc_rows`), the same memory words
//! (`format_rss`), and it is never looked at again, so nothing in it moves.

use crate::project::{ProcStat, command_words, is_agent_machinery, is_cursio_helper};
use crate::running::{Left, StopState};

/// The pid of the shell that the programs of a seeded sample are children of. It is no row and is not in the sample. A system gives no pid
/// as high as this (a Mac's stop at 99,999, a Linux kernel's at 4,194,304), so a signal that went to one by mistake would find nothing.
const SHELL: u32 = 2_000_000_000;

/// The sample that `words` say: programs divided by `;`, each `COMMAND | MEMORY` or `COMMAND | MEMORY | FOLDER`, in the order they are given
/// (the first has the pid `SHELL + 1`, the next one more: a program is its place in the words, so one that keeps its place in the next step is the
/// same process as far as the rows can tell, and one that is left out has ended, which its row says as it does for a real one, Done, for a
/// while). `none` is a pane that runs nothing. A word that says nothing is an error and never an empty sample: a slip of a script must not
/// clear a pane that it meant to fill.
pub(super) fn parse(words: &str) -> Result<Vec<ProcStat>, String> {
    let words = words.trim();
    if words == "none" {
        return Ok(Vec::new());
    }
    let mut list = Vec::new();
    for part in words.split(';').map(str::trim).filter(|part| !part.is_empty()) {
        let pid = SHELL + 1 + list.len() as u32;
        list.push(program(part, pid)?);
    }
    if list.is_empty() {
        return Err("no program is given (`COMMAND | MEMORY [| FOLDER] ; ...`, or `none`)".to_string());
    }
    Ok(list)
}

/// One program, as `project::proc_stat_of` would make it from the arguments that started it.
fn program(part: &str, pid: u32) -> Result<ProcStat, String> {
    let fields: Vec<&str> = part.split('|').map(str::trim).collect();
    let (command, memory, folder) = match fields[..] {
        [command, memory] => (command, memory, None),
        [command, memory, folder] if !folder.is_empty() => (command, memory, Some(folder)),
        _ => return Err(format!("`{part}` is not `COMMAND | MEMORY` or `COMMAND | MEMORY | FOLDER`")),
    };
    let args: Vec<String> = command.split_whitespace().map(str::to_string).collect();
    let Some(first) = args.first() else {
        return Err(format!("`{part}` has no command"));
    };
    // The name that the system gives a process whose arguments are not read: the last part of the path of the program.
    let fallback = crate::os_paths::last_part(first).to_string();
    Ok(ProcStat {
        pid,
        ppid: SHELL,
        name: crate::procinfo::friendly_name(&args, &fallback),
        rss_bytes: bytes(memory).map_err(|why| format!("`{part}`: {why}"))?,
        cpu_ms: 0,
        command: command_words(&args, &fallback),
        cwd: folder.map(str::to_string),
        own: is_cursio_helper(&args),
        machinery: is_agent_machinery(&args),
    })
}

/// What a seeded sample is to a Thread's pane, which says what runs in it from the list that its engine keeps and not from a sample (b2647): each program that
/// is no helper of Cursio's and none that an agent keeps for itself, as the engine lists what a command left, in the order given and all begun at `since`. A
/// scripted run has no engine to list them, so the step `procs` tells the Thread this list (`Workspace::seed_procs`). The memory is not in it: an engine reads none.
pub(super) fn left_of(procs: &[ProcStat], since: u64) -> Vec<Left> {
    procs
        .iter()
        .filter(|stat| !stat.own && !stat.machinery)
        .map(|stat| Left { pid: stat.pid as i32, name: stat.command.clone(), folder: stat.cwd.clone(), since, tail: Vec::new(), stop: StopState::Running })
        .collect()
}

/// What a memory word says, in bytes: a number and then `K`, `M` or `G` (`528K`, `13M`, `1.5G`; a `B` may follow it, and a space may stand
/// between), which is how the card writes it (`format_rss`, by 1,024). A number alone is bytes.
fn bytes(word: &str) -> Result<u64, String> {
    let said = || format!("`{word}` is not a memory (`528K`, `13M`, `1.5G`)");
    let at = word.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(word.len());
    let (number, unit) = word.split_at(at);
    let value: f64 = number.parse().map_err(|_| said())?;
    let unit = unit.trim().to_ascii_lowercase();
    let size = match unit.strip_suffix('b').unwrap_or(&unit) {
        "" => 1.0,
        "k" => 1024.0,
        "m" => 1024.0 * 1024.0,
        "g" => 1024.0 * 1024.0 * 1024.0,
        _ => return Err(said()),
    };
    let bytes = (value * size).round();
    if bytes >= u64::MAX as f64 {
        return Err(said());
    }
    Ok(bytes as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::format_rss;

    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;

    fn stat(pid: u32, name: &str, command: &str, rss_bytes: u64, cwd: Option<&str>, own: bool) -> ProcStat {
        ProcStat { pid, ppid: SHELL, name: name.to_string(), rss_bytes, cpu_ms: 0, command: command.to_string(), cwd: cwd.map(str::to_string), own, machinery: false }
    }

    #[test]
    fn programs_are_made_as_a_real_sample_makes_them() {
        let got = parse("omp | 48M | /work/web ; npm run dev | 13M | /work/web ; cursio mcp | 15M").expect("a sample");
        // A pid for each, in the order given, children of the shell that is no row; the names are those that the system's arguments give.
        let want = vec![
            stat(2_000_000_001, "omp", "omp", 48 * MB, Some("/work/web"), false),
            stat(2_000_000_002, "npm", "npm run dev", 13 * MB, Some("/work/web"), false),
            stat(2_000_000_003, "cursio", "cursio mcp", 15 * MB, None, true),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn a_command_that_a_script_runs_is_told_by_the_script_as_the_card_tells_it() {
        let got = parse("node /app/server.js | 40M ; /usr/local/bin/cargo build --release | 528K").expect("a sample");
        let said: Vec<(&str, &str)> = got.iter().map(|stat| (stat.name.as_str(), stat.command.as_str())).collect();
        assert_eq!(said, [("server.js", "node server.js"), ("cargo", "cargo build")]);
    }

    #[test]
    fn a_thread_is_told_the_programs_of_the_sample_that_an_engine_would_list_and_not_a_helper_or_a_tools_server() {
        let procs = parse("npm run dev | 13M | /work/web ; cargo build | 528K ; cursio mcp | 15M ; npx -y @playwright/mcp@latest | 30M").expect("a sample");
        let told = left_of(&procs, 7);
        // In the order given, from the first pid, with the folder where one was said and all begun at the second that was given; none for Cursio's own helper and none for a tool's server.
        let said: Vec<(i32, &str, Option<&str>, u64)> = told.iter().map(|one| (one.pid, one.name.as_str(), one.folder.as_deref(), one.since)).collect();
        assert_eq!(said, [(2_000_000_001, "npm run dev", Some("/work/web"), 7), (2_000_000_002, "cargo build", None, 7)]);
        assert!(told.iter().all(|one| one.stop == StopState::Running && one.tail.is_empty()), "none has been asked to stop");
        assert!(left_of(&[], 7).is_empty());
    }

    #[test]
    fn memory_words_are_the_words_the_card_writes() {
        // What a script writes, the bytes it means, and the card's own word for them.
        for (word, bytes, shown) in [
            ("528K", 528 * KB, "528 KB"),
            ("528 KB", 528 * KB, "528 KB"),
            ("13M", 13 * MB, "13 MB"),
            ("13mb", 13 * MB, "13 MB"),
            ("1.5G", 3 * 512 * MB, "1.5 GB"),
            ("4096", 4096, "4 KB"),
            ("7b", 7, "7 B"),
            ("0", 0, "0 B"),
        ] {
            assert_eq!(super::bytes(word), Ok(bytes), "{word}");
            assert_eq!(format_rss(bytes), shown, "{word}");
        }
    }

    #[test]
    fn none_is_a_pane_that_runs_nothing_and_nothing_said_is_a_slip() {
        assert_eq!(parse("none"), Ok(Vec::new()));
        assert_eq!(parse("  none "), Ok(Vec::new()));
        for slip in ["", "   ", " ; ; "] {
            assert!(parse(slip).is_err(), "{slip:?} must not clear a pane");
        }
    }

    #[test]
    fn a_word_that_is_not_a_program_says_which() {
        for (words, said) in [
            ("omp", "`omp` is not `COMMAND | MEMORY`"),
            ("omp | 4M | /a | extra", "is not `COMMAND | MEMORY`"),
            ("omp | 4M |", "is not `COMMAND | MEMORY`"),
            (" | 4M", "has no command"),
            ("omp | lots", "`lots` is not a memory"),
            ("omp | 4X", "`4X` is not a memory"),
            ("omp | 1e3", "`1e3` is not a memory"),
            ("omp | .", "`.` is not a memory"),
            ("omp | 4M | /a ; cargo build | 1.2.3M", "`1.2.3M` is not a memory"),
            ("omp | 99999999999999999999999G", "is not a memory"),
        ] {
            let why = parse(words).expect_err(words);
            assert!(why.contains(said), "{words:?} said {why:?}");
        }
    }
}
