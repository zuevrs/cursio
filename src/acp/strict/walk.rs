//! The walk over a JSON Schema (`strict`, fix135 `s1`): where a value does not fit the schema, and in words what the schema wants there.
//!
//! It reads the keywords that the schema of the Agent Client Protocol uses and no others (`HANDLED` and `ANNOTATIONS` are the whole list, and a
//! test walks both copies of the schema to say so when a new copy brings one more): `$ref` into `$defs`, `type`, `const`, `enum`, `minimum`,
//! `maximum`, `minLength`, `minItems`, `required`, `properties`, `additionalProperties`, `items`, `allOf`, `anyOf`, `oneOf`, `not`, and `if` with
//! `then` (a value that fits the condition must fit what follows from it; `else` is read by nothing, for no copy has one). `format` and the rest
//! are notes for a person and are not read.
//!
//! A walk keeps every failure it meets, up to `MOST`, in the order of the keywords below: the value's own type, then what the schema fixes in
//! the value itself, then its properties, then what the schema takes in from elsewhere (`allOf`, `$ref`, `then`) and last its unions. The first is what
//! is told. The count is what a union weighs its variants by, to say which variant was the nearest to what the value was meant to be.

use serde_json::Value;
use std::cell::Cell;

/// How many failures one walk keeps.
const MOST: usize = 16;
/// How deep a walk goes before it stops (counting each `$ref`, `allOf` and variant it enters): a schema that points at itself with nothing in
/// between must not run for ever. A value that is deeper than this is not looked at below it.
const DEEPEST: usize = 200;
/// How many characters of a string are said back in a failure.
const SAID: usize = 24;

/// The keywords that a walk reads (only the tests ask: they prove that the two copies of the schema use no other).
#[cfg(test)]
pub(crate) const HANDLED: &[&str] = &[
    "$ref", "type", "const", "enum", "minimum", "maximum", "minLength", "minItems", "required", "properties", "additionalProperties", "items", "allOf",
    "anyOf", "oneOf", "not", "if", "then",
];

/// The keywords that the schema has and a walk does not read: notes for a person, hints for the code that makes readers, and one
/// (`unevaluatedProperties: true`) that says what is the default.
#[cfg(test)]
pub(crate) const ANNOTATIONS: &[&str] = &[
    "$schema", "$defs", "title", "description", "default", "format", "discriminator", "unevaluatedProperties", "x-side", "x-method", "x-docs-ignore",
    "x-deserialize-default-on-error", "x-deserialize-default-on-null", "x-deserialize-skip-invalid-items",
];

/// One step of the way to a place in a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Seg {
    Key(String),
    Index(usize),
}

/// One way in which a value does not fit: where it is, and what the schema wants there.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fail {
    pub(crate) at: Vec<Seg>,
    pub(crate) why: String,
    /// What a `const` wanted, when that is what failed: a union of variants that are told apart by a tag says that the tag is none of theirs.
    tag: Option<Box<Value>>,
    /// Whether it is the failure of a union (none of its variants fits), which an outer union does not wrap again.
    union: bool,
}

impl Fail {
    fn new(at: &[Seg], why: String) -> Fail {
        Fail { at: at.to_vec(), why, tag: None, union: false }
    }

    /// The failure with its place, from the name of the root (`params`, `result`): `params.mcpServers[0].type: wants "http", got "x"`.
    pub(crate) fn told(&self, root: &str) -> String {
        format!("{}: {}", place(root, &self.at), self.why)
    }
}

/// A place as a person writes it: the root, then each key after a dot and each index in brackets.
pub(crate) fn place(root: &str, at: &[Seg]) -> String {
    let mut text = root.to_string();
    for seg in at {
        match seg {
            Seg::Key(key) => {
                text.push('.');
                text.push_str(key);
            }
            Seg::Index(index) => text.push_str(&format!("[{index}]")),
        }
    }
    text
}

/// What a value is, for the words of a failure: a scalar is said as it is (a string is cut), the rest by what it is.
pub(crate) fn describe(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => {
            let head = crate::graphemes::head(text, SAID);
            if head.len() < text.len() { format!("{:?}", format!("{head}\u{2026}")) } else { format!("{text:?}") }
        }
        Value::Array(items) => format!("an array of {}", items.len()),
        Value::Object(_) => "an object".to_string(),
    }
}

fn a_type(name: &str) -> &'static str {
    match name {
        "object" => "an object",
        "array" => "an array",
        "string" => "a string",
        "boolean" => "a boolean",
        "null" => "null",
        "number" => "a number",
        "integer" => "an integer",
        _ => "something else",
    }
}

fn type_fits(name: &str, value: &Value) -> bool {
    match name {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "number" => value.is_number(),
        "integer" => value.is_i64() || value.is_u64() || value.as_f64().is_some_and(|number| number.is_finite() && number.fract() == 0.0),
        // A type that this walk does not know is not a reason to refuse.
        _ => true,
    }
}

/// A list of words with an `or` before the last: `"a", "b" or "c"`.
fn one_of(values: &[&Value]) -> String {
    let words: Vec<String> = values.iter().map(|value| describe(value)).collect();
    match words.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

fn ordinal(n: usize) -> String {
    let n = n + 1;
    let ending = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{ending}")
}

/// The tags of a variant: the properties it fixes to one value (`type: "boolean"`), which is how its siblings are told from it.
fn tags_of(variant: &Value) -> Vec<(&str, &Value)> {
    let Some(properties) = variant.get("properties").and_then(Value::as_object) else {
        return Vec::new();
    };
    properties.iter().filter_map(|(key, schema)| schema.get("const").map(|wanted| (key.as_str(), wanted))).collect()
}

/// A place inside a value, read from the place of the value that holds it.
fn value_at<'v>(value: &'v Value, below: &[Seg]) -> Option<&'v Value> {
    below.iter().try_fold(value, |here, seg| match seg {
        Seg::Key(key) => here.get(key),
        Seg::Index(index) => here.get(*index),
    })
}

/// The walker: a schema document to read `$ref`s in.
pub(crate) struct Walker<'a> {
    root: &'a Value,
    /// How many schemas the walk is inside of now (see `DEEPEST`).
    depth: Cell<usize>,
}

impl<'a> Walker<'a> {
    pub(crate) fn new(root: &'a Value) -> Walker<'a> {
        Walker { root, depth: Cell::new(0) }
    }

    /// The first way in which `value` does not fit `schema`, if there is one.
    pub(crate) fn fits(&self, schema: &Value, value: &Value) -> Result<(), Fail> {
        let mut out = Vec::new();
        self.walk(schema, value, &mut Vec::new(), &mut out);
        match out.into_iter().next() {
            Some(first) => Err(first),
            None => Ok(()),
        }
    }

    fn resolve(&self, reference: &str) -> Option<&Value> {
        self.root.get("$defs")?.get(reference.strip_prefix("#/$defs/")?)
    }

    fn walk(&self, schema: &Value, value: &Value, at: &mut Vec<Seg>, out: &mut Vec<Fail>) {
        if out.len() >= MOST || self.depth.get() >= DEEPEST {
            return;
        }
        self.depth.set(self.depth.get() + 1);
        self.step(schema, value, at, out);
        self.depth.set(self.depth.get() - 1);
    }

    fn step(&self, schema: &Value, value: &Value, at: &mut Vec<Seg>, out: &mut Vec<Fail>) {
        let Some(schema) = schema.as_object() else {
            if schema == &Value::Bool(false) {
                out.push(Fail::new(at, "wants nothing here".to_string()));
            }
            return;
        };
        if let Some(wanted) = schema.get("type") {
            let names: Vec<&str> = match wanted {
                Value::String(name) => vec![name.as_str()],
                Value::Array(names) => names.iter().filter_map(Value::as_str).collect(),
                _ => Vec::new(),
            };
            if !names.is_empty() && !names.iter().any(|name| type_fits(name, value)) {
                let phrases: Vec<&str> = names.iter().map(|name| a_type(name)).collect();
                out.push(Fail::new(at, format!("wants {}, got {}", phrases.join(" or "), describe(value))));
                // What the shape keywords would add is only the same thing again.
                return;
            }
        }
        if let Some(wanted) = schema.get("const")
            && wanted != value
        {
            out.push(Fail { at: at.clone(), why: format!("wants {}, got {}", describe(wanted), describe(value)), tag: Some(Box::new(wanted.clone())), union: false });
        }
        if let Some(allowed) = schema.get("enum").and_then(Value::as_array)
            && !allowed.contains(value)
        {
            let shown: Vec<&Value> = allowed.iter().take(8).collect();
            let more = if allowed.len() > 8 { ", and more" } else { "" };
            out.push(Fail::new(at, format!("wants one of {}{more}, got {}", one_of(&shown), describe(value))));
        }
        if let Some(number) = value.as_f64() {
            if let Some(least) = schema.get("minimum").and_then(Value::as_f64)
                && number < least
            {
                out.push(Fail::new(at, format!("wants at least {least}, got {}", describe(value))));
            }
            if let Some(most) = schema.get("maximum").and_then(Value::as_f64)
                && number > most
            {
                out.push(Fail::new(at, format!("wants at most {most}, got {}", describe(value))));
            }
        }
        if let (Some(text), Some(least)) = (value.as_str(), schema.get("minLength").and_then(Value::as_u64))
            && (text.chars().count() as u64) < least
        {
            out.push(Fail::new(at, format!("wants at least {least} characters, got {}", text.chars().count())));
        }
        if let (Some(list), Some(least)) = (value.as_array(), schema.get("minItems").and_then(Value::as_u64))
            && (list.len() as u64) < least
        {
            let noun = if least == 1 { "item" } else { "items" };
            out.push(Fail::new(at, format!("wants at least {least} {noun}, got {}", list.len())));
        }
        if let Some(object) = value.as_object() {
            let properties = schema.get("properties").and_then(Value::as_object);
            if let Some(properties) = properties {
                for (key, part) in properties {
                    if let Some(found) = object.get(key) {
                        at.push(Seg::Key(key.clone()));
                        self.walk(part, found, at, out);
                        at.pop();
                    }
                }
            }
            if let Some(required) = schema.get("required").and_then(Value::as_array) {
                for key in required.iter().filter_map(Value::as_str).filter(|key| !object.contains_key(*key)) {
                    out.push(Fail::new(at, format!("wants {key:?}")));
                }
            }
            match schema.get("additionalProperties") {
                Some(Value::Bool(false)) => {
                    for key in object.keys().filter(|key| !properties.is_some_and(|known| known.contains_key(*key))) {
                        out.push(Fail::new(at, format!("has {key:?}, which it does not take")));
                    }
                }
                Some(rest @ Value::Object(_)) => {
                    for (key, found) in object.iter().filter(|(key, _)| !properties.is_some_and(|known| known.contains_key(*key))) {
                        at.push(Seg::Key(key.clone()));
                        self.walk(rest, found, at, out);
                        at.pop();
                    }
                }
                _ => {}
            }
        }
        if let (Some(items), Some(part)) = (value.as_array(), schema.get("items")) {
            for (index, item) in items.iter().enumerate() {
                at.push(Seg::Index(index));
                self.walk(part, item, at, out);
                at.pop();
            }
        }
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            match self.resolve(reference) {
                Some(target) => self.walk(target, value, at, out),
                None => out.push(Fail::new(at, format!("the schema points at {reference}, which it does not have"))),
            }
        }
        if let Some(parts) = schema.get("allOf").and_then(Value::as_array) {
            for part in parts {
                self.walk(part, value, at, out);
            }
        }
        // A value that fits the condition must fit what follows from it, and is told in the schema's own words (`wants "sessionId"`). One that does
        // not fit the condition is not asked, and a `then` with no `if` (or an `if` with no `then`) asks nothing.
        if let (Some(condition), Some(follows)) = (schema.get("if"), schema.get("then")) {
            let mut inside = Vec::new();
            self.walk(condition, value, at, &mut inside);
            if inside.is_empty() {
                self.walk(follows, value, at, out);
            }
        }
        if let Some(variants) = schema.get("anyOf").and_then(Value::as_array) {
            self.union(false, variants, value, at, out);
        }
        if let Some(variants) = schema.get("oneOf").and_then(Value::as_array) {
            self.union(true, variants, value, at, out);
        }
        if let Some(refused) = schema.get("not") {
            let mut inside = Vec::new();
            self.walk(refused, value, at, &mut inside);
            if inside.is_empty() {
                out.push(Fail::new(at, "wants something other than what the named variants take".to_string()));
            }
        }
    }

    /// Whether the value fits one variant (`any`) or exactly one (`only`); and if it fits none, the failure of the variant that is the nearest.
    fn union(&self, only: bool, variants: &[Value], value: &Value, at: &mut Vec<Seg>, out: &mut Vec<Fail>) {
        let mut failed: Vec<(usize, Vec<Fail>)> = Vec::new();
        let mut fits = 0usize;
        for (n, variant) in variants.iter().enumerate() {
            let mut here = Vec::new();
            self.walk(variant, value, at, &mut here);
            if here.is_empty() {
                fits += 1;
                if !only {
                    return;
                }
            } else {
                failed.push((n, here));
            }
        }
        match fits {
            0 if failed.is_empty() => out.push(Fail::new(at, "wants nothing here".to_string())),
            0 => out.push(self.none_fits(variants, &failed, value, at)),
            1 => {}
            _ => out.push(Fail::new(at, format!("more than one of the {} variants fits", variants.len()))),
        }
    }

    fn none_fits(&self, variants: &[Value], failed: &[(usize, Vec<Fail>)], value: &Value, at: &[Seg]) -> Fail {
        // Every variant is told from the others by a tag and the value's tag is none of them: say which tags there are.
        if let Some(tag_place) = failed.first().and_then(|(_, fails)| fails.first()).filter(|fail| fail.tag.is_some()).map(|fail| fail.at.clone())
            && failed.iter().all(|(_, fails)| fails.first().is_some_and(|fail| fail.tag.is_some() && fail.at == tag_place))
        {
            let mut wanted: Vec<&Value> = Vec::new();
            for (_, fails) in failed {
                if let Some(tag) = fails.first().and_then(|fail| fail.tag.as_deref())
                    && !wanted.contains(&tag)
                {
                    wanted.push(tag);
                }
            }
            let got = tag_place.get(at.len()..).and_then(|below| value_at(value, below));
            return Fail::new(&tag_place, format!("wants one of {}, got {}", one_of(&wanted), got.map_or_else(|| "nothing".to_string(), describe)));
        }
        // The variants whose tag the value has are the ones it was meant to be; among them, or among all, the one with the fewest failures.
        let selected = |n: usize| tags_of(&variants[n]).iter().any(|(key, wanted)| value.get(key) == Some(*wanted));
        let (n, fails) = failed.iter().min_by_key(|(n, fails)| (!selected(*n), fails.len(), *n)).expect("a union that fits none has a failed variant");
        let inner = &fails[0];
        // A union inside the variant says its own place and its own variants: wrapping it again only makes the words longer.
        if inner.union {
            return inner.clone();
        }
        let name = self.variant_name(&variants[*n], *n);
        let below = inner.at.get(at.len()..).unwrap_or(&[]);
        let said = if below.is_empty() { format!(" {}", inner.why) } else { format!(": {} {}", place("", below).trim_start_matches('.'), inner.why) };
        Fail { union: true, ..Fail::new(at, format!("none of the {} variants fits: the {name} one{said}", variants.len())) }
    }

    /// What a variant is called in a failure: its title, the tag that fixes it, the name of what it points at, or its place in the list.
    fn variant_name(&self, variant: &Value, n: usize) -> String {
        if let Some(title) = variant.get("title").and_then(Value::as_str) {
            return title.to_string();
        }
        if let Some((_, tag)) = tags_of(variant).first() {
            return tag.as_str().map_or_else(|| tag.to_string(), str::to_string);
        }
        let pointed = variant
            .get("$ref")
            .or_else(|| variant.get("allOf").and_then(Value::as_array).and_then(|parts| parts.first()).and_then(|part| part.get("$ref")))
            .and_then(Value::as_str)
            .and_then(|reference| reference.rsplit('/').next());
        pointed.map_or_else(|| ordinal(n), str::to_string)
    }
}
