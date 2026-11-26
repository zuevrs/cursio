//! The Product Hunt kit (`launch/PRODUCT_HUNT.md`, b1877) keeps to the limits it states: a tagline and a description that fit and whose stated lengths are true, five pictures that are the
//! files the kit names and are of the size the form asks for, one GIF under its limit, and no ask for a vote in a text that is to be pasted. The sizes are read from the files themselves
//! (the header of a PNG), so a picture made again at another size, or a GIF swapped for a heavier one, fails here and not on the form.

use super::root;

const TAGLINE_MOST: usize = 60;
const DESCRIPTION_MOST: usize = 260;
const PICTURE: (u32, u32) = (1270, 760);
const PICTURES: usize = 5;
const GIF_MOST_BYTES: u64 = 3_000_000;

fn kit() -> String {
    std::fs::read_to_string(root().join("launch/PRODUCT_HUNT.md")).unwrap_or_else(|error| panic!("launch/PRODUCT_HUNT.md: {error}")).replace("\r\n", "\n")
}

/// The lines of the section whose heading is `## NAME`, up to the next heading of that level.
fn section(kit: &str, name: &str) -> Vec<String> {
    let heading = format!("## {name}");
    let mut inside = false;
    let mut found = Vec::new();
    for line in kit.lines() {
        if line.starts_with("## ") {
            inside = line == heading;
        } else if inside {
            found.push(line.to_string());
        }
    }
    assert!(!found.is_empty(), "launch/PRODUCT_HUNT.md has no section `{heading}`");
    found
}

/// The lines that are not inside a fenced block.
fn prose(lines: &[String]) -> Vec<&String> {
    let mut fenced = false;
    lines
        .iter()
        .filter(|line| {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                return false;
            }
            !fenced
        })
        .collect()
}

/// The cells of a table row without the bars and the spaces, and nothing for a line that is not a row.
fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    if !line.starts_with('|') {
        return Vec::new();
    }
    line.trim_matches('|').split('|').map(|cell| cell.trim().to_string()).collect()
}

/// What a cell holds when it is one span of code and nothing else.
fn code(cell: &str) -> Option<&str> {
    cell.strip_prefix('`').and_then(|rest| rest.strip_suffix('`')).filter(|inner| !inner.contains('`'))
}

/// The spans of code of a line of prose.
fn spans(line: &str) -> impl Iterator<Item = &str> {
    line.split('`').skip(1).step_by(2)
}

/// The rows `| `text` | characters |` of the section `name`, as the text and the length the kit states for it.
fn texts(kit: &str, name: &str) -> Vec<(String, usize)> {
    section(kit, name)
        .iter()
        .filter_map(|line| {
            let cells = cells(line);
            let text = code(cells.first()?)?;
            let stated = cells.get(1)?.parse().ok()?;
            Some((text.to_string(), stated))
        })
        .collect()
}

/// The width and the height in the header of a PNG file, when the file is one.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() < 24 || bytes[..8] != SIGNATURE || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let read = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    Some((read(16), read(20)))
}

#[test]
fn the_tagline_and_the_description_fit_the_form_and_say_their_true_length() {
    let kit = kit();
    for (name, most) in [("Tagline", TAGLINE_MOST), ("Description", DESCRIPTION_MOST)] {
        let rows = texts(&kit, name);
        assert!(rows.len() >= 2, "{name}: the kit gives the one to use and at least one other, and has {}", rows.len());
        for (text, stated) in rows {
            let length = text.chars().count();
            assert_eq!(length, stated, "{name}: the kit says {stated} characters for `{text}` and it has {length}");
            assert!(length <= most, "{name}: `{text}` has {length} characters and the form takes {most}");
        }
    }
}

#[test]
fn the_five_pictures_are_the_files_the_kit_names_and_each_is_a_png_of_the_size_the_form_asks() {
    let kit = kit();
    let mut named: Vec<String> = section(&kit, "Pictures")
        .iter()
        .filter_map(|line| cells(line).first().and_then(|cell| code(cell)).filter(|path| path.ends_with(".png")).map(str::to_string))
        .collect();
    assert_eq!(named.len(), PICTURES, "the kit names {} pictures: {named:?}", named.len());
    for path in &named {
        let bytes = std::fs::read(root().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"));
        assert_eq!(png_size(&bytes), Some(PICTURE), "{path} is not a PNG of {} by {} pixels", PICTURE.0, PICTURE.1);
    }
    let mut on_disk: Vec<String> = std::fs::read_dir(root().join("launch/product-hunt"))
        .unwrap_or_else(|error| panic!("launch/product-hunt: {error}"))
        .flatten()
        .map(|entry| format!("launch/product-hunt/{}", entry.file_name().to_string_lossy()))
        .collect();
    on_disk.sort();
    named.sort();
    assert_eq!(on_disk, named, "the folder holds the pictures the kit names and nothing else");
    assert!(root().join("launch/product_hunt_images.py").is_file(), "the script that makes the pictures again is launch/product_hunt_images.py");
}

#[test]
fn the_gif_is_a_gif_under_the_limit() {
    let kit = kit();
    let lines = section(&kit, "The GIF");
    let path = prose(&lines).into_iter().flat_map(|line| spans(line)).find(|span| span.ends_with(".gif")).expect("the kit names the GIF between backticks").to_string();
    let bytes = std::fs::read(root().join(&path)).unwrap_or_else(|error| panic!("{path}: {error}"));
    assert!(bytes.starts_with(b"GIF89a") || bytes.starts_with(b"GIF87a"), "{path} is not a GIF");
    assert!(bytes.len() as u64 <= GIF_MOST_BYTES, "{path} is {} bytes and the form takes {GIF_MOST_BYTES}", bytes.len());
}

#[test]
fn no_text_to_be_pasted_asks_for_a_vote() {
    let kit = kit();
    let mut pasted: Vec<String> = Vec::new();
    let mut fenced = false;
    for line in kit.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if fenced {
            pasted.push(line.to_string());
        }
    }
    for name in ["Tagline", "Description"] {
        pasted.extend(texts(&kit, name).into_iter().map(|(text, _)| text));
    }
    assert!(pasted.len() >= 6, "the kit has texts to paste: the rows of two tables and a block for the comment, and {} lines were found", pasted.len());
    for text in &pasted {
        for word in text.split(|ch: char| !ch.is_alphanumeric()).map(str::to_lowercase) {
            assert!(!matches!(word.as_str(), "vote" | "votes" | "voting" | "upvote" | "upvotes" | "upvoting"), "a text to paste says `{word}`, and Product Hunt bars an ask for votes: {text}");
        }
    }
}

#[test]
fn every_file_the_kit_points_to_is_there() {
    let kit = kit();
    let lines: Vec<String> = kit.lines().map(str::to_string).collect();
    let mut pointed = 0;
    for line in prose(&lines) {
        for span in spans(line) {
            let a_path = ["launch/", "docs/", "icon/"].iter().any(|start| span.starts_with(start)) && span.chars().all(|ch| ch.is_ascii_alphanumeric() || "./_-".contains(ch));
            if a_path {
                pointed += 1;
                assert!(root().join(span).exists(), "the kit points to `{span}` and it is not there");
            }
        }
    }
    assert!(pointed >= 10, "the kit points to the pictures, the stills they are made from, the logo and the script, and {pointed} were found");
}
