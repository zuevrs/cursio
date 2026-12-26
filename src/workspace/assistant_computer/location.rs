//! An empty host is the local computer. An unknown owner is never a local default.
pub(super) fn local(window_remote: bool, thread: &str, owner: &str) -> bool {
    !window_remote && thread.is_empty() && owner.is_empty()
}

/// The primary folder is identified by the Thread's grant, even when it is a
/// personal folder. Ambiguous grants must not expose another folder's actions.
pub(super) fn ordered<T: Eq>(current: &T, projects: &[&T]) -> Option<Vec<usize>> {
    let first = projects.iter().position(|p| *p == current)?;
    let mut order = vec![first];
    for (index, project) in projects.iter().enumerate() {
        if projects[..index].contains(project) {
            return None;
        }
        if index != first {
            order.push(index);
        }
    }
    Some(order)
}

pub(super) fn address(path: &str) -> String {
    let escaped = path.replace('%', "%25").replace('#', "%23").replace('?', "%3F").replace(' ', "%20");
    if cfg!(windows) {
        format!("file:///{}", escaped.replace('\\', "/"))
    } else {
        format!("file://{escaped}")
    }
}

pub(super) fn pieces(mut path: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    while let Some((limit, _)) = path.char_indices().nth(26) {
        let split = path[..limit].rfind(['/', '\\']).filter(|at| *at >= limit / 2).map_or(limit, |at| at + 1);
        parts.push(&path[..split]);
        path = &path[split..];
    }
    parts.push(path);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_owner_never_inherits_a_local_thread() {
        assert!(local(false, "", ""));
        assert!(!local(false, "", "server"));
        assert!(!local(false, "server", ""));
        assert!(!local(true, "", ""));
    }

    #[test]
    fn only_a_unique_grant_can_lead_the_list() {
        assert_eq!(ordered(&3, &[&2, &3, &5]), Some(vec![1, 0, 2]));
        assert_eq!(ordered(&3, &[&3]), Some(vec![0]));
        assert_eq!(ordered(&3, &[&2, &5]), None);
        assert_eq!(ordered(&3, &[&3, &3]), None);
        assert_eq!(ordered(&3, &[&3, &5, &5]), None);
    }

    #[test]
    fn splitting_preserves_the_full_unicode_path() {
        let path = "/日本語/данные/資料/資料/long directory/another directory/file";
        assert_eq!(pieces(path).concat(), path);
    }

    #[test]
    fn literal_escapes_and_fragments_survive_reveal() {
        assert!(address("/a%20 #L2?").ends_with("/a%2520%20%23L2%3F"));
    }
}
