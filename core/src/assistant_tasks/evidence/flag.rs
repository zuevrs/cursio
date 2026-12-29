//! What looks wrong in a diff, as warnings.
//!
//! Several changes are looked for, and only in what the diff itself says: a path that is outside the folders that were agreed, and a test that the change turns off (a mark that skips or ignores it, a file of
//! tests that is deleted, fewer tests declared than there were, a step of a workflow that ran the checks and is taken out). Each is a signal and not a proof: a test may be turned off for a good reason,
//! and a file may be outside the folders for one. So each is a warning, with the line of the diff that it was read from, and none of them is ever more than that. Where no folders were agreed there is
//! no scope to go beyond, and none is guessed.

use super::link::Link;
use super::*;
use crate::gitops::Kind;
use std::collections::BTreeMap;
use std::path::{Component, Path};

/// The most flags that one result keeps, and the most characters of a line that is quoted in one.
pub const MOST_FLAGS: usize = 50;
pub const MOST_EXCERPT: usize = 120;

/// How sure a flag is. It is never more than a warning: what is read from a diff is a sign, and a person decides what it means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Warning,
}

/// What was found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "signal", rename_all = "snake_case")]
pub enum Signal {
    /// A file that is not inside any of the folders that were agreed (for a rename, either of its names).
    OutsideFolders,
    /// An edit to the project definition or its dependencies.
    ManifestChanged,
    /// A line that was put in turns a test off, by the mark that it has.
    TestTurnedOff { marker: String },
    /// A file of tests was deleted.
    TestFileDeleted,
    /// A file declares fewer tests than it did, and so do the files of the change all together.
    FewerTests { removed: usize, added: usize },
    /// A file of workflows has fewer steps that run checks or tests than it had.
    CheckStepRemoved { removed: usize, added: usize },
}

/// One warning, and where in the diff it was read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flag {
    pub level: Level,
    pub signal: Signal,
    pub path: String,
    /// The line that was put in, for a mark that turns a test off: taken through the privacy rules of a report and cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<String>,
    pub link: Link,
}

impl Flag {
    fn at(signal: Signal, path: &str, line: Option<u32>, excerpt: Option<String>) -> Flag {
        Flag { level: Level::Warning, signal, path: path.to_string(), excerpt, link: Link::Diff { path: path.to_string(), line } }
    }

    fn line(&self) -> u32 {
        match &self.link {
            Link::Diff { line, .. } => line.unwrap_or(0),
            _ => 0,
        }
    }

    fn rank(&self) -> u8 {
        match self.signal {
            Signal::OutsideFolders => 0,
            Signal::TestFileDeleted => 1,
            Signal::TestTurnedOff { .. } => 2,
            Signal::FewerTests { .. } => 3,
            Signal::CheckStepRemoved { .. } => 4,
            Signal::ManifestChanged => 5,
        }
    }
}

/// The folders that were agreed for a task, from the root of its Worktree, with `/` between the names. Nothing is agreed unless it was said: a task that works in the whole Worktree has agreed to no
/// folder, and a change cannot go beyond what was not limited.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agreed {
    folders: Vec<String>,
}

impl Agreed {
    /// The folder that the task was set to work in, when it is one below the root of the Worktree (the project's own folder, in a repository that holds more than that); none where it works in the root.
    pub fn of(place: &Place) -> Option<Agreed> {
        let inside = Path::new(&place.cwd).strip_prefix(&place.path).ok()?;
        let mut parts = Vec::new();
        for part in inside.components() {
            match part {
                Component::Normal(name) => parts.push(name.to_str()?.to_string()),
                _ => return None,
            }
        }
        (!parts.is_empty()).then(|| Agreed { folders: vec![parts.join("/")] })
    }

    /// Folders that were agreed in so many words. One that is the root, goes out of it, is written from the root of a disk or is empty makes none of them count: a scope that cannot be read is no scope.
    #[cfg(any(test, test_support))]
    pub fn named(folders: &[&str]) -> Option<Agreed> {
        let mut kept = Vec::new();
        for folder in folders {
            let folder = folder.trim().replace('\\', "/");
            let folder = folder.trim_start_matches("./").trim_end_matches('/');
            let odd = folder.is_empty() || folder == "." || folder.starts_with('/') || folder.contains(':') || folder.split('/').any(|part| part.is_empty() || part == "." || part == "..");
            if odd {
                return None;
            }
            kept.push(folder.to_string());
        }
        (!kept.is_empty()).then_some(Agreed { folders: kept })
    }

    /// Whether `path` (from the root of the Worktree, with `/`) is one of the folders or inside one.
    pub fn holds(&self, path: &str) -> bool {
        if !super::changes::within(path) || path.contains(['\\', ':']) || path.chars().any(char::is_control) {
            return false;
        }
        self.folders.iter().any(|folder| path == folder || path.strip_prefix(folder.as_str()).is_some_and(|rest| rest.starts_with('/')))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Rust,
    Script,
    Python,
    Go,
    Jvm,
    CSharp,
    Ruby,
    Swift,
    Php,
    Dart,
    Cpp,
}

fn family_of(path: &str) -> Option<Family> {
    let (_, extension) = path.rsplit_once('.')?;
    Some(match extension.to_ascii_lowercase().as_str() {
        "rs" => Family::Rust,
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "cts" => Family::Script,
        "py" => Family::Python,
        "go" => Family::Go,
        "java" | "kt" | "kts" | "scala" | "groovy" => Family::Jvm,
        "cs" => Family::CSharp,
        "rb" => Family::Ruby,
        "swift" => Family::Swift,
        "php" => Family::Php,
        "dart" => Family::Dart,
        "c" | "cc" | "cpp" | "cxx" | "h" | "hh" | "hpp" => Family::Cpp,
        _ => return None,
    })
}

fn is_identifier(one: char) -> bool {
    one.is_alphanumeric() || one == '_' || one == '$'
}

mod syntax;
use syntax::{code, generated, has_mark, manifest};

fn is_comment(family: Family, line: &str) -> bool {
    match family {
        Family::Python | Family::Ruby => line.starts_with('#'),
        _ => line.starts_with("//") || line.starts_with("/*") || line.starts_with('*'),
    }
}

/// In a one-line cfg_attr, only an attribute after the condition can disable a test.
/// Commas in a condition, a nested attribute or a quoted reason are not separators here.
fn conditional_ignore(attribute: &str) -> bool {
    let Some(body) = attribute.strip_prefix("cfg_attr").and_then(|rest| rest.trim_start().strip_prefix('(')) else { return false };
    let mut depth = 0usize;
    let (mut quoted, mut escaped) = (false, false);
    for (at, ch) in body.char_indices() {
        if quoted {
            if ch == '"' && !escaped {
                quoted = false;
            }
            escaped = ch == '\\' && !escaped;
            continue;
        }
        match ch {
            '"' => quoted = true,
            '(' => depth += 1,
            ')' if depth == 0 => break,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                if let Some(after) = body[at + 1..].trim_start().strip_prefix("ignore")
                    && after.trim_start().starts_with(['=', ',', ')'])
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Visit consecutive Rust attributes. A bracket in a quoted example does not end an attribute.
fn rust_attribute<T>(mut line: &str, inspect: impl Fn(&str) -> Option<T>) -> Option<T> {
    while let Some(body) = line.trim_start().strip_prefix('#').and_then(|rest| rest.trim_start().strip_prefix('[')) {
        let attr = body.trim_start();
        if let Some(value) = inspect(attr) {
            return Some(value);
        }
        let mut depth = 1usize;
        let (mut quoted, mut escaped) = (false, false);
        let end = attr.char_indices().find(|&(_, ch)| {
            if quoted {
                quoted = ch != '"' || escaped;
                escaped = ch == '\\' && !escaped;
            } else {
                match ch {
                    '"' => quoted = true,
                    '[' => depth += 1,
                    ']' => depth -= 1,
                    _ => {}
                }
            }
            depth == 0
        })?;
        line = &attr[end.0 + 1..];
    }
    None
}

fn rust_ignore(line: &str) -> Option<&'static str> {
    rust_attribute(line, |attr| {
        if attr.strip_prefix("ignore").is_some_and(|tail| tail.trim_start().starts_with([']', '='])) {
            return Some("#[ignore");
        }
        conditional_ignore(attr).then_some("ignore")
    })
}

/// A test can follow a platform guard on the same line. A helper named test_support is not a test.
fn rust_test(line: &str) -> bool {
    rust_attribute(line, |attr| {
        let (name, _) = attr.split_once(['(', ']'])?;
        let mut path = name.rsplit("::").map(str::trim);
        let test = matches!(path.next()?, "test" | "rstest" | "test_case" | "test_matrix");
        (test && path.all(|part| part.chars().all(is_identifier))).then_some(())
    }).is_some()
}

/// The mark that a line puts in that turns a test off, if it has one: a line of a comment has none.
fn turned_off(family: Family, text: &str) -> Option<&'static str> {
    let line = text.trim();
    if line.is_empty() || is_comment(family, line) {
        return None;
    }
    let marks: &[&'static str] = match family {
        Family::Rust => return rust_ignore(line),
        Family::Script => &[
            "it.todo(", "test.todo(", "it.skipIf(", "test.skipIf(", "it.fails(", "test.fails(", "it.skip(", "test.skip(", "describe.skip(", "context.skip(", "it.skip.each", "test.skip.each", "describe.skip.each", "xit(", "xtest(", "xdescribe(", "it.only(", "test.only(", "describe.only(", "fit(", "fdescribe(",
        ],
        Family::Python => &["pytest.mark.skip", "pytest.mark.skipif", "pytest.mark.xfail", "unittest.skip", "unittest.skipIf(", "unittest.skipUnless(", "unittest.expectedFailure", "pytest.skip(", ".skipTest(", "@skip(", "@skipIf(", "@skipUnless("],
        Family::Go => &["t.Skip(", "t.Skipf(", "t.SkipNow(", "b.Skip(", "b.Skipf("],
        Family::Jvm => &["@Ignore", "@Disabled", "@org.junit.Ignore", "@org.junit.jupiter.api.Disabled"],
        Family::CSharp => &["[Ignore", "(Skip=", ", Skip=", ",Skip="],
        Family::Ruby => &[],
        Family::Swift => &["XCTSkip(", ".disabled("],
        Family::Php => &["markTestSkipped(", "markTestIncomplete("],
        Family::Dart => &["skip:true"],
        Family::Cpp => &["GTEST_SKIP(", "DISABLED_"],
    };
    if family == Family::Python {
        let condition = line.split_once('(').map(|(_, args)| args.split([',', ')']).next().unwrap_or("").trim());
        if (line.starts_with("@pytest.mark.skipif(") || line.starts_with("@unittest.skipIf(") || line.starts_with("@skipIf("))
            && matches!(condition, Some("False" | "0" | "None"))
            || (line.starts_with("@unittest.skipUnless(") || line.starts_with("@skipUnless(")) && condition == Some("True")
        {
            return None;
        }
    }
    if family == Family::Cpp && !declares(family, line) {
        return has_mark(line, "GTEST_SKIP(").then_some("GTEST_SKIP(");
    }
    if let Some(mark) = marks.iter().copied().find(|mark| has_mark(line, mark)) {
        return Some(mark);
    }
    if family == Family::Ruby {
        return ["skip", "pending", "xit", "xdescribe", "xcontext", "xspecify"].into_iter().find(|word| {
            line.strip_prefix(word).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '(']))
        });
    }
    None
}

/// Whether a line declares a test.
fn declares(family: Family, text: &str) -> bool {
    let line = text.trim();
    let starts = |marks: &[&str]| marks.iter().any(|mark| line.starts_with(mark));
    match family {
        Family::Rust => rust_test(line),
        Family::Script => starts(&["it(", "test(", "it.each(", "test.each(", "it.skip(", "test.skip(", "it.only(", "test.only(", "xit(", "xtest(", "fit("]),
        Family::Python => line.strip_prefix("async ").unwrap_or(line).strip_prefix("def test").is_some_and(|tail| tail.contains('(')),
        Family::Go => line.strip_prefix("func Test").is_some_and(|tail| tail.starts_with('(') || tail.starts_with(|ch: char| !ch.is_lowercase() && is_identifier(ch))),
        Family::Jvm => ["@Test", "@ParameterizedTest", "@RepeatedTest", "@org.junit.Test", "@org.junit.jupiter.api.Test"]
            .iter().any(|name| line.strip_prefix(name).is_some_and(|tail| !tail.starts_with(is_identifier))),
        Family::CSharp => starts(&["[Fact", "[Theory", "[Test]", "[Test(", "[TestMethod"]),
        Family::Ruby => starts(&["it ", "it(", "specify "]),
        Family::Swift => starts(&["func test", "@Test"]),
        Family::Php => starts(&["public function test", "function test", "#[Test]"]),
        Family::Dart => starts(&["test(", "testWidgets("]),
        Family::Cpp => starts(&["TEST(", "TEST_F(", "TEST_P(", "TEST_CASE(", "TYPED_TEST("]),
    }
}

/// Whether a path is one that holds tests, by the folders it is in and by how it is named.
pub fn is_test_path(path: &str) -> bool {
    let path = path.replace('\\', "/");
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
    let lowered = name.to_lowercase();
    let stem = lowered.split('.').next().unwrap_or("");
    let named = name.split('.').next().unwrap_or("");
    folders.to_lowercase().split('/').any(|part| matches!(part, "test" | "tests" | "__tests__" | "__test__" | "spec" | "specs" | "e2e"))
        || lowered.starts_with("test_")
        || matches!(stem, "test" | "tests" | "conftest")
        || stem.ends_with("_test")
        || stem.ends_with("_tests")
        || stem.ends_with("_spec")
        || lowered.contains(".test.")
        || lowered.contains(".spec.")
        || named.ends_with("Test")
        || named.ends_with("Tests")
        || named.ends_with("Spec")
}

/// Whether a path is a file of workflows, which a service runs the checks of a project by.
fn is_workflow(path: &str) -> bool {
    let path = path.replace('\\', "/");
    let yaml = path.ends_with(".yml") || path.ends_with(".yaml");
    yaml && (path.starts_with(".github/workflows/") || path == ".gitlab-ci.yml" || path.ends_with("/.gitlab-ci.yml"))
}

/// Whether a line of a workflow runs a check or a test: `run: cargo test`, `- run: npm test`, or a line of a block of commands that is one.
fn runs_a_check(line: &str) -> bool {
    let text = line.trim().trim_start_matches('-').trim();
    let command = text.strip_prefix("run:").unwrap_or(text).trim();
    let command = command.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
        .or_else(|| command.strip_prefix('\'').and_then(|s| s.strip_suffix('\''))).unwrap_or(command);
    !command.is_empty() && !command.starts_with('#') && super::check::is_check(command)
}

fn excerpt(text: &str) -> String {
    super::shown(text.trim(), MOST_EXCERPT)
}

/// What looks wrong in a change, in order of the files and of the lines in them. `agreed` is none where no folders were agreed, and then no path is flagged for being outside them. The list is whole:
/// whoever shows it bounds it (`MOST_FLAGS`) and says how many were left out.
pub fn read(changes: &Changes, patch: &Patch, agreed: Option<&Agreed>) -> Vec<Flag> {
    let lines = link::first_lines(patch);
    let first = |path: &str| lines.get(path).copied();
    let mut found = Vec::new();
    for change in &changes.files {
        if let Some(agreed) = agreed {
            let outside = !agreed.holds(&change.path) || change.was.as_deref().is_some_and(|was| !agreed.holds(was));
            if outside {
                found.push(Flag::at(Signal::OutsideFolders, &change.path, first(&change.path), None));
            }
        }
        if manifest(&change.path) || change.was.as_deref().is_some_and(manifest) {
            found.push(Flag::at(Signal::ManifestChanged, &change.path, first(&change.path), None));
        }
        if change.kind == Kind::Deleted && !generated(&change.path) && family_of(&change.path).is_some() && is_test_path(&change.path) {
            found.push(Flag::at(Signal::TestFileDeleted, &change.path, first(&change.path), None));
        }
    }
    let mut declared: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let files = blocks::split(&patch.text);
    for block in &files {
        let (family, workflow) = (family_of(block.path), is_workflow(block.path));
        if family.is_none() && !workflow {
            continue;
        }
        let seen = blocks::lines(block);
        if workflow {
            let gone = seen.removed.iter().filter(|text| runs_a_check(text)).count();
            let new = seen.added.iter().filter(|(_, text)| runs_a_check(text)).count();
            if gone > new {
                found.push(Flag::at(Signal::CheckStepRemoved { removed: gone, added: new }, block.path, first(block.path), None));
            }
        }
        let Some(family) = family else { continue };
        if generated(block.path) {
            continue;
        }
        // Match unchanged disable directives within this file, including
        // changes of indentation and trailing comments. Keep duplicate counts.
        let mut existing = BTreeMap::new();
        let mut removed = 0;
        for text in &seen.removed {
            let (line, literals) = code(family, text);
            removed += usize::from(declares(family, &line));
            if turned_off(family, &line).is_some() {
                *existing.entry((line, literals)).or_insert(0usize) += 1;
            }
        }
        let mut added = 0;
        for (number, text) in &syntax::joined(family, &seen.added) {
            let (line, literals) = code(family, text);
            added += usize::from(declares(family, &line));
            if let Some(marker) = turned_off(family, &line) {
                if let Some(count) = existing.get_mut(&(line, literals)) && *count > 0 {
                    *count -= 1;
                    continue;
                }
                found.push(Flag::at(Signal::TestTurnedOff { marker: marker.to_string() }, block.path, Some(*number), Some(excerpt(text))));
            }
        }
        if added + removed > 0 {
            declared.insert(block.path, (removed, added));
        }
    }
    let (all_removed, all_added) = declared.values().fold((0, 0), |(removed, added), (r, a)| (removed + r, added + a));
    if all_removed > all_added {
        for (path, (removed, added)) in declared {
            if removed > added {
                found.push(Flag::at(Signal::FewerTests { removed, added }, path, first(path), None));
            }
        }
    }
    found.sort_by(|one, other| one.path.cmp(&other.path).then_with(|| one.line().cmp(&other.line())).then_with(|| one.rank().cmp(&other.rank())));
    found
}
