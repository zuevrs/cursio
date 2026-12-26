//! An ordinary pane copy takes priority over the shared session copy, since
//! two windows of one session can have independent fields. After a server
//! restart a number and a profile alone do not prove the conversation.
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

pub(super) fn permits(path: &Path, session: Option<u64>, claim: impl FnOnce(&Path, &[u8]) -> bool) -> bool {
    let stamp = path.with_extension("conversation");
    match fs::symlink_metadata(&stamp) {
        Ok(meta) if meta.is_file() && meta.len() == 8 => {
            session.is_some_and(|id| fs::read(&stamp).is_ok_and(|bytes| bytes == id.to_le_bytes()))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            // Older versions have no stamp. Keep their original read order
            // and bind the pane only once a named field is saved.
            session.is_none_or(|id| claim(&stamp, &id.to_le_bytes()))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reusing_a_pane_does_not_authorize_another_session_or_a_late_clear() {
        let dir = std::env::temp_dir().join(format!("draft-conversation-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let pane = dir.join("left.draft");
        let stamp = pane.with_extension("conversation");
        let claim = |path: &Path, bytes: &[u8]| {
            use std::io::Write;
            fs::File::create_new(path).and_then(|mut file| file.write_all(bytes)).is_ok()
        };
        fs::write(&pane, "older composer").unwrap();
        assert!(permits(&pane, Some(93), claim));
        assert!(permits(&pane, Some(93), claim));
        assert!(!permits(&pane, None, claim));
        assert!(!permits(&pane, Some(37), claim));
        fs::write(&stamp, [1, 2, 3]).unwrap();
        assert!(!permits(&pane, Some(93), claim));
        assert_eq!(fs::read_to_string(&pane).unwrap(), "older composer");
        fs::remove_file(&stamp).unwrap();
        assert!(!permits(&pane, Some(37), |_, _| false));
        assert!(permits(&pane, Some(37), claim));
        assert!(!permits(&pane, Some(93), claim));
        fs::remove_dir_all(dir).unwrap();
    }
}
