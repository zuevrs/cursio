//! The list of checksums that a release publishes as `SHA256SUMS`: a line for each file, the 64 letters of its SHA-256, a space, a space or a star (`shasum`
//! says which way the file was read) and the name. It is read after its signature has been checked, so a line that is not one of these is skipped and not an
//! error: the signer's own list may hold a line that this reader does not know, and the lines it does know are still what was signed.

/// The lines of a list that are one of the files' own: the checksum in lower case and the name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sums {
    lines: Vec<(String, String)>,
}

/// The checksum of a line and its name, when the line is `HASH  NAME` or `HASH *NAME`.
fn read_line(line: &str) -> Option<(String, String)> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (hash, rest) = line.split_at_checked(64)?;
    if !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let name = rest.strip_prefix(' ')?;
    let name = name.strip_prefix([' ', '*'])?;
    let name = name.strip_prefix("./").unwrap_or(name);
    (!name.is_empty()).then(|| (hash.to_ascii_lowercase(), name.to_string()))
}

impl Sums {
    pub fn parse(text: &str) -> Sums {
        Sums { lines: text.lines().filter_map(read_line).collect() }
    }

    /// The checksums that the list gives to the file `name`: none when it does not name it, more than one when it names it more than once.
    pub fn of<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.lines.iter().filter(move |(_, called)| called == name).map(|(hash, _)| hash.as_str())
    }

    /// Whether the list names the file `name`.
    pub fn names(&self, name: &str) -> bool {
        self.of(name).next().is_some()
    }

    /// Whether the list gives `hash` (in any case) to the file `name`.
    pub fn vouches(&self, name: &str, hash: &str) -> bool {
        let hash = hash.to_ascii_lowercase();
        self.of(name).any(|given| given == hash)
    }

    #[cfg(any(test, test_support))]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

#[cfg(test)]
mod tests;
