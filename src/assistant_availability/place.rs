//! A saved trigger keeps the exact computer and canonical folder it was made in.
//! The caller supplies the existing disk and grant check, fresh on each attempt.
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Problem {
    Computer,
    Project,
    Offline,
}

pub(super) fn verify<T: Eq>(
    computer: &str,
    source: &str,
    approved: Option<(&str, &T, &str)>,
    project: &T,
    folder: &str,
    clear: impl FnOnce(&Path) -> Result<(T, PathBuf), Problem>,
) -> Result<(), Problem> {
    if !computer.is_empty() || source != computer {
        return Err(Problem::Computer);
    }
    if let Some((host, grant, path)) = approved {
        if host != computer {
            return Err(Problem::Computer);
        }
        if grant != project || path != folder {
            return Err(Problem::Project);
        }
    }
    let path = Path::new(folder);
    if !path.is_absolute() {
        return Err(Problem::Project);
    }
    let (actual, real) = clear(path)?;
    if &actual != project || real.to_str() != Some(folder) {
        return Err(Problem::Project);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreign_computers_and_stale_approvals_never_probe_the_disk() {
        for (host, source, saved, id) in [("", "ssh", "", 1), ("ssh", "ssh", "ssh", 1), ("", "", "ssh", 1), ("", "", "", 2)] {
            assert!(verify(host, source, Some((saved, &id, "x")), &1, "x", |_| panic!()).is_err());
        }
        assert!(verify("", "", None, &1, "relative", |_| panic!()).is_err());
    }

    #[test]
    fn a_returning_mount_must_resolve_to_the_original_project_and_folder() {
        let root = std::env::temp_dir();
        let folder = root.to_str().unwrap();
        let retry = |answer| verify("", "", Some(("", &1, folder)), &1, folder, |_| answer);
        for _ in 0..2 {
            assert_eq!(retry(Err(Problem::Offline)), Err(Problem::Offline));
            assert_eq!(retry(Ok((2, root.clone()))), Err(Problem::Project));
            assert_eq!(retry(Ok((1, root.join("other")))), Err(Problem::Project));
            assert_eq!(retry(Ok((1, root.clone()))), Ok(()));
        }
    }
}
