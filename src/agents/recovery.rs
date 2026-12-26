pub(crate) mod login;
mod steps;

pub(crate) use steps::{Run, active, begin, recorded};
use std::io;
use std::path::Path;

fn restore(path: &Path, expected: &str, old: &str) -> io::Result<()> {
    crate::atomic_file::write_checked(path, old.as_bytes(), crate::atomic_file::PRIVATE, |target| {
        steps::unchanged(target, expected)
    })
}

/// A vendor may have added settings beside a newly created hook section.
/// Only subtract whole, unchanged keys. A change inside a key needs review.
fn keep_additions(path: &Path, installed: &str) -> io::Result<()> {
    use serde_json::Value;
    let conflict = || io::Error::from(io::ErrorKind::InvalidData);
    if !path.symlink_metadata()?.is_file() {
        return Err(conflict());
    }
    let current = crate::os_fs::read_their_text(path)?;
    let Ok(Value::Object(added)) = serde_json::from_str(installed) else { return Err(conflict()) };
    let Ok(Value::Object(mut now)) = serde_json::from_str(&current) else { return Err(conflict()) };
    // Refuse ambiguous duplicate keys and values that would change on a JSON round trip.
    if crate::install::pretty(now.clone()).trim() != current.trim() {
        return Err(conflict());
    }
    if now.len() <= added.len() || added.iter().any(|(key, value)| now.get(key) != Some(value)) {
        return Err(conflict());
    }
    for key in added.keys() {
        if key != "version" {
            now.shift_remove(key);
        }
    }
    restore(path, &current, &crate::install::pretty(now))?;
    // The file belongs to the user now. Include its location in the result.
    Err(conflict())
}

pub(crate) fn recover(run: &Run) -> Vec<String> {
    run.undo(crate::install::hold, keep_additions, restore).into_iter().map(|path| tr_f!(
        "Check {file} before retrying. Review the Cursio hooks and keep your own changes.",
        file = crate::install::shown(&path)
    )).collect()
}
