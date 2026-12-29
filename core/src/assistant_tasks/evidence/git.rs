//! The `Witness` that reads a Worktree with git (`gitops::look`): read only, in a bounded time and a bounded number of bytes, with no lock taken and no program of the Worktree's run.

use super::*;
mod snapshot;
mod committed;
use crate::gitops;
use crate::gitops::look::Bounds;
use std::path::Path;
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Reads a Worktree with git.
#[derive(Clone, Copy, Debug, Default)]
pub struct GitWitness {
    bounds: Bounds,
}

#[cfg(test)]
impl GitWitness {
    /// A witness that gives each look `time` to read the whole of a Worktree; what is not read by then is said not to be.
    pub fn within(time: Duration) -> GitWitness {
        GitWitness { bounds: Bounds { time, ..Bounds::default() } }
    }
}

/// One fingerprint of what stands in the Worktree of the files that differ, and the newest time among them: the revision, and for each file its name, how it differs, its counts, its size and its time of
/// change. A file that is gone has no size or time, which is a state of its own.
fn fingerprint(root: &Path, revision: &str, changes: &Changes) -> (String, u64) {
    let mut text = format!("task-state\0{revision}\n");
    let mut touched: u64 = 0;
    for change in &changes.files {
        let (size, nanos) = match std::fs::symlink_metadata(root.join(&change.path)) {
            Ok(meta) => {
                let since = meta.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok());
                touched = touched.max(since.map_or(0, |since| since.as_secs()));
                (meta.len(), since.map_or(0, |since| since.as_nanos()))
            }
            Err(_) => (0, 0),
        };
        text.push_str(&format!("{}\0{:?}\0{:?}\0{:?}\0{:?}\0{size}\0{nanos}\n", change.path, change.kind, change.held, change.added, change.removed));
    }
    (crate::sha256::hex(text.as_bytes()), touched)
}

/// The most files that are read for what git's diff leaves out (the files that it does not know yet), and the most bytes of each.
const MOST_FRESH: usize = 200;
const MOST_FRESH_BYTES: u64 = 64 * 1024;

/// The files that git does not know yet have no lines in its diff. Their lines are put in a patch as lines that were put in, so that they are read like any other: only plain files of text, never through
/// a link (a name that points elsewhere is not followed), none that holds a private name, in a bounded number, each of a bounded size, and while there is time and room. What is left out says so.
fn fresh_blocks(root: &Path, changes: &mut Changes, room: usize, began: Instant, time: Duration) -> (String, bool) {
    let mut text = String::new();
    let mut cut = false;
    let mut read = 0;
    for change in changes.files.iter_mut().filter(|change| change.held == Held::Untracked) {
        if blocks::private_path(&change.path) || change.path.chars().any(|one| one.is_control() || one == '"' || one == '\\') {
            cut = true;
            continue;
        }
        if read >= MOST_FRESH || began.elapsed() > time {
            cut = true;
            break;
        }
        read += 1;
        let path = root.join(&change.path);
        // A parent directory may have been replaced since the Git listing.
        if path.ancestors().skip(1).take_while(|dir| *dir != root)
            .any(|dir| !std::fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir()))
        {
            cut = true;
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&path) else { cut = true; continue };
        if !meta.is_file() {
            cut = true;
            continue;
        }
        if meta.len() > MOST_FRESH_BYTES {
            cut = true;
            continue;
        }
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.custom_flags(0x00200000);
        }
        let Ok(file) = options.open(&path) else { cut = true; continue };
        let Ok(opened) = file.metadata() else { cut = true; continue };
        if !opened.is_file() || opened.len() != meta.len() {
            cut = true;
            continue;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if opened.file_attributes() & 0x400 != 0 {
                cut = true;
                continue;
            }
        }
        let mut bytes = Vec::new();
        use std::io::Read;
        if file.take(MOST_FRESH_BYTES + 1).read_to_end(&mut bytes).is_err()
            || bytes.contains(&0) || bytes.len() as u64 != opened.len()
        {
            cut = true;
            continue;
        }
        let Ok(body) = std::str::from_utf8(&bytes) else { cut = true; continue };
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            if opened.permissions().mode() & 0o111 != 0 { "100755" } else { "100644" }
        };
        // A new file on Windows has no POSIX execute bits. Git adds it as a regular file.
        #[cfg(windows)]
        let mode = "100644";
        let name = &change.path;
        let added = body.lines().count();
        let mut block = format!("diff --git a/{name} b/{name}\nnew file mode {mode}\n--- /dev/null\n+++ b/{name}\n@@ -0,0 +1,{added} @@\n");
        // The patch is also the restart fingerprint. Preserve CRLF and
        // distinguish a final unterminated line from a terminated one.
        for line in body.split_inclusive('\n') {
            block.push('+');
            block.push_str(line);
            if !line.ends_with('\n') {
                block.push_str("\n\\ No newline at end of file\n");
            }
        }
        if text.len() + block.len() > room {
            cut = true;
            break;
        }
        // Only a fully observed addition can enter the text review.
        change.form = Form::Text;
        change.added = Some(added);
        change.removed = Some(0);
        changes.totals.added += added;
        text.push_str(&block);
    }
    (text, cut)
}

fn tracked_patch(looked: &gitops::look::Looked, changes: &Changes) -> Patch {
    let raw = String::from_utf8_lossy(&looked.patch.bytes);
    let patch = blocks::headers(&raw);
    let headers = patch.lines().filter(|line| line.starts_with("diff --git ")).count();
    let parsed = blocks::split(&patch);
    // Git lists names and renders hunks in separate calls. A checkout
    // change between them must not pair one file list with another diff.
    let listed = changes.files.iter().filter(|change| change.held != Held::Untracked)
        .map(|change| (change.path.as_str(), change.was.as_deref())).collect::<std::collections::BTreeSet<_>>();
    let rendered = parsed.iter().map(|block| (block.path, block.was)).collect::<std::collections::BTreeSet<_>>();
    let complete = listed == rendered && parsed.len() == headers
        && parsed.iter().map(|block| block.text.len()).sum::<usize>() == patch.len()
        && matches!(raw, std::borrow::Cow::Borrowed(_))
        && parsed.iter().all(|block| !blocks::private_path(block.path) && !block.was.is_some_and(blocks::private_path));
    let whole = complete && looked.patch.read && !looked.patch.cut && !looked.ran_out;
    Patch { text: blocks::without_private(&parsed), whole }
}

impl Witness for GitWitness {
    fn look(&self, place: &Place) -> Result<Found, Why> {
        let began = Instant::now();
        let root = Path::new(&place.path);
        if place.path.is_empty() || !root.is_dir() {
            return Err(Why::Gone);
        }
        let looked = gitops::look::read(root, &place.commit, self.bounds).map_err(|error| match error {
            gitops::Error::BadName { .. } => Why::NoBase,
            gitops::Error::NotARepo => Why::Gone,
            other => Why::Unreadable { words: super::plain(&other.to_string()) },
        })?;
        let mut changes = changes::read(&looked);
        let Patch { mut text, whole } = tracked_patch(&looked, &changes);
        let (fresh, fresh_cut) = fresh_blocks(root, &mut changes, self.bounds.patch.saturating_sub(text.len()), began, self.bounds.time);
        if !fresh.is_empty() && !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        let revision = snapshot::key(&looked.head, &looked.patch.bytes, &fresh);
        let (state, touched) = fingerprint(root, &revision, &changes);
        let anchor = Anchor { revision: looked.head.clone(), dirty: changes::dirty_of(&looked), state, touched };
        text.push_str(&fresh);
        let whole = whole && !fresh_cut;
        Ok(Found { anchor, changes, patch: Patch { text, whole } })
    }
}
