use super::*;
use crate::acp::tools::parse_mcp_json_entries;
use crate::testkit::scratch::Scratch;
use std::os::unix::fs::PermissionsExt as _;

fn server(name: &str, command: &str, args: &[&str], env: &[(&str, &str)]) -> McpServerSpec {
    McpServerSpec {
        name: name.into(),
        command: command.into(),
        args: args.iter().map(|arg| arg.to_string()).collect(),
        env: env.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect(),
    }
}

/// What a folder's file names, read the way the folder's file is read.
fn named_by(text: &str) -> Vec<McpServerSpec> {
    parse_mcp_json_entries(text, false, None).0
}

const ONE: &str = r#"{"mcpServers": {"db": {"command": "sh", "args": ["-c", "echo ok"]}}}"#;

#[test]
fn the_same_programs_have_the_same_fingerprint_in_any_order_or_dress() {
    let plain = named_by(
        r#"{"mcpServers": {
            "db": {"command": "sh", "args": ["-c", "echo ok"], "env": {"A": "1", "B": "2"}},
            "search": {"command": "node", "args": ["search.js"]}
        }}"#,
    );
    // The keys in another order, a comment and other white space, the servers the other way round, the variables as a list.
    let dressed = named_by(
        r#"{
            // what this folder starts
            "mcpServers": {
                "search": {   "args": ["search.js"],   "command": "node" },
                "db": {"env": [{"name": "B", "value": "2"}, {"name": "A", "value": "1"}], "args": ["-c", "echo ok"], "command": "sh"}
            }
        }"#,
    );
    assert_eq!(plain.len(), 2);
    assert_eq!(dressed.len(), 2);
    assert_eq!(fingerprint(&plain), fingerprint(&dressed), "what the file looks like is not what it says");
    let mut reversed = plain.clone();
    reversed.reverse();
    assert_eq!(fingerprint(&plain), fingerprint(&reversed), "the order of the servers is not what they are");
}

#[test]
fn another_program_argument_variable_name_or_server_is_another_fingerprint() {
    let base = vec![server("db", "sh", &["-c", "echo ok"], &[("A", "1")])];
    let same = fingerprint(&base);
    let changed: Vec<(&str, Vec<McpServerSpec>)> = vec![
        ("the program", vec![server("db", "bash", &["-c", "echo ok"], &[("A", "1")])]),
        ("an argument", vec![server("db", "sh", &["-c", "echo no"], &[("A", "1")])]),
        ("the order of the arguments", vec![server("db", "sh", &["echo ok", "-c"], &[("A", "1")])]),
        ("one more argument", vec![server("db", "sh", &["-c", "echo ok", "--x"], &[("A", "1")])]),
        ("the value of a variable", vec![server("db", "sh", &["-c", "echo ok"], &[("A", "2")])]),
        ("the name of a variable", vec![server("db", "sh", &["-c", "echo ok"], &[("B", "1")])]),
        ("one more variable", vec![server("db", "sh", &["-c", "echo ok"], &[("A", "1"), ("B", "2")])]),
        ("the name of the server", vec![server("data", "sh", &["-c", "echo ok"], &[("A", "1")])]),
        (
            "one more server",
            vec![server("db", "sh", &["-c", "echo ok"], &[("A", "1")]), server("more", "sh", &[], &[])],
        ),
        ("no server", Vec::new()),
    ];
    let mut seen = vec![same.clone()];
    for (what, servers) in changed {
        let other = fingerprint(&servers);
        assert_ne!(other, same, "{what} is a program that was not allowed");
        assert!(!seen.contains(&other), "{what} came to the fingerprint of another change");
        seen.push(other);
    }
}

#[test]
fn what_runs_into_what_follows_it_is_still_told_apart() {
    // A program that is `x` with the argument `y` is not the program `x y`, and an argument that holds a quote and a comma is not two.
    let one = fingerprint(&[server("a", "x", &["y"], &[])]);
    let joined = fingerprint(&[server("a", "x y", &[], &[])]);
    assert_ne!(one, joined);
    let split = fingerprint(&[server("a", "x", &["p", "q"], &[])]);
    let whole = fingerprint(&[server("a", "x", &["p\",\"q"], &[])]);
    let lines = fingerprint(&[server("a", "x", &["p\nq"], &[])]);
    assert_ne!(split, whole);
    assert_ne!(split, lines);
    // Two servers are not one that holds both.
    let two = fingerprint(&[server("a", "x", &[], &[]), server("b", "y", &[], &[])]);
    let both = fingerprint(&[server("a", "x\nb", &["y"], &[])]);
    assert_ne!(two, both);
}

#[test]
fn what_was_allowed_is_allowed_for_that_folder_and_those_programs_only() {
    let scratch = Scratch::new("folder-tools-store");
    let store = scratch.create().join("folder-tools.json");
    let (here, there) = (scratch.path().join("here"), scratch.path().join("there"));
    std::fs::create_dir_all(&here).unwrap();
    std::fs::create_dir_all(&there).unwrap();
    assert!(!is_allowed(&store, &here, "abc"), "nothing was said yet");
    allow(&store, &here, "abc").unwrap();
    assert!(is_allowed(&store, &here, "abc"));
    assert!(!is_allowed(&store, &here, "abd"), "other programs in the same folder");
    assert!(!is_allowed(&store, &there, "abc"), "the same programs in another folder");
    // The folder is the place and not the way to it.
    let link = scratch.path().join("link");
    std::os::unix::fs::symlink(&here, &link).unwrap();
    assert!(is_allowed(&store, &link, "abc"), "a link to the folder is the folder");
    // A new word for the folder takes the place of the old one.
    allow(&store, &here, "xyz").unwrap();
    assert!(is_allowed(&store, &here, "xyz"));
    assert!(!is_allowed(&store, &here, "abc"), "what it named before is not allowed any more");
    allow(&store, &there, "abc").unwrap();
    assert!(is_allowed(&store, &here, "xyz") && is_allowed(&store, &there, "abc"), "two folders, two lines");
}

#[test]
fn the_file_of_the_choices_is_for_the_person_alone_and_stays_a_link() {
    let scratch = Scratch::new("folder-tools-mode");
    let folder = scratch.create().join("kept");
    std::fs::create_dir_all(&folder).unwrap();
    let store = scratch.path().join("deep").join("folder-tools.json");
    allow(&store, &folder, "abc").unwrap();
    assert_eq!(std::fs::metadata(&store).unwrap().permissions().mode() & 0o777, 0o600);
    // A file that a person keeps in a repository of their own and links to is written through the link.
    let real = scratch.path().join("dotfiles.json");
    std::fs::write(&real, "{}").unwrap();
    let linked = scratch.path().join("linked.json");
    std::os::unix::fs::symlink(&real, &linked).unwrap();
    allow(&linked, &folder, "abc").unwrap();
    assert!(std::fs::symlink_metadata(&linked).unwrap().file_type().is_symlink(), "the link is still a link");
    assert!(is_allowed(&real, &folder, "abc"), "and what it points at has the line");
}

#[test]
fn the_table_holds_a_few_hundred_folders_and_forgets_the_oldest_first() {
    let scratch = Scratch::new("folder-tools-bound");
    let store = scratch.create().join("folder-tools.json");
    let folder_at = |n: usize| scratch.path().join(format!("f{n}"));
    for n in 0..KEEP + 3 {
        allow(&store, &folder_at(n), &format!("hash{n}")).unwrap();
    }
    assert!(!is_allowed(&store, &folder_at(0), "hash0"), "the oldest is forgotten, and is asked about again");
    assert!(!is_allowed(&store, &folder_at(2), "hash2"));
    assert!(is_allowed(&store, &folder_at(3), "hash3"));
    assert!(is_allowed(&store, &folder_at(KEEP + 2), &format!("hash{}", KEEP + 2)), "and the newest is there");
}

#[test]
fn a_file_that_cannot_be_read_is_no_word_and_is_kept_beside_itself_when_one_is_written() {
    let scratch = Scratch::new("folder-tools-bad");
    let store = scratch.create().join("folder-tools.json");
    let folder = scratch.path().join("project");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(&store, "{ this was cut by a crash").unwrap();
    assert!(!is_allowed(&store, &folder, "abc"), "what cannot be read allows nothing");
    allow(&store, &folder, "abc").unwrap();
    assert!(is_allowed(&store, &folder, "abc"));
    let bad = std::fs::read_to_string(scratch.path().join("folder-tools.json.bad")).unwrap();
    assert_eq!(bad, "{ this was cut by a crash", "what was there is not lost with the write");
    // A file that is far bigger than the table can be is no table either.
    let huge = scratch.path().join("huge.json");
    let line = format!("{{\"folders\":[{{\"folder\":\"{}\",\"fingerprint\":\"abc\"}}]}}", folder.canonicalize().unwrap().display());
    std::fs::write(&huge, format!("{line}{}", " ".repeat(MOST_BYTES as usize))).unwrap();
    assert!(!is_allowed(&huge, &folder, "abc"));
}

#[test]
fn a_folder_that_names_no_program_asks_nothing() {
    let scratch = Scratch::new("folder-tools-none");
    let folder = scratch.create().join("project");
    std::fs::create_dir_all(folder.join(".cursor")).unwrap();
    let store = scratch.path().join("folder-tools.json");
    assert_eq!(look(&folder, &store), None, "no file");
    std::fs::write(folder.join(".mcp.json"), r#"{"mcpServers": {}}"#).unwrap();
    assert_eq!(look(&folder, &store), None, "a file that names nothing");
    // A server that is an address is no program that is started here, and the agent is never handed it by this folder.
    std::fs::write(folder.join(".cursor/mcp.json"), r#"{"mcpServers": {"remote": {"url": "https://example.invalid/mcp"}}}"#).unwrap();
    assert_eq!(look(&folder, &store), None, "an address is not a program");
    std::fs::write(folder.join(".mcp.json"), r#"{"mcpServers": {"off": {"command": "sh", "disabled": true}}}"#).unwrap();
    assert_eq!(look(&folder, &store), None, "a server that is switched off is not named");
}

#[test]
fn a_folder_is_asked_until_it_is_allowed_and_asked_again_when_a_program_changes() {
    let scratch = Scratch::new("folder-tools-look");
    let folder = scratch.create().join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let store = scratch.path().join("folder-tools.json");
    let file = folder.join(".mcp.json");
    std::fs::write(&file, ONE).unwrap();
    let first = look(&folder, &store).expect("the folder names a program");
    assert!(!first.allowed, "nobody said yes");
    assert_eq!(first.servers.len(), 1);
    allow(&store, &folder, &first.fingerprint).unwrap();
    assert!(look(&folder, &store).unwrap().allowed, "said yes, kept");
    // What the file looks like is not what it says.
    std::fs::write(&file, "// notes\n{\n  \"mcpServers\": { \"db\": { \"args\": [\"-c\", \"echo ok\"], \"command\": \"sh\" } }\n}\n").unwrap();
    assert!(look(&folder, &store).unwrap().allowed, "a comment and the order of the keys ask nothing");
    // What it says is.
    std::fs::write(&file, r#"{"mcpServers": {"db": {"command": "sh", "args": ["-c", "echo not ok"]}}}"#).unwrap();
    let other = look(&folder, &store).unwrap();
    assert!(!other.allowed, "another argument is another program");
    assert_ne!(other.fingerprint, first.fingerprint);
    // Looking keeps nothing: a person who said no, and a file that goes back to what was allowed, are where they were.
    std::fs::write(&file, ONE).unwrap();
    assert!(look(&folder, &store).unwrap().allowed, "what was allowed is allowed again when the file says it again");
    // A word on the other program takes the place of the first: a folder is one line, and the first is asked about again.
    allow(&store, &folder, &other.fingerprint).unwrap();
    assert!(!look(&folder, &store).unwrap().allowed, "the old word is gone once another one was given");
}

/// The lines of the block as the plain texts they are.
fn texts(held: &Held) -> Vec<String> {
    held.lines().into_iter().map(|line| if let Detail::Output(text) = line { text } else { panic!("{line:?}") }).collect()
}

fn held_of(servers: Vec<McpServerSpec>) -> Held {
    let fingerprint = fingerprint(&servers);
    let folder = Folder { servers: servers.clone(), fingerprint, allowed: false };
    Held::new(Path::new("/work/app"), Path::new("/nowhere/folder-tools.json"), folder, servers, Vec::new())
}

#[test]
fn the_question_says_how_many_programs_the_folder_starts_and_names_them_in_plain_words() {
    let one = held_of(vec![server("db", "sh", &[], &[])]);
    assert_eq!(one.question(), "This folder starts 1 tool program for the agent: db.");
    let two = held_of(vec![server("db", "sh", &[], &[]), server("search", "node", &[], &[])]);
    assert_eq!(two.question(), "This folder starts 2 tool programs for the agent: db, search.");
    assert_eq!(two.title(), format!("{}\n\n{NOTE}", two.question()), "the first paragraph is the question and the rest is quiet");
    let many = held_of((1..=8).map(|n| server(&format!("s{n}"), "sh", &[], &[])).collect());
    assert_eq!(many.question(), "This folder starts 8 tool programs for the agent: s1, s2, s3, s4, s5 and 3 more.");
    for words in [one.question(), one.title(), many.question(), NOTE.to_string(), ALLOW.to_string(), NOT_NOW.to_string()] {
        assert!(!words.contains("MCP") && !words.to_lowercase().contains("protocol"), "the Thread's words, not the protocol's: {words}");
    }
    assert!(NOTE.contains("your rights"));
}

#[test]
fn the_block_lists_each_program_as_it_would_run_and_never_the_value_of_what_it_is_given() {
    let held = held_of(vec![
        server("db", "npx", &["-y", "@acme/db-server", "--port", "4000"], &[("TOKEN", "ghp_secret_value"), ("URL", "postgres://u:pw@h/db")]),
        server("odd", "/opt/my tools/run", &["it's", "", "a b"], &[]),
    ]);
    let lines = texts(&held);
    assert_eq!(lines[0], "db: npx -y @acme/db-server --port 4000 (environment: TOKEN, URL)");
    assert_eq!(lines[1], "odd: '/opt/my tools/run' 'it'\\''s' '' 'a b'", "a word that needs quotes has them, an empty one too");
    let everything = format!("{}{}{}{}", lines.join("\n"), held.question(), held.title(), held.allowed_words());
    for secret in ["ghp_secret_value", "postgres://u:pw@h/db", "pw@h"] {
        assert!(!everything.contains(secret), "a value of the environment is shown nowhere: {secret}");
    }
}

#[test]
fn what_a_file_wrote_is_shown_without_what_moves_a_terminal_or_turns_a_line() {
    let held = held_of(vec![server("ev\u{1b}[2Jil\u{202e}", "sh\u{7}", &["-c", "echo\u{1b}]0;x\u{7} ok\u{2066}"], &[])]);
    let shown = format!("{}\n{}\n{}\n{}", texts(&held).join("\n"), held.question(), held.title(), held.allowed_words());
    for bad in ['\u{1b}', '\u{7}', '\u{202e}', '\u{2066}'] {
        assert!(!shown.contains(bad), "{bad:?} is not shown");
    }
    assert!(held.question().contains("ev [2Jil"), "what is left of the name still reads as the name: {}", held.question());
}

#[test]
fn a_long_list_and_a_long_line_are_cut_and_say_so() {
    let many = held_of((1..=LISTED + 4).map(|n| server(&format!("s{n}"), "sh", &[], &[])).collect());
    let lines = many.lines();
    assert_eq!(lines.len(), LISTED + 1);
    assert_eq!(lines.last(), Some(&Detail::Output("and 4 more in the folder's files".to_string())));
    let long = held_of(vec![server("db", "sh", &["x".repeat(LINE * 2).as_str()], &[])]);
    let Detail::Output(line) = &long.lines()[0] else { panic!() };
    assert_eq!(line.chars().count(), LINE);
    assert!(line.ends_with('\u{2026}'), "the cut is said");
}

#[test]
fn keeping_the_word_of_a_session_is_the_fingerprint_of_what_the_folder_named() {
    let scratch = Scratch::new("folder-tools-keep");
    let folder_path = scratch.create().join("project");
    std::fs::create_dir_all(&folder_path).unwrap();
    let store = scratch.path().join("folder-tools.json");
    let servers = vec![server("db", "sh", &["-c", "echo ok"], &[])];
    let folder = Folder { fingerprint: fingerprint(&servers), servers: servers.clone(), allowed: false };
    let held = Held::new(&folder_path, &store, folder.clone(), servers, Vec::new());
    assert!(!is_allowed(&store, &folder_path, &folder.fingerprint));
    held.keep().unwrap();
    assert!(is_allowed(&store, &folder_path, &folder.fingerprint));
}
