//! What crosses between a VM and the program: Luau values to JSON and back, held to a depth, a count of values and a count of bytes.
//!
//! The rules are few and say no where a guess would hide a mistake of the plugin. Numbers are Luau's doubles: a whole number that a double holds exactly comes out as an
//! integer, anything else as a float, and NaN or infinity is refused. A table with the keys 1 to n and nothing else is a list, a table whose keys are all text is an
//! object (its keys in byte order, so that the same table always gives the same document), and an empty table is an empty list, which is the one thing a table cannot
//! say about itself. A table that mixes the two, a list with a hole, a key that is not text or a number, a function, a thread, a userdata and text that is not UTF-8 are
//! refused with the place where they were found. The tables are read raw: no metamethod of the plugin runs while a value is read.
//!
//! JSON `null` comes into the VM as `cursio.null` inside a list and as no entry at all in an object, and as `nil` when it is the whole value; `nil` and `cursio.null`
//! go out as `null`.

use std::fmt::Display;

use mlua::{Error, Lua, Table, Value};
use serde_json::{Map, Number, Value as Json};

/// What a value that crosses may hold.
#[derive(Clone, Debug)]
pub struct DataCaps {
    /// How many tables may sit inside one another.
    pub depth: usize,
    /// How many values in all, a table counting as one and each of its entries as one more.
    pub values: usize,
    /// How many bytes of text in all, the keys of objects included.
    pub bytes: usize,
}

impl Default for DataCaps {
    fn default() -> Self {
        DataCaps { depth: 32, values: 20_000, bytes: 1 << 20 }
    }
}

/// Why a value did not cross: it is not the kind of data that crosses (the text names the place), or the engine failed on the way (out of memory).
pub(super) enum Refused {
    Data(String),
    Engine(Error),
}

impl From<Error> for Refused {
    fn from(error: Error) -> Self {
        Refused::Engine(error)
    }
}

impl Refused {
    /// As an error that a Lua caller of `what` sees.
    pub(super) fn into_error(self, what: &str) -> Error {
        match self {
            Refused::Data(why) => Error::runtime(format!("{what}: {why}")),
            Refused::Engine(error) => error,
        }
    }
}

/// One step of the way to a value, for the text of a refusal.
enum Step {
    Key(String),
    At(usize),
}

fn place(path: &[Step]) -> String {
    let mut out = String::from("value");
    for step in path {
        match step {
            Step::Key(key) => {
                out.push('.');
                out.push_str(crate::graphemes::head(key, 40));
            }
            Step::At(index) => out.push_str(&format!("[{index}]")),
        }
    }
    out
}

/// A whole number that a double holds without loss.
const EXACT: f64 = 9_007_199_254_740_992.0;

/// The JSON of a Luau value.
pub(super) fn to_json(value: &Value, caps: &DataCaps) -> Result<Json, Refused> {
    Out { caps, values: 0, bytes: 0, path: Vec::new() }.value(value, 0)
}

struct Out<'a> {
    caps: &'a DataCaps,
    values: usize,
    bytes: usize,
    path: Vec<Step>,
}

impl Out<'_> {
    fn refuse(&self, why: impl Display) -> Refused {
        Refused::Data(format!("{}: {why}", place(&self.path)))
    }

    fn count(&mut self, more: usize) -> Result<(), Refused> {
        self.values = self.values.saturating_add(more);
        if self.values > self.caps.values {
            return Err(self.refuse(format!("more than {} values", self.caps.values)));
        }
        Ok(())
    }

    fn spend(&mut self, bytes: usize) -> Result<(), Refused> {
        self.bytes = self.bytes.saturating_add(bytes);
        if self.bytes > self.caps.bytes {
            return Err(self.refuse(format!("more than {} bytes of text", self.caps.bytes)));
        }
        Ok(())
    }

    fn value(&mut self, value: &Value, depth: usize) -> Result<Json, Refused> {
        self.count(1)?;
        match value {
            Value::Nil => Ok(Json::Null),
            Value::Boolean(flag) => Ok(Json::Bool(*flag)),
            Value::Integer(number) => self.number(*number as f64),
            Value::Number(number) => self.number(*number),
            Value::String(text) => {
                let text = text.to_str().map_err(|_| self.refuse("text that is not UTF-8"))?;
                self.spend(text.len())?;
                Ok(Json::String(text.to_string()))
            }
            Value::Table(table) => self.table(table, depth),
            Value::LightUserData(pointer) if pointer.0.is_null() => Ok(Json::Null),
            other => Err(self.refuse(format!("a {} cannot be sent", other.type_name()))),
        }
    }

    fn number(&self, number: f64) -> Result<Json, Refused> {
        if number.fract() == 0.0 && number.abs() <= EXACT {
            return Ok(Json::from(number as i64));
        }
        Number::from_f64(number).map(Json::Number).ok_or_else(|| self.refuse("a number that is not finite"))
    }

    fn table(&mut self, table: &Table, depth: usize) -> Result<Json, Refused> {
        if depth >= self.caps.depth {
            return Err(self.refuse(format!("tables nested deeper than {} (a table that holds itself?)", self.caps.depth)));
        }
        let mut listed: Vec<(i64, Value)> = Vec::new();
        let mut named: Vec<(String, Value)> = Vec::new();
        let mut seen = 0usize;
        for pair in table.pairs::<Value, Value>() {
            let (key, value) = pair?;
            seen += 1;
            if self.values.saturating_add(seen) > self.caps.values {
                return Err(self.refuse(format!("more than {} values", self.caps.values)));
            }
            let index = match &key {
                Value::Integer(index) => Some(*index as f64),
                Value::Number(index) => Some(*index),
                _ => None,
            };
            if let Some(index) = index {
                if index.fract() != 0.0 || index.abs() > EXACT {
                    return Err(self.refuse("a key that is not a whole number"));
                }
                listed.push((index as i64, value));
                continue;
            }
            match key {
                Value::String(key) => {
                    let key = key.to_str().map_err(|_| self.refuse("a key that is not UTF-8"))?;
                    self.spend(key.len())?;
                    named.push((key.to_string(), value));
                }
                other => return Err(self.refuse(format!("a key that is a {}", other.type_name()))),
            }
        }
        if !listed.is_empty() && !named.is_empty() {
            return Err(self.refuse("a table that has both list items and named entries"));
        }
        if named.is_empty() {
            listed.sort_by_key(|(index, _)| *index);
            let mut items = Vec::with_capacity(listed.len());
            for (at, (index, value)) in listed.iter().enumerate() {
                if *index != at as i64 + 1 {
                    return Err(self.refuse(format!("a list with a hole: item {} is missing", at + 1)));
                }
                self.path.push(Step::At(at + 1));
                let item = self.value(value, depth + 1);
                self.path.pop();
                items.push(item?);
            }
            return Ok(Json::Array(items));
        }
        named.sort_by(|left, right| left.0.cmp(&right.0));
        let mut object = Map::new();
        for (key, value) in named {
            self.path.push(Step::Key(key.clone()));
            let item = self.value(&value, depth + 1);
            self.path.pop();
            object.insert(key, item?);
        }
        Ok(Json::Object(object))
    }
}

/// The Luau value of a JSON document. `null` as the whole document is `nil`.
pub(super) fn from_json(lua: &Lua, json: &Json, caps: &DataCaps) -> Result<Value, Refused> {
    match json {
        Json::Null => Ok(Value::Nil),
        other => In { lua, caps, values: 0, bytes: 0, path: Vec::new() }.value(other, 0),
    }
}

struct In<'a> {
    lua: &'a Lua,
    caps: &'a DataCaps,
    values: usize,
    bytes: usize,
    path: Vec<Step>,
}

impl In<'_> {
    fn refuse(&self, why: impl Display) -> Refused {
        Refused::Data(format!("{}: {why}", place(&self.path)))
    }

    fn count(&mut self) -> Result<(), Refused> {
        self.values = self.values.saturating_add(1);
        if self.values > self.caps.values {
            return Err(self.refuse(format!("more than {} values", self.caps.values)));
        }
        Ok(())
    }

    fn spend(&mut self, bytes: usize) -> Result<(), Refused> {
        self.bytes = self.bytes.saturating_add(bytes);
        if self.bytes > self.caps.bytes {
            return Err(self.refuse(format!("more than {} bytes of text", self.caps.bytes)));
        }
        Ok(())
    }

    fn value(&mut self, json: &Json, depth: usize) -> Result<Value, Refused> {
        self.count()?;
        Ok(match json {
            Json::Null => Value::NULL,
            Json::Bool(flag) => Value::Boolean(*flag),
            Json::Number(number) => Value::Number(number.as_f64().unwrap_or(f64::NAN)),
            Json::String(text) => {
                self.spend(text.len())?;
                Value::String(self.lua.create_string(text)?)
            }
            Json::Array(items) => {
                self.deeper(depth)?;
                let table = self.lua.create_table_with_capacity(items.len(), 0)?;
                for (at, item) in items.iter().enumerate() {
                    self.path.push(Step::At(at + 1));
                    let value = self.value(item, depth + 1);
                    self.path.pop();
                    table.raw_set(at + 1, value?)?;
                }
                Value::Table(table)
            }
            Json::Object(entries) => {
                self.deeper(depth)?;
                let table = self.lua.create_table_with_capacity(0, entries.len())?;
                for (key, item) in entries {
                    if item.is_null() {
                        continue;
                    }
                    self.spend(key.len())?;
                    self.path.push(Step::Key(key.clone()));
                    let value = self.value(item, depth + 1);
                    self.path.pop();
                    table.raw_set(key.as_str(), value?)?;
                }
                Value::Table(table)
            }
        })
    }

    fn deeper(&self, depth: usize) -> Result<(), Refused> {
        if depth >= self.caps.depth {
            return Err(self.refuse(format!("tables nested deeper than {}", self.caps.depth)));
        }
        Ok(())
    }
}
