//! No workflow makes or uploads the Windows image (t4): `release.yml` is the Mac release and has nothing of Windows in it, and the native Windows job of
//! `windows.yml` stays dormant until a repository variable names a machine for it.

use super::{read, unix};

#[test]
fn no_workflow_runs_the_packaging_or_names_a_file_of_the_windows_release() {
    let dir = crate::testkit::tree::root().join(".github/workflows");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).expect("the workflows are there") {
        let path = entry.expect("a workflow").path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("yml") {
            continue;
        }
        seen += 1;
        let text = std::fs::read_to_string(&path).expect("a workflow can be read");
        for needle in ["package.ps1", "cursio.iss", "ISCC", "windows-x64", "winimage"] {
            assert!(!text.contains(needle), "{} names {needle}: the Windows image is made on the PC, not by a workflow", path.display());
        }
    }
    assert!(seen >= 3, "the workflows were not read ({seen})");
}

#[test]
fn the_release_workflow_is_the_mac_release_and_the_native_windows_job_waits_for_a_machine() {
    let release = read(".github/workflows/release.yml").to_lowercase();
    // b2450: the Mac app carries the program for Windows computers (CURSIO_WINDOWS_EXE, cursio-windows-x86_64.exe), so the word is in the file; the Windows IMAGE and a Windows job are not.
    for needle in [".ps1", "pwsh", "runs-on: windows", "windows-latest", "windows-2"] {
        assert!(!release.contains(needle), "release.yml has `{needle}`: it is the Mac release and is not touched by the Windows image");
    }
    let windows = unix(&read(".github/workflows/windows.yml"));
    let job = windows.split("\n  windows:\n").nth(1).expect("windows.yml has the native job");
    assert!(job.contains("DORMANT until a machine is named") && job.contains("if: vars.CI_WINDOWS_RUNS_ON != ''"), "the native job must wait for CI_WINDOWS_RUNS_ON");
}
