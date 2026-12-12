//! OpenCode 2's Code Mode: instead of one command a call of the tool `execute` runs a piece of code that the model wrote (2.4.5: `return await search({ query: "apply_patch", limit: 10 });`), and
//! the call is given that code as `rawInput.code`. The title of the call is the tool's bare name, which the engine replaces by the command of a call that was given one, so a row said that
//! `execute` ran and nothing of what: the card names the call by the first line of its code, as the engine names a command by its first line.

use crate::vendors::CallWords;

/// The first line of the code that a call of the Code Mode tool was given, where the call is one: it has run (the engine reads it as a command) and was given a text of code and no command.
pub(super) fn first_line<'a>(call: &CallWords<'a>) -> Option<&'a str> {
    if call.kind != "execute" {
        return None;
    }
    let input = call.input?;
    if ["command", "cmd", "commandLine"].iter().any(|key| input.get(key).is_some()) {
        return None;
    }
    input.get("code")?.as_str()?.lines().map(str::trim).find(|line| !line.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn said(kind: &str, input: Option<&Value>) -> Option<String> {
        first_line(&CallWords { title: "execute", kind, meta: None, input, places: None }).map(str::to_string)
    }

    #[test]
    fn the_code_of_a_call_is_named_by_its_first_line_with_anything_in_it() {
        // The real 2.4.5 calls: one line, and three lines of a helper's call.
        let one = json!({"code": "return await search({ query: \"apply_patch\", limit: 10 });"});
        assert_eq!(said("execute", Some(&one)).as_deref(), Some("return await search({ query: \"apply_patch\", limit: 10 });"));
        let three = json!({"code": "const r1 = await search({ query: \"task subagent\", limit: 10 });\nconst r2 = await search({ query: \"spawn agent explore\", limit: 10 });\nreturn { r1, r2 };"});
        assert_eq!(said("execute", Some(&three)).as_deref(), Some("const r1 = await search({ query: \"task subagent\", limit: 10 });"));
        // Lines with nothing in them come first in a code that is set out in a block.
        let block = json!({"code": "\n\n   const files = await list();  \nreturn files;\n"});
        assert_eq!(said("execute", Some(&block)).as_deref(), Some("const files = await list();"));
    }

    #[test]
    fn a_call_that_is_not_the_code_tool_or_has_no_code_yet_is_not_named() {
        // The first telling of the call has nothing that it was given.
        assert_eq!(said("execute", None), None);
        assert_eq!(said("execute", Some(&json!({}))), None);
        // A code with nothing in it, and a code that is not a text.
        assert_eq!(said("execute", Some(&json!({"code": " \n\t\n"}))), None);
        assert_eq!(said("execute", Some(&json!({"code": ["return 1;"]}))), None);
        // A command, with or without code beside it, is a command and the engine names it.
        assert_eq!(said("execute", Some(&json!({"command": "ls", "code": "return 1;"}))), None);
        // Only a call that the engine reads as a command is named: a read or an edit that was given a `code` is another thing.
        assert_eq!(said("read", Some(&json!({"code": "return 1;"}))), None);
        assert_eq!(said("other", Some(&json!({"code": "return 1;"}))), None);
    }
}
