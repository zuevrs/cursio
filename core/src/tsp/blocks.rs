//! The four kinds that a plugin's screen needs besides the ones a pane's program has had so far: `button`, `table`, `select` and
//! `switch`. What a node of these kinds says is read here, with its limits, into a plain value: the window draws from that value, and
//! a test can ask what is taken and what is cut. A pane's program may use these kinds too (they are in the hello's list).
//!
//! - `button`: `label`, `tone` (`accent` is the one fill of the place, any other is quiet), `disabled`, and `actions.click`, which is what
//!   the program is told when it is pressed.
//! - `table`: `cols` (each a label, or `{ label, align: start|center|end, width }`) and rows, either as the prop `rows` (a list of lists of
//!   texts) or as children (a `row` node for each row, with a node for each cell: a badge, a button), the prop rows first. omp's own
//!   table is read as well: its columns are `{ id, head, align, ... }` (the head is text or styled runs) and its rows `{ id, cells }`, the
//!   cells keyed by the id of their column (a column that a row says nothing for is an empty cell). More than `TABLE_ROWS` rows are
//!   cut, and the table says how many are left out.
//! - `select`: `value` and `choices` (each a text, or `{ id, label }`). With at most `SEGMENTED_MOST` choices it is the segmented
//!   control, and with more a menu; more than `SELECT_CHOICES` are cut and the node says so. A choice that is picked is told as a
//!   pointer event whose id is the select's, a `/` and the choice's id (as a tab is), with what `actions.click` says to do.
//! - `switch`: `label` and `value` (on or off), and `actions.click` (`toggle` when it says none), as the pointer event that it is told as.

use super::{Surface, SurfaceNode, plain};
use serde_json::Value;

/// The most rows of a `table` that are drawn, columns, and choices of a `select`; what is more is said to be left out.
pub const TABLE_ROWS: usize = 200;
pub const TABLE_COLS: usize = 24;
pub const SELECT_CHOICES: usize = 100;
/// A `select` with this many choices or fewer is drawn as the segmented control; with more, as a menu.
pub const SEGMENTED_MOST: usize = 4;
/// The most characters of a cell of a table that is told as text.
pub const CELL_CHARS: usize = 400;

/// A `button`, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub label: String,
    /// The one fill of the place: `tone` is `accent` (or `primary`).
    pub primary: bool,
    pub tone: Option<String>,
    pub disabled: bool,
    /// What the program is told when it is pressed (`actions.click`).
    pub act: Option<String>,
}

impl Button {
    pub fn of(node: &SurfaceNode) -> Button {
        let tone = text(node, "tone").map(str::to_string);
        Button {
            label: plain(node.props.get("label").or(node.props.get("text"))),
            primary: matches!(tone.as_deref(), Some("accent" | "primary")),
            tone,
            disabled: flag(node, "disabled"),
            act: act_of(node),
        }
    }
}

/// How a column of a table sets its cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

impl Align {
    fn of(word: Option<&str>) -> Align {
        match word {
            Some("end" | "right") => Align::End,
            Some("center") => Align::Center,
            _ => Align::Start,
        }
    }
}

/// A column of a table: its head, how it sets its cells, and its width when it asks for one (else the columns share what is left).
#[derive(Clone, Debug, PartialEq)]
pub struct Col {
    /// What the cells of a row in omp's shape are keyed by (`cols: [{ id }]`, `rows: [{ cells: { <id>: text } }]`).
    pub id: Option<String>,
    pub label: String,
    pub align: Align,
    pub width: Option<f32>,
}

/// A cell of a table: words, or a node of the document that is drawn in its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    Text(String),
    Node(String),
}

/// A `table`, read: its columns, the rows that are drawn, and how many were left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub cols: Vec<Col>,
    pub rows: Vec<Vec<Cell>>,
    pub cut: usize,
}

impl Table {
    /// What a `table` node says. `rows_of` gives the cells of the children that are rows (a child that is not a `row`, or is hidden, is
    /// not a row of the table), so that this reads what the node holds and the surface is not needed.
    pub fn of(node: &SurfaceNode, child_rows: &dyn Fn(&str) -> Option<Vec<String>>) -> Table {
        let mut cols: Vec<Col> = node
            .props
            .get("cols")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(TABLE_COLS)
            .map(|col| match col {
                Value::Object(spec) => Col {
                    id: spec.get("id").and_then(Value::as_str).map(str::to_string),
                    // A plugin's head is its `label` (or `title`); omp's is `head`, text or styled runs.
                    label: plain(spec.get("label").or(spec.get("title")).or(spec.get("head"))),
                    align: Align::of(spec.get("align").and_then(Value::as_str)),
                    width: spec.get("width").and_then(Value::as_f64).filter(|w| *w > 0.0).map(|w| w.clamp(24.0, 480.0) as f32),
                },
                other => Col { id: None, label: plain(Some(other)), align: Align::Start, width: None },
            })
            .collect();
        let mut rows: Vec<Vec<Cell>> = Vec::new();
        let mut total = 0usize;
        let mut take = |row: Vec<Cell>, rows: &mut Vec<Vec<Cell>>| {
            total += 1;
            if rows.len() < TABLE_ROWS {
                rows.push(row);
            }
        };
        for row in node.props.get("rows").and_then(Value::as_array).into_iter().flatten() {
            let cells: Vec<Cell> = match row {
                Value::Array(cells) => cells.iter().take(TABLE_COLS).map(|cell| Cell::Text(clip_chars(&plain(Some(cell)), CELL_CHARS))).collect(),
                // omp's row: the texts keyed by the id of a column, set in the order of the columns.
                Value::Object(spec) if spec.get("cells").is_some_and(Value::is_object) => {
                    let cells = spec.get("cells").and_then(Value::as_object);
                    cols.iter()
                        .map(|col| {
                            let said = col.id.as_deref().and_then(|id| cells.and_then(|cells| cells.get(id)));
                            Cell::Text(clip_chars(&plain(said), CELL_CHARS))
                        })
                        .collect()
                }
                other => vec![Cell::Text(clip_chars(&plain(Some(other)), CELL_CHARS))],
            };
            take(cells, &mut rows);
        }
        for child in &node.children {
            if let Some(cells) = child_rows(child) {
                take(cells.into_iter().take(TABLE_COLS).map(Cell::Node).collect(), &mut rows);
            }
        }
        // A table with no columns of its own has as many as its longest row, with nothing in their heads.
        if cols.is_empty() {
            let widest = rows.iter().map(Vec::len).max().unwrap_or(0);
            cols = (0..widest).map(|_| Col { id: None, label: String::new(), align: Align::Start, width: None }).collect();
        }
        Table { cols, rows, cut: total.saturating_sub(TABLE_ROWS) }
    }

    /// Whether any column has a head: a table with none has no head line.
    pub fn has_head(&self) -> bool {
        self.cols.iter().any(|col| !col.label.is_empty())
    }
}

/// The cells of a child of a table, when the child is a row: the ids of its children, each a node to draw in its column. A child
/// that is not a `row`, or is hidden, is not a row of the table.
pub fn row_cells(surface: &Surface, id: &str) -> Option<Vec<String>> {
    surface.nodes.get(id).filter(|node| node.kind == "row" && !node.hidden()).map(|node| node.children.iter().cloned().collect())
}

/// A choice of a `select`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub label: String,
}

/// A `select`, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Select {
    pub value: Option<String>,
    pub choices: Vec<Choice>,
    /// How many choices were left out for being more than `SELECT_CHOICES`.
    pub cut: usize,
    pub placeholder: String,
    pub disabled: bool,
    pub act: Option<String>,
}

impl Select {
    pub fn of(node: &SurfaceNode) -> Select {
        let all: Vec<&Value> = node.props.get("choices").or(node.props.get("items")).and_then(Value::as_array).into_iter().flatten().collect();
        let choices: Vec<Choice> = all
            .iter()
            .take(SELECT_CHOICES)
            .filter_map(|choice| match choice {
                Value::Object(spec) => {
                    let label = plain(spec.get("label").or(spec.get("title")));
                    let id = spec.get("id").or(spec.get("value")).and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| label.clone());
                    Some(Choice { label: if label.is_empty() { id.clone() } else { label }, id })
                }
                Value::String(word) => Some(Choice { id: word.clone(), label: word.clone() }),
                Value::Number(number) => Some(Choice { id: number.to_string(), label: number.to_string() }),
                _ => None,
            })
            .collect();
        Select {
            value: text(node, "value").map(str::to_string),
            cut: all.len().saturating_sub(SELECT_CHOICES),
            choices,
            placeholder: plain(node.props.get("placeholder")),
            disabled: flag(node, "disabled"),
            act: act_of(node),
        }
    }

    /// The label of the choice that is picked, when it is one of those that are listed.
    pub fn shown(&self) -> Option<&str> {
        let value = self.value.as_deref()?;
        self.choices.iter().find(|choice| choice.id == value).map(|choice| choice.label.as_str())
    }

    /// Whether this is drawn as the segmented control: a few choices, none left out.
    pub fn segmented(&self) -> bool {
        !self.choices.is_empty() && self.choices.len() <= SEGMENTED_MOST && self.cut == 0
    }
}

/// A `switch`, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Switch {
    pub label: String,
    pub on: bool,
    pub disabled: bool,
    /// What the program is told when it is flipped.
    pub act: String,
}

impl Switch {
    pub fn of(node: &SurfaceNode) -> Switch {
        Switch {
            label: plain(node.props.get("label").or(node.props.get("text"))),
            on: node.props.get("value").or(node.props.get("checked")).and_then(Value::as_bool) == Some(true),
            disabled: flag(node, "disabled"),
            act: act_of(node).unwrap_or_else(|| "toggle".to_string()),
        }
    }
}

fn text<'a>(node: &'a SurfaceNode, key: &str) -> Option<&'a str> {
    node.props.get(key).and_then(Value::as_str)
}

fn flag(node: &SurfaceNode, key: &str) -> bool {
    node.props.get(key).and_then(Value::as_bool) == Some(true)
}

/// What `actions.click` says, when it says something.
fn act_of(node: &SurfaceNode) -> Option<String> {
    node.props.get("actions")?.get("click")?.as_str().filter(|act| !act.is_empty()).map(str::to_string)
}

fn clip_chars(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(text, most))
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tsp::{Doc, Native, Opened};
    use serde_json::json;

    fn node_of(kind: &str, props: Value) -> SurfaceNode {
        SurfaceNode { kind: kind.into(), props: props.as_object().cloned().unwrap_or_default(), children: Default::default(), parent: None, rev: 0 }
    }

    fn no_rows(_: &str) -> Option<Vec<String>> {
        None
    }

    #[test]
    fn a_button_says_its_words_its_tone_and_what_it_does() {
        let button = Button::of(&node_of("button", json!({ "label": "Review", "tone": "accent", "actions": { "click": "review:12" } })));
        assert_eq!(button, Button { label: "Review".into(), primary: true, tone: Some("accent".into()), disabled: false, act: Some("review:12".into()) });
        let quiet = Button::of(&node_of("button", json!({ "text": [{ "t": "Open", "s": "strong" }], "disabled": true, "actions": { "click": "" } })));
        assert_eq!((quiet.label.as_str(), quiet.primary, quiet.disabled, quiet.act), ("Open", false, true, None));
        assert!(!Button::of(&node_of("button", json!({ "tone": "warn" }))).primary);
    }

    #[test]
    fn a_table_reads_its_columns_and_the_rows_of_its_props() {
        let table = Table::of(
            &node_of(
                "table",
                json!({
                    "cols": ["PR", { "label": "Lines", "align": "end", "width": 64 }, { "label": "Mid", "align": "center" }],
                    "rows": [["#142", "+34", "ok"], ["#139", "-5"]],
                }),
            ),
            &no_rows,
        );
        assert_eq!(table.cols.iter().map(|col| col.label.as_str()).collect::<Vec<_>>(), ["PR", "Lines", "Mid"]);
        assert_eq!(table.cols.iter().map(|col| col.align).collect::<Vec<_>>(), [Align::Start, Align::End, Align::Center]);
        assert_eq!(table.cols[1].width, Some(64.0));
        assert_eq!(table.rows.len(), 2);
        assert_eq!(table.rows[1], [Cell::Text("#139".into()), Cell::Text("-5".into())]);
        assert_eq!(table.cut, 0);
        assert!(table.has_head());
    }

    #[test]
    fn a_table_over_two_hundred_rows_is_cut_and_says_how_many_are_left() {
        let rows: Vec<Value> = (0..TABLE_ROWS + 37).map(|at| json!([format!("row {at}")])).collect();
        let table = Table::of(&node_of("table", json!({ "cols": ["Name"], "rows": rows })), &no_rows);
        assert_eq!(table.rows.len(), TABLE_ROWS);
        assert_eq!(table.cut, 37);
        assert_eq!(table.rows[TABLE_ROWS - 1], [Cell::Text(format!("row {}", TABLE_ROWS - 1))]);
    }

    #[test]
    fn a_table_takes_rows_that_are_nodes_after_the_rows_of_its_props_and_without_columns_has_no_head() {
        let mut node = node_of("table", json!({ "rows": [["a", "b"]] }));
        node.children = ["r1".to_string(), "not-a-row".to_string(), "r2".to_string()].into();
        let rows = |id: &str| match id {
            "r1" => Some(vec!["c1".to_string(), "c2".to_string(), "c3".to_string()]),
            "r2" => Some(vec!["c4".to_string()]),
            _ => None,
        };
        let table = Table::of(&node, &rows);
        assert_eq!(table.rows.len(), 3);
        assert_eq!(table.rows[1], [Cell::Node("c1".into()), Cell::Node("c2".into()), Cell::Node("c3".into())]);
        // As many columns as the longest row, none of them with a head.
        assert_eq!(table.cols.len(), 3);
        assert!(!table.has_head());
    }

    #[test]
    fn a_cell_that_is_too_long_is_cut_and_a_row_that_is_not_a_list_is_one_cell() {
        let long = "x".repeat(CELL_CHARS + 50);
        let table = Table::of(&node_of("table", json!({ "cols": ["a"], "rows": [[long], "plain"] })), &no_rows);
        let Cell::Text(cut) = &table.rows[0][0] else { panic!("a text") };
        assert_eq!(cut.chars().count(), CELL_CHARS + 1);
        assert!(cut.ends_with('\u{2026}'));
        assert_eq!(table.rows[1], [Cell::Text("plain".into())]);
    }

    #[test]
    fn a_select_with_a_few_choices_is_the_segmented_control_and_with_more_a_menu() {
        let few = Select::of(&node_of("select", json!({ "value": "open", "choices": ["open", { "id": "closed", "label": "Closed" }, 3] })));
        assert_eq!(few.choices.len(), 3);
        assert_eq!(few.choices[1], Choice { id: "closed".into(), label: "Closed".into() });
        assert_eq!(few.choices[2].id, "3");
        assert_eq!(few.shown(), Some("open"));
        assert!(few.segmented());
        let five: Vec<Value> = (0..5).map(|at| json!(format!("c{at}"))).collect();
        let many = Select::of(&node_of("select", json!({ "value": "nope", "choices": five })));
        assert!(!many.segmented());
        assert_eq!(many.shown(), None);
        assert!(!Select::of(&node_of("select", json!({}))).segmented());
    }

    #[test]
    fn a_select_over_a_hundred_choices_is_cut_and_says_how_many_are_left() {
        let choices: Vec<Value> = (0..SELECT_CHOICES + 8).map(|at| json!({ "id": format!("id{at}"), "label": format!("Choice {at}") })).collect();
        let select = Select::of(&node_of("select", json!({ "choices": choices, "placeholder": "Pick one" })));
        assert_eq!(select.choices.len(), SELECT_CHOICES);
        assert_eq!(select.cut, 8);
        assert_eq!(select.placeholder, "Pick one");
        assert!(!select.segmented());
    }

    #[test]
    fn a_switch_is_on_or_off_and_says_toggle_when_it_says_nothing_else() {
        let on = Switch::of(&node_of("switch", json!({ "label": "Draft PRs", "value": true })));
        assert_eq!(on, Switch { label: "Draft PRs".into(), on: true, disabled: false, act: "toggle".into() });
        let named = Switch::of(&node_of("switch", json!({ "label": "x", "checked": false, "actions": { "click": "drafts" }, "disabled": true })));
        assert_eq!((named.on, named.disabled, named.act.as_str()), (false, true, "drafts"));
    }

    #[test]
    fn the_four_kinds_are_in_the_hello_and_a_surface_holds_them_like_any_other() {
        for kind in ["button", "table", "select", "switch"] {
            assert!(crate::tsp::KINDS.contains(&kind), "{kind} is not in the hello's list");
        }
        let mut doc = Doc::default();
        doc.apply_native(&Native::Snapshot {
            structured: true,
            surfaces: vec![Opened {
                id: "panel".into(),
                mode: "inline".into(),
                listen: true,
                applies: Vec::new(),
                ops: vec![json!(["add", "main", "panel", null, { "id": "main", "k": "col", "c": [
                    { "id": "b", "k": "button", "p": { "label": "Go" } },
                    { "id": "t", "k": "table", "p": { "cols": ["a"], "rows": [["1"]] } },
                    { "id": "s", "k": "select", "p": { "choices": ["x"] } },
                    { "id": "w", "k": "switch", "p": { "value": true } },
                ] }])],
            }],
        });
        let surface = doc.live().expect("a surface");
        assert_eq!(surface.nodes.len(), 6);
        assert_eq!(surface.nodes["t"].kind, "table");
    }
}
