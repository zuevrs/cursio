//! Ownership is a routing hint. A match never grants access to a Project.
use super::{id::{AssistantId, ProjectId}, record::Assistant};
use std::path::Path;
use std::collections::BTreeSet;
use std::cmp::Reverse;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouteDecision {
    None,
    Matched(AssistantId),
    Ambiguous(Vec<AssistantId>),
}

pub struct Candidate<'a> {
    pub owner: &'a AssistantId,
    /// Absent or empty means the entire Project. Invalid entries never broaden a scope.
    pub paths: Option<&'a [String]>,
}

fn relative(raw: &str) -> Option<String> {
    if raw.len() > 4096 || raw.contains(':') || raw.chars().any(char::is_control) { return None }
    let path = raw.replace('\\', "/");
    let path = path.strip_prefix("./").unwrap_or(&path);
    (!path.split('/').any(|piece| matches!(piece, "" | "." | ".."))).then(|| path.to_owned())
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Fit {
    scoped: bool,
    exact: bool,
    prefix: usize,
    literals: usize,
    recursive: Reverse<usize>,
    stars: Reverse<usize>,
    questions: Reverse<usize>,
}

fn fit(pattern: &str, path: &str) -> Option<Fit> {
    if pattern.len() > 512 { return None }
    let directory = pattern.ends_with(['/', '\\']);
    let mut glob = relative(if directory { &pattern[..pattern.len()-1] } else { pattern })?;
    if directory { glob.push_str("/**"); }
    if glob.split('/').any(|part| part.contains("**") && part != "**") { return None }
    let below = !glob.contains(['*', '?']) && path.strip_prefix(&glob).is_some_and(|tail| tail.starts_with('/'));
    if !below && !crate::schedule::glob_matches(&glob, path) && glob.strip_suffix("/**") != Some(path) { return None }
    let prefix = glob.split('/').take_while(|part| !part.contains(['*', '?'])).count();
    Some(Fit {
        scoped: true, exact: glob == path, prefix,
        // Separators in a recursive wildcard add no literal constraint.
        literals: glob.chars().filter(|c| !matches!(c, '*' | '?' | '/')).count(),
        recursive: Reverse(glob.matches("**").count()),
        stars: Reverse(glob.matches('*').count()),
        questions: Reverse(glob.matches('?').count()),
    })
}

/// Only a unique best fit may be used without a manual choice.
pub fn route_for_path<'a>(raw: &str, candidates: &[Candidate<'a>]) -> Option<&'a AssistantId> {
    let RouteDecision::Matched(id) = decide(raw, candidates) else { return None };
    candidates.iter().find(|c| *c.owner == id).map(|c| c.owner)
}

pub fn decide(raw: &str, candidates: &[Candidate<'_>]) -> RouteDecision {
    let Some(path) = relative(raw).filter(|path| !path.contains(['*', '?'])) else { return RouteDecision::None };
    let mut best = None;
    let mut winners = BTreeSet::new();
    for candidate in candidates {
        let rank = match candidate.paths {
            None | Some([]) => Fit {
                scoped: false, exact: false, prefix: 0, literals: 0,
                recursive: Reverse(0), stars: Reverse(0), questions: Reverse(0),
            },
            Some(paths) => {
                let Some(rank) = paths.iter().filter_map(|pattern| fit(pattern, &path)).max() else { continue };
                rank
            }
        };
        if best.as_ref().is_none_or(|old| rank > *old) {
            winners.clear();
            best = Some(rank);
        } else if best.as_ref() != Some(&rank) { continue }
        winners.insert(candidate.owner.clone());
    }
    decision(winners)
}

fn decision(mut winners: BTreeSet<AssistantId>) -> RouteDecision {
    match winners.len() {
        0 => RouteDecision::None,
        1 => RouteDecision::Matched(winners.pop_first().unwrap()),
        _ => RouteDecision::Ambiguous(winners.into_iter().collect()),
    }
}

// For a new file, check the nearest existing parent. Never follow a link,
// even a dangling one, or cross into a nested Project on the way there.
fn permits(one: &Assistant, project: &ProjectId, path: &str, paused: bool) -> bool {
    if paused || !one.is_active() || !one.host.is_empty() || one.scope.project().is_some_and(|p| p != project) { return false }
    let Some(place) = one.allowed.iter().find(|a| &a.project == project) else { return false };
    let mut dir = Path::new(&place.root).to_owned();
    if !one.check_use("", &dir).is_ok_and(|at| &at.project == project && at.root == dir) { return false }
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        let next = dir.join(part);
        match std::fs::symlink_metadata(&next) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Ok(meta) if meta.is_dir() => dir = next,
            Ok(meta) if meta.is_file() && parts.peek().is_none() => break,
            _ => return false,
        }
    }
    one.check_use("", &dir).is_ok_and(|allowed| &allowed.project == project && allowed.folder == dir)
}

pub fn for_project<'a>(project: &ProjectId, path: &str, people: impl Iterator<Item = &'a Assistant>) -> RouteDecision {
    route_paths(people, project, &[path])
}

/// Rank each distinct file separately. A tie on one file can be resolved by
/// another, but split ownership needs a choice even if one folder has more files.
pub fn route_paths<'a>(assistants: impl IntoIterator<Item = &'a Assistant>, project: &ProjectId, paths: &[&str]) -> RouteDecision {
    let active = assistants.into_iter().filter(|one| !crate::assistant_availability::paused(one.id.as_str()));
    ranked_paths(active, project, paths)
}

fn ranked_paths<'a>(assistants: impl Iterator<Item = &'a Assistant>, project: &ProjectId, paths: &[&str]) -> RouteDecision {
    let Some(paths) = paths.iter().map(|raw| relative(raw).filter(|p| !p.contains(['*', '?'])))
        .collect::<Option<BTreeSet<_>>>() else { return RouteDecision::None };
    if paths.is_empty() { return RouteDecision::None }
    let rows = assistants.filter(|one| paths.iter().all(|path| permits(one, project, path, false)))
        .filter_map(|one| Some((&one.id, one.bot_settings().ok()?.route_paths))).collect::<Vec<_>>();
    let candidates = rows.iter().map(|(owner, paths)| Candidate { owner, paths: Some(paths) }).collect::<Vec<_>>();
    let mut any = BTreeSet::new();
    let mut common = BTreeSet::new();
    for path in paths {
        let winners = match decide(&path, &candidates) {
            RouteDecision::None => return RouteDecision::None,
            RouteDecision::Matched(id) => vec![id],
            RouteDecision::Ambiguous(ids) => ids,
        };
        if any.is_empty() { common.extend(winners.iter().cloned()); }
        else { common.retain(|id| winners.contains(id)); }
        any.extend(winners);
    }
    decision(if common.is_empty() { any } else { common })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeerFailure { Missing, Paused, Project, Ambiguous, InvalidPath, NoOwner, SelfRequest }

fn named(one: &Assistant, raw: &str) -> bool {
    match AssistantId::parse(raw) {
        Some(id) => one.id == id,
        None => super::names::key(&one.name) == super::names::typed_key(raw),
    }
}

/// Diagnose a directed request only after authorizing the sender. Never
/// disclose names, folders or bindings belonging to a different Project.
pub fn directed<'a>(people: &'a [Assistant], sender: &AssistantId, project: &ProjectId, root: &Path,
    name: Option<&str>, path: Option<&str>) -> Result<&'a Assistant, PeerFailure>
{
    use PeerFailure::*;
    let here = |one: &Assistant| one.host.is_empty() && one.allowed.iter().any(|a| &a.project == project)
        && one.check_use("", root).is_ok_and(|at| &at.project == project);
    if let (Some(raw), None) = (name, path) {
        let matches = people.iter().filter(|one| one.is_active() && named(one, raw));
        let mut found = matches.clone().filter(|one| here(one));
        let Some(one) = found.next() else {
            return Err(if matches.count() == 0 { Missing } else { Project })
        };
        if found.next().is_some() { return Err(Ambiguous) }
        if &one.id == sender { return Err(SelfRequest) }
        if crate::assistant_availability::paused(one.id.as_str()) { return Err(Paused) }
        return Ok(one)
    }
    let (None, Some(path)) = (name, path) else { return Err(InvalidPath) };
    if relative(path).is_none_or(|p| p.contains(['*', '?'])) { return Err(InvalidPath) }
    let (paused, active): (Vec<_>, Vec<_>) = people.iter().filter(|one| &one.id != sender && one.is_active() && here(one))
        .partition(|one| crate::assistant_availability::paused(one.id.as_str()));
    match ranked_paths(active.iter().copied(), project, &[path]) {
        RouteDecision::Matched(id) => active.into_iter().find(|one| one.id == id).ok_or(Missing),
        RouteDecision::Ambiguous(_) => Err(Ambiguous),
        // Paused owners can explain an unavailable route, never receive it.
        RouteDecision::None if ranked_paths(paused.into_iter(), project, &[path]) != RouteDecision::None => Err(Paused),
        RouteDecision::None => Err(NoOwner),
    }
}

pub fn save_paths(store: &super::store::Store, opened: &Assistant, paths: Vec<String>) -> Result<(), super::Fault> {
    if paths.len() > 64 || paths.iter().any(|p| p.len() > 512 || relative(p.strip_suffix('/').unwrap_or(p)).is_none()
        || p.replace('\\', "/").split('/').any(|part| part.contains("**") && part != "**")) {
        return Err(super::Fault::Text(tr!("Use paths relative to the Project.").into()));
    }
    super::connectors::save_setting(store, opened, "route_paths", serde_json::json!(paths))
}

/// Never resolve an ambiguous name or fall back from an invalid explicit target.
pub fn peer<'a>(eligible: &[&'a super::record::Assistant], name: Option<&str>, path: Option<&str>)
    -> Option<&'a super::record::Assistant>
{
    if let (Some(raw), None) = (name, path) {
        let mut found = eligible.iter().copied().filter(|one| named(one, raw));
        let one = found.next()?;
        return found.next().is_none().then_some(one)
    }
    if name.is_some() { return None }
    // The CLI has already limited the roster to the caller's Project. It
    // doesn't pass that id here. Require agreement across all possible roots.
    let projects = eligible.first()?.allowed.iter().map(|a| &a.project)
        .filter(|project| eligible.iter().all(|one| one.allowed.iter().any(|a| &a.project == *project)));
    let mut selected = None;
    for project in projects {
        let RouteDecision::Matched(id) = for_project(project, path?, eligible.iter().copied()) else { return None };
        if selected.as_ref().is_some_and(|previous| *previous != id) { return None }
        selected = Some(id);
    }
    let id = selected?;
    eligible.iter().copied().find(|one| one.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_then_deep_then_restricted_then_wide() {
        let ids = (1..=5).map(|n| AssistantId::parse(&format!("asst-{n:032x}")).unwrap()).collect::<Vec<_>>();
        let patterns = ["apps/**", "apps/web/**", "apps/web/*.rs", "apps/web/demo.rs"].map(|p| vec![p.to_owned()]);
        let mut choices = vec![Candidate { owner: &ids[0], paths: None }];
        for (index, paths) in patterns.iter().enumerate() {
            choices.push(Candidate { owner: &ids[index + 1], paths: Some(paths) });
            assert_eq!(route_for_path(r".\apps\web\demo.rs", &choices), Some(&ids[index + 1]));
        }
        assert_eq!(route_for_path("apps/web/sub/demo.rs", &choices), Some(&ids[2]));
        assert_eq!(route_for_path("apps/website/demo.rs", &choices), Some(&ids[1]));
        assert_eq!(route_for_path("src/demo.rs", &choices), Some(&ids[0]));
        assert_eq!(route_for_path("apps/web", &choices), Some(&ids[2]));
    }

    #[test]
    fn recursive_segments_do_not_outrank_a_single_directory() {
        let path = "docs/index.md";
        let score = |glob| fit(glob, path).unwrap();
        assert!(score("docs/*.md") > score("docs/**/*.md"));
        assert!(score("docs/?????.md") > score("docs/*.md"));
        assert!(score("docs/index.md") > score("docs/?????.md"));
        assert!(score("docs/") > score("**/index.md"));
    }

    #[test]
    fn manual_ties_and_no_fallback_from_malformed_paths() {
        let a = AssistantId::parse(&format!("asst-{:032x}", 1)).unwrap();
        let b = AssistantId::parse(&format!("asst-{:032x}", 2)).unwrap();
        let paths = ["../**".into(), "src/screen/**".into()];
        let mut choices = [&b, &a].map(|owner| Candidate { owner, paths: Some(&paths) });
        for _ in 0..2 {
            // Equal specificity now leaves the choice with the owner, independent of order.
            assert_eq!(decide("src/screen/a", &choices), RouteDecision::Ambiguous(vec![a.clone(), b.clone()]));
            assert_eq!(route_for_path("src/screen/a", &choices), None);
            assert_eq!(route_for_path("src/other", &choices), None);
            choices.reverse();
        }
        for bad in ["", "../a", "C:\\src", "/src", "src/./a", "a//b", "src/*"] {
            assert_eq!(route_for_path(bad, &[Candidate { owner: &a, paths: None }]), None);
        }
    }

    #[test]
    fn directory_prefix_is_segment_bound_and_scope_is_live() {
        use crate::assistants::fixtures::{personal, place, store_at};
        let file = place("route-scope");
        let store = store_at(&file);
        let id = store.create(personal("Guide")).unwrap();
        let root = file.parent().unwrap().join("project");
        std::fs::create_dir_all(&root).unwrap();
        let place = store.allow_folder(&id, 1, &root).unwrap();
        let snap = store.inspect();
        let one = snap.get(&id).unwrap();
        save_paths(&store, one, vec!["core/src/".into(), "docs/*.md".into()]).unwrap();
        let snap = store.inspect();
        let mut one = snap.get(&id).unwrap().clone();
        assert_eq!(route_paths([&one], &place.project, &["core/src/test.rs"]), RouteDecision::Matched(id.clone()));
        assert_eq!(route_paths([&one], &place.project, &["core/srcx/test.rs"]), RouteDecision::None);
        assert!(save_paths(&store, &one, vec!["../other".into()]).is_err());
        assert_eq!(store.inspect().get(&id), Some(&one));
        assert!(fit("docs", "docs/nested/page.md").is_some());
        assert!(fit("docs", "docstring/page.md").is_none());
        assert!(permits(&one, &place.project, "docs/page.md", false));
        assert!(!permits(&one, &place.project, "docs/page.md", true));
        assert!(!permits(&one, &ProjectId::of("", &root.join("other")), "a", false));
        #[cfg(unix)] {
            std::os::unix::fs::symlink(file.parent().unwrap(), root.join("docs")).unwrap();
            assert!(!permits(&one, &place.project, "docs/page.md", false));
        }
        one.archived = Some(2);
        assert!(!permits(&one, &place.project, "core/src/file", false));
    }

    #[test]
    fn multi_path_routing_requires_a_common_winner_and_live_access() {
        use crate::assistants::fixtures::{personal, place, store_at};
        let file = place("route-many");
        let store = store_at(&file);
        let root = file.parent().unwrap().join("project");
        std::fs::create_dir_all(&root).unwrap();
        let add = |name, pattern: &str| {
            let id = store.create(personal(name)).unwrap();
            let project = store.allow_folder(&id, 1, &root).unwrap().project;
            save_paths(&store, store.inspect().get(&id).unwrap(), vec![pattern.into(), "shared/**".into()]).unwrap();
            (id, project)
        };
        let (a, project) = add("Frontend", "web/**");
        let (b, _) = add("Backend", "api/**");
        let snap = store.inspect();
        let choose = |paths: &[&str]| route_paths(snap.active(), &project, paths);
        let mut both = vec![a.clone(), b.clone()];
        both.sort();
        assert_eq!(choose(&["shared/a", "web/a"]), RouteDecision::Matched(a.clone()));
        assert_eq!(choose(&["api/a", "web/a", "./web/a"]), RouteDecision::Ambiguous(both.clone()));
        assert_eq!(choose(&["shared/a", "shared/b"]), RouteDecision::Ambiguous(both));
        for paths in [&[][..], &["web/a", "../api/a"], &["web/a", "other"]] {
            assert_eq!(choose(paths), RouteDecision::None);
        }
        let other = ProjectId::of("", &root.join("other"));
        assert_eq!(route_paths(snap.active(), &other, &["api/a"]), RouteDecision::None);
        let target = |name, path| directed(snap.all(), &a, &project, &root, name, path).map(|one| one.id.clone());
        assert_eq!(target(Some("Backend"), None), Ok(b.clone()));
        assert_eq!(target(Some("Frontend"), None), Err(PeerFailure::SelfRequest));
        assert_eq!(target(Some("missing"), None), Err(PeerFailure::Missing));
        assert_eq!(target(None, Some("../api/a")), Err(PeerFailure::InvalidPath));
        assert_eq!(directed(snap.all(), &a, &other, &root, Some("Backend"), None).err(), Some(PeerFailure::Project));
        let sender = AssistantId::fresh(|_| false).unwrap();
        assert_eq!(directed(snap.all(), &sender, &project, &root, None, Some("shared/a")).err(), Some(PeerFailure::Ambiguous));
        crate::assistant_availability::save(&crate::assistant_availability::folder(), b.as_str(), true).unwrap();
        assert_eq!(target(Some("Backend"), None), Err(PeerFailure::Paused));
        assert_eq!(target(None, Some("api/a")), Err(PeerFailure::Paused));
        assert_eq!(choose(&["shared/a"]), RouteDecision::Matched(a));
        crate::assistant_availability::save(&crate::assistant_availability::folder(), b.as_str(), false).unwrap();
        let mut archived = snap.get(&b).unwrap().clone();
        archived.archived = Some(2);
        assert_eq!(route_paths([&archived], &project, &["api/a"]), RouteDecision::None);
    }
}
