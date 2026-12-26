use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const LIMIT: u64 = 128 * 1024;

pub(crate) fn allowed(root: &Path) -> bool {
    root.is_absolute() && root.parent().is_some()
        && !root.iter().any(|part| part.eq_ignore_ascii_case("assistant-homes"))
        && !crate::procinfo::home().is_some_and(|home| {
            let home = crate::os_fs::canonical(&home).unwrap_or(home);
            home.starts_with(root) || home.parent() == root.parent()
                || root.strip_prefix(&home).is_ok_and(|below| below.iter().any(|name| name.to_string_lossy().starts_with('.')))
                ||
                ["Desktop", "Documents", "Downloads", "Library", "Pictures", "Music", "Movies", "AppData"]
                    .iter().any(|name| root == home.join(name))
        })
}

fn visible(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains([':', '/', '\\'])
        && !name.chars().any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        && !["assistant-homes", "Library", "AppData", "Desktop", "Documents", "Downloads"].iter().any(|skip| name.eq_ignore_ascii_case(skip))
        && !matches!(Path::new(name).extension().and_then(|ext| ext.to_str()).unwrap_or_default().to_ascii_lowercase().as_str(),
            "pem" | "key" | "p12" | "pfx" | "kdbx")
}

fn metadata(path: &Path) -> Option<fs::Metadata> {
    let meta = path.symlink_metadata().ok()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 { return None }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.is_file() && meta.nlink() != 1 { return None }
    }
    (!meta.is_symlink() && (meta.is_file() || meta.is_dir())).then_some(meta)
}

fn locate(root: &Path, relative: &Path) -> Option<PathBuf> {
    if !allowed(root) || !metadata(root)?.is_dir() || crate::os_fs::canonical(root).ok()? != root {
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
    let found = locate(root, Path::new(relative))?;
    metadata(&found)?.is_file().then_some(found)
}

pub(crate) struct Listing {
    pub entries: Vec<(bool, String)>,
    pub limited: bool,
}

pub(crate) fn list(root: &Path, folder: &Path, filter: &str) -> Option<Listing> {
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

pub(crate) fn inspect(root: &Path, name: &str) -> Option<Preview> {
    let path = resolve(root, name)?;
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
    if !opened.is_file() || resolve(root, name)? != path { return None }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let same = |m: &fs::Metadata| (m.dev(), m.ino()) == (opened.dev(), opened.ino()) && m.nlink() == 1;
        if !same(&before) || !same(&metadata(&path)?) { return None }
    }
    #[cfg(windows)]
    if crate::os_query::held_identity(&file)? != expected || crate::os_query::file_identity(&path)? != expected {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT { return Some(Preview::Large) }
    Some(match String::from_utf8(bytes) {
        Ok(words) if !words.chars().any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n')) => Preview::Text(words),
        _ => Preview::Binary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);

    impl Fixture {
        fn new(case: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("files-{}-{case}", std::process::id()));
            fs::create_dir(&folder).unwrap();
            Self(folder.canonicalize().unwrap())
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
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&other, own.join("out")).unwrap();
            std::os::unix::fs::symlink(other.join("memo"), own.join("name")).unwrap();
            fs::hard_link(other.join("memo"), own.join("alias")).unwrap();
            assert!(list(&own, Path::new("out"), "").is_none());
            for file in ["out/memo", "name", "alias"] { assert!(inspect(&own, file).is_none()); }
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
