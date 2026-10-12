//! Cursio's own tools for the agent of a chat: `cursio mcp`, named in the requests that begin a session or go back to one.
//!
//! The protocol lets the client list tool servers in `session/new`, `session/load` and `session/resume`, and every agent has to
//! take the kind that is a program it starts and speaks to over its input and output (`mcpCapabilities` is for the others).
//! `cursio mcp` is such a program already, for the agents that are given it in a file of their own; here it is given through
//! the session itself, for this chat alone, so that nothing is written in any agent's files.

use super::*;
use crate::config::ChatTools;

/// A tool server that the agent is to start, as the protocol words it (`McpServerStdio`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpServerSpec {
    pub name: String,
    /// The program, by its whole path: the agent does not look for it.
    pub command: String,
    pub args: Vec<String>,
    /// What the program is started with besides what the agent gives it by itself.
    pub env: Vec<(String, String)>,
}

impl McpServerSpec {
    /// The server as the requests carry it. The variables are a list of `{name, value}` pairs and not an object: an agent that
    /// is given an object does not take the request. `args` and `env` are there even when empty, as the schema wants them.
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "command": self.command,
            "args": self.args,
            "env": self.env.iter().map(|(name, value)| json!({"name": name, "value": value})).collect::<Vec<_>>(),
        })
    }
}

/// What the tool server is told of the world of the chat, when the chat has it: which session server to talk to, which pane the
/// chat is in (so that the tools never work it), and where Cursio keeps what it keeps. An agent often starts a tool server with
/// next to nothing in its environment, so these are said in the request itself. Paths and a number: never a key or a token, and
/// never the environment as it is.
const SERVER_ENV: &[&str] = &[
    "CURSIO_PANE",
    "CURSIO_SOCK",
    "CURSIO_HOME",
    "CURSIO_CONFIG",
    "CURSIO_BROWSER",
    "HOME",
    "XDG_CONFIG_HOME",
    "XDG_STATE_HOME",
];

/// The server that gives a level of tools, for the program at `exe` (which is the Cursio that runs the chat, so that the tools
/// are of the same build), with what `env` has of `SERVER_ENV`. None for the level that gives none.
pub fn server(level: ChatTools, exe: &Path, env: impl Fn(&str) -> Option<String>) -> Option<McpServerSpec> {
    let serve = level.serve()?;
    let mut args = vec!["mcp".to_string()];
    args.extend(serve.iter().map(|word| word.to_string()));
    let env = SERVER_ENV
        .iter()
        .filter_map(|name| env(name).filter(|value| !value.is_empty()).map(|value| (name.to_string(), value)))
        .collect();
    Some(McpServerSpec { name: crate::mcp_setup::NAME.to_string(), command: exe.to_string_lossy().into_owned(), args, env })
}

/// The tool servers of a chat that is run here: Cursio's own for the level that was asked (this program, with this chat's world).
/// Where this program cannot find where it is, there are none, and it is said.
pub(super) fn servers_here(level: ChatTools) -> Vec<McpServerSpec> {
    if level == ChatTools::None {
        return Vec::new();
    }
    match std::env::current_exe() {
        Ok(exe) => server(level, &exe, |name| std::env::var(name).ok()).into_iter().collect(),
        Err(error) => {
            eprintln!("cursio: acp: no tools for this chat: where is cursio? {error}");
            Vec::new()
        }
    }
}

/// Whether an agent that did not take a request says that it is the list of tool servers it does not take (pi-acp has none,
/// and says so): the request is then made again without them. Whatever else an agent refuses for is not this.
pub(super) fn names_servers(failure: &Failure) -> bool {
    let data = failure.data.as_ref().map(Value::to_string).unwrap_or_default();
    let said = format!("{} {data}", failure.said()).to_lowercase();
    ["mcpservers", "mcp_servers", "mcp servers"].iter().any(|words| said.contains(words))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| pairs.iter().find(|(known, _)| *known == name).map(|(_, value)| value.to_string())
    }

    #[test]
    fn a_server_is_said_as_the_protocol_says_a_program_is() {
        let spec = McpServerSpec {
            name: "cursio".into(),
            command: "/Applications/Cursio.app/Contents/MacOS/cursio".into(),
            args: vec!["mcp".into(), "--read-only".into()],
            env: vec![("CURSIO_PANE".into(), "7".into()), ("CURSIO_SOCK".into(), "/tmp/c.sock".into())],
        };
        assert_eq!(
            spec.to_json(),
            json!({
                "name": "cursio",
                "command": "/Applications/Cursio.app/Contents/MacOS/cursio",
                "args": ["mcp", "--read-only"],
                // A list of pairs, in the order given: not an object.
                "env": [{"name": "CURSIO_PANE", "value": "7"}, {"name": "CURSIO_SOCK", "value": "/tmp/c.sock"}],
            })
        );
        // A program is the one that has no `type`; and what is none is still said, for the schema wants all four.
        let bare = McpServerSpec { name: "n".into(), command: "/bin/x".into(), args: Vec::new(), env: Vec::new() };
        let json = bare.to_json();
        assert_eq!(json["args"], json!([]));
        assert_eq!(json["env"], json!([]));
        assert!(json.get("type").is_none());
        assert_eq!(json.as_object().unwrap().len(), 4);
    }

    #[test]
    fn each_level_is_cursio_mcp_with_the_words_of_that_level_and_none_is_no_server() {
        let exe = Path::new("/opt/cursio/bin/cursio");
        let nothing = |_: &str| None;
        assert_eq!(server(ChatTools::None, exe, nothing), None);
        for (level, args) in [
            (ChatTools::Panes, vec!["mcp"]),
            (ChatTools::Read, vec!["mcp", "--read-only"]),
            (ChatTools::All, vec!["mcp", "--all"]),
        ] {
            let spec = server(level, exe, nothing).expect("a server");
            assert_eq!((spec.name.as_str(), spec.command.as_str()), ("cursio", "/opt/cursio/bin/cursio"));
            assert_eq!(spec.args, args, "{level:?}");
            assert!(spec.env.is_empty());
            // What it is started with is what `cursio mcp` itself takes.
            let words: Vec<String> = spec.args[1..].to_vec();
            assert!(crate::mcp::Options::parse(&words).is_ok(), "{words:?}");
        }
    }

    #[test]
    fn the_server_is_told_where_the_session_server_and_the_pane_are_and_nothing_secret() {
        let env = world(&[
            ("CURSIO_PANE", "7"),
            ("CURSIO_SOCK", "/tmp/c/cursio.sock"),
            ("HOME", "/Users/me"),
            ("CURSIO_HOME", ""),
            ("ANTHROPIC_API_KEY", "sk-secret"),
            ("OPENAI_API_KEY", "sk-other"),
            ("GITHUB_TOKEN", "ghp_x"),
            ("PATH", "/usr/bin"),
            ("CURSIO_BIN", "/x/cursio"),
            ("CURSIO_CHAT", "1"),
        ]);
        let spec = server(ChatTools::Panes, Path::new("/x/cursio"), env).unwrap();
        // The pane and the server, and where the home is; what is empty is not said; what is not asked for is not given.
        assert_eq!(
            spec.env,
            [
                ("CURSIO_PANE".to_string(), "7".to_string()),
                ("CURSIO_SOCK".to_string(), "/tmp/c/cursio.sock".to_string()),
                ("HOME".to_string(), "/Users/me".to_string()),
            ]
        );
        let said = spec.to_json().to_string();
        for secret in ["sk-secret", "sk-other", "ghp_x", "API_KEY", "TOKEN"] {
            assert!(!said.contains(secret), "{secret} is said: {said}");
        }
        // A chat that is not in a pane of Cursio has nothing to say of one.
        assert!(server(ChatTools::Panes, Path::new("/x/cursio"), |_| None).unwrap().env.is_empty());
    }

    #[test]
    fn a_refusal_that_names_the_list_of_servers_is_known_and_another_is_not() {
        let failure = |code: i64, message: &str, data: Option<Value>| Failure { code, message: message.into(), data };
        for named in [
            failure(-32602, "Invalid params: mcpServers is not supported", None),
            failure(-32602, "Invalid params", Some(json!({"details": "unexpected field mcp_servers"}))),
            failure(-32602, "Invalid params", Some(json!({"errors": [{"path": "/mcpServers", "message": "must be empty"}]}))),
            failure(-32603, "MCP servers are not supported by this agent", None),
            failure(-32602, "Invalid params", Some(json!("mcpServers"))),
        ] {
            assert!(names_servers(&named), "{named:?}");
        }
        for other in [
            failure(AUTH_REQUIRED, "Authentication required", None),
            failure(-32603, "no such session", Some(json!({"details": "try later"}))),
            failure(-32602, "Invalid params: cwd must be absolute", None),
            failure(-32600, "this session is in use by another client", None),
        ] {
            assert!(!names_servers(&other), "{other:?}");
        }
    }
}
