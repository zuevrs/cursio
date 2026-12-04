//! The decision of where a helper works (`helper_worktree.rs`), cell by cell, and the hostile Folders it is asked about. What git says is tried
//! on throwaway repositories made here, with a git of the test's own (none of the user's settings are read); the decision itself needs no git.

use super::*;
use std::cell::Cell;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

// ---- the cells of the decision ---------------------------------------------------------------------------------------------------------

fn ask(caller: Caller, power: Level) -> Ask {
    Ask { caller, power, same_folder: false, other_computer: false }
}

fn ready() -> Repo {
    Repo::Ready(Ready { branch: Some("main".into()), changed: Some(0) })
}

/// What `decide` says for an ask and a repo, and whether it had to look at the Folder.
fn decided(ask: &Ask, repo: Repo) -> (Verdict, bool) {
    let looked = Cell::new(false);
    let verdict = decide(ask, || {
        looked.set(true);
        repo
    });
    (verdict, looked.get())
}

#[test]
fn a_manager_s_helper_that_may_write_gets_a_worktree_in_a_repository_and_every_other_cell_keeps_the_folder() {
    let wide = [Level::Edits, Level::Full];
    for power in wide {
        let (verdict, looked) = decided(&ask(Caller::Manager, power), ready());
        assert_eq!(verdict, Verdict::Worktree(Ready { branch: Some("main".into()), changed: Some(0) }), "{power:?}");
        assert!(looked, "{power:?}: the Folder is what is asked about");
    }
    // A helper that only reads, or of which nothing is known, shares the Folder as it did, and the Folder is not even looked at.
    for power in [Level::Safe, Level::Unknown] {
        let (verdict, looked) = decided(&ask(Caller::Manager, power), ready());
        assert_eq!(verdict, Verdict::Shares(Why::ReadsOnly), "{power:?}");
        assert!(!looked, "{power:?}");
    }
    // A person's own start is the person's, whatever it asks for.
    for power in [Level::Unknown, Level::Safe, Level::Edits, Level::Full] {
        let (verdict, looked) = decided(&ask(Caller::Person, power), ready());
        assert_eq!(verdict, Verdict::Shares(Why::Person), "{power:?}");
        assert!(!looked, "{power:?}");
    }
    // `--same-folder` takes it back.
    for power in wide {
        let (verdict, looked) = decided(&Ask { same_folder: true, ..ask(Caller::Manager, power) }, ready());
        assert_eq!(verdict, Verdict::Shares(Why::Asked), "{power:?}");
        assert!(!looked, "{power:?}");
    }
    // Another Computer's Folders are not ours to make a Worktree in.
    let (verdict, looked) = decided(&Ask { other_computer: true, ..ask(Caller::Manager, Level::Full) }, ready());
    assert_eq!(verdict, Verdict::Shares(Why::OtherComputer));
    assert!(!looked);
}

/// What the words of the line ask for is what decides the Worktree (`Ask::of_line`). A line whose agent stands after a Return was read as the end of a comment that never ended, or as a word of the
/// command before it, so a helper that may write was found to read only, and shared the Folder with the others.
#[test]
fn a_helper_whose_agent_stands_after_a_return_gets_a_worktree_as_it_does_after_a_new_line() {
    for before in ["echo hi # a comment", "cursio acp --name x"] {
        for end in ["\n", "\r", "\r\n"] {
            let line = format!("{before}{end}claude --dangerously-skip-permissions\r");
            let asked = Ask::of_line(&line, Caller::Manager, false, false);
            assert_eq!(asked.power, Level::Full, "{line:?}");
            assert_eq!(decided(&asked, ready()).0, Verdict::Worktree(Ready { branch: Some("main".into()), changed: Some(0) }), "{line:?}");
        }
    }
}

#[test]
fn the_cells_are_asked_in_one_order_so_that_a_helper_that_says_nothing_new_says_nothing() {
    // A person who starts a wide helper on another Computer with --same-folder says three things at once; the first cell answers.
    let everything = Ask { caller: Caller::Person, power: Level::Full, same_folder: true, other_computer: true };
    assert_eq!(decided(&everything, ready()).0, Verdict::Shares(Why::Person));
    let manager = Ask { caller: Caller::Manager, ..everything };
    assert_eq!(decided(&manager, ready()).0, Verdict::Shares(Why::Asked), "what the Manager asked comes before where the helper runs");
    // A helper that only reads is not told anything about Worktrees, on another Computer or in a Folder with no repository.
    let reader = Ask { other_computer: true, same_folder: false, power: Level::Safe, ..manager };
    assert_eq!(decided(&reader, Repo::No("x is not in a git repository".into())).0, Verdict::Shares(Why::ReadsOnly));
    assert_eq!(Why::ReadsOnly.words(), None);
}

#[test]
fn a_folder_that_cannot_give_a_worktree_is_shared_and_said_or_refused_with_the_reason() {
    let wide = ask(Caller::Manager, Level::Edits);
    let (verdict, looked) = decided(&wide, Repo::No("~/notes is not in a git repository".into()));
    assert_eq!(verdict, Verdict::Shares(Why::NoRepository("~/notes is not in a git repository".into())));
    assert!(looked);
    assert_eq!(decided(&wide, Repo::NoCommit).0, Verdict::Shares(Why::NoCommit));
    match decided(&wide, Repo::Unreadable("git did not answer in 20 s: try again".into())).0 {
        Verdict::Refused(words) => {
            assert!(words.starts_with("refused: "), "{words}: the command ends with the code of a refusal");
            assert!(words.contains("git did not answer in 20 s: try again"), "{words}: the reason is in it");
            assert!(words.contains("was not started"), "{words}");
            assert!(words.contains("--same-folder"), "{words}: and the way to the Folder itself");
            assert!(!words.contains('\n'), "{words}");
        }
        other => panic!("a Folder that git could not be asked about is not shared in silence: {other:?}"),
    }
}

#[test]
fn what_is_said_of_a_shared_folder_is_a_few_plain_words_and_only_where_it_is_news() {
    for quiet in [Why::Person, Why::ReadsOnly, Why::Asked] {
        assert_eq!(quiet.words(), None, "{quiet:?}");
        assert!(Placed::Shares(quiet).lines(7).is_empty());
    }
    for (why, word) in [
        (Why::OtherComputer, "another Computer"),
        (Why::NoRepository("/work/notes is not in a git repository".into()), "/work/notes is not in a git repository"),
        (Why::NoCommit, "no commit is checked out"),
    ] {
        let words = why.words().unwrap_or_else(|| panic!("{why:?} says nothing"));
        assert!(words.starts_with("this worker shares the Folder"), "{words}");
        assert!(!words.contains("repositories") && !words.to_lowercase().contains("machine"), "{words}: not the old words");
        assert!(words.contains(word), "{words} does not say {word}");
        assert!(words.contains("Worktree"), "{words}: in the window's word");
        assert!(!words.contains('\n') && !words.ends_with('.'), "{words}");
        // On the error stream it is one note, and the pane's number is not among the words.
        assert_eq!(Placed::Shares(why.clone()).lines(7), [format!("note: {words}")]);
    }
}

#[test]
fn a_reason_a_page_long_is_cut_to_a_line_at_a_whole_character() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let page = format!("fatal: {}\nhint: and more\n", family.repeat(100));
    let said = refusal(&page);
    assert!(!said.contains('\n'), "{said}");
    assert!(said.contains("..."), "{said}: a cut says it is one");
    let kept = said.split("fatal: ").nth(1).unwrap().split("...").next().unwrap();
    assert!(!kept.is_empty() && kept.chars().count() <= 240);
    assert_eq!(kept, family.repeat(kept.matches(family).count()), "a family of emoji is kept whole or not at all: {kept:?}");
    // Nothing to say is said so, and a reason of several lines is its first line.
    assert!(refusal("").contains("it did not say why"));
    assert!(refusal("\n\n  first\nsecond").contains("first; nothing was made"));
}

// ---- who asked -------------------------------------------------------------------------------------------------------------------------

#[test]
fn an_agent_in_a_pane_or_behind_cursios_tools_is_a_manager_and_anyone_else_is_a_person() {
    let never = |pane: u32| -> bool { panic!("pane {pane} was asked about") };
    assert_eq!(caller_of(true, None, never), Caller::Manager, "the MCP server runs for an agent, in a pane and out of one");
    assert_eq!(caller_of(true, Some(7), never), Caller::Manager, "the mark is enough");
    assert_eq!(caller_of(false, None, never), Caller::Person, "outside a pane nobody is asked");
    assert_eq!(caller_of(false, Some(7), |pane| pane == 7), Caller::Manager);
    assert_eq!(caller_of(false, Some(7), |pane| pane != 7), Caller::Person, "a plain shell's pane is a person's");
}

// ---- the power of a line ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_start_line_may_write_where_its_card_and_its_words_say_so() {
    let level = power::level_by;
    for (line, wanted) in [
        // Mended to the NEW fact (build224): a plain `claude` was `Safe` here. It names no mode, so it begins in `auto` (the adapter 0.101.0), which changes files
        // without asking, and its card says `Edits` (`PowerTable::bare`): such a helper is a writer and gets a Worktree of its own. The one that names a mode that
        // only asks is the reader it was.
        ("claude", Level::Edits),
        ("claude --permission-mode plan", Level::Safe),
        ("claude --dangerously-skip-permissions", Level::Full),
        ("codex --full-auto", Level::Edits),
        ("codex --sandbox workspace-write", Level::Edits),
        ("codex --dangerously-bypass-approvals-and-sandbox", Level::Full),
        ("gemini --yolo", Level::Full),
        // pi has no approval step: a plain start of it asks for nothing in the cap's reading, and may write all the same.
        ("pi", Level::Full),
        ("cursor-agent --force", Level::Full),
        // Mended to the NEW fact (pack_grok_real_look_card_m): Grok's card has the words of its real help now, so a plain start of it is Safe (the floor of its table), as omp's is, and no more a card that says nothing.
        ("grok", Level::Safe),
        ("ls -la", Level::Unknown),
        ("npm run dev", Level::Unknown),
        ("", Level::Unknown),
        ("# claude --dangerously-skip-permissions", Level::Unknown),
        ("cursio acp --approve all -- gemini --experimental-acp", Level::Full),
        ("sh -c 'codex --full-auto'", Level::Edits),
        ("cd src && claude --dangerously-skip-permissions", Level::Full),
        ("FOO=1 claude", Level::Edits),
    ] {
        assert_eq!(level(line), wanted, "{line:?}");
    }
    // The Thread's own start line (what a plain `agent start claude` types) names no mode, so it begins in `auto` and is a writer since build224 (it asked for nothing
    // and was no writer before); a Thread that names a mode that only asks is no writer; a Thread of pi is one.
    let thread = "\"$CURSIO_BIN\" acp --name \"Claude Code (chat)\" -- npx -y @agentclientprotocol/claude-agent-acp";
    assert_eq!(level(thread), Level::Edits);
    assert!(may_write(level(thread)));
    let planning = "\"$CURSIO_BIN\" acp --name \"Claude Code (chat)\" --mode plan -- npx -y @agentclientprotocol/claude-agent-acp";
    assert_eq!(level(planning), Level::Safe);
    assert!(!may_write(level(planning)));
    for (line, writes) in [
        ("claude", true),
        ("claude --permission-mode plan", false),
        ("grok", false),
        ("codex --full-auto", true),
        ("pi", true),
        ("claude --dangerously-skip-permissions", true),
    ] {
        assert_eq!(may_write(level(line)), writes, "{line:?}");
    }
    // The ask of a line carries it.
    let ask = Ask::of_line("codex --full-auto", Caller::Manager, false, false);
    assert_eq!((ask.power, ask.caller), (Level::Edits, Caller::Manager));
}

// ---- the names -------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_helper_is_named_by_what_it_is_called_then_by_its_work_then_by_its_tab_and_agent_then_by_its_agent() {
    let called = |name, task, tab, agent| Called { name, task, tab, agent }.base();
    assert_eq!(called(Some("Fix Login!"), Some("something else"), None, Some("claude")), "fix-login");
    assert_eq!(called(None, Some("Review the parser module and write its tests"), None, Some("claude")), "review-the-parser-module-and");
    assert_eq!(called(None, None, Some("Refactor"), Some("claude")), "refactor-claude");
    assert_eq!(called(None, None, None, Some("codex")), "codex");
    assert_eq!(called(None, None, None, None), UNNAMED);
    // What has no letter in it names nothing, and the next one does.
    assert_eq!(called(Some("!!! ???"), Some("  "), None, Some("pi")), "pi");
    assert_eq!(called(Some("---"), Some("write the docs"), None, None), "write-the-docs");
    assert_eq!(called(Some(""), None, Some("..."), None), UNNAMED);
}

#[test]
fn whatever_a_helper_is_called_its_name_is_one_that_the_backend_takes_and_fits_with_a_number() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let long = "\u{e9}".repeat(5000);
    let combining = "e\u{301}".repeat(400);
    let slashes = "../../etc/passwd; rm -rf ~";
    let bidi = "\u{202e}fdp.exe";
    let nul = "a\0b";
    for hostile in [long.as_str(), combining.as_str(), slashes, bidi, nul, family, "x.lock", ".hidden", "-rf", "a b\tc\nd"] {
        for called in [
            Called { name: Some(hostile), ..Called::default() },
            Called { task: Some(hostile), ..Called::default() },
            Called { tab: Some(hostile), agent: Some(hostile), ..Called::default() },
        ] {
            let name = called.base();
            assert_eq!(worktree::tidy_name(&name).as_deref(), Ok(name.as_str()), "{hostile:.20?} made {name:?}");
            let taken = [name.clone()];
            let next = worktree::unique_name(&name, |candidate| taken.iter().any(|known| known == candidate));
            assert_ne!(next, name);
            assert_eq!(worktree::tidy_name(&next).as_deref(), Ok(next.as_str()), "{next:?}");
            // The branch is `cursio/` and the name, and git takes it.
            assert!(next.chars().count() <= 64, "{next:?}");
        }
    }
    // A name of the longest length that is taken keeps its number: the base is cut, at a whole character, and not the number.
    let longest = "\u{4fee}".repeat(64);
    let name = Called { name: Some(&longest), ..Called::default() }.base();
    assert_eq!(name.chars().count(), 64);
    let next = worktree::unique_name(&name, |candidate| candidate == name);
    assert!(next.ends_with("-2") && next.chars().count() <= 64, "{next:?}");
    let third = worktree::unique_name(&name, |candidate| candidate == name || candidate == next);
    assert!(third.ends_with("-3"), "{third:?}");
}

#[test]
fn the_agent_a_line_names_is_said_as_its_card_does_and_a_line_with_no_word_names_none() {
    let thread = "\"$CURSIO_BIN\" acp --name \"Claude Code (chat)\" -- npx -y @agentclientprotocol/claude-agent-acp";
    for (line, word) in [
        ("claude --model opus", Some("claude")),
        (thread, Some("claude")),
        ("cursor-agent --force", Some("cursor")),
        ("/usr/local/bin/codex --full-auto", Some("codex")),
        ("sh -c 'pi'", Some("pi")),
        ("FOO=1 aider --yes", Some("aider")),
        ("/opt/tools/aider", Some("aider")),
        ("", None),
        ("claude \"unclosed", None),
    ] {
        assert_eq!(agent_word(line).as_deref(), word, "{line:?}");
    }
}

// ---- what git says of a Folder ---------------------------------------------------------------------------------------------------------

/// A folder of its own for a test, empty, and as git will spell it.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-helper-worktree-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    crate::os_fs::canonical(&dir).unwrap()
}

/// A git of the test's own: no setting of the person's is read or touched.
fn git(dir: &Path, args: &[&str]) -> String {
    let said = Command::new(crate::disk::git().expect("git"))
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap();
    assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// `app` in a folder of its own: a repository with one commit (no templates, so no hooks folder to be refused in a sandbox).
fn repository(name: &str) -> (PathBuf, PathBuf) {
    let dir = folder(name);
    let top = dir.join("app");
    fs::create_dir_all(top.join("web")).unwrap();
    fs::write(top.join("web/file.txt"), "hello").unwrap();
    fs::write(top.join("README"), "one\n").unwrap();
    git(&dir, &["init", "-q", "--template=", "app"]);
    git(&top, &["add", "."]);
    git(&top, &["commit", "-q", "-m", "first"]);
    (dir, crate::os_fs::canonical(&top).unwrap())
}

#[test]
fn a_repository_with_a_commit_is_ready_and_says_its_branch_and_that_nothing_is_changed() {
    let (dir, top) = repository("ready");
    let looked = look_repo(&top);
    assert_eq!(looked.repo, Repo::Ready(Ready { branch: Some("main".into()), changed: Some(0) }));
    assert_eq!(looked.project.as_ref().map(|project| project.top.clone()), Some(top.clone()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_dirty_folder_says_how_many_files_the_worktree_will_not_have() {
    let (dir, top) = repository("dirty");
    fs::write(top.join("README"), "two\n").unwrap();
    fs::write(top.join("new.txt"), "new\n").unwrap();
    fs::write(top.join("web/other.txt"), "x\n").unwrap();
    git(&top, &["add", "web/other.txt"]);
    // A modified file, a new one and a staged one.
    assert_eq!(look_repo(&top).repo, Repo::Ready(Ready { branch: Some("main".into()), changed: Some(3) }));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_detached_head_is_ready_with_no_branch_and_a_repository_with_nothing_committed_is_not() {
    let (dir, top) = repository("detached");
    git(&top, &["checkout", "-q", "--detach"]);
    assert_eq!(look_repo(&top).repo, Repo::Ready(Ready { branch: None, changed: Some(0) }));

    // `git init` and nothing more: a Worktree starts from a commit and there is none.
    let empty = dir.join("empty");
    fs::create_dir_all(&empty).unwrap();
    git(&dir, &["init", "-q", "--template=", "empty"]);
    let looked = look_repo(&crate::os_fs::canonical(&empty).unwrap());
    assert_eq!(looked.repo, Repo::NoCommit);
    assert!(looked.project.is_some(), "it is a project, with nothing committed");

    // A branch that was begun (`--orphan`) while another has commits: no commit is checked out, and the answer is the same.
    let (dir2, top2) = repository("orphan");
    git(&top2, &["checkout", "-q", "--orphan", "fresh"]);
    assert_eq!(look_repo(&top2).repo, Repo::NoCommit);
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&dir2);
}

#[test]
fn a_folder_that_is_no_repository_or_is_a_bare_one_or_is_not_there_is_no_repository_in_words() {
    let dir = folder("none");
    let plain = dir.join("notes");
    fs::create_dir_all(&plain).unwrap();
    match look_repo(&plain).repo {
        Repo::No(why) => assert!(why.contains("is not in a git repository"), "{why}"),
        other => panic!("{other:?}"),
    }
    git(&dir, &["init", "-q", "--bare", "--template=", "store.git"]);
    match look_repo(&dir.join("store.git")).repo {
        Repo::No(why) => assert!(why.contains("bare git repository"), "{why}"),
        other => panic!("a bare repository has no files of its own: {other:?}"),
    }
    match look_repo(&dir.join("not-here")).repo {
        Repo::No(why) => assert!(why.contains("not-here is not a folder"), "{why}"),
        other => panic!("{other:?}"),
    }
    // A file is no folder either.
    fs::write(dir.join("file"), "x").unwrap();
    assert!(matches!(look_repo(&dir.join("file")).repo, Repo::No(_)));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_in_no_repository_shares_the_folder_and_does_not_refuse_the_helper_in_the_words_of_any_language() {
    use crate::i18n::{Lang, forced};
    let dir = folder("none-words");
    let plain = dir.join("notes");
    fs::create_dir_all(&plain).unwrap();
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = forced::speak(lang);
        let verdict = decide(&ask(Caller::Manager, Level::Edits), || look_repo(&plain).repo);
        assert!(matches!(verdict, Verdict::Shares(Why::NoRepository(_))), "{lang:?}: git said it is no repository, which is not that git could not be asked: {verdict:?}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_name_that_is_found_taken_is_tried_again_in_the_words_of_any_language() {
    use crate::i18n::{Lang, forced};
    let (dir, top) = repository("taken-words");
    let project = crate::worktree::look(&top).unwrap();
    let options = crate::worktree::Options::default();
    // The folder of the next task is there already, and a branch of the name of another is.
    let beside = crate::worktree::plan(&project, "beside", None, &options).unwrap();
    fs::create_dir_all(&beside.path).unwrap();
    git(&top, &["branch", "cursio/other"]);
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = forced::speak(lang);
        for name in ["beside", "other"] {
            let why = crate::worktree::plan(&project, name, None, &options).unwrap_err();
            assert!(mends_by_trying_again(&why), "{lang:?} {name}: {why}");
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_that_is_a_worktree_of_another_checkout_is_ready_and_its_project_is_the_one_it_belongs_to() {
    let (dir, top) = repository("linked");
    let linked = dir.join("app-worktrees").join("task-one");
    fs::create_dir_all(linked.parent().unwrap()).unwrap();
    git(&top, &["worktree", "add", "-q", "-b", "cursio/task-one", linked.to_str().unwrap()]);
    let linked = crate::os_fs::canonical(&linked).unwrap();
    let looked = look_repo(&linked);
    assert_eq!(looked.repo, Repo::Ready(Ready { branch: Some("cursio/task-one".into()), changed: Some(0) }));
    let project = looked.project.expect("a project");
    assert_eq!(project.top, linked, "the checkout it is in");
    assert_eq!(project.main, top, "and the project it belongs to, which the new Worktree is put beside");
    // A subfolder of the project is the project, and the Worktree is made of all of it.
    let sub = look_repo(&top.join("web"));
    assert_eq!(sub.project.map(|project| project.top), Some(top.clone()));
    assert!(matches!(sub.repo, Repo::Ready(_)));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_whose_changes_git_cannot_count_is_ready_and_claims_nothing_about_them() {
    let (dir, top) = repository("index");
    // An index that is not one: `status` fails and the Worktree can be made all the same, from the last commit.
    fs::write(top.join(".git/index"), "not an index").unwrap();
    assert_eq!(look_repo(&top).repo, Repo::Ready(Ready { branch: Some("main".into()), changed: None }));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_name_that_a_branch_or_a_folder_has_already_is_not_taken_again() {
    let (dir, top) = repository("taken");
    let project = worktree::look(&top).unwrap();
    let called = Called { name: Some("Review"), ..Called::default() };
    assert_eq!(name_in(&project, None, &called), "review", "a free name is kept");
    // A branch of the name is there (a Task's, or a person's own after `cursio/`), though its folder is gone.
    git(&top, &["branch", "cursio/review"]);
    assert!(is_taken(&project, None, "review"));
    assert_eq!(name_in(&project, None, &called), "review-2");
    // A folder of the name is where the Worktree would go, with no branch.
    let places = dir.join("app-worktrees");
    fs::create_dir_all(places.join("review-2")).unwrap();
    assert!(is_taken(&project, None, "review-2") && !is_taken(&project, None, "review-3"));
    assert_eq!(name_in(&project, None, &called), "review-3");
    // A file or a link of the name is in the way as much as a folder is (a link that points nowhere too: a link is made where it may be, and a file where it may not).
    if cfg!(windows) {
        fs::write(places.join("review-3"), "in the way").unwrap();
    } else {
        crate::os_fs::symlink("/nonexistent-target", places.join("review-3")).unwrap();
    }
    assert_eq!(name_in(&project, None, &called), "review-4");
    // The config's own folder for the Worktrees is where the folder is looked for.
    let elsewhere = dir.join("elsewhere");
    fs::create_dir_all(elsewhere.join("app").join("review-5")).unwrap();
    assert!(is_taken(&project, Some(&elsewhere), "review-5") && !is_taken(&project, None, "review-5"));
    // Another repository's branch of that name is another's: a name is taken in this one only.
    let (dir2, top2) = repository("taken-else");
    let other = worktree::look(&top2).unwrap();
    assert!(!is_taken(&other, None, "review"));
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&dir2);
}
