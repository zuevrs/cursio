use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const LIMIT: u64 = 128 * 1024;
const HOME_FOLDERS: &[&str] = &["Desktop", "Documents", "Downloads", "Library", "Pictures", "Music", "Movies", "AppData"];

pub(crate) fn allowed(root: &Path) -> bool {
    current_home().is_some_and(|home| permitted(root, &home, false))
}

// For the menu only. Opening the location always requires a fresh clearance.
pub(crate) fn location(root: &Path) -> bool {
    current_home().is_some_and(|home| permitted(root, &home, true))
}

fn current_home() -> Option<PathBuf> {
    let home = crate::procinfo::home()?;
    crate::os_fs::canonical(&home).ok()
}

fn permitted(root: &Path, home: &Path, cleared: bool) -> bool {
    if !root.is_absolute() || root.parent().is_none() || home.starts_with(root)
        || root.iter().any(|part| part.eq_ignore_ascii_case("assistant-homes"))
        || root.strip_prefix(home).is_ok_and(|below| below.iter().any(|name| name.to_string_lossy().starts_with('.')))
        || HOME_FOLDERS.iter().any(|name| root == home.join(name))
    {
        return false;
    }
    if root.parent() != home.parent() { return true }
    // A sibling can be another person's home. Only a live, exact grant
    // for a repository can qualify. Never infer authority from Git alone.
    if !cleared || !root.file_name().and_then(|leaf| leaf.to_str()).is_some_and(visible)
        || !metadata(root).is_some_and(|dir| dir.is_dir()) || crate::os_fs::canonical(root).ok().as_deref() != Some(root)
    {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let Some(owner) = metadata(home) else { return false };
        if metadata(root).is_none_or(|dir| dir.uid() != owner.uid()) { return false }
    }
    metadata(&root.join(".git")).is_some_and(|git| git.is_dir())
        && metadata(&root.join(".git").join("HEAD")).is_some_and(|head| head.is_file())
        && HOME_FOLDERS.iter().chain([".ssh", ".config", "NTUSER.DAT"].iter()).all(|name| {
            root.join(name).symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        })
}

pub(crate) fn granted(place: &crate::assistants::boundary::Cleared) -> bool {
    let Some(home) = current_home() else { return false };
    let Ok(relative) = place.folder.strip_prefix(&place.root) else { return false };
    permitted(&place.root, &home, true)
        && (place.folder == place.root || permitted(&place.folder, &home, false))
        && (place.root.parent() != home.parent()
            || relative.iter().all(|part| part.to_str().is_some_and(visible)))
}

/// Only the exact stored home can cross the hidden application directory.
/// Its leaf can predate a rename. Never derive it from the current display name.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Directory(PathBuf, (u64, u64));

fn directory_id(root: &Path) -> Option<(u64, u64)> {
    let meta = metadata(root)?;
    if !meta.is_dir() || crate::os_fs::canonical(root).ok()? != root { return None }
    #[cfg(unix)]
    { crate::os_fs::file_identity(&meta) }
    #[cfg(windows)]
    { crate::os_query::file_identity(root) }
}

impl Directory {
    pub(crate) fn project(root: &Path) -> Option<Self> {
        if !allowed(root) { return None }
        Some(Self(root.to_owned(), directory_id(root)?))
    }

    pub(crate) fn cleared(place: &crate::assistants::boundary::Cleared) -> Option<Self> {
        if !granted(place) { return None }
        Some(Self(place.folder.clone(), directory_id(&place.folder)?))
    }

    pub(crate) fn personal(base: &Path, root: &Path, owner: &str) -> Option<Self> {
        let leaf = root.file_name()?.to_str()?;
        let parent = base.join(owner);
        let expected = parent.join(leaf);
        let valid = base.file_name()? == "assistant-homes" && root.is_absolute() && root == expected && !owner.is_empty()
            && Path::new(owner).file_name()?.to_str()? == owner
            && visible_leaf(leaf) && metadata(base)?.is_dir() && metadata(&parent)?.is_dir()
            && crate::os_fs::canonical(root).ok()? == root;
        if !valid { return None }
        Some(Self(expected, directory_id(root)?))
    }

    pub(crate) fn personal_folder(&self) -> bool {
        self.0.iter().any(|part| part.eq_ignore_ascii_case("assistant-homes"))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    pub(crate) fn list(&self, folder: &Path, filter: &str) -> Option<Listing> {
        self.checked(|| listing(&self.0, folder, filter))
    }

    /// Search names in this folder only. An explicit nested path uses the
    /// same component checks as preview, even outside the listing budget.
    pub(crate) fn find(&self, folder: &Path, query: &str) -> Option<Listing> {
        self.checked(|| {
            if query.len() > 4096 || query.chars().any(char::is_control) { return None }
            let mut list = listing(&self.0, folder, "")?;
            let needle = query.to_lowercase();
            list.entries.retain(|(_, name)| name.to_lowercase().contains(&needle));
            let relative = Path::new(query);
            if !query.is_empty() && relative.components().all(|part| matches!(part, Component::Normal(_)))
                && relative.file_name().is_some() && !query.ends_with('/')
                && !list.entries.iter().any(|(_, name)| name == query)
                && let Some(found) = locate(&self.0, &folder.join(relative))
                && let Some(meta) = metadata(&found)
            {
                list.entries.insert(0, (meta.is_dir(), query.to_owned()));
            }
            locate(&self.0, folder)?;
            Some(list)
        })
    }

    pub(crate) fn inspect(&self, name: &str) -> Option<Preview> {
        self.checked(|| preview(self, name))
    }

    // A rename followed by another folder at the same path must invalidate
    // pending reads, including those of a Thread below the granted root.
    fn checked<T>(&self, read: impl FnOnce() -> Option<T>) -> Option<T> {
        if directory_id(&self.0)? != self.1 { return None }
        let value = read()?;
        (directory_id(&self.0)? == self.1).then_some(value)
    }
}

fn visible_leaf(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
}

fn visible(name: &str) -> bool {
    if name.is_empty() || name.starts_with('.') || name.contains([':', '/', '\\'])
        || crate::assistant_tasks::evidence::private_path(name)
    {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    let stem = lower.split('.').next().unwrap_or_default();
    !matches!(stem, "credentials" | "secrets" | "id_rsa" | "id_ed25519" | "id_ecdsa" | "id_dsa" | "memory")
        && !name.chars().any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        && !["assistant-homes", "Library", "AppData", "Desktop", "Documents", "Downloads"].iter().any(|skip| name.eq_ignore_ascii_case(skip))
        && !matches!(Path::new(name).extension().and_then(|ext| ext.to_str()).unwrap_or_default().to_ascii_lowercase().as_str(),
            "pem" | "key" | "p12" | "pfx" | "kdbx")
}

// File identity alone does not distinguish a hard link into another home.
#[cfg(windows)]
pub(crate) fn single_name(file: &fs::File) -> bool {
    use std::os::windows::io::AsRawHandle;
    use std::ffi::c_void;
    #[repr(C)]
    #[derive(Default)]
    struct StandardInfo {
        allocation: i64,
        size: i64,
        links: u32,
        deleting: u8,
        directory: u8,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandleEx(handle: *mut c_void, class: i32, info: *mut c_void, length: u32) -> i32;
    }
    let mut info = StandardInfo::default();
    // SAFETY: FileStandardInfo (1) writes a FILE_STANDARD_INFO into the live buffer.
    let ok = unsafe {
        GetFileInformationByHandleEx(file.as_raw_handle(), 1, (&mut info as *mut StandardInfo).cast(), std::mem::size_of::<StandardInfo>() as u32)
    };
    ok != 0 && info.links == 1 && info.deleting == 0
}

fn metadata(path: &Path) -> Option<fs::Metadata> {
    let meta = path.symlink_metadata().ok()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 { return None }
        if meta.is_file() {
            use std::os::windows::fs::OpenOptionsExt;
            let file = fs::OpenOptions::new().access_mode(0).custom_flags(0x00200000).open(path).ok()?;
            if !single_name(&file) { return None }
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.is_file() && meta.nlink() != 1 { return None }
    }
    (!meta.is_symlink() && (meta.is_file() || meta.is_dir())).then_some(meta)
}

fn locate(root: &Path, relative: &Path) -> Option<PathBuf> {
    if !metadata(root)?.is_dir() || crate::os_fs::canonical(root).ok()? != root {
        return None;
    }
    let mut found = root.to_owned();
    for part in relative.components() {
        let Component::Normal(name) = part else { return None };
        if !visible(name.to_str()?) { return None }
        found.push(name);
        metadata(&found)?;
    }
    (crate::os_fs::canonical(&found).ok()? == found).then_some(found)
}

pub(crate) fn resolve(root: &Path, relative: &str) -> Option<PathBuf> {
    if !allowed(root) { return None }
    regular(root, relative)
}

fn regular(root: &Path, relative: &str) -> Option<PathBuf> {
    let found = locate(root, Path::new(relative))?;
    metadata(&found)?.is_file().then_some(found)
}

pub(crate) struct Listing {
    pub entries: Vec<(bool, String)>,
    pub limited: bool,
}

fn listing(root: &Path, folder: &Path, filter: &str) -> Option<Listing> {
    let dir = locate(root, folder)?;
    let mut items = dir.read_dir().ok()?;
    let mut entries = Vec::new();
    for item in items.by_ref().take(4096) {
        let item = item.ok()?;
        let Ok(name) = item.file_name().into_string() else { continue };
        if !visible(&name) { continue }
        let Some(meta) = metadata(&item.path()) else { continue };
        if meta.is_dir() || filter.is_empty() || name.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case(filter)) {
            entries.push((meta.is_dir(), name));
        }
    }
    entries.sort_by_cached_key(|(folder, name)| (!folder, name.to_lowercase()));
    locate(root, folder)?;
    Some(Listing { entries, limited: items.next().is_some() })
}

pub(crate) enum Preview {
    Text(String),
    Large,
    Binary,
}

fn preview(directory: &Directory, name: &str) -> Option<Preview> {
    let root = directory.path();
    let path = regular(root, name)?;
    let before = metadata(&path)?;
    if before.len() > LIMIT { return Some(Preview::Large) }
    #[cfg(windows)]
    let expected = crate::os_query::file_identity(&path)?;
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Darwin's O_NOFOLLOW_ANY also rejects a swapped parent.
        #[cfg(target_os = "macos")]
        options.custom_flags(crate::os_fs::O_NONBLOCK | 0x20000000);
        #[cfg(not(target_os = "macos"))]
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x00200000);
    }
    let file = options.open(&path).ok()?;
    let opened = file.metadata().ok()?;
    if !opened.is_file() { return None }
    let unchanged = || {
        if regular(root, name)? != path { return None }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let same = |m: &fs::Metadata| (m.dev(), m.ino()) == (opened.dev(), opened.ino()) && m.nlink() == 1;
            if !same(&before) || !same(&metadata(&path)?) { return None }
        }
        #[cfg(windows)]
        if !single_name(&file) || crate::os_query::held_identity(&file)? != expected || crate::os_query::file_identity(&path)? != expected {
            return None;
        }
        Some(())
    };
    unchanged()?;
    // The path and handle can agree on a replacement tree. Recheck
    // the held directory before taking any bytes from that handle.
    if directory_id(root)? != directory.1 { return None }
    let mut bytes = Vec::new();
    (&file).take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT { return Some(Preview::Large) }
    unchanged()?;
    Some(match String::from_utf8(bytes) {
        Ok(words) if !words.chars().any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n')) => Preview::Text(crate::report::redact(&words)),
        _ => Preview::Binary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(root: &Path, folder: &Path, filter: &str) -> Option<Listing> {
        Directory::project(root)?.list(folder, filter)
    }

    fn inspect(root: &Path, file: &str) -> Option<Preview> {
        Directory::project(root)?.inspect(file)
    }

    #[test]
    fn only_a_cleared_repository_can_open_beside_home() {
        let Fixture(ref base) = Fixture::new("beside");
        let home = base.join("person");
        let _pin = crate::procinfo::pin_home_in_test(home.clone());
        let project = base.join("orchard");
        fs::create_dir(&home).unwrap();
        fs::create_dir(&project).unwrap();
        for broad in [base, &home, &home.join("Downloads"), &home.join(".local/data"), &base.join("assistant-homes")] {
            assert!(!permitted(broad, &home, true));
        }
        assert!(!location(&project));
        fs::create_dir(project.join(".git")).unwrap();
        fs::write(project.join(".git/HEAD"), "ref: refs/heads/trunk\n").unwrap();
        for _ in 0..2 {
            assert!(Directory::project(&project).is_none());
            let place = crate::assistants::boundary::Cleared {
                project: crate::assistants::id::ProjectId::of("", &project),
                root: project.clone(), folder: project.clone(),
            };
            let dir = Directory::cleared(&place).unwrap();
            fs::write(project.join("summary"), "checked").unwrap();
            assert!(matches!(dir.inspect("summary"), Some(Preview::Text(text)) if text == "checked"));
            assert!(Directory::cleared(&crate::assistants::boundary::Cleared {
                folder: project.join(".git"), ..place.clone()
            }).is_none());
            fs::create_dir(project.join(".ssh")).unwrap();
            assert!(Directory::cleared(&place).is_none());
            fs::remove_dir(project.join(".ssh")).unwrap();
        }
        #[cfg(unix)]
        {
            fs::rename(project.join(".git"), base.join("admin")).unwrap();
            std::os::unix::fs::symlink(base.join("admin"), project.join(".git")).unwrap();
            assert!(!permitted(&project, &home, true));
        }
    }

    #[test]
    fn direct_lookup_rechecks_hidden_components_links_and_replaced_roots() {
        let Fixture(ref base) = Fixture::new("lookup");
        let project = base.join("project");
        let outside = base.join("neighbor");
        fs::create_dir_all(project.join("data")).unwrap();
        fs::create_dir_all(project.join(".private")).unwrap();
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("log"), "other").unwrap();
        let dir = Directory::project(&project).unwrap();
        let find = |name| dir.find(Path::new(""), name).unwrap().entries;
        for name in [
            ".private/log", "data/session.key", "data/credentials.json", "data/MEMORY.md",
            "data/secret.json", "data/archive.keystore", "data/id_ed25519_backup",
        ] {
            fs::write(project.join(name), "restricted").unwrap();
            assert!(find(name).is_empty());
            assert!(dir.inspect(name).is_none());
        }
        fs::hard_link(outside.join("log"), project.join("data/link")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, project.join("jump")).unwrap();
        let absolute = outside.join("log");
        for name in ["data/link", "jump/log", "../neighbor/log", "data/../../neighbor/log", absolute.to_str().unwrap()] {
            assert!(find(name).is_empty());
            assert!(dir.inspect(name).is_none());
        }
        fs::write(project.join("data/log"), "api_key=synthetic_value").unwrap();
        assert!(matches!(dir.inspect("data/log"), Some(Preview::Text(words)) if !words.contains("synthetic_value")));
        let away = base.join("away");
        fs::rename(&project, &away).unwrap();
        fs::rename(&outside, &project).unwrap();
        assert!(dir.find(Path::new(""), "log").is_none());
        fs::rename(&project, &outside).unwrap();
        fs::rename(&away, &project).unwrap();
        assert_eq!(find("data/log"), [(false, "data/log".into())]);
    }

    #[test]
    fn personal_access_tracks_the_owner_and_survives_a_display_rename() {
        let Fixture(ref base) = Fixture::new("personal");
        let homes = base.join("assistant-homes");
        let mine = homes.join("one/Original");
        let theirs = homes.join("two/Original");
        for root in [&mine, &theirs] {
            fs::create_dir_all(root).unwrap();
            fs::write(root.join("note"), root.parent().unwrap().file_name().unwrap().to_str().unwrap()).unwrap();
            assert!(Directory::project(root).is_none());
        }
        assert!(Directory::personal(base, &mine, "one").is_none());
        assert!(resolve(&mine, "note").is_none());
        let own = || Directory::personal(&homes, &mine, "one");
        for _ in 0..2 {
            assert!(Directory::personal(&homes, &theirs, "one").is_none());
            assert!(Directory::personal(&homes, &mine, "two").is_none());
            let dir = own().unwrap();
            assert!(matches!(dir.inspect("note"), Some(Preview::Text(t)) if t == "one"));
            assert!(dir.inspect("../../two/Original/note").is_none());
            fs::rename(&mine, base.join("away")).unwrap();
            assert!(own().is_none());
            assert!(dir.list(Path::new(""), "").is_none());
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(&theirs, &mine).unwrap();
                assert!(own().is_none());
                assert!(dir.inspect("note").is_none());
                fs::remove_file(&mine).unwrap();
            }
            fs::rename(base.join("away"), &mine).unwrap();
        }
    }

    struct Fixture(PathBuf);

    impl Fixture {
        fn new(case: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("files-{}-{case}", std::process::id()));
            fs::create_dir(&folder).unwrap();
            Self(crate::os_fs::canonical(folder).unwrap())
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn filter_keeps_directories_and_back_restores_the_parent() {
        let Fixture(ref root) = Fixture::new("filter");
        fs::create_dir(root.join("src")).unwrap();
        fs::write(root.join("one.rs"), "pub mod child;").unwrap();
        fs::write(root.join("notes.txt"), "review").unwrap();
        fs::write(root.join("src/child.RS"), "pub fn hello() {}").unwrap();
        for _ in 0..2 {
            let top = list(root, Path::new(""), "rs").unwrap();
            assert!(!top.limited);
            assert_eq!(top.entries, [(true, "src".into()), (false, "one.rs".into())]);
            let child = list(root, Path::new("src"), "rs").unwrap();
            assert_eq!(child.entries, [(false, "child.RS".into())]);
            assert!(matches!(inspect(root, "src/child.RS"), Some(Preview::Text(text)) if text.contains("hello")));
            assert_eq!(list(root, Path::new(""), "").unwrap().entries.len(), 3);
        }
    }

    #[test]
    fn held_directory_rejects_reuse_until_the_original_returns() {
        let Fixture(ref base) = Fixture::new("reuse");
        let root = base.join("thread");
        let away = base.join("away");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("memo"), "mine").unwrap();
        let held = Directory::project(&root).unwrap();
        for _ in 0..2 {
            fs::rename(&root, &away).unwrap();
            fs::create_dir(&root).unwrap();
            fs::write(root.join("memo"), "other").unwrap();
            assert!(held.list(Path::new(""), "").is_none());
            assert!(held.inspect("memo").is_none());
            // Simulate a swap after the outer check but before opening.
            assert!(preview(&held, "memo").is_none());
            fs::remove_dir_all(&root).unwrap();
            fs::rename(&away, &root).unwrap();
            assert!(matches!(held.inspect("memo"), Some(Preview::Text(t)) if t == "mine"));
        }
    }

    #[test]
    fn moving_and_restoring_a_project_and_replacing_a_file() {
        let Fixture(ref base) = Fixture::new("move");
        let project = base.join("project");
        fs::create_dir(&project).unwrap();
        fs::write(project.join("file"), "first").unwrap();
        fs::rename(&project, base.join("away")).unwrap();
        assert!(list(&project, Path::new(""), "").is_none());
        assert!(inspect(&project, "file").is_none());
        fs::rename(base.join("away"), &project).unwrap();
        assert!(matches!(inspect(&project, "file"), Some(Preview::Text(text)) if text == "first"));
        fs::write(project.join("file"), "second").unwrap();
        assert!(matches!(inspect(&project, "file"), Some(Preview::Text(text)) if text == "second"));
    }

    #[test]
    fn a_folder_cannot_name_another_assistants_file() {
        let Fixture(ref base) = Fixture::new("isolation");
        let own = base.join("one");
        let other = base.join("two");
        fs::create_dir(&own).unwrap();
        fs::create_dir(&other).unwrap();
        fs::write(other.join("memo"), "private").unwrap();
        fs::create_dir(own.join("assistant-homes")).unwrap();
        fs::write(own.join("assistant-homes/memo"), "private").unwrap();
        for file in ["", "..", "gone.rs", "/etc/passwd", "C:\\file", "../two/memo", "assistant-homes/memo", "memo", "C:\\memo", "memo:stream", ".env"] {
            assert!(inspect(&own, file).is_none());
        }
        assert!(inspect(&own, other.join("memo").to_str().unwrap()).is_none());
        assert!(list(&own, Path::new(""), "").unwrap().entries.is_empty());
        assert!(!allowed(&own.join("assistant-homes/one/room")));
        fs::hard_link(other.join("memo"), own.join("alias")).unwrap();
        assert!(inspect(&own, "alias").is_none());
        assert!(resolve(&own, "alias").is_none());
        fs::remove_file(own.join("alias")).unwrap();
        assert!(matches!(inspect(&other, "memo"), Some(Preview::Text(_))));
        assert!(list(&own, Path::new(""), "").unwrap().entries.is_empty());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&other, own.join("out")).unwrap();
            std::os::unix::fs::symlink(other.join("memo"), own.join("name")).unwrap();
            assert!(list(&own, Path::new("out"), "").is_none());
            for file in ["out/memo", "name"] { assert!(inspect(&own, file).is_none()); }
        }
    }

    #[test]
    fn a_thread_scope_never_expands_to_a_parent_or_sibling() {
        let Fixture(ref base) = Fixture::new("folder");
        let project = base.join("project");
        fs::create_dir(&project).unwrap();
        let thread = project.join("thread");
        fs::create_dir(&thread).unwrap();
        fs::write(project.join("outside"), "other").unwrap();
        assert!(list(&thread, &project, "").is_none());
        assert!(list(&thread, Path::new(".."), "").is_none());
        assert!(inspect(&thread, "../outside").is_none());
        assert!(list(&thread, Path::new(""), "").unwrap().entries.is_empty());
    }

    #[test]
    fn bounded_text_and_non_text() {
        let Fixture(ref root) = Fixture::new("content");
        let file = root.join("data");
        for bytes in [&[0, 1][..], &[0xff], b"abc\0xyz"] {
            fs::write(&file, bytes).unwrap();
            assert!(matches!(inspect(root, "data"), Some(Preview::Binary)));
        }
        fs::File::create(&file).unwrap().set_len(1 << 33).unwrap();
        assert!(matches!(inspect(root, "data"), Some(Preview::Large)));
        fs::write(&file, "δ\n").unwrap();
        assert!(matches!(inspect(root, "data"), Some(Preview::Text(words)) if words == "δ\n"));
    }
}
