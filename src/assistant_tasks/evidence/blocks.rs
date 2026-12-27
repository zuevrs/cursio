//! The files of a patch, one by one, and the names that no text is taken from.
//!
//! A patch is read as text that git wrote with `a/` and `b/` in front of the names and no lines of context. Only what the headers and the marks of the lines say is used: a line that begins with `+`
//! was put in, one that begins with `-` was taken out, and a hunk says where its lines are in the file as it is now.

/// One file of a patch: its names, and its text from the line `diff --git` on.
#[derive(Clone, Copy, Debug)]
pub(super) struct Block<'a> {
    /// The name the file has now (the one it had, for a file that was deleted).
    pub path: &'a str,
    /// The name it had before, for a rename or a copy.
    pub was: Option<&'a str>,
    pub text: &'a str,
}

/// Git may C-quote non-ASCII names even with explicit prefixes. Decode
/// octal UTF-8 only in metadata. Never turn escaped controls into patch syntax.
pub(super) fn headers(patch: &str) -> std::borrow::Cow<'_, str> {
    if !patch.contains('\\') {
        return patch.into();
    }
    let mut out = String::with_capacity(patch.len());
    let mut metadata = false;
    for line in patch.split_inclusive('\n') {
        if line.starts_with("diff --git ") {
            metadata = true;
        } else if line.starts_with("@@") {
            metadata = false;
        }
        let decoded = metadata.then(|| decode_side(line.trim_end_matches('\n'))).flatten();
        if let Some(side) = decoded {
            out.push_str(&side);
            if line.ends_with('\n') {
                out.push('\n');
            }
        } else {
            out.push_str(line);
        }
    }
    out.into()
}

fn decode_side(line: &str) -> Option<String> {
    let prefix = ["--- ", "+++ ", "rename from ", "rename to ", "copy from ", "copy to "]
        .into_iter().find(|prefix| line.starts_with(prefix))?;
    let quoted = line[prefix.len()..].strip_prefix('"')?.strip_suffix('"')?;
    let mut bytes = Vec::new();
    let mut input = quoted.bytes();
    while let Some(byte) = input.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        let mut value = 0u8;
        for _ in 0..3 {
            let digit = input.next()?.checked_sub(b'0').filter(|n| *n < 8)?;
            value = value.checked_mul(8)?.checked_add(digit)?;
        }
        if value < 128 {
            return None;
        }
        bytes.push(value);
    }
    let name = String::from_utf8(bytes).ok()?;
    Some(format!("{prefix}{name}"))
}

/// The name that a `---` or a `+++` line gives: without the `a/` or `b/` before it, without the tab that git puts after a name that holds a blank, and none for `/dev/null`.
fn side<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
    let name = name.strip_suffix('\t').unwrap_or(name);
    (name != "/dev/null").then(|| name.strip_prefix(prefix).unwrap_or(name))
}

/// The names a block of a patch gives, from its own lines: the rename lines and the `+++` and `---` lines where there are any, else the header, which says the one name twice. A name that git put in
/// quotes (it holds a character that cannot stand in a header) is not read: such a file has no block here.
fn names(text: &str) -> Option<(&str, Option<&str>)> {
    let (mut old, mut new, mut from, mut to) = (None, None, None, None);
    for line in text.lines().take_while(|line| !line.starts_with("@@")).skip(1) {
        if let Some(name) = line.strip_prefix("--- ") {
            old = side(name, "a/");
        } else if let Some(name) = line.strip_prefix("+++ ") {
            new = side(name, "b/");
        } else if let Some(name) = line.strip_prefix("rename from ").or_else(|| line.strip_prefix("copy from ")) {
            from = Some(name);
        } else if let Some(name) = line.strip_prefix("rename to ").or_else(|| line.strip_prefix("copy to ")) {
            to = Some(name);
        }
    }
    let quoted = |name: &str| name.starts_with('"');
    if let Some(now) = to.or(new) {
        let was = from.or(old).filter(|was| *was != now);
        return (!quoted(now) && was.is_none_or(|was| !quoted(was))).then_some((now, was));
    }
    if let Some(gone) = old {
        return (!quoted(gone)).then_some((gone, None));
    }
    // A change of a mode alone has only the header, which says the one name twice: `a/NAME b/NAME`.
    let header = text.lines().next()?.strip_prefix("diff --git ")?;
    let half = header.len().checked_sub(1)? / 2;
    let (left, right) = (header.get(..half)?, header.get(half + 1..)?);
    if header.as_bytes().get(half) != Some(&b' ') || left.strip_prefix("a/")? != right.strip_prefix("b/")? {
        return None;
    }
    let name = &header[half + 1 + 2..];
    (!quoted(name)).then_some((name, None))
}

/// The files of a patch that the headers give names to, in the order that git wrote them.
pub(super) fn split(patch: &str) -> Vec<Block<'_>> {
    let mut starts = Vec::new();
    let mut offset = 0;
    for line in patch.split_inclusive('\n') {
        if line.starts_with("diff --git ") {
            starts.push(offset);
        }
        offset += line.len();
    }
    let mut blocks = Vec::new();
    for (index, start) in starts.iter().enumerate() {
        let end = starts.get(index + 1).copied().unwrap_or(patch.len());
        let text = &patch[*start..end];
        if let Some((path, was)) = names(text) {
            blocks.push(Block { path, was, text });
        }
    }
    blocks
}

/// The lines of a block that were put in, each with its number in the file as it is now, and the lines that were taken out. A file that is not text has none of either. The text of a line is as the
/// patch has it, with the end of the line cut off.
pub(super) struct Lines<'a> {
    pub added: Vec<(u32, &'a str)>,
    pub removed: Vec<&'a str>,
}

/// Where a hunk begins in the file as it is now: `@@ -OLD,N +NEW,M @@` is NEW.
fn starts_at(head: &str) -> Option<u32> {
    let rest = head.strip_prefix("@@ -")?;
    let new = rest.split_once(" +")?.1;
    new.split([',', ' ']).next()?.parse().ok()
}

/// The line, in the file as it is now, where the first change of a block begins; none for a block that has no hunk (a file that is not text, or a change of a mode alone).
pub(super) fn first_line(block: &Block<'_>) -> Option<u32> {
    block.text.lines().find(|line| line.starts_with("@@ ")).and_then(starts_at).map(|line| line.max(1))
}

/// The lines that a block put in and took out.
pub(super) fn lines<'a>(block: &Block<'a>) -> Lines<'a> {
    let mut lines = Lines { added: Vec::new(), removed: Vec::new() };
    let mut next: Option<u32> = None;
    for line in block.text.lines() {
        if line.starts_with("@@ ") {
            next = starts_at(line);
            continue;
        }
        let Some(number) = next else { continue };
        if let Some(text) = line.strip_prefix('+') {
            lines.added.push((number, text));
            next = Some(number.saturating_add(1));
        } else if let Some(text) = line.strip_prefix('-') {
            lines.removed.push(text);
        } else if line.starts_with(' ') {
            next = Some(number.saturating_add(1));
        }
    }
    lines
}

/// Whether a file by this name is one that no text is taken from: keys, credentials and the files that hold the secrets of an environment. Its name may be shown; none of its lines is kept.
pub(super) fn private_path(path: &str) -> bool {
    let lowered = path.to_lowercase().replace('\\', "/");
    let name = crate::os_paths::last_part(&lowered);
    let stem = name.split('.').next().unwrap_or("");
    let folder = |mark: &str| lowered.starts_with(&format!("{mark}/")) || lowered.contains(&format!("/{mark}/"));
    name == ".env"
        || name.starts_with(".env.")
        || [".pem", ".key", ".p12", ".pfx", ".keystore", ".jks", ".tfvars", ".kdbx"].iter().any(|ending| name.ends_with(ending))
        || name.starts_with("id_rsa")
        || name.starts_with("id_ed25519")
        || name.starts_with("id_ecdsa")
        || [".netrc", ".npmrc", ".pypirc", ".git-credentials", ".pgpass", "authorized_keys", "terraform.tfstate"].contains(&name)
        || matches!(stem, "credentials" | "secrets" | "secret")
        || [".ssh", ".aws", ".gnupg", ".kube"].iter().any(|mark| folder(mark))
}

/// The patch with the lines of every file that is a private name taken out: the header of each stays, so that the file is still named and its place in the patch is the same.
pub(super) fn without_private(blocks: &[Block<'_>]) -> String {
    let mut out = String::new();
    for block in blocks {
        if private_path(block.path) || block.was.is_some_and(private_path) {
            for line in block.text.lines().take_while(|line| !line.starts_with("@@")) {
                out.push_str(line);
                out.push('\n');
            }
            out.push_str("@@ -0,0 +0,0 @@ private name: its lines are not kept\n");
        } else {
            out.push_str(block.text);
        }
    }
    out
}
