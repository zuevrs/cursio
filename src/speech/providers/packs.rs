//! Use the same pack identities as the Settings downloader. A model and its
//! sidecar are one selection. Custom absolute paths remain a separate opt-in.
use super::{Platform, Provider, pins, registry};
use std::{borrow::Cow, path::Path, sync::LazyLock};
use crate::speech::local::{cancel::Cancel, verify};

#[derive(serde::Deserialize)]
pub(crate) struct Pack<'a> {
    #[serde(default)]
    pub path: &'a str,
    pub id: &'a str,
    #[serde(borrow)]
    pub hashes: [&'a str; 2],
    pub sizes: [u64; 2],
}

static VOICES: LazyLock<Vec<Pack<'static>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../settings_ui/voice_download/piper.json")).expect("invalid voice catalog")
});

pub(crate) fn voices(platform: Platform) -> &'static [Pack<'static>] {
    if registry(platform).any(|p| p == Provider::Piper) { &VOICES } else { &[] }
}

pub(crate) fn selected(model: &str) -> Cow<'_, str> {
    let Some(id) = model.strip_prefix("pack:") else { return Cow::Borrowed(model) };
    let Some(pack) = voices(Platform::this()).iter().find(|pack| pack.id == id) else { return Cow::Borrowed(model) };
    let path = crate::config::data_dir().join("piper-packs").join(pack.hashes.join("-")).join("voice.onnx");
    path.into_os_string().into_string().map(Cow::Owned).unwrap_or(Cow::Borrowed(model))
}

/// Prefer the selected voice. Only look up a second language among
/// already installed packs. The worker verifies both files before launch.
pub(crate) fn for_language(selected: &Path, language: &str) -> Option<std::path::PathBuf> {
    let root = crate::config::data_dir().join("piper-packs");
    let path = |pack: &Pack<'_>| root.join(pack.hashes.join("-")).join("voice.onnx");
    let matches = |pack: &Pack<'_>| pack.path.split('/').next() == Some(language);
    let packs = voices(Platform::this());
    let current = packs.iter().find(|pack| path(pack) == selected)?;
    if matches(current) { return None }
    packs.iter().filter(|pack| matches(pack)).map(path).find(|file| file.is_file())
}

/// Run on the synthesis worker. A replacement after selection must fail closed.
pub(crate) fn verified(path: &Path) -> bool {
    let root = crate::config::data_dir().join("piper-packs");
    if !path.starts_with(&root) { return true }
    let Some(dir) = path.parent().filter(|d| d.parent() == Some(root.as_path())) else { return false };
    let Some(key) = dir.file_name().and_then(|s| s.to_str()) else { return false };
    let Some((model, sidecar)) = key.split_once('-') else { return false };
    if path != dir.join("voice.onnx") || !pins::is_digest(model) || !pins::is_digest(sidecar) { return false }
    let expected = VOICES.iter().find(|p| p.hashes == [model, sidecar]).map(|p| p.sizes);
    let cancel = Cancel::new();
    [path.to_owned(), path.with_extension("onnx.json")].iter().enumerate().all(|(i, file)| {
        let Ok(size) = verify::size_of(file) else { return false };
        size > 0 && size <= [512 * 1024 * 1024, 1_048_576][i] && expected.is_none_or(|sizes| sizes[i] == size)
            && verify::sha256_of(file, &mut |_| {}, &cancel).is_ok_and(|hash| hash == [model, sidecar][i])
    })
}

#[cfg(any(target_os = "macos", windows))]
pub(crate) mod runtime;
