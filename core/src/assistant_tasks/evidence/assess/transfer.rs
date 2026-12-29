//! A rename is one reviewed row but two independent preimages. Publish the
//! destination before removing the source, including on interrupted retries.
use crate::gitops::Kind;
use std::collections::BTreeSet;

pub(super) fn manifest<'a>(
    reviewed: &[String],
    changes: impl Iterator<Item = (&'a str, Option<&'a str>, Kind)>,
    allowed: impl Fn(&str) -> bool,
    missing: impl Fn(&str) -> bool,
) -> Option<Vec<String>> {
    let mut names = BTreeSet::new();
    let mut paths = Vec::new();
    let mut removals = Vec::new();
    for (path, old, kind) in changes {
        if reviewed.get(paths.len())? != path || !allowed(path) || !names.insert(path.to_lowercase()) {
            return None;
        }
        paths.push(path.to_owned());
        match (kind, old) {
            (Kind::Renamed, Some(source)) if allowed(source) && names.insert(source.to_lowercase()) && missing(source) => {
                removals.push(source.to_owned());
            }
            (Kind::Added | Kind::Modified | Kind::Deleted, None) => {}
            _ => return None,
        }
    }
    if paths.is_empty() || paths.len() != reviewed.len() {
        return None;
    }
    paths.extend(removals);
    Some(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_reviewed_rename_can_consume_a_missing_source() {
        let reviewed = ["pkg/next".to_string()];
        let allowed = |path: &str| path.starts_with("pkg/");
        let paths = |kind, source: &'static str, absent| {
            manifest(&reviewed, [("pkg/next", Some(source), kind)].into_iter(), allowed, |_| absent)
        };
        assert_eq!(paths(Kind::Renamed, "pkg/old", true).unwrap(), ["pkg/next", "pkg/old"]);
        assert!(paths(Kind::Renamed, "pkg/old", false).is_none());
        assert!(paths(Kind::Renamed, "sibling/old", true).is_none());
        assert!(paths(Kind::Renamed, "pkg/Next", true).is_none());
        assert!(paths(Kind::Copied, "pkg/old", true).is_none());
        let overlap = [("pkg/next", Some("pkg/old"), Kind::Renamed), ("pkg/old", None, Kind::Added)];
        let both = ["pkg/next".to_string(), "pkg/old".to_string()];
        assert!(manifest(&both, overlap.into_iter(), allowed, |_| true).is_none());
        assert!(manifest(&both, overlap[..1].iter().copied(), allowed, |_| true).is_none());
    }
}
