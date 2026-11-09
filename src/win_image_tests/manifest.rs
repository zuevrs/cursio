//! The manifest of the two programs of Windows (l3): the XML that Windows reads from a program before it runs it. GPUI puts one into the app (`gpui.rc` of
//! `gpui-pre-windows` has `1 RT_MANIFEST "gpui.manifest.xml"`, which is linked in from `gpui.lib`): the program is of per-monitor DPI awareness (V2), uses
//! the common controls of version 6, runs as the person that started it and says that it is for Windows 10. It does not say that it can use a path of more
//! than 259 letters, which Windows 10 version 1607 and later allow a program that says so (and a computer that has turned `LongPathsEnabled` on).
//!
//! Windows reads one manifest in a program, the resource of number 1, and the linker refuses a second one (CVT1100), so the app's is GPUI's with ours merged
//! into it after the link (`release/windows/package.ps1`), and the other program of the package and the headless shape of the app, which have no GPUI, carry ours
//! alone (`build.rs`). Ours is `release/windows/cursio.manifest`: every setting of GPUI's, and one more.

#[cfg(all(windows, not(feature = "gui")))]
use super::pe::Pe;
use super::{read, unix};

/// The kind of resource that holds the manifest (`RT_MANIFEST` in `winuser.h`).
#[cfg(all(windows, not(feature = "gui")))]
const RT_MANIFEST: u32 = 24;

const MANIFEST: &str = "release/windows/cursio.manifest";

/// What GPUI's own manifest says, one element each as it is written there: the execution level, the Windows that it is for, the DPI awareness in the two
/// spellings that Windows 10 reads, the heap, and the common controls. A setting that GPUI adds and ours does not have is a setting that the headless shape
/// and the launcher lack, and the app has by the merge: this list is the one that it was made from.
const GPUI: [&str; 6] = [
    r#"<requestedExecutionLevel level="asInvoker" uiAccess="false""#,
    r#"<supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}""#,
    r#">true/pm</dpiAware>"#,
    r#">PerMonitorV2</dpiAwareness>"#,
    r#">SegmentHeap</heapType>"#,
    r#"name="Microsoft.Windows.Common-Controls""#,
];

/// The one setting that is ours.
const LONG_PATHS: &str = r#"<longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>"#;

#[test]
fn the_manifest_of_the_tree_says_all_that_gpui_says_and_long_paths_besides() {
    let manifest = unix(&read(MANIFEST));
    assert!(manifest.contains("<assembly ") && manifest.trim_end().ends_with("</assembly>"), "{MANIFEST} is no manifest");
    for claim in GPUI.iter().chain([&LONG_PATHS]) {
        assert!(manifest.contains(claim), "{MANIFEST} does not say {claim}");
    }
    // The settings of the window are in one place, so that the awareness of the DPI and of long paths are read together.
    let settings = manifest.split("<windowsSettings>").nth(1).and_then(|rest| rest.split("</windowsSettings>").next()).expect("one element of windowsSettings");
    assert!(settings.contains("PerMonitorV2") && settings.contains("longPathAware"), "{settings}");
}

#[test]
fn the_package_script_merges_ours_into_the_manifest_of_the_app_after_the_link_and_reads_it_back() {
    let package = unix(&read("release/windows/package.ps1"));
    for word in ["mt.exe", "cursio.manifest", "-inputresource:", "-outputresource:", "longPathAware", "PerMonitorV2"] {
        assert!(package.contains(word), "package.ps1 does not say `{word}`");
    }
    // The copy that goes into the tree is the one that is merged, so that the file cargo made is never changed and a second run merges into the same thing.
    let copied = package.find("Copy-Item -LiteralPath $Exe").expect("package.ps1 copies the app into the tree");
    let merged = package.find("-outputresource:").expect("package.ps1 merges");
    assert!(copied < merged, "the merge is made before the app is copied into the tree");
}

#[cfg(all(windows, not(feature = "gui")))]
#[test]
fn the_program_has_the_manifest_of_the_tree_under_the_number_that_windows_reads() {
    let exe = std::env::current_exe().expect("this program");
    let pe = Pe::open(&exe);
    let bytes = pe.resource(RT_MANIFEST, 1).unwrap_or_else(|| panic!("{} has no manifest numbered 1; it has the manifests {:?}", exe.display(), pe.numbers(RT_MANIFEST)));
    // The window shape is left out: its app has GPUI's manifest from the link, and ours comes into it from package.ps1, after the link.
    let manifest = unix(&String::from_utf8(bytes).expect("a manifest is text"));
    for claim in GPUI.iter().chain([&LONG_PATHS]) {
        assert!(manifest.contains(claim), "the manifest of {} does not say {claim}", exe.display());
    }
    assert_eq!(manifest, unix(&read(MANIFEST)), "what is in the program is the file of the tree");
}
