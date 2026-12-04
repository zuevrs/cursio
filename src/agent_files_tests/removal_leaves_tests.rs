//! Tests only: what the steps of `docs/INSTALL.md` section 8 (Remove) leave behind, whether the page says so, and what `cursio uninstall` does of them. A home that is the test's
//! own gets two agents that are stand-ins (their folders and files are made here, and no real agent is started: programs are looked for on a PATH of the test's own, and none
//! is run), a project with checkpoints and a Task, and what Cursio writes outside its own folders when a person lets it: the hooks, the skill link, the status line of the limits,
//! the tools on an agent's list, the completions, the link of the `cursio` command. Then the steps are followed, and what is left in the home and in the project's `.git` is listed.
//!
//! The table of places is not this test's own: it is `uninstall::PLACES`, the ONE table that the command prints its `What stays` from and that section 8 is held to (its source is
//! `src/uninstall.rs`). This test reads it, and adds only what a home of a test can show of a row: the leftovers that the row names (`HINTS`). It is red when a place is left
//! that no row names (a path that was not in the home before, a line of Cursio's in a file that was the person's own, a ref or a Task of the project), when the page does not say
//! what a row says (`says`) or the way a row gives (`way_words`), and when a row says that a place is left (or taken) and the run did not do that. A row cannot be added without the
//! page saying it, a sentence of the page cannot be kept for a place that is no longer a row, and a row cannot be taken out without a leftover going unnamed.
//!
//! It is run three times. The first follows the three steps that the page gives by hand and nothing else, which is how most people remove an app: what it leaves is what the
//! page's list has to name. The second also does each thing that the list gives as the way to take a place away, before the folders go: what it leaves is the places that the page
//! gives no way for, and a way that does not take its place away is red. The third runs `cursio uninstall --yes` (the command, with a stand-in for the server and the login
//! item) and leaves the folders where the command leaves them: what it leaves is the rows that stay, and what it takes is the rows that are taken.
//!
//! What a home of a test cannot make is only said in the page and in the table, and has no hint: the Open at login item and the privacy grants (the system keeps them),
//! Spotlight's index, `~/.cursio/bin` on a far Computer, the pictures of Point at the screen (a frame needs the screen), and the keys that omp and Codex keep (their own pages
//! write them). Claude Code, Codex and pi put Cursio's tools on their lists by their own programs, which are never run here, so `mcp uninstall` is followed against OpenCode's file,
//! which Cursio writes itself (the stand-in of the command names that one agent). The command link goes through a disk that looks at the test's home alone, because the real
//! `remove` also looks in `/usr/local/bin` and `/opt/homebrew/bin`. The page is a Mac's, so the test is: the rc file of bash is `.bash_profile` there.

use super::states::{child_folder, run_child_with};
use crate::command_link::{self, Disk, Entry, Gathered, Know, RealDisk};
use crate::completions::{self, Shell};
use crate::testkit::scratch::Scratch;
use crate::testkit::stage::executable;
use crate::uninstall::{self, After, Login, Options, Outside, Place, Server};
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The page, as it is in this build.
const PAGE: &str = include_str!("../../docs/INSTALL.md");

/// The status line that the person has before Cursio's limits are turned on: Cursio sets it aside and puts it back.
const OWN_LINE: &str = "~/bin/mystatus.sh --short";

/// Claude Code's settings as the person had them before Cursio: a model and a status line of their own.
fn persons_settings() -> String {
    format!("{{\n  \"model\": \"opus\",\n  \"statusLine\": {{ \"type\": \"command\", \"command\": \"{OWN_LINE}\" }}\n}}\n")
}

/// The name of a Task.
const TASK: &str = "fix-login";

/// Which way of taking Cursio out a run followed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    /// The steps that the page gives by hand, and nothing else: the agents, the link, the folders.
    Bare,
    /// The same, and each thing that the page gives as the way to take a place away, before the folders go.
    Ways,
    /// `cursio uninstall --yes`, and the folders left where the command leaves them.
    Command,
}

/// What a leftover of a row is told by, from the home: the home of a test can make some of the places of `uninstall::PLACES`, and this says how each looks when it is left. A
/// path that was not in the home before is told as it is (`.zsh/completions/_cursio`); a line of a file that was the person's own and still has Cursio in it is `PATH: LINE`; a
/// ref of the project is `ref NAME`, and a Task of it `worktree PATH`. A hint names the leftovers whose path ENDS with its place (or begins with it, where the place ends with a
/// `/`), so the place `/opencode.json` is not the copy `opencode.json.cursio-backup` beside it.
struct Hint {
    /// The `key` of the row of the table that it belongs to.
    key: &'static str,
    place: &'static str,
    /// What the line of such a file must also hold ("" for any).
    line: &'static str,
}

const fn hint(key: &'static str, place: &'static str) -> Hint {
    Hint { key, place, line: "" }
}

const HINTS: &[Hint] = &[
    hint("backups", ".cursio-backup"),
    hint("completions", ".zsh/completions/_cursio"),
    hint("completions", "bash-completion/completions/cursio"),
    hint("completions", "fish/completions/cursio.fish"),
    hint("completions", ".zshrc"),
    hint("completions", ".bash_profile"),
    Hint { key: "status-line", place: ".claude/settings.json", line: "statusline" },
    hint("tools", ".config/opencode/opencode.json"),
    hint("checkpoints", "ref refs/cursio/checkpoints/"),
    hint("worktrees", "app-worktrees/fix-login"),
    hint("worktrees", "ref refs/heads/cursio/fix-login"),
    hint("state", "Library/Application Support/Cursio/"),
];

/// A row of the table, with what the home of the test shows of it.
struct Seen<'a> {
    row: &'a uninstall::Row,
    hints: Vec<&'a Hint>,
}

impl Seen<'_> {
    fn names(&self, leftover: &str) -> bool {
        let (path, line) = leftover.split_once(": ").unwrap_or((leftover, ""));
        self.hints.iter().any(|hint| {
            let at = if hint.place.ends_with('/') { path.starts_with(hint.place) } else { path.ends_with(hint.place) };
            at && line.to_ascii_lowercase().contains(&hint.line.to_ascii_lowercase())
        })
    }

    /// Whether a run of this flow leaves what the row names. A folder of Cursio's own is deleted by the two flows that follow the page's last step, and is where it is after the
    /// command; a row with a way is gone when the way was followed; a row that the command takes is gone after it.
    fn is_left_in(&self, flow: Flow) -> bool {
        let folder = matches!(self.row.place, Place::Folder(_));
        match flow {
            Flow::Bare => !folder,
            Flow::Ways => !folder && self.row.way_words.is_empty(),
            Flow::Command => self.row.after == After::Stays,
        }
    }
}

/// The table of the command, with what the home of the test shows of each row.
fn rows() -> Vec<Seen<'static>> {
    uninstall::PLACES.iter().map(|row| Seen { row, hints: HINTS.iter().filter(|hint| hint.key == row.key).collect() }).collect()
}

/// Section 8 of the page, from its heading to the next.
fn section_8(page: &str) -> &str {
    let start = page.find("\n## 8. Remove\n").expect("INSTALL.md has no section 8") + 1;
    let rest = &page[start..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |at| at + 3);
    &rest[..end]
}

/// What is wrong with what was left, a line each: a leftover that no row names; a row that the page does not say; a way that the page does not give; a row that was to be left
/// and nothing of it was (and, where it was to be gone, a row that is still there).
fn faults(found: &[String], rows: &[Seen], page: &str, flow: Flow) -> Vec<String> {
    let section = section_8(page);
    let lower = section.to_ascii_lowercase();
    let mut faults = Vec::new();
    for leftover in found {
        if !rows.iter().any(|seen| seen.names(leftover)) {
            faults.push(format!(
                "left after the steps, and no row names it: `{leftover}` (add a row to `uninstall::PLACES` and a hint here, and say in section 8 of docs/INSTALL.md that it stays and how to take it away)"
            ));
        }
    }
    for seen in rows {
        let row = seen.row;
        for says in row.says {
            if !lower.contains(&says.to_ascii_lowercase()) {
                faults.push(format!("section 8 does not say `{says}`, which the row `{}` stands on", row.key));
            }
        }
        for way in row.way_words {
            if !section.contains(way) {
                faults.push(format!("section 8 does not give the way `{way}` of the row `{}`", row.key));
            }
        }
        if seen.hints.is_empty() {
            continue;
        }
        let left = found.iter().any(|leftover| seen.names(leftover));
        match (seen.is_left_in(flow), left) {
            (true, false) => faults.push(format!("the row `{}` says that it is left, and nothing of it was left", row.key)),
            (false, true) => faults.push(format!("the row `{}` was to be gone ({flow:?}) and is still there", row.key)),
            _ => {}
        }
    }
    faults
}

// ---- the world ---------------------------------------------------------------------------------------------------------------------

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn words(line: &[&str]) -> Vec<String> {
    line.iter().map(|word| word.to_string()).collect()
}

/// A git of the test's own, run in `dir`: it reads nothing of the person who runs the tests.
fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    crate::testkit::git::hermetic(command.args(args).current_dir(dir));
    let out = command.output().expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Every file and every link under `home`, from it. The `.git` folders are the projects' and are asked of git, and so is the folder of a Worktree (it has a `.git` that is
/// a file, which says where the project's is).
fn world(home: &Path) -> BTreeSet<String> {
    fn walk(root: &Path, dir: &Path, into: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
            if meta.is_dir() {
                if entry.file_name() != ".git" && !path.join(".git").is_file() {
                    walk(root, &path, into);
                }
            } else {
                into.insert(path.strip_prefix(root).unwrap().display().to_string());
            }
        }
    }
    let mut into = BTreeSet::new();
    walk(home, home, &mut into);
    into
}

/// What of Cursio is left: the paths that were not in the home before the person let Cursio in (`person` is what was), the lines of the person's own files that still
/// have Cursio in them, and what the project's `.git` has that a project has none of by itself: its refs but the branch, and its Tasks.
fn leftovers(home: &Path, person: &BTreeSet<String>, project: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for path in world(home) {
        if person.contains(&path) {
            let text = std::fs::read(home.join(&path)).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
            for line in text.lines().filter(|line| line.to_ascii_lowercase().contains("cursio")) {
                found.push(format!("{path}: {}", line.trim()));
            }
        } else {
            found.push(path);
        }
    }
    for name in git(project, &["for-each-ref", "--format=%(refname)"]).lines() {
        if name != "refs/heads/main" {
            found.push(format!("ref {name}"));
        }
    }
    let home = crate::os_fs::canonical(home).unwrap_or_else(|_| home.to_path_buf());
    // The first is the project itself.
    for line in git(project, &["worktree", "list", "--porcelain"]).lines().filter_map(|line| line.strip_prefix("worktree ")).skip(1) {
        let path = Path::new(line);
        found.push(format!("worktree {}", path.strip_prefix(&home).unwrap_or(path).display()));
    }
    found
}

/// A disk that is the real one for the folders of the test's home and has nothing else: `command_link::remove` looks in four places, and two of them are the
/// machine's (`/usr/local/bin`, `/opt/homebrew/bin`), where a person's own link may stand.
struct HomeOnly(PathBuf);

impl HomeOnly {
    fn inside(&self, path: &Path) -> bool {
        path.starts_with(&self.0)
    }
}

impl Disk for HomeOnly {
    fn entry(&self, dir: &Path) -> Entry {
        if self.inside(dir) { RealDisk.entry(dir) } else { Entry::Nothing }
    }

    fn writable(&self, dir: &Path) -> bool {
        self.inside(dir) && RealDisk.writable(dir)
    }

    fn link(&self, to: &Path, at: &Path) -> io::Result<()> {
        if self.inside(at) { RealDisk.link(to, at) } else { Err(io::ErrorKind::PermissionDenied.into()) }
    }

    fn unlink(&self, at: &Path) -> io::Result<()> {
        if self.inside(at) { RealDisk.unlink(at) } else { Err(io::ErrorKind::PermissionDenied.into()) }
    }

    fn make_dir(&self, dir: &Path) -> io::Result<()> {
        if self.inside(dir) { RealDisk.make_dir(dir) } else { Err(io::ErrorKind::PermissionDenied.into()) }
    }

    fn mine(&self, dir: &Path) -> bool {
        self.inside(dir) && RealDisk.mine(dir)
    }
}

/// The folder of the test, and what the test's home is made of.
struct World {
    folder: PathBuf,
    home: PathBuf,
    /// Cursio's state: `~/Library/Application Support/Cursio` on a Mac, which `CURSIO_HOME` says here.
    data: PathBuf,
    project: PathBuf,
}

impl World {
    fn of(folder: PathBuf) -> World {
        let home = folder.join("home");
        let data = home.join("Library").join("Application Support").join("Cursio");
        let project = home.join("code").join("app");
        World { folder, home, data, project }
    }

    fn settings(&self) -> PathBuf {
        self.home.join(".claude").join("settings.json")
    }

    fn opencode_list(&self) -> PathBuf {
        self.home.join(".config").join("opencode").join("opencode.json")
    }

    fn skill_link(&self) -> PathBuf {
        self.home.join(".claude").join("skills").join("cursio")
    }

    /// What the person has before Cursio: the files of two agents, the rc files of two shells, a status line of their own, a project.
    fn person(&self) -> BTreeSet<String> {
        write(&self.settings(), &persons_settings());
        write(&self.opencode_list(), "{\n  \"theme\": \"mine\"\n}\n");
        write(&self.home.join(".zshrc"), "export EDITOR=vi\n");
        write(&self.home.join(".bash_profile"), "export PAGER=less\n");
        write(&self.home.join("bin").join("mystatus.sh"), "#!/bin/sh\necho mine\n");
        write(&self.home.join(".config").join("cursio").join("config.toml"), "# the person's settings\n");
        write(&self.project.join("README"), "the project\n");
        // The folder of the person's PATH where the link of the command may go: Cursio never makes it.
        std::fs::create_dir_all(self.home.join(".local").join("bin")).unwrap();
        let (app, _) = self.the_app();
        std::fs::create_dir_all(app.parent().unwrap()).unwrap();
        executable(&app, "#!/bin/sh\nexit 0\n");
        git(&self.project, &["init", "-q", "-b", "main"]);
        git(&self.project, &["add", "-A"]);
        git(&self.project, &["-c", "user.name=Person", "-c", "user.email=person@example.invalid", "commit", "-q", "-m", "first"]);
        world(&self.home)
    }

    /// What a person lets Cursio do: the hooks of both agents, the limits of Claude Code, the skill, the tools on OpenCode's list, the completions of three shells, the
    /// link of the `cursio` command, two checkpoints of the project and a Task.
    fn lets_cursio_in(&self) {
        let said = |what: &str, code: i32| assert_eq!(code, 0, "{what}");
        said("hooks install claude", crate::install::command("install", &words(&["claude"])));
        said("hooks install opencode", crate::install::command("install", &words(&["opencode"])));
        // `hooks install claude --usage` gives Claude Code the program that runs it, and it takes only a program that is called `cursio`, which a test binary is not: the
        // same function is given the stand-in app, that is never run.
        let (app, _) = self.the_app();
        let original = crate::limits::usage_dir().join(crate::limits::ORIGINAL_FILE);
        let (lines, problem) = crate::install::usage_command_at(&self.settings(), &original, &app.display().to_string(), "install", false);
        assert_eq!(problem, None, "hooks install claude --usage: {lines:?}");
        said(
            "library install cursio",
            crate::library_cmd::command(&words(&["install", "cursio", "--agent", "claude"])),
        );
        said("mcp install opencode", crate::mcp_setup::change(false, &words(&["opencode"])));
        for shell in [Shell::Zsh, Shell::Bash, Shell::Fish] {
            let plan = completions::plan(shell, &self.home, None, &[], &|_| false);
            completions::put_in_place(shell, &plan, true, &mut io::empty(), &mut Vec::new()).expect("completions install");
        }
        let (binary, path) = self.the_app();
        let know = Know { binary: Some(&binary), path: Some(&path), home: &self.home };
        command_link::install(&know, &HomeOnly(self.home.clone())).expect("the link of the cursio command");
        for label in ["1-start", "1-end"] {
            crate::checkpoint::snapshot(&self.project, "pane-1", label).expect("a checkpoint");
        }
        said("worktree new", crate::worktree::command(&words(&["new", TASK, "--repo", &self.project.display().to_string(), "--no-setup"])));
    }

    /// The program of an app that stands in `Applications` (never run), and the folders that the person's shell searches.
    fn the_app(&self) -> (PathBuf, Vec<PathBuf>) {
        (self.folder.join("Applications/Cursio.app/Contents/MacOS/cursio"), vec![self.home.join(".local").join("bin")])
    }

    /// Step 1 of the page, as its Terminal lines say it.
    fn takes_cursio_out_of_the_agents(&self) {
        assert_eq!(crate::install::command("uninstall", &[]), 0, "hooks uninstall");
        assert_eq!(crate::library_cmd::command(&words(&["uninstall", "cursio"])), 0, "library uninstall cursio");
    }

    /// Step 2.
    fn takes_the_link_away(&self) {
        let (binary, path) = self.the_app();
        let know = Know { binary: Some(&binary), path: Some(&path), home: &self.home };
        let gone = crate::testkit::command_link::remove(&know, &HomeOnly(self.home.clone())).expect("the link is taken away");
        assert_eq!(gone.len(), 1, "one link was Cursio's: {gone:?}");
    }

    /// The host of `cursio uninstall` for this home: its folders, the program of the stand-in app, and a disk that looks at the home alone.
    fn host(&self) -> uninstall::Host {
        let (binary, path) = self.the_app();
        uninstall::Host {
            gathered: Gathered { binary: Some(binary), path: Some(path), home: self.home.clone() },
            disk: Box::new(HomeOnly(self.home.clone())),
            data: self.data.clone(),
            settings: self.home.join(".config").join("cursio"),
            pane_bin: Some(self.home.join(".cursio").join("bin")),
            pictures: None,
            app: None,
        }
    }

    /// `cursio uninstall --yes`: the command itself, with a stand-in for the server and the login item. What it said.
    fn runs_the_command(&self) -> String {
        let mut out = Vec::new();
        let code = uninstall::run(&self.host(), &Stand, Options { dry: false, yes: true }, &mut io::empty(), &mut out);
        let said = String::from_utf8(out).unwrap();
        assert_eq!(code, 0, "cursio uninstall --yes:\n{said}");
        said
    }

    /// Step 3, the last of it: the folders.
    fn deletes_the_folders(&self) {
        for folder in [self.home.join(".config").join("cursio"), self.data.clone(), self.home.join(".cursio").join("bin")] {
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    /// What the list of what stays gives as ways, each once and in its place: the limits, the tools, the completions, the checkpoints, the Task.
    fn follows_the_ways(&self) {
        assert_eq!(crate::install::command("uninstall", &words(&["claude", "--usage"])), 0, "hooks uninstall claude --usage");
        assert_eq!(completions::command(&words(&["uninstall"])), 0, "completions uninstall");
        // The page says `cursio mcp uninstall` for every agent; the test names the one that has tools on its list, so that no other agent's program is looked for.
        assert_eq!(crate::mcp_setup::change(true, &words(&["opencode"])), 0, "mcp uninstall");
        // `--days 0` keeps what was made in this very second, and the checkpoints were made a moment ago: the clock is let to move on.
        let newest = crate::checkpoint::list(&self.project, "pane-1").unwrap().iter().map(|one| one.at).max().unwrap();
        while std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 <= newest {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let project = self.project.display().to_string();
        assert_eq!(crate::checkpoint::command(&words(&["prune", "--keep", "0", "--days", "0", "--root", &project])), 0, "checkpoint prune");
        assert_eq!(crate::worktree::command(&words(&["archive", TASK, "--repo", &project])), 0, "worktree archive");
    }
}

/// What `cursio uninstall` asks of the machine, answered for a home of a test: the server runs and is told to end (nothing is ended), the login item is on and goes off (nothing is
/// registered), and the verbs that edit the agents' files are run for real against this home. `mcp uninstall` names the one agent whose list Cursio writes itself, so that no
/// other agent's program is looked for.
struct Stand;

impl Outside for Stand {
    fn zsh_folders(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn verb(&self, words: &[String]) -> i32 {
        let mut words = words.to_vec();
        if words.first().map(String::as_str) == Some("mcp") {
            words.insert(2, "opencode".to_string());
        }
        uninstall::run_verb(&words)
    }

    fn server(&self) -> Server {
        Server::Running { panes: 2 }
    }

    fn end_server(&self) -> Result<(), String> {
        Ok(())
    }

    fn in_a_pane(&self) -> bool {
        false
    }

    fn login_item(&self) -> Login {
        Login::On
    }

    fn login_item_off(&self) -> Result<Login, String> {
        Ok(Login::Off)
    }
}

/// A scratch folder with a home in it, the stand-in program of OpenCode on a PATH of its own, and the child that runs `test` in it.
fn in_a_child(test: &str, name: &str) {
    let scratch = Scratch::new(name);
    let folder = scratch.create().to_path_buf();
    let world = World::of(folder.clone());
    std::fs::create_dir_all(&world.home).unwrap();
    let programs = folder.join("bin");
    std::fs::create_dir_all(&programs).unwrap();
    // Found, and never run: Cursio writes OpenCode's file itself.
    executable(&programs.join("opencode"), "#!/bin/sh\nexit 0\n");
    let path = format!("{}:/usr/bin:/bin", programs.display());
    // The folder that bash's completions go in is said by this variable where a person has it set: it is the test's own here, as the home is.
    let share = world.home.join(".local").join("share");
    run_child_with(
        &format!("agent_files_tests::removal_leaves_tests::{test}"),
        &folder,
        &world.home,
        &[("CURSIO_HOME", &world.data), ("PATH", Path::new(&path)), ("CURSIO_PATH_ONLY", Path::new("1")), ("XDG_DATA_HOME", &share), ("SHELL", Path::new("/bin/sh"))],
    );
}

fn the_steps(flow: Flow) {
    let world = World::of(child_folder().expect("a child"));
    let person = world.person();
    world.lets_cursio_in();
    let mut said = String::new();
    match flow {
        Flow::Bare => {
            world.takes_cursio_out_of_the_agents();
            world.takes_the_link_away();
            world.deletes_the_folders();
        }
        Flow::Ways => {
            world.takes_cursio_out_of_the_agents();
            world.follows_the_ways();
            world.takes_the_link_away();
            world.deletes_the_folders();
        }
        Flow::Command => said = world.runs_the_command(),
    }
    let found = leftovers(&world.home, &person, &world.project);
    let table = rows();
    let wrong = faults(&found, &table, PAGE, flow);
    assert!(wrong.is_empty(), "{}\n\nwhat was left:\n{}", wrong.join("\n"), found.join("\n"));
    for hint in HINTS {
        assert!(uninstall::PLACES.iter().any(|row| row.key == hint.key), "the hint `{}` is for a row that is not in the table", hint.place);
    }
    match flow {
        Flow::Bare => {
            // The copy that `hooks uninstall` leaves is the file as the person had it before Cursio first changed it (b4549). It was the file with Cursio's hooks in it while the status line
            // that `hooks install claude --usage` sets made a new copy at every change, and this line said that the page's "still has Cursio's hooks in it" was so: mended to the new fact.
            let copy = std::fs::read_to_string(crate::install::backup_path(&world.settings())).expect("the copy beside Claude Code's settings");
            assert_eq!(copy, persons_settings(), "the copy that the uninstall left is the person's own settings from before Cursio: {copy}");
        }
        Flow::Ways | Flow::Command => {
            let settings = std::fs::read_to_string(world.settings()).unwrap();
            assert!(settings.contains(OWN_LINE), "the status line that the person had is back: {settings}");
        }
    }
    if flow == Flow::Command {
        // The person's own files are as they were before Cursio, to the byte, and the command said what it did and what stays.
        assert_eq!(std::fs::read_to_string(world.home.join(".zshrc")).unwrap(), "export EDITOR=vi\n");
        assert_eq!(std::fs::read_to_string(world.home.join(".bash_profile")).unwrap(), "export PAGER=less\n");
        assert!(said.contains("Every step is done."), "{said}");
        for row in uninstall::PLACES.iter().filter(|row| row.after == After::Stays && matches!(row.place, Place::Spread) && (!row.on_a_mac_only || cfg!(target_os = "macos"))) {
            assert!(said.contains(row.what), "`cursio uninstall` does not say that `{}` stays:\n{said}", row.key);
        }
        let state = uninstall::PLACES.iter().find(|row| row.key == "state").unwrap();
        assert!(said.contains(&format!("{}: ", state.what)), "the state folder is there and is not said:\n{said}");
        assert!(!said.contains("not done"), "{said}");
    }
    // Every row is needed: with any one of them taken out, a leftover that nothing else names is a fault. (A row whose place is gone after this run has nothing left to name.)
    for (at, seen) in table.iter().enumerate() {
        if seen.hints.is_empty() || !seen.is_left_in(flow) {
            continue;
        }
        let mut fewer = rows();
        let gone = fewer.remove(at);
        let wrong = faults(&found, &fewer, PAGE, flow);
        assert!(!wrong.is_empty(), "the row `{}` can be taken out and the test is still green", gone.row.key);
    }
}

#[test]
fn the_three_steps_of_the_page_leave_what_its_list_says_stays() {
    if child_folder().is_some() {
        return the_steps(Flow::Bare);
    }
    in_a_child("the_three_steps_of_the_page_leave_what_its_list_says_stays", "agent-files-removal-bare");
}

#[test]
fn the_ways_of_the_list_take_away_what_they_say_and_what_has_no_way_stays() {
    if child_folder().is_some() {
        return the_steps(Flow::Ways);
    }
    in_a_child("the_ways_of_the_list_take_away_what_they_say_and_what_has_no_way_stays", "agent-files-removal-ways");
}

#[test]
fn the_command_takes_what_its_table_says_it_takes_and_leaves_what_it_says_stays() {
    if child_folder().is_some() {
        return the_steps(Flow::Command);
    }
    in_a_child("the_command_takes_what_its_table_says_it_takes_and_leaves_what_it_says_stays", "agent-files-removal-command");
}

/// The first line of the page is that the agents come first: the skill link of an agent points into the state folder, the hooks verb leaves it, and when the folder is
/// gone first the verb that takes the link away no longer knows it for Cursio's.
#[test]
fn the_skill_link_points_into_the_folder_that_is_deleted_and_the_hooks_verb_leaves_it() {
    if let Some(folder) = child_folder() {
        let world = World::of(folder);
        world.person();
        assert_eq!(crate::library_cmd::command(&words(&["install", "cursio", "--agent", "claude"])), 0);
        let link = world.skill_link();
        let target = std::fs::read_link(&link).expect("the skill is a link");
        let there = |path: &Path| crate::os_fs::canonical(path).unwrap_or_else(|_| path.to_path_buf());
        let target = if target.is_absolute() { target } else { link.parent().unwrap().join(target) };
        assert!(there(&target).starts_with(there(&world.data)), "the link goes to {}, which is not under {}", target.display(), world.data.display());
        assert_eq!(crate::install::command("uninstall", &words(&["claude"])), 0);
        assert!(std::fs::symlink_metadata(&link).is_ok(), "`hooks uninstall` left the skill link");
        let _ = std::fs::remove_dir_all(&world.data);
        assert!(std::fs::symlink_metadata(&link).is_ok() && std::fs::metadata(&link).is_err(), "the link is there and goes nowhere");
        return;
    }
    in_a_child("the_skill_link_points_into_the_folder_that_is_deleted_and_the_hooks_verb_leaves_it", "agent-files-removal-skill");
}

#[test]
fn a_place_that_no_row_and_no_sentence_names_is_a_fault() {
    let row = |key, says: &'static [&'static str], way_words: &'static [&'static str]| uninstall::Row {
        key,
        says,
        what: "a place",
        way_words,
        how: "",
        after: After::Stays,
        place: Place::Spread,
        on_a_mac_only: false,
    };
    let table = [row("completions", &["completions install"], &[]), row("checkpoints", &["checkpoint prune"], &["cursio checkpoint prune"])];
    let hints = [hint("completions", ".zsh/completions/_cursio"), hint("checkpoints", "ref refs/cursio/checkpoints/")];
    let seen: Vec<Seen> = table.iter().map(|row| Seen { row, hints: hints.iter().filter(|hint| hint.key == row.key).collect() }).collect();
    let page = "\n## 8. Remove\n\nrun cursio checkpoint prune, and completions install stays.\n\n## Licences\n";
    let stays = |found: &[&str], page: &str, flow: Flow| faults(&found.iter().map(|path| path.to_string()).collect::<Vec<_>>(), &seen, page, flow);
    // What the rows name, said by the page: no fault.
    assert_eq!(stays(&[".zsh/completions/_cursio", "ref refs/cursio/checkpoints/pane-1/1"], page, Flow::Bare), Vec::<String>::new());
    // A path that appears and that no row names.
    let found = stays(&[".zsh/completions/_cursio", "ref refs/cursio/checkpoints/pane-1/1", "Library/Caches/dev.cursio/x"], page, Flow::Bare);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("Library/Caches/dev.cursio/x"), "{found:?}");
    // A row that the page does not say.
    let found = stays(&[".zsh/completions/_cursio", "ref refs/cursio/checkpoints/pane-1/1"], "\n## 8. Remove\n\nnothing\n\n## Licences\n", Flow::Bare);
    assert!(found.iter().any(|fault| fault.contains("completions install")), "{found:?}");
    assert!(found.iter().any(|fault| fault.contains("does not give the way `cursio checkpoint prune`")), "{found:?}");
    // A row that nothing of is left, and a way that left its place.
    assert!(stays(&[".zsh/completions/_cursio"], page, Flow::Bare).iter().any(|fault| fault.contains("nothing of it was left")));
    assert!(stays(&[".zsh/completions/_cursio", "ref refs/cursio/checkpoints/pane-1/1"], page, Flow::Ways).iter().any(|fault| fault.contains("is still there")));
}
