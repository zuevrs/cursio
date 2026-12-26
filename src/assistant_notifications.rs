//! An assistant keeps its choices across renames, Projects and conversations.
//! Each switch has its own atomic file so simultaneous edits to different switches cannot overwrite one another.
use std::path::PathBuf;

pub use crate::notify::choices::Kind;

fn path(id: &str, kind: Option<Kind>) -> Option<PathBuf> {
    crate::assistants::id::AssistantId::parse(id)?;
    let key = match kind {
        None => "mute",
        Some(Kind::Approval) => "approval",
        Some(Kind::Completed) => "completed",
        Some(Kind::Failed) => "failed",
    };
    Some(crate::config::data_dir().join("assistant-notifications").join(id).join(key))
}

fn read(id: &str, kind: Option<Kind>) -> bool {
    let Some(file) = path(id, kind) else { return kind.is_some() };
    crate::notify::choices::value(kind, std::fs::read(file).as_deref().map_err(|error| error.kind()))
}

fn save(id: &str, kind: Option<Kind>, on: bool) -> Result<(), String> {
    let Some(file) = path(id, kind) else {
        return Err(tr!("That assistant is not there any more").to_string());
    };
    crate::atomic_file::write(&file, if on { b"1" } else { b"0" }, crate::atomic_file::PRIVATE)
        .map_err(|error| format!("{}: {}", tr!("Could not save notification settings"), crate::io_words::why(&error)))
}

pub fn muted(id: &str) -> bool {
    read(id, None)
}

/// The individual switch keeps its value while all notifications are muted.
pub fn enabled(id: &str, k: Kind) -> bool {
    read(id, Some(k))
}

pub fn set_muted(id: &str, on: bool) -> Result<(), String> {
    save(id, None, on)
}

pub fn set_enabled(id: &str, k: Kind, on: bool) -> Result<(), String> {
    save(id, Some(k), on)
}

pub(crate) fn allows(id: &str, kind: Option<Kind>) -> bool {
    crate::notify::choices::permits(kind, |key| read(id, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mute_preserves_choices_and_a_broken_switch_can_be_reset() {
        let a = "asst-1aa00000000000000000000000000001";
        let b = "asst-1aa00000000000000000000000000002";
        assert!(allows(a, Some(Kind::Approval)));
        set_enabled(a, Kind::Completed, false).unwrap();
        assert!(!allows(a, Some(Kind::Completed)));
        assert!(allows(b, Some(Kind::Completed)));
        set_muted(a, true).unwrap();
        assert!(enabled(a, Kind::Approval));
        assert!(!allows(a, None));
        assert!(!allows(a, Some(Kind::Approval)));
        set_muted(a, false).unwrap();
        assert!(allows(a, Some(Kind::Approval)));
        assert!(!allows(a, Some(Kind::Completed)));
        let file = path(a, Some(Kind::Failed)).unwrap();
        crate::atomic_file::write(&file, b"?", crate::atomic_file::PRIVATE).unwrap();
        assert!(!allows(a, Some(Kind::Failed)));
        set_enabled(a, Kind::Failed, true).unwrap();
        assert!(allows(a, Some(Kind::Failed)));
        assert!(set_muted("../", true).is_err());
    }
}
