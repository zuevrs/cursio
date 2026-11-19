//! The tool that asks the person for a secret (`request_secret`, b2752): what it takes, what it answers, and what it never says.
//!
//! An agent that needs a key or a token that it cannot find calls it with the NAMES of the variables. The person types each value into a hidden line of a
//! card in the Thread, and Cursio writes it into the project's dotenv file (`dotenv`: private, whole or not at all, the other lines kept). The agent is told
//! which names were stored and nothing of the values: not in the result of the call, not in the Thread, not in a transcript, not in an error. A value goes
//! from the card to the file and to nothing else, so the result of this tool has no field that could hold one.
//!
//! Like `ask_user_question` it is listed only by the door that the Thread opens (`mcp_http`), the one way in that leads back to the Thread: `cursio mcp` on
//! its own has no one to ask and never lists it. The call waits for the person; where the client gives a call up after a minute, the question is held as
//! the one of that tool is, and the call is answered with `PENDING` (`call_again`) until the person has answered.

use super::Cancel;
use super::ask::{Asker, Said, optional};
use serde_json::{Value, json};
use std::time::Duration;

/// The name of the tool.
pub const NAME: &str = "request_secret";

/// How many names one call may ask for: a card for each, one after the other, is a long wait for a person.
pub const MOST_NAMES: usize = 8;

/// How long the agent's reason may be, in letters: it is shown over the card.
const MOST_REASON: usize = 240;

/// What a call returns when the person did not give the value: a tool result, not an error, for the person chose it.
const DECLINED: &str = "{\"stored\":[],\"declined\":true,\"note\":\"The person did not give the value, so nothing was stored. Go on without it, or say what you need and why; do not ask again unless they ask you to.\"}";

/// What a call returns when the hold of the door ended and the person has not given the values yet: not an error, for nothing went wrong. The card
/// stays on the person's screen, and the agent is told to call again with the same names.
pub const PENDING: &str = "{\"stored\":[],\"pending\":true,\"call_again\":true,\"note\":\"The person has not given the value yet. Call request_secret again with the same arguments to go on waiting; do not ask anything else meanwhile.\"}";

/// What a call returns when what the person gave did not come whole: the words of why, as the other tools of the door say it.
const NOT_WHOLE: &str = "the values did not come whole, so nothing was stored";

/// What an agent asks for: the names of the variables, why, and the dotenv file they go to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub names: Vec<String>,
    /// The agent's words on what the secrets are for, shown over the card. Empty where it gave none.
    pub reason: String,
    /// The dotenv file of the project's folder: `.env` unless the agent names another that `dotenv::refuses_file` lets by.
    pub file: String,
}

/// The tool, as `tools/list` shows it.
pub fn listed() -> Value {
    json!({
        "name": NAME,
        "title": "Ask for a secret",
        "description": format!(
            "Ask the person for the value of one or more secrets that you need and cannot find (an API key, a token, a password). They type each value \
            into a hidden field of a card in the Thread, and Cursio writes it into the dotenv file {} of the project, which only they can read, keeping \
            the other lines of the file. You are told which names were stored and never the values: never ask for a value in your reply, never print or \
            copy one, and read the variable the way the program does, from its environment or from that file. Give the names as the program expects \
            them. The call waits for the person. Use it for a secret and for nothing else.",
            crate::dotenv::FILE
        ),
        "inputSchema": {
            "type": "object",
            "properties": {
                "names": {
                    "type": "array",
                    "description": format!("The names of the variables, up to {MOST_NAMES}: letters, digits and underscores, such as OPENAI_API_KEY. The person is asked for each in turn."),
                    "minItems": 1,
                    "maxItems": MOST_NAMES,
                    "items": {"type": "string"}
                },
                "reason": {"type": "string", "description": "One sentence on what the secrets are for, shown to the person over the card."},
                "file": {"type": "string", "description": "The dotenv file of the project folder to write them into: .env, or .env.local and the like. Not said, .env."}
            },
            "required": ["names"]
        },
        "annotations": {
            "title": "Ask for a secret",
            "readOnlyHint": false,
            "destructiveHint": false,
            "idempotentHint": true,
            "openWorldHint": false,
        },
    })
}

/// The request that a call carries, or the words of what is wrong with it, said to the agent that made the call. Nothing is cut quietly: what is too long
/// is refused, so that what the person reads is what the agent wrote.
pub fn request_of(arguments: &Value) -> Result<Request, String> {
    let Some(list) = arguments.get("names").and_then(Value::as_array) else {
        return Err("it needs `names`, a list of the variables to ask for, such as [\"OPENAI_API_KEY\"]".to_string());
    };
    if list.is_empty() {
        return Err("it needs at least one name".to_string());
    }
    if list.len() > MOST_NAMES {
        return Err(format!("it takes up to {MOST_NAMES} names at a time, and {} were given", list.len()));
    }
    let mut names: Vec<String> = Vec::new();
    for (at, item) in list.iter().enumerate() {
        let Some(name) = item.as_str().map(str::trim).filter(|name| crate::dotenv::is_name(name)) else {
            return Err(format!(
                "name {} is not a variable name: letters, digits and underscores, not beginning with a digit, up to {} of them",
                at + 1,
                crate::dotenv::MOST_NAME
            ));
        };
        if names.iter().any(|before| before == name) {
            return Err(format!("the name `{name}` is given twice"));
        }
        names.push(name.to_string());
    }
    let reason = optional(arguments.get("reason"), MOST_REASON).ok_or_else(|| format!("`reason` is not words of up to {MOST_REASON} letters"))?;
    let file = match arguments.get("file") {
        None | Some(Value::Null) => crate::dotenv::FILE.to_string(),
        Some(given) => {
            let file = given.as_str().map(str::trim).ok_or("`file` is not a file name")?;
            if let Some(why) = crate::dotenv::refuses_file(file) {
                return Err(format!("`file` is refused: {why}"));
            }
            file.to_string()
        }
    };
    Ok(Request { names, reason, file })
}

/// What two calls have in common when the second is the first asked again: the names and the file, and not the reason, which a model words a little
/// otherwise when it calls again and means the same card.
pub fn held_key(request: &Request) -> String {
    json!([NAME, request.names, request.file]).to_string()
}

/// What the agent is told when the values are stored: which names, and where, and that it is not given them.
fn stored_text(file: &str, names: &[String]) -> String {
    json!({
        "stored": names,
        "file": file,
        "note": "The values are in the file and are not shown to you. Read them the way the program does, from its environment or from that file; do not print them."
    })
    .to_string()
}

/// The call, as the server answers it: the request is read (and refused in words that say what to mend), put to `asker`, and what comes is said as the
/// tool's result. Only names are in it, whatever the person gave.
pub(super) fn call(asker: &dyn Asker, arguments: &Value, cancel: &Cancel, hold: Option<Duration>) -> Value {
    let request = match request_of(arguments) {
        Ok(request) => request,
        Err(words) => return super::said(&format!("{NAME}: {words}"), true),
    };
    match asker.secrets(&request, cancel, hold) {
        Ok(Said::Stored { file, names }) => super::said(&stored_text(&file, &names), false),
        Ok(Said::Skipped) => super::said(DECLINED, false),
        Ok(Said::Pending) => super::said(PENDING, false),
        Ok(Said::Answers(_)) => super::said(&format!("{NAME}: {NOT_WHOLE}"), true),
        Err(words) => super::said(&format!("{NAME}: {words}"), true),
    }
}
