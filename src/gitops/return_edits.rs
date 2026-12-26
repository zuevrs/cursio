//! Return a complete text result without staging, switching branches or merging.
//! Confirm exact bytes, including line endings, and keep originals until verification.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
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
    let ran = crate::gitops::run(&program, dir, args, &[("GIT_OPTIONAL_LOCKS", "0"), ("GIT_NO_REPLACE_OBJECTS", "1"), ("GIT_NO_LAZY_FETCH", "1")],
        input, Duration::from_secs(5)).ok()?;
    (ran.ok() && !ran.cut).then_some(ran.stdout)
}

fn directory(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 { return false }
    }
    meta.is_dir()
}

fn safe_name(name: &str) -> bool {
    for part in name.split('/') {
        if matches!(part, "" | "." | "..") || part.eq_ignore_ascii_case(".git") || part.eq_ignore_ascii_case("git~1")
            || part.get(..5).is_some_and(|stem| stem.eq_ignore_ascii_case(".git~")) || part.ends_with(['.', ' '])
            || part.contains(['\\', ':', '"']) || part.chars().any(char::is_control) {
            return false;
        }
    }
    true
}

fn read(root: &Path, name: &str) -> Option<Option<Vec<u8>>> {
    if !directory(&root.symlink_metadata().ok()?) { return None }
    if !safe_name(name) { return None }
    let mut path = root.to_owned();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        // An existing spelling on a folding volume must be the one reviewed.
        let parent = &path;
        let child = path.join(part);
        let meta = match child.symlink_metadata() {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let folded = part.to_lowercase();
                for item in fs::read_dir(parent).ok()? {
                    if item.ok()?.file_name().to_str().is_some_and(|s| s.to_lowercase() == folded) {
                        return None;
                    }
                }
                return Some(None);
            }
            Err(_) => return None,
        };
        if !fs::read_dir(parent).ok()?.any(|item| item.is_ok_and(|e| e.file_name() == part)) { return None }
        path = child;
        if parts.peek().is_some() {
            if !directory(&meta) || !matches!(path.join(".git").symlink_metadata(),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound) {
                return None;
            }
        } else if !meta.is_file() || meta.len() > LIMIT as u64 {
            return None;
        }
    }
    let mut data = Vec::new();
    let mut options = fs::OpenOptions::new();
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
    let input = options.open(path).ok()?;
    let opened = input.metadata().ok()?;
    if !opened.is_file() { return None }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if opened.file_attributes() & 0x400 != 0 { return None }
    }
    input.take(LIMIT as u64 + 1).read_to_end(&mut data).ok()?;
    (data.len() <= LIMIT).then_some(Some(data))
}

const LIMIT: usize = 1024 * 1024;

// Compare a text checkout to the representation requested by the pinned
// attributes. Never run clean/smudge filters or normalize a local edit.
fn checkout_bytes(project: &Path, name: &str, blob: Vec<u8>) -> Option<Vec<u8>> {
    if !blob.contains(&b'\n') || blob.contains(&0) || blob.contains(&b'\r') { return Some(blob) }
    let attrs = git(project, &["check-attr", "--cached", "-z", "text", "eol", "filter", "working-tree-encoding", "--", name], None)?;
    let fields = std::str::from_utf8(&attrs).ok()?.split_terminator('\0').collect::<Vec<_>>();
    let [_, "text", text, _, "eol", eol, _, "filter", filter, _, "working-tree-encoding", encoding] = fields.as_slice() else {
        return None;
    };
    if *eol != "crlf" || *text == "unset" { return Some(blob) }
    if !matches!(*filter, "unset" | "unspecified") || !matches!(*encoding, "unset" | "unspecified") { return None }
    let mut result = Vec::with_capacity(blob.len());
    for byte in blob {
        if byte == b'\n' { result.push(b'\r'); }
        result.push(byte);
        if result.len() > LIMIT { return None }
    }
    Some(result)
}

struct Edit {
    name: String,
    before: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
    mode: String,
    parent: PathBuf,
}

pub(crate) struct Plan {
    pending: Vec<Edit>,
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
        meta.is_file() && bits & 0o7000 == 0 && (bits & 0o111 != 0) == (mode == "100755")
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
        self.pending.is_empty()
    }
}

// Query only reviewed names. Keep batches below the Windows command line
// limit and require one unambiguous record for each tracked path.
fn records(dir: &Path, command: &[&str], paths: &[String], fold: bool) -> Option<BTreeMap<String, String>> {
    let mut rows = BTreeMap::new();
    for chunk in paths.chunks(24) {
        let specs = chunk.iter().map(|name| {
            if fold { format!(":(icase,literal){name}") } else { name.clone() }
        }).collect::<Vec<_>>();
        let mut args = command.to_vec();
        args.extend(specs.iter().map(String::as_str));
        let output = git(dir, &args, None)?;
        for row in output.split(|byte| *byte == 0).filter(|row| !row.is_empty()) {
            let (header, name) = std::str::from_utf8(row).ok()?.split_once('\t')?;
            if rows.insert(name.to_owned(), header.to_owned()).is_some() { return None }
        }
    }
    Some(rows)
}

impl<'a> Target<'a> {
    fn on_base(&self) -> bool {
        matches!(self.base.len(), 40 | 64) && self.base.bytes().all(|byte| byte.is_ascii_hexdigit())
            && !self.branch.is_empty() && self.branch != "HEAD"
            && git(self.project, &["symbolic-ref", "HEAD"], None) == Some(format!("refs/heads/{}\n", self.branch).into_bytes())
            && git(self.project, &["rev-parse", "--verify", "HEAD"], None) == Some(format!("{}\n", self.base).into_bytes())
    }

    pub fn plan(&self) -> Option<Plan> {
        self.review().ok()
    }

    pub fn review(&self) -> Result<Plan, Option<&'a str>> {
        let mut blocked = None;
        self.inspect(&mut blocked).ok_or(blocked)
    }

    fn inspect(&self, blocked: &mut Option<&'a str>) -> Option<Plan> {
        if self.paths.is_empty() || self.paths.len() > 200 || !self.on_base()
            || [self.project, self.worker].iter().any(|root| {
                !root.symlink_metadata().is_ok_and(|meta| directory(&meta))
                    || git(root, &["rev-parse", "--show-prefix"], None).as_deref() != Some(b"\n")
            }) {
            return None;
        }
        let mut seal = Vec::new();
        for field in [self.project.to_str()?, self.worker.to_str()?, self.branch, self.base] {
            seal.extend_from_slice(field.as_bytes());
            seal.push(0);
        }
        #[cfg(unix)]
        for root in [self.project, self.worker] {
            use std::os::unix::fs::MetadataExt;
            let meta = root.symlink_metadata().ok()?;
            seal.extend_from_slice(&meta.dev().to_be_bytes());
            seal.extend_from_slice(&meta.ino().to_be_bytes());
        }
        let mut size = 0;
        let mut spellings = BTreeMap::new();
        let mut lines = Vec::new();
        // A crash can leave complete files on disk before the receipt.
        // Retry only files still byte-identical to their base.
        let mut pending = Vec::new();
        let mut names = BTreeSet::new();
        for name in self.paths {
            *blocked = Some(name);
            if name.len() > 512 || !safe_name(name) || !names.insert(name.to_lowercase()) {
                return None;
            }
            let mut prefix = PathBuf::new();
            for part in name.split('/') {
                prefix.push(part);
                if spellings.insert(prefix.to_str()?.to_lowercase(), part).is_some_and(|prior| prior != part) {
                    return None;
                }
            }
        }
        // A file and its descendant cannot both be independent edits.
        for name in self.paths {
            *blocked = Some(name);
            let prefix = Path::new(name);
            if prefix.ancestors().skip(1).any(|p| names.contains(&p.to_string_lossy().to_lowercase())) { return None }
        }
        *blocked = None;
        let entries = records(self.project, &["--literal-pathspecs", "ls-tree", "-z", self.base, "--"], self.paths, false)?;
        let mut index = records(self.project, &["ls-files", "-v", "--stage", "-z", "--"], self.paths, true)?;
        let mut staged = records(self.worker, &["ls-files", "-v", "--stage", "-z", "--"], self.paths, true)?;
        for name in self.paths {
            *blocked = Some(name);
            let after = read(self.worker, name)?;
            let current = read(self.project, name)?;
            let index_row = index.remove(name).unwrap_or_default();
            let staged_row = staged.remove(name).unwrap_or_default();
            let mut expected_mode = "100644".to_owned();
            let before = if let Some(header) = entries.get(name) {
                let (mode, oid) = header.split_once(" blob ")?;
                if !matches!(mode, "100644" | "100755") || index_row != format!("H {mode} {oid} 0") {
                    return None;
                }
                expected_mode = mode.to_owned();
                let blob = git(self.project, &["cat-file", "blob", oid], None)?;
                Some(checkout_bytes(self.project, name, blob)?)
            } else {
                if !index_row.is_empty() { return None }
                None
            };
            if current.is_some() && !regular_mode(&self.project.join(name), &expected_mode)
                || after.is_some() && !regular_mode(&self.worker.join(name), &expected_mode) {
                return None;
            }
            if before == after || current != before && current != after {
                return None;
            }
            // Keep the worker's staged version out of a mixed result. Its
            // index may still hold the base, or already hold the final bytes.
            if staged_row != index_row {
                if let Some(data) = &after {
                    let hash = git(self.worker, &["hash-object", "--stdin"], Some(data))?;
                    let oid = std::str::from_utf8(&hash).ok()?.strip_suffix('\n')?;
                    if staged_row != format!("H {expected_mode} {oid} 0") { return None }
                } else if !staged_row.is_empty() {
                    return None;
                }
            }
            let old = before.as_deref().unwrap_or_default();
            let new = after.as_deref().unwrap_or_default();
            size += name.len() + old.len() + new.len();
            if old.contains(&0) || new.contains(&0) || size > LIMIT { return None }
            preview(&mut lines, name, old, new)?;
            // Length framing distinguishes absence, empty files and arbitrary text.
            for field in [Some(name.as_bytes()), Some(expected_mode.as_bytes()), before.as_deref(), after.as_deref()] {
                let length = field.map_or(u32::MAX, |data| data.len() as u32);
                seal.extend_from_slice(&length.to_be_bytes());
                seal.extend_from_slice(field.unwrap_or_default());
            }
            if current == before {
                let path = self.project.join(name);
                let parent = path.parent()?.ancestors().find(|dir| dir.symlink_metadata().is_ok())?;
                if !directory(&parent.symlink_metadata().ok()?) { return None }
                pending.push(Edit { name: name.clone(), before, after, mode: expected_mode, parent: parent.to_owned() });
            }
        }
        // Unconsumed rows are aliases or descendants matched by a literal
        // directory pathspec, never part of the reviewed set.
        if let Some(path) = index.keys().chain(staged.keys()).next() {
            *blocked = self.paths.iter().find(|name| name.eq_ignore_ascii_case(path)).map(String::as_str);
            return None;
        }
        *blocked = None;
        if !self.on_base() { return None }
        let fingerprint = crate::sha256::hex(&seal);
        Some(Plan { pending, preview: lines, fingerprint })
    }

    pub fn apply(&self, expected: &str, allowed: impl Fn() -> bool) -> bool {
        let Some(plan) = self.plan().filter(|plan| plan.fingerprint == expected) else { return false };
        // Hold existing ancestors across the authorization boundary, including
        // the nearest existing directory for each new subtree.
        let mut parents = BTreeMap::new();
        for edit in &plan.pending {
            if !parents.contains_key(&edit.parent) {
                let Some(held) = Parent::open(&edit.parent) else { return false };
                parents.insert(edit.parent.clone(), Rc::new(held));
            }
        }
        if !allowed() { return false }
        // Confirmation may have yielded to another editor, checkout or index update.
        let Some(now) = self.plan().filter(|now| now.fingerprint == expected) else { return false };
        if parents.values().any(|parent| !parent.same()) { return false }
        if now.pending.len() != plan.pending.len() || now.pending.iter().zip(&plan.pending)
            .any(|(new, old)| new.name != old.name || new.parent != old.parent) {
            return false;
        }
        if now.present() { return true }
        let mut transaction = Transaction { parents, ..Transaction::default() };
        let success = transaction.install(self, &now.pending).is_some()
            && self.plan().is_some_and(|done| done.present() && done.fingerprint == expected);
        if !success {
            transaction.rollback(self.project);
            return false;
        }
        transaction.finish()
    }
}

// Pin the directory for both installation and recovery. Moving the original
// aside keeps its permissions and identity intact. Publish with exclusive rename so
// a late arrival at the destination is never replaced.
struct Parent {
    path: PathBuf,
    folder: fs::File,
}

impl Parent {
    fn open(path: &Path) -> Option<Self> {
        let mut options = fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // Keep the directory open without FILE_SHARE_DELETE.
            options.share_mode(3).custom_flags(0x02200000);
        }
        let folder = options.open(path).ok()?;
        let parent = Self { path: path.to_owned(), folder };
        parent.same().then_some(parent)
    }

    fn same(&self) -> bool {
        let Ok(meta) = self.path.symlink_metadata() else { return false };
        if !directory(&meta) { return false }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            self.folder.metadata().is_ok_and(|held| (held.dev(), held.ino()) == (meta.dev(), meta.ino()))
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            self.folder.metadata().is_ok() && meta.file_attributes() & 0x400 == 0
        }
    }

    fn make_folder(&self, part: &str) -> Option<()> {
        if !self.same() { return None }
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            let name = std::ffi::CString::new(part).ok()?;
            // SAFETY: the live directory and a single NUL-terminated name
            // span the call. A concurrent creator causes an exclusive failure.
            let result = unsafe { libc::mkdirat(self.folder.as_raw_fd(), name.as_ptr(), 0o700) };
            (result == 0).then_some(())
        }
        #[cfg(windows)]
        fs::create_dir(self.path.join(part)).ok()
    }

    #[cfg(unix)]
    fn remove(&self, leaf: &str) {
        use std::os::fd::AsRawFd;
        let Ok(name) = std::ffi::CString::new(leaf) else { return };
        // SAFETY: the live directory and NUL-terminated leaf span the call.
        unsafe { libc::unlinkat(self.folder.as_raw_fd(), name.as_ptr(), 0); }
    }

    #[cfg(windows)]
    fn remove(&self, leaf: &str) {
        if self.same() { let _ = fs::remove_file(self.path.join(leaf)); }
    }

    #[cfg(unix)]
    fn move_new(&self, from: &str, to: &str) -> bool {
        use std::os::fd::AsRawFd;
        let fd = self.folder.as_raw_fd();
        let (Ok(src), Ok(dst)) = (std::ffi::CString::new(from), std::ffi::CString::new(to)) else { return false };
        // SAFETY: both single-component names and the held descriptor live through the call.
        #[cfg(target_os = "macos")]
        unsafe {
            libc::renameatx_np(fd, src.as_ptr(), fd, dst.as_ptr(), libc::RENAME_EXCL) == 0
        }
        #[cfg(target_os = "linux")]
        unsafe {
            libc::renameat2(fd, src.as_ptr(), fd, dst.as_ptr(), libc::RENAME_NOREPLACE) == 0
        }
    }

    #[cfg(windows)]
    fn move_new(&self, from: &str, to: &str) -> bool {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileW(existing: *const u16, new: *const u16) -> i32;
        }
        let wide = |name| self.path.join(name).as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        let (src, dst) = (wide(from), wide(to));
        // SAFETY: both buffers are NUL-terminated and live through the call.
        self.same() && unsafe { MoveFileW(src.as_ptr(), dst.as_ptr()) != 0 }
    }
}

struct Installed<'a> {
    parent: Rc<Parent>,
    edit: &'a Edit,
    leaf: &'a str,
    backup: String,
    saved: bool,
    published: bool,
}

#[derive(Default)]
struct Transaction<'a> {
    files: Vec<Installed<'a>>,
    parents: BTreeMap<PathBuf, Rc<Parent>>,
    folders: Vec<Rc<Parent>>,
}

impl<'a> Transaction<'a> {
    fn install(&mut self, target: &Target<'_>, edits: &'a [Edit]) -> Option<()> {
        for edit in edits {
            if read(target.project, &edit.name)? != edit.before { return None }
            let path = target.project.join(&edit.name);
            let mut dir = edit.parent.clone();
            if !self.parents.contains_key(&dir) {
                self.parents.insert(dir.clone(), Rc::new(Parent::open(&dir)?));
            }
            let mut parent = self.parents.get(&dir)?.clone();
            for component in path.parent()?.strip_prefix(&dir).ok()?.iter() {
                dir.push(component);
                if let Some(known) = self.parents.get(&dir) {
                    parent = known.clone();
                } else {
                    parent.make_folder(component.to_str()?)?;
                    parent = Rc::new(Parent::open(&dir)?);
                    self.folders.push(parent.clone());
                    self.parents.insert(dir.clone(), parent.clone());
                }
            }
            let leaf = std::path::Path::new(&edit.name).file_name()?.to_str()?;
            let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
            let backup = format!(".cursio-{}-{nonce}-{}", std::process::id(), self.files.len());
            self.files.push(Installed { parent, edit, leaf, backup, saved: false, published: false });
            let file = self.files.last_mut()?;
            if read(target.project, &edit.name)? != edit.before || !file.parent.same() { return None }
            if edit.before.is_some() {
                if !regular_mode(&path, &edit.mode) || !file.parent.move_new(leaf, &file.backup) { return None }
                file.saved = true;
                if !file.parent.same() || read(&file.parent.path, &file.backup)? != edit.before { return None }
            }
            if let Some(data) = &edit.after {
                let temp = format!("{}.new", file.backup);
                let scratch = file.parent.path.join(&temp);
                let mut options = fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                if !file.parent.same() { return None }
                let mut output = options.open(&scratch).ok()?;
                let ready = (|| {
                    if !file.parent.same() { return None }
                    output.write_all(data).ok()?;
                    if file.saved {
                        let permissions = file.parent.path.join(&file.backup).symlink_metadata().ok()?.permissions();
                        #[cfg(unix)]
                        {
                            use std::os::unix::fs::PermissionsExt;
                            if permissions.mode() & 0o7000 != 0 { return None }
                        }
                        output.set_permissions(permissions).ok()?;
                    }
                    output.sync_all().ok()
                })();
                drop(output);
                file.published = ready.is_some() && file.parent.same() && file.parent.move_new(&temp, leaf);
                if !file.published {
                    file.parent.remove(&temp);
                    return None;
                }
            }
        }
        Some(())
    }

    fn rollback(&mut self, root: &Path) {
        for file in self.files.iter_mut().rev() {
            if !file.parent.same() { continue }
            let expected = if file.published { file.edit.after.as_ref() } else { None };
            if read(root, &file.edit.name).as_ref().map(Option::as_ref) != Some(expected) { continue }
            // Move the result aside before undoing it. Recheck the displaced
            // bytes so a concurrent save is never unlinked as our own.
            let undo = format!("{}.undo", file.backup);
            if file.published {
                if !file.parent.move_new(file.leaf, &undo) { continue }
                if read(&file.parent.path, &undo).as_ref() != Some(&file.edit.after) {
                    file.parent.move_new(&undo, file.leaf);
                    continue;
                }
            }
            if file.saved && !file.parent.move_new(&file.backup, file.leaf) {
                if file.published { file.parent.move_new(&undo, file.leaf); }
                continue;
            }
            if file.published && file.parent.same() {
                file.parent.remove(&undo);
            }
        }
        self.files.clear();
        self.parents.clear();
        while let Some(folder) = self.folders.pop() {
            if folder.same() {
                let path = folder.path.clone();
                drop(folder);
                let _ = fs::remove_dir(path);
            }
        }
    }

    fn finish(&self) -> bool {
        let mut clean = true;
        for file in self.files.iter().filter(|file| file.saved) {
            if !file.parent.same() || read(&file.parent.path, &file.backup).as_ref() != Some(&file.edit.before) {
                clean = false;
                continue;
            }
            file.parent.remove(&file.backup);
            clean &= matches!(file.parent.path.join(&file.backup).symlink_metadata(),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound);
        }
        clean
    }
}

#[cfg(test)]
#[path = "return_tests.rs"]
mod tests;
