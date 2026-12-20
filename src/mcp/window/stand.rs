//! A window that a test lends and takes back. What was asked of it is kept, so that a test can say that a refused call asked it nothing; and the moves of the person (Stop, a new Go) or the end of an
//! endpoint can be made to fall while a call is on its way, as they do when the person takes their time over a step.

use super::{Lent, Lost};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// What the window answers to a call: its words and one picture, made up for the tests (the signature of a PNG, as base64).
pub(crate) fn pictured() -> Value {
    json!({
        "content": [
            {"type": "text", "text": "{\"ok\":true}"},
            {"type": "image", "data": "iVBORw0KGgo=", "mimeType": "image/png"},
        ],
        "isError": false,
    })
}

/// Whether the result of a call carries a picture.
pub(crate) fn has_picture(result: &Value) -> bool {
    result["content"].as_array().is_some_and(|parts| parts.iter().any(|part| part["type"] == "image"))
}

/// The code that a refusal of the tool carries, in the words that the tool's own refusals have.
pub(crate) fn code_of(result: &Value) -> String {
    let words = result["content"][0]["text"].as_str().unwrap_or_default();
    let refusal: Value = serde_json::from_str(words).unwrap_or(Value::Null);
    refusal["evidence"]["code"].as_str().unwrap_or_default().to_string()
}

pub(crate) struct Stand {
    lent: AtomicBool,
    /// How many times a server asked whether a window is lent.
    probes: AtomicUsize,
    /// The arguments of each call that was said to the window.
    asked: Mutex<Vec<Value>>,
    /// What is done once, when the next call is said and before it is answered.
    during: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl std::fmt::Debug for Stand {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Stand")
    }
}

impl Stand {
    /// A window that is lent to the Thread.
    pub(crate) fn lent() -> Arc<Stand> {
        Arc::new(Stand { lent: AtomicBool::new(true), probes: AtomicUsize::new(0), asked: Mutex::new(Vec::new()), during: Mutex::new(None) })
    }

    /// The person lends the window, or takes it back.
    pub(crate) fn lend(&self, lent: bool) {
        self.lent.store(lent, Ordering::SeqCst);
    }

    pub(crate) fn probes(&self) -> usize {
        self.probes.load(Ordering::SeqCst)
    }

    pub(crate) fn asked(&self) -> Vec<Value> {
        self.asked.lock().unwrap().clone()
    }

    /// `run` is done once, when the next call is said to the window and before it is answered.
    pub(crate) fn meanwhile(&self, run: impl FnOnce() + Send + 'static) {
        *self.during.lock().unwrap() = Some(Box::new(run));
    }

    /// The window as a server is given it.
    pub(crate) fn window(self: &Arc<Stand>) -> Arc<dyn Lent> {
        Arc::<Stand>::clone(self)
    }
}

impl Lent for Stand {
    fn is_lent(&self) -> bool {
        self.probes.fetch_add(1, Ordering::SeqCst);
        self.lent.load(Ordering::SeqCst)
    }

    fn call(&self, arguments: &Value, _give_up: &AtomicBool) -> Result<Value, Lost> {
        self.asked.lock().unwrap().push(arguments.clone());
        let run = self.during.lock().unwrap().take();
        if let Some(run) = run {
            run();
        }
        Ok(pictured())
    }
}
