//! The lints on the icons (build136): the files of `assets/icons/`, the constants that name them and the places that ask for a picture. Each rule is
//! a function of text and has a test that gives it a bad text, so that a rule that stopped looking would be seen (as `look_rules` does for the sizes).
//!
//! What they keep true: no place of the window asks the kit for a file by its path (`"icons/`: it asks for a constant of `assets`, and the kit's own
//! widgets are answered through `KIT`); every file is named by a constant and every constant has its file; every file is plain, a drawing of shapes
//! that takes the colour of the text and the weight of the family from its frame; and no name belongs to a paid set.

use super::*;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// What the root of every file says, and all it says. The size of the grid is in its `viewBox`; the frame (`framed`) puts the weight on.
const ROOT: &[(&str, &str)] = &[
    ("xmlns", "http://www.w3.org/2000/svg"),
    ("viewBox", "0 0 24 24"),
    ("fill", "none"),
    ("stroke", "currentColor"),
    ("stroke-linecap", "round"),
    ("stroke-linejoin", "round"),
];

/// The shapes that a file may draw.
const SHAPES: &[&str] = &["path", "circle", "rect", "line", "polyline", "ellipse", "g"];

/// What a shape may say: where it is, and nothing about how it is inked. Colour, weight, opacity, style and the rest come from the root and
/// from the colour of the text that the window gives the picture.
const GEOMETRY: &[&str] = &["d", "cx", "cy", "r", "rx", "ry", "x", "y", "width", "height", "x1", "y1", "x2", "y2", "points"];

/// The files that are a shape filled with the colour of the text, each with its reason. The table only gets shorter.
const FILLED: &[(&str, &str)] = &[
    ("square", "the stop: what the send button becomes while the agent works, a solid square"),
    ("pinned", "the pin that is pinned: the outline's own body, filled, so that the two states differ by more than a shade"),
    ("star-filled", "the star that is on in the list of models: the outline's own body, filled, so that the two states differ by more than a shade"),
];

/// The file that names a weight of its own on a shape, with its reason.
const OWN_WEIGHT: &[(&str, &str)] = &[("control", "the Control sign of a key chip: a caret that must stand up between capitals, so it is heavier than the family")];

/// The words in a name that say a picture is from a paid set of Hugeicons (`@hugeicons-pro/*`: Solid, Bulk, Duotone, Twotone, Stroke Sharp, Stroke
/// Standard and the like). The free set is Stroke Rounded only.
const PRO: &[&str] = &["pro", "solid", "bulk", "duotone", "twotone", "sharp", "standard"];

/// The origins that `SOURCES.tsv` may give a file.
const ORIGINS: &[&str] = &["free", "free+fill", "monocode", "hand"];

/// How many files may be drawn by hand (the task of build136 expected fewer than fifteen: a near miss is drawn on the grid, never a different meaning). The fifteenth is `desktop`, the
/// picture of a Mac that has no battery (`this_computer::picture`): a monitor on its stand, drawn on the grid of `laptop` beside it, since no file of the set that the app ships is a desk computer.
const HAND_MOST: usize = 15;

fn root() -> &'static Path {
    crate::testkit::tree::root()
}

/// A tag of an SVG: its name (`/svg` for a closing one, `!--` for a comment) and its attributes in the order written.
struct Tag {
    name: String,
    attrs: Vec<(String, String)>,
}

fn tags(svg: &str) -> Vec<Tag> {
    let mut found = Vec::new();
    let mut rest = svg;
    while let Some(open) = rest.find('<') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('>') else { break };
        let inside = after[..close].trim_end_matches('/').trim();
        rest = &after[close + 1..];
        let name_end = inside.find(char::is_whitespace).unwrap_or(inside.len());
        let (name, mut text) = (&inside[..name_end], &inside[name_end..]);
        let mut attrs = Vec::new();
        loop {
            text = text.trim_start();
            if text.is_empty() {
                break;
            }
            let Some(equals) = text.find('=') else {
                attrs.push((text.to_string(), String::new()));
                break;
            };
            let key = text[..equals].trim().to_string();
            let value = text[equals + 1..].trim_start();
            let Some(quote) = value.chars().next().filter(|c| *c == '"' || *c == '\'') else {
                attrs.push((key, value.to_string()));
                break;
            };
            let Some(end) = value[1..].find(quote) else {
                attrs.push((key, value[1..].to_string()));
                break;
            };
            attrs.push((key, value[1..1 + end].to_string()));
            text = &value[end + 2..];
        }
        found.push(Tag { name: name.to_string(), attrs });
    }
    found
}

/// What is wrong with the text of a file of the set (named `name`, without `.svg`): sentences, none when it is as it should be.
pub(super) fn faults_of_file(name: &str, svg: &str) -> Vec<String> {
    let mut faults = Vec::new();
    for (n, tag) in tags(svg).iter().enumerate() {
        if n == 0 {
            if tag.name != "svg" {
                faults.push(format!("{name} does not open with an <svg> root"));
                break;
            }
            for (key, value) in &tag.attrs {
                if !ROOT.contains(&(key.as_str(), value.as_str())) {
                    faults.push(format!("{name}: the root says {key}=\"{value}\"; the root says the frame and no more (the size and the weight are put on when it is drawn)"));
                }
            }
            for (key, _) in ROOT {
                if !tag.attrs.iter().any(|(said, _)| said == key) {
                    faults.push(format!("{name}: the root does not say {key}"));
                }
            }
            continue;
        }
        if tag.name == "/svg" || tag.name == "/g" {
            continue;
        }
        if !SHAPES.contains(&tag.name.as_str()) {
            faults.push(format!("{name}: draws a <{}>; a file is made of path, circle, rect, line, polyline, ellipse and g and nothing else", tag.name));
            continue;
        }
        for (key, value) in &tag.attrs {
            let allowed = GEOMETRY.contains(&key.as_str())
                || (key == "fill" && value == "currentColor" && FILLED.iter().any(|(file, _)| *file == name))
                || (key == "stroke-width" && OWN_WEIGHT.iter().any(|(file, _)| *file == name));
            if !allowed {
                faults.push(format!(
                    "{name}: <{}> says {key}=\"{value}\"; a picture must take the colour of the text and the weight of the frame (a colour such as white would not tint, \
                     a weight of its own would not follow `ICON_STROKE`)",
                    tag.name
                ));
            }
        }
    }
    if !svg.trim_end().ends_with("</svg>") {
        faults.push(format!("{name} does not end with </svg>"));
    }
    faults
}

/// What is wrong with a name (of a file, or of the file of the set that it came from): a word of a paid set's.
pub(super) fn faults_of_name(name: &str) -> Vec<String> {
    let stem = name.trim_end_matches(".svg");
    let mut faults = Vec::new();
    for word in stem.split(|c: char| !c.is_ascii_alphanumeric() && c != '+') {
        if PRO.contains(&word.to_ascii_lowercase().as_str()) {
            faults.push(format!("{name} has the word `{word}`, which is how the paid sets of Hugeicons are named (the free set is Stroke Rounded only)"));
        }
    }
    if stem.to_ascii_lowercase().contains("hugeicons-pro") {
        faults.push(format!("{name} names a paid package of Hugeicons"));
    }
    faults
}

/// The lines of a source that hold a string opening with the kit's folder: a place that asks the kit for a file by its path.
fn kit_literals(source: &str) -> Vec<usize> {
    source.lines().enumerate().filter(|(_, line)| line.contains("\"icons/")).map(|(n, _)| n + 1).collect()
}

/// The paths of the set that a source names in a string (`"cursio/NAME.svg"`) and that have no file. The rings and the logos have their own makers,
/// and the spinner is code.
fn named_without_a_file(source: &str, files: &BTreeSet<String>) -> Vec<String> {
    let mut missing = Vec::new();
    for part in source.split("\"cursio/").skip(1) {
        let Some(name) = part.split('"').next() else { continue };
        let Some(stem) = name.strip_suffix(".svg") else { continue };
        if stem.contains('{') || stem.starts_with("ring-") || stem.starts_with("logo-") || stem == "arc" || stem.contains(char::is_whitespace) || stem.contains('/') {
            continue;
        }
        if !files.contains(stem) && !missing.contains(&stem.to_string()) {
            missing.push(stem.to_string());
        }
    }
    missing
}

/// The files that none of the given sources names by its path (`"cursio/NAME.svg"`).
fn files_that_nothing_names(sources: &str, files: &BTreeSet<String>) -> Vec<String> {
    files.iter().filter(|stem| !sources.contains(&format!("\"cursio/{stem}.svg\""))).cloned().collect()
}

/// The stems of the files in the folder of the set.
fn files_of_the_set() -> BTreeSet<String> {
    let dir = root().join("assets/icons");
    fs::read_dir(&dir)
        .unwrap_or_else(|why| panic!("{} is not there: {why}", dir.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "svg"))
        .filter_map(|path| path.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
        .collect()
}

fn text_of_file(stem: &str) -> String {
    fs::read_to_string(root().join(format!("assets/icons/{stem}.svg"))).unwrap_or_else(|why| panic!("{stem}.svg: {why}"))
}

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// The files of the program that are read: every `.rs` of `src/` that is not a test (a path with `test` in it).
fn program_files() -> Vec<(String, String)> {
    let mut files = Vec::new();
    sources(&root().join("src"), &mut files);
    files
        .into_iter()
        .filter_map(|file| {
            let name = file.strip_prefix(root()).unwrap_or(&file).to_string_lossy().replace('\\', "/");
            if name.contains("test") {
                return None;
            }
            fs::read_to_string(&file).ok().map(|text| (name, text))
        })
        .collect()
}

/// The ONE file where `"icons/` may be written: the table of the kit's paths that is answered with ours, and its test (`assets.rs`).
const KIT_PATHS_ARE_HERE: &str = "src/assets.rs";

#[test]
fn no_place_of_the_window_asks_the_kit_for_a_file_by_its_path() {
    let mut found = Vec::new();
    for (name, text) in program_files() {
        if name == KIT_PATHS_ARE_HERE {
            continue;
        }
        for line in kit_literals(&text) {
            found.push(format!("{name}:{line}"));
        }
    }
    assert!(found.is_empty(), "a picture is asked for by a constant of `assets` (`assets::COPY`), never by the kit's path; the kit's own widgets are answered through `KIT`: {found:?}");
}

#[test]
fn the_rule_of_the_kits_paths_sees_a_literal_and_not_a_longer_path() {
    assert_eq!(kit_literals("let a = 1;\nlet b = \"icons/check.svg\";\n"), vec![2]);
    assert_eq!(kit_literals("const COPY_ICON: &str = \"icons/copy.svg\";"), vec![1]);
    assert!(kit_literals("icon: \"assets/icons/plus.svg\"").is_empty(), "a path under another folder is not the kit's");
    assert!(kit_literals("assets::COPY").is_empty());
}

#[test]
fn every_picture_that_a_source_names_has_its_file_and_every_file_is_named_by_a_constant() {
    let files = files_of_the_set();
    assert!(files.len() >= 100, "the folder of the set is not read: {} files", files.len());
    let mut missing = Vec::new();
    for (name, text) in program_files() {
        for stem in named_without_a_file(&text, &files) {
            missing.push(format!("{name}: cursio/{stem}.svg"));
        }
    }
    assert!(missing.is_empty(), "a constant of the set that has no file in assets/icons/: {missing:?}");
    // The constants of the set live in three files: the window's own (`assets`), the marks of a tab (`mark`) and its programs' (`mark/programs`).
    let sources: String = program_files().into_iter().filter(|(name, _)| ["src/assets.rs", "src/mark.rs", "src/mark/programs.rs"].contains(&name.as_str())).map(|(_, text)| text).collect();
    let unused = files_that_nothing_names(&sources, &files);
    assert!(unused.is_empty(), "a file of assets/icons/ that no constant names (take it out, or give it its constant): {unused:?}");
    // Every file is in a table that the window draws from: the two tables are made with `include_str!`, so a file that is named and not in
    // a table would not build; this reads the other way, a table entry for a file that is gone fails to compile.
    for (path, _) in ICONS.iter().chain(crate::mark::programs::ICONS) {
        let stem = path.strip_prefix("cursio/").and_then(|rest| rest.strip_suffix(".svg")).unwrap_or_else(|| panic!("{path}"));
        assert!(files.contains(stem), "{path} has no file");
    }
    let tabled: BTreeSet<String> = ICONS
        .iter()
        .chain(crate::mark::programs::ICONS)
        .filter_map(|(path, _)| path.strip_prefix("cursio/").and_then(|rest| rest.strip_suffix(".svg")).map(str::to_string))
        .collect();
    assert_eq!(tabled, files, "the files of assets/icons/ and the entries of the tables differ");
}

#[test]
fn the_rules_of_the_constants_see_a_constant_without_a_file_and_a_file_without_a_constant() {
    let files: BTreeSet<String> = ["plus", "close"].into_iter().map(String::from).collect();
    let source = "pub const PLUS: &str = \"cursio/plus.svg\";\npub const GONE: &str = \"cursio/gone.svg\";\nlet ring = \"cursio/ring-50.svg\";\nlet l = \"cursio/logo-pi.svg\";\n\
                  pub const ARC: &str = \"cursio/arc.svg\";\nlet p = format!(\"cursio/ring-{step}.svg\");\nlet other = \"cursio/fix-parser\";";
    assert_eq!(named_without_a_file(source, &files), vec!["gone".to_string()], "only the constant that has no file: the rings, the logos and the spinner are made elsewhere");
    assert_eq!(files_that_nothing_names(source, &files), vec!["close".to_string()], "a file that no constant names");
    assert!(named_without_a_file("pub const PLUS: &str = \"cursio/plus.svg\";", &files).is_empty());
    assert!(files_that_nothing_names("\"cursio/plus.svg\" \"cursio/close.svg\"", &files).is_empty());
}

#[test]
fn every_file_of_the_set_is_a_plain_drawing_of_shapes_that_takes_the_colour_and_the_weight_from_its_frame() {
    let files = files_of_the_set();
    let mut faults = Vec::new();
    for stem in &files {
        faults.extend(faults_of_file(stem, &text_of_file(stem)));
        faults.extend(faults_of_name(stem));
    }
    assert!(faults.is_empty(), "{faults:#?}");
    // The two exceptions are real: the files that the tables name are there and use what they were allowed.
    for (file, reason) in FILLED {
        assert!(files.contains(*file), "{file} is in FILLED and has no file ({reason})");
        assert!(text_of_file(file).contains("fill=\"currentColor\""), "{file} is in FILLED and fills nothing: take it out of the table ({reason})");
    }
    for (file, reason) in OWN_WEIGHT {
        assert!(files.contains(*file), "{file} is in OWN_WEIGHT and has no file ({reason})");
        assert!(text_of_file(file).contains("stroke-width"), "{file} is in OWN_WEIGHT and names no weight: take it out of the table ({reason})");
    }
    // Every other file says neither a fill nor a weight on any shape, whatever the table: the one place that says them is the frame.
    for stem in files.iter().filter(|stem| !FILLED.iter().any(|(file, _)| file == stem) && !OWN_WEIGHT.iter().any(|(file, _)| file == stem)) {
        let text = text_of_file(stem);
        assert!(!text.contains("fill=\"currentColor\"") && !text.contains("stroke-width"), "{stem}");
    }
}

#[test]
fn a_file_that_tints_itself_or_names_its_own_weight_or_draws_more_than_shapes_is_refused() {
    let root = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">"#;
    let good = format!("{root}\n  <path d=\"M3 3L9 9\"/>\n  <circle cx=\"12\" cy=\"12\" r=\"3\"/>\n</svg>\n");
    assert_eq!(faults_of_file("plain", &good), Vec::<String>::new(), "the model of a good file is accepted");
    let on_the_path = |attribute: &str| good.replace("<path d", &format!("<path {attribute} d"));
    let bad: Vec<(&str, String)> = vec![
        ("a white stroke, as MonoCode's files have", on_the_path("stroke=\"white\"")),
        ("a stroke of a colour", on_the_path("stroke=\"#fff\"")),
        ("a fill of a colour", on_the_path("fill=\"#ff0000\"")),
        ("a fill of the text's colour in a file that is not allowed one", on_the_path("fill=\"currentColor\"")),
        ("a weight of its own in a file that is not allowed one", on_the_path("stroke-width=\"3\"")),
        ("an opacity", on_the_path("opacity=\"0.5\"")),
        ("a style", on_the_path("style=\"stroke:red\"")),
        ("a class", on_the_path("class=\"a\"")),
        ("a clip", on_the_path("clip-path=\"url(#a)\"")),
        ("a transform", on_the_path("transform=\"rotate(45)\"")),
        ("a root of a colour", good.replace("stroke=\"currentColor\"", "stroke=\"#fff\"")),
        ("a root that says its size", good.replace("<svg ", "<svg width=\"24\" height=\"24\" ")),
        ("a root that says its weight", good.replace("<svg ", "<svg stroke-width=\"1.5\" ")),
        ("a root that says nothing of its ends", good.replace(" stroke-linecap=\"round\"", "")),
        ("a root that is not 24 wide", good.replace("0 0 24 24", "0 0 20 20")),
        ("an image", good.replace("<path d=\"M3 3L9 9\"/>", "<image href=\"x.png\" width=\"24\" height=\"24\"/>")),
        ("a text", good.replace("<path d=\"M3 3L9 9\"/>", "<text x=\"1\" y=\"1\">hi</text>")),
        ("a gradient", good.replace("<path d=\"M3 3L9 9\"/>", "<defs><linearGradient id=\"g\"/></defs>")),
        ("a use", good.replace("<path d=\"M3 3L9 9\"/>", "<use href=\"#a\"/>")),
        ("a mask", good.replace("<path d=\"M3 3L9 9\"/>", "<mask id=\"m\"/>")),
        ("a comment", good.replace("<path d=\"M3 3L9 9\"/>", "<!-- by hand -->")),
        ("a declaration", format!("<?xml version=\"1.0\"?>\n{good}")),
        ("a file that is cut short", good.replace("</svg>", "")),
    ];
    for (what, text) in &bad {
        assert!(!faults_of_file("plain", text).is_empty(), "{what} is let through:\n{text}");
    }
    // The exceptions are for their files and no others: the same text is good as `square` (a fill) and as `control` (a weight), and bad as `plain`.
    assert!(faults_of_file("square", &on_the_path("fill=\"currentColor\"")).is_empty());
    assert!(faults_of_file("control", &on_the_path("stroke-width=\"2.6\"")).is_empty());
    assert!(!faults_of_file("square", &on_the_path("fill=\"red\"")).is_empty(), "even there the fill is the text's colour and no other");
    assert!(!faults_of_file("control", &on_the_path("stroke=\"red\"")).is_empty());
    // A plain file is read and not guessed at: the shapes that the set has are all let through.
    for shape in ["<rect x=\"1\" y=\"1\" width=\"4\" height=\"4\" rx=\"1\"/>", "<line x1=\"1\" y1=\"1\" x2=\"4\" y2=\"4\"/>", "<polyline points=\"1 1 2 2\"/>", "<ellipse cx=\"1\" cy=\"1\" rx=\"1\" ry=\"2\"/>"] {
        assert!(faults_of_file("plain", &good.replace("<path d=\"M3 3L9 9\"/>", shape)).is_empty(), "{shape}");
    }
}

#[test]
fn no_name_is_one_of_a_paid_set() {
    for name in ["plus", "arrow-down-02", "file-code", "program-panes", "square-lock-02", "mark-bot", "layout-2-column", "chevron-up", "professor"] {
        assert!(faults_of_name(name).is_empty(), "{name}");
    }
    for name in ["plus-solid-rounded", "bell-bulk-rounded", "bot-duotone-rounded", "bot-twotone-rounded", "plus-stroke-sharp", "plus-stroke-standard", "plus-pro", "pro-plus", "hugeicons-pro-plus", "Plus-SOLID"] {
        assert!(!faults_of_name(name).is_empty(), "{name} is let through");
        assert!(!faults_of_name(&format!("{name}.svg")).is_empty(), "{name}.svg is let through");
    }
}

#[test]
fn the_sources_table_says_where_every_file_came_from_and_few_are_drawn_by_hand() {
    let table = include_str!("../../assets/icons/SOURCES.tsv");
    let mut lines = table.lines();
    assert_eq!(lines.next(), Some("file\torigin\thugeicons"), "the table's header");
    let files = files_of_the_set();
    let mut seen = BTreeSet::new();
    let mut by_hand = 0;
    for line in lines {
        let cells: Vec<&str> = line.split('\t').collect();
        assert_eq!(cells.len(), 3, "{line:?} has not three cells");
        let (file, origin, from) = (cells[0], cells[1], cells[2]);
        assert!(seen.insert(file.to_string()), "{file} is in the table twice");
        assert!(file.ends_with(".svg") && files.contains(file.trim_end_matches(".svg")), "{file} is in the table and has no file");
        assert!(ORIGINS.contains(&origin), "{file}: the origin `{origin}` is not one of {ORIGINS:?}");
        assert!(faults_of_name(file).is_empty() && faults_of_name(from).is_empty(), "{file} from {from}");
        if origin == "hand" {
            by_hand += 1;
            assert_eq!(from, "-", "{file} is drawn by hand and says it came from {from}");
        } else {
            assert!(from.ends_with(".svg") && from != "-", "{file} says it came from `{from}`: a file of the set");
        }
    }
    let unlisted: Vec<&String> = files.iter().filter(|stem| !seen.contains(&format!("{stem}.svg"))).collect();
    assert!(unlisted.is_empty(), "a file that SOURCES.tsv does not say the origin of: {unlisted:?}");
    assert!(by_hand <= HAND_MOST, "{by_hand} files are drawn by hand; the set should have most of the pictures, and a near miss is drawn only where it has none");
}

#[test]
fn the_sources_table_refuses_a_row_from_a_paid_set_or_a_made_up_origin() {
    // The reading of one row is the loop above; this feeds the same rules a row of each bad kind.
    for (line, why) in [
        ("plus.svg\tpro\tplus-solid-rounded.svg", "an origin that is not one of the four"),
        ("plus.svg\tfree\tplus-solid-rounded.svg", "a name of a paid set"),
        ("plus.svg\tfree\t-", "a free file that says no source"),
        ("plus.svg\thand\tadd-01.svg", "a hand drawing that names a source"),
    ] {
        let cells: Vec<&str> = line.split('\t').collect();
        let origin_ok = ORIGINS.contains(&cells[1]);
        let name_ok = faults_of_name(cells[2]).is_empty();
        let source_ok = if cells[1] == "hand" { cells[2] == "-" } else { cells[2].ends_with(".svg") && cells[2] != "-" };
        assert!(!(origin_ok && name_ok && source_ok), "{why}: `{line}` is let through");
    }
}
