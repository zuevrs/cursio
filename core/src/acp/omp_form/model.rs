//! What a form is, once its page is read: titled sections that hold blocks of text and fields, in the order of the page. This is omp's own reduction of a form
//! (`html-form-parse.ts` of omp 19.1.0), so that Cursio asks what omp will check: the same fields, the same names, the same options and rules. What differs is
//! what is kept: a text is plain (omp's spans keep bold, italic and code for its own terminal, and a card has none of them).
//!
//! Radios and checkboxes of one `type` and `name` are one choice wherever they stand, a `select` is a choice, an unnamed control is no question, and a hidden
//! input is not asked at all. The text that surrounds a field is its question and its context (`questions`, `contexts`: omp's `fieldQuestions` and `fieldContexts`).
//!
//! A `<booldeck>` (omp 19.4: a deck of `<card name>`s that its own window has a person swipe right for a yes, left for a no and up to skip) is read as omp reads it, into the
//! cards of the form (`DeckCard`) and not into its sections: a card holds the text, lists, code, tables and pictures that stand in it, and a control in it is dropped. What a
//! card asks and says is `card_question` and `card_context` (omp's `cardQuestion` and `cardContext`).

use std::collections::{HashMap, HashSet};

use super::html::{self, Dom, Kind};

/// One answer of a choice.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Opt {
    pub value: String,
    pub label: String,
    pub checked: bool,
    pub disabled: bool,
}

/// A group of radios (`multi` is false), a group of checkboxes (`multi`), or a `select` (`select`; `multi` where it has `multiple`).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Choice {
    pub name: String,
    pub multi: bool,
    pub select: bool,
    /// An answer in words of the person's own is allowed beside the options: a group of two options or more that has none that says `Other` already.
    pub other: bool,
    /// The control's own label; empty for a group of radios or checkboxes, which has the text around it as its question.
    pub label: String,
    pub options: Vec<Opt>,
    pub required: bool,
}

impl Choice {
    /// Whether it is answered with a list (a group of checkboxes or a `select multiple` of two options or more); every other choice, a single checkbox too, with one value.
    pub fn is_array(&self) -> bool {
        self.multi && self.options.len() > 1
    }
}

/// A line of text (an `input` of any type but the ones that are no questions) or a `textarea`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Text {
    pub name: String,
    /// The type of the `input` (`text`, `number`, `email`...); `textarea` for a textarea.
    pub kind: String,
    pub multiline: bool,
    pub label: String,
    /// The label is no words of the page's but the name of the control made readable (`sentry_dsn` as `sentry dsn`), which is all that a control has when nothing says what it is.
    pub label_from_name: bool,
    pub value: String,
    pub placeholder: String,
    pub required: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub pattern: Option<String>,
    pub min_length: Option<f64>,
    pub max_length: Option<f64>,
}

impl Text {
    /// A number is asked for (`number`, `range`).
    pub fn numeric(&self) -> bool {
        matches!(self.kind.as_str(), "number" | "range")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Field {
    Choice(Choice),
    Text(Text),
}

impl Field {
    pub fn name(&self) -> &str {
        match self {
            Field::Choice(choice) => &choice.name,
            Field::Text(text) => &text.name,
        }
    }

    /// Whether the page requires an answer to it (its `required` attribute, which a group of radios or checkboxes has where one of its controls has it). A field that it does not
    /// require may be skipped: the card does not list it as required, and the answer then carries nothing for it.
    pub fn required(&self) -> bool {
        match self {
            Field::Choice(choice) => choice.required,
            Field::Text(text) => text.required,
        }
    }
}

/// A part of a section, in the order of the page.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Block {
    /// A paragraph or a heading.
    Text(String),
    List { items: Vec<String>, ordered: bool },
    Pre(String),
    Table(Vec<Vec<String>>),
    /// A picture, and the words that it has (the `alt` of an `img`, the `aria-label` or the `title` of an `svg`; none where it has none). It is not drawn here, but it ends the text
    /// that came before it (a picture between a paragraph and a field makes the paragraph no question), and a card of a deck that has no text is asked by its words.
    Picture(String),
    /// A field, by its place in `Form::fields`. A group whose later options come after other blocks of its section has `options_end`: the place just after the last of those blocks.
    Field { field: usize, options_end: Option<usize> },
}

/// A `fieldset` (named by its `legend`) or the loose content between two of them (no title).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Section {
    pub title: String,
    pub blocks: Vec<Block>,
}

/// One yes/no question of a `<booldeck>`: a card with the words of its two sides. omp's own window has it swiped right for a yes, left for a no and up to skip; a Thread has no
/// swipe, so the card is asked as a question with two rows, and one that is left alone is a skipped card: nothing is sent for it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DeckCard {
    /// The name that its answer is sent under; none where the card has none (such a card is not asked).
    pub name: String,
    /// What the card holds, in the order of the page: text, lists, code, tables and pictures, and never a field.
    pub blocks: Vec<Block>,
    /// What the right and the left of the card say: its own `yes` and `no`, else its deck's, else `Yes` and `No`.
    pub yes: String,
    pub no: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Form {
    pub sections: Vec<Section>,
    pub fields: Vec<Field>,
    /// The hidden inputs: a name and the value that omp keeps for it.
    pub hidden: Vec<(String, String)>,
    /// The cards of its `<booldeck>`s, all decks of the page as one, in the order of the page. The sections hold the text around them.
    pub cards: Vec<DeckCard>,
}

impl Form {
    /// The cards of the deck that are asked, by their place in `cards`: one that has a name, the first of each name, and none whose name a control or a hidden input has (omp refuses a
    /// form that has controls beside its deck, and a page that is read as it comes must not send one name twice).
    pub fn asked_cards(&self) -> Vec<usize> {
        let mut seen: HashSet<&str> = self.fields.iter().map(Field::name).filter(|name| !name.is_empty()).chain(self.hidden.iter().map(|(name, _)| name.as_str())).collect();
        let mut asked = Vec::new();
        for (place, card) in self.cards.iter().enumerate() {
            if !card.name.is_empty() && seen.insert(card.name.as_str()) {
                asked.push(place);
            }
        }
        asked
    }
}

/// Elements whose content is no part of the form.
const SKIPPED: &[&str] = &["button", "head", "iframe", "link", "meta", "noscript", "script", "style", "template", "title"];
const BLOCK: &[&str] = &[
    "address", "article", "aside", "blockquote", "dd", "details", "div", "dl", "dt", "figure", "figcaption", "footer", "header", "li", "main", "nav", "p", "section",
];
const HEADING: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6", "summary"];
/// Inputs that are buttons and pictures, no questions.
const NOT_QUESTIONS: &[&str] = &["button", "file", "image", "reset", "submit"];
const CONTROLS: &[&str] = &["input", "select", "textarea"];

/// Reads a form from a page: the first `<form>`, or the whole page where there is none. Never fails.
pub(super) fn read(page: &str) -> Form {
    let dom = html::parse(page);
    let root = dom.find(0, &["form"]).first().copied().unwrap_or(0);
    Builder::new(&dom).build(root)
}

/// Whitespace as a page lays it out: a run is one space, a space beside a line break goes, and the ends are trimmed.
pub(super) fn normalize(text: &str) -> String {
    let mut spaced = String::with_capacity(text.len());
    let mut in_run = false;
    for ch in text.chars() {
        if ch != '\n' && ch.is_whitespace() {
            if !in_run {
                spaced.push(' ');
                in_run = true;
            }
        } else {
            in_run = false;
            spaced.push(ch);
        }
    }
    let lines: Vec<&str> = spaced.split('\n').collect();
    let last = lines.len().saturating_sub(1);
    let trimmed: Vec<&str> = lines
        .iter()
        .enumerate()
        .map(|(at, &line)| {
            let line = if at > 0 { line.strip_prefix(' ').unwrap_or(line) } else { line };
            if at < last { line.strip_suffix(' ').unwrap_or(line) } else { line }
        })
        .collect();
    trimmed.join("\n").trim().to_string()
}

/// A text on one line.
pub(super) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A number as an attribute says it; none where it says none or says one that is not finite.
fn number_attr(dom: &Dom, node: usize, key: &str) -> Option<f64> {
    let raw = dom.attr(node, key)?.trim();
    if raw.is_empty() {
        return None;
    }
    raw.parse::<f64>().ok().filter(|number| number.is_finite())
}

/// Whether the text begins with the word `other`, as a label of an option that is the answer of words of their own already (`^\s*other\b`, any case).
fn says_other(label: &str) -> bool {
    let rest = label.trim_start();
    let mut chars = rest.chars();
    let word: String = chars.by_ref().take(5).collect();
    word.eq_ignore_ascii_case("other") && chars.next().is_none_or(|next| !(next.is_ascii_alphanumeric() || next == '_'))
}

/// The last label of a control that has none: its name, with the words that a name is made of apart.
fn name_label(name: &str) -> String {
    let mut label = String::new();
    let mut in_run = false;
    for ch in name.chars() {
        if ch == '_' || ch == '-' {
            if !in_run {
                label.push(' ');
                in_run = true;
            }
        } else {
            in_run = false;
            label.push(ch);
        }
    }
    label
}

struct Group {
    field: usize,
    section: usize,
    block: usize,
}

struct Builder<'a> {
    dom: &'a Dom,
    sections: Vec<Section>,
    fields: Vec<Field>,
    hidden: Vec<(String, String)>,
    /// Radio and checkbox groups by (is checkbox, name), with where the first option stands.
    groups: HashMap<(bool, String), Group>,
    /// `<label for>` by the id of the control that it names.
    label_for: HashMap<String, usize>,
    section: usize,
    inline: String,
    fieldset_depth: usize,
    /// The cards of the decks that were read.
    cards: Vec<DeckCard>,
    /// Inside a `card`: what it holds so far. A card has content only, no controls and no sections, so blocks go here and not into a section.
    card: Option<Vec<Block>>,
}

impl<'a> Builder<'a> {
    fn new(dom: &'a Dom) -> Builder<'a> {
        Builder {
            dom,
            sections: vec![Section { title: String::new(), blocks: Vec::new() }],
            fields: Vec::new(),
            hidden: Vec::new(),
            groups: HashMap::new(),
            label_for: HashMap::new(),
            section: 0,
            inline: String::new(),
            fieldset_depth: 0,
            cards: Vec::new(),
            card: None,
        }
    }

    fn build(mut self, root: usize) -> Form {
        let dom = self.dom;
        let ids: HashSet<&str> = dom.find(root, CONTROLS).into_iter().filter_map(|control| dom.attr(control, "id")).filter(|id| !id.is_empty()).collect();
        for label in dom.find(root, &["label"]) {
            if let Some(target) = dom.attr(label, "for").filter(|target| !target.is_empty() && ids.contains(target)) {
                self.label_for.entry(target.to_string()).or_insert(label);
            }
        }
        self.children(root);
        self.flush();
        for field in &mut self.fields {
            if let Field::Choice(choice) = field
                && !choice.select
                && choice.options.len() >= 2
            {
                choice.other = !choice.options.iter().any(|option| says_other(&option.label));
            }
        }
        let sections = self.sections.into_iter().filter(|section| !section.blocks.is_empty() || !section.title.is_empty()).collect();
        Form { sections, fields: self.fields, hidden: self.hidden, cards: self.cards }
    }

    fn children(&mut self, node: usize) {
        let dom = self.dom;
        for &child in dom.children(node) {
            self.walk(child);
        }
    }

    fn push(&mut self, block: Block) -> usize {
        let blocks = match &mut self.card {
            Some(card) => card,
            None => &mut self.sections[self.section].blocks,
        };
        blocks.push(block);
        blocks.len() - 1
    }

    /// The text that has gathered becomes a block of text.
    fn flush(&mut self) {
        let text = normalize(&std::mem::take(&mut self.inline));
        if !text.is_empty() {
            self.push(Block::Text(text));
        }
    }

    fn walk(&mut self, node: usize) {
        let dom = self.dom;
        match &dom.nodes[node].kind {
            Kind::Text(words) => {
                self.inline.push_str(words);
                return;
            }
            Kind::Root => {
                self.children(node);
                return;
            }
            Kind::Element { .. } => {}
        }
        let tag = dom.name(node);
        if SKIPPED.contains(&tag) {
            return;
        }
        match tag {
            "br" => {
                self.inline.push('\n');
                return;
            }
            "hr" => {
                self.flush();
                return;
            }
            "input" | "select" | "textarea" => {
                self.control(node, None);
                return;
            }
            "label" => {
                self.label(node);
                return;
            }
            "fieldset" => {
                self.fieldset(node);
                return;
            }
            "booldeck" => {
                // A deck inside a card is no deck of its own: the card is what is being read.
                if self.card.is_none() {
                    self.deck(node);
                }
                return;
            }
            // A card inside a card is a card of its deck on its own (`deck` finds it there), not part of this one.
            "card" if self.card.is_some() => return,
            "legend" => {
                self.flush();
                self.children(node);
                self.flush();
                return;
            }
            "ul" | "ol" => {
                self.list(node, tag == "ol");
                return;
            }
            "pre" => {
                self.flush();
                let text = dom.text_of(node);
                let text = text.strip_prefix('\n').unwrap_or(&text).trim_end().to_string();
                self.push(Block::Pre(text));
                return;
            }
            "table" => {
                self.table(node);
                return;
            }
            "img" => {
                if dom.attr(node, "src").is_none_or(|src| src.trim().is_empty()) {
                    return;
                }
                self.flush();
                self.push(Block::Picture(dom.attr(node, "alt").unwrap_or("").trim().to_string()));
                return;
            }
            "svg" => {
                self.flush();
                self.push(Block::Picture(svg_title(dom, node)));
                return;
            }
            _ => {}
        }
        if HEADING.contains(&tag) || BLOCK.contains(&tag) {
            self.flush();
            self.children(node);
            self.flush();
            return;
        }
        self.children(node);
    }

    /// The text of an element on its own, with no controls in it (their label is the text around them).
    fn spans_of(&self, element: usize) -> String {
        let mut raw = String::new();
        for &child in self.dom.children(element) {
            self.visit(child, &mut raw);
        }
        normalize(&raw)
    }

    fn visit(&self, node: usize, out: &mut String) {
        let dom = self.dom;
        match &dom.nodes[node].kind {
            Kind::Text(words) => {
                out.push_str(words);
                return;
            }
            Kind::Root => return,
            Kind::Element { .. } => {}
        }
        let tag = dom.name(node);
        if SKIPPED.contains(&tag) || CONTROLS.contains(&tag) || tag == "svg" {
            return;
        }
        if tag == "br" {
            out.push('\n');
            return;
        }
        // A label keeps the words of a picture in it.
        if tag == "img" {
            out.push_str(dom.attr(node, "alt").unwrap_or(""));
            return;
        }
        if BLOCK.contains(&tag) || HEADING.contains(&tag) {
            out.push(' ');
        }
        for &child in dom.children(node) {
            self.visit(child, out);
        }
    }

    fn label(&mut self, label: usize) {
        let dom = self.dom;
        // A label that names a control by `for` is that control's label, and no text of its own.
        if let Some(target) = dom.attr(label, "for").filter(|target| !target.is_empty())
            && self.label_for.get(target) == Some(&label)
        {
            return;
        }
        let controls = dom.find(label, CONTROLS);
        if controls.is_empty() {
            self.children(label);
            return;
        }
        self.flush();
        let words = self.spans_of(label);
        for control in controls {
            self.control(control, Some(&words));
        }
    }

    fn fieldset(&mut self, fieldset: usize) {
        let dom = self.dom;
        self.flush();
        if self.card.is_some() {
            // A card has no sections: its fieldset is a plain block and its legend a line of text.
            self.children(fieldset);
            self.flush();
            return;
        }
        let legend = dom.child_elements(fieldset, &["legend"]).first().copied();
        if self.fieldset_depth > 0 {
            // A fieldset inside another stays in its section; its legend is a heading.
            if let Some(legend) = legend {
                self.walk(legend);
            }
        } else {
            let title = legend.map(|legend| self.spans_of(legend)).unwrap_or_default();
            self.start_section(title);
        }
        self.fieldset_depth += 1;
        for &child in dom.children(fieldset) {
            if Some(child) != legend {
                self.walk(child);
            }
        }
        self.flush();
        self.fieldset_depth -= 1;
        if self.fieldset_depth == 0 {
            self.start_section(String::new());
        }
    }

    /// A `<booldeck>`: each `card` below it, a card inside a card too, is a card of the form and no part of its sections; anything else in the deck is dropped (omp's `#deck`).
    fn deck(&mut self, deck: usize) {
        let dom = self.dom;
        self.flush();
        let yes = side_label(dom, deck, "yes").unwrap_or_else(|| tr!("Yes").to_string());
        let no = side_label(dom, deck, "no").unwrap_or_else(|| tr!("No").to_string());
        for card in dom.find(deck, &["card"]) {
            self.card = Some(Vec::new());
            self.children(card);
            self.flush();
            let blocks = self.card.take().unwrap_or_default();
            self.cards.push(DeckCard {
                name: dom.attr(card, "name").unwrap_or("").to_string(),
                blocks,
                yes: side_label(dom, card, "yes").unwrap_or_else(|| yes.clone()),
                no: side_label(dom, card, "no").unwrap_or_else(|| no.clone()),
            });
        }
    }

    fn start_section(&mut self, title: String) {
        let current = &mut self.sections[self.section];
        if current.blocks.is_empty() && current.title.is_empty() {
            current.title = title;
            return;
        }
        self.sections.push(Section { title, blocks: Vec::new() });
        self.section = self.sections.len() - 1;
    }

    fn list(&mut self, list: usize, ordered: bool) {
        let dom = self.dom;
        self.flush();
        if dom.has_below(list, CONTROLS) {
            // A list of controls is layout and no content: it is read as the flow that it is.
            self.children(list);
            self.flush();
            return;
        }
        let items: Vec<String> = dom.child_elements(list, &["li"]).into_iter().map(|item| self.spans_of(item)).filter(|words| !words.is_empty()).collect();
        if !items.is_empty() {
            self.push(Block::List { items, ordered });
        }
    }

    fn table(&mut self, table: usize) {
        let dom = self.dom;
        self.flush();
        let rows: Vec<usize> = dom.find(table, &["tr"]).into_iter().filter(|&row| dom.closest(row, "table") == Some(table)).collect();
        let cells_of = |row: usize| dom.child_elements(row, &["td", "th"]);
        if !dom.has_below(table, CONTROLS) {
            let cells: Vec<Vec<String>> = rows.iter().map(|&row| cells_of(row).into_iter().map(|cell| self.spans_of(cell)).collect()).collect();
            if cells.iter().any(|row| !row.is_empty()) {
                self.push(Block::Table(cells));
            }
            return;
        }
        // A table of controls (a matrix of choices): the text of each row is a line, and a control with no words of its own takes the head of its column.
        let mut header: Vec<String> = Vec::new();
        for row in rows {
            let cells = cells_of(row);
            if cells.iter().all(|&cell| dom.name(cell) == "th") && !dom.has_below(row, CONTROLS) {
                header = cells.iter().map(|&cell| self.spans_of(cell)).collect();
                continue;
            }
            let mut text = String::new();
            for &cell in &cells {
                if dom.has_below(cell, CONTROLS) {
                    continue;
                }
                let words = self.spans_of(cell);
                if words.is_empty() {
                    continue;
                }
                if !text.is_empty() {
                    text.push_str(" \u{b7} ");
                }
                text.push_str(&words);
            }
            if !text.is_empty() {
                self.push(Block::Text(text));
            }
            for (column, &cell) in cells.iter().enumerate() {
                for control in dom.find(cell, CONTROLS) {
                    let words = match dom.closest(control, "label") {
                        Some(own) if dom.contains(cell, own) => self.spans_of(own),
                        _ => self.spans_of(cell),
                    };
                    let words = if words.is_empty() { header.get(column).cloned().unwrap_or_default() } else { words };
                    self.control(control, Some(&words));
                }
            }
        }
    }

    /// The label of a control that no `label` wraps: a `label for`, then `aria-label`, then `title`.
    fn detached_label(&self, control: usize) -> String {
        let dom = self.dom;
        if let Some(id) = dom.attr(control, "id").filter(|id| !id.is_empty())
            && let Some(&label) = self.label_for.get(id)
        {
            return self.spans_of(label);
        }
        match dom.attr(control, "aria-label").or_else(|| dom.attr(control, "title")) {
            Some(text) if !text.is_empty() => normalize(text),
            _ => String::new(),
        }
    }

    fn add_field(&mut self, field: Field) -> (usize, usize) {
        self.fields.push(field);
        let field = self.fields.len() - 1;
        let block = self.push(Block::Field { field, options_end: None });
        (field, block)
    }

    fn control(&mut self, control: usize, wrapping: Option<&str>) {
        let dom = self.dom;
        self.flush();
        // A card drops its controls: what it holds is content only.
        if self.card.is_some() {
            return;
        }
        let label = match wrapping.filter(|words| !words.is_empty()) {
            Some(words) => words.to_string(),
            None => self.detached_label(control),
        };
        let name = dom.attr(control, "name").unwrap_or("").to_string();
        let required = dom.has_attr(control, "required");
        match dom.name(control) {
            "select" => {
                let multi = dom.has_attr(control, "multiple");
                let mut options: Vec<Opt> = dom
                    .find(control, &["option"])
                    .into_iter()
                    .map(|option| {
                        let text = one_line(&dom.text_of(option));
                        Opt {
                            value: dom.attr(option, "value").map_or_else(|| text.clone(), str::to_string),
                            label: text,
                            checked: dom.has_attr(option, "selected"),
                            disabled: dom.has_attr(option, "disabled"),
                        }
                    })
                    .collect();
                // A single select always has a selection: the first option that can be chosen, unless one is marked.
                if !multi
                    && !options.iter().any(|option| option.checked)
                    && let Some(first) = options.iter_mut().find(|option| !option.disabled)
                {
                    first.checked = true;
                }
                self.add_field(Field::Choice(Choice { name, multi, select: true, other: false, label, options, required }));
            }
            "textarea" => {
                let body = dom.text_of(control);
                let body = body.strip_prefix('\n').unwrap_or(&body).to_string();
                let label_from_name = label.is_empty();
                let label = if label_from_name { name_label(&name) } else { label };
                self.add_field(Field::Text(Text {
                    name,
                    kind: "textarea".to_string(),
                    multiline: true,
                    label,
                    label_from_name,
                    value: body,
                    placeholder: dom.attr(control, "placeholder").unwrap_or("").to_string(),
                    required,
                    min: None,
                    max: None,
                    pattern: None,
                    min_length: number_attr(dom, control, "minlength"),
                    max_length: number_attr(dom, control, "maxlength"),
                }));
            }
            _ => self.input(control, name, label, required),
        }
    }

    fn input(&mut self, control: usize, name: String, label: String, required: bool) {
        let dom = self.dom;
        let kind = dom.attr(control, "type").unwrap_or("text").to_lowercase();
        if NOT_QUESTIONS.contains(&kind.as_str()) {
            return;
        }
        let value = dom.attr(control, "value");
        if kind == "hidden" {
            if !name.is_empty() {
                self.hidden.push((name, value.unwrap_or("").to_string()));
            }
            return;
        }
        if kind == "radio" || kind == "checkbox" {
            let option = Opt {
                value: value.unwrap_or("on").to_string(),
                label: if label.is_empty() { value.unwrap_or(&name).to_string() } else { label },
                checked: dom.has_attr(control, "checked"),
                disabled: dom.has_attr(control, "disabled"),
            };
            let key = (kind == "checkbox", name.clone());
            if let Some(group) = self.groups.get(&key) {
                let (field, section, block) = (group.field, group.section, group.block);
                if let Field::Choice(choice) = &mut self.fields[field] {
                    choice.options.push(option);
                    choice.required |= required;
                }
                // Something stands between this option and the first: the group's text goes on to where its options end.
                if section == self.section {
                    let blocks = &mut self.sections[section].blocks;
                    let end = blocks.len();
                    if end > 0 && end - 1 != block && let Some(Block::Field { options_end, .. }) = blocks.get_mut(block) {
                        *options_end = Some(end);
                    }
                }
                return;
            }
            let choice = Choice { name, multi: kind == "checkbox", select: false, other: false, label: String::new(), options: vec![option], required };
            let (field, block) = self.add_field(Field::Choice(choice));
            self.groups.insert(key, Group { field, section: self.section, block });
            return;
        }
        let label_from_name = label.is_empty();
        let label = if label_from_name { name_label(&name) } else { label };
        self.add_field(Field::Text(Text {
            name,
            kind,
            multiline: false,
            label,
            label_from_name,
            value: value.unwrap_or("").to_string(),
            placeholder: dom.attr(control, "placeholder").unwrap_or("").to_string(),
            required,
            min: number_attr(dom, control, "min"),
            max: number_attr(dom, control, "max"),
            pattern: dom.attr(control, "pattern").map(str::to_string),
            min_length: number_attr(dom, control, "minlength"),
            max_length: number_attr(dom, control, "maxlength"),
        }));
    }
}

/// What each field asks (by its place in `Form::fields`; a field that has no name is asked by no one and has none): its own label, else the text just before it,
/// else the title of its section, else the label of its one option (a single checkbox), else its name. omp's `fieldQuestions`.
pub(super) fn questions(form: &Form) -> Vec<String> {
    let mut asked = vec![String::new(); form.fields.len()];
    for section in &form.sections {
        let mut caption = String::new();
        for block in &section.blocks {
            match block {
                Block::Field { field, .. } => {
                    let Some(each) = form.fields.get(*field) else { continue };
                    let (own, lone, generated) = match each {
                        Field::Choice(choice) => (choice.label.as_str(), if choice.options.len() == 1 { choice.options[0].label.as_str() } else { "" }, false),
                        Field::Text(text) => (text.label.as_str(), "", text.label_from_name),
                    };
                    // omp asks by the control's own label first. A label that is only the control's name made readable says less than the text before the field and the title of
                    // its section, which a card (one field at a time, with no section around it) has nothing else to say, so it comes after them.
                    let order = if generated { [caption.as_str(), section.title.as_str(), own, lone, each.name()] } else { [own, caption.as_str(), section.title.as_str(), lone, each.name()] };
                    let words = order.into_iter().find(|words| !words.is_empty()).unwrap_or("");
                    asked[*field] = one_line(words);
                    caption.clear();
                }
                Block::Text(words) => caption = words.clone(),
                _ => caption.clear(),
            }
        }
    }
    asked
}

/// The text of a block that is no field, for a card that cannot draw it; none for a field and a picture.
fn block_text(block: &Block) -> Option<String> {
    match block {
        Block::Text(words) | Block::Pre(words) => Some(words.clone()),
        Block::List { items, ordered } => {
            let lines: Vec<String> = items.iter().enumerate().map(|(at, item)| if *ordered { format!("{}. {item}", at + 1) } else { format!("- {item}") }).collect();
            Some(lines.join("\n"))
        }
        Block::Table(rows) => Some(rows.iter().map(|cells| cells.join(" | ")).collect::<Vec<_>>().join("\n")),
        Block::Picture(_) | Block::Field { .. } => None,
    }
}

/// The words of the form that go with each named field (by its place in `Form::fields`, empty for the rest) when the form is asked one field at a time: the section titles and
/// blocks of text since the field before, the text between the options of the field itself (unless another named field stands among them), and for the last field the text
/// after it. Text that is the field's own question is left out. Parts are apart by an empty line. omp's `fieldContexts`.
pub(super) fn contexts(form: &Form) -> Vec<String> {
    let asked = questions(form);
    // The parts of each named field, in the order of the form: (the field, its parts).
    let mut parts: Vec<(usize, Vec<String>)> = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    let mut last: Option<usize> = None;
    for section in &form.sections {
        let title = section.title.trim();
        if !title.is_empty() {
            pending.push(title.to_string());
        }
        // A group with text between its options keeps that text until `owner_end`, unless a named field stands among them: then it stays with the field it comes before.
        let mut owner: Option<usize> = None;
        let mut owner_end = 0;
        for (index, block) in section.blocks.iter().enumerate() {
            if let Block::Field { field, options_end } = block {
                let Some(each) = form.fields.get(*field) else { continue };
                if each.name().is_empty() {
                    continue;
                }
                let question = asked.get(*field).map_or("", String::as_str);
                let own: Vec<String> = pending.iter().filter(|part| one_line(part) != question).cloned().collect();
                parts.push((*field, own));
                pending.clear();
                last = Some(parts.len() - 1);
                owner = last;
                let end = options_end.unwrap_or(0);
                // Only the blocks between this one and the end of its options are looked at, so that a form of many fields is read in the time of its length.
                let among = section
                    .blocks
                    .get(index + 1..end)
                    .is_some_and(|between| between.iter().any(|later| matches!(later, Block::Field { field, .. } if form.fields.get(*field).is_some_and(|each| !each.name().is_empty()))));
                owner_end = if among { 0 } else { end };
                continue;
            }
            let Some(words) = block_text(block).filter(|words| !words.trim().is_empty()) else { continue };
            match owner {
                Some(owner) if index < owner_end => parts[owner].1.push(words),
                _ => pending.push(words),
            }
        }
    }
    if let Some(last) = last {
        parts[last].1.extend(pending);
    }
    let mut said = vec![String::new(); form.fields.len()];
    for (field, own) in parts {
        said[field] = own.join("\n\n");
    }
    said
}

/// The `yes` or the `no` that a deck or a card says for its two sides: the words of the attribute on one line, none where it says none (omp's `sideLabel`).
fn side_label(dom: &Dom, node: usize, name: &str) -> Option<String> {
    dom.attr(node, name).map(one_line).filter(|words| !words.is_empty())
}

/// What an inline picture is called: its `aria-label`, else the text of its `title` (omp's `svgTitle`); none where it has neither.
fn svg_title(dom: &Dom, svg: usize) -> String {
    if let Some(label) = dom.attr(svg, "aria-label").filter(|label| !label.is_empty()) {
        return label.trim().to_string();
    }
    dom.child_elements(svg, &["title"]).first().map(|&title| one_line(&dom.text_of(title))).unwrap_or_default()
}

/// Where a card asks its question: its first block of text.
fn card_title(card: &DeckCard) -> Option<usize> {
    card.blocks.iter().position(|block| matches!(block, Block::Text(_)))
}

/// What a card asks (omp's `cardQuestion`): its first block of text, else the words of its first picture, else its name.
pub(super) fn card_question(card: &DeckCard) -> String {
    if let Some(Block::Text(words)) = card_title(card).and_then(|at| card.blocks.get(at)) {
        return one_line(words);
    }
    let pictured = card.blocks.iter().find_map(|block| match block {
        Block::Picture(words) if !words.is_empty() => Some(one_line(words)),
        _ => None,
    });
    pictured.unwrap_or_else(|| card.name.clone())
}

/// What a card says besides its question (omp's `cardContext`), apart by an empty line: its other blocks as text. A card is asked where no picture is drawn, so the words that a
/// picture has stand in its place, but for the picture that is the question already.
pub(super) fn card_context(card: &DeckCard) -> String {
    let title = card_title(card);
    let question_picture = if title.is_none() { card.blocks.iter().position(|block| matches!(block, Block::Picture(words) if !words.is_empty())) } else { None };
    let parts: Vec<String> = card
        .blocks
        .iter()
        .enumerate()
        .filter(|(at, _)| Some(*at) != title && Some(*at) != question_picture)
        .filter_map(|(_, block)| match block {
            Block::Picture(words) => Some(one_line(words)),
            other => block_text(other),
        })
        .filter(|words| !words.trim().is_empty())
        .collect();
    parts.join("\n\n")
}

/// The words of the form that stand outside its fields and its cards, apart by an empty line: the titles of its sections and its blocks of text (omp's `formContext`). A deck has
/// no field to carry them, so they head the card that asks it.
pub(super) fn prose(form: &Form) -> String {
    let mut parts: Vec<String> = Vec::new();
    for section in &form.sections {
        let title = section.title.trim();
        if !title.is_empty() {
            parts.push(title.to_string());
        }
        parts.extend(section.blocks.iter().filter_map(block_text).filter(|words| !words.trim().is_empty()));
    }
    parts.join("\n\n")
}
