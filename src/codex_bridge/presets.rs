//! Realtime V3 advertises protocol ids. The ChatGPT account supplies its
//! own selectable subset and current preference. Neither V1 nor V2 defaults
//! describe a V3 call. Keep ids opaque and never use names as wire values.

#[path = "presets/session.rs"]
mod session;
pub(crate) use session::{Connection, Read, State, refresh, view};

fn identifier(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

pub(crate) fn supported<'a>(ids: impl Iterator<Item = Option<&'a str>>) -> Option<Vec<String>> {
    let mut list = Vec::new();
    for id in ids {
        let id = id?;
        if !identifier(id) || list.len() >= 128 || list.iter().any(|other: &String| other.eq_ignore_ascii_case(id)) {
            return None;
        }
        list.push(id.to_owned());
    }
    (!list.is_empty()).then_some(list)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Catalog {
    pub(crate) selected: String,
    pub(crate) voices: Vec<String>,
}

impl Catalog {
    pub(crate) fn read<'a>(v3: &[String], selected: &str, options: impl Iterator<Item = Option<&'a str>>) -> Option<Self> {
        let mut voices = supported(options)?;
        voices.retain(|voice| v3.contains(voice));
        if voices.is_empty() || (!selected.is_empty() && !identifier(selected)) { return None }
        Some(Self { selected: selected.to_owned(), voices })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_joint_choices_survive_and_no_default_is_inferred_from_order() {
        let live = supported([Some("river_8"), Some("north-2")].into_iter()).unwrap();
        let list = Catalog::read(&live, "", [Some("foreign"), Some("north-2")].into_iter()).unwrap();
        assert_eq!(list.voices, ["north-2"]);
        assert!(list.selected.is_empty());
        assert!(Catalog::read(&live, "foreign", [Some("foreign")].into_iter()).is_none());
    }

    #[test]
    fn reject_ambiguous_malformed_or_excessive_replies_as_a_unit() {
        for id in ["", " ", "hi\n", "../path", "a\u{202e}b", "x:y", "_", "🌫"] {
            assert!(supported([Some("ordinary"), Some(id)].into_iter()).is_none());
        }
        assert!(supported([Some("oak"), None].into_iter()).is_none());
        assert!(supported([Some("oak"), Some("Oak")].into_iter()).is_none());
        assert!(supported(std::iter::empty()).is_none());
        let many: Vec<_> = (0..256).map(|i| format!("id{i}")).collect();
        assert!(supported(many.iter().map(|s| Some(s.as_str()))).is_none());
    }
}
