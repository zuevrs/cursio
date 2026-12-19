//! Which settings file a way back is for.
//!
//! What a transfer keeps for taking it back is one file in the state folder (`apply::record_file`), and that folder is one for every settings file that Cursio can be pointed at: `CURSIO_CONFIG` moves
//! the file and the state folder stays where it was. A way back that did not say which file it was made for would be used by an undo that is asked of another file, and wherever that file has the
//! values the transfer wrote (it took the same transfer, or was set to the same by hand) it would be given the values that the first file had before. So the record names its file, and an undo goes on
//! only when the file it is asked of is that one. Only the place is kept, never anything of what the file says.
//!
//! The file is named as the place that a write to it reaches, which is where `install::rewrite_keeping_first` writes: what a link leads to, and for a file that is not there yet the folder that would
//! hold it, as that folder really is, with the name the file would have. Two names of one file (through a link to its folder, with `..` in them, in another case where the system does not tell the
//! case apart) are one place; the same folders and name on another drive, or in another case where the system does tell it apart, are another file. Where the place cannot be told, no file is said to
//! be there: nothing is kept for such a file, and a record whose file cannot be told is used by none.
//!
//! A name leads somewhere only at the moment that it is asked: a link can be pointed at another folder after a check, and the write that follows would then be made to the other file, which may say what the
//! transfer wrote and so be given what the first file had before. So the name is asked once (`reach` for an undo, `identity` for an apply), the file is written at the place that came out and never at the
//! name, and under the turn, before the way back is touched or the file is replaced, the name is asked again (`still_reaches`): a name that leads elsewhere by then writes nothing. What no look can close is the
//! time between the last one and the replacing of the file, in which a folder of that very place could be swapped for a link; that belongs to the system, and nothing here says otherwise.

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// What the system says that `at` leads to. A test can say that a name leads somewhere else than it does (`told`).
fn real_place(at: &Path) -> std::io::Result<PathBuf> {
    #[cfg(test)]
    if let Some(place) = told::answer(at) {
        return Ok(place);
    }
    crate::os_fs::canonical(at)
}

/// The place that a write to `config_file` reaches, as text that a record can keep: the same text for every name of the file, and another for any other file. None where it cannot be told.
pub fn identity(config_file: &Path) -> Option<String> {
    // A name that is not whole is read from where the program is now, as the writer reads it.
    let whole = std::path::absolute(config_file).ok()?;
    // What is not there yet is below what is there: the folder that exists is asked, and the names under it are put back as they were said.
    let mut missing: Vec<&OsStr> = Vec::new();
    let mut at: &Path = &whole;
    let mut place = loop {
        match real_place(at) {
            Ok(real) => break real,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                missing.push(at.file_name()?);
                at = at.parent()?;
            }
            Err(_) => return None,
        }
    };
    for name in missing.iter().rev() {
        place.push(name);
    }
    // A name that is not Unicode, or that has the letter a lossy reading leaves in its place, cannot be kept as text and compared again.
    place.into_os_string().into_string().ok().filter(|text| !text.contains('\u{fffd}'))
}

/// The place that `config_file` reaches now when `record`, what a transfer kept for taking it back, was made for it: the place the record names is that place, and it is where an undo writes. None when the record
/// is for another place, or names none (a record that names none is for no file), or when no place can be told for `config_file`. One kept by an earlier Cursio has only the path that the window had then
/// (`config`), which names a place where it is a whole path and none where it is not.
pub fn reach(record: &serde_json::Value, config_file: &Path) -> Option<String> {
    let here = identity(config_file)?;
    let named = match record.get("target") {
        Some(target) => target.as_str().map(str::to_string),
        None => record.get("config").and_then(serde_json::Value::as_str).filter(|path| Path::new(path).is_absolute()).and_then(|path| identity(Path::new(path))),
    }?;
    crate::os_fs::same_place(Path::new(&named), Path::new(&here)).then_some(here)
}

/// Whether `record` was made for `config_file`: `reach` says a place.
#[cfg(test)]
pub fn belongs_to(record: &serde_json::Value, config_file: &Path) -> bool {
    reach(record, config_file).is_some()
}

/// Whether `config_file` leads to `place` now. It is the last look before a file is written at a place that was found a moment ago: a name that was pointed at another file since is not the file that was checked.
pub fn still_reaches(config_file: &Path, place: &str) -> bool {
    identity(config_file).is_some_and(|now| crate::os_fs::same_place(Path::new(&now), Path::new(place)))
}

/// Tests only: a name that leads somewhere else than it does. A name that is pointed at another folder after it was checked is the case to show, and a test makes no link to show it (a link is a change to the
/// computer that a test does not own), so what the system says of the name is told instead. It is asked for by `identity`, and nothing else.
#[cfg(test)]
pub(super) mod told {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    /// One name, and the places it leads to in turn.
    struct Said {
        name: PathBuf,
        places: Vec<PathBuf>,
        asked: usize,
    }

    std::thread_local! {
        static SAID: RefCell<Vec<Said>> = const { RefCell::new(Vec::new()) };
    }

    /// From now on `name` leads to each of `places` in turn, one for each time that it is asked about, and to the last of them for good after that. Nothing is made at the name.
    pub fn leads(name: &Path, places: &[&Path]) {
        assert!(!places.is_empty(), "a name leads somewhere");
        SAID.with(|said| {
            let mut said = said.borrow_mut();
            said.retain(|one| one.name != name);
            said.push(Said { name: name.to_path_buf(), places: places.iter().map(|place| place.to_path_buf()).collect(), asked: 0 });
        });
    }

    /// Where `name` leads, when a test said so: this counts as one asking.
    pub fn answer(name: &Path) -> Option<PathBuf> {
        SAID.with(|said| {
            let mut said = said.borrow_mut();
            let one = said.iter_mut().find(|one| one.name == name)?;
            let place = one.places[one.asked.min(one.places.len() - 1)].clone();
            one.asked += 1;
            Some(place)
        })
    }
}
