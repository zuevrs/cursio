//! The index file as git writes it, read by `restored_times::kept_of` in each of its versions (Windows only, as the module is). The red test of this item (`restored_time_tests`) goes through
//! the version that git for Windows writes at first, 2; a repository that has `feature.manyFiles` set (the big ones) has version 4, and an entry that was added with `-N` or is left out of the
//! folder has the two more bytes of flags of version 3, so the three are read from what git wrote and not from a text that this file made up.

use super::restored_times::{MOST_LOOKED_AT, kept_of};
use super::*;

#[test]
fn the_plain_files_of_an_index_are_read_in_each_version_and_a_file_that_git_is_told_to_leave_alone_is_not_among_them() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let dir = std::env::temp_dir().join(format!("cursio-restored-index-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub dir")).unwrap();
    for (name, text) in [("a.txt", "one\n"), ("sub dir/b c.txt", "two two\n"), ("sub dir/d.txt", "3\n"), ("e.txt", "left alone\n"), ("f.txt", "not yet\n")] {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let git = |args: &[&str]| {
        let mut command = Command::new(crate::disk::git().unwrap());
        command
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(&dir)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE");
        let output = crate::testkit::git::hermetic(&mut command).output().unwrap();
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    };
    git(&["init", "-q"]);
    git(&["add", "a.txt", "sub dir/b c.txt", "sub dir/d.txt", "e.txt"]);
    // An entry that has the flags of version 3: one that is added in intent only, and one that git is told to take as unchanged.
    git(&["add", "-N", "f.txt"]);
    git(&["update-index", "--assume-unchanged", "e.txt"]);
    for version in ["2", "3", "4"] {
        git(&["update-index", "--index-version", version]);
        let bytes = std::fs::read(dir.join(".git").join("index")).unwrap();
        let kept = kept_of(&bytes).unwrap_or_else(|| panic!("an index of version {version} is not read"));
        let names: Vec<String> = kept.iter().map(|entry| String::from_utf8(entry.path.clone()).unwrap()).collect();
        assert_eq!(names, ["a.txt", "sub dir/b c.txt", "sub dir/d.txt"], "version {version}: the files that go by the stat");
        // What the entries keep is what the files are: the size, and the second of the write time as git for Windows read it.
        for entry in &kept {
            let meta = std::fs::metadata(dir.join(String::from_utf8(entry.path.clone()).unwrap())).unwrap();
            let seconds = meta.modified().unwrap().duration_since(UNIX_EPOCH).unwrap().as_secs() as u32;
            assert_eq!((entry.size, entry.seconds), (meta.len() as u32, seconds), "version {version}: {}", String::from_utf8_lossy(&entry.path));
        }
    }
    // What is not an index is not read as one, and an index that is cut short is not guessed at.
    assert!(kept_of(b"not an index at all, and long enough to be one if it were").is_none());
    let whole = std::fs::read(dir.join(".git").join("index")).unwrap();
    assert!(kept_of(&whole[..12 + 70]).is_none(), "an index that ends in the middle of its entries is not read");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The number as the guide writes it: `20,000`.
fn with_comma(number: usize) -> String {
    format!("{},{:03}", number / 1000, number % 1000)
}

#[test]
fn the_guide_says_how_many_files_the_look_at_change_times_goes_to_and_that_a_file_beyond_it_is_not_put_back_by_undo() {
    // Read as it stands (not built in), so that the words and the limit are looked at together whenever the test runs.
    let guide = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/GUIDE.md")).unwrap();
    let limit = format!("more than {} files is not checked for a file that was written again", with_comma(MOST_LOOKED_AT));
    assert!(guide.contains(&limit), "docs/GUIDE.md does not say `{limit}`: a limit of the undo that the guide does not say is one that a person finds out by losing a file");
    assert!(guide.contains("and Undo does not put it back"), "docs/GUIDE.md does not say what the undo does not do for such a file");
}
