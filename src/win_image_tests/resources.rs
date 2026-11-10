//! What `build.rs` puts into the two programs of Windows that the package makes, `cursio.exe` and `cursio-launch.exe`: their icon (l1), their version
//! block (l2) and their manifest (l3). The test build of each program is linked as the program is, so the resource section of the file that a test runs
//! in is read for what it holds (`pe`); what is read from the files of the tree is what a Mac can read too, and is read on every system.

use super::{read, unix};

// What only the tests of Windows use is imported for Windows alone: any other system reads the tree's own files and has no program of this kind to read.
#[cfg(windows)]
use super::pe::{Pe, RT_GROUP_ICON, RT_ICON, RT_VERSION, pictures_of, version_of};

/// The sides of the pictures that the icon has: what Windows asks for in a caption (16), a taskbar button (24, 32), a list and a jump list (48), a
/// high-resolution screen (64) and the big views of Explorer (128, 256).
const SIDES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

const ICON: &str = "release/windows/cursio.ico";

/// The pictures of an .ico file by their side: the bytes of each, as the file keeps them (a header of six bytes, then 16 for each, with where it is).
/// It reads a file of the tree, so every system uses it (the reader of a program's resources, `pe`, is for Windows alone).
fn pictures_in_ico(file: &[u8]) -> Vec<(u32, Vec<u8>)> {
    assert_eq!(&file[..4], &[0, 0, 1, 0], "an .ico file begins with nought and one");
    let count = u16::from_le_bytes([file[4], file[5]]) as usize;
    (0..count)
        .map(|ix| {
            let at = 6 + 16 * ix;
            let side = if file[at] == 0 { 256 } else { u32::from(file[at]) };
            let length = u32::from_le_bytes([file[at + 8], file[at + 9], file[at + 10], file[at + 11]]) as usize;
            let start = u32::from_le_bytes([file[at + 12], file[at + 13], file[at + 14], file[at + 15]]) as usize;
            (side, file[start..start + length].to_vec())
        })
        .collect()
}

fn bytes_of(relative: &str) -> Vec<u8> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read(&path).unwrap_or_else(|why| panic!("cannot read {relative}: {why}"))
}

/// The attributes (`#[cfg(windows)]`, `#[path = ".."]`) that stand directly above line `at`.
fn attributes_above<'a>(lines: &[&'a str], at: usize) -> Vec<&'a str> {
    lines[..at].iter().rev().map(|line| line.trim()).take_while(|line| line.starts_with("#[")).collect()
}

#[test]
fn build_rs_puts_nothing_into_a_program_that_is_not_for_windows_and_asks_nothing_of_a_computer_that_is_not_one() {
    let build = unix(&read("build.rs"));
    let lines: Vec<&str> = build.lines().collect();
    // The step is one module (a file of release/windows) and one call of it: both are of a host that is Windows, and the call ends at once for a
    // program that is not for Windows, which is the one thing a Windows host can build here besides.
    let uses: Vec<usize> = (0..lines.len())
        .filter(|&at| {
            let line = lines[at].trim();
            !line.starts_with("//") && (line.starts_with("mod resource") || line.contains("resource::"))
        })
        .collect();
    assert_eq!(uses.len(), 2, "build.rs names the resource step at its module and at its call, and nowhere else: {uses:?}");
    for at in uses {
        assert!(attributes_above(&lines, at).contains(&"#[cfg(windows)]"), "build.rs:{}: `{}` is not under #[cfg(windows)]", at + 1, lines[at].trim());
    }
    let step = unix(&read("release/windows/resource.rs"));
    let before_embed = step.split("embed_resource::").next().expect("a text");
    assert!(step.contains("embed_resource::") && before_embed.contains("CARGO_CFG_TARGET_OS") && before_embed.contains("return;"), "resource.rs does not end first for a program that is not for Windows");
}

#[test]
fn the_resource_compiler_is_a_build_dependency_of_a_windows_host_only_and_is_one_that_the_build_has_already() {
    let manifest = unix(&read("Cargo.toml"));
    let mut table = String::new();
    let mut found = 0;
    for line in manifest.lines() {
        if line.starts_with('[') {
            table = line.to_string();
        } else if line.trim_start().starts_with("embed-resource") {
            assert_eq!(table, "[target.'cfg(windows)'.build-dependencies]", "embed-resource is a dependency of a Windows host only");
            found += 1;
        }
    }
    assert_eq!(found, 1, "Cargo.toml names embed-resource once");
    // The very crate that GPUI's build compiles its manifest with: one version, the one in the lock, and no new crate to fetch for it.
    let lock = unix(&read("Cargo.lock"));
    assert!(lock.contains("name = \"embed-resource\"\nversion = \"3."), "Cargo.lock has no embed-resource 3");
}

#[test]
fn the_icon_in_the_tree_has_every_size_that_windows_asks_for_each_one_a_picture_of_that_size() {
    let file = bytes_of(ICON);
    let pictures = pictures_in_ico(&file);
    assert_eq!(pictures.iter().map(|(side, _)| *side).collect::<Vec<_>>(), SIDES, "{ICON} holds these sides");
    for (side, bytes) in &pictures {
        // Kept as PNG, which an .ico holds for any size since Windows Vista; the sides are written in the header of the picture itself.
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "{side}: not a PNG");
        let (wide, high) = (u32::from_be_bytes(bytes[16..20].try_into().unwrap()), u32::from_be_bytes(bytes[20..24].try_into().unwrap()));
        assert_eq!((wide, high), (*side, *side), "the picture entered as {side} pixels is {wide} by {high}");
    }
}

#[cfg(windows)]
#[test]
fn the_program_has_the_icon_of_the_tree_under_the_number_that_the_window_class_loads() {
    let exe = std::env::current_exe().expect("this program");
    let pe = Pe::open(&exe);
    // GPUI makes the class of its windows with the icon that is numbered 1 in the program (`load_icon` of gpui-pre-windows): the caption, the button
    // of the taskbar and Alt+Tab take it from there, and Explorer takes the first group for the icon of the file.
    let group = pe.resource(RT_GROUP_ICON, 1).unwrap_or_else(|| panic!("{} has no group of icons numbered 1; it has the groups {:?}", exe.display(), pe.numbers(RT_GROUP_ICON)));
    let pictures = pictures_of(&group);
    let mut sides: Vec<u32> = pictures.iter().map(|picture| picture.side).collect();
    sides.sort();
    assert_eq!(sides, SIDES, "{} holds these sides", exe.display());
    let file = pictures_in_ico(&bytes_of(ICON));
    for picture in &pictures {
        assert_eq!(picture.bits, 32, "the picture of {} pixels", picture.side);
        let held = pe.resource(RT_ICON, picture.number).unwrap_or_else(|| panic!("the group names the picture {} and the program has none", picture.number));
        let wanted = &file.iter().find(|(side, _)| *side == picture.side).expect("a picture of each side").1;
        assert_eq!(&held, wanted, "the picture of {} pixels in {} is not the one in {ICON}", picture.side, exe.display());
    }
}

#[cfg(windows)]
#[test]
fn the_program_says_what_it_is_in_its_version_block_as_the_details_of_its_file_show_it() {
    let exe = std::env::current_exe().expect("this program");
    let pe = Pe::open(&exe);
    let block = pe.resource(RT_VERSION, 1).unwrap_or_else(|| panic!("{} has no version block; it has the numbers {:?}", exe.display(), pe.numbers(RT_VERSION)));
    let version = version_of(&block);
    // The fields of the package as Cargo gives them to this build, cut into four numbers: the major, minor and patch numbers, and the number that ends the
    // word after the dash (alpha.3 is 3; no word is 0), so that 0.1.0-alpha.3 is 0.1.0.3.
    let numbers: [u16; 4] = [
        env!("CARGO_PKG_VERSION_MAJOR").parse().expect("a number"),
        env!("CARGO_PKG_VERSION_MINOR").parse().expect("a number"),
        env!("CARGO_PKG_VERSION_PATCH").parse().expect("a number"),
        env!("CARGO_PKG_VERSION_PRE").rsplit('.').next().and_then(|last| last.parse().ok()).unwrap_or(0),
    ];
    assert_eq!(version.file, numbers, "the file version of {}", exe.display());
    assert_eq!(version.product, numbers, "the product version of {}", exe.display());
    let said = |name: &str| version.string(name).unwrap_or_else(|| panic!("the version block of {} has no {name}; it says {:?}", exe.display(), version.strings));
    assert_eq!(said("FileVersion"), numbers.map(|number| number.to_string()).join("."));
    // The product's version is the package's, with its word after the dash, which four numbers cannot hold.
    assert_eq!(said("ProductVersion"), env!("CARGO_PKG_VERSION"));
    assert_eq!(said("FileDescription"), "Cursio", "the name that the taskbar, Task Manager and the first line of SmartScreen show");
    assert_eq!(said("ProductName"), "Cursio");
    assert_eq!(said("CompanyName"), "Cursio");
    assert_eq!(said("InternalName"), "cursio");
    assert_eq!(said("OriginalFilename"), "cursio.exe");
    let licence = unix(&read("LICENSE-MIT"));
    let copyright = licence.lines().find(|line| line.starts_with("Copyright")).expect("LICENSE-MIT names who holds the copyright");
    assert_eq!(said("LegalCopyright"), copyright);
    // English (United States) in Unicode: the language that Explorer shows when it has none that is the person's own.
    assert_eq!(version.strings.iter().map(|(language, _)| language.as_str()).collect::<Vec<_>>(), ["040904b0"]);
}
