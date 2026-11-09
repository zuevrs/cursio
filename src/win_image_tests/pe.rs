//! A reader of the resources of a program of Windows, from the bytes of its file (no call of Windows: the headers and the tree of resources, read by
//! hand), for the tests that look at what `build.rs` put into the program they run in: its icon, its version block and its manifest, and the subsystem
//! that it says it is of. The program is the test build of this package, which is linked as `cursio.exe` is. It reads bytes and calls nothing of Windows, so it is built on every system;
//! what a Mac cannot use of it (a program that is a PE file) is used by tests of Windows only.

#![allow(dead_code)]

use std::path::Path;

/// The kinds of resource that are asked for (`RT_*` in `winuser.h`).
pub const RT_ICON: u32 = 3;
pub const RT_GROUP_ICON: u32 = 14;
pub const RT_VERSION: u32 = 16;

/// One entry of a directory of the resource tree.
#[derive(Clone, Copy)]
struct Entry {
    id: u32,
    named: bool,
    is_directory: bool,
    /// Where it leads: an offset from the start of the tree.
    target: usize,
}

/// The subsystems that a program can say it is of (`IMAGE_SUBSYSTEM_*` in `winnt.h`): a program of the window subsystem gets no console from Windows, and one of the
/// console subsystem gets one when it is started apart from a terminal.
pub const WINDOWS_GUI: u16 = 2;
pub const WINDOWS_CUI: u16 = 3;

/// A program of Windows, as the file holds it.
pub struct Pe {
    /// The subsystem that the optional header names.
    subsystem: u16,
    data: Vec<u8>,
    /// For each section: its address in memory, its size there, where it begins in the file, and its size there.
    sections: Vec<(u32, u32, u32, u32)>,
    /// Where the tree of resources begins in the file; none for a program that has no resources.
    tree: Option<usize>,
}

impl Pe {
    pub fn open(path: &Path) -> Pe {
        let data = std::fs::read(path).unwrap_or_else(|why| panic!("cannot read {}: {why}", path.display()));
        let mut pe = Pe { subsystem: 0, data, sections: Vec::new(), tree: None };
        assert_eq!(&pe.data[..2], b"MZ", "{} is no program of Windows", path.display());
        let header = pe.u32_at(0x3c) as usize;
        assert_eq!(&pe.data[header..header + 4], b"PE\0\0", "{} has no PE header", path.display());
        let count = pe.u16_at(header + 6) as usize;
        let optional_size = pe.u16_at(header + 20) as usize;
        let optional = header + 24;
        // The field is at the same place in the optional header of a 32-bit and of a 64-bit program.
        pe.subsystem = pe.u16_at(optional + 68);
        let directories = match pe.u16_at(optional) {
            0x20b => optional + 112,
            0x10b => optional + 96,
            other => panic!("{}: the optional header is of kind {other:#x}", path.display()),
        };
        let table = optional + optional_size;
        for section in 0..count {
            let at = table + 40 * section;
            pe.sections.push((pe.u32_at(at + 12), pe.u32_at(at + 8), pe.u32_at(at + 20), pe.u32_at(at + 16)));
        }
        // The third of the directories of data is the one of the resources.
        let resources = pe.u32_at(directories + 16);
        if resources != 0 {
            pe.tree = pe.offset_of(resources);
        }
        pe
    }

    /// The subsystem that the program says it is of: `WINDOWS_GUI` or `WINDOWS_CUI`.
    pub fn subsystem(&self) -> u16 {
        self.subsystem
    }

    fn u16_at(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.data[at], self.data[at + 1]])
    }

    fn u32_at(&self, at: usize) -> u32 {
        u32::from_le_bytes([self.data[at], self.data[at + 1], self.data[at + 2], self.data[at + 3]])
    }

    /// Where an address of the program in memory is in the file.
    fn offset_of(&self, address: u32) -> Option<usize> {
        self.sections
            .iter()
            .find(|(start, size, _, raw)| address >= *start && address < start + (*size).max(*raw))
            .map(|(start, _, file, _)| (file + (address - start)) as usize)
    }

    fn entries(&self, directory: usize) -> Vec<Entry> {
        let Some(tree) = self.tree else { return Vec::new() };
        let at = tree + directory;
        let (named, by_id) = (self.u16_at(at + 12) as usize, self.u16_at(at + 14) as usize);
        (0..named + by_id)
            .map(|ix| {
                let entry = at + 16 + 8 * ix;
                let (first, second) = (self.u32_at(entry), self.u32_at(entry + 4));
                Entry { id: first & 0x7fff_ffff, named: first & 0x8000_0000 != 0, is_directory: second & 0x8000_0000 != 0, target: (second & 0x7fff_ffff) as usize }
            })
            .collect()
    }

    /// The directory of a resource of this kind and this number (not a name): what it holds is one entry for each language it is in.
    fn languages_of(&self, kind: u32, number: u32) -> Vec<Entry> {
        let pick = |entries: Vec<Entry>, id: u32| entries.into_iter().find(|entry| !entry.named && entry.id == id && entry.is_directory);
        let Some(kind_directory) = pick(self.entries(0), kind) else { return Vec::new() };
        let Some(number_directory) = pick(self.entries(kind_directory.target), number) else { return Vec::new() };
        self.entries(number_directory.target)
    }

    /// The numbers of the resources of this kind that the program has.
    pub fn numbers(&self, kind: u32) -> Vec<u32> {
        match self.entries(0).into_iter().find(|entry| !entry.named && entry.id == kind && entry.is_directory) {
            Some(directory) => self.entries(directory.target).into_iter().filter(|entry| !entry.named).map(|entry| entry.id).collect(),
            None => Vec::new(),
        }
    }

    /// The bytes of the resource of this kind and this number, in the first language it has.
    pub fn resource(&self, kind: u32, number: u32) -> Option<Vec<u8>> {
        let tree = self.tree?;
        let leaf = self.languages_of(kind, number).into_iter().find(|entry| !entry.is_directory)?;
        let at = tree + leaf.target;
        let (address, size) = (self.u32_at(at), self.u32_at(at + 4) as usize);
        let start = self.offset_of(address)?;
        Some(self.data[start..start + size].to_vec())
    }
}

/// What one picture of an icon group says of itself: its sides in pixels, its depth, and the number of the resource that holds it.
#[derive(Debug, PartialEq, Eq)]
pub struct Picture {
    pub side: u32,
    pub bits: u16,
    pub number: u32,
}

/// The pictures of the group of icons (`RT_GROUP_ICON`) that `group` is the bytes of: a header (nought, one for an icon, how many), then 14 bytes for each.
pub fn pictures_of(group: &[u8]) -> Vec<Picture> {
    let count = u16::from_le_bytes([group[4], group[5]]) as usize;
    (0..count)
        .map(|ix| {
            let at = 6 + 14 * ix;
            let side = if group[at] == 0 { 256 } else { u32::from(group[at]) };
            assert_eq!(group[at], group[at + 1], "a picture of an icon is square");
            Picture { side, bits: u16::from_le_bytes([group[at + 6], group[at + 7]]), number: u32::from(u16::from_le_bytes([group[at + 12], group[at + 13]])) }
        })
        .collect()
}

/// The pictures of an .ico file by their side: the bytes of each, as the file keeps them (a header of six bytes, then 16 for each, with where it is).
pub fn pictures_in_ico(file: &[u8]) -> Vec<(u32, Vec<u8>)> {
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

/// What a version block says of a program (`VS_VERSIONINFO`): the two versions of its fixed part, and the strings of each language that it has.
#[derive(Debug)]
pub struct Version {
    pub file: [u16; 4],
    pub product: [u16; 4],
    /// For each language: its code (the language and the code page, eight hex digits in lower case, as the block spells them) and its strings by name.
    pub strings: Vec<(String, Vec<(String, String)>)>,
}

impl Version {
    /// The string of this name, in the first language that has one.
    pub fn string(&self, name: &str) -> Option<&str> {
        self.strings.iter().flat_map(|(_, strings)| strings).find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }
}

/// One block of a version block: three numbers (its length, the length of its value, and whether the value is text), its key in UTF-16, then its value and
/// its children. The value and the children each start on a multiple of four bytes, counted from where the whole block starts.
struct Block<'a> {
    key: String,
    value: &'a [u8],
    children: &'a [u8],
}

/// The block that `bytes` begins with, and how many bytes it takes up to where the next one begins.
fn block(bytes: &[u8]) -> Option<(Block<'_>, usize)> {
    let unit = |at: usize| bytes.get(at..at + 2).map(|two| u16::from_le_bytes([two[0], two[1]]));
    let aligned = |at: usize| (at + 3) & !3;
    let length = usize::from(unit(0)?);
    let value_length = usize::from(unit(2)?);
    let is_text = unit(4)? == 1;
    let mut at = 6;
    let mut key = Vec::new();
    loop {
        let one = unit(at)?;
        at += 2;
        if one == 0 {
            break;
        }
        key.push(one);
    }
    at = aligned(at);
    // A text value counts its characters (and the nought that ends it), and any other value its bytes.
    let end = at + if is_text { 2 * value_length } else { value_length };
    let value = bytes.get(at..end)?;
    let children = bytes.get(aligned(end).min(length)..length)?;
    Some((Block { key: String::from_utf16_lossy(&key), value, children }, aligned(length)))
}

fn blocks(mut bytes: &[u8]) -> Vec<Block<'_>> {
    let mut found = Vec::new();
    while let Some((one, used)) = block(bytes) {
        found.push(one);
        bytes = bytes.get(used..).unwrap_or(&[]);
    }
    found
}

/// What the version block `resource` (the bytes of the resource that is of the kind `RT_VERSION`) says.
pub fn version_of(resource: &[u8]) -> Version {
    let (root, _) = block(resource).expect("a version block begins with a block");
    assert_eq!(root.key, "VS_VERSION_INFO", "the first block of a version block is the one of that name");
    let fixed = root.value;
    let number = |at: usize| u32::from_le_bytes([fixed[at], fixed[at + 1], fixed[at + 2], fixed[at + 3]]);
    assert!(fixed.len() >= 52 && number(0) == 0xfeef_04bd, "the fixed part of the version block begins with its mark");
    let quad = |most: u32, least: u32| [(most >> 16) as u16, most as u16, (least >> 16) as u16, least as u16];
    let mut strings = Vec::new();
    for child in blocks(root.children).into_iter().filter(|child| child.key == "StringFileInfo") {
        for language in blocks(child.children) {
            let named = blocks(language.children)
                .into_iter()
                .map(|one| {
                    let text: Vec<u16> = one.value.chunks_exact(2).map(|two| u16::from_le_bytes([two[0], two[1]])).take_while(|unit| *unit != 0).collect();
                    (one.key, String::from_utf16_lossy(&text))
                })
                .collect();
            strings.push((language.key.to_lowercase(), named));
        }
    }
    Version { file: quad(number(8), number(12)), product: quad(number(16), number(20)), strings }
}
