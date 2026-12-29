//! The tests of the engine and the tests of the window, read for the two ways that a test ties one package to the other.
//!
//! `core_rules` keeps the PROGRAM of the engine from naming the window. A test is code too, and a package with no window cannot build a test that names
//! one; nor can a test of the window name what only a test of the engine builds (an item behind `#[cfg(test)]` is not there for another package). Two
//! more rules read the sources the same way (comments and the text of strings are not read):
//!
//! - (e) the TEST text of every file of an engine module (a `#[cfg(test)]` item of a file, a file that a `#[cfg(test)] mod` declares and the files under it, a
//!   file that is a test by its name) names no module of the window and no item that the root holds (`crate::W`, `super::super::W`, `crate::usage_of`), nor a
//!   module that only tests are built with (`crate::words_test`). `crate::testkit` is the one place that every test may name. `ALLOWED_TESTS` is what is still said:
//!   a file, what kind, how many, and what takes it out. A file that says more than its row fails, and so does a row that says more than its file.
//! - (f) the TEST text of every file that is not the engine's names no item that only a test builds in an engine module (`crate::wire::pane_info_for_test`,
//!   `crate::vendors::real_screens_tests`): such an item is reached through `testkit`. `ALLOWED_TEST_ITEMS` is the same table, by item.
//!
//! Both tables only get shorter. (f) also reads a name that a `use` line gave (`use crate::vendors;` and then `vendors::all()`, `use crate::vendors as v;` and `v::all()`),
//! and the names that a file takes from the module above by `use super::*` or `use super::NAME`. What the two cannot see: a bare name that arrives by a glob over an engine
//! module (`use crate::config::*`, then `forget_test_marks()`), a name that a window module re-exports from the engine by a glob (`pub use crate::thread_states::*` in
//! `chat_states`, then `chat_states::NAME`), or a module that stands in the middle of a file and is not a test.

use super::*;
use std::collections::BTreeSet;

/// What the tests of the engine still say about the window or the root: the file, the kind, how many places, and what takes it out. The table only gets shorter.
const ALLOWED_TESTS: &[(&str, Kind, usize, &str)] = &[
    ("src/cli_hooks.rs",                       Kind::Root,      2, "register usage_of and the far_verb predicate with cli_hooks::register in root tests, then drop both test fallbacks"),
    ("src/cmdblocks/long_tests.rs",            Kind::Window,    1, "move the folded block find_all assertion and terminal setup to search tests, keeping selection and copy checks here"),
    ("src/host.rs",                            Kind::Window,    1, "set host_gui::hooks via host::set in window tests and keep only strict checks in the engine test fallback"),
    ("src/import/keys_tests.rs",               Kind::Window,    2, "move with_the_keymap to keymap tests and expose the import cases and command IDs through testkit"),
    ("src/marks.rs",                           Kind::Window,    1, "move the prompt link_at assertion and shell fixture to links tests, keeping prompt positions here"),
    ("src/plugin_check/shipped_tests.rs",      Kind::Window,    1, "check shipped shader IDs against program in shader_scenes tests using testkit plugin folders, keeping layer checks here"),
];

/// What only a test builds in a module of the engine and a test that is not the engine's still names: the item as a path from the module of the engine, how many
/// places name it, and what takes it out. The table only gets shorter, and it is empty: a test that is not the engine's reaches every such item through `testkit`
/// (`testkit/engine.rs`), so a row is added back only by a name that goes round it.
const ALLOWED_TEST_ITEMS: &[(&str, usize, &str)] = &[];

/// A file of a module, where it stands in the tree of modules, and whether all of it is test text.
#[derive(Clone, Debug)]
pub(crate) struct Placed {
    pub(crate) path: String,
    /// The path of the module from the root, the module that `main.rs` declares first: `["vendors", "sessions"]`.
    pub(crate) module: Vec<String>,
    /// Every line is a test's: the file is a test by its name, or a `#[cfg(test)] mod` declares it, or it stands under a file that is.
    pub(crate) whole_test: bool,
}

/// A path with its `.` and `..` taken out, written with `/`.
fn normal(path: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir => {
                parts.pop();
            }
            std::path::Component::CurDir => {}
            other => parts.push(other.as_os_str().to_string_lossy().to_string()),
        }
    }
    parts.join("/")
}

/// Every file of a module that `main.rs` declares, the tests' too: the first file, the files that its `mod NAME;` lines name, and so on down.
pub(crate) fn placed_files(root: &Path, top: &str, path_attribute: Option<&str>, test_only: bool) -> Vec<Placed> {
    let first = match path_attribute {
        Some(path) => normal(&Path::new("src").join(path)),
        None => {
            let file = format!("src/{top}.rs");
            if root.join(&file).exists() { file } else { format!("src/{top}/mod.rs") }
        }
    };
    let mut found = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut open = vec![(first, vec![top.to_string()], test_only)];
    while let Some((file, module, in_test)) = open.pop() {
        if !seen.insert(file.clone()) {
            continue;
        }
        let Ok(text) = fs::read_to_string(root.join(&file)) else { continue };
        let whole_test = in_test || is_test_file(&file);
        found.push(Placed { path: file.clone(), module: module.clone(), whole_test });
        let (kept, plain) = mask(&text);
        let path = Path::new(&file);
        let folder = path.parent().unwrap_or(Path::new("src"));
        let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
        let children = if stem == "mod" { folder.to_path_buf() } else { folder.join(stem) };
        for declared in declarations(&kept, &plain) {
            let child: PathBuf = match &declared.path {
                Some(path) => folder.join(path),
                None => {
                    let as_file = children.join(format!("{}.rs", declared.name));
                    if root.join(&as_file).exists() { as_file } else { children.join(&declared.name).join("mod.rs") }
                }
            };
            let child = normal(&child);
            if root.join(&child).exists() {
                let mut inside = module.clone();
                inside.push(declared.name.clone());
                open.push((child, inside, whole_test || declared.test_only));
            }
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

/// The modules that `main.rs` declares as files, the ones that only a test builds too, each once.
pub(crate) fn declared_by_main() -> Vec<Declaration> {
    let text = fs::read_to_string(crate::testkit::tree::root().join("src/main.rs")).unwrap_or_default();
    let (kept, plain) = mask(&text);
    let mut seen: BTreeSet<String> = BTreeSet::new();
    declarations(&kept, &plain).into_iter().filter(|declared| seen.insert(declared.name.clone())).collect()
}

/// One leaf of a `use` tree: its words and, where it is renamed (`as NAME`), the name it goes by.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UsePath {
    pub(crate) words: Vec<String>,
    pub(crate) alias: Option<String>,
}

/// The leaves of a `use` tree that begins at `at`, each as its words, appended to `out` with `prefix` before them; the index after the tree.
/// `a::{b, c::d}` is `a::b` and `a::c::d`; a glob is the word `*`.
fn use_tree(text: &[u8], at: usize, prefix: &[String], out: &mut Vec<UsePath>) -> usize {
    let mut at = skip_space(text, at);
    if text.get(at) == Some(&b'{') {
        let end = match_close(text, at);
        let mut inner = at + 1;
        while inner + 1 < end {
            inner = skip_space(text, inner);
            if inner + 1 >= end {
                break;
            }
            let before = inner;
            inner = use_tree(text, inner, prefix, out);
            inner = skip_space(text, inner);
            if text.get(inner) == Some(&b',') {
                inner += 1;
            }
            if inner == before {
                inner += 1;
            }
        }
        return end;
    }
    let mut words = prefix.to_vec();
    loop {
        at = skip_space(text, at);
        if text.get(at) == Some(&b'*') {
            words.push("*".to_string());
            out.push(UsePath { words, alias: None });
            return at + 1;
        }
        let (word, end) = word_at(text, at);
        if word.is_empty() {
            out.push(UsePath { words, alias: None });
            return at;
        }
        words.push(word.to_string());
        at = end;
        let next = skip_space(text, at);
        if text[next..].starts_with(b"::") {
            at = next + 2;
            let after = skip_space(text, at);
            if text.get(after) == Some(&b'{') {
                return use_tree(text, after, &words, out);
            }
            continue;
        }
        if text[next..].starts_with(b"as") && !text.get(next + 2).copied().is_some_and(is_word_byte) {
            let (alias, end) = word_at(text, skip_space(text, next + 2));
            out.push(UsePath { words, alias: Some(alias.to_string()) });
            return end;
        }
        out.push(UsePath { words, alias: None });
        return at;
    }
}

/// Every path in the masked text that begins at the root of the package (`crate::`): where it begins, its words, and whether it is a macro (`crate::name!`).
/// A group is as many paths as it has leaves, all beginning at the same place.
pub(crate) fn root_paths(plain: &str) -> Vec<(usize, Vec<String>, bool)> {
    let bytes = plain.as_bytes();
    let mut out = Vec::new();
    for (start, _) in plain.match_indices("crate::") {
        if start > 0 && is_word_byte(bytes[start - 1]) {
            continue;
        }
        let mut paths = Vec::new();
        let end = use_tree(bytes, start + "crate::".len(), &[], &mut paths);
        let next = skip_space(bytes, end);
        let is_macro = paths.len() == 1 && bytes.get(next) == Some(&b'!') && bytes.get(next + 1) != Some(&b'=');
        for path in paths.into_iter().filter(|path| !path.words.is_empty()) {
            out.push((start, path.words, is_macro));
        }
    }
    out
}

/// The `mod NAME { .. }` blocks of the masked text: the index of the `mod` and the index after the block.
fn inline_blocks(plain: &str) -> Vec<(usize, usize)> {
    let bytes = plain.as_bytes();
    let mut blocks = Vec::new();
    for (start, _) in plain.match_indices("mod") {
        if start > 0 && is_word_byte(bytes[start - 1]) {
            continue;
        }
        let name_at = skip_space(bytes, start + 3);
        if name_at == start + 3 {
            continue;
        }
        let (name, end) = word_at(bytes, name_at);
        let open = skip_space(bytes, end);
        if !name.is_empty() && bytes.get(open) == Some(&b'{') {
            blocks.push((start, match_close(bytes, open)));
        }
    }
    blocks
}

/// `super::super::NAME` in `scan` that comes to the root: as many `super` as the file is deep (`depth`: the words of its module path) plus the `mod x { .. }`
/// blocks that the place stands in. The blocks are read in `whole`, the same text before anything of it was blanked: the head of a block that the program
/// builds is no part of `scan` when only the test items of the file are, and the test inside it still stands one level down. What it names, and where it stands.
pub(crate) fn super_roots(scan: &str, whole: &str, depth: usize) -> Vec<(usize, String)> {
    let bytes = scan.as_bytes();
    let mut found = Vec::new();
    let mut blocks: Option<Vec<(usize, usize)>> = None;
    for (start, _) in scan.match_indices("super::") {
        let before = start.checked_sub(1).map(|at| bytes[at]);
        if before.is_some_and(|byte| is_word_byte(byte) || byte == b':') {
            continue;
        }
        let (mut count, mut at) = (0, start);
        while scan[at..].starts_with("super::") {
            count += 1;
            at += "super::".len();
        }
        let (name, _) = word_at(bytes, at);
        if name.is_empty() {
            continue;
        }
        let blocks = blocks.get_or_insert_with(|| inline_blocks(whole));
        let inside = blocks.iter().filter(|&&(from, to)| from < start && start < to).count();
        if count == depth + inside {
            found.push((start, name.to_string()));
        }
    }
    found
}

/// What the test text of one file of the engine says that it may not: `whole_test` says every line of the file is a test's, `depth` is the length of its module
/// path. Macros that are exported to the root, the engine's own modules and `testkit` are fine; the rest is a module of the window (`Kind::Window`), a module that
/// only tests are built with (`Kind::RootTest`, the names in `test_modules`) or an item that the root holds (`Kind::Root`).
pub(crate) fn test_findings_of(file: &str, text: &str, whole_test: bool, depth: usize, core: &[&str], window: &[&str], test_modules: &[&str]) -> Vec<Finding> {
    let (kept, whole) = mask(text);
    let plain = if whole_test { whole.clone() } else { only_test_items(&kept, &whole).1 };
    let mut places: Vec<(usize, String, bool)> = root_paths(&plain).into_iter().map(|(at, path, is_macro)| {
        let name = if window_submodule(&path) { "browser::native".to_string() } else { path[0].clone() };
        (at, name, is_macro)
    }).collect();
    places.extend(super_roots(&plain, &whole, depth).into_iter().map(|(at, name)| (at, name, false)));
    places.sort_by_key(|place| place.0);
    let lines = line_numbers(&plain, &places.iter().map(|place| place.0).collect::<Vec<_>>());
    let mut seen: BTreeSet<(usize, String)> = BTreeSet::new();
    let mut found = Vec::new();
    for ((index, first, is_macro), line) in places.into_iter().zip(lines) {
        if is_macro || first == "testkit" || core.contains(&first.as_str()) || !seen.insert((line, first.clone())) {
            continue;
        }
        let kind = if first == "browser::native" || window.contains(&first.as_str()) {
            Kind::Window
        } else if test_modules.contains(&first.as_str()) {
            Kind::RootTest
        } else {
            Kind::Root
        };
        found.push(Finding { file: file.to_string(), line, kind, text: line_text(&plain, index) });
    }
    found
}

/// What an item at the top of a module is and what it is called: its keyword (`fn`, `struct`, `mod`, `use` ...) and the names it gives, which for a `use` are its leaves.
pub(crate) fn names_of_item(item: &str) -> (String, Vec<String>) {
    let bytes = item.as_bytes();
    let mut at = skip_space(bytes, 0);
    loop {
        let (word, end) = word_at(bytes, at);
        let next = skip_space(bytes, end);
        let named = |name: &str| (word.to_string(), if name.is_empty() { Vec::new() } else { vec![name.to_string()] });
        match word {
            "pub" => {
                at = if bytes.get(next) == Some(&b'(') { skip_space(bytes, match_close(bytes, next)) } else { next };
            }
            "unsafe" | "async" | "extern" | "default" => at = next,
            "const" if matches!(word_at(bytes, next).0, "fn" | "unsafe" | "async" | "extern") => at = next,
            "fn" | "struct" | "enum" | "const" | "static" | "type" | "trait" | "union" | "mod" => {
                let name_at = if word == "static" && word_at(bytes, next).0 == "mut" { skip_space(bytes, word_at(bytes, next).1) } else { next };
                return named(word_at(bytes, name_at).0);
            }
            "macro_rules" => {
                let name_at = skip_space(bytes, end + usize::from(bytes.get(end) == Some(&b'!')));
                return named(word_at(bytes, name_at).0);
            }
            "use" => {
                let mut paths = Vec::new();
                use_tree(bytes, next, &[], &mut paths);
                let leaves = paths.into_iter().filter_map(|path| path.alias.or_else(|| path.words.last().cloned())).filter(|name| name != "*" && name != "self").collect();
                return (word.to_string(), leaves);
            }
            _ => return (String::new(), Vec::new()),
        }
    }
}

/// What only a test builds in the modules of the engine.
#[derive(Debug, Default)]
pub(crate) struct OnlyTests {
    /// Modules, as the path from the root: `["vendors", "real_screens_tests"]`.
    pub(crate) modules: BTreeSet<Vec<String>>,
    /// The items at the top of a module's file, by the module: `["wire"]` has `pane_info_for_test`.
    pub(crate) items: BTreeMap<Vec<String>, BTreeSet<String>>,
}

/// Reads one file of the engine for what only a test builds in it, and adds it to `only`.
pub(crate) fn only_tests_in(placed: &Placed, text: &str, only: &mut OnlyTests) {
    if placed.whole_test {
        only.modules.insert(placed.module.clone());
        return;
    }
    let (_, plain) = mask(text);
    let bytes = plain.as_bytes();
    let (mut opened, mut closed, mut seen) = (0i64, 0i64, 0);
    for (from, to, body) in test_item_spans(&plain) {
        opened += bytes[seen..from].iter().filter(|&&b| b == b'{').count() as i64;
        closed += bytes[seen..from].iter().filter(|&&b| b == b'}').count() as i64;
        seen = from;
        if opened != closed {
            continue;
        }
        let (keyword, names) = names_of_item(&plain[body..to]);
        for name in names {
            if keyword == "mod" {
                let mut inside = placed.module.clone();
                inside.push(name);
                only.modules.insert(inside);
            } else {
                only.items.entry(placed.module.clone()).or_default().insert(name);
            }
        }
    }
}

/// What only a test builds in the modules of the engine, read from the tree.
pub(crate) fn only_tests_of_the_engine(root: &Path, core: &[&str]) -> OnlyTests {
    let mut only = OnlyTests::default();
    for module in core {
        for placed in placed_files(root, module, None, false) {
            if window_submodule(&placed.module) {
                continue;
            }
            if let Ok(text) = fs::read_to_string(root.join(&placed.path)) {
                only_tests_in(&placed, &text, &mut only);
            }
        }
    }
    only
}

/// The longest start of `path` (the words after `crate::`) that is something only a test builds in the engine, or none.
pub(crate) fn test_only_start(path: &[String], only: &OnlyTests) -> Option<Vec<String>> {
    for end in 1..=path.len() {
        let start = &path[..end];
        if only.modules.contains(start) || only.items.get(&path[..end - 1]).is_some_and(|names| names.contains(&path[end - 1])) {
            return Some(start.to_vec());
        }
    }
    None
}

/// One place of a file that is not the engine's where it names something that only a test builds in the engine.
#[derive(Clone, Debug)]
pub(crate) struct ItemFinding {
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) item: String,
}

/// The names that the `use` lines of one file give, each with the path from the root of the package that it stands for (`use crate::vendors::claude;` gives
/// `claude` the path `vendors::claude`), and the places where the file takes the names of a whole module (`use super::*`, `use crate::a::*`).
#[derive(Clone, Debug, Default)]
pub(crate) struct UseNames {
    pub(crate) named: BTreeMap<String, Vec<String>>,
    /// Modules whose names the file takes whole, as paths from the root.
    pub(crate) globs: Vec<Vec<String>>,
    /// `use super::NAME`: the name and the module above, whose own name for it is what this one stands for.
    pub(crate) above: Vec<(String, Vec<String>)>,
}

/// Reads the `use` lines of the masked text of the file that is the module `module`.
pub(crate) fn use_names_of(plain: &str, module: &[String]) -> UseNames {
    let bytes = plain.as_bytes();
    let mut found = UseNames::default();
    for (start, _) in plain.match_indices("use") {
        let after = start + "use".len();
        if (start > 0 && is_word_byte(bytes[start - 1])) || !bytes.get(after).is_some_and(|byte| byte.is_ascii_whitespace()) {
            continue;
        }
        let mut paths = Vec::new();
        use_tree(bytes, after, &[], &mut paths);
        for path in paths {
            let rooted: Vec<String> = match path.words.first().map(String::as_str) {
                Some("crate") => path.words[1..].to_vec(),
                Some("super") => {
                    let up = path.words.iter().take_while(|word| word.as_str() == "super").count();
                    let base = module[..module.len().saturating_sub(up)].to_vec();
                    match &path.words[up..] {
                        [star] if star == "*" => found.globs.push(base),
                        [name] => found.above.push((path.alias.clone().unwrap_or_else(|| name.clone()), base)),
                        _ => {}
                    }
                    continue;
                }
                _ => continue,
            };
            match rooted.last().map(String::as_str) {
                Some("*") => found.globs.push(rooted[..rooted.len() - 1].to_vec()),
                Some("self") => {
                    let module_path = rooted[..rooted.len() - 1].to_vec();
                    if let Some(name) = path.alias.clone().or_else(|| module_path.last().cloned()) {
                        found.named.insert(name, module_path);
                    }
                }
                Some(last) => {
                    found.named.insert(path.alias.clone().unwrap_or_else(|| last.to_string()), rooted);
                }
                None => {}
            }
        }
    }
    found
}

/// The names that a module can say without a path: its own `use` lines, what its globs take from the modules they name, and the names it takes from the module above.
pub(crate) fn names_visible(module: &[String], uses: &BTreeMap<Vec<String>, UseNames>, depth: usize) -> BTreeMap<String, Vec<String>> {
    let mut names = BTreeMap::new();
    let Some(own) = uses.get(module) else { return names };
    if depth < 4 {
        for glob in own.globs.iter().filter(|glob| glob.as_slice() != module) {
            names.extend(names_visible(glob, uses, depth + 1));
        }
        for (name, above) in &own.above {
            if let Some(path) = names_visible(above, uses, depth + 1).remove(name) {
                names.insert(name.clone(), path);
            }
        }
    }
    names.extend(own.named.clone());
    names
}

/// Every path in the masked text that begins with a name that a `use` gave: where it begins and ends, and its words with that name changed for the path it stands for.
pub(crate) fn named_paths(plain: &str, names: &BTreeMap<String, Vec<String>>) -> Vec<(usize, usize, Vec<String>)> {
    let bytes = plain.as_bytes();
    let (mut found, mut at) = (Vec::new(), 0);
    while at < bytes.len() {
        let before = at.checked_sub(1).map(|index| bytes[index]);
        if !(bytes[at].is_ascii_alphabetic() || bytes[at] == b'_') || before.is_some_and(|byte| is_word_byte(byte) || matches!(byte, b':' | b'.' | b'\'')) {
            at += 1;
            continue;
        }
        let start = at;
        let mut words: Vec<String> = Vec::new();
        loop {
            let (word, end) = word_at(bytes, at);
            words.push(word.to_string());
            at = end;
            if bytes[at..].starts_with(b"::") && bytes.get(at + 2).is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_') {
                at += 2;
            } else {
                break;
            }
        }
        if words.len() > 1
            && let Some(path) = names.get(&words[0])
        {
            found.push((start, at, path.iter().chain(&words[1..]).cloned().collect()));
        }
    }
    found
}

/// What the test text of one file that is not the engine's says of what only a test builds in the engine: by a path from the root, and by a name that the file's `use`
/// lines gave (`names`: `use crate::vendors;` and then `vendors::all()`).
pub(crate) fn item_findings_of(file: &str, text: &str, whole_test: bool, core: &[&str], only: &OnlyTests, names: &BTreeMap<String, Vec<String>>) -> Vec<ItemFinding> {
    let (kept, plain) = mask(text);
    let plain = if whole_test { plain } else { only_test_items(&kept, &plain).1 };
    let mut places: Vec<(usize, String)> = Vec::new();
    let from_the_root = root_paths(&plain).into_iter().map(|(index, path, _)| (index, path));
    for (index, path) in from_the_root.chain(named_paths(&plain, names).into_iter().map(|(index, _, path)| (index, path))) {
        if core.contains(&path[0].as_str())
            && let Some(start) = test_only_start(&path, only)
        {
            places.push((index, start.join("::")));
        }
    }
    places.sort();
    let lines = line_numbers(&plain, &places.iter().map(|place| place.0).collect::<Vec<_>>());
    let mut seen: BTreeSet<(usize, String)> = BTreeSet::new();
    let mut found = Vec::new();
    for ((_, item), line) in places.into_iter().zip(lines) {
        if seen.insert((line, item.clone())) {
            found.push(ItemFinding { file: file.to_string(), line, item });
        }
    }
    found
}

/// Everything the tests of the engine say that they may not: every file of every module of the engine.
pub(crate) fn test_findings() -> Vec<Finding> {
    let root = crate::testkit::tree::root();
    let main = declared_by_main();
    let test_modules: Vec<&str> = main.iter().filter(|declared| declared.test_only && !WINDOW.contains(&declared.name.as_str())).map(|declared| declared.name.as_str()).collect();
    let mut found = Vec::new();
    for module in CORE {
        for placed in placed_files(root, module, None, false) {
            if window_submodule(&placed.module) {
                continue;
            }
            if let Ok(text) = fs::read_to_string(root.join(&placed.path)) {
                found.extend(test_findings_of(&placed.path, &text, placed.whole_test, placed.module.len(), CORE, WINDOW, &test_modules));
            }
        }
    }
    found
}

/// Everything that a test which is not the engine's says of what only a test builds in the engine: every file of every other module of `main.rs`, `testkit` apart.
pub(crate) fn item_findings() -> Vec<ItemFinding> {
    let root = crate::testkit::tree::root();
    let only = only_tests_of_the_engine(root, CORE);
    // The names that each file of the package can say without a path, which a file takes from its own `use` lines and from the modules above it.
    let mut uses: BTreeMap<Vec<String>, UseNames> = BTreeMap::new();
    let mut files = Vec::new();
    for declared in declared_by_main() {
        for placed in placed_files(root, &declared.name, declared.path.as_deref(), declared.test_only) {
            if let Ok(text) = fs::read_to_string(root.join(&placed.path)) {
                uses.insert(placed.module.clone(), use_names_of(&mask(&text).1, &placed.module));
                if (!CORE.contains(&declared.name.as_str()) || window_submodule(&placed.module)) && declared.name != "testkit" {
                    files.push((placed, text));
                }
            }
        }
    }
    let mut found = Vec::new();
    for (placed, text) in files {
        found.extend(item_findings_of(&placed.path, &text, placed.whole_test, CORE, &only, &names_visible(&placed.module, &uses, 0)));
    }
    found
}

#[test]
fn the_tests_of_the_engine_name_nothing_of_the_window_or_the_root_that_the_table_does_not_say() {
    let mut counted: BTreeMap<(String, Kind), Vec<(usize, String)>> = BTreeMap::new();
    for finding in test_findings() {
        counted.entry((finding.file, finding.kind)).or_default().push((finding.line, finding.text));
    }
    let mut problems = Vec::new();
    let mut new_rows = Vec::new();
    for ((file, kind), found) in &counted {
        let allowed = ALLOWED_TESTS.iter().find(|row| row.0 == file.as_str() && row.1 == *kind).map_or(0, |row| row.2);
        if found.len() > allowed {
            let says: Vec<String> = found.iter().map(|(line, text)| format!("    {line}: {text}")).collect();
            problems.push(format!("{file}: {kind:?} {} times in its tests, the table allows {allowed}: a test of the engine may not say this\n{}", found.len(), says.join("\n")));
        }
        if found.len() != allowed {
            new_rows.push(row(file, *kind, found.len()));
        }
    }
    for (file, kind, count, why) in ALLOWED_TESTS {
        let found = counted.get(&(file.to_string(), *kind)).map_or(0, Vec::len);
        if found < *count {
            problems.push(format!("{file}: {kind:?} the table says {count} ({why}) and the file says {found}: lower the row, or take it out"));
        }
        if why.is_empty() {
            problems.push(format!("{file}: {kind:?} has no reason in the table"));
        }
    }
    assert!(problems.is_empty(), "{}\n\nThe rows as the files stand now:\n{}", problems.join("\n"), new_rows.join("\n"));
}

#[test]
fn the_table_of_the_tests_names_only_files_of_the_engine_and_has_no_row_twice() {
    let root = crate::testkit::tree::root();
    let mut seen: Vec<(&str, Kind)> = Vec::new();
    for (file, kind, count, _) in ALLOWED_TESTS {
        assert!(root.join(file).exists(), "{file} is in the table and not in the tree");
        assert!(!seen.contains(&(*file, *kind)), "{file} has two rows of {kind:?}: one row, with the sum");
        assert!(*count > 0, "{file}: a row of {kind:?} that says 0 is a row to take out");
        seen.push((file, *kind));
    }
}

#[test]
fn the_tests_that_are_not_the_engines_name_nothing_that_only_a_test_builds_in_the_engine_that_the_table_does_not_say() {
    let mut counted: BTreeMap<String, Vec<(String, usize)>> = BTreeMap::new();
    for finding in item_findings() {
        counted.entry(finding.item).or_default().push((finding.file, finding.line));
    }
    let mut problems = Vec::new();
    let mut new_rows = Vec::new();
    for (item, found) in &counted {
        let allowed = ALLOWED_TEST_ITEMS.iter().find(|row| row.0 == item.as_str()).map_or(0, |row| row.1);
        if found.len() > allowed {
            let says: Vec<String> = found.iter().take(6).map(|(file, line)| format!("    {file}:{line}")).collect();
            problems.push(format!("crate::{item} is named {} times by tests that are not the engine's, the table allows {allowed}: reach it through testkit\n{}", found.len(), says.join("\n")));
        }
        if found.len() != allowed {
            new_rows.push(format!("    (\"{item}\", {}, \"\"),", found.len()));
        }
    }
    for (item, count, why) in ALLOWED_TEST_ITEMS {
        let found = counted.get(*item).map_or(0, Vec::len);
        if found < *count {
            problems.push(format!("crate::{item}: the table says {count} ({why}) and the files say {found}: lower the row, or take it out"));
        }
        if why.is_empty() {
            problems.push(format!("crate::{item} has no reason in the table"));
        }
    }
    assert!(problems.is_empty(), "{}\n\nThe rows as the files stand now:\n{}", problems.join("\n"), new_rows.join("\n"));
}

#[test]
fn the_table_of_the_items_has_each_item_once_and_no_row_that_says_nought() {
    let mut seen: Vec<&str> = Vec::new();
    for (item, count, _) in ALLOWED_TEST_ITEMS {
        assert!(!seen.contains(item), "crate::{item} has two rows: one row, with the sum");
        assert!(*count > 0, "crate::{item}: a row that says 0 is a row to take out");
        seen.push(item);
    }
}
