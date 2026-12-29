//! Files of the project that a task is told to read: each is looked at as it is now, and found again, the same, when the task is started.
//!
//! A reference is a NAME. Cursio never reads the file for the packet: the agent reads it with its own tools, held by its own mode, so what a reference puts in the packet is a path and nothing of
//! the file's content. The path is looked at twice: when the preview is made, where a name that cannot be used is left out and the preview says so, and again at the start, where a path that
//! now leads somewhere else (a file taken away, a folder put in its place, a link that points out of the project) stops the start. What a file is called does not make it safe to hand over, so names
//! that are usually secrets (`.env`, keys, tokens and the like) and git's own files are left out by name, as is anything that a link leads out of the project to.

use std::path::{Component, Path};

/// Whether a reference is a file or a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    File,
    Folder,
}

/// A path of the project that was looked at: how it was written, and where it really is.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileRef {
    /// The path as the packet says it: from the folder the task works in, with `/` between the parts and nothing that climbs.
    pub path: String,
    pub kind: Kind,
    /// Where it really lies, from the same folder, every link followed. A path that leads elsewhere later is not the one that was shown.
    pub real: String,
}

/// Why a path is not used, or is no longer the one that was shown.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Why {
    /// It is empty, too long, or made of something that is not a path of the project (a drive, a root, a part that climbs).
    NotAPath,
    /// It is not there.
    Missing,
    /// It is, or a link in it leads, outside the folder the task works in.
    Outside,
    /// Its name is one that usually holds a secret.
    Credential,
    /// It is git's own.
    GitInternals,
    /// It is neither a file nor a folder.
    NotUsable,
    /// The disk would not say (the words say why).
    Unreadable { words: String },
    /// It was there, and what lies at the path now is not what was shown.
    Swapped,
}

impl Why {
    /// A short code that is kept in a record in place of the path's words.
    pub fn code(&self) -> &'static str {
        match self {
            Why::NotAPath => "not-a-path",
            Why::Missing => "missing",
            Why::Outside => "outside",
            Why::Credential => "credential-name",
            Why::GitInternals => "git-internals",
            Why::NotUsable => "not-usable",
            Why::Unreadable { .. } => "unreadable",
            Why::Swapped => "swapped",
        }
    }

    pub fn words(&self) -> String {
        match self {
            Why::NotAPath => "it is not a path inside the folder the task works in".to_string(),
            Why::Missing => "it is not there".to_string(),
            Why::Outside => "it, or a link in it, leads out of the folder the task works in".to_string(),
            Why::Credential => "its name is one that usually holds a secret".to_string(),
            Why::GitInternals => "it is git's own".to_string(),
            Why::NotUsable => "it is neither a file nor a folder".to_string(),
            Why::Unreadable { words } => format!("the disk would not say ({words})"),
            Why::Swapped => "what lies there now is not the file that was shown: it was replaced, or a link was put in its place".to_string(),
        }
    }
}

/// The longest path that is taken, in bytes.
const MOST_PATH: usize = 240;

/// Names that usually hold a secret, whole and in lower case.
const SECRET_NAMES: &[&str] = &[
    ".npmrc", ".netrc", ".pypirc", ".pgpass", ".git-credentials", ".htpasswd", ".vault-token", "kubeconfig", "credentials",
    "auth.json", "token.json", "credentials.json",
];
/// Beginnings of names that usually hold a secret (the key pairs of ssh and a cloud's service accounts), in lower case. A public key is no secret.
const SECRET_STARTS: &[&str] = &["id_rsa", "id_dsa", "id_ecdsa", "id_ed25519", "service-account"];
/// Endings of names that usually hold a secret, in lower case.
const SECRET_ENDINGS: &[&str] = &[".pem", ".key", ".p12", ".p8", ".pfx", ".jks", ".keystore", ".kdbx", ".ppk", ".gpg", ".asc", ".tfstate", ".tfvars", ".kubeconfig"];
/// Words that, anywhere in a name, say it holds a secret, in lower case.
const SECRET_WORDS: &[&str] = &["secret", "credential", "password", "passwd", "private_key", "private-key", "privatekey"];
/// Folders that hold a person's logins, in lower case.
const SECRET_FOLDERS: &[&str] = &[".ssh", ".aws", ".gnupg", ".kube", ".docker", ".azure"];
/// What an environment file is called when it is a sample to copy from, and holds no secret.
const SAMPLE_ENDINGS: &[&str] = &[".example", ".sample", ".template", ".dist"];

/// Whether this name is one that usually holds a secret.
fn credential_named(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let sample = SAMPLE_ENDINGS.iter().any(|end| lower.ends_with(end));
    lower == ".env"
        || lower == ".envrc"
        || (lower.starts_with(".env.") && !sample)
        || SECRET_NAMES.contains(&lower.as_str())
        || (SECRET_STARTS.iter().any(|start| lower.starts_with(start)) && !lower.ends_with(".pub"))
        || SECRET_ENDINGS.iter().any(|end| lower.ends_with(end))
        || SECRET_WORDS.iter().any(|word| lower.contains(word))
        || SECRET_FOLDERS.contains(&lower.as_str())
}

/// The names in a path, from its parts.
fn parts_of(path: &Path) -> impl Iterator<Item = String> + '_ {
    path.components().filter_map(|part| match part {
        Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
        _ => None,
    })
}

/// Why a path may not be used for its names alone: git's own, or a name that usually holds a secret.
fn named_out(path: &Path) -> Option<Why> {
    if parts_of(path).any(|name| name.eq_ignore_ascii_case(".git")) {
        return Some(Why::GitInternals);
    }
    parts_of(path).any(|name| credential_named(&name)).then_some(Why::Credential)
}

/// The path `raw` as the packet says it, and only if it is a path inside the folder: no root, no drive, no part that climbs, no control character, not empty or too long.
fn clean(raw: &str) -> Result<String, Why> {
    let text = raw.trim();
    if text.is_empty() || text.len() > MOST_PATH || text.chars().any(char::is_control) {
        return Err(Why::NotAPath);
    }
    // A packet may be reviewed on a different platform. Reject Windows
    // aliases and streams before joining a path or asking the disk.
    if text.split(['/', '\\']).any(|part| {
        part == ".." || part.contains(':') || crate::os_fs::names_a_device(part)
            || (part != "." && part.ends_with(['.', ' ']))
    }) || text.starts_with('\\') {
        return Err(Why::NotAPath);
    }
    let mut names = Vec::new();
    for part in Path::new(text).components() {
        match part {
            Component::Normal(name) => names.push(name.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return Err(Why::NotAPath),
        }
    }
    if names.is_empty() { Err(Why::NotAPath) } else { Ok(names.join("/")) }
}

/// The path `raw`, looked at in `folder` (a real place: links followed) as it is now: a file or folder that is there, that stays in `folder` whatever links lie in it, whose name and whose real
/// name are none that usually hold a secret, and that is not git's own.
pub fn resolve(folder: &Path, raw: &str) -> Result<FileRef, Why> {
    let path = clean(raw)?;
    if let Some(why) = named_out(Path::new(&path)) {
        return Err(why);
    }
    let joined = folder.join(&path);
    if let Err(error) = std::fs::symlink_metadata(&joined) {
        return Err(if matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) { Why::Missing } else { Why::Unreadable { words: crate::io_words::why(&error) } });
    }
    let real = crate::os_fs::canonical(&joined).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory => Why::Missing,
        _ => Why::Unreadable { words: crate::io_words::why(&error) },
    })?;
    if !crate::os_fs::is_within(&real, folder) || real == folder {
        return Err(Why::Outside);
    }
    let inside = real.strip_prefix(folder).map_err(|_| Why::Outside)?;
    // The preview stores the resolved name as text. A lossy conversion
    // would let two distinct link destinations share one approval.
    if inside.to_str().is_none() {
        return Err(Why::NotAPath);
    }
    if let Some(why) = named_out(inside) {
        return Err(why);
    }
    let meta = std::fs::metadata(&real).map_err(|error| Why::Unreadable { words: crate::io_words::why(&error) })?;
    let kind = if meta.is_file() {
        Kind::File
    } else if meta.is_dir() {
        Kind::Folder
    } else {
        return Err(Why::NotUsable);
    };
    Ok(FileRef { path, kind, real: parts_of(inside).collect::<Vec<_>>().join("/") })
}

/// Whether the reference is still the one that was shown: the path leads to the same place, of the same kind. A file that was edited is the same file (the agent reads what is there when it
/// reads); one that was replaced by another, or by a link, or by a folder, is not.
pub fn still_holds(folder: &Path, shown: &FileRef) -> Result<(), Why> {
    let now = resolve(folder, &shown.path)?;
    if now.kind != shown.kind || now.real != shown.real { Err(Why::Swapped) } else { Ok(()) }
}
