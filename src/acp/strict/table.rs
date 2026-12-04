//! The schema documents and what a method is checked against (`strict`, fix135 `s1`).
//!
//! There are two copies of the schema of the Agent Client Protocol that are read (version 1, from the SDK 2.12.0; the copies of the SDK 2.6.0, and
//! of the SDK 2.1.0 that `claude-agent-acp` 0.99.0 ships, stay beside them, unread), kept in
//! `src/acp/schema/`: the STABLE one, and the UNSTABLE one that adds the methods and fields that are not settled yet (`session/fork`,
//! `providers/*`, `mcp/message`). A method is checked against the stable one first. One that only the unstable one has is checked against that,
//! and the verdict says it needs the unstable schema: an agent that was not told to speak it answers that it has no such method.
//!
//! A method that neither copy has is the agent's own (`cursor/ask_question`, `omp/goal`) and is passed through, unless it stands in a name
//! that the protocol owns (`session/promt` is a slip, not an extension): `EXTENSIONS` is the one table of the ones that are known, each with its
//! reason.

use super::walk::{Fail, Walker};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The stable schema, as the SDK ships it.
const STABLE: &str = include_str!("../schema/v1.schema.sdk-2.12.0.json");
/// The same with the methods and the fields that are not settled.
const UNSTABLE: &str = include_str!("../schema/v1.schema.unstable.sdk-2.12.0.json");

/// What a message is, in the schema's own sorting: a request that is answered, the answer, or a notice that is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Request,
    Response,
    Notification,
}

impl Kind {
    /// The name of the root of what is checked, as a failure's place begins: the parameters of a request or notice, the result of an answer.
    fn root(self) -> &'static str {
        match self {
            Kind::Request | Kind::Notification => "params",
            Kind::Response => "result",
        }
    }
}

/// What a check says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// It fits the stable schema.
    Valid,
    /// It fits the unstable schema and not the stable one: an agent that does not speak the unstable one has no such method.
    Unstable,
    /// No schema has the method: it is the agent's own, and is passed through.
    Extension,
    /// It does not fit, and why, in the words of the first failure: `params: none of the 2 variants fits: the boolean one wants "type"`.
    Invalid(String),
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Verdict::Valid => f.write_str("valid"),
            Verdict::Unstable => f.write_str("needs the unstable schema"),
            Verdict::Extension => f.write_str("extension"),
            Verdict::Invalid(why) => f.write_str(why),
        }
    }
}

/// One copy of the schema, with the definition that each method has for a request, an answer and a notice.
pub(crate) struct Doc {
    root: Value,
    names: HashMap<(String, Kind), String>,
}

impl Doc {
    fn read(text: &str) -> Doc {
        let root: Value = serde_json::from_str(text).expect("the copy of the schema is JSON");
        let mut names = HashMap::new();
        if let Some(defs) = root.get("$defs").and_then(Value::as_object) {
            for (name, def) in defs {
                let Some(method) = def.get("x-method").and_then(Value::as_str) else { continue };
                let kind = if name.ends_with("Request") {
                    Kind::Request
                } else if name.ends_with("Response") {
                    Kind::Response
                } else if name.ends_with("Notification") {
                    Kind::Notification
                } else {
                    continue;
                };
                names.insert((method.to_string(), kind), name.clone());
            }
        }
        Doc { root, names }
    }

    /// The schema document as a value: the walk of a test reads it too.
    #[cfg(test)]
    pub(crate) fn root(&self) -> &Value {
        &self.root
    }

    /// Whether the document has the method at all, as any of the three.
    fn knows(&self, method: &str) -> bool {
        [Kind::Request, Kind::Response, Kind::Notification].iter().any(|kind| self.names.contains_key(&(method.to_string(), *kind)))
    }

    /// The methods of the document, each once, sorted.
    #[cfg(test)]
    pub(crate) fn methods(&self) -> Vec<String> {
        let mut all: Vec<String> = self.names.keys().map(|(method, _)| method.clone()).collect();
        all.sort();
        all.dedup();
        all
    }

    fn def(&self, method: &str, kind: Kind) -> Option<&Value> {
        let name = self.names.get(&(method.to_string(), kind))?;
        self.root.get("$defs")?.get(name)
    }

    fn fits(&self, method: &str, kind: Kind, payload: &Value) -> Option<Result<(), Fail>> {
        let def = self.def(method, kind)?;
        Some(Walker::new(&self.root).fits(def, payload))
    }

    /// Whether `payload` fits a definition of the document by its name, as an error does (`Error`).
    fn fits_def(&self, name: &str, payload: &Value) -> Result<(), Fail> {
        match self.root.get("$defs").and_then(|defs| defs.get(name)) {
            Some(def) => Walker::new(&self.root).fits(def, payload),
            None => Ok(()),
        }
    }
}

/// The stable copy.
pub(crate) fn stable() -> &'static Doc {
    static DOC: OnceLock<Doc> = OnceLock::new();
    DOC.get_or_init(|| Doc::read(STABLE))
}

/// The unstable copy.
pub(crate) fn unstable() -> &'static Doc {
    static DOC: OnceLock<Doc> = OnceLock::new();
    DOC.get_or_init(|| Doc::read(UNSTABLE))
}

/// The names that the protocol owns: a method that stands in one of them and is in no copy of the schema is a slip.
const PROTOCOL_NAMES: &[&str] =
    &["initialize", "authenticate", "auth/", "logout", "session/", "fs/", "terminal/", "elicitation/", "providers/", "proxy/", "mcp/", "$/"];

/// The methods that no copy of the schema has and that Cursio says or hears of agents that have them, each with why. A method of an
/// agent's own name (`cursor/`, `omp/`) needs no row to pass; a row says what it is for, and keeps a slip from passing as one.
pub(crate) const EXTENSIONS: &[(&str, &str)] = &[(
    "session/set_model",
    "an older way to choose a model, which some agents still take: their answer to a new session lists the models and they have no model setting; \
     the current schema makes the model a setting, so no copy of it has this method (the engine sends it only to such an agent: `engine/session.rs`)",
)];

/// Whether `method` is a known extension, and why.
pub(crate) fn extension_reason(method: &str) -> Option<&'static str> {
    EXTENSIONS.iter().find(|(name, _)| *name == method).map(|(_, why)| *why)
}

fn owned_by_protocol(method: &str) -> bool {
    PROTOCOL_NAMES.iter().any(|name| if name.ends_with('/') { method.starts_with(name) } else { method == *name })
}

/// Checks the parameters of a request, the parameters of a notice, or the result of an answer, for `method`.
pub(crate) fn check(kind: Kind, method: &str, payload: &Value) -> Verdict {
    let (stable, unstable) = (stable(), unstable());
    let told = |fail: Fail| Verdict::Invalid(fail.told(kind.root()));
    match stable.fits(method, kind, payload) {
        Some(Ok(())) => Verdict::Valid,
        Some(Err(fail)) => match unstable.fits(method, kind, payload) {
            Some(Ok(())) => Verdict::Unstable,
            _ => told(fail),
        },
        None => match unstable.fits(method, kind, payload) {
            Some(Ok(())) => Verdict::Unstable,
            Some(Err(fail)) => told(fail),
            None if stable.knows(method) || unstable.knows(method) => Verdict::Invalid(format!("the schema has no {} of this name", kind_word(kind))),
            None if extension_reason(method).is_some() || !owned_by_protocol(method) => Verdict::Extension,
            None => Verdict::Invalid("no schema has this method, and it is not one of the known extensions".to_string()),
        },
    }
}

/// What a message of this kind is called in a failure and in the tally of a run.
pub(crate) fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Request => "request",
        Kind::Response => "answer",
        Kind::Notification => "notice",
    }
}

/// Checks the error of a failed answer (code, message, and what else it carries) against the schema's `Error`.
pub(crate) fn check_error(code: i64, message: &str, data: Option<&Value>) -> Verdict {
    let mut error = serde_json::json!({"code": code, "message": message});
    if let Some(data) = data {
        error["data"] = data.clone();
    }
    match stable().fits_def("Error", &error) {
        Ok(()) => Verdict::Valid,
        Err(fail) => Verdict::Invalid(fail.told("error")),
    }
}

/// Checks that an id is what a request's id may be: a number or a string (the schema's `RequestId` also takes null, which no request has).
pub(crate) fn check_id(id: &Value) -> Verdict {
    match stable().fits_def("RequestId", id) {
        Ok(()) if !id.is_null() => Verdict::Valid,
        Ok(()) => Verdict::Invalid("id: wants a number or a string, got null".to_string()),
        Err(fail) => Verdict::Invalid(fail.told("id")),
    }
}
