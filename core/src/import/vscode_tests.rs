//! A theme of VS Code is read as data: the colours of a look come out of its `colors`, what it did not say is filled in, what no place of a look takes is counted in the report, a
//! colour with a part of see-through is laid over the background, and a file that is no theme, is malformed or is too big is turned away with words and gives nothing.

use super::vscode::{self, Place, Reading};
use super::*;

/// A theme as the marketplace has them: comments in it, a comma before a bracket, a `type`, an `include` and rules for syntax that a look has no place for.
const MODERN: &str = r##"
// A dark theme of the VS Code kind.
{
    /* what it is called */
    "name": "Moonlit Modern",
    "type": "dark",
    "include": "./moonlit_base.json",
    "colors": {
        "editor.background": "#1f1f1f",
        "editor.foreground": "#cccccc",
        "editor.selectionBackground": "#264f78",
        "editor.lineHighlightBackground": "#2a2a2a",
        "editorCursor.foreground": "#aeafad",
        "textLink.foreground": "#4daafc",
        "button.background": "#0078d4",
        "activityBar.background": "#181818",
        "activityBar.foreground": "#d7d7d7",
        "tab.activeBackground": "#1f1f1f",
        "tab.inactiveBackground": "#181818",
        "tab.border": "#2b2b2b",
        "terminal.ansiBlack": "#000000",
        "terminal.ansiRed": "#f14c4c",
        "terminal.ansiGreen": "#23d18b",
        "terminal.ansiBlue": "#3b8eea",
        "terminal.ansiBrightRed": "#ff6e6e",
        "terminal.border": "#2b2b2b",
    },
    "tokenColors": [
        { "scope": "comment", "settings": { "foreground": "#6a9955" } },
        { "scope": "string", "settings": { "foreground": "#ce9178" } },
        { "scope": "keyword", "settings": { "foreground": "#569cd6" } },
    ],
    "semanticTokenColors": { "variable.readonly": "#4fc1ff", "parameter": "#9cdcfe" },
}
"##;

fn read(text: &str) -> Reading {
    vscode::read(text, "moonlit").unwrap_or_else(|why| panic!("a theme that reads: {why}"))
}

fn turned_away(text: &str) -> String {
    vscode::read(text, "moonlit").expect_err("a text that is no theme is turned away")
}

/// A theme with these colours and nothing else, as JSON.
fn with(colors: &[(&str, &str)]) -> String {
    let body: Vec<String> = colors.iter().map(|(key, value)| format!("{key:?}: {value:?}")).collect();
    format!("{{ \"colors\": {{ {} }} }}", body.join(", "))
}

#[test]
fn a_theme_with_comments_and_trailing_commas_gives_the_colours_a_look_has_a_place_for() {
    let reading = read(MODERN);
    let look = &reading.look;
    assert_eq!((look.name.as_str(), look.id.as_str(), look.light), ("Moonlit Modern", "", false));
    assert_eq!((look.bg, look.fg, look.cursor, look.selection), ([0x1f; 3], [0xcc; 3], [0xae, 0xaf, 0xad], [0x26, 0x4f, 0x78]));
    // The accent is what the theme calls a link, which is read before the colour of a button.
    assert_eq!(look.accent, [0x4d, 0xaa, 0xfc]);
    assert_eq!((look.ansi[1], look.ansi[2], look.ansi[4], look.ansi[9]), ([0xf1, 0x4c, 0x4c], [0x23, 0xd1, 0x8b], [0x3b, 0x8e, 0xea], [0xff, 0x6e, 0x6e]));
    let keys = |place: Place| reading.report.taken.iter().find(|taken| taken.place == place).map(|taken| taken.key);
    assert_eq!(keys(Place::Background), Some("editor.background"));
    assert_eq!(keys(Place::Selection), Some("editor.selectionBackground"));
    assert_eq!(keys(Place::Accent), Some("textLink.foreground"));
    assert_eq!(keys(Place::Ansi(1)), Some("terminal.ansiRed"));
}

#[test]
fn what_a_look_has_no_place_for_is_counted_and_named_and_never_followed() {
    let report = read(MODERN).report;
    // Eighteen keys in `colors`: ten came into the look, and eight did not.
    assert_eq!(report.taken.len(), 10, "the background, the text, the accent, the cursor, the selection and five of the palette");
    assert_eq!(report.left_keys, 8, "the colour of a button was not read: a link came first");
    let groups: Vec<(&str, usize)> = report.left.iter().map(|group| (group.name.as_str(), group.count)).collect();
    assert_eq!(groups, [("tab", 3), ("activityBar", 2), ("button", 1), ("editor", 1), ("terminal", 1)], "the biggest first, then by name");
    assert_eq!((report.syntax_rules, report.semantic_rules), (3, 2));
    assert_eq!(report.not_followed, ["include ./moonlit_base.json"], "a file that the theme names is a word in the report, never opened");
    assert!(report.unreadable.is_empty());
    assert_eq!(report.filled.len(), 11, "the other eleven of the palette hold what the terminal of VS Code shows");
    assert!(report.filled.iter().all(|place| matches!(place, Place::Ansi(_))));
}

#[test]
fn a_part_of_see_through_is_laid_over_the_background() {
    let text = with(&[("editor.background", "#102030"), ("editor.foreground", "#ffffff"), ("editor.selectionBackground", "#ffffff80"), ("terminalCursor.foreground", "#ff000000")]);
    let reading = read(&text);
    assert_eq!(reading.look.bg, [0x10, 0x20, 0x30]);
    // Half of white over that blue is what is seen, and that is what the look holds.
    assert_eq!(reading.look.selection, [136, 144, 152]);
    let laid = |place: Place| reading.report.taken.iter().find(|taken| taken.place == place).map(|taken| taken.laid);
    assert_eq!((laid(Place::Selection), laid(Place::Text), laid(Place::Background)), (Some(true), Some(false), Some(false)));
    // A colour that is all see-through is no colour: it is named as one that was not read, and the place is filled as for any that is not said.
    assert_eq!(reading.report.unreadable, ["terminalCursor.foreground"]);
    assert!(reading.report.filled.contains(&Place::Cursor));
    assert_eq!(reading.look.cursor, reading.look.fg, "a cursor that is not said is the text colour, as everywhere");
}

#[test]
fn a_background_that_is_see_through_is_laid_over_black_or_over_white_by_the_type_of_the_theme() {
    // The family of the look is the one of the colour that is seen: both of these are grey that is nearer to dark than to light.
    let dark = read(&with(&[("editor.background", "#ffffff80"), ("editor.foreground", "#eeeeee")]));
    assert_eq!((dark.look.bg, dark.look.light), ([128, 128, 128], false));
    let light = read(&format!("{{ \"type\": \"light\", \"colors\": {{ \"editor.background\": \"#00000080\", \"editor.foreground\": \"#111111\" }} }}"));
    assert_eq!((light.look.bg, light.look.light), ([127, 127, 127], false));
}

#[test]
fn a_theme_that_says_a_background_and_little_else_is_filled_in_as_vs_code_shows_it() {
    let light = read(r##"{ "type": "light", "colors": { "editor.background": "#ffffff", "tab.border": "#cccccc" } }"##);
    assert!(light.look.light);
    assert_eq!((light.look.bg, light.look.fg), ([0xff; 3], [0x33; 3]));
    assert_eq!((light.look.ansi[4], light.look.ansi[7]), ([0x04, 0x51, 0xa5], [0x55; 3]), "the palette of a light theme");
    assert_eq!(light.report.taken.len(), 1);
    assert_eq!(light.report.filled.len(), 4 + 16, "the text, the accent, the cursor, the selection and the palette");
    assert_eq!(light.report.left_keys, 1);
    let dark = read(r##"{ "colors": { "terminal.ansiRed": "#ff0000" } }"##);
    assert!(!dark.look.light);
    assert_eq!((dark.look.bg, dark.look.ansi[1], dark.look.ansi[2]), ([0x1e; 3], [0xff, 0, 0], [0x0d, 0xbc, 0x79]));
    assert!(dark.report.filled.contains(&Place::Background) && !dark.report.filled.contains(&Place::Ansi(1)));
    // With no accent in the file, the accent is the blue of the palette that stands out most from the background, as in every look made of a terminal's colours.
    assert_eq!(dark.look.accent, SchemeFile::from_palette(String::new(), String::new(), &Palette {
        fg: dark.look.fg, bg: dark.look.bg, cursor: None, selection_bg: None, selection_fg: None, ansi: dark.look.ansi,
    }).accent);
}

#[test]
fn a_name_is_the_one_in_the_file_cleaned_or_the_one_of_the_file() {
    let named = read(r##"{ "name": "  Night\u0007 Owl\u202e ", "colors": { "editor.background": "#011627" } }"##);
    assert_eq!(named.look.name, "Night Owl");
    let nameless = vscode::read(&with(&[("editor.background", "#011627")]), "night_owl").unwrap();
    assert_eq!(nameless.look.name, "night_owl");
    let long = read(&format!("{{ \"name\": {:?}, \"colors\": {{ \"editor.background\": \"#011627\" }} }}", "x".repeat(300)));
    assert_eq!(long.look.name.chars().count(), 60);
    let blank = vscode::read(&with(&[("editor.background", "#011627")]), " \u{7} ").unwrap();
    assert_eq!(blank.look.name, "Imported theme");
}

#[test]
fn text_that_is_no_theme_is_turned_away_in_words_and_never_panics() {
    for (text, words) in [
        ("", "is not valid JSON"),
        ("{ \"colors\": ", "is not valid JSON (line 1, column"),
        ("{ \"colors\": { \"editor.background\": \"#000\" ", "is not valid JSON"),
        ("[1, 2, 3]", "no VS Code theme"),
        ("\"a theme\"", "no VS Code theme"),
        ("{}", "has no `colors`"),
        ("{ \"colors\": [] }", "has no `colors`"),
        ("{ \"colors\": \"#000000\" }", "has no `colors`"),
        ("{ \"colors\": { \"tab.border\": \"#000000\" } }", "no colour that a look takes"),
        ("{ \"colors\": { \"editor.background\": 12, \"terminal.ansiRed\": \"red\", \"foreground\": null } }", "no colour that a look takes"),
    ] {
        let why = turned_away(text);
        assert!(why.contains(words), "{text:?} was said to be {why:?}, which has no {words:?}");
    }
    // Nesting that goes on for ever is cut where JSON itself stops it, and is no stack that runs out.
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert!(turned_away(&deep).contains("is not valid JSON"));
    let deep = format!("{{ \"colors\": {} }}", "{\"a\":".repeat(100_000));
    assert!(turned_away(&deep).contains("is not valid JSON"));
}

#[test]
fn a_file_that_is_too_big_is_turned_away_before_it_is_used() {
    let filler = " ".repeat(vscode::MOST_BYTES);
    let why = turned_away(&format!("{{ \"colors\": {{ \"editor.background\": \"#000\" }} }}{filler}"));
    assert!(why.contains("a theme file over 2 MB is not read"), "{why}");
    let keys: Vec<String> = (0..=vscode::MOST_KEYS).map(|at| format!("\"k.{at}\": \"#000\"")).collect();
    let why = turned_away(&format!("{{ \"colors\": {{ {} }} }}", keys.join(",")));
    assert!(why.contains("4001 colours"), "{why}");
    // One colour fewer than the most is read, with every key but the background left out.
    let keys: Vec<String> = (0..vscode::MOST_KEYS - 1).map(|at| format!("\"k.{at}\": \"#000\"")).collect();
    let big = read(&format!("{{ \"colors\": {{ \"editor.background\": \"#101010\", {} }} }}", keys.join(",")));
    assert_eq!((big.look.bg, big.report.left_keys, big.report.left.len()), ([0x10; 3], vscode::MOST_KEYS - 1, 1));
}

#[test]
fn the_keys_that_were_left_are_grouped_but_the_report_stays_short() {
    // Eighty words that each begin a key: the report names no more than it keeps, and counts them all.
    let keys: Vec<String> = (0..80).map(|at| format!("\"word{at:02}.border\": \"#123456\"")).collect();
    let reading = read(&format!("{{ \"colors\": {{ \"editor.background\": \"#101010\", {} }} }}", keys.join(",")));
    assert_eq!(reading.report.left_keys, 80);
    assert_eq!(reading.report.left.len(), 40);
    assert!(reading.report.left.iter().all(|group| group.count == 1));
}

#[test]
fn what_a_theme_names_is_never_opened() {
    let dir = tests_folder("vscode-named");
    // Beside the theme there is a file that it includes: its colours are not in the look, and its name is a word of the report.
    std::fs::write(dir.join("base.json"), with(&[("terminal.ansiRed", "#ff0000")])).unwrap();
    let text = r##"{ "include": "./base.json", "tokenColors": "./syntax.tmTheme", "colors": { "editor.background": "#202020" } }"##;
    let path = dir.join("child.json");
    std::fs::write(&path, text).unwrap();
    let theme_file::Chosen::Review(reading) = theme_file::choose(&path).unwrap() else { panic!("a theme of VS Code") };
    assert_eq!(reading.look.ansi[1], [0xcd, 0x31, 0x31], "the red of the included file is not read");
    assert_eq!(reading.report.not_followed, ["include ./base.json", "tokenColors ./syntax.tmTheme"]);
}

#[test]
fn a_key_that_says_no_colour_is_told_as_that_and_is_not_counted_as_one_with_no_place() {
    // Three keys that a place looks at and that are no colour (a see-through one, a word, a number too short), one that no place looks at, and the background that is read.
    let report = read(&with(&[
        ("editor.background", "#102030"),
        ("terminalCursor.foreground", "#ff000000"),
        ("terminal.ansiRed", "red"),
        ("terminal.ansiGreen", "#12"),
        ("tab.border", "#cccccc"),
    ]))
    .report;
    assert_eq!(report.unreadable, ["terminalCursor.foreground", "terminal.ansiRed", "terminal.ansiGreen"], "each is told, in the order that the places are looked at");
    let groups: Vec<(&str, usize)> = report.left.iter().map(|group| (group.name.as_str(), group.count)).collect();
    assert_eq!((report.left_keys, groups), (1, vec![("tab", 1)]), "only the key that no place looks at has no place: the three that were told are not told again as colours with none");
    assert!(
        [Place::Cursor, Place::Ansi(1), Place::Ansi(2)].iter().all(|place| report.filled.contains(place)),
        "a place that was given no colour holds what VS Code shows, and says so"
    );
}

/// A theme as the generator of VS Code writes it: the schema line has an address in it, whose two slashes are no comment, comments of both kinds stand where a comment may (after a comma,
/// between a key and its value, over the last rule of a list) and a comma stands before every closing bracket.
const SCHEMA_STYLE: &str = r##"// Written by hand.
{
    "$schema": "vscode://schemas/color-theme", // the address has two slashes in it
    "name": /* what it is called */ "Harbor Night",
    "type": "dark",
    "include": "./harbor_base.json",
    "colors": {
        "editor.background": "#14161f", /* the ground */
        "editor.foreground": "#c8cad3",
        "terminal.ansiRed": "#ff6e6e", // after a comma
        "tab.activeBackground": "#1b1e2b",
    },
    "tokenColors": [
        { "scope": ["comment", "string"], "settings": { "foreground": "#667788", }, },
        /* a rule that is put away
        { "scope": "keyword", "settings": { "foreground": "#c792ea" } }, */
    ],
}
"##;

#[test]
fn a_theme_file_in_the_style_of_the_generator_is_read_whole_and_the_file_is_left_as_it_was() {
    let dir = tests_folder("vscode-schema-style");
    // The file that it names to build on is there beside it, with loud colours that would show in the look if it were opened.
    let base = r##"{ "type": "light", "colors": { "editor.background": "#ffffff", "terminal.ansiRed": "#00ff00" } }"##;
    std::fs::write(dir.join("harbor_base.json"), base).unwrap();
    let path = dir.join("harbor-night.jsonc");
    std::fs::write(&path, SCHEMA_STYLE).unwrap();
    let theme_file::Chosen::Review(reading) = theme_file::choose(&path).unwrap() else { panic!("a theme of VS Code") };
    let look = &reading.look;
    assert_eq!((look.name.as_str(), look.bg, look.fg, look.ansi[1], look.light), ("Harbor Night", [0x14, 0x16, 0x1f], [0xc8, 0xca, 0xd3], [0xff, 0x6e, 0x6e], false));
    let report = &reading.report;
    assert_eq!(report.not_followed, ["include ./harbor_base.json"], "the file that it names is a word in the report and is never opened");
    assert_eq!(report.syntax_rules, 1, "the rule that is commented out is no rule");
    let groups: Vec<(&str, usize)> = report.left.iter().map(|group| (group.name.as_str(), group.count)).collect();
    assert_eq!((report.left_keys, groups), (1, vec![("tab", 1)]));
    assert!(report.unreadable.is_empty());
    // Choosing it wrote nothing and changed nothing: the theme file is byte for byte what it was, and the folder holds the two files that were put there.
    assert_eq!(std::fs::read(&path).unwrap(), SCHEMA_STYLE.as_bytes());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
}

#[test]
fn a_file_is_what_it_says_it_is_and_choosing_it_writes_nothing() {
    let dir = tests_folder("vscode-choose");
    let put = |name: &str, bytes: &[u8]| {
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    for name in ["Moonlit.json", "Moonlit.jsonc", "Moonlit", "Moonlit.txt"] {
        let chosen = theme_file::choose(&put(name, MODERN.as_bytes())).unwrap();
        assert!(matches!(&chosen, theme_file::Chosen::Review(reading) if reading.look.name == "Moonlit Modern"), "{name} is a theme of VS Code by what is in it");
    }
    let marked = theme_file::choose(&put("marked.json", &[&[0xef, 0xbb, 0xbf][..], MODERN.as_bytes()].concat())).unwrap();
    assert!(matches!(marked, theme_file::Chosen::Review(_)), "a byte-order mark before the brace is no matter");
    let before: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert!(before.iter().all(|name| !name.to_string_lossy().ends_with(".toml")) && !dir.join("schemes").exists(), "nothing of a look was written");
    let wide: Vec<u8> = MODERN.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let why = theme_file::choose(&put("wide.json", &[&[0xff, 0xfe][..], &wide].concat())).unwrap_err();
    assert!(why.contains("UTF-16"), "{why}");
    let why = theme_file::choose(&put("broken.json", b"{ \"colors\": { \"editor.background\": ")).unwrap_err();
    assert!(why.contains("broken.json is not valid JSON"), "{why}");
    let big = put("big.json", &[&b"{ \"colors\": { \"editor.background\": \"#000\" } }"[..], &vec![b' '; vscode::MOST_BYTES]].concat());
    assert!(theme_file::choose(&big).unwrap_err().contains("is not read"));
}

#[test]
fn ghostty_and_iterm_files_are_read_as_they_were_and_are_no_theme_of_vs_code() {
    let dir = tests_folder("vscode-regression");
    let ghostty = "palette = 1=#bf616a\nbackground = #2e3440\nforeground = #d8dee9\n# {\"colors\": {}}\n";
    let path = dir.join("Nord");
    std::fs::write(&path, ghostty).unwrap();
    assert!(!vscode::looks_like(ghostty));
    assert_eq!(theme_file::choose(&path).unwrap(), theme_file::Chosen::Look(theme_file::read(&path).unwrap()));
    let colour = |part: &str| format!("<dict><key>Red Component</key><real>{part}</real><key>Green Component</key><real>{part}</real><key>Blue Component</key><real>{part}</real></dict>");
    let ansi: String = (0..16).map(|at| format!("<key>Ansi {at} Color</key>{}", colour("0.4"))).collect();
    let iterm = format!("<?xml version=\"1.0\"?>\n<plist version=\"1.0\"><dict>{ansi}<key>Background Color</key>{}<key>Foreground Color</key>{}</dict></plist>\n", colour("0"), colour("1"));
    let path = dir.join("Dark.itermcolors");
    std::fs::write(&path, &iterm).unwrap();
    assert!(!vscode::looks_like(&iterm));
    assert_eq!(theme_file::choose(&path).unwrap(), theme_file::Chosen::Look(theme_file::read(&path).unwrap()));
    // A file of any other kind still says that it has no colours, in the words it had.
    let path = dir.join("notes.txt");
    std::fs::write(&path, "buy milk\n").unwrap();
    assert!(theme_file::choose(&path).unwrap_err().contains("has no colours in it"));
}
