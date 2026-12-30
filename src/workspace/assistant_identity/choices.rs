//! Only a built-in symbol or preset key crosses the disk boundary.
use super::bloub::{FINISHES, Preset};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Choice {
    Initials,
    Star,
    Bot,
    Book,
    Shield,
    Bolt,
    Bloub(Preset),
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
            Self::Bloub(preset) => preset.key(),
        }
    }

    // Map old keys in memory. Keep the original file for conflict detection
    // and only replace it after an explicit pick.
    pub(super) fn preset(self) -> Preset {
        match self {
            Self::Bloub(preset) => preset,
            Self::Initials => Preset::at(0, 7),
            Self::Star => Preset::at(2, 10),
            Self::Bot => Preset::at(3, 3),
            Self::Book => Preset::at(1, 3),
            Self::Shield => Preset::at(0, 11),
            Self::Bolt => Preset::at(3, 10),
        }
    }

    pub(super) fn read(bytes: &[u8]) -> Self {
        if let Some(preset) = std::str::from_utf8(bytes).ok().and_then(Preset::read) {
            return Self::Bloub(preset);
        }
        Self::ALL.into_iter().find(|choice| choice.key().as_bytes() == bytes).unwrap_or(Self::Initials)
    }
}

/// The popup keeps its ordinary outside click, Esc and focus restoration.
/// The arrow keys move within the grid, and Tab cycles finishes.
#[derive(Clone, Copy)]
pub(super) struct Picker {
    pub(super) finish: usize,
    pub(super) row: usize,
    pub(super) column: usize,
}

impl Picker {
    pub(super) fn new(current: Choice) -> Self {
        // Legacy keys still render their mapped picture, but no preset has been picked yet.
        let Choice::Bloub(preset) = current else { return Self { finish: 0, row: 1, column: 0 } };
        Self { finish: preset.finish(), row: 1 + preset.shape() / 7, column: preset.shape() % 7 }
    }

    pub(super) fn width(self) -> usize {
        if self.row == 0 { FINISHES } else { 7 }
    }

    pub(super) fn choice(self) -> Choice {
        Choice::Bloub(Preset::at(self.finish, (self.row - 1) * 7 + self.column))
    }

    pub(super) fn key(&mut self, key: &str, shift: bool) -> Option<Choice> {
        match key {
            "tab" => self.finish = (self.finish + if shift { FINISHES - 1 } else { 1 }) % FINISHES,
            "left" => self.column = (self.column + self.width() - 1) % self.width(),
            "right" => self.column = (self.column + 1) % self.width(),
            "up" => self.row = (self.row + 2) % 3,
            "down" => self.row = (self.row + 1) % 3,
            "enter" | "space" if self.row != 0 => return Some(self.choice()),
            "enter" | "space" => self.finish = self.column,
            _ => return None,
        }
        self.column = self.column.min(self.width() - 1);
        if self.row == 0 {
            if key == "tab" || key == "up" || key == "down" { self.column = self.finish }
            else { self.finish = self.column }
        }
        None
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

// Only absence permits an automatic picture. Keep even unknown records
// byte for byte for comparison while the menu is open.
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

#[cfg(test)]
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
        for finish in 0..super::super::bloub::FINISHES {
            for shape in 0..super::super::bloub::SHAPES {
                let pick = Choice::Bloub(Preset::at(finish, shape));
                assert!(pick.key().len() < 32);
                assert_eq!(load(pick.key().as_bytes()).unwrap(), pick);
            }
        }
        for pick in Choice::ALL {
            assert_eq!(load(pick.key().as_bytes()).unwrap(), pick);
        }
    }

    #[test]
    fn legacy_keys_open_at_the_first_preset_without_selecting_it() {
        for legacy in Choice::ALL {
            let current = Choice::read(legacy.key().as_bytes());
            let mut picker = Picker::new(current);
            assert_eq!((picker.finish, picker.row, picker.column), (0, 1, 0));
            assert_ne!(current, picker.choice());
            assert_eq!(picker.key("space", false), Some(Choice::Bloub(Preset::at(0, 0))));
        }
    }

    #[test]
    fn arrows_and_finish_switches_can_reach_only_the_56_presets() {
        let mut picker = Picker::new(Choice::Bloub(Preset::at(0, 0)));
        let mut keys = std::collections::HashSet::new();

        for _ in 0..FINISHES {
            for _ in 0..2 {
                for _ in 0..7 {
                    let choice = picker.key("enter", false).unwrap();
                    assert!(matches!(choice, Choice::Bloub(_)));
                    assert_eq!(Picker::new(choice).choice(), choice);
                    assert!(keys.insert(choice.key()));
                    picker.key("right", false);
                }
                picker.key("down", false);
            }
            assert!(picker.key("space", false).is_none());
            assert!(picker.key("tab", false).is_none());
            picker.key("down", false);
        }
        assert_eq!(keys.len(), FINISHES * super::super::bloub::SHAPES);
        assert!(picker.key("escape", false).is_none());
        picker.key("tab", true);
        assert_eq!(picker.finish, FINISHES - 1);
    }

    #[test]
    fn damaged_or_external_references_are_never_pictures() {
        for bytes in [b"".as_slice(), b"../photo", b"https://example.org", b"star\0", b"bloub:flat:cloud:work", b"bloub:plush:bad", b"bloub:flat:cloud\0", b"\xff"] {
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
