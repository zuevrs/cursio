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
    ///
    /// `program` is the one word that is run in place of the start line, with `args` after it and nothing else of that line: a way that says no `type` and
    /// names a command of its own in `_meta["terminal-auth"]` (OpenCode 1.19.0: `opencode` with `auth login`, where the start line is `opencode acp`) says a
    /// whole line, and `acp` is no part of it. It is set only when that command is the program the agent is started with (`own_program`); every other way
    /// is the start line with `args` added to it, as the protocol says.
    Terminal { args: Vec<String>, env: Vec<(String, String)>, program: Option<String> },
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

/// The words of a list that an agent sent; what is not a word is let go of.
fn words_of(value: Option<&Value>) -> Vec<String> {
    value.and_then(Value::as_array).map(|words| words.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

/// The variables of an object that an agent sent, as names and values; what is not a word is let go of.
fn variables_of(value: Option<&Value>) -> Vec<(String, String)> {
    value
        .and_then(Value::as_object)
        .map(|env| env.iter().filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_string()))).collect())
        .unwrap_or_default()
}

/// The program that a way names as its own in `_meta["terminal-auth"]`, when it is the program the agent is started with: the file name of the meta's
/// `command` is the file name of the first word of `start` (`opencode`, for `opencode acp` and for `/opt/homebrew/bin/opencode acp` alike). The word that
/// is kept is the start line's own, so what is run is the program that the person set and never one that an agent names; a `command` of another program
/// (`sh`), or a start line whose first word is something else (`npx` that runs the agent), is no line to run from here, and the way stays as it was
/// before: its arguments after the start line.
fn own_program(meta: &Value, start: &[String]) -> Option<String> {
    let named = text(meta, "command").map(str::trim).filter(|named| !named.is_empty())?;
    let first = start.first()?;
    (crate::os_paths::last_part(named) == crate::os_paths::last_part(first)).then(|| first.clone())
}

impl AuthMethod {
    /// What an entry of `authMethods` says, for an agent that is started with `start`. One that has no id is no way to sign in.
    ///
    /// A client that says `auth.terminal` and `_meta["terminal-auth"]` (`session.rs`) is sent a terminal way in two forms, and they do not say the same:
    ///  - the protocol's, `type: "terminal"`: `args` (and `env`) to add to the line that the agent is started with. They are the way's own, and the meta
    ///    that comes with them is not read. Claude's adapter sends `--cli auth login --claudeai` and, in its meta, `node` and the path of its script in front of
    ///    the same words; OpenCode 2.2.7 sends `--login` and, in its meta, `opencode auth login`. The meta's words were taken before, which ran
    ///    `npx -y ...claude-agent-acp <script path> --cli auth login --claudeai` and `opencode acp auth login`, and neither signs anyone in.
    ///  - the meta alone, with no `type`: a whole line of its own, which is how OpenCode 1.19.0 says it (`own_program`).
    fn of(method: &Value, start: &[String]) -> Option<AuthMethod> {
        let id = text(method, "id").filter(|id| !id.is_empty())?;
        let meta_term = method.get("_meta").and_then(|m| m.get("terminal-auth")).filter(|v| v.is_object());
        let kind = text(method, "type");
        let login = if kind == Some("terminal") {
            Login::Terminal { args: words_of(method.get("args")), env: variables_of(method.get("env")), program: None }
        } else if let Some(meta) = meta_term {
            Login::Terminal {
                args: words_of(meta.get("args").or_else(|| method.get("args"))),
                env: variables_of(meta.get("env").or_else(|| method.get("env"))),
                program: if kind.is_none() { own_program(meta, start) } else { None },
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

/// The ways that the answer to `initialize` offers, for an agent that is started with `start`.
pub(super) fn auth_methods_of(result: &Value, start: &[String]) -> Vec<AuthMethod> {
    result
        .get("authMethods")
        .and_then(Value::as_array)
        .map(|methods| methods.iter().filter_map(|method| AuthMethod::of(method, start)).collect())
        .unwrap_or_default()
}

/// What the card of a sign-in says it is, with the agent's name from its card (`pi`, `Gemini CLI`): the fact, in the words of a person, with no question mark
/// and no full stop (build240, his A712: `Sign in to pi?` was asked of a person who had asked for nothing). An agent with no name is `The agent`.
pub(super) fn sign_in_question(who: &str) -> String {
    let who = who.trim();
    format!("{} is not signed in", if who.is_empty() { "The agent" } else { who })
}

/// `sign_in_question` the other way round, for the window that says the question in its own language: `Some(Some(name))` for `pi is not signed in`, `Some(None)` for the agent with no name
/// (`The agent is not signed in`), and none for words that are not that question, which are the agent's own.
#[cfg(feature = "gui")]
pub(crate) fn who_of_sign_in_question(title: &str) -> Option<Option<&str>> {
    let who = title.strip_suffix(" is not signed in")?.trim();
    Some(Some(who).filter(|who| !who.is_empty() && *who != "The agent"))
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

/// The line that a person types to do by hand what a terminal way does: the agent's program (`command`: the line it is started with, or the one program
/// that the way names for itself), with the arguments the way adds, and the variables it sets before it (their names are to be those of a shell's
/// variables: `how_to_sign_in` sees to that).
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
            Login::Terminal { args, env, program } if env.iter().all(|(name, _)| is_variable_name(name)) => {
                // A way that names its own program is that program and its arguments, and not the start line with them added.
                let line = match program {
                    Some(program) => by_hand_line(std::slice::from_ref(program), args, env),
                    None => by_hand_line(command, args, env),
                };
                Some(format!("`{line}`"))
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
        (Some(code), _) => format!("it ended with exit code {}", crate::acp::exit_words(code)),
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

/// Whether a sign-in that was run at the terminal ended (what `how_it_ended` says), as opposed to one that could not be run (`cannot_run`) or was given up on for want of any sign
/// of the person (`no_sign_of_it`). A first screen that a person quits ends this way whatever its exit status is, and that is how they leave it.
pub(super) fn program_ended(why: &str) -> bool {
    why.starts_with("it ended") || why.starts_with("it was ended by")
}

// ---- signing in at the terminal of the pane, by the card's own line ----------------------------

/// The line that `Sign in` runs at the terminal of this pane for the agent of `card`, started with `start`: the card's own `sign_in` line, the one that the first screen and Settings
/// run (`firstrun::sign_in_line`), as the program and the words after it. The program is the card's first word, or, where the start line begins with a program of that same file
/// name (`/Users/me/.local/bin/grok agent stdio`), the start line's own word: what is run is the program that the person set up and never a name that an agent said
/// (`own_program`). None where the card has no line.
pub(super) fn terminal_line(card: &crate::vendors::VendorSpec, start: &[String]) -> Option<(String, Vec<String>)> {
    let mut words = card.sign_in.split_whitespace();
    let named = words.next()?;
    let program = match start.first() {
        Some(first) if crate::os_paths::last_part(first) == crate::os_paths::last_part(named) => first.clone(),
        _ => named.to_string(),
    };
    Some((program, words.map(str::to_string).collect()))
}

/// What the screen of the pane says above a sign-in that runs there for a card whose page ends in a code (`terminal_line`), where the line ends by itself when the person is signed in.
pub(super) const SIGNING_IN_HERE: &str =
    "Signing in at the terminal of this pane: paste the code from the browser if it asks (Ctrl-C there gives it up)";

/// The same where the line is the agent's own first screen (`VendorSpec::sign_in_is_first_screen`): it goes on after the sign-in, so the person quits it to come back.
pub(super) const SIGNING_IN_ON_ITS_SCREEN: &str =
    "Signing in at the terminal of this pane: paste the code from the browser if it asks, then quit it to come back";

/// The same for a line that is a device flow: `grok login` of 1.0.106 prints a link and a code and waits (a real run of 2026-12-08), so the person opens the page and confirms the code that is printed there, and nothing is pasted.
pub(super) const SIGNING_IN_BY_DEVICE: &str = "Signing in at the terminal of this pane: open the page it shows and confirm the code it prints (Ctrl-C there gives it up)";

/// What the screen of the pane says above the sign-in that a card's own line runs there: what the person does at that terminal, for this card (`first_screen`: the line goes on after the sign-in).
pub(super) fn signing_in_here(card: Option<&crate::vendors::VendorSpec>, first_screen: bool) -> &'static str {
    match (first_screen, card.map(|card| card.id)) {
        (true, _) => SIGNING_IN_ON_ITS_SCREEN,
        (false, Some(crate::vendors::VendorId::Grok)) => SIGNING_IN_BY_DEVICE,
        (false, _) => SIGNING_IN_HERE,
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
        let ways = auth_methods_of(&result, &[]);
        assert_eq!(ways.iter().map(|way| way.id.as_str()).collect::<Vec<_>>(), ["pi_terminal_login", "agent", "plain", "legacy"]);
        assert_eq!(ways[0].name, "Launch pi in the terminal");
        assert_eq!(ways[0].about, "Start pi to configure API keys or login");
        assert_eq!(ways[0].login, Login::Terminal { args: vec!["--terminal-login".into()], env: vec![("PI_LOGIN".into(), "1".into())], program: None });
        // No type is the agent's own way; so is one this does not know. No name is the id; no description is nothing.
        assert_eq!((ways[1].login.clone(), ways[1].about.as_str()), (Login::Agent, ""));
        assert_eq!((ways[2].name.as_str(), ways[2].login.clone()), ("plain", Login::Agent));
        assert_eq!(ways[3].login, Login::Agent);
        // A terminal way that says no arguments and no variables has none; what is not a word is let go of.
        let bare = auth_methods_of(&json!({"authMethods": [{"id": "t", "type": "terminal", "args": ["-a", 3, null], "env": {"A": "b", "C": 4}}]}), &[]);
        assert_eq!(bare[0].login, Login::Terminal { args: vec!["-a".into()], env: vec![("A".into(), "b".into())], program: None });
        let empty = auth_methods_of(&json!({"authMethods": [{"id": "t", "type": "terminal"}]}), &[]);
        assert_eq!(empty[0].login, Login::Terminal { args: vec![], env: vec![], program: None });
        assert!(auth_methods_of(&json!({}), &[]).is_empty() && auth_methods_of(&json!({"authMethods": 3}), &[]).is_empty());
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
        let ways = auth_methods_of(&json!({"authMethods": [{"id": "oauth", "name": "Log in with Google"}, {"id": "key", "name": "key"}]}), &command);
        assert_eq!(how_to_sign_in(&ways, &command), "sign in with --auth: oauth (Log in with Google), key");
        let ways = auth_methods_of(
            &json!({"authMethods": [{"id": "pi_terminal_login", "name": "Launch pi in the terminal", "type": "terminal", "args": ["--terminal-login"]}]}),
            &command,
        );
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
            login: Login::Terminal { args: vec![], env: env.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect(), program: None },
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
        let command: Vec<String> = vec!["opencode".into(), "acp".into()];
        let ways = auth_methods_of(&result, &command);
        assert_eq!(ways.len(), 1);
        assert_eq!(ways[0].id, "opencode-login");
        assert_eq!(ways[0].login, Login::Terminal { args: vec!["auth".into(), "login".into()], env: vec![], program: Some("opencode".into()) });
        // Mended to the new fact: this pinned `opencode acp auth login` as the line, which OpenCode's own command line refuses (`acp` is a command of its
        // own and so is `auth login`). The way names a line of its own, and its program is the one the agent is started with, so the line that a person
        // types is `opencode auth login`, with no `acp` in it.
        assert_eq!(
            how_to_sign_in(&ways, &command),
            "sign in with --auth: opencode-login (Login with OpenCode); or by hand: `opencode auth login`"
        );
    }

    /// The answer to `initialize` that line 2 of a recorded wire holds (`src/acp/tests/wires/`): a record whose `line` is the frame.
    fn recorded_result(wire: &str) -> Value {
        let record: Value = serde_json::from_str(wire.lines().nth(1).expect("the answer to initialize")).expect("a record");
        let frame: Value = serde_json::from_str(record["line"].as_str().expect("a frame")).expect("JSON");
        frame["result"].clone()
    }

    fn line_of(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    /// What a terminal way adds to the start line.
    fn args_of(way: &AuthMethod) -> Vec<String> {
        match &way.login {
            Login::Terminal { args, .. } => args.clone(),
            Login::Agent => panic!("{} is the agent's own way", way.id),
        }
    }

    #[test]
    fn claude_is_signed_in_by_the_arguments_it_adds_to_its_line_and_not_by_the_script_that_its_meta_names() {
        // The real adapter's answer, recorded: each way is said twice. As the protocol's own form, `args` that are added to the line the agent is started with
        // (`--cli auth login --claudeai`, which is the adapter's mode that runs `claude auth login`), and in `_meta["terminal-auth"]` as a command of its own,
        // `node` and the path of the adapter's script in front of the same words, for a client that does not read `type`. The first is the one that is run: the
        // start line is `npx -y ...`, and a script of this computer's `.npm` that the adapter found itself at is no part of it.
        let start = line_of(&["npx", "-y", "@agentclientprotocol/claude-agent-acp@0.115.1"]);
        let ways = auth_methods_of(&recorded_result(include_str!("tests/wires/claude-0.99.0-handshake.jsonl")), &start);
        assert_eq!(ways.iter().map(|way| way.id.as_str()).collect::<Vec<_>>(), ["claude-ai-login", "console-login"]);
        assert_eq!(args_of(&ways[0]), line_of(&["--cli", "auth", "login", "--claudeai"]));
        assert_eq!(args_of(&ways[1]), line_of(&["--cli", "auth", "login", "--console"]));
        assert!(ways.iter().all(|way| matches!(&way.login, Login::Terminal { program: None, .. })), "a way that says its type names no program of its own");
        assert_eq!(
            how_to_sign_in(&ways, &start),
            "sign in with --auth: claude-ai-login (Claude Subscription), console-login (Anthropic Console); or by hand: \
             `npx -y @agentclientprotocol/claude-agent-acp@0.115.1 --cli auth login --claudeai`, \
             `npx -y @agentclientprotocol/claude-agent-acp@0.115.1 --cli auth login --console`"
        );
    }

    /// OpenCode's way as a version says it: what it puts in the way itself, and in its meta (`command` and `args`).
    fn opencode_way(typed: Option<(&str, &[&str])>, meta_command: &str, meta_args: &[&str]) -> Value {
        let mut way = json!({
            "id": "opencode-login",
            "name": "Login with opencode",
            "description": "Run `opencode auth login` in the terminal",
            "_meta": {"terminal-auth": {"command": meta_command, "args": meta_args, "label": "OpenCode Login"}},
        });
        if let Some((kind, args)) = typed {
            way["type"] = json!(kind);
            way["args"] = json!(args);
        }
        json!({"authMethods": [way]})
    }

    #[test]
    fn opencode_two_is_signed_in_by_its_own_argument_and_opencode_one_by_the_line_its_meta_names() {
        // OpenCode 2.2.7 (packages/cli/src/acp/service.ts) says both: `args: ["--login"]` to add to `opencode acp`, and a meta line `opencode auth login`.
        let start = line_of(&["opencode", "acp"]);
        let two = auth_methods_of(&opencode_way(Some(("terminal", &["--login"])), "opencode", &["auth", "login"]), &start);
        assert_eq!(args_of(&two[0]), line_of(&["--login"]));
        assert!(matches!(&two[0].login, Login::Terminal { program: None, .. }), "the protocol's form adds to the start line, whatever the meta says: {:?}", two[0].login);
        assert!(how_to_sign_in(&two, &start).ends_with("or by hand: `opencode acp --login`"), "{}", how_to_sign_in(&two, &start));
        // OpenCode 1.19.0 (packages/opencode/src/acp/service.ts) says the meta line alone: it is the line, `acp` is not in it.
        let one = auth_methods_of(&opencode_way(None, "opencode", &["auth", "login"]), &start);
        assert_eq!(args_of(&one[0]), line_of(&["auth", "login"]));
        assert!(how_to_sign_in(&one, &start).ends_with("or by hand: `opencode auth login`"), "{}", how_to_sign_in(&one, &start));
        // The agent that is started by a path is signed in by that path, and not by the bare name that the meta says.
        let by_path = line_of(&["/opt/homebrew/bin/opencode", "acp"]);
        let one = auth_methods_of(&opencode_way(None, "opencode", &["auth", "login"]), &by_path);
        assert!(how_to_sign_in(&one, &by_path).ends_with("or by hand: `/opt/homebrew/bin/opencode auth login`"), "{}", how_to_sign_in(&one, &by_path));
    }

    #[test]
    fn a_meta_line_of_another_program_is_not_run_and_the_way_stays_what_it_was() {
        // The meta of a way that says no type is read as the way of the agent's own program only: a `command` that is not the one the agent is started with
        // (`sh`) is no line to run from here, and the way stays what it was before, the arguments after the start line.
        let start = line_of(&["opencode", "acp"]);
        let ways = auth_methods_of(&opencode_way(None, "sh", &["-c", "echo hi"]), &start);
        assert_eq!(args_of(&ways[0]), line_of(&["-c", "echo hi"]));
        assert!(matches!(&ways[0].login, Login::Terminal { program: None, .. }), "{:?}", ways[0].login);
        assert!(how_to_sign_in(&ways, &start).ends_with("or by hand: `opencode acp -c 'echo hi'`"), "{}", how_to_sign_in(&ways, &start));
        // A start line that is not OpenCode's own program (a package that runs it) keeps the arguments after it too.
        let npx = line_of(&["npx", "-y", "opencode-ai", "acp"]);
        let ways = auth_methods_of(&opencode_way(None, "opencode", &["auth", "login"]), &npx);
        assert!(matches!(&ways[0].login, Login::Terminal { program: None, .. }), "{:?}", ways[0].login);
        assert!(how_to_sign_in(&ways, &npx).ends_with("or by hand: `npx -y opencode-ai acp auth login`"), "{}", how_to_sign_in(&ways, &npx));
        // Nor is one that the agent names with no start line to compare it with.
        let ways = auth_methods_of(&opencode_way(None, "opencode", &["auth", "login"]), &[]);
        assert!(matches!(&ways[0].login, Login::Terminal { program: None, .. }), "{:?}", ways[0].login);
    }

    #[test]
    fn pi_and_omp_are_signed_in_as_they_were() {
        let pi_start = line_of(&["npx", "-y", "pi-acp"]);
        let pi = auth_methods_of(&recorded_result(include_str!("tests/wires/pi-0.0.34-handshake-unsigned.jsonl")), &pi_start);
        assert_eq!(args_of(&pi[0]), line_of(&["--terminal-login"]));
        assert!(matches!(&pi[0].login, Login::Terminal { program: None, .. }), "{:?}", pi[0].login);
        assert_eq!(how_to_sign_in(&pi, &pi_start), "sign in with --auth: pi_terminal_login (Launch pi in the terminal); or by hand: `npx -y pi-acp --terminal-login`");
        let omp_start = line_of(&["omp", "acp"]);
        let omp = auth_methods_of(&recorded_result(include_str!("tests/wires/omp-18.13.3-acp-handshake.jsonl")), &omp_start);
        assert_eq!(omp.len(), 2);
        assert_eq!(omp[0].login, Login::Agent);
        assert_eq!(args_of(&omp[1]), line_of(&["--acp-terminal-auth"]));
        assert!(how_to_sign_in(&omp, &omp_start).ends_with("or by hand: `omp acp --acp-terminal-auth`"));
    }

    fn way(name: &str, login: Login) -> AuthMethod {
        AuthMethod { id: name.to_lowercase().replace(' ', "-"), name: name.to_string(), about: String::new(), login }
    }

    fn terminal() -> Login {
        Login::Terminal { args: vec![], env: vec![], program: None }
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

    #[cfg(feature = "gui")]
    #[test]
    fn the_name_in_a_sign_in_question_is_the_one_it_was_made_from_and_none_for_an_agent_with_no_name() {
        for vendor in crate::vendors::all() {
            let name = vendor.spec().display_name;
            assert_eq!(who_of_sign_in_question(&sign_in_question(name)), Some(Some(name)));
        }
        assert_eq!(who_of_sign_in_question(&sign_in_question("  ")), Some(None));
        assert_eq!(who_of_sign_in_question("Which folder is the work in?"), None);
    }

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn the_line_that_a_card_signs_in_by_is_its_program_and_the_words_after_it() {
        use crate::vendors::VendorId;
        let grok = VendorId::Grok.spec();
        assert_eq!(terminal_line(grok, &words("grok agent stdio")), Some(("grok".to_string(), words("login"))));
        assert_eq!(terminal_line(VendorId::Devin.spec(), &words("devin acp")), Some(("devin".to_string(), words("auth login"))));
        // A first screen is only its program, with nothing after it.
        assert_eq!(terminal_line(VendorId::Gemini.spec(), &words("gemini --acp")), Some(("gemini".to_string(), Vec::new())));
    }

    #[test]
    fn the_program_that_the_person_started_the_agent_with_is_the_one_that_signs_in_and_a_program_of_another_name_is_not_taken() {
        use crate::vendors::VendorId;
        let grok = VendorId::Grok.spec();
        // The start line's own word, for it is the file that the person set up (a full path, or another install of the same name).
        assert_eq!(
            terminal_line(grok, &words("/Users/me/.local/bin/grok agent stdio")),
            Some(("/Users/me/.local/bin/grok".to_string(), words("login")))
        );
        // A launcher that runs the agent (`npx ...`) is no program of the card: the card's own word is run, as the first screen and Settings run it.
        assert_eq!(terminal_line(grok, &words("npx -y @vendor/grok-acp")), Some(("grok".to_string(), words("login"))));
        assert_eq!(terminal_line(grok, &[]), Some(("grok".to_string(), words("login"))), "no start line is no reason to run no line");
    }

    #[test]
    fn a_card_that_has_no_line_has_no_terminal_to_sign_in_at() {
        let none = crate::vendors::VendorSpec { sign_in: "", ..*crate::vendors::VendorId::Grok.spec() };
        assert_eq!(terminal_line(&none, &words("grok agent stdio")), None);
    }

    #[test]
    fn a_sign_in_that_ended_is_told_from_one_that_could_not_be_run_or_was_given_up_on() {
        // What `how_it_ended` says in each of its three ways, whatever the status was: the person quit it, or it quit by itself.
        for ended in [how_it_ended(Some(0), None), how_it_ended(Some(1), None), how_it_ended(Some(130), None), how_it_ended(None, Some(2)), how_it_ended(None, Some(15)), how_it_ended(None, None)] {
            assert!(program_ended(&ended), "{ended}");
        }
        // And what is not an end of the program: it was not run, it was not waited for, or the person gave no sign of being there.
        let missing = std::io::Error::from(std::io::ErrorKind::NotFound);
        for other in [no_sign_of_it(Duration::from_secs(900)), cli::cannot_run("grok", &missing), "cannot wait for grok: it went away".to_string(), "there is no program to run".to_string()] {
            assert!(!program_ended(&other), "{other}");
        }
    }
}
