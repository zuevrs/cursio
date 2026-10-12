use super::*;

// ---- the ways to sign in ----------------------------------------------------------------

/// How a way of signing in is gone through.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Login {
    /// The agent signs itself in when it is asked to (`authenticate`). It is what a way is that says no `type`, and what
    /// one of a kind this does not know is taken for, as the protocol's own libraries take it.
    Agent,
    /// This runs the agent's own program, with these arguments added to the ones it is run with and these variables set,
    /// for the person to go through at a terminal; it ends with 0 when they are signed in. It is never given to
    /// `authenticate`: the protocol forbids it, for the process is not the connection.
    Terminal { args: Vec<String>, env: Vec<(String, String)> },
}

/// One of the ways that an agent says it can be signed in to (an entry of `authMethods`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct AuthMethod {
    pub(super) id: String,
    /// What the agent calls it, which is what the person is offered.
    pub(super) name: String,
    /// What the agent says of it, to help the choice (Cursor's says to run `agent login` first); empty where it says nothing.
    pub(super) about: String,
    pub(super) login: Login,
}

impl AuthMethod {
    /// What an entry of `authMethods` says. One that has no id is no way to sign in.
    fn of(method: &Value) -> Option<AuthMethod> {
        let id = text(method, "id").filter(|id| !id.is_empty())?;
        let login = match text(method, "type") {
            Some("terminal") => Login::Terminal {
                args: method
                    .get("args")
                    .and_then(Value::as_array)
                    .map(|args| args.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default(),
                env: method
                    .get("env")
                    .and_then(Value::as_object)
                    .map(|env| env.iter().filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_string()))).collect())
                    .unwrap_or_default(),
            },
            _ => Login::Agent,
        };
        Some(AuthMethod {
            id: id.to_string(),
            name: text(method, "name").filter(|name| !name.trim().is_empty()).unwrap_or(id).to_string(),
            about: text(method, "description").map(|words| words.trim().to_string()).unwrap_or_default(),
            login,
        })
    }

    /// A way that the agent was asked for by its id (`--auth`) and did not list: the agent is asked to sign itself in with it.
    pub(super) fn agent(id: &str) -> AuthMethod {
        AuthMethod { id: id.to_string(), name: id.to_string(), about: String::new(), login: Login::Agent }
    }
}

/// The ways that the answer to `initialize` offers.
pub(super) fn auth_methods_of(result: &Value) -> Vec<AuthMethod> {
    result
        .get("authMethods")
        .and_then(Value::as_array)
        .map(|methods| methods.iter().filter_map(AuthMethod::of).collect())
        .unwrap_or_default()
}

/// A word as a shell takes it, quoted where it has to be.
fn quoted(word: &str) -> String {
    let plain = !word.is_empty() && word.chars().all(|ch| ch.is_ascii_alphanumeric() || "-_./:=@%+,".contains(ch));
    if plain { word.to_string() } else { format!("'{}'", word.replace('\'', "'\\''")) }
}

/// The line that a person types to do by hand what a terminal way does: the agent's program, with the arguments the way adds,
/// and the variables it sets before it.
pub(super) fn by_hand_line(command: &[String], args: &[String], env: &[(String, String)]) -> String {
    env.iter()
        .map(|(name, value)| format!("{name}={}", quoted(value)))
        .chain(command.iter().chain(args).map(|word| quoted(word)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// How to sign in without being asked: the ways by what `--auth` takes (the id, and the name where it differs), and for those
/// that are a terminal, the line to type.
pub(super) fn how_to_sign_in(ways: &[AuthMethod], command: &[String]) -> String {
    let named: Vec<String> =
        ways.iter().map(|way| if way.id == way.name { way.id.clone() } else { format!("{} ({})", way.id, way.name) }).collect();
    let mut words = format!("sign in with --auth: {}", named.join(", "));
    let lines: Vec<String> = ways
        .iter()
        .filter_map(|way| match &way.login {
            Login::Terminal { args, env } => Some(format!("`{}`", by_hand_line(command, args, env))),
            Login::Agent => None,
        })
        .collect();
    if !lines.is_empty() {
        words.push_str(&format!("; or by hand: {}", lines.join(", ")));
    }
    words
}

/// How a sign-in that was run at the terminal ended, when it did not end well: with an exit code, or by a signal (Ctrl-C there
/// is one).
pub(super) fn how_it_ended(code: Option<i32>, signal: Option<i32>) -> String {
    match (code, signal) {
        (Some(code), _) => format!("it ended with exit code {code}"),
        (None, Some(signal)) => {
            let name = match signal {
                1 => " (hangup)",
                2 => " (interrupt)",
                9 => " (kill)",
                15 => " (terminate)",
                _ => "",
            };
            format!("it was ended by signal {signal}{name}")
        }
        (None, None) => "it ended, and no one can say how".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_keeps_all_that_the_agent_says_of_it() {
        let result = json!({"authMethods": [
            {"id": "pi_terminal_login", "name": "Launch pi in the terminal", "description": "  Start pi to configure API keys or login ",
             "type": "terminal", "args": ["--terminal-login"], "env": {"PI_LOGIN": "1"}},
            {"id": "agent", "name": "Use existing local credentials"},
            {"id": "plain"},
            {"name": "no id"},
            {"id": "legacy", "name": "Legacy", "type": "env_var", "vars": []},
        ]});
        let ways = auth_methods_of(&result);
        assert_eq!(ways.iter().map(|way| way.id.as_str()).collect::<Vec<_>>(), ["pi_terminal_login", "agent", "plain", "legacy"]);
        assert_eq!(ways[0].name, "Launch pi in the terminal");
        assert_eq!(ways[0].about, "Start pi to configure API keys or login");
        assert_eq!(ways[0].login, Login::Terminal { args: vec!["--terminal-login".into()], env: vec![("PI_LOGIN".into(), "1".into())] });
        // No type is the agent's own way; so is one this does not know. No name is the id; no description is nothing.
        assert_eq!((ways[1].login.clone(), ways[1].about.as_str()), (Login::Agent, ""));
        assert_eq!((ways[2].name.as_str(), ways[2].login.clone()), ("plain", Login::Agent));
        assert_eq!(ways[3].login, Login::Agent);
        // A terminal way that says no arguments and no variables has none; what is not a word is let go of.
        let bare = auth_methods_of(&json!({"authMethods": [{"id": "t", "type": "terminal", "args": ["-a", 3, null], "env": {"A": "b", "C": 4}}]}));
        assert_eq!(bare[0].login, Login::Terminal { args: vec!["-a".into()], env: vec![("A".into(), "b".into())] });
        let empty = auth_methods_of(&json!({"authMethods": [{"id": "t", "type": "terminal"}]}));
        assert_eq!(empty[0].login, Login::Terminal { args: vec![], env: vec![] });
        assert!(auth_methods_of(&json!({})).is_empty() && auth_methods_of(&json!({"authMethods": 3})).is_empty());
    }

    #[test]
    fn what_is_typed_by_hand_is_the_agents_program_and_what_the_way_adds_to_it() {
        let command: Vec<String> = ["npx", "-y", "pi-acp"].iter().map(|word| word.to_string()).collect();
        assert_eq!(by_hand_line(&command, &["--terminal-login".into()], &[]), "npx -y pi-acp --terminal-login");
        assert_eq!(
            by_hand_line(&["agent".into()], &["--note".into(), "a b".into(), "it's".into()], &[("MODE".into(), "x y".into())]),
            "MODE='x y' agent --note 'a b' 'it'\\''s'"
        );
    }

    #[test]
    fn the_words_for_signing_in_by_hand_say_the_line_of_a_terminal_way() {
        let command: Vec<String> = ["npx", "-y", "pi-acp"].iter().map(|word| word.to_string()).collect();
        let ways = auth_methods_of(&json!({"authMethods": [{"id": "oauth", "name": "Log in with Google"}, {"id": "key", "name": "key"}]}));
        assert_eq!(how_to_sign_in(&ways, &command), "sign in with --auth: oauth (Log in with Google), key");
        let ways = auth_methods_of(&json!({"authMethods": [
            {"id": "pi_terminal_login", "name": "Launch pi in the terminal", "type": "terminal", "args": ["--terminal-login"]}]}));
        assert_eq!(
            how_to_sign_in(&ways, &command),
            "sign in with --auth: pi_terminal_login (Launch pi in the terminal); or by hand: `npx -y pi-acp --terminal-login`"
        );
    }

    #[test]
    fn how_a_sign_in_at_the_terminal_ended_is_said() {
        assert_eq!(how_it_ended(Some(1), None), "it ended with exit code 1");
        assert_eq!(how_it_ended(None, Some(2)), "it was ended by signal 2 (interrupt)");
        assert_eq!(how_it_ended(None, Some(31)), "it was ended by signal 31");
        assert_eq!(how_it_ended(None, None), "it ended, and no one can say how");
    }
}
