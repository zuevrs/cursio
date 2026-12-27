//! Only a built-in symbol key crosses the disk boundary.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Choice {
    Initials,
    Star,
    Bot,
    Book,
    Shield,
    Bolt,
}

impl Choice {
    pub(super) const ALL: [Self; 6] = [Self::Initials, Self::Star, Self::Bot, Self::Book, Self::Shield, Self::Bolt];

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Initials => "initials",
            Self::Star => "star",
            Self::Bot => "bot",
            Self::Book => "book",
            Self::Shield => "shield",
            Self::Bolt => "bolt",
        }
    }

    pub(super) fn read(bytes: &[u8]) -> Self {
        Self::ALL.into_iter().find(|choice| choice.key().as_bytes() == bytes).unwrap_or(Self::Initials)
    }
}

fn bounded(source: impl std::io::Read) -> std::io::Result<Vec<u8>> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    source.take(32).read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
fn load(source: impl std::io::Read) -> std::io::Result<Choice> {
    bounded(source).map(|bytes| Choice::read(&bytes))
}

// Missing, explicit initials and an unrecognized manual edit all render
// alike. Keep the actual record for comparison while the menu is open.
pub(super) fn record(path: &std::path::Path) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::{Error, ErrorKind};
    let metadata = match path.symlink_metadata() {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !metadata.is_file() || metadata.len() >= 32 {
        return Err(Error::from(ErrorKind::InvalidData));
    }
    let bytes = bounded(std::fs::File::open(path)?)?;
    if bytes.len() as u64 != metadata.len() {
        return Err(Error::from(ErrorKind::InvalidData));
    }
    Ok(Some(bytes))
}

pub(super) fn stored(path: &std::path::Path) -> std::io::Result<Choice> {
    Ok(Choice::read(record(path)?.as_deref().unwrap_or_default()))
}

pub(super) fn can_apply<T: Eq>(active: Option<u64>, opened: u64, current: T, shown: T) -> bool {
    active == Some(opened) && current == shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_does_not_hide_a_concurrent_manual_edit() {
        let path = std::env::temp_dir().join(format!("avatar-manual-{}", std::process::id()));
        let absent = record(&path).unwrap();
        std::fs::write(&path, b"custom").unwrap();
        let opened = record(&path).unwrap();
        assert_ne!(absent, opened);
        assert_eq!(stored(&path).unwrap(), Choice::Initials);
        std::fs::write(&path, b"another").unwrap();
        assert!(!can_apply(Some(2), 2, record(&path).unwrap(), opened));
        std::fs::write(&path, [0; 4096]).unwrap();
        assert!(record(&path).is_err());
        std::fs::write(&path, Choice::Star.key()).unwrap();
        assert_eq!(stored(&path).unwrap(), Choice::Star);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn different_assistants_and_external_replacement() {
        let dir = std::env::temp_dir().join(format!("avatar-check-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let a = dir.join("a");
        let b = dir.join("b");
        let opened = stored(&a).unwrap();
        std::fs::write(&b, Choice::Book.key()).unwrap();
        assert_eq!(stored(&a).unwrap(), opened);
        std::fs::write(&a, Choice::Bot.key()).unwrap();
        assert!(!can_apply(Some(1), 1, stored(&a).unwrap(), opened));
        assert_eq!(stored(&b).unwrap(), Choice::Book);
        assert!(stored(&a.join("nested")).is_err());
        std::fs::remove_file(a).unwrap();
        std::fs::remove_file(b).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn deleted_changed_and_superseded_selections_are_refused() {
        let choice = Choice::Book;
        assert!(can_apply(Some(4), 4, choice, choice));
        assert!(!can_apply(None, 4, choice, choice));
        assert!(!can_apply(Some(5), 4, choice, choice));
        assert!(!can_apply(Some(4), 4, Choice::Initials, choice));
    }

    #[test]
    fn every_pick_survives_reload() {
        for pick in Choice::ALL {
            assert_eq!(load(pick.key().as_bytes()).unwrap(), pick);
        }
    }

    #[test]
    fn damaged_or_external_references_are_never_pictures() {
        for bytes in [b"".as_slice(), b"../photo", b"https://example.org", b"star\0", b"\xff"] {
            assert_eq!(load(bytes).unwrap(), Choice::Initials);
        }
    }

    #[test]
    fn a_bad_record_cannot_force_an_unbounded_read() {
        let mut bytes = [b'a'; 1024].as_slice();
        assert_eq!(load(&mut bytes).unwrap(), Choice::Initials);
        assert!(bytes.len() > 900);
    }
}
