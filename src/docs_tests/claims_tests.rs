//! What the pages say that the code can be asked, held to the code. The audit of the night shift `night_docs_claims_vs_code` read every
//! statement of the pages against the code and found seven kinds that are cheap to hold: a default that the reference gives, an environment
//! variable that a page names, a word of a window that a page quotes (a `Set up hooks` button that was gone was still taught), a step of
//! a script that a page lists (the list had lost steps), a file or a folder that a page names, a key of the table of shortcuts, and a host
//! that the code asks by itself (the page that says it lists everything that leaves the Mac had left one out). A page that is mended, or a
//! code that is changed, goes through here.

use super::{code_of, documents, root};
use crate::config::TEMPLATE;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The keys of the top table of the reference that the commented file of a new config has no line `# key = value` for. The list only
/// shrinks: a key that is given its line there leaves it, and a key that is put in the table with no line there has to be added with a reason.
const NO_LINE_IN_THE_NEW_FILE: &[&str] = &[
    // Written by the settings window, never listed in the new file.
    "agent_icons",
    "resume_agents",
    "tab_facts",
    // MENDED to the new fact (his A979e, 2026-11-17): `tabs` left this list, as the list says a key that is given its line does. The new file has `# tabs = "vertical"` now, the word that a
    // person's own window has until the file says (`TabsLayout::UNTIL_SAID`), and the reference gives the same word (`config::default_look_tests` pins the three together).
    // Not set until a person chooses a prefix key on the Keyboard page (a key added after this audit's base): there is no value to comment out.
    "keymap_prefix",
    // Written by Settings, Computers when a person lets one computer's line go on another's: there is no order to comment out until one is made.
    "machine_order",
    // The older name of `chrome`: a file that has it is still read and keeps its word, but the new file has no line for it (its line for `chrome` says so), so there is nothing to comment out.
    "chrome_when_list_away",
    // MENDED to the new fact: the switch `New message at the top` is gone from the settings and the new file says nothing of it (a test of `config` pins that the template has no word of it).
    // The reference keeps the row, because a file that still has the key is read and is not wrong, so the key has a row there and no line here.
    "new_page",
    // MENDED to the new fact: the prototype viewer that this key turned on is gone, and the new file says nothing of it (a test of `config` pins that). The reference keeps the row,
    // because a file that still has the key is read and is not wrong, so the key has a row there and no line here.
    "diff_kit",
];

/// A word that the pages quote from the windows, and the file of the code that has it as a string. A rename in the code fails here, and
/// the pages are then mended to the new word.
const WORDS: &[(&str, &str)] = &[
    ("Take Cursio out of it", "src/settings_ui/catalogue_page/rows.rs"),
    ("Set up agents", "src/palette.rs"),
    ("Report a problem\u{2026}", "src/palette.rs"),
    ("Point at the screen", "src/palette.rs"),
    ("Set up my agents so Cursio can tell me when one needs me", "core/src/welcome/plan.rs"),
    ("Set up agents", "src/welcome_ui.rs"),
    // MENDED to the new fact: the title of the page is the constant `TITLE` of `welcome/folders.rs`; the file of the page only quoted it in a comment, which the page now says in its own words.
    ("Pick a folder to start in", "core/src/welcome/folders.rs"),
    // MENDED to the new fact (his b6167): the word is a step of the row `Update automatically`, whose steps are made in the ladder of `update_levels.rs`, and no row of the page of its own.
    ("Look for updates", "src/workspace/update_levels.rs"),
    ("Show how to install", "src/chat_states.rs"),
    // MENDED to the new fact: the menu of a pane has no `Make this agent a Manager` line now, so that row is gone. The pages send a person to the palette
    // for the mark, in the palette's own case, and to `New Manager`, so these two words are what the pages quote and the code has to keep.
    ("Make this agent a manager", "src/palette.rs"),
    ("New Manager", "src/palette.rs"),
    ("Brief this manager", "src/workspace/managers.rs"),
    ("Open as Thread", "src/workspace/card/session_rows.rs"),
    ("Undo all", "src/chat_ui/cards.rs"),
    ("Keep all", "src/chat_ui/cards.rs"),
    ("Create pull request", "src/workspace/card/branch_view.rs"),
    ("Resolve conflicts", "src/workspace/card/branch_view.rs"),
    ("Install Cursio", "src/settings_ui/computers.rs"),
    ("Show Thread", "src/workspace/forms.rs"),
    ("Show Terminal", "src/workspace/forms.rs"),
    ("New Thread", "src/app.rs"),
];

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}"))
}

/// The README, `SECURITY.md`, `NOTICES.md`, `CHANGELOG.md` and every page of `docs/`.
fn pages() -> Vec<(PathBuf, String)> {
    let mut pages = documents();
    for name in ["SECURITY.md", "NOTICES.md", "CHANGELOG.md"] {
        pages.push((root().join(name), read(name)));
    }
    pages
}

fn backticked(cell: &str) -> Vec<String> {
    cell.split('`').skip(1).step_by(2).map(str::to_string).collect()
}

/// The rows of the top table of the settings in the reference: what is in backticks in the first cell (the keys) and in the second (the
/// defaults, or words that say how the default comes about).
fn top_rows() -> Vec<(Vec<String>, Vec<String>)> {
    let table = crate::testkit::tree::read("docs/REFERENCE.md")
        .split("## Settings")
        .nth(1)
        .and_then(|rest| rest.split("The rest are in tables of their own").next())
        .expect("the settings part of the reference");
    table
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.trim().trim_matches('|').split('|').map(str::trim).collect();
            (cells.len() >= 3 && cells[0].starts_with('`')).then(|| (backticked(cells[0]), backticked(cells[1])))
        })
        .collect()
}

/// Whether a default of the reference is a value that a line of the new file can say: a word in quotes, a switch or a number.
fn is_value(default: &str) -> bool {
    default.starts_with('"') || default == "true" || default == "false" || default.parse::<f64>().is_ok()
}

#[test]
fn the_defaults_of_the_top_table_are_the_ones_of_the_new_file() {
    let mut compared = 0;
    for (keys, defaults) in top_rows() {
        // A row with one backticked default for each key; a row that says `not set` or how the default comes about has nothing to compare.
        if keys.len() != defaults.len() {
            continue;
        }
        for (key, default) in keys.iter().zip(&defaults) {
            if !is_value(default) || NO_LINE_IN_THE_NEW_FILE.contains(&key.as_str()) {
                continue;
            }
            let start = format!("# {key} = ");
            assert!(
                TEMPLATE.lines().any(|line| line.strip_prefix(start.as_str()) == Some(default.as_str())),
                "the reference gives {default} for `{key}`, and the new config file has no line `{start}{default}`"
            );
            compared += 1;
        }
    }
    assert!(compared >= 20, "only {compared} defaults were compared: the table of the reference, or the way it is read, has changed");
}

#[test]
fn the_keys_of_the_top_table_that_the_new_file_has_no_line_for_are_the_listed_ones() {
    let without: BTreeSet<String> = top_rows()
        .into_iter()
        .flat_map(|(keys, _)| keys)
        .filter(|key| {
            let start = format!("# {key} = ");
            !TEMPLATE.lines().any(|line| line.starts_with(start.as_str()))
        })
        .collect();
    let listed: BTreeSet<String> = NO_LINE_IN_THE_NEW_FILE.iter().map(|key| key.to_string()).collect();
    assert_eq!(without, listed, "the keys of the top table with no line in the new file are not the listed ones: mend the list (it only shrinks)");
}

/// The names that begin with `CURSIO_` in a text.
fn variables(text: &str) -> BTreeSet<String> {
    const PREFIX: &str = "CURSIO_";
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find(PREFIX) {
        let tail = &rest[at..];
        let end = tail.find(|ch: char| !(ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')).unwrap_or(tail.len());
        if end > PREFIX.len() {
            found.insert(tail[..end].to_string());
        }
        rest = &tail[PREFIX.len()..];
    }
    found
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, out);
        } else if path.extension().is_some_and(|ext| ["rs", "sh", "yml", "py"].iter().any(|want| ext == *want)) {
            out.push(path);
        }
    }
}

#[test]
fn the_environment_variables_the_pages_name_are_in_the_code() {
    let named: BTreeSet<String> = pages().iter().flat_map(|(_, text)| variables(text)).collect();
    assert!(named.len() >= 6, "the pages name only {named:?}: the reading of them has changed");
    let mut sources = Vec::new();
    for place in ["src", ".github", "release"] {
        files_under(&root().join(place), &mut sources);
    }
    sources.push(root().join("bundle.sh"));
    let mut in_code = BTreeSet::new();
    for path in sources.iter().filter(|path| !path.ends_with(file!())) {
        if let Ok(text) = std::fs::read_to_string(path) {
            in_code.extend(variables(&text));
        }
    }
    let gone: Vec<&String> = named.difference(&in_code).collect();
    assert!(gone.is_empty(), "the pages name environment variables that no file of the code has: {gone:?}");
}

#[test]
fn the_words_of_the_windows_that_the_pages_quote_are_in_the_code() {
    let all: String = pages().into_iter().map(|(_, text)| text).collect::<Vec<_>>().join("\n");
    for (word, file) in WORDS {
        assert!(all.contains(word), "no page quotes {word:?} any more: take it out of the table `WORDS`");
        // The code spells the ellipsis mark `\u{2026}` in a string, and the pages have the mark itself.
        assert!(read(file).replace("\\u{2026}", "\u{2026}").contains(&format!("\"{word}\"")), "{file} has no string {word:?}, which the pages quote: mend the pages (and the table) to the new word");
    }
}

/// The first words of the lines that begin a step (a lower case word at the very start of the line; the lines that go on are indented).
fn steps(lines: impl Iterator<Item = String>) -> BTreeSet<String> {
    lines
        .filter(|line| line.starts_with(|ch: char| ch.is_ascii_lowercase()))
        .filter_map(|line| line.split(|ch: char| !(ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')).next().map(str::to_string))
        .filter(|word| !word.is_empty())
        .collect()
}

#[test]
fn every_step_that_scripts_md_lists_is_a_step_of_the_header_of_the_harness() {
    let harness = read("src/harness.rs");
    let header = harness.lines().take_while(|line| line.starts_with("//!")).filter_map(|line| line.strip_prefix("//! ")).map(str::to_string);
    let in_header = steps(header);
    let page = read("docs/scripts.md");
    let block = page
        .split("## The steps")
        .nth(1)
        .and_then(|rest| rest.split("```text").nth(1))
        .and_then(|rest| rest.split("```").next())
        .expect("the list of steps in scripts.md");
    let listed = steps(block.lines().map(str::to_string));
    assert!(listed.len() >= 60, "scripts.md lists only {} steps: the list, or the way it is read, has changed", listed.len());
    let gone: Vec<&String> = listed.difference(&in_header).collect();
    assert!(gone.is_empty(), "scripts.md lists steps that the header of src/harness.rs does not have: {gone:?}");
}

/// Whether a word that a page shows in code is a file or a folder of the repository: it begins with one of its folders, or is a script or
/// a manifest at its root.
fn is_repository_path(token: &str) -> bool {
    const FOLDERS: &[&str] = &["src/", "docs/", "release/", "plugins/", "extensions/", "assets/", "icon/", ".github/"];
    const ROOT_FILES: &[&str] = &["bundle.sh", "sign-dev.sh", "Cargo.toml", "Cargo.lock", "deny.toml", "build.rs"];
    FOLDERS.iter().any(|folder| token.starts_with(folder)) || ROOT_FILES.contains(&token)
}

#[test]
fn the_files_and_folders_the_pages_name_are_in_the_repository() {
    let mut named = 0;
    let mut gone = Vec::new();
    for (path, text) in pages() {
        for code in code_of(&text) {
            let token = code.trim().trim_end_matches(['.', ',', ';', ':']);
            // A pattern (`src/**/*.rs`), a placeholder (`<id>`) or a home folder is no name of a file here.
            if !is_repository_path(token) || token.contains(['*', '<', '{', '~', ' ']) {
                continue;
            }
            named += 1;
            if !root().join(token.trim_end_matches('/')).exists() {
                gone.push(format!("{}: {token}", path.display()));
            }
        }
    }
    assert!(named >= 30, "the pages name only {named} files and folders: the reading of them has changed");
    assert!(gone.is_empty(), "the pages name files or folders that are not in the repository: {gone:?}");
}

/// The modifiers and the key of what a `KeyBinding::new("cmd-shift-d", ...)` of the code says. A backslash is written twice in a Rust
/// string, and the key `-` makes the text end in two dashes.
fn binding_of(text: &str) -> (BTreeSet<String>, String) {
    let text = text.replace("\\\\", "\\");
    if text == "-" {
        return (BTreeSet::new(), "-".to_string());
    }
    if let Some(modifiers) = text.strip_suffix("--") {
        return (modifiers.split('-').map(str::to_string).collect(), "-".to_string());
    }
    let mut parts: Vec<&str> = text.split('-').collect();
    let key = parts.pop().unwrap_or_default().to_string();
    (parts.into_iter().map(str::to_string).collect(), key)
}

/// The modifiers and the key of a shortcut as the table of the reference writes it (`⇧⌘D`, `⌃Tab`, `⌘↑`).
fn shortcut_of(token: &str) -> (BTreeSet<String>, String) {
    let mut modifiers = BTreeSet::new();
    let mut rest = token.trim().replace("\\\\", "\\");
    while let Some(name) = match rest.chars().next() {
        Some('⌘') => Some("cmd"),
        Some('⌥') => Some("alt"),
        Some('⇧') => Some("shift"),
        Some('⌃') => Some("ctrl"),
        _ => None,
    } {
        modifiers.insert(name.to_string());
        rest = rest.chars().skip(1).collect();
    }
    let key = match rest.as_str() {
        "↑" => "up".to_string(),
        "↓" => "down".to_string(),
        "←" => "left".to_string(),
        "→" => "right".to_string(),
        other => other.to_lowercase(),
    };
    (modifiers, key)
}

/// The chords that the one table of the window's commands gives (`src/keymap/table.rs`, since the Keyboard page: `app.rs` no longer lists a
/// `KeyBinding::new("cmd-d", ...)` for each command, it binds from the table). Each row says its chords as `&["cmd-d", "ctrl-shift-tab"]`; a
/// chord may hold `[` or `]` (`cmd-]`), so a list is read by its quotes and commas and not up to the first `]`.
fn table_chords() -> Vec<String> {
    let text = read("src/keymap/table.rs");
    let mut chords = Vec::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("&[\"") {
        let mut tail = &rest[at + 2..];
        loop {
            tail = tail.trim_start();
            let Some(open) = tail.strip_prefix('"') else { break };
            let Some(end) = open.find('"') else { break };
            chords.push(open[..end].to_string());
            tail = open[end + 1..].trim_start();
            match tail.strip_prefix(',') {
                Some(more) => tail = more,
                None => break,
            }
        }
        rest = tail;
    }
    chords
}

/// Every key that a `KeyBinding::new("...", ...)` of the code (not of a test) binds, and every chord of the table of commands.
fn bound_keys() -> BTreeSet<(BTreeSet<String>, String)> {
    const OPEN: &str = "KeyBinding::new(\"";
    let mut files = Vec::new();
    files_under(&root().join("core/src"), &mut files);
    files_under(&root().join("src"), &mut files);
    let mut bound = BTreeSet::new();
    for path in files.iter().filter(|path| path.extension().is_some_and(|ext| ext == "rs")) {
        let relative = path.strip_prefix(root()).unwrap_or(path).to_string_lossy().to_string();
        if relative.contains("test") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        let mut rest = text.as_str();
        while let Some(at) = rest.find(OPEN) {
            let tail = &rest[at + OPEN.len()..];
            let Some(end) = tail.find('"') else { break };
            bound.insert(binding_of(&tail[..end]));
            rest = &tail[end..];
        }
    }
    for chord in table_chords() {
        bound.insert(binding_of(&chord));
    }
    bound
}

/// The keys that the second cell of a row of the table of shortcuts names, one by one as the table writes them (`⇧⌘]`, `⌃Tab`). A cell may also
/// tell a way that has no key (`Drag the tab to the edge`): those words are left out, because no binding of the code can be found for words (b596).
fn keys_of_cell(cell: &str) -> Vec<String> {
    if cell.starts_with("⌥⌘ and an arrow") {
        return ["⌥⌘←", "⌥⌘→", "⌥⌘↑", "⌥⌘↓"].iter().map(|key| key.to_string()).collect();
    }
    cell.replace(" or ", ", ").replace(" and ", ", ").split(", ").filter(|token| is_a_key(token)).map(str::to_string).collect()
}

/// Whether a piece of a cell is a key as the table writes it: the glyphs of the modifiers and then ONE key (a character, an arrow, a name such
/// as `Tab` or `F5`), or such a key alone (`Esc`). Anything else is words (`Hold ⌥`, `⌘-click`, `Click`). A key that is written wrong (`⌘TT`,
/// `⌘ T`, glyphs and nothing else) is still taken for a key, so that no binding is found for it and the table is told, which words would hide.
fn is_a_key(token: &str) -> bool {
    const MODIFIERS: [char; 4] = ['⌘', '⌥', '⇧', '⌃'];
    const NAMED: [&str; 13] = ["Tab", "Return", "Enter", "Esc", "Escape", "Space", "Delete", "Backspace", "Home", "End", "PageUp", "PageDown", "Insert"];
    let rest = token.trim_start_matches(MODIFIERS);
    let with_modifier = rest.len() < token.len();
    let function = rest.strip_prefix('F').and_then(|number| number.parse::<u8>().ok()).is_some_and(|number| (1..=20).contains(&number));
    NAMED.contains(&rest) || function || rest.chars().count() == 1 || (with_modifier && !rest.chars().any(char::is_lowercase))
}

#[test]
fn the_keys_of_the_table_of_shortcuts_are_bound_in_the_code() {
    let bound = bound_keys();
    let section = crate::testkit::tree::read("docs/REFERENCE.md").split("## Shortcuts").nth(1).and_then(|rest| rest.split("## Working on the code").next()).expect("the shortcuts of the reference");
    let mut checked = 0;
    let mut unbound = Vec::new();
    // The keys of "In a change you are reading" are letters that the view of a change takes itself, and the keys of "In a Thread's field" are the
    // field's own (`InputEvent::PressEnter`, `chat_ui::send_ways`: build138, t1): neither is a binding of the window.
    let mut taken_by_a_view = false;
    for line in section.lines() {
        if line.starts_with("**") {
            taken_by_a_view = line.contains("In a change you are reading") || line.contains("In a Thread's field");
            continue;
        }
        if taken_by_a_view || !line.starts_with('|') {
            continue;
        }
        let cells: Vec<&str> = line.trim().trim_matches('|').split('|').map(str::trim).collect();
        if cells.len() < 2 || cells[0] == "Action" || cells[0].starts_with("---") {
            continue;
        }
        for token in keys_of_cell(cells[1]) {
            checked += 1;
            if !bound.contains(&shortcut_of(&token)) {
                unbound.push(format!("{} ({token})", cells[0]));
            }
        }
    }
    assert!(checked >= 40, "only {checked} shortcuts were read: the table of the reference, or the way it is read, has changed");
    assert!(unbound.is_empty(), "the table of shortcuts names keys that no `KeyBinding::new` of the code binds: {unbound:?}");
}

/// b596: a row of the table may tell a way that has no key (a drag, a click with a key held, a word typed in the palette). Its cell is words,
/// and words are not keys that some `KeyBinding::new` has to bind: the test read every cell as keys, so such a row was a red that only a
/// made-up key or a missing row could mend.
#[test]
fn a_cell_of_the_table_of_shortcuts_that_says_words_names_no_key() {
    for words in ["Drag the tab to the edge", "Hold ⌥ and click a link", "Type set and a space in the palette", "Double-tap ⌘", "Click", "⌘-click a link"] {
        assert!(keys_of_cell(words).is_empty(), "{words:?} is words: {:?}", keys_of_cell(words));
    }
    // A key that has no modifier is still a key when it is a name that a key has.
    assert_eq!(keys_of_cell("Esc"), ["Esc"]);
    assert_eq!(keys_of_cell("F5 or ⌥Return"), ["F5", "⌥Return"]);
    // A cell of keys is still read key by key, with the same words between them as before.
    assert_eq!(keys_of_cell("⌘T"), ["⌘T"]);
    assert_eq!(keys_of_cell("⇧⌘] or ⌃Tab"), ["⇧⌘]", "⌃Tab"]);
    assert_eq!(keys_of_cell("⌘G, ⇧⌘G"), ["⌘G", "⇧⌘G"]);
    assert_eq!(keys_of_cell("⌘,"), ["⌘,"]);
    assert_eq!(keys_of_cell("⌘=, ⌘-, ⌘0"), ["⌘=", "⌘-", "⌘0"]);
    assert_eq!(keys_of_cell("⌃⇧Tab and ⌥Return"), ["⌃⇧Tab", "⌥Return"]);
    assert_eq!(keys_of_cell("⌥⌘ and an arrow"), ["⌥⌘←", "⌥⌘→", "⌥⌘↑", "⌥⌘↓"]);
    // A cell of both has its keys checked and its words left alone.
    assert_eq!(keys_of_cell("⌘T or Double-tap ⌘"), ["⌘T"]);
    // A key that is written wrong is still a key and not words, so that no binding is found for it and the table says so.
    assert_eq!(keys_of_cell("⌘TT"), ["⌘TT"]);
    assert_eq!(keys_of_cell("⌘ T"), ["⌘ T"]);
    assert_eq!(keys_of_cell("⌥⌘"), ["⌥⌘"]);
}

/// The hosts that Cursio's own code asks with no person's word for it, or that a typed phrase goes to (`outbound_tests::hosts::HOSTS` has
/// each with its reason; the others there are install lines that are shown and never run, homepages of a catalogue, this computer and names
/// that are written and never fetched). The README says that section 6 of `docs/INSTALL.md` lists everything that leaves the Mac, so a
/// host of this kind that is added to the code is added there too, and this list says so.
const HOSTS_ASKED_BY_CURSIO: &[&str] =
    &["github.com", "registry.npmjs.org", "downloads.claude.ai", "downloads.factory.ai", "static.devin.ai", "antigravity-cli-auto-updater-974169037036.us-central1.run.app", "cursor.com", "duckduckgo.com", "www.google.com", "www.bing.com", "search.brave.com", "raw.githubusercontent.com"];

#[test]
fn what_leaves_your_mac_names_the_hosts_that_the_code_asks_by_itself() {
    let install = read("docs/INSTALL.md");
    let section = install
        .split("## 6. What leaves your Mac")
        .nth(1)
        .and_then(|rest| rest.split("\n## 7.").next())
        .expect("section 6 of docs/INSTALL.md, What leaves your Mac");
    let missing: Vec<&&str> = HOSTS_ASKED_BY_CURSIO.iter().filter(|host| !section.contains(**host)).collect();
    assert!(missing.is_empty(), "section 6 of docs/INSTALL.md does not name {missing:?}, which the code asks by itself");
    let table = read("src/outbound_tests/hosts.rs");
    let gone: Vec<&&str> = HOSTS_ASKED_BY_CURSIO.iter().filter(|host| !table.contains(&format!("(\"{host}\","))).collect();
    assert!(gone.is_empty(), "the table of hosts of the outbound tests no longer has {gone:?}: take it out of HOSTS_ASKED_BY_CURSIO too");
    assert!(read("README.md").contains("docs/INSTALL.md#6-what-leaves-your-mac"), "the README no longer sends a reader to section 6 of INSTALL.md");
}

/// SECURITY.md says that the agent's browser tool can open `file:` and `data:` pages, as well as `http`, `https` and `about`. The one function
/// that the command and the tool take an address through opens those five kinds and no other scheme, so a sixth kind is a new line of that
/// page (`browser::tests` holds `file:` and `about:`, and that `javascript:` is refused; `data:` had no pin).
#[test]
fn the_browser_opens_the_five_kinds_of_address_that_security_md_names_and_no_other() {
    for opened in ["http://example.com", "https://example.com", "file:///tmp/a.html", "about:blank", "data:text/html,hi"] {
        assert_eq!(crate::browser::address(opened), Ok(opened.to_string()), "{opened} is a kind of address that SECURITY.md names");
    }
    for refused in ["javascript:alert(1)", "chrome://settings", "view-source:https://example.com", "ftp://example.com", "blob:https://example.com/x"] {
        assert!(crate::browser::address(refused).is_err(), "{refused} is a kind that SECURITY.md does not name, and the browser tool opens it");
    }
    assert!(read("SECURITY.md").contains("can open `file:` and `data:` pages"), "the sentence that this test holds is gone from SECURITY.md");
}

/// README.md and SECURITY.md say that in a folder with no git a `.gitignore` is read (what it lists is not copied) and that `node_modules`,
/// `target` and a few like them are never copied. The first is how the files are listed, the second is the list that a shadow store is given
/// (`outbound_tests::what_it_keeps` holds the other half: that the names of secrets are NOT in that list).
#[test]
fn the_shadow_store_reads_a_gitignore_and_leaves_out_node_modules_and_target_as_the_pages_say() {
    let code = read("core/src/checkpoint.rs");
    let exclude = code
        .split("const SHADOW_EXCLUDE: &str = \"\\")
        .nth(1)
        .and_then(|rest| rest.split("\";").next())
        .expect("the list of what a shadow store leaves out was not found");
    for left_out in ["node_modules/", "target/"] {
        assert!(exclude.contains(left_out), "the shadow store no longer leaves out `{left_out}`: README.md and SECURITY.md say that it is never copied");
    }
    assert!(
        code.contains("\"ls-files\", \"-z\", \"--cached\", \"--others\", \"--exclude-standard\""),
        "the files of a folder are no longer listed with the rules of the folder's own `.gitignore`: the pages say that it is read"
    );
    for place in ["README.md", "SECURITY.md"] {
        let text = read(place).split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            text.contains("unless a `.gitignore` lists them (`node_modules`, `target` and a few like them are never copied)"),
            "{place} no longer says what the shadow store does not copy"
        );
    }
}
