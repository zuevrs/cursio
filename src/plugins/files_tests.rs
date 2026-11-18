//! The extension that Cursio puts in pi's and OpenCode's own folders: two Cursios that put it in at once (a window starting while
//! `cursio hooks install` runs), and a file that was cut half way.

use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-plugins-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn two_cursios_that_put_the_extension_in_at_once_both_find_it_there() {
    for which in [Which::Pi, Which::OpenCode] {
        let dir = folder(&format!("two-{}", which.word()));
        let path = which.file_in(&dir);
        let writers: Vec<_> = (0..3)
            .map(|_| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for _ in 0..20 {
                        write(&path, which.source()).unwrap();
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.join().unwrap();
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), which.source(), "{}", which.word());
        let beside: Vec<_> = std::fs::read_dir(path.parent().unwrap()).unwrap().flatten().map(|entry| entry.file_name()).collect();
        assert_eq!(beside.len(), 1, "something is left beside the extension: {beside:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn an_extension_that_was_cut_half_way_is_written_over_only_when_it_is_cursios() {
    for which in [Which::Pi, Which::OpenCode] {
        let dir = folder(&format!("cut-{}", which.word()));
        let path = which.file_in(&dir);
        let whole = which.source();
        let mut ours = 0;
        // Every byte of the beginning, where the line that says whose it is lives, and then one in 97: each cut that is Cursio's is a
        // file written whole, and that is a disk's wait.
        for cut in (0..whole.len()).filter(|cut| whole.is_char_boundary(*cut) && (*cut < 400 || *cut % 97 == 0)) {
            let torn = &whole[..cut];
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, torn).unwrap();
            let (lines, problem) = command_in("install", which, &dir, false);
            if is_ours(torn) {
                assert_eq!(problem, None, "{} cut at {cut}: {lines:?}", which.word());
                assert_eq!(std::fs::read_to_string(&path).unwrap(), whole, "{} cut at {cut} was not brought up to date", which.word());
                ours += 1;
            } else {
                let problem = problem.unwrap_or_else(|| panic!("{} cut at {cut}: nothing was said", which.word()));
                assert!(problem.contains(&path.display().to_string()), "{problem}");
                assert_eq!(std::fs::read_to_string(&path).unwrap(), torn, "{} cut at {cut}: a file that is not Cursio's was written over", which.word());
            }
            // Taken out, the same way: Cursio's own goes, what is not Cursio's stays.
            std::fs::write(&path, torn).unwrap();
            let (_, problem) = command_in("uninstall", which, &dir, false);
            assert_eq!(problem.is_none(), is_ours(torn), "{} cut at {cut}", which.word());
            assert_eq!(path.exists(), !is_ours(torn), "{} cut at {cut}", which.word());
        }
        assert!(ours > 0, "{}: no cut was Cursio's", which.word());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_folder_of_the_extension_that_is_a_link_to_nowhere_is_told_as_a_place_that_is_not_there() {
    for which in [Which::Pi, Which::OpenCode] {
        let dir = folder(&format!("gone-{}", which.word()));
        let path = which.file_in(&dir);
        let link = path.parent().unwrap().to_path_buf();
        // The folder of a dotfile manager or of a synced disk, that is not there now: the link is, and leads to nothing.
        let target = dir.join("synced");
        std::fs::create_dir_all(&target).unwrap();
        if let Err(error) = crate::os_fs::link_folder(&target, &link) {
            println!("SKIPPED: no link can be made here ({error})");
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        std::fs::remove_dir_all(&target).unwrap();
        let (lines, problem) = command_in("install", which, &dir, false);
        let problem = problem.unwrap_or_else(|| panic!("{}: nothing was said of a folder that leads nowhere: {lines:?}", which.word()));
        assert!(problem.contains(&path.display().to_string()), "{problem}");
        assert!(
            problem.ends_with("it is not there"),
            "{}: a link that leads nowhere is a place that is not there, and not one that is there already: {problem}",
            which.word()
        );
        assert!(std::fs::symlink_metadata(&link).is_ok_and(|meta| meta.file_type().is_symlink()), "{}: the link was taken away", which.word());
        assert!(!target.exists(), "{}: something was made where the link leads", which.word());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
