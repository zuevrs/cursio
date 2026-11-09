//! `cursio completions install`: the script goes into a folder of the shell's, and a line that tells the shell where to look is added to
//! the person's own rc file after a yes. The script is read by every shell that starts, so half of it is an error in every window; the
//! rc file is the person's whole shell, so half a line added to it is a syntax error in every window. A disk that fills up or a size limit
//! must leave the script whole and the rc file as it was, and each failure is told in words. The limit is the child's (`kit::run_child`).

use super::*;
use crate::atomic_file::kit;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

#[cfg(unix)]
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// What the person typed and the command said, for a run that is told yes (`--yes`).
fn install(plan: &Plan) -> (Result<(), String>, String) {
    let mut out = Vec::new();
    let done = put_in_place(Shell::Zsh, plan, true, &mut std::io::empty(), &mut out);
    (done, String::from_utf8_lossy(&out).into_owned())
}

#[cfg(unix)]
#[test]
fn a_script_that_a_size_limit_cuts_leaves_the_one_that_was_there_and_says_so_in_words() {
    if let Some(dir) = kit::child_folder() {
        let plan = Plan { file: dir.join("completions").join("_cursio"), rc: None };
        install(&plan).0.expect("the first install is whole");
        let old = std::fs::read(&plan.file).unwrap();
        assert_eq!(old, script(Shell::Zsh).as_bytes());
        kit::limit_files_to(old.len() as u64 / 2);

        let (done, _) = install(&plan);
        assert_eq!(done, Err(format!("cannot write {}: file too large", plan.file.display())));
        assert!(std::fs::read(&plan.file).unwrap() == old, "the script is whole");
        assert_eq!(names_in(plan.file.parent().unwrap()), ["_cursio"], "no piece is left");
        return;
    }
    let dir = kit::folder("completions-fsize");
    kit::run_child_to_pass("completions::disk_failure_tests::a_script_that_a_size_limit_cuts_leaves_the_one_that_was_there_and_says_so_in_words", &dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An rc file of the person's, open for appending as `put_in_place` opens it, with the mode that the person gave it.
#[cfg(unix)]
fn open_rc(dir: &Path, old: &str) -> (PathBuf, std::fs::File) {
    let rc = dir.join(".zshrc");
    std::fs::write(&rc, old).unwrap();
    crate::os_fs::set_mode(&rc, 0o640).unwrap();
    let file = std::fs::OpenOptions::new().append(true).create(true).open(&rc).unwrap();
    (rc, file)
}

#[cfg(unix)]
#[test]
fn an_rc_file_that_the_disk_cuts_half_way_through_the_added_lines_is_cut_back_to_what_it_was() {
    // A size limit does not stop a write to a file that is open for appending on this system (the check is made at the offset that the
    // descriptor has, which is not the end of the file yet), so the disk's failure half way is made by what puts the bytes in.
    let dir = kit::folder("completions-rc-cut");
    let old = "# the person's own shell\nexport EDITOR=vim\nalias ll='ls -l'\n";
    let (rc, mut file) = open_rc(&dir, old);
    let added = b"\n# Added by `cursio completions install`\nfpath=(~/completions $fpath)\nautoload -Uz compinit && compinit\n";

    let error = append_whole(&mut file, added, &mut |file, bytes| {
        file.write_all(&bytes[..40])?;
        Err(std::io::Error::from(std::io::ErrorKind::StorageFull))
    })
    .expect_err("the disk is full half way");
    assert_eq!(crate::io_words::why(&error), "the disk is full");
    assert!(std::fs::read(&rc).unwrap() == old.as_bytes(), "the rc file is as it was, not with forty bytes of half a line at its end");
    assert_eq!(std::fs::metadata(&rc).unwrap().permissions().mode() & 0o777, 0o640, "with its own mode");

    // The same file takes the lines whole the next time: nothing of the failure is left in it.
    append_whole(&mut file, added, &mut |file, bytes| file.write_all(bytes)).unwrap();
    assert!(std::fs::read(&rc).unwrap() == [old.as_bytes(), added].concat());
    assert_eq!(names_in(&dir), [".zshrc"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_rc_file_that_is_a_folder_is_told_in_words_after_the_script_is_put_in_place_and_nothing_is_said_to_be_added() {
    // The whole command, with an rc file that cannot be read (it is a folder): the script is written, and the person is told what failed
    // and in words, and never that the lines were added.
    let dir = kit::folder("completions-rc-says");
    let rc = dir.join(".zshrc");
    std::fs::create_dir(&rc).unwrap();
    let plan = Plan {
        file: dir.join("completions").join("_cursio"),
        rc: Some(RcLines { file: rc.clone(), lines: vec!["fpath=(~/completions $fpath)".to_string()] }),
    };
    let (done, said) = install(&plan);
    let error = done.expect_err("a folder is not an rc file");
    assert!(error.starts_with(&format!("cannot read {}: ", rc.display())), "{error}");
    assert!(plan.file.exists(), "the script was put in place");
    assert!(!said.contains("Added to"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_folder_that_refuses_the_script_is_told_in_words_and_nothing_is_changed() {
    // Root is stopped by no mode.
    // SAFETY: geteuid takes nothing and cannot fail.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let dir = kit::folder("completions-refused");
    let target = dir.join("completions");
    std::fs::create_dir(&target).unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o555)).unwrap();
    let rc = dir.join(".zshrc");
    let plan = Plan { file: target.join("_cursio"), rc: Some(RcLines { file: rc.clone(), lines: vec!["autoload -Uz compinit".to_string()] }) };

    let (done, _) = install(&plan);
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(done, Err(format!("cannot write {}: permission was denied", plan.file.display())));
    assert!(names_in(&target).is_empty(), "no script and no piece");
    assert!(!rc.exists(), "the rc file is not touched when the script could not be put in place");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_folder_for_the_script_that_is_a_file_or_a_link_to_nowhere_is_told_as_that() {
    let dir = kit::folder("completions-folder-words");
    let file = dir.join("completions");
    std::fs::write(&file, "a file where the script's folder goes").unwrap();
    let plan = Plan { file: file.join("_cursio"), rc: None };
    assert_eq!(install(&plan).0, Err(format!("cannot make {}: part of the path is not a folder", file.display())));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "a file where the script's folder goes");

    let link = dir.join("link");
    crate::os_fs::symlink(dir.join("gone").join("completions"), &link).unwrap();
    let plan = Plan { file: link.join("_cursio"), rc: None };
    assert_eq!(install(&plan).0, Err(format!("cannot make {}: it is not there", link.display())));
    assert!(!dir.join("gone").exists(), "nothing is made where the link points");
    let _ = std::fs::remove_dir_all(&dir);
}
