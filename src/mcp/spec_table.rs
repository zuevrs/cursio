//! What the Model Context Protocol requires of the words of a server, as a table (`fix135_strict_stand_ins`, s5). An agent's own client checks
//! every answer of `cursio mcp` against the protocol's schema before it reads it, and an answer that does not fit is refused whole: ONE tool
//! with a schema of the wrong kind in `tools/list` hides every tool of Cursio from that agent. So each requirement is written here once, with
//! the words of what it says, and a test runs the table over everything that Cursio's MCP servers say (`tests/spec_shapes.rs`, and the door's
//! own, `mcp_http/tests/spec_shapes.rs`).
//!
//! The rows follow the protocol's `schema.ts` of 2025-06-18 and of 2025-11-25 (they agree on all of these), and the limits that the clients put
//! on top of it: Claude Code puts `mcp__NAME__` in front of a tool's name and the Messages API takes `^[a-zA-Z0-9_-]{1,64}$`, so a name of 51 letters at
//! most is one that every client takes (`NAME_LIMIT`), and the API refuses a schema with `oneOf`, `anyOf` or `allOf` at its root.
//! Only the tests read this table.

use std::collections::HashSet;

use serde_json::Value;

use super::VERSIONS;

/// The most letters a tool's name may have so that every client takes it: the API's 64, less `mcp__cursio__` (13).
pub(crate) const NAME_LIMIT: usize = 51;

/// One requirement: its short name, what it says in words, and whether a value holds to it.
pub(crate) struct Row {
    pub(crate) id: &'static str,
    pub(crate) says: &'static str,
    holds: fn(&Value) -> bool,
}

const fn row(id: &'static str, says: &'static str, holds: fn(&Value) -> bool) -> Row {
    Row { id, says, holds }
}

/// The rows of `rows` that `value` does not hold to, each as `id: what it says`.
pub(crate) fn faults(rows: &[Row], value: &Value) -> Vec<String> {
    rows.iter().filter(|row| !(row.holds)(value)).map(|row| format!("{}: {}", row.id, row.says)).collect()
}

/// A field that need not be there: whether it is not, or is and `holds`.
fn none_or(value: Option<&Value>, holds: impl Fn(&Value) -> bool) -> bool {
    value.is_none_or(holds)
}

fn text_of(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn schema_of(tool: &Value) -> Option<&Value> {
    tool.get("inputSchema")
}

/// Base64 as the protocol's `data` is: the letters of the alphabet, `+`, `/`, at most two `=` at the end, in a whole number of fours.
fn is_base64(data: &str) -> bool {
    let body = data.trim_end_matches('=');
    data.len().is_multiple_of(4)
        && data.len() - body.len() <= 2
        && body.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'/')
}

/// The envelope of an answer (JSON-RPC 2.0), whatever it answers.
pub(crate) const ANSWER: &[Row] = &[
    row("answer-jsonrpc", "an answer says `\"jsonrpc\": \"2.0\"`", |answer| answer.get("jsonrpc").and_then(Value::as_str) == Some("2.0")),
    row("answer-one-of", "an answer has `result` or `error`, one of them and not both", |answer| {
        answer.get("result").is_some() != answer.get("error").is_some()
    }),
    row("answer-id", "an answer to a request has its `id`, a string or a number", |answer| {
        matches!(answer.get("id"), Some(Value::String(_) | Value::Number(_)))
    }),
    row("answer-error", "an `error` is an object with a whole number `code` and a string `message`", |answer| {
        none_or(answer.get("error"), |error| {
            error.get("code").is_some_and(|code| code.is_i64() || code.is_u64()) && error.get("message").is_some_and(Value::is_string)
        })
    }),
];

/// What `initialize` answers (the `result`).
pub(crate) const INITIALIZE: &[Row] = &[
    row("init-version", "`protocolVersion` is a string, one of the versions the server speaks", |result| {
        result.get("protocolVersion").and_then(Value::as_str).is_some_and(|version| VERSIONS.contains(&version))
    }),
    row("init-capabilities", "`capabilities` is an object", |result| result.get("capabilities").is_some_and(Value::is_object)),
    row("init-tools", "`capabilities.tools`, where given, is an object whose `listChanged` is a boolean where given", |result| {
        none_or(result.get("capabilities").and_then(|capabilities| capabilities.get("tools")), |tools| {
            tools.is_object() && none_or(tools.get("listChanged"), Value::is_boolean)
        })
    }),
    row("init-server-info", "`serverInfo` is an object with a `name` that is not empty and a `version`, both strings", |result| {
        result.get("serverInfo").is_some_and(|info| {
            text_of(info, "name").is_some_and(|name| !name.is_empty()) && text_of(info, "version").is_some()
        })
    }),
    row("init-words", "`title` of `serverInfo` and `instructions`, where given, are strings", |result| {
        none_or(result.get("instructions"), Value::is_string)
            && none_or(result.get("serverInfo").and_then(|info| info.get("title")), Value::is_string)
    }),
];

/// One entry of the list that `tools/list` answers.
pub(crate) const TOOL: &[Row] = &[
    row(
        "tool-name",
        "a tool has a `name` of 1 to 51 letters, digits, `_` and `-` (a client puts `mcp__NAME__` before it and the API takes 64 in all)",
        |tool| {
            tool.get("name").and_then(Value::as_str).is_some_and(|name| {
                (1..=NAME_LIMIT).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
            })
        },
    ),
    row("tool-words", "`title` and `description` of a tool, where given, are strings", |tool| {
        none_or(tool.get("title"), Value::is_string) && none_or(tool.get("description"), Value::is_string)
    }),
    row("tool-input-schema", "a tool has an `inputSchema` that is an object whose `type` is `\"object\"`", |tool| {
        schema_of(tool).is_some_and(|schema| schema.is_object() && schema.get("type").and_then(Value::as_str) == Some("object"))
    }),
    row("tool-properties", "`properties` of the schema, where given, is an object and each of its values is an object (the SDK of the protocol checks it)", |tool| {
        none_or(schema_of(tool).and_then(|schema| schema.get("properties")), |properties| {
            properties.as_object().is_some_and(|map| map.values().all(Value::is_object))
        })
    }),
    row("tool-required", "`required` of the schema, where given, is a list of strings", |tool| {
        none_or(schema_of(tool).and_then(|schema| schema.get("required")), |required| {
            required.as_array().is_some_and(|list| list.iter().all(Value::is_string))
        })
    }),
    row("tool-root", "the schema has no `oneOf`, `anyOf` or `allOf` at its root (Anthropic's API refuses the whole request for a tool that has)", |tool| {
        schema_of(tool).is_none_or(|schema| ["oneOf", "anyOf", "allOf"].iter().all(|key| schema.get(*key).is_none()))
    }),
    row("tool-annotations", "`annotations`, where given, is an object whose `title` is a string and whose four hints are booleans", |tool| {
        none_or(tool.get("annotations"), |annotations| {
            annotations.is_object()
                && none_or(annotations.get("title"), Value::is_string)
                && ["readOnlyHint", "destructiveHint", "idempotentHint", "openWorldHint"]
                    .iter()
                    .all(|hint| none_or(annotations.get(*hint), Value::is_boolean))
        })
    }),
    row("tool-output-schema", "`outputSchema`, where given, is an object whose `type` is `\"object\"`", |tool| {
        none_or(tool.get("outputSchema"), |schema| schema.is_object() && schema.get("type").and_then(Value::as_str) == Some("object"))
    }),
];

/// What `tools/list` answers (the `result`), apart from each tool.
pub(crate) const LISTING: &[Row] = &[
    row("list-tools", "`tools` is a list", |result| result.get("tools").is_some_and(Value::is_array)),
    row("list-names", "no two tools have one name", |result| {
        let names: Vec<&str> = result
            .get("tools")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|tool| tool.get("name").and_then(Value::as_str))
            .collect();
        names.iter().collect::<HashSet<_>>().len() == names.len()
    }),
    row("list-cursor", "`nextCursor`, where given, is a string", |result| none_or(result.get("nextCursor"), Value::is_string)),
];

/// One block of the `content` that `tools/call` answers.
pub(crate) const BLOCK: &[Row] = &[
    row("block-type", "a block has a `type`: `text`, `image`, `audio`, `resource_link` or `resource`", |block| {
        matches!(block.get("type").and_then(Value::as_str), Some("text" | "image" | "audio" | "resource_link" | "resource"))
    }),
    row("block-text", "a `text` block has `text`, a string", |block| {
        block.get("type").and_then(Value::as_str) != Some("text") || block.get("text").is_some_and(Value::is_string)
    }),
    row("block-media", "an `image` or `audio` block has `data` in base64 and a `mimeType` of its own kind", |block| {
        let kind = block.get("type").and_then(Value::as_str).unwrap_or_default();
        !matches!(kind, "image" | "audio")
            || (text_of(block, "data").is_some_and(|data| is_base64(&data))
                && text_of(block, "mimeType").is_some_and(|mime| mime.starts_with(&format!("{kind}/"))))
    }),
    row("block-link", "a `resource_link` block has a `uri` and a `name`, both strings", |block| {
        block.get("type").and_then(Value::as_str) != Some("resource_link")
            || (text_of(block, "uri").is_some() && text_of(block, "name").is_some())
    }),
    row("block-resource", "a `resource` block has a `resource` with a `uri` and its `text` or its `blob`, strings", |block| {
        block.get("type").and_then(Value::as_str) != Some("resource")
            || block.get("resource").is_some_and(|resource| {
                text_of(resource, "uri").is_some() && (text_of(resource, "text").is_some() || text_of(resource, "blob").is_some())
            })
    }),
];

/// What `tools/call` answers (the `result`), apart from each block.
pub(crate) const RESULT: &[Row] = &[
    row("result-content", "`content` is a list", |result| result.get("content").is_some_and(Value::is_array)),
    row("result-is-error", "`isError`, where given, is a boolean", |result| none_or(result.get("isError"), Value::is_boolean)),
    row("result-structured", "`structuredContent`, where given, is an object", |result| {
        none_or(result.get("structuredContent"), Value::is_object)
    }),
];

/// Everything that is wrong with one answer to a request that had the id `asked` and the method `method`: the envelope, the id given back, and the
/// answer's own shape for the methods that have one. An answer that is an `error` has nothing more to hold to.
pub(crate) fn answer_faults(method: &str, asked: &Value, answer: &Value) -> Vec<String> {
    let mut found = faults(ANSWER, answer);
    if answer.get("id") != Some(asked) {
        found.push(format!("answer-echo: the request had the id {asked} and the answer has {}", answer.get("id").unwrap_or(&Value::Null)));
    }
    let Some(result) = answer.get("result") else { return found };
    match method {
        "initialize" => found.extend(faults(INITIALIZE, result)),
        "tools/list" => {
            found.extend(faults(LISTING, result));
            for tool in result.get("tools").and_then(Value::as_array).into_iter().flatten() {
                let name = tool.get("name").and_then(Value::as_str).unwrap_or("(no name)");
                found.extend(faults(TOOL, tool).into_iter().map(|fault| format!("{name}: {fault}")));
            }
        }
        "tools/call" => {
            found.extend(faults(RESULT, result));
            for (at, block) in result.get("content").and_then(Value::as_array).into_iter().flatten().enumerate() {
                found.extend(faults(BLOCK, block).into_iter().map(|fault| format!("block {at}: {fault}")));
            }
        }
        _ => {}
    }
    found
}
