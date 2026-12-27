//! A pack is a pair, identified by both trusted hashes. Nothing in its URL
//! becomes a local filename. Only a complete directory can be selected.
use crate::speech::local::store::piper;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub(super) const MODEL: &str = "voice.onnx";
const FILES: [&str; 2] = [MODEL, "voice.onnx.json"];
const CAPS: [u64; 2] = [512 * 1024 * 1024, 1_048_576];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Fault {
    Input,
    Network,
    Size,
    Integrity,
    Storage,
    Busy,
    Cancelled,
    Selected,
}
impl From<io::Error> for Fault {
    fn from(_: io::Error) -> Self {
        Self::Storage
    }
}
pub(super) type Result<T> = std::result::Result<T, Fault>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Source {
    pub url: String,
    pub hashes: [String; 2],
}

fn digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Source {
    pub fn parse([url, model, config]: [&str; 3]) -> Result<Self> {
        // A public, direct file and its adjacent .json. Exclude credentials,
        // queries, fragments, ambiguous authorities and curl's URL glob syntax.
        let (host, path) = url.strip_prefix("https://").and_then(|s| s.split_once('/')).ok_or(Fault::Input)?;
        if url.len() > 4096
            || host.len() > 253
            || !host.contains('.')
            || host.split('.').any(|label| {
                label.is_empty()
                    || label.len() > 63
                    || label.starts_with('-')
                    || label.ends_with('-')
                    || !label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
            || !host.rsplit('.').next().is_some_and(|s| s.bytes().any(|b| b.is_ascii_alphabetic()))
            || !path.ends_with(".onnx")
            || path.split('/').any(|s| matches!(s, "" | "." | ".." | ".onnx"))
            || !path.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~/".contains(&b))
            || !digest(model)
            || !digest(config)
            || model.eq_ignore_ascii_case(config)
        {
            return Err(Fault::Input);
        }
        Ok(Self { url: url.into(), hashes: [model.to_ascii_lowercase(), config.to_ascii_lowercase()] })
    }

    pub(super) fn urls(&self) -> [String; 2] {
        [self.url.clone(), format!("{}.json", self.url)]
    }

    pub fn key(&self) -> String {
        self.hashes.join("-")
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Plan {
    pub source: Source,
    pub sizes: [u64; 2],
}

pub(super) trait Transport {
    fn size(&self, url: &str) -> Result<u64>;
    fn get(
        &self,
        url: &str,
        from: u64,
        size: u64,
        receive: &mut dyn FnMut(&mut dyn Read, u64) -> Result<()>,
    ) -> Result<()>;
}

pub(super) fn preview(source: Source, road: &impl Transport) -> Result<Plan> {
    let [model, json] = source.urls();
    let sizes = [road.size(&model)?, road.size(&json)?];
    validate(sizes)?;
    Ok(Plan { source, sizes })
}

fn validate(sizes: [u64; 2]) -> Result<()> {
    if sizes.into_iter().zip(CAPS).any(|(size, cap)| size == 0 || size > cap) {
        return Err(Fault::Size);
    }
    Ok(())
}

fn private(dir: &Path) -> Result<()> {
    let meta = dir.symlink_metadata()?;
    if !crate::os_fs::is_private_folder(&meta) {
        return Err(Fault::Storage);
    }
    Ok(())
}

fn regular(path: &Path) -> Result<u64> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() {
        return Err(Fault::Storage);
    }
    #[cfg(unix)]
    if meta.nlink() != 1 || meta.mode() & 0o177 != 0 {
        return Err(Fault::Storage);
    }
    Ok(meta.len())
}

fn create(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    options.mode(0o600);
    Ok(options.create_new(true).write(true).open(path)?)
}

// Locks are scoped to this app data directory. A crash releases the lock
// without expiring another window's transfer or trusting a pid file.
fn lock(root: &Path) -> Result<File> {
    if !root.is_absolute() {
        return Err(Fault::Storage);
    }
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    builder.recursive(true).create(root)?;
    private(root)?;
    let path = root.join(".lock");
    let file = if path.try_exists()? {
        regular(&path)?;
        File::open(path)?
    } else {
        create(&path)?
    };
    file.try_lock().map_err(|_| Fault::Busy)?;
    Ok(file)
}

fn managed(key: &str) -> Result<[&str; 2]> {
    let (a, b) = key.split_once('-').ok_or(Fault::Storage)?;
    if !digest(a) || !digest(b) || a == b || key.bytes().any(|b| b.is_ascii_uppercase()) {
        return Err(Fault::Storage);
    }
    Ok([a, b])
}

const RECEIPT: &str = ".managed";
const PART: &str = ".partial-";

// Record file identities before receiving bytes. A file substituted after
// interruption is never appended to, truncated, selected or removed.
fn receipt(dir: &Path, key: &str) -> Result<String> {
    let identity = |name: &str| -> Result<_> {
        let path = dir.join(name);
        regular(&path)?;
        Ok(crate::os_fs::file_identity(&path.symlink_metadata()?).ok_or(Fault::Storage)?)
    };
    serde_json::to_string(&("piper-v1", key, identity(FILES[0])?, identity(FILES[1])?)).map_err(|_| Fault::Storage)
}

fn owned(dir: &Path, key: &str) -> Result<()> {
    private(dir)?;
    let mark = dir.join(RECEIPT);
    let expected = receipt(dir, key)?;
    if regular(&mark)? != expected.len() as u64
        || fs::read(mark)? != expected.as_bytes()
        || fs::read_dir(dir)?.count() != FILES.len() + 1
    {
        return Err(Fault::Storage);
    }
    Ok(())
}

pub(super) fn partial(name: &str) -> Option<&str> {
    name.strip_prefix(PART)
}

pub(super) fn library(root: &Path) -> Result<Vec<String>> {
    if !root.try_exists()? {
        return Ok(Vec::new());
    }
    private(root)?;
    let mut packs = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let Some(key) = entry.file_name().to_str().map(str::to_owned) else { continue };
        let id = partial(&key).unwrap_or(&key);
        if managed(id).is_ok() && entry.file_type()?.is_dir() && owned(&entry.path(), id).is_ok() {
            packs.push(key);
        }
    }
    packs.sort();
    Ok(packs)
}

fn copy_body(
    input: &mut dyn Read,
    file: &mut piper::Part,
    start: u64,
    size: u64,
    tick: &mut dyn FnMut(u64) -> Result<()>,
) -> Result<()> {
    let mut done = start;
    let mut buf = vec![0; 64 * 1024];
    loop {
        tick(done)?;
        let n = input.read(&mut buf).map_err(|_| Fault::Network)?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > size {
            return Err(Fault::Size);
        }
        file.write_all(&buf[..n])?;
    }
    if done != size {
        return Err(Fault::Network);
    }
    Ok(())
}

pub(super) trait Check {
    fn check(&self, path: &Path, hash: &str, config: bool) -> Result<()>;
}

fn checked(dir: &Path, key: &str, check: &impl Check) -> Result<PathBuf> {
    owned(dir, key)?;
    let hashes = managed(key)?;
    let sizes = [regular(&dir.join(FILES[0]))?, regular(&dir.join(FILES[1]))?];
    validate(sizes)?;
    for (i, name) in FILES.iter().enumerate() {
        check.check(&dir.join(name), hashes[i], i == 1)?;
    }
    Ok(dir.join(MODEL))
}

pub(super) fn select(root: &Path, key: &str, check: &impl Check) -> Result<PathBuf> {
    managed(key)?;
    let _guard = lock(root)?;
    checked(&root.join(key), key, check)
}

pub(super) fn install(
    root: &Path,
    plan: &Plan,
    road: &impl Transport,
    check: &impl Check,
    tick: &mut dyn FnMut(u64) -> Result<()>,
) -> Result<PathBuf> {
    validate(plan.sizes)?;
    let key = plan.source.key();
    managed(&key)?;
    let _guard = lock(root)?;
    let ready = root.join(&key);
    if ready.try_exists()? {
        return checked(&ready, &key, check);
    }
    let stage = root.join(format!("{PART}{key}"));
    piper::prepare(&stage, FILES, RECEIPT, |stage| {
        private(stage)?;
        for name in FILES {
            create(&stage.join(name))?;
        }
        let mark = receipt(stage, &key)?;
        if !crate::atomic_file::write_new(&stage.join(RECEIPT), mark.as_bytes(), crate::atomic_file::PRIVATE)? {
            return Err(Fault::Storage);
        }
        Ok(())
    })?;
    private(&stage)?;
    let mut parts = [
        piper::Part::open(&stage.join(FILES[0]))?,
        piper::Part::open(&stage.join(FILES[1]))?,
    ];
    owned(&stage, &key)?;
    let mut base = 0;
    for (i, url) in plan.source.urls().iter().enumerate() {
        tick(base)?;
        let path = stage.join(FILES[i]);
        let size = plan.sizes[i];
        let part = &mut parts[i];
        let mut have = regular(&path)?;
        if have > size {
            // A new preview may have corrected an excessive length.
            owned(&stage, &key)?;
            part.reset()?;
            have = 0;
        }
        if have < size {
            road.get(url, have, size, &mut |body, start| {
                if start != have && start != 0 {
                    return Err(Fault::Network);
                }
                part.restart_at(start)?;
                copy_body(body, part, start, size, &mut |n| tick(base + n))
            })?;
        }
        part.finish()?;
        if regular(&path)? != size {
            return Err(Fault::Size);
        }
        if let Err(fault) = check.check(&path, &plan.source.hashes[i], i == 1) {
            if fault == Fault::Integrity {
                owned(&stage, &key)?;
                part.reset()?;
            }
            return Err(fault);
        }
        base += size;
    }
    tick(base)?;
    for part in &parts {
        part.ensure_current()?;
    }
    owned(&stage, &key)?;
    // A single directory publication for both streamed, synced files.
    crate::os_fs::rename_over(stage, &ready)?;
    Ok(ready.join(MODEL))
}

pub(super) fn remove(root: &Path, key: &str, selected: &str, check: &impl Check) -> Result<()> {
    let id = partial(key).unwrap_or(key);
    managed(id)?;
    let _guard = lock(root)?;
    let dir = root.join(key);
    owned(&dir, id)?;
    let path = dir.join(MODEL);
    if path == Path::new(selected) || (!selected.is_empty() && crate::os_fs::same_file(&path, Path::new(selected))) {
        return Err(Fault::Selected);
    }
    let trash = root.join(format!("{PART}{id}"));
    if partial(key).is_none() {
        checked(&dir, key, check)?;
        if trash.try_exists()? {
            return Err(Fault::Busy);
        }
        crate::os_fs::rename_over(dir, &trash)?;
    }
    owned(&trash, id)?;
    for file in FILES {
        fs::remove_file(trash.join(file))?;
    }
    fs::remove_file(trash.join(RECEIPT))?;
    fs::remove_dir(trash)?;
    Ok(())
}

#[cfg(all(test, unix))]
#[path = "tests.rs"]
mod tests;
