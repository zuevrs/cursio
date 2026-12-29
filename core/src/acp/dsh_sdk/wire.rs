//! The wire of dsh's SDK server (`dsh --profile sdk`): the names of its methods and the lines that are made for it, in one place.
//!
//! The wire is JSON-RPC 2.0, one message to a line, over the program's input and output (a frame with an `id` and a `method` is a request, an `id` alone is an answer and a `method` alone is a
//! notice; a line that is not one is ignored by the server). The facts here are read from the published pages of its packages (`dsh-sdk-protocol` and `dsh-sdk-jsonrpc-server`, 0.2.3-alpha.4: the
//! names of the methods, the parameters of `initialize`, `session/prompt` and `session/resume`, the answers of `approval/request` and `user-question/ask`), and nothing was run: what only a real
//! run can say (the words of `occupied`, how long a start takes, the strings of a route that the program accepts) is left to the real check.
//!
//! The lines for the server are made here by hand and never by `wire::request`: those are checked as ACP, which the SDK wire is not.
//!
//! `session/query` and its notice `session.query.completed` are named here for the commands (`commands.rs`). The request takes what `session/prompt` takes, `{sessionId, contentBlocks, timeZone?}`, and runs the
//! line that is the whole first text block as the program's own command where it names one; the answer for a command is `{kind: "command", execution: {commandId, result: {kind, text}}}` (a result of kind `error` is a
//! refusal) and for any other text `{kind: "prompt", messageId}`, and the notice says `{sessionId, commandId, finalResponse, finishReason}` when the activity that a command began is over. That is the reading of the
//! published types of the two packages (`dsh-sdk-protocol`, `dsh-sdk-jsonrpc-server`); nothing was run. `commands.rs` reads the answer by those names and still reads the likelier names of an older, guessed reading
//! beside them, which a real capture can drop.
//!
//! Not named here, because this bridge never sends or waits for them: `session/wait` and `session/working-directory/get|set` (the folder of a Thread goes in `initialize`).

use super::*;

/// The name that the server answers `initialize` with, which its pages say stays the same for ever (`serverInfo.name`).
#[cfg(any(test, test_support))]
pub(super) const SERVER_NAME: &str = "deepseek-harness-sdk-runtime";

pub(super) const INITIALIZE: &str = "initialize";
pub(super) const PROMPT: &str = "session/prompt";
pub(super) const RESUME: &str = "session/resume";
pub(super) const SHUTDOWN: &str = "shutdown";
/// The request that runs a line as one of the program's own commands where the line names one (`/compact`, `/permission`, `/plan`, `/goal`) and as the person's words where it does not. `session/prompt` has no
/// such reading: it queues the blocks as a message of the person's, whatever they say.
pub(super) const QUERY: &str = "session/query";

/// What the server asks of the client: a decision on an operation, and a question of the agent's.
pub(super) const APPROVAL: &str = "approval/request";
pub(super) const QUESTION: &str = "user-question/ask";
/// What the server tells: the question that no longer waits, the events of every session of the runtime, where the agent as a whole is, and the helpers that it began and ended.
pub(super) const QUESTION_CANCELLED: &str = "user-question.cancelled";
pub(super) const EVENT: &str = "session.event";
pub(super) const STATUS: &str = "session.status";
/// The notice with which the server says that a query is over (what `session/query` was asked).
pub(super) const QUERY_COMPLETED: &str = "session.query.completed";
pub(super) const HELPER_BEGAN: &str = "subagent.started";
pub(super) const HELPER_ENDED: &str = "subagent.finished";

/// The provider route that the server mounts on its own (its pages: "an unowned `deepseek-official` route mounts the DeepSeek adapter, and any other unowned provider fails
/// initialization"), and a model of it that a real session log of dsh names (`deepseek-v4-flash`, in the header of `request/header`). This route has no model to choose from: the
/// strings are ASSUMED to be accepted by the program, and the real check names the ones that are not.
pub(super) const PROVIDER: &str = "deepseek-official";
pub(super) const MODEL: &str = "deepseek-v4-flash";

/// A request for the server, as one line.
pub(super) fn request_line(id: u64, method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

/// The answer to a request of the server, as one line.
pub(super) fn answer_line(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

/// The refusal of a request of the server, as one line (`-32601` is what its own transport answers a method it has no handler for).
pub(super) fn refusal_line(id: &Value, code: i64, message: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()
}

/// The parameters of `initialize`: the folder every session is made in, the route, and the two things the client answers for itself: a decision on an operation (`approvalRequests`) and a
/// question of the agent's (`capabilities.userQuestions`). Without them the server answers both in its own process, where nobody can.
pub(super) fn initialize_params(cwd: &Path, provider: &str, model: &str) -> Value {
    let mut params = json!({
        "provider": provider,
        "model": model,
        "approvalRequests": true,
        "capabilities": {"userQuestions": true},
    });
    // A start that names no folder leaves the server its own, which is the folder that the program was started in.
    if !cwd.as_os_str().is_empty() {
        params["cwd"] = json!(cwd.to_string_lossy());
    }
    params
}

/// The parameters of `session/prompt`: the session, and the blocks of the message as they are (the server takes them as the user message, with their order).
pub(super) fn prompt_params(session: &str, blocks: Vec<Value>) -> Value {
    json!({"sessionId": session, "contentBlocks": blocks})
}

/// The parameters of `session/query`: the session and the line as ONE block of text, the way a message goes in `session/prompt` (`contentBlocks`): the server reads a command from the whole first block.
pub(super) fn query_params(session: &str, line: &str) -> Value {
    prompt_params(session, vec![json!({"type": "text", "text": line})])
}

/// The pictures that the server takes (`SdkEncodedImageBlock`): a raster of these four kinds.
pub(super) fn takes_picture(mime: &str) -> bool {
    matches!(mime, "image/png" | "image/jpeg" | "image/webp" | "image/gif")
}

/// The content blocks of a `session/prompt` of ACP as the server takes them: the words as text, a picture as an encoded image, and a file that the message names (`resource_link`) or holds
/// (`resource`) as the words that say what it is, since the server takes no file but a raster. The second is how many blocks could not be given (a picture of another kind, a block of a
/// kind that is not known), so that the caller can say it and not drop them in silence.
pub(super) fn blocks_of(prompt: &Value) -> (Vec<Value>, usize) {
    let mut blocks = Vec::new();
    let mut left = 0;
    for block in prompt.as_array().into_iter().flatten() {
        match text(block, "type") {
            Some("text") => match text(block, "text") {
                Some(words) if !words.is_empty() => blocks.push(json!({"type": "text", "text": words})),
                _ => {}
            },
            Some("image") => match (text(block, "data"), text(block, "mimeType")) {
                (Some(data), Some(mime)) if takes_picture(mime) && !data.is_empty() => blocks.push(json!({"type": "image", "data": data, "mimeType": mime})),
                _ => left += 1,
            },
            Some("resource_link") => match text(block, "uri").or_else(|| text(block, "name")) {
                Some(uri) => blocks.push(json!({"type": "text", "text": format!("[file: {uri}]")})),
                None => left += 1,
            },
            Some("resource") => {
                let held = block.get("resource");
                let uri = held.and_then(|held| text(held, "uri")).unwrap_or_default();
                match held.and_then(|held| text(held, "text")) {
                    Some(words) if !words.is_empty() => blocks.push(json!({"type": "text", "text": format!("[file: {uri}]\n{words}")})),
                    _ => left += 1,
                }
            }
            _ => left += 1,
        }
    }
    (blocks, left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blocks_of_a_prompt_are_given_as_the_server_takes_them_and_what_is_left_out_is_counted() {
        let prompt = json!([
            {"type": "text", "text": "look at this"},
            {"type": "image", "data": "AAAA", "mimeType": "image/png"},
            {"type": "image", "data": "BBBB", "mimeType": "image/bmp"},
            {"type": "resource_link", "uri": "file:///work/a.rs", "name": "a.rs"},
            {"type": "resource", "resource": {"uri": "file:///work/b.rs", "text": "fn b() {}"}},
            {"type": "audio", "data": "x"},
            {"type": "text", "text": ""},
        ]);
        let (blocks, left) = blocks_of(&prompt);
        assert_eq!(
            blocks,
            [
                json!({"type": "text", "text": "look at this"}),
                json!({"type": "image", "data": "AAAA", "mimeType": "image/png"}),
                json!({"type": "text", "text": "[file: file:///work/a.rs]"}),
                json!({"type": "text", "text": "[file: file:///work/b.rs]\nfn b() {}"}),
            ]
        );
        assert_eq!(left, 2, "a picture of a kind the server does not take, and a block of a kind it does not know");
        assert_eq!(blocks_of(&json!("not blocks")), (Vec::new(), 0));
    }

    #[test]
    fn the_lines_for_the_server_are_json_rpc_and_name_what_the_client_answers_for_itself() {
        let line = request_line(7, INITIALIZE, initialize_params(Path::new("/work/project"), PROVIDER, MODEL));
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!((value["jsonrpc"].as_str(), value["id"].as_u64(), value["method"].as_str()), (Some("2.0"), Some(7), Some("initialize")));
        assert_eq!(value["params"]["approvalRequests"], true);
        assert_eq!(value["params"]["capabilities"]["userQuestions"], true);
        assert_eq!(value["params"]["cwd"], "/work/project");
        let answer: Value = serde_json::from_str(&answer_line(&json!("q1"), json!({"outcome": "rejected"}))).unwrap();
        assert_eq!(answer["id"], "q1", "an answer keeps the id as the server said it");
        let refusal: Value = serde_json::from_str(&refusal_line(&json!(3), -32601, "no such method")).unwrap();
        assert_eq!((refusal["error"]["code"].as_i64(), refusal["id"].as_u64()), (Some(-32601), Some(3)));
    }
}
