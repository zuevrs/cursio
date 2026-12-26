//! Return a complete text result without staging, switching branches or merging.
//! Build the patch from regular files, never from patch headers supplied by the worker.
use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

pub(crate) struct Target<'a> {
    pub project: &'a Path,
    pub worker: &'a Path,
    pub branch: &'a str,
    pub base: &'a str,
    pub paths: &'a [String],
}

fn git(dir: &Path, args: &[&str], input: Option<&[u8]>) -> Option<Vec<u8>> {
    let program = crate::disk::git()?;
    let ran = crate::gitops::run(&program, dir, args, &[("GIT_OPTIONAL_LOCKS", "0"), ("GIT_NO_REPLACE_OBJECTS", "1")],
        input, Duration::from_secs(5)).ok()?;
    (ran.ok() && !ran.cut).then_some(ran.stdout)
}

fn read(root: &Path, name: &str) -> Option<Option<Vec<u8>>> {
    for part in name.split('/') {
        if matches!(part, "" | "." | "..") || part.eq_ignore_ascii_case(".git") || part.ends_with(['.', ' '])
            || part.contains(['\\', ':', '"']) || part.chars().any(char::is_control) {
            return None;
        }
    }
    let mut path = root.to_owned();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        path.push(part);
        let meta = match path.symlink_metadata() {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Some(None),
            Err(_) => return None,
        };
        if parts.peek().is_some() {
            if !meta.is_dir() || path.join(".git").try_exists().ok()? {
                return None;
            }
        } else if !meta.is_file() || meta.len() > LIMIT as u64 {
            return None;
        }
    }
    let mut data = Vec::new();
    fs::File::open(path).ok()?.take(LIMIT as u64 + 1).read_to_end(&mut data).ok()?;
    (data.len() <= LIMIT).then_some(Some(data))
}

const LIMIT: usize = 1024 * 1024;

fn body(patch: &mut Vec<u8>, sign: u8, data: &[u8]) {
    for line in data.split_inclusive(|byte| *byte == b'\n') {
        patch.push(sign);
        patch.extend_from_slice(line);
        if !line.ends_with(b"\n") {
            patch.extend_from_slice(b"\n\\ No newline at end of file\n");
        }
    }
}

fn range(data: &[u8]) -> String {
    if data.is_empty() {
        return "0,0".into();
    }
    let count = data.split_inclusive(|byte| *byte == b'\n').count();
    format!("1,{count}")
}

pub(crate) struct Plan {
    patch: Vec<u8>,
    pub preview: Vec<String>,
    pub fingerprint: String,
}

// Show the changed span only. Bound it separately from the transfer and
// leave redaction to the report view, as for the other evidence.
fn preview(lines: &mut Vec<String>, name: &str, old: &[u8], new: &[u8]) -> Option<()> {
    let before = std::str::from_utf8(old).ok()?;
    let after = std::str::from_utf8(new).ok()?;
    if lines.len() >= 24 { return Some(()) }
    let left = before.split_inclusive('\n');
    let right = after.split_inclusive('\n');
    let skip = left.clone().zip(right.clone()).take_while(|(a, b)| a == b).count();
    let mut removed = left.skip(skip).collect::<Vec<_>>();
    let mut added = right.skip(skip).collect::<Vec<_>>();
    while !removed.is_empty() && removed.last() == added.last() {
        removed.pop();
        added.pop();
    }
    lines.push(format!("{name} · {}", skip + 1));
    for (sign, rows) in [('-', removed), ('+', added)] {
        for row in rows {
            if lines.len() >= 24 {
                lines.push("…".to_string());
                return Some(());
            }
            let row = row.trim_end_matches(['\r', '\n']);
            if row.len() > 512 || row.chars().any(|c| c.is_control() && c != '\t') {
                lines.push(format!("{sign} …"));
            } else {
                lines.push(format!("{sign} {row}"));
            }
        }
    }
    Some(())
}

// The launch record keeps a display label. Compare the entire label to the
// local ref and the pinned base, never use that label as a Git argument.
pub(crate) fn origin(project: &Path, from: &str, base: &str) -> Option<String> {
    let head = git(project, &["symbolic-ref", "HEAD"], None)?;
    let branch = std::str::from_utf8(&head).ok()?.strip_prefix("refs/heads/")?.strip_suffix('\n')?;
    let short = base.get(..9)?;
    (from == branch || from == format!("{branch} at {short}")).then(|| branch.to_owned())
}

#[cfg(unix)]
fn regular_mode(path: &Path, mode: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.symlink_metadata().is_ok_and(|meta| {
        let bits = meta.permissions().mode();
        meta.is_file() && bits & 0o7000 == 0 && (bits & 0o100 != 0) == (mode == "100755")
    })
}

#[cfg(windows)]
fn regular_mode(path: &Path, mode: &str) -> bool {
    use std::os::windows::fs::MetadataExt;
    // Windows keeps executable bits in the Git index. Refuse reparse points
    // and read-only files instead of following a redirection on disk.
    matches!(mode, "100644" | "100755") && path.symlink_metadata().is_ok_and(|meta| {
        meta.is_file() && meta.file_attributes() & 0x401 == 0
    })
}

impl Plan {
    pub fn present(&self) -> bool {
        self.patch.is_empty()
    }
}

impl Target<'_> {
    fn on_base(&self) -> bool {
        matches!(self.base.len(), 40 | 64) && self.base.bytes().all(|byte| byte.is_ascii_hexdigit())
            && !self.branch.is_empty() && self.branch != "HEAD"
            && git(self.project, &["symbolic-ref", "HEAD"], None) == Some(format!("refs/heads/{}\n", self.branch).into_bytes())
            && git(self.project, &["rev-parse", "--verify", "HEAD"], None) == Some(format!("{}\n", self.base).into_bytes())
    }

    pub fn plan(&self) -> Option<Plan> {
        if git(self.project, &["rev-parse", "--show-prefix"], None)? != b"\n" || !self.on_base() || self.paths.is_empty() || self.paths.len() > 200 {
            return None;
        }
        let mut patch = Vec::new();
        let mut lines = Vec::new();
        // A crash can leave complete files on disk before the receipt.
        // Retry only files still byte-identical to their base.
        let mut pending = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        for name in self.paths {
            if !names.insert(name.to_lowercase()) || name.len() > 512 {
                return None;
            }
            let after = read(self.worker, name)?;
            let current = read(self.project, name)?;
            let entry = git(self.project, &["--literal-pathspecs", "ls-tree", "-z", self.base, "--", name], None)?;
            let index = git(self.project, &["--literal-pathspecs", "ls-files", "--stage", "-z", "--", name], None)?;
            let mut expected_mode = "100644".to_owned();
            let before = if entry.is_empty() {
                if !index.is_empty() { return None }
                None
            } else {
                let (header, path) = std::str::from_utf8(&entry).ok()?.split_once('\t')?;
                let (mode, oid) = header.split_once(" blob ")?;
                if path != format!("{name}\0") || !matches!(mode, "100644" | "100755")
                    || index != format!("{mode} {oid} 0\t{name}\0").as_bytes() {
                    return None;
                }
                expected_mode = mode.to_owned();
                Some(git(self.project, &["cat-file", "blob", oid], None)?)
            };
            if current.is_some() && !regular_mode(&self.project.join(name), &expected_mode)
                || after.is_some() && !regular_mode(&self.worker.join(name), &expected_mode) {
                return None;
            }
            if before == after || current != before && current != after {
                return None;
            }
            let start = patch.len();
            let old = before.as_deref().unwrap_or_default();
            let new = after.as_deref().unwrap_or_default();
            if old.contains(&0) || new.contains(&0) || old.is_empty() && new.is_empty()
                || old.len() + new.len() + patch.len() > LIMIT {
                return None;
            }
            preview(&mut lines, name, old, new)?;
            let left = if before.is_some() { format!("a/{name}") } else { "/dev/null".into() };
            let right = if after.is_some() { format!("b/{name}") } else { "/dev/null".into() };
            patch.extend_from_slice(format!("--- {left}\t\n+++ {right}\t\n@@ -{} +{} @@\n", range(old), range(new)).as_bytes());
            body(&mut patch, b'-', old);
            body(&mut patch, b'+', new);
            if current == before {
                pending.extend_from_slice(&patch[start..]);
            }
        }
        if patch.len() > LIMIT || !self.on_base() {
            return None;
        }
        let fingerprint = crate::sha256::hex(&patch);
        Some(Plan { patch: pending, preview: lines, fingerprint })
    }

    pub fn apply(&self, expected: &str, allowed: impl Fn() -> bool) -> bool {
        let Some(plan) = self.plan().filter(|plan| plan.fingerprint == expected) else { return false };
        if plan.present() {
            return allowed();
        }
        let apply = |check: bool| {
            let mut args = vec!["-c", "apply.ignoreWhitespace=no", "apply", "--whitespace=nowarn"];
            if check {
                args.push("--check");
            }
            args.push("-");
            git(self.project, &args, Some(&plan.patch)).is_some()
        };
        apply(true) && allowed() && self.on_base() && apply(false)
            && self.plan().is_some_and(|now| now.present() && now.fingerprint == expected)
    }
}

#[cfg(test)]
#[path = "return_tests.rs"]
mod tests;
