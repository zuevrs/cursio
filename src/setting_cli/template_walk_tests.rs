//! The template of the file and the reader of it, walked both ways. A key that the template shows and no reader reads is a line that promises a setting and does nothing (a letter that
//! slipped in the template, or a key that was taken out of the reader and left in the text). A key that the reader reads and that neither the template nor the reference tells is a
//! setting that nobody finds.

use super::*;
use serde::Deserialize as _;

/// The words of `[prompts]` are read one by one on purpose (`PromptsConfig`): a word that is not one is a line for `cursio doctor`, and no refusal, so the reader cannot be asked where
/// the key stands and `cursio setting` does not know them.
const READ_ONE_BY_ONE: [&str; 2] = ["prompts.git_commit", "prompts.git_review"];

/// The keys that a page of Settings writes and that neither the template nor a row of the reference has a line of its own for: the field of the reader says so (`agent_start`, which the
/// page of one agent writes as `[agent_start.claude]`).
const WRITTEN_BY_A_PAGE: [&str; 1] = ["agent_start"];

fn id_of(line: &Candidate) -> String {
    if line.hint.is_empty() { line.key.to_string() } else { format!("{}.{}", line.hint, line.key) }
}

#[test]
fn every_key_the_template_shows_is_read_by_the_reader_somewhere() {
    let lost: Vec<String> = candidates().iter().filter(|line| home(line).is_none()).map(id_of).filter(|id| !READ_ONE_BY_ONE.contains(&id.as_str())).collect();
    assert!(lost.is_empty(), "the template shows keys that no reader reads, a slip in a name or a key that was taken out of the reader:\n{}", lost.join("\n"));
}

#[test]
fn the_keys_the_reader_takes_one_by_one_are_read_and_are_the_only_ones_no_refusal_tells_of() {
    for id in READ_ONE_BY_ONE {
        let (table, key) = id.split_once('.').unwrap();
        assert!(
            candidates().iter().any(|line| line.hint == table && line.key == key && home(line).is_none()),
            "{id} is a key of the template that the reader answers for by refusing, or is not in the template: it is no exception to the walk"
        );
        let text = format!("[{table}]\n{key} = \"words that are the key's\"\n");
        let read = Config::parse(&text).unwrap();
        assert_eq!(read.prompts.get(key), Some("words that are the key's"), "{id} is no key of the reader");
    }
}

/// The names of the fields that a struct is read from, as `serde` says them to a deserializer that asks for the struct and wants no more.
struct FieldNames(std::cell::RefCell<Vec<&'static str>>);

impl<'de> serde::Deserializer<'de> for &FieldNames {
    type Error = serde::de::value::Error;

    fn deserialize_struct<V: serde::de::Visitor<'de>>(self, _name: &'static str, fields: &'static [&'static str], _visitor: V) -> Result<V::Value, Self::Error> {
        self.0.borrow_mut().extend_from_slice(fields);
        Err(serde::de::Error::custom("only the names were asked"))
    }

    fn deserialize_any<V: serde::de::Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Self::Error> {
        Err(serde::de::Error::custom("only a struct was asked"))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option unit unit_struct newtype_struct seq tuple tuple_struct map enum identifier ignored_any
    }
}

/// Whether the template has a line for the key at the top of the file or the table of that name: `# key = value`, `# [table]`, `# [table.name]` or `# [[table]]`.
fn template_shows(name: &str) -> bool {
    config::TEMPLATE.lines().any(|line| {
        let bare = line.trim_end().strip_prefix("# ").unwrap_or(line.trim_end());
        bare.starts_with(&format!("{name} = ")) || bare == format!("[{name}]") || bare == format!("[[{name}]]") || bare.starts_with(&format!("[{name}."))
    })
}

/// Whether the reference has a row of its tables for the key or the table of that name.
fn reference_shows(name: &str) -> bool {
    let rows = [format!("| `{name}` |"), format!("| `[{name}]` |"), format!("| `[[{name}]]` |")];
    crate::testkit::tree::read("docs/REFERENCE.md").lines().any(|line| rows.iter().any(|row| line.starts_with(row.as_str())))
}

fn keys_at_the_top() -> Vec<&'static str> {
    let names = FieldNames(Default::default());
    assert!(Config::deserialize(&names).is_err(), "the recorder stops the reading of the struct, so nothing is read");
    let names = names.0.into_inner();
    assert!(names.len() > 150, "the reader has more than a hundred and fifty keys at the top, and {} were found", names.len());
    names
}

#[test]
fn every_key_at_the_top_of_the_file_that_the_reader_takes_is_told_by_the_template_or_the_reference() {
    let hidden: Vec<&str> = keys_at_the_top().into_iter().filter(|name| !template_shows(name) && !reference_shows(name) && !WRITTEN_BY_A_PAGE.contains(name)).collect();
    assert!(hidden.is_empty(), "keys that the reader takes and that neither a line of the template nor a row of the reference tells:\n{}", hidden.join("\n"));
}

#[test]
fn the_keys_that_only_a_page_writes_are_told_by_neither_and_are_keys_of_the_reader() {
    let names = keys_at_the_top();
    for name in WRITTEN_BY_A_PAGE {
        assert!(names.contains(&name), "{name} is no key of the reader");
        assert!(!template_shows(name) && !reference_shows(name), "{name} is told by the template or the reference now: it is no exception to the walk");
    }
}
