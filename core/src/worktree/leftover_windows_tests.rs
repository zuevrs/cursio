//! The Worktree that git made, found again at its folder on Windows (`halt::stand`, `halt::resume`). Git prints a folder as it was typed to it, with `/` between the names and a capital drive letter
//! (`C:/Тест проект с пробелом-worktrees/fix`), and a plan writes the same folder with `\`, in the case of the name that was chosen: the two are one place by the disk where the folder is there, and
//! by their words where it is gone (`halt::same_place`), and a folder beside it that begins with the same letters is another place. A Worktree that nobody has marked is what a hook that fails leaves,
//! and what a mark leaves that cannot be written because a program holds its place (a file that another program keeps open is not renamed over on Windows). The second needs no hook, and no hook is
//! run here: real git, in folders of the test's own with an empty folder for hooks. A test that finds no git says SKIPPED.

use super::halt::{make_files_leaving, resume, same_place, stand, Stand};
use super::*;
use crate::os_fs::rename_refusals as refusals;
use crate::testkit::odd::{self, Odd, PROJECT};

/// What git said to `args` run in `dir`, as a person's own git says it (`odd::git`: an identity, no hooks, none of the settings of whoever runs the tests); none where there is no git.
fn git_ok(dir: &Path, args: &[&str]) -> Option<String> {
    let said = odd::git(dir, args)?;
    assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
    Some(String::from_utf8_lossy(&said.stdout).trim().to_string())
}

/// The project that a Russian reader opens, a repository of one commit on `main`, by the name that a project goes by (`canonical`). What Cursio asks of git (`create`) reads the settings of the
/// repository, so its folder for hooks is an empty one: no hook is found. None where there is no git.
fn repository(odd: &Odd) -> Option<PathBuf> {
    let dir = odd.project();
    if git_ok(&dir, &["init", "-q", "-b", "main"]).is_none() {
        println!("SKIPPED: there is no git here");
        return None;
    }
    odd.file(&dir, "файл с пробелом.txt", "one\n");
    git_ok(&dir, &["add", "-A"])?;
    git_ok(&dir, &["commit", "-q", "-m", "first"])?;
    let hooks = odd.path().join("no hooks");
    fs::create_dir_all(&hooks).unwrap();
    git_ok(&dir, &["config", "core.hooksPath", &hooks.to_string_lossy().replace('\\', "/")])?;
    crate::os_fs::canonical(&dir).ok()
}

/// The folder that the tasks of the project at `dir` are made in.
fn holder_of(dir: &Path) -> PathBuf {
    dir.parent().unwrap().join(format!("{PROJECT}-worktrees"))
}

/// The branches that begin with `cursio/`, by their short names.
fn branches(dir: &Path) -> Vec<String> {
    git_ok(dir, &["for-each-ref", "--format=%(refname:short)", "refs/heads/cursio"]).unwrap().lines().map(str::to_string).collect()
}

/// The ways that one folder is written: as git prints it, as a plan builds it, with a small drive letter, in small letters or in capitals (the Cyrillic ones too), with a `/` at its end, with both
/// slashes, by way of its parent (`..`), and in the long spelling that `canonicalize` gives.
fn spellings(folder: &Path) -> Vec<(&'static str, PathBuf)> {
    let native = folder.to_string_lossy().into_owned();
    let (head, tail) = native.split_at(1);
    let (parent, name) = native.rsplit_once('\\').expect("a folder has a name");
    let (_, parent_name) = parent.rsplit_once('\\').expect("and a parent");
    let mixed: String = native.char_indices().map(|(at, ch)| if ch == '\\' && at % 2 == 0 { '/' } else { ch }).collect();
    vec![
        ("as git prints it", crate::os_fs::git_path(&native.replace('\\', "/"))),
        ("as a plan builds it", PathBuf::from(&native)),
        ("with a small drive letter", PathBuf::from(format!("{}{tail}", head.to_lowercase()))),
        ("in small letters", PathBuf::from(native.to_lowercase())),
        ("in capitals", PathBuf::from(native.to_uppercase())),
        ("with a slash at its end", PathBuf::from(format!("{native}/"))),
        ("with both slashes", PathBuf::from(mixed)),
        ("by way of its parent", PathBuf::from(format!(r"{parent}\..\{parent_name}\{name}"))),
        ("in the long spelling", PathBuf::from(format!(r"\\?\{native}"))),
    ]
}

#[test]
fn the_folder_that_git_lists_is_the_folder_of_the_plan_in_every_spelling_and_the_folders_beside_it_are_not() {
    let odd = Odd::new("leftover-spelled");
    let holder = odd.path().join(format!("{PROJECT}-worktrees"));
    for name in ["fix", "задача"] {
        let folder = holder.join(name);
        let beside = [
            holder.join(format!("{name}-2")),
            holder.join(format!("{name}.old")),
            holder.join(format!("{name}2")),
            holder.join(format!("{}-2", name.to_uppercase())),
            holder.clone(),
            folder.join("sub"),
            odd.path().join("other-worktrees").join(name),
        ];
        // The folder is gone (git still lists it) and is there; the name was typed as the plan has it and in capitals.
        for there in [false, true] {
            let _ = fs::remove_dir_all(&holder);
            if there {
                fs::create_dir_all(&folder).unwrap();
                for other in &beside {
                    fs::create_dir_all(other).unwrap();
                }
            }
            for typed in [name.to_string(), name.to_uppercase()] {
                // What `git worktree list --porcelain -z` prints: the project, then the Worktree, each line ended by a zero and each block by one more.
                let printed = holder.join(&typed).to_string_lossy().replace('\\', "/");
                let text = format!("worktree C:/Projects/app\0HEAD 1111\0branch refs/heads/main\0\0worktree {printed}\0HEAD 2222\0branch refs/heads/cursio/{name}\0\0");
                let listed = parse_list_z(&text).remove(1).path;
                let state = if there { "the folder is there" } else { "the folder is gone" };
                for (how, spelled) in spellings(&folder) {
                    assert!(same_place(&listed, &spelled), "{state}, listed as {printed}, a plan that spells it {how} ({}): one place", spelled.display());
                    assert!(same_place(&spelled, &listed), "{state}, listed as {printed}, a plan that spells it {how} ({}): one place, asked the other way", spelled.display());
                }
                for other in &beside {
                    for (how, spelled) in spellings(other).into_iter().take(5) {
                        assert!(!same_place(&listed, &spelled), "{state}, listed as {printed}: {} is another place, spelled {how} ({})", other.display(), spelled.display());
                    }
                }
            }
        }
    }
}

#[test]
fn a_worktree_that_git_made_is_whole_at_its_folder_in_any_spelling_and_a_stale_entry_is_told_whatever_case_it_was_typed_in() {
    let odd = Odd::new("leftover-listed");
    let Some(dir) = repository(&odd) else { return };
    let holder = holder_of(&dir);
    fs::create_dir_all(&holder).unwrap();
    // Typed to git as a person types: the name with a small drive letter and `/`; the name in capitals, which is then the folder's own name; and a folder that is taken away by hand afterwards,
    // which git goes on listing. Hooks do not run: the folder for them is an empty one.
    let small = {
        let text = holder.join("fix").to_string_lossy().replace('\\', "/");
        format!("{}{}", text[..1].to_lowercase(), &text[1..])
    };
    let (capitals, ghost) = (holder.join("ЗАДАЧА"), holder.join("ПРИЗРАК"));
    git_ok(&dir, &["worktree", "add", "-q", "-b", "cursio/fix", "--", &small, "HEAD"]).unwrap();
    git_ok(&dir, &["worktree", "add", "-q", "-b", "cursio/задача", "--", &capitals.to_string_lossy(), "HEAD"]).unwrap();
    git_ok(&dir, &["worktree", "add", "-q", "-b", "cursio/призрак", "--", &ghost.to_string_lossy(), "HEAD"]).unwrap();
    fs::remove_dir_all(&ghost).unwrap();
    let head = git_ok(&dir, &["rev-parse", "HEAD"]).unwrap();
    let whole = Stand::Whole { head };

    for (how, spelled) in spellings(&holder.join("fix")).into_iter().step_by(2) {
        assert_eq!(stand(&dir, &spelled, "cursio/fix"), whole, "a Worktree that is there, a plan that spells it {how}");
    }
    for (how, spelled) in spellings(&holder.join("задача")).into_iter().step_by(4) {
        assert_eq!(stand(&dir, &spelled, "cursio/задача"), whole, "a Worktree that is there under a name in capitals, a plan that spells it {how}");
    }
    let stale = Stand::Partial { why: tr!("git lists the folder, but it is not there").to_string() };
    for (how, spelled) in spellings(&holder.join("призрак")).into_iter().step_by(4) {
        assert_eq!(stand(&dir, &spelled, "cursio/призрак"), stale, "a folder that is gone and that git lists under a name in capitals, a plan that spells it {how}");
    }

    // The controls: a folder beside the Worktree is no Worktree of the task whether it is there or not, and the place of a Worktree that is on another branch is another's.
    assert_eq!(stand(&dir, &holder.join("fix-2"), "cursio/fix-2"), Stand::Nothing, "a folder that is not there and not listed, beside one that is");
    fs::create_dir_all(holder.join("fix.old")).unwrap();
    let unlisted = Stand::Partial { why: tr!("the folder is there, but git does not list it as a worktree of the project").to_string() };
    assert_eq!(stand(&dir, &holder.join("fix.old"), "cursio/fix"), unlisted, "a folder that is there and not listed, beside one that is");
    let theirs = Stand::Partial { why: tr_f!("it is on {other}, not on {branch}", other = "cursio/fix", branch = "cursio/mine") };
    assert_eq!(stand(&dir, &holder.join("fix"), "cursio/mine"), theirs, "the place of a Worktree that is on another branch");
}

#[test]
fn a_mark_that_a_program_holds_off_leaves_the_worktree_and_a_retry_that_comes_after_a_new_owner_marked_it_makes_the_next_one_and_removes_nothing() {
    let odd = Odd::new("leftover-held");
    let Some(dir) = repository(&odd) else { return };
    let found = look(&dir).unwrap();
    let planned = plan(&found, "fix-the-build", None, &Options::default()).unwrap();
    let holder = holder_of(&dir);
    // What is not the task's, and must be as it is at the end: a file and a folder of a person's in the place of the tasks, and a branch of theirs.
    let (note, folder) = (holder.join("notes.txt"), holder.join("their folder"));
    fs::create_dir_all(&folder).unwrap();
    fs::write(&note, "mine\n").unwrap();
    git_ok(&dir, &["branch", "cursio/theirs"]).unwrap();
    let still = |label: &str| {
        assert_eq!(fs::read_to_string(&note).unwrap(), "mine\n", "{label}: their file");
        assert!(folder.is_dir(), "{label}: their folder");
        assert!(branches(&dir).contains(&"cursio/theirs".to_string()), "{label}: their branch");
    };

    // A program holds the place of the mark: git makes the Worktree, and the mark is refused for as long as the program holds it (a second of tries, then the refusal is told).
    let held = refusals::line_up(&[], Some(32));
    let unmade = make_files_leaving(&planned, &Stop::default()).expect_err("the mark is refused");
    assert!(unmade.why.contains("could not be marked as a task"), "{}", unmade.why);
    let left = unmade.left.expect("git made the Worktree whole and nobody has marked it: it is told with the failure");
    let admin = git_dir_of(&planned.path).unwrap();
    let as_made = |label: &str| {
        assert_eq!(branches(&dir), ["cursio/fix-the-build", "cursio/theirs"], "{label}: the branch that git made, and no second");
        assert_eq!(list(&dir).unwrap().len(), 2, "{label}: the project and one Worktree, and no second");
        assert!(planned.path.is_dir() && read_marker(&admin).is_none(), "{label}: the folder is where it was made, and nobody has marked it");
    };
    as_made("after the first try");
    still("after the first try");

    // The Retry that comes while the program holds it goes on in the same Worktree, finds it refused again and says so: the Worktree is left as it is and is told again.
    let again = resume(&left, &Stop::default()).expect("it stands as it was left").expect_err("the program still holds the place");
    assert!(again.why.contains("could not be marked as a task") && again.left.is_some_and(|now| now.plan == planned), "{}", again.why);
    as_made("after the second try");

    // The program lets go, and another owner marks the Worktree before the Retry comes: it is theirs now, and the Retry neither writes over their mark nor makes a second Worktree in its place.
    drop(held);
    write_marker(&admin, &Marker { name: "theirs".to_string(), ..Marker::default() }).unwrap();
    assert!(resume(&left, &Stop::default()).is_none(), "a Worktree that was marked since is not gone on in");
    assert_eq!(read_marker(&admin).unwrap().name, "theirs", "their mark is not written over");
    assert_eq!((branches(&dir), list(&dir).unwrap().len()), (vec!["cursio/fix-the-build".to_string(), "cursio/theirs".to_string()], 2), "the Retry made nothing in its place");
    still("after the third try");

    // What the caller does then, as it does where git made nothing: the name is taken, the next number is made, and the first Worktree stays as it was.
    let taken = plan(&found, "fix-the-build", None, &Options::default()).expect_err("the name is taken");
    assert!(is_name_taken(&taken), "{taken}");
    let next = plan(&found, &unique_name("fix-the-build", |name| name == "fix-the-build"), None, &Options::default()).unwrap();
    let made = make_files_leaving(&next, &Stop::default()).expect("the next Worktree is made, the program having let go");
    assert_eq!(made.branch, "cursio/fix-the-build-2");
    assert_eq!(read_marker(&admin).unwrap().name, "theirs", "the first Worktree is as it was left");
    assert_eq!((branches(&dir), list(&dir).unwrap().len()), (vec!["cursio/fix-the-build".to_string(), "cursio/fix-the-build-2".to_string(), "cursio/theirs".to_string()], 3));
    still("at the end");
}

#[test]
fn a_mark_that_a_program_holds_off_is_made_when_it_lets_go_in_the_worktree_that_git_made() {
    let odd = Odd::new("leftover-let-go");
    let Some(dir) = repository(&odd) else { return };
    let found = look(&dir).unwrap();
    let planned = plan(&found, "задача", None, &Options::default()).unwrap();
    let held = refusals::line_up(&[], Some(32));
    let unmade = make_files_leaving(&planned, &Stop::default()).expect_err("the mark is refused");
    let left = unmade.left.expect("it is told with the failure");
    drop(held);
    let made = resume(&left, &Stop::default()).expect("the Worktree stands as it was left").expect("and the mark is written now");
    assert_eq!(made.branch, "cursio/задача", "the branch that git made, and no other");
    assert_eq!(made.path, crate::os_fs::canonical(&planned.path).unwrap(), "in the folder that git made");
    let marker = read_marker(&git_dir_of(&made.path).unwrap()).expect("it is marked as a task of Cursio's");
    assert_eq!((marker.name.as_str(), marker.branch.as_str(), marker.adopted), ("задача", "cursio/задача", false));
    assert_eq!((branches(&dir), list(&dir).unwrap().len()), (vec!["cursio/задача".to_string()], 2), "nothing was made twice");
    assert!(resume(&left, &Stop::default()).is_none(), "a Worktree that is marked is no leftover: a press that comes again does nothing");
}

#[test]
fn a_folder_that_was_made_over_between_two_tries_is_left_as_it_is_and_the_next_worktree_is_made_beside_it() {
    let odd = Odd::new("leftover-replaced");
    let Some(dir) = repository(&odd) else { return };
    let found = look(&dir).unwrap();
    let planned = plan(&found, "fix-the-build", None, &Options::default()).unwrap();
    let held = refusals::line_up(&[], Some(32));
    let unmade = make_files_leaving(&planned, &Stop::default()).expect_err("the mark is refused");
    let left = unmade.left.expect("git made the Worktree whole and nobody has marked it: it is told with the failure");
    drop(held);
    // Between the tries a person takes the folder away and makes one of that name for something of their own: git goes on listing the Worktree, and its branch is there.
    fs::remove_dir_all(&planned.path).unwrap();
    fs::create_dir_all(&planned.path).unwrap();
    let theirs = planned.path.join("мои заметки.txt");
    fs::write(&theirs, "mine\n").unwrap();

    assert!(resume(&left, &Stop::default()).is_none(), "a folder that is not the Worktree any more is not gone on in");
    assert!(matches!(stand(&dir, &planned.path, &planned.branch), Stand::Partial { .. }), "it is told as a part of a Worktree and not as a whole one");
    assert_eq!(fs::read_to_string(&theirs).unwrap(), "mine\n", "their file is as it was");
    assert_eq!(fs::read_dir(&planned.path).unwrap().count(), 1, "nothing was written beside their file and nothing was taken away");
    assert_eq!((branches(&dir), list(&dir).unwrap().len()), (vec!["cursio/fix-the-build".to_string()], 2), "the branch that git made is kept, the list of git is as it was, and nothing took the place of it");

    // What the caller does then: the name is taken, the next number is made, and the first folder and branch stay as they were.
    let taken = plan(&found, "fix-the-build", None, &Options::default()).expect_err("the name is taken");
    assert!(is_name_taken(&taken), "{taken}");
    let next = plan(&found, &unique_name("fix-the-build", |name| name == "fix-the-build"), None, &Options::default()).unwrap();
    let made = make_files_leaving(&next, &Stop::default()).expect("the next Worktree is made, the program having let go");
    assert_eq!(made.branch, "cursio/fix-the-build-2");
    assert_eq!(fs::read_to_string(&theirs).unwrap(), "mine\n", "their file is as it was at the end");
    assert_eq!(fs::read_dir(&planned.path).unwrap().count(), 1, "their folder holds what it held");
    assert_eq!(branches(&dir), ["cursio/fix-the-build", "cursio/fix-the-build-2"], "the first branch is kept, and the next one is made");
}
