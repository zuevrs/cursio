use std::path::Path;

/// Trial windows leave real sessions behind. Ignore their scratch tree in suggestions only.
pub(crate) fn trial_scratch(path: &Path) -> bool {
    path.ancestors().any(|dir| {
        if !dir.ends_with("home/scratch") {
            return false;
        }
        let Some(root) = dir.parent().and_then(Path::parent) else { return false };
        root.file_name().and_then(|name| name.to_str()).is_some_and(|name| {
            name.strip_prefix(".cursio-trial-").is_some_and(|id| !id.is_empty())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_trial_scratch_tree_is_hidden() {
        for path in ["/Users/me/.cursio-trial-r12/home/scratch", "/tmp/.cursio-trial-42/home/scratch/src"] {
            assert!(trial_scratch(Path::new(path)), "{path}");
        }
        for path in ["/work/home/scratch", "/work/.cursio-trial-/home/scratch", "/work/.cursio-trial-a/home/scratchpad",
            "/work/.cursio-trial-a/home/project", "/work/cursio-trial-a/home/scratch"] {
            assert!(!trial_scratch(Path::new(path)), "{path}");
        }
    }
}
