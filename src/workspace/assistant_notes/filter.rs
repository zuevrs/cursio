#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Filter {
    #[default]
    All,
    Proposed,
    Saved,
    Required,
    Optional,
}

impl Filter {
    pub(super) fn matches(self, proposed: bool, required: bool, query: &str, text: &str, title: &str) -> bool {
        let included = match self {
            Self::All => true,
            Self::Proposed => proposed,
            Self::Saved => !proposed,
            Self::Required => !proposed && required,
            Self::Optional => !proposed && !required,
        };
        included && (query.is_empty() || text.to_lowercase().contains(query) || title.to_lowercase().contains(query))
    }
}

#[cfg(test)]
mod tests {
    use super::Filter::*;

    #[test]
    fn proposals_are_never_saved_rules() {
        for required in [true, false] {
            for filter in [All, Proposed, Saved, Required, Optional] {
                assert_eq!(filter.matches(true, required, "", "", ""), matches!(filter, All | Proposed));
            }
        }
    }

    #[test]
    fn search_intersects_scope_and_can_find_a_source() {
        assert!(Optional.matches(false, false, "über", "", "ÜBER"));
        assert!(!Required.matches(false, false, "über", "", "ÜBER"));
        assert!(Required.matches(false, true, "zip", "ZIP", ""));
        assert!(!Saved.matches(false, true, "zip", "tar", ""));
    }
}
