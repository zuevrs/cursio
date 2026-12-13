//! A link that the copy of a plugin's folder meets. A Unix makes it again in the copy, and a plugin that leads out of its folder is refused when the copy is looked over. Windows cannot make a link again for every account (a
//! symbolic link needs a right that an ordinary account does not have), so there a link is read for what it leads to: one that leads to a place inside the folder that is copied is copied as what it leads to, a folder or a
//! file, and one that leads out of it, or that cannot be read, is left out, and the line that tells what the install did says how many were left out and the name of the first.

use super::{CopyLimits, Copying};
#[cfg(windows)]
use super::{copy_file, copy_tree};
use std::path::Path;

/// The links that a copy left out, and the first of them: what the line of an install says of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LeftOut {
    count: usize,
    first: Option<String>,
}

impl LeftOut {
    /// Counts the link that is called `name` in the folder that is copied.
    #[cfg(windows)]
    fn add(&mut self, name: &Path) {
        self.count += 1;
        if self.first.is_none() {
            self.first = Some(name.display().to_string());
        }
    }

    /// The words that say how many links were left out and which was the first, none where nothing was left out.
    pub(crate) fn words(&self) -> Option<String> {
        let first = self.first.as_deref()?;
        Some(
            tr_n!(
                self.count,
                "{n} link was left out because it leads out of the plugin's folder or cannot be read: {first}",
                "{n} links were left out because they lead out of the plugin's folder or cannot be read; the first is {first}",
                first = first
            )
            .to_string(),
        )
    }
}

/// A link that is met at `link` in the folder that is copied from `root`, to be made at `dst`. A Unix makes it again, with what it holds.
#[cfg(unix)]
pub(super) fn copy_link(link: &Path, dst: &Path, _root: &Path, _limits: Option<&CopyLimits>, _copying: &mut Copying) -> Result<(), String> {
    let target = std::fs::read_link(link).map_err(|e| format!("readlink {}: {}", link.display(), crate::io_words::why(&e)))?;
    std::os::unix::fs::symlink(&target, dst).map_err(|e| format!("symlink {}: {}", dst.display(), crate::io_words::why(&e)))
}

/// A link that is met at `link` in the folder that is copied from `root`, to be made at `dst`. It is copied as what it leads to (a file, or a folder with all that it holds) when that is a place inside `root`; one that leads out
/// of the folder, or nowhere, or to what this account may not look at, is left out and counted; and so is one that leads back to a folder that the copy is inside of by way of a link, which would be copied for ever.
#[cfg(windows)]
pub(super) fn copy_link(link: &Path, dst: &Path, root: &Path, limits: Option<&CopyLimits>, copying: &mut Copying) -> Result<(), String> {
    let name = link.strip_prefix(root).unwrap_or(link);
    // What it leads to, as the system names it for good, and what that is.
    let Some((target, meta)) = crate::os_fs::canonical(link).ok().and_then(|target| std::fs::metadata(link).ok().map(|meta| (target, meta))) else {
        copying.left_out.add(name);
        return Ok(());
    };
    let inside = crate::os_fs::canonical(root).is_ok_and(|root| target.starts_with(root));
    if !inside || copying.inside.iter().any(|folder| folder.starts_with(&target)) {
        copying.left_out.add(name);
        return Ok(());
    }
    if meta.is_dir() {
        copying.inside.push(target);
        let copied = copy_tree(link, dst, root, limits, copying);
        copying.inside.pop();
        copied
    } else if meta.is_file() {
        copy_file(link, dst, meta.len(), root, limits, copying)
    } else {
        copying.left_out.add(name);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
