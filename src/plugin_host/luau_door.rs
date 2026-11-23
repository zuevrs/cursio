//! The door that the Luau code of a folder under check is given (b2709): the engine's own answer to a call of `cursio.place` or `cursio.panel`.
//!
//! A check of a plugin's folder (`plugin_check`) runs its code with no window behind it, and a call must still be answered as the window's engine answers it: the permission that a place asks, the
//! ten a second, the panel that has to be declared, a chip that is not one. So the code is given a door that is the engine itself. A call is handed to `handle_local_call`, which is how the engine
//! answers a program's line, and what the engine would tell the windows and its log is kept in the order it came (`Heard`), for the check to read back. Nothing is sent to a window and nothing
//! is written: the pictures that a chip or a panel holds are kept in a folder of the check's own (`PluginSlot::kept`).

use std::sync::{MutexGuard, PoisonError};

use super::*;
use crate::luau_host::api::Door;

/// What the engine did about the calls of the code, in order.
#[derive(Default)]
pub(crate) struct Heard {
    /// What the windows would be told, and what the plugin's log would say.
    pub effects: Vec<EngineEffect>,
    /// Each call that the engine refused, with the code and the words that the code was answered with.
    pub refused: Vec<Refused>,
}

/// A call that the engine did not take.
pub(crate) struct Refused {
    /// The call, as the code made it: `cursio.place pane.chip`.
    pub call: String,
    pub code: String,
    pub words: String,
}

/// An engine with one plugin in it, as the door of that plugin's code.
pub(crate) struct EngineDoor {
    id: String,
    engine: Mutex<Engine>,
    heard: Mutex<Heard>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How a call is named in a line that says it was refused.
fn named(call: &HostCall) -> String {
    match call {
        HostCall::UiPlaceSet { place, .. } => format!("cursio.place `{}`", shown(place, 40)),
        HostCall::UiPanelSet { id, .. } | HostCall::UiPanelClose { id } => format!("cursio.panel `{}`", shown(id, 40)),
        _ => "a call".to_string(),
    }
}

impl EngineDoor {
    /// The door of the plugin `id`, which is in `engine`. Its pictures are kept in `pictures`, which is made when there is one to keep.
    pub(crate) fn new(mut engine: Engine, id: &str, pictures: &Path) -> EngineDoor {
        if let Some(slot) = engine.slots.get_mut(id) {
            slot.kept = Some(pictures.to_path_buf());
        }
        EngineDoor { id: id.to_string(), engine: Mutex::new(engine), heard: Mutex::new(Heard::default()) }
    }

    /// What the engine has done since the code began, once everything that waited for its turn (a chip or a document that came within a tenth of a second of the one before) has had it.
    pub(crate) fn hear(&self) -> Heard {
        let later = Instant::now() + PLACE_HOLD.max(tsp::panel::PANEL_HOLD) * 2;
        let flushed = locked(&self.engine).tick(later);
        let mut heard = locked(&self.heard);
        heard.effects.extend(flushed);
        std::mem::take(&mut *heard)
    }
}

impl Door for EngineDoor {
    fn call(&self, call: HostCall) -> Result<Value, (String, String)> {
        let mut effects = Vec::new();
        let answer = locked(&self.engine).handle_local_call(&self.id, 0, Some(json!(1)), &call, Instant::now(), &mut effects);
        let outcome = match answer.flatten().map(|line| RpcFrame::parse_line(&line)) {
            Some(Ok(RpcFrame::Response(RpcResponse { error: Some(error), .. }))) => Err((error.code, error.message)),
            Some(Ok(RpcFrame::Response(RpcResponse { result, .. }))) => Ok(result.unwrap_or(Value::Null)),
            _ => Err((ERR_REFUSED.to_string(), "the host has no answer to give to this call".to_string())),
        };
        let mut heard = locked(&self.heard);
        heard.effects.extend(effects);
        if let Err((code, words)) = &outcome {
            heard.refused.push(Refused { call: named(&call), code: code.clone(), words: words.clone() });
        }
        outcome
    }
}
