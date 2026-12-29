//! Ownership is a routing hint. A match never grants access to a Project.
use super::id::AssistantId;
use std::cmp::Reverse;

pub(crate) struct Candidate<'a> {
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
    let glob = relative(pattern)?;
    if glob.split('/').any(|part| part.contains("**") && part != "**") { return None }
    if !crate::schedule::glob_matches(&glob, path) && glob.strip_suffix("/**") != Some(path) { return None }
    let prefix = glob.split(['*', '?']).next()?.chars().count();
    Some(Fit {
        scoped: true, exact: glob == path, prefix,
        literals: glob.chars().filter(|c| !matches!(c, '*' | '?')).count(),
        recursive: Reverse(glob.matches("**").count()),
        stars: Reverse(glob.matches('*').count()),
        questions: Reverse(glob.matches('?').count()),
    })
}

/// Candidates must already be eligible for this Project. Equal fits choose the lowest stable ID.
pub(crate) fn route_for_path<'a>(raw: &str, candidates: &[Candidate<'a>]) -> Option<&'a AssistantId> {
    let path = relative(raw)?;
    if path.contains(['*', '?']) { return None }
    candidates.iter().filter_map(|candidate| {
        let rank = match candidate.paths {
            None | Some([]) => Fit {
                scoped: false, exact: false, prefix: 0, literals: 0,
                recursive: Reverse(0), stars: Reverse(0), questions: Reverse(0),
            },
            Some(paths) => paths.iter().filter_map(|pattern| fit(pattern, &path)).max()?,
        };
        Some((rank, Reverse(candidate.owner)))
    }).max().map(|(_, Reverse(owner))| owner)
}

/// Never resolve an ambiguous name or fall back from an invalid explicit target.
pub(crate) fn peer<'a>(eligible: &[&'a super::record::Assistant], name: Option<&str>, path: Option<&str>)
    -> Option<&'a super::record::Assistant>
{
    if let (Some(raw), None) = (name, path) {
        if let Some(id) = AssistantId::parse(raw) {
            return eligible.iter().copied().find(|one| one.id == id)
        }
        let key = super::names::typed_key(raw);
        let mut found = eligible.iter().copied().filter(|one| super::names::key(&one.name) == key);
        let one = found.next()?;
        return found.next().is_none().then_some(one)
    }
    if name.is_some() { return None }
    let patterns: Vec<_> = eligible.iter().map(|one| one.other.get("paths")
        .map(|v| serde_json::from_value::<Vec<String>>(v.clone()).unwrap_or_else(|_| vec![String::new()]))).collect();
    let candidates: Vec<_> = eligible.iter().zip(&patterns).map(|(one, paths)| Candidate {
        owner: &one.id, paths: paths.as_deref(),
    }).collect();
    let id = route_for_path(path?, &candidates)?;
    eligible.iter().copied().find(|one| &one.id == id)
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
    fn stable_ties_and_no_fallback_from_malformed_paths() {
        let a = AssistantId::parse(&format!("asst-{:032x}", 1)).unwrap();
        let b = AssistantId::parse(&format!("asst-{:032x}", 2)).unwrap();
        let paths = ["../**".into(), "src/screen/**".into()];
        let mut choices = [&b, &a].map(|owner| Candidate { owner, paths: Some(&paths) });
        for _ in 0..2 {
            assert_eq!(route_for_path("src/screen/a", &choices), Some(&a));
            assert_eq!(route_for_path("src/other", &choices), None);
            choices.reverse();
        }
        for bad in ["", "../a", "C:\\src", "/src", "src/./a", "a//b", "src/*"] {
            assert_eq!(route_for_path(bad, &[Candidate { owner: &a, paths: None }]), None);
        }
    }
}
