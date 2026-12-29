//! The history that the study of twelve typed beginnings is run on: a zsh file of about five hundred and fifty lines (the
//! lines a person types, a few one-offs, some typos, a secret), and what Cursio's panes saw of some weeks in three folders.
//! It is written to a file and read back by the code that reads a real one, so that the counts come out as they do there.

use crate::history::{self, Counts, Kind};
use crate::typeahead::{pick, Evidence, Hint, Run, Why};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

/// "Now", and a day, in milliseconds.
pub const NOW: u64 = 1_790_000_000_000;
pub const DAY: u64 = 86_400_000;

/// The folder where most of it was run, the home folder, and a folder where none of it was.
pub const HERE: &str = "/Users/me/projects/cursio";
pub const HOME: &str = "/Users/me";
pub const ELSEWHERE: &str = "/Users/me/Downloads";

/// The lines of the body of the file and how many times each is in it.
const BODY: &[(&str, u32)] = &[
    ("ls", 60),
    ("ls -la", 25),
    ("cd ..", 30),
    ("cd ~/projects/cursio", 14),
    ("cd ~/projects/alpha", 9),
    ("git status", 80),
    ("git diff", 40),
    ("git diff --stat", 6),
    ("git add -A", 18),
    ("git commit -m \"wip\"", 4),
    ("git checkout main", 12),
    ("git push", 22),
    ("git push origin main", 5),
    ("git pull --rebase", 9),
    ("git stash", 3),
    ("cargo build --release", 18),
    ("cargo check --locked --release --features offscreen", 30),
    ("cargo test", 11),
    ("cargo test --locked --release --features offscreen suggest::", 7),
    ("cargo clippy", 4),
    ("omp", 35),
    ("npm install", 6),
    ("npm run dev", 15),
    ("npm run build", 5),
    ("ssh macmini", 17),
    ("docker ps", 20),
    ("docker compose up -d", 8),
    ("rm -rf target", 3),
    ("rm -rf node_modules", 2),
    ("open .", 7),
    ("python3 -m http.server 8000", 3),
    ("curl https://example.com/health", 4),
    // What was run once: ids, hashes, addresses, messages, a typo, and a secret.
    ("cd /tmp/scratch-2026-10-02", 1),
    ("git commit -m \"fix the typo in the readme\"", 1),
    ("git checkout -b feature/hints", 1),
    ("git checkout 3f2a9c1", 1),
    ("git cherry-pick e4d909c", 1),
    ("omp --resume 0192e2b0-8c1a-7d4e-9f3b-5a6c7d8e9f01", 1),
    ("omp -p \"summarize the failing tests in the last run\"", 1),
    ("ssh -i ~/.ssh/id_ed25519 deploy@203.0.113.7", 1),
    ("kill 48213", 1),
    ("open https://github.com/example/cursio/pull/412", 1),
    ("cargo biuld", 1),
    ("gti status", 1),
    ("export OPENAI_API_KEY=sk-proj-abcdefghijklmnopqrstuvwxyz0123456789", 1),
    ("curl -H \"Authorization: Bearer abc123def\" https://api.example.com/v1/me", 1),
];

/// The last lines, the newest last: what the latest line that begins with a few letters is, today.
const TAIL: &[&str] = &[
    "npm run build",
    "docker logs 4f3c2b1a9d8e",
    "rm ~/Downloads/old-notes.txt",
    "ssh root@192.168.1.5",
    "cd /tmp/scratch-2026-10-02",
    "git commit -m \"fix the typo in the readme\"",
    "cargo test --locked --release --features offscreen suggest::",
    "git show 3f2a9c1",
    "gti status",
    "omp --resume 01a164ee-86bf-71c6-93aa-85b4376adadf",
];

/// The text of the file, as zsh writes it with times.
pub fn zsh_file() -> String {
    let mut lines: Vec<&str> = Vec::new();
    for (line, times) in BODY {
        for _ in 0..*times {
            lines.push(line);
        }
    }
    // The same order every time: a fixed shuffle.
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    for at in (1..lines.len()).rev() {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lines.swap(at, (seed >> 33) as usize % (at + 1));
    }
    lines.extend(TAIL);
    let mut text = String::new();
    for (at, line) in lines.iter().enumerate() {
        text.push_str(&format!(": {}:0;{line}\n", 1_700_000_000 + at * 60));
    }
    text
}

fn run(line: &str, folder: &str, days_ago: &[u64], exit: Option<i32>) -> Vec<Run> {
    days_ago
        .iter()
        .map(|days| Run { at: NOW - days * DAY - 3_600_000, folder: folder.to_string(), line: line.to_string(), exit })
        .collect()
}

/// What Cursio's panes saw, the oldest first.
pub fn own_runs() -> Vec<Run> {
    let ok = Some(0);
    let mut runs = Vec::new();
    let mut add = |line: &str, folder: &str, days: &[u64], exit: Option<i32>| runs.extend(run(line, folder, days, exit));
    add("git status", HERE, &[1, 1, 2, 3, 3, 4, 5, 6, 8, 9, 11, 14, 17, 20, 25], ok);
    add("git diff", HERE, &[1, 2, 4, 7, 12, 18, 26], ok);
    add("git add -A", HERE, &[1, 3, 6, 10, 15, 22], ok);
    add("git commit -m \"wip\"", HERE, &[2, 9, 21], ok);
    add("git checkout main", HERE, &[30], ok);
    add("git push", HERE, &[1, 5, 13, 24], ok);
    add("cargo check --locked --release --features offscreen", HERE, &[0, 1, 1, 2, 3, 4, 6, 8, 10, 13, 16, 20], ok);
    add("cargo test --locked --release --features offscreen suggest::", HERE, &[20, 12, 8, 5, 3], ok);
    add("cargo test --locked --release --features offscreen suggest::", HERE, &[1], Some(101));
    add("cargo test", HERE, &[2, 6, 14], ok);
    add("cargo build --release", HERE, &[3, 9, 19, 33], ok);
    add("omp", HERE, &[0, 1, 2, 2, 3, 5, 7, 9, 12, 15, 19, 28], ok);
    add("omp --resume 01a164ee-86bf-71c6-93aa-85b4376adadf", HERE, &[2], Some(130));
    add("cd ..", HERE, &[1, 3, 8, 12, 30], ok);
    add("cd ~/projects/alpha", HERE, &[10, 40], ok);
    add("rm -rf target", HERE, &[9, 33], ok);
    add("npm run dev", HERE, &[2, 5, 11], Some(130));
    add("gti status", HERE, &[2, 2], Some(127));
    add("ls", HERE, &[0, 1, 1, 2, 2, 3, 4, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 16, 18, 21], ok);
    add("ls -la", HERE, &[3, 9, 22], ok);
    add("cd ~/projects/cursio", HOME, &[1, 2, 4, 6, 9, 14, 21, 28], ok);
    add("ssh macmini", HOME, &[1, 3, 4, 8, 15, 22], ok);
    add("ls", HOME, &[0, 2, 3, 5, 6, 9, 12, 15, 20, 27], ok);
    add("ls", ELSEWHERE, &[4, 10], ok);
    runs.sort_by_key(|run| run.at);
    runs
}

/// The two things that are known: the shell's file, read, and the panes' runs.
pub struct Study {
    pub commands: Vec<String>,
    pub counts: Counts,
    pub runs: Vec<Run>,
}

static FILES: AtomicU32 = AtomicU32::new(0);

impl Study {
    pub fn new() -> Study {
        let file: PathBuf = std::env::temp_dir()
            .join(format!("cursio-typeahead-study-{}-{}.zsh_history", std::process::id(), FILES.fetch_add(1, Ordering::Relaxed)));
        std::fs::write(&file, zsh_file()).expect("a throwaway file");
        let (commands, counts) = history::load_counted(Kind::Zsh, &file).expect("the file reads");
        let _ = std::fs::remove_file(&file);
        Study { commands, counts, runs: own_runs() }
    }

    /// The same, with no runs of the panes: only the shell's file.
    pub fn shell_only() -> Study {
        Study { runs: Vec::new(), ..Study::new() }
    }

    /// What is offered after `typed` in `folder`.
    pub fn offer(&self, typed: &str, folder: Option<&str>) -> Option<Hint> {
        pick(typed, &Evidence { shell: &self.commands, counts: &self.counts, runs: &self.runs, folder, now: NOW })
    }

    /// The rest and where it is from, in the words a test reads best.
    pub fn says(&self, typed: &str, folder: &str) -> Option<(String, Why)> {
        self.offer(typed, Some(folder)).map(|hint| (hint.rest, hint.why))
    }

    /// What the window offered before: the latest line that begins with what is typed.
    pub fn today(&self, typed: &str) -> Option<String> {
        crate::suggest::continuation(typed, &self.commands).map(str::to_string)
    }
}

/// The files of the study for a script that drives the window with them (`terminal_hints_gui.sh`): the shell's file as zsh writes it, and what
/// the panes saw as lines of `DAYS-AGO TAB FOLDER TAB EXIT TAB LINE` (`here`, `home` and `elsewhere` for the three folders, `-` for a
/// run whose end was not heard). A script that needs them writes them once, by hand (`CURSIO_STUDY_OUT=DIR cargo test ... --
/// --ignored write_the_files_of_the_study`); they are not run with the suite, and what they write is what the study reads.
#[test]
#[ignore = "writes the files that terminal_hints_gui.sh reads; run by hand with CURSIO_STUDY_OUT=DIR"]
fn write_the_files_of_the_study() {
    let out = PathBuf::from(std::env::var_os("CURSIO_STUDY_OUT").expect("CURSIO_STUDY_OUT names the folder"));
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("zsh_history"), zsh_file()).unwrap();
    let tag = |folder: &str| match folder {
        HERE => "here",
        HOME => "home",
        _ => "elsewhere",
    };
    let mut rows = String::new();
    for run in own_runs() {
        let days = (NOW - run.at) / DAY;
        let exit = run.exit.map_or("-".to_string(), |code| code.to_string());
        rows.push_str(&format!("{days}\t{}\t{exit}\t{}\n", tag(&run.folder), run.line));
    }
    std::fs::write(out.join("runs.tsv"), rows).unwrap();
}
