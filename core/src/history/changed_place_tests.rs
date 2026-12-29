//! What the history says of a place that is a link that goes round, a folder, a file that nobody may read or nothing at all, and when the place turns from one of them into another while
//! it is looked at. `load` has no memory, so what it says is what is at the place now; `Cache` keeps what it read, so it is asked what it lists when a file that can be read is back.
//! A place is told apart from the others by what the system said of it (its number and its kind), and never by the words, which are `io_words`'s to change. These places are made of
//! links and modes, which a Unix gives to every account and a Windows only to some.

use super::*;
use crate::os_fs::symlink;
use crate::testkit::scratch::Scratch;
use std::collections::{HashMap, HashSet};
use std::io::{ErrorKind, Write as _};
use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};

/// Waits for what a thread of the cache does, for as long as a slow machine may take.
fn wait_for(mut done: impl FnMut() -> bool) -> bool {
    for _ in 0..300 * crate::testkit::slack() {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    done()
}

/// Whether the person who runs the test can read any file: then a file that is shut to everyone cannot be made, and what depends on one is left out (as the cells of the hostile files do).
fn nobody_is_kept_out() -> bool {
    // SAFETY: `geteuid` takes nothing and only reads the number of the user that the process runs as.
    unsafe { libc::geteuid() == 0 }
}

/// A file with `text` in it that nobody may read: it is made with no rights and written through the handle that made it, so that there is no moment at which it can be read.
fn shut_file(path: &Path, text: &str) {
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o000).open(path).unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

/// What a failure of the system is, by its number and its kind: the five places that a history can fail to be, and the one that is none of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Told {
    NotThere,
    Denied,
    Folder,
    NotAFolder,
    Loop,
}

fn told_by_the_system(error: &std::io::Error) -> Option<Told> {
    if error.raw_os_error() == Some(libc::ELOOP) {
        return Some(Told::Loop);
    }
    Some(match error.kind() {
        ErrorKind::NotFound => Told::NotThere,
        ErrorKind::PermissionDenied => Told::Denied,
        ErrorKind::IsADirectory => Told::Folder,
        ErrorKind::NotADirectory => Told::NotAFolder,
        _ => return None,
    })
}

/// The places that cannot be read, in the folder `dir`, each with what the system says of it: a link that leads to a place that is not there is a place that is not there, and a loop is a
/// loop whichever way it goes round. The places that can be read stand beside them (`plain`, and `linked`, a link to it).
fn places_in(dir: &Path) -> Vec<(&'static str, PathBuf, Told)> {
    std::fs::write(dir.join("plain"), "ls -la\n").unwrap();
    symlink("plain", dir.join("linked")).unwrap();
    symlink("nowhere", dir.join("dangling")).unwrap();
    symlink("itself", dir.join("itself")).unwrap();
    symlink("two", dir.join("one")).unwrap();
    symlink("one", dir.join("two")).unwrap();
    std::fs::create_dir(dir.join("folder")).unwrap();
    let mut places = vec![
        ("a place with nothing at it", dir.join("missing"), Told::NotThere),
        ("a link that leads nowhere", dir.join("dangling"), Told::NotThere),
        ("a link that leads to itself", dir.join("itself"), Told::Loop),
        ("two links that lead to each other", dir.join("one"), Told::Loop),
        ("a path that goes through a link that leads to itself", dir.join("itself").join("history"), Told::Loop),
        ("a folder", dir.join("folder"), Told::Folder),
        ("a path that goes through a file", dir.join("plain").join("history"), Told::NotAFolder),
    ];
    if !nobody_is_kept_out() {
        shut_file(&dir.join("shut"), "ls -la\n");
        places.push(("a file that nobody may read", dir.join("shut"), Told::Denied));
    }
    places
}

#[test]
fn a_history_that_cannot_be_read_is_told_for_the_place_it_is_and_no_place_is_told_as_another() {
    let scratch = Scratch::new("changed-place");
    let dir = scratch.create().to_path_buf();
    let places = places_in(&dir);
    let mut words_of: HashMap<Told, String> = HashMap::new();
    for (what, path, want) in &places {
        let error = load(Kind::Bash, path).err().unwrap_or_else(|| panic!("{what} is read as a history"));
        assert_eq!(told_by_the_system(&error), Some(*want), "{what}: {error:?}");
        // The places of one kind are told alike, whatever it took to come to them.
        let words = crate::io_words::why(&error);
        let first = words_of.entry(*want).or_insert_with(|| words.clone());
        assert_eq!(*first, words, "{what} is told otherwise than the other places of its kind");
    }
    // No two kinds are told alike: a loop is not taken for a place that is not there, nor a shut file for a folder.
    let mut seen = HashSet::new();
    for (kind, words) in &words_of {
        assert!(seen.insert(words), "{kind:?} is told in the words of another kind: {words:?}");
    }
    // The places that can be read are read, a link to one as well.
    for name in ["plain", "linked"] {
        assert_eq!(load(Kind::Bash, &dir.join(name)).unwrap(), ["ls -la"], "{name}");
    }
}

#[test]
fn a_history_that_is_replaced_by_a_folder_or_shut_gives_what_is_there_now_and_none_of_what_was_there() {
    let scratch = Scratch::new("changed-place");
    let dir = scratch.create().to_path_buf();
    let path = dir.join("history");
    std::fs::write(&path, "before one\nbefore two\n").unwrap();
    assert_eq!(load(Kind::Bash, &path).unwrap(), ["before two", "before one"]);
    // A folder takes its place: the failure is the folder's, with none of the commands of the file that was there.
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let error = load(Kind::Bash, &path).unwrap_err();
    assert_eq!(told_by_the_system(&error), Some(Told::Folder), "{error:?}");
    // A file is there again, with other commands in it: they are what is read.
    std::fs::remove_dir(&path).unwrap();
    std::fs::write(&path, "after one\n").unwrap();
    assert_eq!(load(Kind::Bash, &path).unwrap(), ["after one"]);
    if nobody_is_kept_out() {
        return;
    }
    // The same file is shut: the failure is the permission's, and none of its commands is given. Opened again, it is read as it was.
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let error = load(Kind::Bash, &path).unwrap_err();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(told_by_the_system(&error), Some(Told::Denied), "{error:?}");
    assert_eq!(load(Kind::Bash, &path).unwrap(), ["after one"]);
}

// ---- what the cache lists --------------------------------------------------------------------------------------------------------------------

/// A cache that reads the history of a shell from `path`, looking again at each ask.
fn cache_for(path: &Path) -> Arc<Cache> {
    let place = path.to_path_buf();
    let find: Find = Box::new(move |_, _| Some(place.clone()));
    Cache::finding_with(Place::Here(String::new()), Duration::ZERO, find)
}

/// What the cache lists of the history of bash now; asking is what makes it look again.
fn listed(cache: &Arc<Cache>) -> Vec<String> {
    cache.past(Kind::Bash).commands.to_vec()
}

/// Waits until the cache has made a look that began after `since` and has come to its end, so that what it did of a place that was changed before `since` is done. Asking is what starts a
/// look, and a look that was just started is not over, so it is seen at the next turn and no ask comes between the end of a look and its being seen.
fn has_looked_since(cache: &Arc<Cache>, since: Instant) -> bool {
    wait_for(|| {
        let over = {
            let slots = cache.slots.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            slots.get(&Some(Kind::Bash)).is_some_and(|slot| !slot.loading && slot.checked.is_some_and(|at| at >= since))
        };
        if !over {
            let _ = cache.past(Kind::Bash);
        }
        over
    })
}

#[test]
fn a_history_that_cannot_be_read_at_the_first_look_lists_nothing_and_the_look_comes_to_its_end() {
    let scratch = Scratch::new("changed-place-cache");
    let dir = scratch.create().to_path_buf();
    for (what, path, _) in places_in(&dir) {
        let cache = cache_for(&path);
        assert!(wait_for(|| cache.past(Kind::Bash).read), "the look at {what} comes to its end");
        let past = cache.past(Kind::Bash);
        assert!(past.commands.is_empty() && past.counts.is_empty(), "{what} lists {} commands", past.commands.len());
    }
    // The places that can be read are listed, a link to one as well.
    for name in ["plain", "linked"] {
        let cache = cache_for(&dir.join(name));
        assert!(wait_for(|| listed(&cache) == ["ls -la"]), "{name} is listed");
    }
}

#[test]
fn a_history_that_goes_round_in_links_turns_into_a_folder_and_is_shut_lists_only_what_the_file_says_when_it_is_back() {
    let scratch = Scratch::new("changed-place-cache");
    let dir = scratch.create().to_path_buf();
    let path = dir.join("history");
    std::fs::write(dir.join("first"), "alpha one\nalpha two\n").unwrap();
    symlink("first", &path).unwrap();
    let cache = cache_for(&path);
    assert!(wait_for(|| listed(&cache) == ["alpha two", "alpha one"]), "the file is read through the link");

    // The link goes round in a ring, then a folder is where it was, then a file that nobody may read: each is looked at, and none of them wedges the cache.
    std::fs::remove_file(&path).unwrap();
    symlink("other", &path).unwrap();
    symlink("history", dir.join("other")).unwrap();
    let since = Instant::now();
    assert!(has_looked_since(&cache, since), "the look at a ring of links comes to its end");
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_file(dir.join("other")).unwrap();
    std::fs::create_dir(&path).unwrap();
    let since = Instant::now();
    assert!(has_looked_since(&cache, since), "the look at a folder comes to its end");
    std::fs::remove_dir(&path).unwrap();
    if !nobody_is_kept_out() {
        shut_file(&path, "beta only\n");
        let since = Instant::now();
        assert!(has_looked_since(&cache, since), "the look at a file that nobody may read comes to its end");
        std::fs::remove_file(&path).unwrap();
    }

    // A file that can be read is there again, with other commands in it, and what is listed is those and none of what was read at first.
    std::fs::write(dir.join("third"), "gamma one\ngamma two\ngamma three\n").unwrap();
    symlink("third", &path).unwrap();
    assert!(wait_for(|| listed(&cache) == ["gamma three", "gamma two", "gamma one"]), "what the file says now is listed: {:?}", listed(&cache));
}
