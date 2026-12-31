/// A native dialog outlives the list that launched it. Both the form and its
/// latest choice must still match when the system eventually replies.
#[derive(Default)]
pub(super) struct FolderRequest(u64);

impl FolderRequest {
    pub(super) fn invalidate(&mut self) {
        self.0 = self.0.wrapping_add(1);
    }

    pub(super) fn begin<T>(&mut self, owner: T) -> (T, u64) {
        self.invalidate();
        (owner, self.0)
    }

    pub(super) fn accepts<T: Eq>(&self, owner: T, request: (T, u64)) -> bool {
        request == (owner, self.0)
    }
}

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

use std::path::PathBuf;

/// Only the visible selection enters Fields. A personal set stays on this
/// form while the user tries a single Project, even if the set is empty.
#[derive(Default)]
pub(super) enum Selection {
    #[default]
    Single,
    Multiple,
    Paused(Vec<PathBuf>),
}

impl Selection {
    pub(super) fn multiple(&self) -> bool {
        matches!(self, Self::Multiple)
    }

    pub(super) fn change_scope(&mut self, folders: &mut Vec<PathBuf>, project: bool) {
        if project && self.multiple() {
            let first = folders.first().cloned().into_iter().collect();
            *self = Self::Paused(std::mem::replace(folders, first));
        } else if !project && let Self::Paused(saved) = self {
            *folders = std::mem::take(saved);
            *self = Self::Multiple;
        }
    }
}

/// The draft owns its selection. A single pick replaces it, a tick changes only that grant.
pub(super) fn pick(selected: &mut Vec<std::path::PathBuf>, folder: std::path::PathBuf, single: bool) {
    if single {
        *selected = vec![folder];
    } else if selected.contains(&folder) {
        selected.retain(|have| *have != folder);
    } else {
        selected.push(folder);
    }
}

pub(super) fn project_rows(
    mut folders: Vec<std::path::PathBuf>,
    allowed: &[std::path::PathBuf],
    private: impl Fn(&std::path::Path) -> bool,
) -> Vec<std::path::PathBuf> {
    // A listed Project is selectable even on a temporary volume. Listing grants no access.
    folders.retain(|folder| !private(folder));
    for folder in allowed {
        if !folders.contains(folder) {
            folders.push(folder.clone());
        }
    }
    folders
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
    ordinary_project(path)
}

/// An active listed Project can live on a temporary volume, including a mounted workspace.
pub(super) fn ordinary_project(path: &std::path::Path) -> bool {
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
    fn temporary_project_choices_do_not_replace_personal_grants() {
        let mut mode = Selection::Multiple;
        for original in [vec![PathBuf::from("east"), PathBuf::from("west")], vec![]] {
            let mut selected = original.clone();
            for _ in 0..2 {
                mode.change_scope(&mut selected, true);
                assert_eq!(selected, original[..original.len().min(1)]);
                pick(&mut selected, PathBuf::from("elsewhere"), !mode.multiple());
                mode.change_scope(&mut selected, true);
                assert_eq!(selected, [PathBuf::from("elsewhere")]);
                mode.change_scope(&mut selected, false);
                assert!(mode.multiple());
                assert_eq!(selected, original);
            }
        }
        let mut single = Selection::Single;
        let mut selected = Vec::new();
        single.change_scope(&mut selected, true);
        pick(&mut selected, PathBuf::from("chosen"), true);
        single.change_scope(&mut selected, false);
        assert_eq!(selected, [PathBuf::from("chosen")]);
    }

    #[test]
    fn changing_one_grant_keeps_its_namesake_and_other_drafts() {
        let east = std::path::PathBuf::from("east/shared");
        let west = std::path::PathBuf::from("west/shared");
        let mut selected = vec![east.clone()];
        let other = selected.clone();
        pick(&mut selected, west.clone(), false);
        assert_eq!(selected, [east.clone(), west.clone()]);
        pick(&mut selected, east.clone(), false);
        assert_eq!(selected, [west]);
        pick(&mut selected, east, true);
        assert_eq!(selected, other);
    }

    #[test]
    fn only_the_current_dialog_can_finish_a_folder_choice() {
        let mut first = FolderRequest::default();
        let mut second = FolderRequest::default();
        let old = first.begin(1);
        let other = second.begin(2);
        assert!(!second.accepts(2, old));
        first.invalidate();
        assert!(!first.accepts(1, old));
        let cancelled = first.begin(1);
        let retry = first.begin(1);
        assert!(!first.accepts(1, cancelled));
        assert!(first.accepts(1, retry));
        assert!(second.accepts(2, other));
    }

    #[test]
    fn temporary_projects_keep_their_indices_and_grants_stay_local_to_the_form() {
        let temp = std::env::temp_dir();
        let known = [temp.join("scratch/repo"), temp.join("private"), temp.join("tests/example")];
        let saved = temp.join("away");
        let rows = || project_rows(known.to_vec(), &[], |path| path == known[1]);
        assert_eq!(rows(), [known[0].clone(), known[2].clone()]);
        assert!(!ordinary_project(&known[0]));
        assert!(!ordinary_project(&known[2]));
        assert!(rows().iter().all(|path| !suggest(path, &temp)));
        let edit = project_rows(known.to_vec(), &[known[2].clone(), saved.clone()], |path| path == known[1]);
        assert_eq!(edit, [known[0].clone(), known[2].clone(), saved.clone()]);
        assert!(!rows().contains(&saved));
    }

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

/// Only restore the saved grants when returning to their own Computer.
/// A different host always starts with an empty folder choice.
pub(super) fn folders_for(host: &str, saved: Option<&crate::assistants::record::Assistant>) -> Vec<PathBuf> {
    saved.filter(|one| one.host == host).map(|one| super::Fields::of(one).folders).unwrap_or_default()
}

pub(super) fn destination_error(host: &str, folders: &[PathBuf], machines: &[crate::config::MachineConfig]) -> Option<String> {
    use crate::assistants::remote::RemoteFault;
    if host.is_empty() { return None }
    let mut matching = machines.iter().filter(|machine| machine.name == host);
    if !matching.next().is_some_and(|machine| crate::remote::is_place(&machine.host)) || matching.next().is_some() {
        return Some(RemoteFault::UnconfiguredMachine.to_string());
    }
    if !matches!(folders, [path] if path.to_str().is_some_and(super::logic::valid_remote_folder)) {
        return Some(RemoteFault::NoRemoteFolder.to_string());
    }
    None
}
