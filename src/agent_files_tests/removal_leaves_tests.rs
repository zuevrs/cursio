//! Tests only: what the steps of `docs/INSTALL.md` section 8 (Remove) leave behind, and whether the page says so. A home that is the test's own gets two agents that are
//! stand-ins (their folders and files are made here, and no real agent is started: programs are looked for on a PATH of the test's own, and none is run), a project with
//! checkpoints and a Task, and what Cursio writes outside its own folders when a person lets it: the hooks, the skill link, the status line of the limits, the tools on an
//! agent's list, the completions, the link of the `cursio` command. Then the steps of the page are followed, and what is left in the home and in the project's `.git` is listed.
//!
//! It is red when a place is left that the page does not say stays (a path that was not in the home before, a line of Cursio's in a file that was the person's own, a ref or a
//! Task of the project), and when the table below, which is this test's own, says that a place stays and nothing of it was left. Each row of the table names the words of
//! section 8 that say that the place stays, so a row cannot be added without the page saying it, nor a sentence of the page kept for a place that no longer stays; and a row
//! cannot be taken out without a leftover going unnamed.
//!
//! It is run twice. The first run follows the three steps of the page and nothing else, which is how most people remove an app: what it leaves is what the page's list of what
//! stays has to name. The second also does each thing that the list gives as the way to take a place away, before the folders go: what it leaves is the places that the page
//! gives no way for, and a way that does not take its place away is red.
//!
//! What a home of a test cannot make is only said in the page and is not in the table: the Open at login item and the privacy grants (the system keeps them), Spotlight's index,
//! `~/.cursio/bin` on a far Computer, the pictures of Point at the screen in `~/Library/Caches/Cursio` (a frame needs the screen), and the keys that omp and Codex keep (their own
//! pages write them). Claude Code, Codex and pi put Cursio's tools on their lists by their own programs, which are never run here, so `mcp uninstall` is followed against
//! OpenCode's file, which Cursio writes itself. The command link goes through a disk that looks at the test's home alone, because the real `remove` also looks in
//! `/usr/local/bin` and `/opt/homebrew/bin`. The page is a Mac's, so the test is: the rc file of bash is `.bash_profile` there.

use super::states::{child_folder, run_child_with};
use crate::command_link::{self, Disk, Entry, Know, RealDisk};
use crate::completions::{self, Shell};
use crate::testkit::scratch::Scratch;
use crate::testkit::stage::executable;
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The page, as it is in this build.
const PAGE: &str = include_str!("../../docs/INSTALL.md");

/// The status line that the person has before Cursio's limits are turned on: Cursio sets it aside and puts it back.
const OWN_LINE: &str = "~/bin/mystatus.sh --short";

/// The name of a Task.
const TASK: &str = "fix-login";

/// A place that stays after the steps of the page.
struct Row {
    /// What a leftover is told by, from the home. A path that was not in the home before is told as it is (`.zsh/completions/_cursio`); a line of a file that was the person's
    /// own and still has Cursio in it is `PATH: LINE`; a ref of the project is `ref NAME`, and a Task of it `worktree PATH`. A row names the leftovers whose path ENDS with its
    /// place (or begins with it, where the place ends with a `/`), so the place `/opencode.json` is not the copy `opencode.json.cursio-backup` beside it.
    place: &'static str,
    /// What the line of such a file must also hold ("" for any).
    line: &'static str,
    /// The words of section 8 that say that it stays.
    says: &'static str,
    /// What section 8 gives as the way to take it away: None where it gives none.
    way: Option<&'static str>,
}

impl Row {
    fn names(&self, leftover: &str) -> bool {
        let (path, line) = leftover.split_once(": ").unwrap_or((leftover, ""));
        let at = if self.place.ends_with('/') { path.starts_with(self.place) } else { path.ends_with(self.place) };
        at && line.to_ascii_lowercase().contains(&self.line.to_ascii_lowercase())
    }
}

/// The places that stay, each with the words of the page that say so and, where there is one, the way that it gives to take the place away.
fn rows() -> Vec<Row> {
    let row = |place, says, way| Row { place, line: "", says, way };
    vec![
        row(".cursio-backup", ".cursio-backup", None),
        row(".zsh/completions/_cursio", "~/.zsh/completions", None),
        row("bash-completion/completions/cursio", "~/.local/share/bash-completion/completions/cursio", None),
        row("fish/completions/cursio.fish", "~/.config/fish/completions/cursio.fish", None),
        row(".zshrc", "~/.zshrc", None),
        row(".bash_profile", "~/.bash_profile", None),
        Row { place: ".claude/settings.json", line: "statusline", says: "Claude Code's status line", way: Some("cursio hooks uninstall claude --usage") },
        row(".config/opencode/opencode.json", "Cursio's tools on an agent's list", Some("cursio mcp uninstall")),
        // The page says the verb in one span and the flags in another, because `cursio --help` has no line for the flags of `prune` (`cursio checkpoint --help` has them) and a text may
        // not name in a `cursio ...` span a flag that the usage lacks.
        row("ref refs/cursio/checkpoints/", "refs/cursio/checkpoints/", Some("--keep 0 --days 0")),
        row("app-worktrees/fix-login", "<project>-worktrees/<task>", Some("cursio worktree archive")),
        row("ref refs/heads/cursio/fix-login", "`cursio/<task>`", Some("cursio worktree archive")),
    ]
}

/// Section 8 of the page, from its heading to the next.
fn section_8(page: &str) -> &str {
    let start = page.find("\n## 8. Remove\n").expect("INSTALL.md has no section 8") + 1;
    let rest = &page[start..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |at| at + 3);
    &rest[..end]
}

/// What is wrong with what was left, a line each: a leftover that no row names; a row that the page does not say; a row that nothing was left of (and, where the
/// ways were followed, a row with a way that is still there, and a row with none that is gone).
fn faults(found: &[String], rows: &[Row], page: &str, ways: bool) -> Vec<String> {
    let section = section_8(page);
    let mut faults = Vec::new();
    for leftover in found {
        if !rows.iter().any(|row| row.names(leftover)) {
            faults.push(format!(
                "left after the steps, and no row names it: `{leftover}` (say in section 8 of docs/INSTALL.md that it stays and how to take it away, and add a row)"
            ));
        }
    }
    for row in rows {
        let left = found.iter().any(|leftover| row.names(leftover));
        if !section.to_ascii_lowercase().contains(&row.says.to_ascii_lowercase()) {
            faults.push(format!("section 8 does not say `{}`, which the row `{}` stands on", row.says, row.place));
        }
        if let Some(way) = row.way
            && !section.contains(way)
        {
            faults.push(format!("section 8 does not give the way `{way}` of the row `{}`", row.place));
        }
        match (ways, row.way, left) {
            (true, Some(way), true) => faults.push(format!("`{way}` was followed and `{}` is still there", row.place)),
            (true, None, false) | (false, _, false) => faults.push(format!("the row `{}` says that it stays, and nothing of it was left", row.place)),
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
struct HomeOnly<'a>(&'a Path);

impl HomeOnly<'_> {
    fn inside(&self, path: &Path) -> bool {
        path.starts_with(self.0)
    }
}

impl Disk for HomeOnly<'_> {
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
        write(&self.settings(), &format!("{{\n  \"model\": \"opus\",\n  \"statusLine\": {{ \"type\": \"command\", \"command\": \"{OWN_LINE}\" }}\n}}\n"));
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
        command_link::install(&know, &HomeOnly(&self.home)).expect("the link of the cursio command");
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
        let gone = command_link::remove(&know, &HomeOnly(&self.home)).expect("the link is taken away");
        assert_eq!(gone.len(), 1, "one link was Cursio's: {gone:?}");
    }

    /// Step 3, the last of it: the folders.
    fn deletes_the_folders(&self) {
        for folder in [self.home.join(".config").join("cursio"), self.data.clone(), self.home.join(".cursio").join("bin")] {
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    /// What the list of what stays gives as ways, each once and in its place: the limits, the tools, the checkpoints, the Task.
    fn follows_the_ways(&self) {
        assert_eq!(crate::install::command("uninstall", &words(&["claude", "--usage"])), 0, "hooks uninstall claude --usage");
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
        &[("CURSIO_HOME", &world.data), ("PATH", Path::new(&path)), ("CURSIO_PATH_ONLY", Path::new("1")), ("XDG_DATA_HOME", &share)],
    );
}

fn the_steps_of_the_page(ways: bool) {
    let world = World::of(child_folder().expect("a child"));
    let person = world.person();
    world.lets_cursio_in();
    world.takes_cursio_out_of_the_agents();
    if ways {
        world.follows_the_ways();
    }
    world.takes_the_link_away();
    world.deletes_the_folders();
    let found = leftovers(&world.home, &person, &world.project);
    let said = faults(&found, &rows(), PAGE, ways);
    assert!(said.is_empty(), "{}\n\nwhat was left:\n{}", said.join("\n"), found.join("\n"));
    if ways {
        let settings = std::fs::read_to_string(world.settings()).unwrap();
        assert!(settings.contains(OWN_LINE), "the status line that the person had is back: {settings}");
    } else {
        // The page says that the copy that `hooks uninstall` leaves still has Cursio's hooks in it.
        let copy = std::fs::read_to_string(crate::install::backup_path(&world.settings())).expect("the copy beside Claude Code's settings");
        assert!(copy.contains("CURSIO_BIN"), "the copy that the uninstall left has Cursio's hooks: {copy}");
    }
    // Every row is needed: with any one of them taken out, a leftover that nothing else names is a fault. (Where the ways were followed, a row with a way has nothing left to name.)
    for at in 0..rows().len() {
        let mut fewer = rows();
        let gone = fewer.remove(at);
        if ways && gone.way.is_some() {
            continue;
        }
        let said = faults(&found, &fewer, PAGE, ways);
        assert!(!said.is_empty(), "the row `{}` can be taken out and the test is still green", gone.place);
    }
}

#[test]
fn the_three_steps_of_the_page_leave_what_its_list_says_stays() {
    if child_folder().is_some() {
        return the_steps_of_the_page(false);
    }
    in_a_child("the_three_steps_of_the_page_leave_what_its_list_says_stays", "agent-files-removal-bare");
}

#[test]
fn the_ways_of_the_list_take_away_what_they_say_and_what_has_no_way_stays() {
    if child_folder().is_some() {
        return the_steps_of_the_page(true);
    }
    in_a_child("the_ways_of_the_list_take_away_what_they_say_and_what_has_no_way_stays", "agent-files-removal-ways");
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
    let row = |place, says, way| Row { place, line: "", says, way };
    let rows = [row(".zsh/completions/_cursio", "completions install", None), row("ref refs/cursio/checkpoints/", "checkpoint prune", Some("cursio checkpoint prune"))];
    let page = "\n## 8. Remove\n\nrun cursio checkpoint prune, and completions install stays.\n\n## Licences\n";
    let stays = |found: &[&str], page: &str, ways: bool| faults(&found.iter().map(|path| path.to_string()).collect::<Vec<_>>(), &rows, page, ways);
    // What the rows name, said by the page: no fault.
    assert_eq!(stays(&[".zsh/completions/_cursio", "ref refs/cursio/checkpoints/pane-1/1"], page, false), Vec::<String>::new());
    // A path that appears and that no row names.
    let found = stays(&[".zsh/completions/_cursio", "ref refs/cursio/checkpoints/pane-1/1", "Library/Caches/dev.cursio/x"], page, false);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("Library/Caches/dev.cursio/x"), "{found:?}");
    // A row that the page does not say.
    let found = stays(&[".zsh/completions/_cursio", "ref refs/cursio/checkpoints/pane-1/1"], "\n## 8. Remove\n\nnothing\n\n## Licences\n", false);
    assert!(found.iter().any(|fault| fault.contains("completions install")), "{found:?}");
    // A row that nothing of is left, and a way that left its place.
    assert!(stays(&[".zsh/completions/_cursio"], page, false).iter().any(|fault| fault.contains("nothing of it was left")));
    assert!(stays(&[".zsh/completions/_cursio", "ref refs/cursio/checkpoints/pane-1/1"], page, true).iter().any(|fault| fault.contains("is still there")));
}
