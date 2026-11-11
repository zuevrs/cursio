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
        let meta_term = method.get("_meta").and_then(|m| m.get("terminal-auth")).filter(|v| v.is_object());
        let login = if text(method, "type") == Some("terminal") || meta_term.is_some() {
            let src = meta_term.unwrap_or(method);
            Login::Terminal {
                args: src
                    .get("args")
                    .or_else(|| method.get("args"))
                    .and_then(Value::as_array)
                    .map(|args| args.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default(),
                env: src
                    .get("env")
                    .or_else(|| method.get("env"))
                    .and_then(Value::as_object)
                    .map(|env| env.iter().filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_string()))).collect())
                    .unwrap_or_default(),
            }
        } else {
            Login::Agent
        };
        let about = text(method, "description")
            .or_else(|| meta_term.and_then(|t| text(t, "label")))
            .map(|words| words.trim().to_string())
            .unwrap_or_default();
        Some(AuthMethod {
            id: id.to_string(),
            name: text(method, "name").filter(|name| !name.trim().is_empty()).unwrap_or(id).to_string(),
            about,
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

/// What the card of a sign-in says it is, with the agent's name from its card (`pi`, `Gemini CLI`): the fact, in the words of a person, with no question mark
/// and no full stop (build240, his A712: `Sign in to pi?` was asked of a person who had asked for nothing). An agent with no name is `The agent`.
pub(super) fn sign_in_question(who: &str) -> String {
    let who = who.trim();
    format!("{} is not signed in", if who.is_empty() { "The agent" } else { who })
}

/// What a person is told when the only way to sign in is a terminal that the agent's own program runs: the words of the offer, in place of the
/// agent's (`Launch pi in the terminal` is a command, and a person asked what to do is not asked to launch anything).
pub(super) const SIGN_IN_AT_A_TERMINAL: &str = "Sign in in a terminal";

/// Whether the agent's name for a way is a command to run and not the name of a way: it begins with a verb of one (`Launch pi in the terminal`,
/// `Run claude /login`), or says outright that it is a terminal.
fn names_a_command(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    ["launch ", "run ", "start ", "open ", "execute "].iter().any(|verb| lower.starts_with(verb)) || lower.contains("terminal")
}

/// What each way is called to a person, in step with `ways`: what the agent calls it, except where that is a command that a terminal way runs, which is
/// said as `Sign in in a terminal`. Where that would give two ways the same name the agent's own names stay for all of them: a person is never
/// offered two things that read alike.
pub(super) fn plain_names(ways: &[AuthMethod]) -> Vec<String> {
    let plain: Vec<String> = ways
        .iter()
        .map(|way| match way.login {
            Login::Terminal { .. } if names_a_command(&way.name) => SIGN_IN_AT_A_TERMINAL.to_string(),
            Login::Terminal { .. } | Login::Agent => way.name.clone(),
        })
        .collect();
    let twice = plain.iter().enumerate().any(|(at, name)| plain[..at].contains(name));
    if twice { ways.iter().map(|way| way.name.clone()).collect() } else { plain }
}

/// A word as a shell takes it, quoted where it has to be.
fn quoted(word: &str) -> String {
    let plain = !word.is_empty() && word.chars().all(|ch| ch.is_ascii_alphanumeric() || "-_./:=@%+,".contains(ch));
    if plain { word.to_string() } else { format!("'{}'", word.replace('\'', "'\\''")) }
}

/// Whether a word can stand before the `=` of a variable that is set for one command (`PI_LOGIN`; not `A;B`, which a shell
/// would take for two commands, nor `A B`).
fn is_variable_name(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_') && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// The line that a person types to do by hand what a terminal way does: the agent's program, with the arguments the way adds,
/// and the variables it sets before it (their names are to be those of a shell's variables: `how_to_sign_in` sees to that).
pub(super) fn by_hand_line(command: &[String], args: &[String], env: &[(String, String)]) -> String {
    env.iter()
        .map(|(name, value)| format!("{name}={}", quoted(value)))
        .chain(command.iter().chain(args).map(|word| quoted(word)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// How to sign in without being asked: the ways by what `--auth` takes (the id, and the name where it differs), and for those
/// that are a terminal, the line to type; no line for one that sets a variable by a name that cannot be typed before a command,
/// for what the agent says is not to be put in a line that a person pastes unchecked.
pub(super) fn how_to_sign_in(ways: &[AuthMethod], command: &[String]) -> String {
    let named: Vec<String> =
        ways.iter().map(|way| if way.id == way.name { way.id.clone() } else { format!("{} ({})", way.id, way.name) }).collect();
    let mut words = format!("sign in with --auth: {}", named.join(", "));
    let lines: Vec<String> = ways
        .iter()
        .filter_map(|way| match &way.login {
            Login::Terminal { args, env } if env.iter().all(|(name, _)| is_variable_name(name)) => {
                Some(format!("`{}`", by_hand_line(command, args, env)))
            }
            Login::Terminal { .. } | Login::Agent => None,
        })
        .collect();
    if !lines.is_empty() {
        words.push_str(&format!("; or by hand: {}", lines.join(", ")));
    }
    words
}

/// What a sign-in is told that was given up on, for there was no sign of life of it in `within`, and how long that was: said in
/// minutes where it is whole ones.
pub(super) fn no_sign_of_it(within: Duration) -> String {
    let secs = within.as_secs();
    let (count, unit) = if secs >= 60 && secs.is_multiple_of(60) { (secs / 60, "minute") } else { (secs, "second") };
    format!("no sign of the sign-in for {count} {unit}{}; run it again", if count == 1 { "" } else { "s" })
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
    fn a_way_that_sets_a_variable_that_is_no_name_has_no_line_to_type() {
        let command: Vec<String> = vec!["agent".into()];
        let way = |env: &[(&str, &str)]| AuthMethod {
            id: "t".into(),
            name: "t".into(),
            about: String::new(),
            login: Login::Terminal { args: vec![], env: env.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect() },
        };
        // In a shell `A;touch x;B=1 agent` is three commands, and `A B=1 agent` runs a program that is called A: what a person
        // pastes must not be that, so there is no line for these (the way is still named, for `--auth`).
        for name in ["A;touch x;B", "A B", "A$(touch x)", "A-B", "1A", "A=B", ""] {
            assert_eq!(how_to_sign_in(&[way(&[(name, "1")])], &command), "sign in with --auth: t", "{name:?}");
        }
        // A way whose variables are names has its line, and is not lost with one that has none.
        assert_eq!(
            how_to_sign_in(&[way(&[("A B", "1")]), way(&[("PI_LOGIN", "1"), ("_x9", "y z")])], &command),
            "sign in with --auth: t, t; or by hand: `PI_LOGIN=1 _x9='y z' agent`"
        );
    }

    #[test]
    fn a_sign_in_that_was_given_up_on_is_told_how_long_there_was_no_sign_of_it_and_to_run_it_again() {
        assert_eq!(no_sign_of_it(Duration::from_secs(15 * 60)), "no sign of the sign-in for 15 minutes; run it again");
        assert_eq!(no_sign_of_it(Duration::from_secs(60)), "no sign of the sign-in for 1 minute; run it again");
        assert_eq!(no_sign_of_it(Duration::from_secs(90)), "no sign of the sign-in for 90 seconds; run it again");
        assert_eq!(no_sign_of_it(Duration::from_secs(1)), "no sign of the sign-in for 1 second; run it again");
        assert_eq!(no_sign_of_it(Duration::ZERO), "no sign of the sign-in for 0 seconds; run it again");
        // The time that is waited for says it.
        assert!(no_sign_of_it(SIGN_IN_WITHIN).contains("15 minutes"));
    }

    #[test]
    fn how_a_sign_in_at_the_terminal_ended_is_said() {
        assert_eq!(how_it_ended(Some(1), None), "it ended with exit code 1");
        assert_eq!(how_it_ended(None, Some(2)), "it was ended by signal 2 (interrupt)");
        assert_eq!(how_it_ended(None, Some(31)), "it was ended by signal 31");
        assert_eq!(how_it_ended(None, None), "it ended, and no one can say how");
    }

    #[test]
    fn opencode_meta_terminal_auth_is_recognized_as_a_terminal_sign_in() {
        let result = json!({"authMethods": [
            {
                "id": "opencode-login",
                "name": "Login with OpenCode",
                "description": "Run `opencode auth login` in the terminal",
                "_meta": {
                    "terminal-auth": {
                        "command": "opencode",
                        "args": ["auth", "login"],
                        "label": "OpenCode Terminal Login"
                    }
                }
            }
        ]});
        let ways = auth_methods_of(&result);
        assert_eq!(ways.len(), 1);
        assert_eq!(ways[0].id, "opencode-login");
        assert_eq!(ways[0].login, Login::Terminal { args: vec!["auth".into(), "login".into()], env: vec![] });
        let command: Vec<String> = vec!["opencode".into(), "acp".into()];
        assert_eq!(
            how_to_sign_in(&ways, &command),
            "sign in with --auth: opencode-login (Login with OpenCode); or by hand: `opencode acp auth login`"
        );
    }

    fn way(name: &str, login: Login) -> AuthMethod {
        AuthMethod { id: name.to_lowercase().replace(' ', "-"), name: name.to_string(), about: String::new(), login }
    }

    fn terminal() -> Login {
        Login::Terminal { args: vec![], env: vec![] }
    }

    #[test]
    fn a_way_that_is_a_command_is_offered_as_what_the_person_does_and_a_named_way_keeps_its_name() {
        let table = [
            ("Launch pi in the terminal", terminal(), "Sign in in a terminal"),
            ("Run claude /login", terminal(), "Sign in in a terminal"),
            ("Open the agent's own login screen", terminal(), "Sign in in a terminal"),
            ("OpenCode Terminal Login", terminal(), "Sign in in a terminal"),
            ("Login with OpenCode", terminal(), "Login with OpenCode"),
            ("API key", Login::Agent, "API key"),
            // The agent's own way is never renamed, whatever its name says.
            ("Launch the browser", Login::Agent, "Launch the browser"),
        ];
        for (name, login, plain) in table {
            assert_eq!(plain_names(&[way(name, login)]), [plain], "{name}");
        }
    }

    #[test]
    fn two_ways_that_would_read_alike_keep_the_agents_own_names() {
        let ways = [way("Launch pi in the terminal", terminal()), way("Run pi login", terminal())];
        assert_eq!(plain_names(&ways), ["Launch pi in the terminal", "Run pi login"], "a person is never offered two things that read alike");
        let mixed = [way("Launch pi in the terminal", terminal()), way("API key", Login::Agent)];
        assert_eq!(plain_names(&mixed), ["Sign in in a terminal", "API key"]);
    }

    #[test]
    fn what_the_sign_in_card_says_is_a_fact_for_every_agent_with_no_mark_that_asks_or_ends() {
        for vendor in crate::vendors::all() {
            let name = vendor.spec().display_name;
            let said = sign_in_question(name);
            assert_eq!(said, format!("{name} is not signed in"));
            assert!(!said.contains('?') && !said.ends_with('.') && !said.contains("Sign in to"), "{said}");
        }
        assert_eq!(sign_in_question("  "), "The agent is not signed in", "an agent with no name is not named by nothing");
    }
}
