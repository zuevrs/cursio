//! The extension that the cards of pi and OpenCode put in the agent's own folder when they are given the folder (`install_or_remove_in`):
//! it is put in and taken out only where the file is Cursio's own, as `cursio hooks install` does (`plugins::command_in`), and a file of
//! the person's own with the same name is theirs. Every file is in a folder of the test's own.

use super::*;
use crate::install::Hooked;
use crate::plugins::Which;

const AGENTS: [(VendorId, Which); 2] = [(VendorId::Pi, Which::Pi), (VendorId::OpenCode, Which::OpenCode)];

/// What the person wrote for themselves: its first lines do not say that it is Cursio's.
const MINE: &str = "// my own extension: do not touch\nexport default () => {};\n";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-vendor-extension-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn a_file_of_the_persons_own_is_refused_by_install_and_kept_by_uninstall() {
    for (vendor, which) in AGENTS {
        let dir = folder(&format!("mine-{}", which.word()));
        let hooks = vendor.spec().hooks.unwrap();
        let path = which.file_in(&dir);
        put(&path, MINE);
        let (lines, problem) = hooks.install_or_remove_in(&dir, "install", false, true);
        let problem = problem.unwrap_or_else(|| panic!("{}: install wrote over a file of the person's own: {lines:?}", which.word()));
        assert!(problem.contains(&path.display().to_string()) && problem.contains("somebody else's file, not Cursio's"), "{problem}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), MINE, "{}: install changed it", which.word());
        let (lines, problem) = hooks.install_or_remove_in(&dir, "uninstall", false, true);
        let problem = problem.unwrap_or_else(|| panic!("{}: uninstall took away a file of the person's own: {lines:?}", which.word()));
        assert!(problem.contains(&path.display().to_string()) && problem.contains("somebody else's file, not Cursio's"), "{problem}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), MINE, "{}: uninstall took it away or changed it", which.word());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn cursios_own_file_is_made_replaced_and_taken_out_as_before() {
    for (vendor, which) in AGENTS {
        let dir = folder(&format!("ours-{}", which.word()));
        let hooks = vendor.spec().hooks.unwrap();
        let path = which.file_in(&dir);
        let (lines, problem) = hooks.install_or_remove_in(&dir, "install", false, true);
        assert_eq!(problem, None, "{}: {lines:?}", which.word());
        assert!(!lines.is_empty(), "{}: nothing was said", which.word());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), which.source(), "{}", which.word());
        // An older Cursio's own is brought up to date.
        put(&path, "// cursio-extension:0 an older Cursio's\nold();\n");
        let (_, problem) = hooks.install_or_remove_in(&dir, "install", false, true);
        assert_eq!(problem, None, "{}", which.word());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), which.source(), "{}: not brought up to date", which.word());
        assert_eq!(hooks.is_installed_in(&dir).0, Hooked::Yes, "{}", which.word());
        // And is taken out; there is then nothing to take out, which is not a failure.
        let (_, problem) = hooks.install_or_remove_in(&dir, "uninstall", false, true);
        assert_eq!(problem, None, "{}", which.word());
        assert!(!path.exists(), "{}: Cursio's own file is still there", which.word());
        let (lines, problem) = hooks.install_or_remove_in(&dir, "uninstall", false, true);
        assert_eq!((problem, lines.len()), (None, 1), "{}: {lines:?}", which.word());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
