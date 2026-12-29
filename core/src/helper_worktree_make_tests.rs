//! Making a helper's Worktree and placing a helper (`helper_worktree.rs`): the Worktree is a Task's (the backend's own, so it is archived as one),
//! a helper that is refused leaves nothing behind, and two helpers that choose one name at once get two. Throwaway repositories, with a git of the
//! test's own and no templates (so no hooks folder for a sandbox to refuse).

use super::*;
use std::cell::{Cell, RefCell};
use std::fs;
use std::process::Command;

/// A folder of its own for a test, empty, and as git will spell it.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-helper-make-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    crate::os_fs::canonical(&dir).unwrap()
}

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

/// `app` with one commit, a `web` folder, an ignored `build` folder and an `.env` that git does not have.
fn repository(name: &str) -> (PathBuf, PathBuf) {
    let dir = folder(name);
    let top = dir.join("app");
    fs::create_dir_all(top.join("web")).unwrap();
    fs::create_dir_all(top.join("build")).unwrap();
    fs::write(top.join("web/file.txt"), "hello").unwrap();
    fs::write(top.join("README"), "one\n").unwrap();
    fs::write(top.join(".gitignore"), ".env\nbuild/\n").unwrap();
    git(&dir, &["init", "-q", "--template=", "app"]);
    git(&top, &["add", "."]);
    git(&top, &["commit", "-q", "-m", "first"]);
    fs::write(top.join(".env"), "TOKEN=secret\n").unwrap();
    (dir, crate::os_fs::canonical(&top).unwrap())
}

fn plain() -> Config {
    Config { worktree_cow: false, ..Config::default() }
}

/// `look` again until `counted` says that the look has what it was made for, or `for_how_long` is out: the last look, and how many were made.
fn looked_until<T>(for_how_long: Duration, mut look: impl FnMut() -> T, counted: impl Fn(&T) -> bool) -> (T, usize) {
    let until = std::time::Instant::now() + for_how_long;
    let mut looks = 0;
    loop {
        looks += 1;
        let looked = look();
        if counted(&looked) || std::time::Instant::now() >= until {
            return (looked, looks);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// A look at the Folder as the app takes it, made again while git was too late with the count of the files with changes. The app waits
/// `COUNT_PATIENCE` for that count and says none where git did not answer in the time (`Ready::changed` is none): on a laptop that is busy with
/// other tests a start of git takes a second or more, and a look that is made then has no count, and so not the note that these tests ask for.
/// What they check is what the app says of the count that git gives, not how soon git gives it; so a look without a count is made again (a look
/// changes nothing) until it has one or the time is out.
fn ready(top: &Path) -> (Project, Ready) {
    let ((project, ready), looks) = looked_until(
        crate::testkit::slack_for(Duration::from_secs(60)),
        || {
            let looked = look_repo(top);
            let Repo::Ready(ready) = looked.repo else { panic!("{:?}", looked.repo) };
            (looked.project.unwrap(), ready)
        },
        |(_, ready)| ready.changed.is_some(),
    );
    if looks > 1 {
        println!("NOTE: git was late with the count of the files with changes, and the look was made {looks} times");
    }
    (project, ready)
}

fn branches(top: &Path) -> Vec<String> {
    git(top, &["for-each-ref", "--format=%(refname:short)", "refs/heads/cursio"]).lines().map(str::to_string).collect()
}

#[test]
fn a_helper_s_worktree_is_a_task_s_beside_the_project_on_a_branch_of_its_own_with_the_files_it_needs() {
    let (dir, top) = repository("made");
    let (project, ready) = ready(&top);
    let called = Called { name: Some("Fix Login"), agent: Some("codex"), ..Called::default() };
    let made = make(&project, &ready, &top, &called, &plain()).unwrap();
    assert_eq!(made.name, "fix-login");
    assert_eq!(made.branch, "cursio/fix-login");
    assert_eq!(made.path, crate::os_fs::canonical(dir.join("app-worktrees").join("fix-login")).unwrap());
    assert_eq!(made.cwd, made.path, "started at the top where the Folder was the top");
    assert!(made.path.join("README").is_file() && made.path.join(".git").exists());
    assert_eq!(fs::read_to_string(made.path.join(".env")).unwrap(), "TOKEN=secret\n", "what the project needs to run is carried over");
    assert_eq!(made.copied, [".env"]);
    assert!(made.from.starts_with("main at ") && made.commit.len() == 9, "{}", made.from);
    assert_eq!(made.left_behind, Some(0));
    assert_eq!(branches(&top), ["cursio/fix-login"]);
    // It is a Task of the backend: the window and `cursio worktree` list it and archive it.
    let here = worktree::made_in(&made.path).expect("a Task");
    assert_eq!((here.name.as_str(), here.branch.as_deref()), ("fix-login", Some("cursio/fix-login")));
    let listed = worktree::list(&top).unwrap();
    assert!(listed.iter().any(|entry| entry.path == made.path && entry.origin == worktree::Origin::Task), "{listed:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_helper_s_worktree_keeps_the_whole_name_of_the_commit_it_began_at_and_the_answer_only_the_start_of_it() {
    let (dir, top) = repository("base");
    let (project, ready) = ready(&top);
    let made = make(&project, &ready, &top, &Called::default(), &plain()).unwrap();
    let head = git(&top, &["rev-parse", "HEAD"]);
    assert_eq!(made.base, head, "what a task reads its Worktree against is the name that git gave, whole");
    assert!(matches!(made.base.len(), 40 | 64) && made.base.bytes().all(|byte| byte.is_ascii_hexdigit()), "{}", made.base);
    assert_eq!(made.commit, made.base[..9], "the answer and `--json` say the start of it, as they always did");
    assert!(made.from.ends_with(&made.commit), "{}", made.from);
    // The project goes on: its branch moves and the name that was kept does not, and it is still where the Worktree began.
    fs::write(top.join("README"), "two\n").unwrap();
    git(&top, &["commit", "-q", "-a", "-m", "second"]);
    assert_ne!(git(&top, &["rev-parse", "HEAD"]), made.base);
    assert_eq!(git(&made.path, &["rev-parse", "HEAD"]), made.base);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_helper_that_starts_in_a_subfolder_starts_in_the_same_place_of_its_worktree_or_at_its_top_when_git_has_no_such_place() {
    let (dir, top) = repository("sub");
    let (project, ready) = ready(&top);
    let made = make(&project, &ready, &top.join("web"), &Called::default(), &plain()).unwrap();
    assert_eq!(made.name, "helper");
    assert_eq!(made.cwd, made.path.join("web"));
    assert!(made.notes.is_empty(), "{:?}", made.notes);
    // An ignored folder is not in the Worktree: the helper starts at its top, and the answer says so.
    let made = make(&project, &ready, &top.join("build"), &Called::default(), &plain()).unwrap();
    assert_eq!(made.name, "helper-2");
    assert_eq!(made.cwd, made.path);
    assert!(made.notes.iter().any(|note| note.contains("build is not in the Worktree")), "{:?}", made.notes);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_worktree_goes_where_the_config_says_and_the_setup_the_project_has_is_not_run() {
    let (dir, top) = repository("config");
    fs::create_dir_all(top.join(".cursio")).unwrap();
    fs::write(top.join(".cursio/worktree.toml"), "setup = \"touch ran-setup\"\n").unwrap();
    let (project, ready) = ready(&top);
    let places = dir.join("places");
    let config = Config { worktree_dir: Some(places.to_string_lossy().into_owned()), ..plain() };
    let made = make(&project, &ready, &top, &Called { name: Some("two"), ..Called::default() }, &config).unwrap();
    assert_eq!(made.path, crate::os_fs::canonical(places.join("app").join("two")).unwrap());
    assert!(!made.path.join("ran-setup").exists(), "the repository's own command is run by a person's yes, never by a helper's start");
    assert!(made.notes.iter().any(|note| note.contains("setup command was not run")), "{:?}", made.notes);
    // A setting that is no whole path is the config's fault and makes nothing.
    let bad = Config { worktree_dir: Some("relative/places".into()), ..plain() };
    let said = make(&project, &ready, &top, &Called::default(), &bad).unwrap_err();
    assert!(said.contains("whole path"), "{said}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn helpers_that_choose_one_name_at_once_each_get_a_worktree_of_their_own() {
    let (dir, top) = repository("race");
    let (project, ready) = ready(&top);
    let called = Called { name: Some("review"), ..Called::default() };
    let made: Vec<Result<Made, String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..3).map(|_| scope.spawn(|| make(&project, &ready, &top, &called, &plain()))).collect();
        handles.into_iter().map(|handle| handle.join().unwrap()).collect()
    });
    let made: Vec<Made> = made.into_iter().map(|one| one.unwrap_or_else(|why| panic!("a start was lost to its own name: {why}"))).collect();
    let mut names: Vec<&str> = made.iter().map(|one| one.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 3, "{names:?}");
    assert!(made.iter().all(|one| one.path.is_dir() && one.name.starts_with("review")));
    assert_eq!(branches(&top).len(), 3);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_helper_whose_worktree_cannot_be_made_is_refused_with_the_reason_and_nothing_is_left() {
    let (dir, top) = repository("nomake");
    let (project, ready) = ready(&top);
    // A folder for the Worktrees that cannot be made (`/dev/null` is no folder, nor is a file on Windows): the disk says so in its words, and git is not begun, so that
    // a branch of the new name is not left behind.
    let no_folder = if cfg!(windows) {
        let file = dir.join("no-folder");
        fs::write(&file, "a file, not a folder").unwrap();
        file.join("places").to_string_lossy().into_owned()
    } else {
        "/dev/null/places".to_string()
    };
    let config = Config { worktree_dir: Some(no_folder), ..plain() };
    let said = make(&project, &ready, &top, &Called::default(), &config).unwrap_err();
    assert!(said.contains("cannot be made: "), "{said}");
    if cfg!(unix) {
        assert!(said.contains("cannot be made: part of the path is not a folder"), "{said}");
    }
    assert!(!said.contains("os error"), "{said}");
    assert!(branches(&top).is_empty(), "no branch is left: {:?}", branches(&top));
    // Placed, it is a refusal that begins `refused:` (exit 5), with the reason in it and no start in the shared Folder.
    let placer = Placer::new(&config, Caller::Manager, false, false, &top.to_string_lossy(), |_| Ok(()));
    let said = placer.place("codex --full-auto", &Called::default()).unwrap_err();
    assert!(said.starts_with("refused: no Worktree could be made for this worker, so it was not started: "), "{said}");
    assert!(said.contains("cannot be made: "), "{said}");
    assert!(branches(&top).is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_worktree_that_was_made_for_a_helper_that_did_not_start_is_taken_away_and_one_with_work_in_it_stays_and_says_so() {
    let (dir, top) = repository("away");
    let (project, ready) = ready(&top);
    let made = make(&project, &ready, &top, &Called { name: Some("gone"), ..Called::default() }, &plain()).unwrap();
    assert!(made.path.is_dir());
    assert_eq!(put_away(&made), None);
    assert!(!made.path.exists(), "the folder is gone");
    assert!(branches(&top).is_empty(), "and its branch, which had nothing: {:?}", branches(&top));
    // Work in it is never lost: it stays, with the words that say where.
    let kept = make(&project, &ready, &top, &Called { name: Some("kept"), ..Called::default() }, &plain()).unwrap();
    fs::write(kept.path.join("work.txt"), "something that was written\n").unwrap();
    let said = put_away(&kept).expect("it stays");
    assert!(said.contains("the Worktree kept that was made for it is still there"), "{said}");
    assert!(kept.path.join("work.txt").is_file());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_manager_s_helper_is_placed_in_a_worktree_only_after_the_caps_and_the_power_have_looked() {
    let (dir, top) = repository("placer");
    let config = plain();
    let looks = RefCell::new(Vec::new());
    let placer = Placer::new(&config, Caller::Manager, false, false, &top.to_string_lossy(), |line| {
        looks.borrow_mut().push(line.to_string());
        Ok(())
    });
    // A helper that only reads is not looked at by anyone and gets no Worktree. (Mended to the NEW fact, build224: a plain `claude` was that helper; it begins in
    // `auto` now and is a writer, so the one that reads is the one that names `plan`.)
    let placed = placer.place("claude --permission-mode plan", &Called::default()).unwrap();
    assert_eq!(placed, Placed::Shares(Why::ReadsOnly));
    assert!(looks.borrow().is_empty(), "nothing was asked for a start that moves nothing");
    // One that may write is asked first, and then it is made.
    let placed = placer.place("codex --full-auto", &Called { name: Some("builder"), ..Called::default() }).unwrap();
    assert_eq!(*looks.borrow(), ["codex --full-auto"]);
    let Placed::Own(made) = &placed else { panic!("{placed:?}") };
    assert_eq!(placed.start_in(), Some(made.cwd.as_path()));
    assert!(made.path.is_dir());

    // A refusal of the look is a refusal of the start: nothing is made, not a folder and not a branch.
    let before = branches(&top);
    let refusing = Placer::new(&config, Caller::Manager, false, false, &top.to_string_lossy(), |_| Err("refused: a worker does not get more power than its Manager".into()));
    let said = refusing.place("claude --dangerously-skip-permissions", &Called { name: Some("wide"), ..Called::default() }).unwrap_err();
    assert!(said.starts_with("refused: a worker does not get more power"), "{said}");
    assert_eq!(branches(&top), before);
    assert!(!dir.join("app-worktrees").join("wide").exists());

    // The Folder is looked at once for all the helpers of one command.
    let counted = Cell::new(0);
    let several = Placer::new(&config, Caller::Manager, false, false, &top.to_string_lossy(), |_| {
        counted.set(counted.get() + 1);
        Ok(())
    });
    for name in ["a", "b", "c"] {
        let Placed::Own(one) = several.place("pi", &Called { name: Some(name), ..Called::default() }).unwrap() else { panic!("pi writes with no word") };
        assert_eq!(one.name, name);
    }
    assert_eq!(counted.get(), 3);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_command_that_starts_several_helpers_judges_every_one_before_it_makes_any() {
    let (dir, top) = repository("judge");
    let config = plain();
    let placer = Placer::new(&config, Caller::Manager, false, false, &top.to_string_lossy(), |line| {
        if line.contains("wide") { Err("refused: a worker does not get more power than its Manager".to_string()) } else { Ok(()) }
    });
    let before = branches(&top);
    let first = placer.judge("codex --full-auto").unwrap();
    assert!(matches!(first, Decided::Worktree(_)), "{first:?}");
    let second = placer.judge("claude --dangerously-skip-permissions wide").unwrap_err();
    assert!(second.starts_with("refused: "), "{second}");
    // (Mended to the NEW fact, build224: the helper that only reads names `plan`; a plain `claude` begins in `auto` and gets a Worktree of its own.)
    let reads = placer.judge("claude --permission-mode plan").unwrap();
    assert!(matches!(reads, Decided::Shares(Why::ReadsOnly)), "{reads:?}");
    // Judging touches nothing: not a branch, not the folder that Worktrees go to.
    assert_eq!(branches(&top), before);
    assert!(!dir.join("app-worktrees").exists());
    // What was judged is made as it was judged, and a helper that shares has no name of a Worktree's.
    let made = placer.make(first, &Called { name: Some("one"), ..Called::default() }).unwrap();
    assert_eq!(made.name(), Some("one"));
    assert_eq!(branches(&top), ["cursio/one"]);
    let shares = placer.make(reads, &Called::default()).unwrap();
    assert_eq!(shares.name(), None);
    assert_eq!(shares.start_in(), None);
    // The pane is called what the Manager called it, else its Worktree (the Manager's bar and the Board say that name), else as it was.
    assert_eq!(made.named(Some("lead".to_string())).as_deref(), Some("lead"));
    assert_eq!(made.named(None).as_deref(), Some("one"));
    assert_eq!(shares.named(None), None);
    assert_eq!(shares.named(Some("lead".to_string())).as_deref(), Some("lead"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_helper_shares_the_folder_where_nothing_can_be_made_and_a_person_or_a_flag_moves_nothing() {
    let dir = folder("shares");
    let notes = dir.join("notes");
    fs::create_dir_all(&notes).unwrap();
    let config = plain();
    let never = |line: &str| -> Result<(), String> { panic!("{line} was looked at") };
    let place = |caller, same_folder, other, folder: &Path, line: &str| Placer::new(&config, caller, same_folder, other, &folder.to_string_lossy(), never).place(line, &Called::default());
    let words = |placed: Result<Placed, String>| match placed {
        Ok(Placed::Shares(why)) => why,
        other => panic!("{other:?}"),
    };
    assert!(matches!(words(place(Caller::Manager, false, false, &notes, "codex --full-auto")), Why::NoRepository(reason) if reason.contains("is not in a git repository")));
    assert_eq!(words(place(Caller::Person, false, false, &notes, "codex --full-auto")), Why::Person);
    assert_eq!(words(place(Caller::Manager, true, false, &notes, "codex --full-auto")), Why::Asked);
    assert_eq!(words(place(Caller::Manager, false, true, &notes, "codex --full-auto")), Why::OtherComputer);
    assert_eq!(words(place(Caller::Manager, false, false, &notes, "ls")), Why::ReadsOnly);
    // A repository with nothing committed shares and says so.
    let empty = dir.join("empty");
    fs::create_dir_all(&empty).unwrap();
    git(&dir, &["init", "-q", "--template=", "empty"]);
    assert_eq!(words(place(Caller::Manager, false, false, &empty, "pi")), Why::NoCommit);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_answer_says_where_the_helper_works_in_words_and_for_a_program() {
    let (dir, top) = repository("answer");
    fs::write(top.join("README"), "two\n").unwrap();
    fs::write(top.join("new.txt"), "x\n").unwrap();
    let (project, ready) = ready(&top);
    let made = make(&project, &ready, &top, &Called { name: Some("answer"), ..Called::default() }, &plain()).unwrap();
    let placed = Placed::Own(made.clone());
    let lines = placed.lines(7);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(
        lines[0],
        format!("note: pane 7 works in a Worktree of its own, answer (branch cursio/answer, from {}): {}", made.from, made.path.display())
    );
    assert_eq!(lines[1], "note: 2 files with changes that are not committed stay in this Folder: a Worktree starts from the last commit");
    let one = Made { left_behind: Some(1), ..made.clone() };
    assert_eq!(one.words(7)[1], "1 file with changes that is not committed stays in this Folder: a Worktree starts from the last commit");
    let none = Made { left_behind: Some(0), ..made.clone() };
    assert_eq!(none.words(7).len(), 1, "nothing is said of changes that are not there");
    let unknown = Made { left_behind: None, ..made.clone() };
    assert_eq!(unknown.words(7).len(), 1, "nor of changes that git did not count");
    // A program reads the same as an object.
    let object = placed.json(7, &top.to_string_lossy());
    assert_eq!(object["pane"], 7);
    assert_eq!(object["shares_folder"], false);
    assert_eq!(object["worktree"]["name"], "answer");
    assert_eq!(object["worktree"]["branch"], "cursio/answer");
    assert_eq!(object["worktree"]["path"], made.path.to_string_lossy().as_ref());
    assert_eq!(object["worktree"]["left_behind"], 2);
    assert_eq!(object["folder"], made.cwd.to_string_lossy().as_ref());
    // A helper that shares says why, as a word and in words.
    let shared = Placed::Shares(Why::NoCommit).json(9, "/work/new");
    assert_eq!((shared["pane"].clone(), shared["shares_folder"].clone(), shared["worktree"].clone()), (9.into(), true.into(), Value::Null));
    assert_eq!(shared["why"], "no_commit");
    assert_eq!(shared["folder"], "/work/new");
    assert_eq!(shared["notes"].as_array().map(Vec::len), Some(1));
    let quiet = Placed::Shares(Why::ReadsOnly).json(9, "/work/new");
    assert_eq!((quiet["why"].clone(), quiet["notes"].clone()), ("reads_only".into(), Value::Array(Vec::new())));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_detached_folder_is_made_from_the_commit_and_says_so_and_the_words_are_the_windows() {
    let (dir, top) = repository("detached-made");
    git(&top, &["checkout", "-q", "--detach"]);
    let (project, ready) = ready(&top);
    assert_eq!(ready.branch, None);
    let made = make(&project, &ready, &top, &Called { agent: Some("pi"), ..Called::default() }, &plain()).unwrap();
    assert_eq!(made.name, "pi");
    assert!(made.from.starts_with("the checked-out commit "), "{}", made.from);
    for said in made.words(3) {
        let lower = said.to_lowercase();
        assert!(!lower.contains("copy") || lower.contains("copied"), "{said}");
        assert!(!lower.contains("workspace") && !lower.contains("machine") && !lower.contains("chat"), "{said}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_look_without_its_count_is_made_again_and_the_look_that_has_one_is_the_one_that_is_given() {
    let mut counts = vec![None, None, Some(2)].into_iter();
    let (count, looks) = looked_until(Duration::from_secs(30), || counts.next().expect("no look is made after the one that had its count"), Option::is_some);
    assert_eq!((count, looks), (Some(2), 3));
}

#[test]
fn a_look_that_has_its_count_is_made_once() {
    let mut made = 0;
    let (count, looks) = looked_until(
        Duration::from_secs(30),
        || {
            made += 1;
            Some(0_usize)
        },
        Option::is_some,
    );
    assert_eq!((count, looks, made), (Some(0), 1, 1));
}

#[test]
fn a_git_that_never_counts_is_waited_for_until_the_time_is_out_and_then_the_look_without_a_count_is_what_is_given() {
    let began = std::time::Instant::now();
    let (count, looks) = looked_until(Duration::from_millis(150), || None::<usize>, Option::is_some);
    assert_eq!(count, None);
    assert!(looks >= 2, "looked {looks} times");
    assert!(began.elapsed() >= Duration::from_millis(150), "ended after {:?}", began.elapsed());
}

/// What `worktree::plan` says of a name that is taken is told in the language of the window, and the start goes round again on it in every language: a name found taken at the last
/// moment is the case that `helpers_that_choose_one_name_at_once_each_get_a_worktree_of_their_own` runs, and a helper of a Russian window was lost to it.
#[test]
fn a_name_found_taken_is_tried_again_whatever_language_the_refusal_is_told_in() {
    use crate::i18n::{self, Lang};
    let (dir, top) = repository("taken-words");
    let (project, _) = ready(&top);
    let options = worktree::Options { branch: None, dir: None, cow: Some(false), prefix: None };
    let folder = worktree::plan(&project, "twice", None, &options).unwrap().path;
    fs::create_dir_all(&folder).unwrap();
    git(&top, &["branch", "cursio/other"]);
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = i18n::forced::speak(lang);
        let by_folder = worktree::plan(&project, "twice", None, &options).unwrap_err();
        let by_branch = worktree::plan(&project, "other", None, &options).unwrap_err();
        assert_ne!(by_folder, by_branch, "{lang:?}: two refusals");
        for said in [&by_folder, &by_branch] {
            assert!(mends_by_trying_again(said), "{lang:?}: {said}");
        }
        let elsewhere = worktree::plan(&project, "fresh", Some("no-such-branch"), &options).unwrap_err();
        assert!(!mends_by_trying_again(&elsewhere), "{lang:?}: a refusal of another kind is not mended by a new name: {elsewhere}");
    }
    let _ = fs::remove_dir_all(&dir);
}

/// A folder that is in no repository is no refusal of git's, whatever language `worktree::look` says so in: the helper shares the folder it was started in, as it does in English.
#[test]
fn a_folder_in_no_repository_is_told_so_whatever_language_it_is_said_in() {
    use crate::i18n::{self, Lang};
    let dir = folder("no-repository");
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = i18n::forced::speak(lang);
        let looked = look_repo(&dir);
        assert!(matches!(looked.repo, Repo::No(_)), "{lang:?}: {:?}", looked.repo);
    }
    let _ = fs::remove_dir_all(&dir);
}