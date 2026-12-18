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

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::Path;

/// The place that a write to `config_file` reaches, as text that a record can keep: the same text for every name of the file, and another for any other file. None where it cannot be told.
pub fn identity(config_file: &Path) -> Option<String> {
    // A name that is not whole is read from where the program is now, as the writer reads it.
    let whole = std::path::absolute(config_file).ok()?;
    // What is not there yet is below what is there: the folder that exists is asked, and the names under it are put back as they were said.
    let mut missing: Vec<&OsStr> = Vec::new();
    let mut at: &Path = &whole;
    let mut place = loop {
        match crate::os_fs::canonical(at) {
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

/// Whether `record`, what a transfer kept for taking it back, was made for `config_file`: the place it names is the place that `config_file` reaches now. A record that names none is for no file.
/// One kept by an earlier Cursio has only the path that the window had then (`config`), which names a place where it is a whole path and none where it is not.
pub fn belongs_to(record: &serde_json::Value, config_file: &Path) -> bool {
    let Some(here) = identity(config_file) else { return false };
    let named = match record.get("target") {
        Some(target) => target.as_str().map(str::to_string),
        None => record.get("config").and_then(serde_json::Value::as_str).filter(|path| Path::new(path).is_absolute()).and_then(|path| identity(Path::new(path))),
    };
    named.is_some_and(|named| crate::os_fs::same_place(Path::new(&named), Path::new(&here)))
}
