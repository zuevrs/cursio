use std::collections::BTreeMap;

/// Model ids belong to the agent that offered them. Remember even a typed id, but never offer it to a different agent on a switch.
pub(super) fn switch_model(aside: &mut BTreeMap<String, String>, model: &mut String, from: &str, to: &str) {
    if from != to {
        aside.insert(from.to_string(), std::mem::take(model));
        *model = aside.remove(to).unwrap_or_default();
    }
}

/// Prefer a complete model id over a partial match earlier in the provider list.
pub(super) fn initial_pick<'a>(ids: impl Iterator<Item = &'a str>, query: &str) -> usize {
    let query = query.trim();
    if query.is_empty() {
        return 0;
    }
    ids.enumerate().find_map(|(at, id)| (id == query).then_some(at)).unwrap_or(0)
}

/// Only persist absolute, representable directories. Resolve aliases before comparing grants.
pub(super) fn local_folder(path: &std::path::Path) -> Option<std::path::PathBuf> {
    if !path.is_absolute() {
        return None;
    }
    let candidate = path.to_owned();
    crate::os_fs::asked_in_time("folder", path, move || {
        let real = crate::os_fs::canonical(candidate).ok()?;
        real.to_str()?;
        real.is_dir().then_some(real)
    })?
}

/// Only automatic suggestions use this filter. A person can still pick an arbitrary directory.
pub(super) fn suggest(path: &std::path::Path, temporary: &std::path::Path) -> bool {
    if !path.is_absolute() || path.parent().is_none() {
        return false;
    }
    if path.starts_with(temporary) {
        return false;
    }
    #[cfg(unix)]
    if path.starts_with("/tmp") || path.starts_with("/private/tmp")
        || path.starts_with("/var/folders") || path.starts_with("/private/var/folders")
    {
        return false;
    }
    !path.ancestors().any(|dir| {
        let Some(name) = dir.file_name().and_then(|part| part.to_str()) else { return false };
        let name = name.to_ascii_lowercase();
        matches!(name.as_str(), "scratch" | ".scratch" | ".tmp" | "test" | "tests" | "testdata" | "fixtures")
            || name.starts_with("cursio-test-") || name.starts_with("cursio-scratch-")
            || name.starts_with("test-") || name.starts_with("scratch-")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scratch_roots_are_not_suggested_and_explicit_picks_are_independent() {
        let temporary = std::env::temp_dir();
        for path in ["cursio-example-123-45", "scratch-17/repo", "test-run/sub", "cursio-pages-12-34/sub", "repo/tests/sample"] {
            assert!(!suggest(&temporary.join(path), &temporary));
        }
        let here = std::path::Path::new(file!()).canonicalize().unwrap();
        let folder = here.parent().unwrap();
        let root = here.ancestors().last().unwrap().join("Projects");
        assert!(suggest(&root.join("contest"), &temporary));
        assert!(!suggest(&root.join("tests/fixture"), &temporary));
        assert!(!suggest(&root.join("scratch/child"), &temporary));
        assert!(!suggest(&root.join("test-run/repo"), &temporary));
        assert!(!suggest(&root.join("prototype"), &root));
        assert_eq!(local_folder(folder).as_deref(), Some(folder));
    }

    #[test]
    fn invalid_answers_can_be_retried_without_using_the_process_directory() {
        let file = std::path::Path::new(file!()).canonicalize().unwrap();
        let directory = file.parent().unwrap();
        for bad in [std::path::Path::new("."), file.as_path(), &file.join("missing")] {
            assert!(local_folder(bad).is_none());
            assert_eq!(local_folder(&directory.join(".")).as_deref(), Some(directory));
        }
    }

    #[test]
    fn switching_back_recovers_custom_ids_and_explicit_defaults() {
        let mut saved = BTreeMap::new();
        let mut model = String::from("private/model");
        switch_model(&mut saved, &mut model, "a", "b");
        assert!(model.is_empty());
        switch_model(&mut saved, &mut model, "b", "a");
        assert_eq!(model, "private/model");
        model.clear();
        switch_model(&mut saved, &mut model, "a", "b");
        switch_model(&mut saved, &mut model, "b", "a");
        assert!(model.is_empty());
    }

    #[test]
    fn exact_id_wins_over_a_prefix_and_fuzzy_search_starts_at_the_first_match() {
        let ids = ["api/pro", "api", "api/mini"];
        assert_eq!(initial_pick(ids.into_iter(), " api "), 1);
        assert_eq!(initial_pick(ids.into_iter(), "ap"), 0);
        assert_eq!(initial_pick(ids.into_iter(), " "), 0);
    }
}
