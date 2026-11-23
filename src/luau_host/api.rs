//! The calls that a plugin of Luau code makes to the host, as the functions of the table `cursio`.
//!
//! A plugin that is a program makes them as JSON-RPC (`ui.place.set`, `ui.panel.set`, ...), and the host reads each into a `HostCall` (`HostCall::from_rpc`) and answers it
//! at its door. The plugin that is code in the window makes the very same calls with the very same words: `cursio.place{ place = "pane.chip", data = { text = "3 open" } }` is
//! `ui.place.set`, and `cursio.panel{ panel = "board", doc = ui.col{ ... } }` is `ui.panel.set` (with no `doc` it is `ui.panel.close`: a panel and a place are taken away by
//! saying nothing in them). Each is read by `from_rpc` as a program's call is, so a mistake in a call is told in the same words, and each goes to the one `Door`, which
//! answers as the host answers a program: the permission that a place asks, the ten a second, the panel that has to be declared are the door's, and so are the same for both
//! kinds of plugin.
//!
//! Every function of `cursio` is made by `bound`, which is the only code here that holds the door and the only way to it, so a function that is added to the table cannot go round
//! the door's checks. A refusal is the Lua error `NAME: code: words` (`told::Told`), with the code one of the protocol's (`plugin_proto::ERR_*`) and the words the door's own.
//!
//! What a call waits for is the door's answer, on the VM's thread, where no deadline can stop it: a door must answer at once (hand the call on and say that it was taken).

use std::sync::Arc;

use serde_json::Value as Json;

use crate::plugin_host::Budgets;
use crate::plugin_proto::{ERR_BAD_PARAMS, HostCall};

use super::told::{self, Told};
use super::{Limits, Native, document};

/// Where the calls of a plugin end up: the host's own answer to a call, as it gives it to a program. `Ok` is the result that the plugin gets back, `Err` is the code and the words
/// of a refusal, as `HostBackend::handle_call` and the engine word them.
pub trait Door: Send + Sync + 'static {
    fn call(&self, call: HostCall) -> Result<Json, (String, String)>;
}

/// The functions of `cursio` that a plugin gets: `place` and `panel`.
pub fn natives(door: Arc<dyn Door>) -> Vec<Native> {
    vec![bound(door.clone(), "place", place), bound(door, "panel", panel)]
}

/// What a VM of a plugin is held to: what a program is held to (the time of a call and its memory, `Budgets`) and room for a document to cross (`document::caps`), because a
/// document is the largest value there is: it is the argument of `cursio.panel` and may be the answer of a function that the host calls. The caps are the VM's and not a
/// function's, so that a document is read in the same room wherever it crosses; the budget that a panel is held to (`tsp::panel`) is checked after it has crossed, in its own words.
pub fn limits(budgets: &Budgets) -> Limits {
    Limits {
        memory: usize::try_from(budgets.max_rss_bytes).unwrap_or(usize::MAX),
        call: budgets.call_timeout,
        data: document::caps(),
        ..Limits::default()
    }
}

/// The call a function of `cursio` makes: the name of the method of the protocol and its parameters, or why the plugin's argument is not one.
type Shape = fn(Json) -> Result<(&'static str, Json), Told>;

/// A function of `cursio`, made so that its only way out is the door: the plugin's argument is shaped into a call of the protocol (`shape`), read as a program's call is, and
/// given to the door, whose answer or refusal is the function's.
fn bound(door: Arc<dyn Door>, name: &'static str, shape: Shape) -> Native {
    Native::new(name, move |argument| {
        let (method, params) = shape(argument).map_err(|told| told.to_string())?;
        let call = HostCall::from_rpc(method, &params).map_err(|refusal| told::of_door(refusal).to_string())?;
        door.call(call).map_err(|refusal| told::of_door(refusal).to_string())
    })
}

/// `cursio.place{ place, data }`: the plugin fills a place of the window, or takes what it put there away with no `data`.
fn place(argument: Json) -> Result<(&'static str, Json), Told> {
    Ok(("ui.place.set", argument))
}

/// `cursio.panel{ panel, doc, title }`: the plugin gives a panel its document, which is finished first (`document::finish`) so that the budget and a document that is not one
/// are the plugin's error at the call, and not a log line of the host's some time later. With no `doc` the plugin takes the panel's document away.
fn panel(argument: Json) -> Result<(&'static str, Json), Told> {
    let Json::Object(mut fields) = argument else {
        return Err(Told::new(ERR_BAD_PARAMS, "cursio.panel takes a table: { panel = \"name\", doc = ui.col{ ... } }"));
    };
    match fields.remove("doc") {
        None | Some(Json::Null) => Ok(("ui.panel.close", Json::Object(fields))),
        Some(doc) => {
            fields.insert("doc".to_string(), document::finish(doc)?);
            Ok(("ui.panel.set", Json::Object(fields)))
        }
    }
}
