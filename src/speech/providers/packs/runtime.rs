//! Only a voice-pack action may install an engine. Playback is always offline.
//! The old rhasspy macos_aarch64 tarball contains an Intel binary without
//! its dylibs. Use the upstream arm64 wheel with a private, isolated Python.
//! No pip, shell, system Python, or unpinned dependency resolution.
use crate::{atomic_file, os_fs, speech::local::{cancel::Cancel, verify}};
use sha2::{Digest, Sha256};
use std::{fs, path::{Path, PathBuf}, process::Stdio};

pub(crate) struct Archive {
    pub url: &'static str,
    pub size: u64,
    pub digest: &'static str,
}

#[cfg(target_os = "macos")]
const ARCHIVES: &[Archive] = &[
    Archive {
        url: "https://github.com/OHF-Voice/piper1-gpl/releases/download/v1.9.3/piper_tts-1.9.3-cp39-abi3-macosx_11_0_arm64.whl",
        size: 34800870, digest: "8b45d4c01c5e1489333de5a980e3083015aac380b6b1025083fb032baa195df3",
    },
    Archive {
        url: "https://github.com/astral-sh/python-build-standalone/releases/download/20260127/cpython-3.12.12%2B20260127-aarch64-apple-darwin-install_only_stripped.tar.gz",
        size: 17661455, digest: "ce209e54ac17f731b5f257ff419b55a445fcf65035e303bbbc5708d67dfe59d8",
    },
    Archive {
        url: "https://files.pythonhosted.org/packages/66/ee/560deadcdde6c2f90200450d5938f63a34b37e27ebff162810f716f6a230/numpy-2.2.6-cp312-cp312-macosx_11_0_arm64.whl",
        size: 14119362, digest: "de749064336d37e340f640b05f24e9e3dd678c57318c7289d222a8a2f543e90c",
    },
    Archive {
        url: "https://files.pythonhosted.org/packages/48/70/ca2a4d38a5deccd98caa145581becb20c53684f451e89eb3a39915620066/onnxruntime-1.22.1-cp312-cp312-macosx_13_0_universal2.whl",
        size: 34342883, digest: "a938d11c0dc811badf78e435daa3899d9af38abee950d87f3ab7430eb5b3cf5a",
    },
    Archive {
        url: "https://files.pythonhosted.org/packages/9a/70/875f4a23bfc4731703a5835487d0d2fb999031bd415e7d17c0ae615c18b7/pathvalidate-3.3.1-py3-none-any.whl",
        size: 24305, digest: "5263baab691f8e1af96092fa5137ee17df5bdfbd6cff1fcac4d6ef4bc2e1735f",
    },
];

#[cfg(windows)]
const ARCHIVES: &[Archive] = &[Archive {
    url: "https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_windows_amd64.zip",
    size: 22477236, digest: "f3c58906402b24f3a96d92145f58acba6d86c9b5db896d207f78dc80811efcea",
}];

#[cfg(target_os = "macos")]
const TREE: &str = "f0e9448e6fbe71840d539d155a1e093cc0f66355ea8dc15f4fd35904b2b19b67";
#[cfg(windows)]
const TREE: &str = "ceadc6acf4e356d58d70593c2477cdf9502d1aa0ef0c9c07edcc85a43b1280b9";

fn root() -> PathBuf { crate::config::data_dir().join("piper") }
fn entry() -> &'static str { if cfg!(windows) { "piper.exe" } else { "python/bin/python3.12" } }
fn managed() -> PathBuf { root().join(TREE).join(entry()) }

/// Pin the unpacked files too. In particular a replacement extension module,
/// DLL or importable Python file must not run under a verified executable.
fn fingerprint(dir: &Path, stop: &Cancel) -> Option<String> {
    if !dir.symlink_metadata().ok()?.is_dir() { return None }
    let mut pending = vec![dir.to_owned()];
    let mut files = Vec::new();
    while let Some(folder) = pending.pop() {
        for child in fs::read_dir(folder).ok()? {
            let item = child.ok()?;
            let path = item.path();
            if stop.is_cancelled() || files.len() > 4000 { return None }
            let kind = item.file_type().ok()?;
            if kind.is_dir() {
                pending.push(path);
            } else {
                if !kind.is_file() && !kind.is_symlink() { return None }
                let name = path.strip_prefix(dir).ok()?.to_str()?;
                if cfg!(unix) && name.contains('\\') { return None }
                files.push(name.replace('\\', "/"));
            }
        }
    }
    files.sort_unstable();
    let mut tree = Sha256::new();
    for name in files {
        let path = dir.join(&name);
        tree.update(name.as_bytes());
        if path.is_symlink() {
            tree.update(b"\0L");
            tree.update(fs::read_link(path).ok()?.to_str()?.as_bytes());
        } else {
            tree.update(b"\0F");
            let hash = verify::sha256_of(&path, &mut |_| {}, stop).ok()?;
            for i in (0..64).step_by(2) {
                tree.update([u8::from_str_radix(&hash[i..i+2], 16).ok()?]);
            }
        }
        tree.update([0]);
    }
    Some(tree.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn intact(dir: &Path, stop: &Cancel) -> Option<()> {
    (fingerprint(dir, stop)? == TREE).then_some(())
}

pub(crate) fn verified(binary: &Path, stop: &Cancel) -> bool {
    binary != managed() || intact(&root().join(TREE), stop).is_some()
}

#[cfg(target_os = "macos")]
pub(crate) fn arguments(binary: &Path, command: &mut std::process::Command) {
    if binary == managed() {
        command.args(["-I", "-S", "-B", "-c",
            "import sys,runpy; sys.path.insert(0,sys.argv.pop(1)); runpy.run_module('piper_tts',run_name='__main__')"])
            .arg(root().join(TREE));
    }
}

fn executable(path: &Path) -> bool {
    if !path.is_absolute() || os_fs::is_far(path) || !path.is_file() { return false }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(windows)]
    { path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) }
}

fn installed(saved: &str, stop: &Cancel) -> Option<PathBuf> {
    let name = if cfg!(windows) { "piper.exe" } else { "piper" };
    let mut paths = vec![PathBuf::from(saved)];
    if let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_owned)) {
        paths.extend([dir.join("..").join("Resources").join("speech").join(name), dir.join("speech").join(name)]);
    }
    paths.extend([managed(), root().join(name)]);
    #[cfg(target_os = "macos")]
    paths.extend(["/opt/homebrew/bin/piper".into(), "/usr/local/bin/piper".into()]);
    paths.push(crate::agents::on_path(name));
    paths.into_iter().find(|p| executable(p) && verified(p, stop))
}

#[cfg(windows)]
pub(crate) fn system_tool(name: &str) -> PathBuf {
    use std::env::var;
    var("SystemRoot").ok().map(PathBuf::from).filter(|dir| dir.is_absolute())
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32").join(name)
}

pub(crate) fn resolve(saved: &str, stop: &Cancel, mut fetch: impl FnMut(&Archive, &Path) -> Option<()>) -> Option<String> {
    if let Some(path) = installed(saved, stop) { return path.into_os_string().into_string().ok() }
    if !cfg!(any(all(target_os = "macos", target_arch = "aarch64"), all(windows, target_arch = "x86_64")))
        || stop.is_cancelled() || os_fs::is_far(&root()) { return None }
    atomic_file::private_folder(&root()).ok()?;
    let stage = atomic_file::fresh_private_folder(&root(), "install").ok()?;
    let result = (|| {
        let archive = stage.join("archive");
        let unpack = stage.join("piper");
        atomic_file::private_folder(&unpack).ok()?;
        for pin in ARCHIVES {
            fetch(pin, &archive)?;
            if verify::size_of(&archive).ok()? != pin.size
                || verify::sha256_of(&archive, &mut |_| {}, stop).ok()? != pin.digest { return None }
            #[cfg(target_os = "macos")]
            let mut tar = crate::os_exec::command("/usr/bin/tar");
            #[cfg(windows)]
            let mut tar = crate::os_exec::command(system_tool("tar.exe"));
            let dest = if cfg!(windows) { &stage } else { &unpack };
            if !tar.arg("-xf").arg(&archive).arg("-C").arg(dest).stdin(Stdio::null()).stdout(Stdio::null())
                .stderr(Stdio::null()).status().ok()?.success() { return None }
            fs::remove_file(&archive).ok()?;
        }
        intact(&unpack, stop)?;
        if !executable(&unpack.join(entry())) || stop.is_cancelled() { return None }
        if os_fs::rename_over(&unpack, root().join(TREE)).is_err() {
            // Another window may have installed this release. Only move a
            // damaged copy aside once its replacement has passed every check.
            let previous = root().join(TREE);
            if intact(&previous, stop).is_none() {
                if stop.is_cancelled() { return None }
                let backup = atomic_file::fresh_private_folder(&root(), "damaged").ok()?.join(TREE);
                os_fs::rename_over(&previous, &backup).ok()?;
                if os_fs::rename_over(&unpack, &previous).is_err() {
                    let _ = os_fs::rename_over(backup, &previous);
                    return None
                }
            }
        }
        managed().into_os_string().into_string().ok()
    })();
    let _ = fs::remove_dir_all(stage);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    #[test]
    fn a_replaced_library_or_an_extra_module_invalidates_the_installation() {
        let scratch = Scratch::new("piper-runtime");
        let dir = scratch.create();
        let stop = Cancel::new();
        let library = dir.join("runtime.dll");
        let write = |path: &Path, bytes: &[u8]| atomic_file::write_quick(path, bytes, atomic_file::PRIVATE).unwrap();
        write(&library, b"original");
        let clean = fingerprint(dir, &stop).unwrap();
        write(&library, b"replaced");
        assert_ne!(fingerprint(dir, &stop).unwrap(), clean);
        write(&library, b"original");
        assert_eq!(fingerprint(dir, &stop).unwrap(), clean);
        write(&dir.join("extra.py"), b"extra");
        assert_ne!(fingerprint(dir, &stop).unwrap(), clean);
        stop.cancel();
        assert!(fingerprint(dir, &stop).is_none());
    }
}
