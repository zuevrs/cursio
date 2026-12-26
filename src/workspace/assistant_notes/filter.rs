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
    pub(super) fn matches_topic(self, proposed: bool, required: bool, query: &str, text: &str, title: &str, topic: Option<&str>) -> bool {
        let term = if !query.is_empty() && topic.is_some_and(|name| name.to_lowercase().contains(query)) { "" } else { query };
        self.matches(proposed, required, term, text, title)
    }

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
    fn finding_a_topic_still_respects_the_selected_scope() {
        assert!(Required.matches_topic(false, true, "über", "", "", Some("Überblick")));
        assert!(!Required.matches_topic(true, true, "über", "", "", Some("Überblick")));
        assert!(!Required.matches_topic(false, true, "über", "", "", None));
    }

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
