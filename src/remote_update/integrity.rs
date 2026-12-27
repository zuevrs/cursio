//! Check the uncompressed bytes before running a program. SSH authenticates the
//! computer. A receipt detects file damage there, not a dishonest SSH server.
use super::{File, Read, DAMAGED, quote};
use sha2::{Digest, Sha256};
use std::io::Seek;

pub(super) fn fingerprint(file: &mut File) -> std::io::Result<String> {
    let mut hash = Sha256::new();
    let mut block = vec![0; 128 * 1024];
    loop {
        let count = file.read(&mut block)?;
        if count == 0 {
            break;
        }
        hash.update(&block[..count]);
    }
    file.rewind()?;
    Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

const HASH: &str = r#"digest() {
    if command -v sha256sum >/dev/null 2>&1; then sum=$(sha256sum < "$1") || return 1
    else sum=$(shasum -a 256 < "$1") || return 1; fi
    printf '%s' "${sum%% *}"
}
"#;

pub(super) fn upload(sum: &str) -> String {
    format!("{HASH}expected={}; [ \"$(digest \"$tmp\")\" = \"$expected\" ] || exit {DAMAGED}; ", quote(sum))
}

/// Publish before the binary. An interrupted attempt leaves no executable and a retry replaces the receipt.
pub(super) fn receipt(file: &str) -> String {
    format!(
        "mk=$(mktemp \"$dir/.receipt.XXXXXXXX\"); trap 'rm -f \"$tmp\" \"$mk\"' EXIT; \
         [ \"$(digest \"$tmp\")\" = \"$expected\" ] || exit {DAMAGED}; \
         printf '%s\\n' \"$expected\" > \"$mk\"; mv -f \"$mk\" \"$dir/.sha256-\"{file}; "
    )
}

/// Rollback and a retry without the helper can use the receipt. Older installations
/// have only the build probe unless the local program is available for comparison.
pub(super) fn candidate(file: &str, expected: Option<&str>) -> String {
    let expected = quote(expected.unwrap_or_default());
    format!(
        "{HASH}expected={expected}
         receipt=./.sha256-{file}
         [ ! -L \"$receipt\" ] || exit {DAMAGED}
         if [ -e \"$receipt\" ]; then
             [ -f \"$receipt\" ] || exit {DAMAGED}
             recorded=$(cat \"$receipt\")
             [ \"${{#recorded}}\" = 64 ] || exit {DAMAGED}
             [ -z \"$expected\" ] || [ \"$expected\" = \"$recorded\" ] || exit {DAMAGED}
             expected=$recorded
         fi
         check_file() {{
             [ -f {file} ] && [ ! -L {file} ] || return 1
             [ -z \"$expected\" ] || [ \"$(digest {file})\" = \"$expected\" ]
         }}
         check_file || exit {DAMAGED}
"
    )
}
