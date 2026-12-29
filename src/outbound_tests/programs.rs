//! `t1` of the audit: the programs Cursio starts, and what outside data reaches their arguments and their environment.
//!
//! The census itself (every start outside the tests, and what reaches it) is in the report of the pack; what is pinned here are the
//! facts that a later change could break without a red anywhere: a file name is never a pattern for git, a poll of a project runs no program that
//! the project's own git config names, and the places that start git all keep a prompt away from a person who is not there.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::testkit::scratch::Scratch;

/// A repository in a temporary folder of its own, with `a.txt` and what `names` lists committed, and nothing in it of the person's config.
/// None where there is no git (a test then says so and ends).
pub(super) fn repo(name: &str, names: &[&str]) -> Option<(Scratch, PathBuf)> {
    let git = crate::disk::git()?;
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    let run = |args: &[&str]| {
        let mut command = Command::new(&git);
        crate::testkit::git::hermetic(&mut command);
        let out = command
            .args(["-c", "user.name=Cursio", "-c", "user.email=c@example.invalid", "-c", "init.defaultBranch=main"])
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    };
    run(&["init", "-q"]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    for file in names {
        std::fs::write(root.join(file), "star\n").unwrap();
    }
    run(&["add", "-A"]);
    run(&["commit", "-q", "-m", "first"]);
    Some((scratch, root))
}

/// The same git, asked something of the repository, for the setup of a test.
pub(super) fn git_in(root: &Path, args: &[&str]) {
    let git = crate::disk::git().expect("a repository was made, so git is there");
    let mut command = Command::new(git);
    crate::testkit::git::hermetic(&mut command);
    let out = command.args(args).current_dir(root).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

// ---- a file's name is a name, never a pattern -----------------------------------------------------------------------

/// What the Changes panel shows for a file is what git says of THAT file. A file called `*.txt`, `:(top)a.txt` or `:(bogus)x` is a file of
/// a repository like another (the names of a repository that was cloned are not the person's), and git reads such a word after `--` as a
/// pathspec with a pattern or with magic in it: the diff of another file was shown under its name, and a name that git calls a bad
/// pathspec made the panel say an error for a file that is only called so.
#[cfg(unix)]
#[test]
fn the_diff_of_a_file_is_the_diff_of_that_file_whatever_its_name_looks_like_to_git() {
    let names = ["*.txt", ":(top)a.txt", ":(bogus)x"];
    let Some((_guard, root)) = repo("outbound-pathspec", &names) else {
        println!("SKIPPED: git is not here");
        return;
    };
    std::fs::write(root.join("a.txt"), "two\n").unwrap();
    for name in names {
        // Nothing of THIS file changed: its diff is empty, and it is no error.
        match crate::disk::diff_of(&root, name) {
            Ok(text) => assert!(text.trim().is_empty(), "{name:?} was shown the diff of another file:\n{text}"),
            Err(error) => panic!("{name:?} is a file like another and git was asked of it as of a pattern: {error}"),
        }
        // And a change of exactly that file is the one that is shown.
        std::fs::write(root.join(name), "changed\n").unwrap();
        let text = crate::disk::diff_of(&root, name).unwrap_or_else(|error| panic!("{name:?}: {error}"));
        assert!(text.contains("+changed") && !text.contains("+two"), "{name:?}:\n{text}");
        std::fs::write(root.join(name), "star\n").unwrap();
    }
    assert!(crate::disk::diff_of(&root, "a.txt").unwrap().contains("+two"));
}

/// A name that goes out of the project, or is no name, is refused before git is asked.
#[test]
fn a_path_that_leaves_the_project_is_not_asked_of_git() {
    let Some((_guard, root)) = repo("outbound-inside", &[]) else {
        println!("SKIPPED: git is not here");
        return;
    };
    for name in ["../a.txt", "/etc/passwd", "", "a/../../b", "sub/../../x"] {
        assert!(crate::disk::diff_of(&root, name).is_err(), "{name:?} was asked of git");
    }
}

// ---- a poll runs no program that the project's git config names -----------------------------------------------------

/// What a repository's own config can make git run while it only looks: a program for what the file system says (`core.fsmonitor`), one
/// that draws a diff (`diff.external`) and one that turns a file to text first (`diff.NAME.textconv`). Each is `touch`, and `touch` leaves
/// a trace: the file `2` (its first argument is the version of the protocol), the file `100644` (the mode that git names in the call of an
/// external diff) and a newer time on `a.txt` (the textconv is given the file).
#[cfg(unix)]
struct Traps {
    root: PathBuf,
    old: std::time::SystemTime,
}

#[cfg(unix)]
impl Traps {
    fn set(root: &Path) -> Traps {
        let touch = ["/usr/bin/touch", "/bin/touch"].into_iter().find(|path| Path::new(path).is_file()).expect("touch");
        git_in(root, &["config", "core.fsmonitor", touch]);
        git_in(root, &["config", "diff.external", touch]);
        git_in(root, &["config", "diff.trap.textconv", touch]);
        std::fs::write(root.join(".gitattributes"), "*.txt diff=trap\n").unwrap();
        std::fs::write(root.join("a.txt"), "two\n").unwrap();
        let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        let traps = Traps { root: root.to_path_buf(), old };
        traps.rewind();
        traps
    }

    fn rewind(&self) {
        let file = std::fs::OpenOptions::new().write(true).open(self.root.join("a.txt")).unwrap();
        file.set_modified(self.old).unwrap();
    }

    /// What a program of the config left, and the traps set again.
    fn sprung(&self) -> Vec<&'static str> {
        let mut found = Vec::new();
        for (file, what) in [("2", "core.fsmonitor"), ("100644", "diff.external")] {
            if self.root.join(file).exists() {
                found.push(what);
                let _ = std::fs::remove_file(self.root.join(file));
            }
        }
        let modified = std::fs::metadata(self.root.join("a.txt")).and_then(|meta| meta.modified()).unwrap();
        if modified != self.old {
            found.push("a program of the config touched the file (diff.external or the textconv)");
            self.rewind();
        }
        found
    }
}

/// Every look that Cursio takes at a project by itself (the Changes panel, the branch chip, the checkpoint of a turn, the state of a task)
/// asks git for it so that a config of the project cannot run a program of its own then. A person who clones a project does not get its
/// `.git/config`, but a folder that came as an archive, a copy or a tool's output has one, and a poll must not be what runs it.
#[cfg(unix)]
#[test]
fn the_polls_of_a_project_start_no_program_that_its_own_git_config_names() {
    let Some((_guard, root)) = repo("outbound-config", &[]) else {
        println!("SKIPPED: git is not here");
        return;
    };
    let traps = Traps::set(&root);
    let mut sprung: Vec<String> = Vec::new();
    let mut check = |name: &str| {
        for what in traps.sprung() {
            sprung.push(format!("{name}: {what}"));
        }
    };

    let _ = crate::disk::status(&root);
    check("disk::status");
    let _ = crate::disk::numstat(&root);
    check("disk::numstat");
    let _ = crate::disk::diff_of(&root, "a.txt");
    check("disk::diff_of");
    let _ = crate::gitops::status(&root);
    check("gitops::status");
    let _ = crate::gitops::diff_all(&root, Some("a.txt"), crate::gitops::Scope::Unstaged);
    check("gitops::diff_all (Unstaged)");
    let _ = crate::gitops::diff_all(&root, None, crate::gitops::Scope::BranchBase);
    check("gitops::diff_all (BranchBase)");
    let _ = crate::testkit::gitops::hunks(&root, "a.txt", crate::gitops::Scope::Unstaged);
    check("gitops::hunks");
    let _ = crate::gitops::branch_changes(&root);
    check("gitops::branch_changes");
    let _ = crate::gitops::branches(&root);
    check("gitops::branches");
    let _ = crate::gitops::log(&root, 3);
    check("gitops::log");
    if let Ok(entries) = crate::worktree::list(&root)
        && let Some(main) = entries.first()
    {
        check("worktree::list");
        let _ = crate::worktree::state_of(main, main);
        check("worktree::state_of");
    }
    let _ = crate::checkpoint::snapshot_with(&root, "chat-outbound", "t1", &crate::checkpoint::Limits::default());
    check("checkpoint::snapshot_with");
    assert!(sprung.is_empty(), "a program that the project's own git config names was run:\n{}", sprung.join("\n"));
}

// ---- what the source says ---------------------------------------------------------------------------------------------

/// The workspace source that is not a test: every `.rs` file of it without what is behind `#[cfg(test)]` (a module that is declared in
/// another file is a file of its own, and a test file is left out by its name).
pub(super) fn sources() -> Vec<(String, String)> {
    let root = crate::testkit::tree::root();
    let mut dirs = vec![root.join("src"), root.join("core").join("src")];
    if let Ok(crates) = std::fs::read_dir(root.join("crates")) {
        dirs.extend(crates.flatten().map(|member| member.path().join("src")));
    }
    dirs.sort();
    let mut all = Vec::new();
    for dir in dirs {
        if dir.is_dir() {
            // Keep the original names for the app. Resolve test declarations inside each crate before combining files.
            let prefix = dir.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            for (name, text) in crate_sources(&dir) {
                let name = if prefix == "src" { name } else { format!("{prefix}/{name}") };
                all.push((name, text));
            }
        }
    }
    all
}

fn crate_sources(base: &Path) -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut paths: Vec<PathBuf> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(base, &mut files);
    let mut found = Vec::new();
    for path in files {
        let rel = path.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
        let name = rel.rsplit('/').next().unwrap_or(&rel);
        let is_test = rel.starts_with("testkit/")
            || rel.starts_with("outbound_tests")
            || rel.contains("/tests/")
            || rel.contains("/window_tests/")
            || rel.starts_with("tests/")
            || name.ends_with("_tests.rs")
            || name.ends_with("_test.rs")
            || name == "tests.rs"
            || name == "harness.rs"
            || name.contains("fixture");
        if is_test {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        found.push((rel, text));
    }
    // A file that is a module of tests as a whole is known by its parent: the line `mod NAME;` is behind `#[cfg(test)]` there.
    let texts: std::collections::HashMap<String, String> = found.iter().cloned().collect();
    found
        .into_iter()
        .filter(|(rel, _)| !declared_for_tests_only(rel, &texts))
        .map(|(rel, text)| (rel, without_test_items(&text)))
        .collect()
}

fn test_gate(line: &str) -> bool {
    line == "#[cfg(test)]" || line == "#[cfg(any(test, test_support))]"
        || line.starts_with("#[cfg(all(test,") || line.starts_with("#[cfg(all(any(test, test_support),")
}

/// Whether the file `rel` is a module that its parent declares behind `#[cfg(test)]` (`mod NAME;`), and so is all of it tests or the
/// stand-ins of tests (`look_rules.rs`, `agent_sheet/test_home.rs`). The parent of `a/b.rs` is `a.rs` or `a/mod.rs`; of `x.rs` it is `main.rs` or `lib.rs`.
fn declared_for_tests_only(rel: &str, texts: &std::collections::HashMap<String, String>) -> bool {
    let (dir, file) = rel.rsplit_once('/').unwrap_or(("", rel));
    let name = file.trim_end_matches(".rs");
    let parents: Vec<String> = if dir.is_empty() {
        vec!["main.rs".to_string(), "lib.rs".to_string()]
    } else {
        vec![format!("{dir}.rs"), format!("{dir}/mod.rs")]
    };
    parents.iter().filter_map(|parent| texts.get(parent)).any(|text| {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        lines.iter().enumerate().any(|(at, line)| {
            let declares = line.trim_start_matches("pub(crate) ").trim_start_matches("pub(super) ").trim_start_matches("pub ");
            // The attributes that stand directly over the line, and no line that is above them.
            declares == format!("mod {name};")
                && lines[..at]
                    .iter()
                    .rev()
                    .take_while(|above| above.starts_with("#["))
                    .any(|above| test_gate(above))
        })
    })
}

/// The text without what is behind `#[cfg(test)]` (or `#[cfg(all(test, ...))]`). A module with a body ends the file's own code: all that is
/// after it is the tests of the file (the braces of a test's strings are not counted, so one module is cut as a whole and not by its
/// braces). Before it, each small item that is behind the attribute is left out: a function, a static, a `use`, a statement, an arm. It ends
/// where its braces close, or at its `;` when it has none. A module that is declared in another file is a file of its own, and a test file
/// is left out by its name (`sources`).
fn without_test_items(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let next_item = |from: usize| lines[from..].iter().map(|next| next.trim()).find(|next| !next.starts_with("#["));
    let end = lines
        .iter()
        .enumerate()
        .find(|(at, line)| test_gate(line.trim()) && next_item(*at + 1).is_some_and(|next| next.starts_with("mod ") && next.ends_with('{')))
        .map_or(lines.len(), |(at, _)| at);
    let mut kept = Vec::with_capacity(end);
    let mut at = 0;
    while at < end {
        let line = lines[at].trim();
        if test_gate(line) {
            // Skip the attributes that follow, then the item itself.
            at += 1;
            while at < end && lines[at].trim().starts_with("#[") {
                at += 1;
            }
            let (mut depth, mut opened) = (0_i32, false);
            while at < end {
                let code = lines[at].split("//").next().unwrap_or("");
                depth += code.matches('{').count() as i32 - code.matches('}').count() as i32;
                opened |= code.contains('{');
                at += 1;
                if (opened && depth <= 0) || (!opened && code.trim_end().ends_with(';')) {
                    break;
                }
            }
            continue;
        }
        kept.push(lines[at]);
        at += 1;
    }
    kept.join("\n")
}

/// The window starts no AppleScript: a title or a name that an agent chose is never put into the text of a script, because there is none.
/// A new `osascript` (or the Foundation way to the same thing) is a reason to read this item again, and is not added by this test going quiet.
#[test]
fn nothing_in_the_product_runs_applescript() {
    let mut found = Vec::new();
    for (rel, text) in sources() {
        for (number, line) in text.lines().enumerate() {
            let lower = line.to_ascii_lowercase();
            let code = line.trim_start();
            if (lower.contains("osascript") || lower.contains("nsapplescript")) && !code.starts_with("//") {
                found.push(format!("{rel}:{}: {}", number + 1, line.trim()));
            }
        }
    }
    assert!(found.is_empty(), "AppleScript is run, and the text that goes into it must be quoted by the item's rule (an argument of the script, never a splice):\n{}", found.join("\n"));
}

/// The files that find git themselves, with their text: the places that start it. The four that only ask where it is are left out.
fn files_that_find_git() -> Vec<(String, String)> {
    // Four places only ask WHERE git is, and start nothing: for words on the screen (`win_git.rs`: where to get it when it is missing;
    // `doctor/windows.rs`: a row of `cursio doctor`), and for the Git Bash that stands beside it (`os_shell/list.rs`, b2507: one of the shells a new
    // tab can open in; `limits.rs`: the bash that Claude Code's status line is run in on Windows). They are held to that here, so that a file that
    // starts a program has to join the list below. (`limits.rs` joined when the pack of the panes' keys and starts came to main: it asks where git is, to find that bash, and starts none.)
    const ONLY_LOOK: [&str; 4] = ["win_git.rs", "doctor/windows.rs", "os_shell/list.rs", "limits.rs"];
    let mut finders = Vec::new();
    for (rel, text) in sources() {
        if ONLY_LOOK.contains(&rel.as_str()) {
            assert!(!text.contains("Command::new("), "{rel} starts a program now: it only looks for git, and one that starts git keeps a prompt away");
            continue;
        }
        let finds = text.lines().any(|line| {
            let code = line.trim_start();
            !code.starts_with("//")
                && (code.contains("disk::git()") || code.contains("Command::new(\"git\")") || code.contains("pub fn git() -> Option<PathBuf>"))
        });
        if finds {
            finders.push((rel, text));
        }
    }
    finders
}

/// Git is asked by five places and by the `gitops` runner. Each that finds git itself keeps a prompt from a person who is not there
/// (`GIT_TERMINAL_PROMPT=0`; the `gitops` runner also leads a session of its own, so that neither git nor ssh has a terminal to ask on):
/// a file that starts git and says nothing of it would hold a poll on a password.
#[test]
fn every_place_that_finds_git_keeps_it_from_asking_a_person() {
    let finders = files_that_find_git();
    let names: Vec<&str> = finders.iter().map(|(rel, _)| rel.as_str()).collect();
    // The ones known on the day of the audit: a new one is read before it is added here.
    for known in ["checkpoint.rs", "disk.rs", "gitops.rs", "gitops/clone.rs", "gitops/overlap.rs", "gitops/probe.rs", "plugin_install.rs", "worktree.rs"] {
        assert!(names.contains(&known), "{known} no longer finds git itself: read this test's list again ({names:?})");
    }
    for (rel, text) in &finders {
        let guarded = text.contains("GIT_TERMINAL_PROMPT");
        // These two go through `gitops::run`, which sets it for every program it runs.
        let through_the_runner = matches!(rel.as_str(), "gitops/overlap.rs" | "gitops/probe.rs") && text.contains("run(");
        assert!(guarded || through_the_runner, "{rel} starts git and does not keep a prompt away from the person");
    }
    // 8 since b873: `gitops/clone.rs` starts git itself, to read what it says while it clones, and says `GIT_TERMINAL_PROMPT` for itself too.
    assert_eq!(names.len(), 8, "a new file that starts git: say whether it can wait for a password, then add it above ({names:?})");
}

/// A window that was started from a hook, from a script of a repository or by `git rebase --exec` has `GIT_DIR`, `GIT_WORK_TREE` and `GIT_INDEX_FILE` in its environment, and git follows
/// them over the folder it is given (`git -C other status` reads the repository that the window came from, and a discard or a commit lands in it). Each file that starts git takes them
/// out of what it hands on (`gitops::forget_repository`, or a list of its own, or an environment that begins empty), or goes through the runner that does.
#[test]
fn every_place_that_starts_git_takes_the_inherited_repository_out_of_what_it_hands_on() {
    for (rel, text) in files_that_find_git() {
        let through_the_runner = matches!(rel.as_str(), "gitops/overlap.rs" | "gitops/probe.rs") && text.contains("run(");
        let forgets = text.contains("forget_repository(") || text.contains("prepared(") || text.contains("\"GIT_DIR\"") || text.contains("env_clear()");
        assert!(forgets || through_the_runner, "{rel} starts git and leaves the GIT_DIR of the window to it: take it out with `gitops::forget_repository`");
    }
}

/// The variables that git is made to forget are ONE list (`gitops::forget_repository`): a place that starts git takes it from there and has no copy of it, so that a variable that is added to the list reaches every place and
/// not only the ones that were there when it was copied (`GIT_DIFF_OPTS` and `GIT_EXTERNAL_DIFF`, which make git write a patch that nothing here can parse, were in none of the copies). `GIT_QUARANTINE_PATH` is the name that only a list has.
#[test]
fn the_variables_that_every_place_that_starts_git_forgets_are_one_list_that_no_place_copies() {
    for (rel, text) in files_that_find_git() {
        if rel != "gitops.rs" {
            assert!(!text.contains("GIT_QUARANTINE_PATH"), "{rel} has a list of its own of what git forgets: take it from `gitops::forget_repository`");
        }
    }
}

/// A program that git is started with an environment of its own (`env_clear()`) is given what keeps git from asking a person by the same list that every other call takes it from (`gitops::NO_ASKING`): the install of a plugin said
/// `GIT_TERMINAL_PROMPT` and nothing of the credential manager of a computer, which opens a window that no setting of the terminal stops.
#[test]
fn every_place_that_starts_git_with_an_environment_of_its_own_takes_what_keeps_it_from_asking_from_one_list() {
    for (rel, text) in files_that_find_git() {
        if text.contains("env_clear()") {
            assert!(text.contains("NO_ASKING"), "{rel} starts git with an environment of its own and does not take `gitops::NO_ASKING` into it");
        }
    }
}

/// Where a tag has the name of a branch, git writes the branch as `heads/NAME` when it is asked for the short name (`symbolic-ref --short`, `rev-parse --abbrev-ref`), and going to
/// that name leaves HEAD on no branch. The name of a branch is cut from its whole name (`gitops::branch_said`, or the `refs/heads/` that `for-each-ref` writes).
#[test]
fn no_place_asks_git_for_the_short_name_of_a_branch() {
    for (rel, text) in sources() {
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let near = lines[at..lines.len().min(at + 4)].join(" ");
            let shortens = (line.contains("\"symbolic-ref\"") && near.contains("\"--short\"")) || line.contains("--abbrev-ref");
            assert!(!shortens, "{rel}:{}: a branch is named from `symbolic-ref -q HEAD` by `gitops::branch_said`, never by `--short`", at + 1);
        }
    }
}
