//! Whether this computer can run a plugin that is a script: the tests that start a real Python or Node program ask first and, when they cannot, say why and pass.

use crate::plugin_scaffold::Language;
use std::process::{Command, Stdio};

/// Whether this computer runs the programs of `language`: a Python of 3.8 or newer, a Node of 18 or newer. It says what is wrong when it does not (no such
/// program, one that is too old, or one that the system refuses to start where the test runs), so that a test that ends there is told by its line `SKIPPED`.
pub fn has_interpreter(language: Language) -> bool {
    let (program, check): (&str, [&str; 2]) = match language {
        Language::Python => (if cfg!(windows) { "python" } else { "python3" }, ["-c", "import sys; sys.exit(0 if sys.version_info >= (3, 8) else 3)"]),
        Language::Node => ("node", ["-e", "process.exit(Number(process.versions.node.split('.')[0]) >= 18 ? 0 : 3)"]),
        Language::Rust => return false,
    };
    match Command::new(program).args(check).stdin(Stdio::null()).output() {
        Ok(output) if output.status.success() => true,
        Ok(output) => {
            println!("SKIPPED: `{program}` is too old, or is refused here, to run a {} plugin ({})", language.name(), String::from_utf8_lossy(&output.stderr).trim());
            false
        }
        Err(error) => {
            println!("SKIPPED: no `{program}` to run a {} plugin here ({error})", language.name());
            false
        }
    }
}
