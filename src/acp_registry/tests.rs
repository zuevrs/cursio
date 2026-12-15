//! The reader of the registry (`acp_registry.rs`), each rule with a test. What is read here is a file that a test makes up, or what a `curl` that the
//! test stages itself says (`testkit::stage`): never the network, never a real `curl`, never a real agent. The place of the cache is given, so a
//! test never touches the folder where Cursio keeps its own files.

use super::*;
use crate::testkit::scratch;
#[cfg(unix)]
use crate::testkit::stage;
use serde_json::json;

/// The platform of the made-up file's binaries, whatever Mac runs the test.
const THIS: &str = "darwin-aarch64";
const NOW: u64 = 1_800_000_000;

fn agent(id: &str, name: &str, distribution: Value) -> Value {
    json!({
        "id": id,
        "name": name,
        "version": "1.0.0",
        "description": format!("{name} does things for you."),
        "website": format!("https://{id}.example/"),
        "distribution": distribution
    })
}

/// A registry of three agents, one for each way of starting one, listed out of order.
fn made_up() -> Value {
    json!({"version": "1.0.0", "agents": [
        agent("zeta", "Zeta Code", json!({"binary": {
            "darwin-aarch64": {"archive": "https://zeta.example/z.tar.gz", "cmd": "./zeta", "args": ["--acp"]},
            "linux-x86_64": {"archive": "https://zeta.example/l.tar.gz", "cmd": "./zeta-linux"}
        }})),
        agent("alpha", "Alpha Agent", json!({"npx": {"package": "@alpha/agent@1.2.3", "args": ["--acp"]}})),
        agent("beta", "beta", json!({"uvx": {"package": "beta-agent@0.3.0", "args": ["acp", "--quiet"]}})),
    ]})
}

fn text_of(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

fn read(value: &Value) -> Registry {
    rows_of(&text_of(value), THIS).expect("a registry that is made up whole is read")
}

fn words(row: &Row) -> Vec<&str> {
    row.command.iter().map(String::as_str).collect()
}

/// A folder of this test's own.
fn folder(name: &str) -> PathBuf {
    let dir = scratch::fresh(name);
    assert!(!cfg!(unix) || !dir.to_string_lossy().contains('\''), "the scripts below quote the folder in single quotes");
    dir
}

/// A `curl` that writes down how it was asked (a line for each word, then `--end`) in `calls` and then runs `answer`, a line of shell.
#[cfg(unix)]
fn curl(dir: &Path, answer: &str) -> PathBuf {
    let here = dir.display();
    stage::executable(
        &dir.join("curl"),
        format!("#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{here}/calls'\nprintf -- '--end\\n' >> '{here}/calls'\n{answer}\n"),
    )
}

/// A `curl` that says what is in the file `answer` of its folder.
#[cfg(unix)]
fn curl_saying(dir: &Path, text: &[u8]) -> PathBuf {
    std::fs::write(dir.join("answer"), text).unwrap();
    curl(dir, &format!("cat '{}/answer'", dir.display()))
}

/// The `curl` of a Windows, where a shell script is no program, is a program of the test's own that the compiler of the tests builds: it writes down how it was asked in `calls` beside it
/// as `curl` above does (a batch file would read the `=` of `=https` as the end of a word, and the test asks for the words as they were given), and then says what is in the file `answer`
/// beside it or, where there is a file `exit` with a number in it, ends with that code and says nothing.
#[cfg(windows)]
const CURL_SOURCE: &str = r#"
use std::io::Write;

fn main() {
    let dir = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let mut calls = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("calls")).unwrap();
    for word in std::env::args().skip(1) {
        writeln!(calls, "{word}").unwrap();
    }
    writeln!(calls, "--end").unwrap();
    drop(calls);
    if let Ok(code) = std::fs::read_to_string(dir.join("exit")) {
        std::process::exit(code.trim().parse().unwrap());
    }
    let body = std::fs::read(dir.join("answer")).unwrap_or_default();
    let _ = std::io::stdout().lock().write_all(&body);
}
"#;

/// The stand-in `curl` of a Windows in `dir`: built there once, whatever it is asked to say after.
#[cfg(windows)]
fn curl_program(dir: &Path) -> PathBuf {
    let program = dir.join("curl.exe");
    if !program.exists() {
        crate::testkit::stage_windows::built(dir, "curl.exe", "registry-curl", CURL_SOURCE).expect("a compiler to build the stand-in with");
    }
    program
}

/// A `curl` that says what is in the file `answer` of its folder.
#[cfg(windows)]
fn curl_saying(dir: &Path, text: &[u8]) -> PathBuf {
    std::fs::write(dir.join("answer"), text).unwrap();
    let _ = std::fs::remove_file(dir.join("exit"));
    curl_program(dir)
}

/// A `curl` that says nothing and ends with the code `code`, as one does that cannot reach the address (6) or that was refused (22).
fn curl_failing(dir: &Path, code: i32) -> PathBuf {
    #[cfg(unix)]
    {
        curl(dir, &format!("exit {code}"))
    }
    #[cfg(windows)]
    {
        std::fs::write(dir.join("exit"), code.to_string()).unwrap();
        curl_program(dir)
    }
}

fn runs(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls")).map_or(0, |calls| calls.lines().filter(|line| *line == "--end").count())
}

fn asked_with(dir: &Path) -> Vec<String> {
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap();
    calls.lines().take_while(|line| *line != "--end").map(str::to_string).collect()
}

fn address(curl: PathBuf) -> Source {
    Source::Address { curl, address: ADDRESS.to_string() }
}

fn file_of(dir: &Path, bytes: &[u8]) -> Source {
    let path = dir.join("registry.json");
    std::fs::write(&path, bytes).unwrap();
    Source::File(path)
}

// ---- the address and how it is asked ---------------------------------------------------------------------------------

#[test]
fn the_address_is_one_https_file_on_the_official_host_and_the_cache_is_a_day() {
    assert_eq!(ADDRESS, "https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json");
    assert_eq!(FRESH_FOR, 24 * 60 * 60);
    assert_eq!(MOST_BYTES, 1024 * 1024);
}

#[test]
fn curl_is_asked_in_the_one_way_of_the_other_looks_and_with_no_redirect_cookie_or_setting_file() {
    let dir = folder("acp-registry-words");
    let source = address(curl_saying(&dir, &text_of(&made_up())));
    let body = fetch(&source).expect("the stand-in answers");
    assert_eq!(body, text_of(&made_up()));
    assert_eq!(
        asked_with(&dir),
        // MENDED to the new fact: the words of every request of the updater (`transport::words`): fifteen seconds to connect (it had ten), and a redirect is https only too. MENDED again: the total is
        // twenty seconds, not forty-five, since a person looks at the page while the list is read (`PATIENCE_SECONDS`).
        ["-q", "--silent", "--fail", "--proto", "=https", "--proto-redir", "=https", "--max-redirs", "0", "--connect-timeout", "15", "--max-time", "20", "--user-agent", "Cursio", "--", ADDRESS],
        "-q: no .curlrc; --fail: an error page is no body; a time to connect and a time in all; https only; no -L, no cookie file, no header of the person's"
    );
}

// MENDED to the new fact: this test said that a curl that ends with 22 (the host answered with an error) is no network. It is the host's answer, and a network that is there; the exit that stands for no
// network here is 6 (a name that did not resolve).
#[test]
fn a_curl_that_is_not_there_or_cannot_ask_at_all_is_no_network() {
    let dir = folder("acp-registry-fails");
    assert_eq!(fetch(&address(curl_failing(&dir, 6))), Err(Why::NoNetwork));
    assert_eq!(fetch(&address(dir.join("no-such-curl"))), Err(Why::NoNetwork));
    assert_eq!(fetch(&Source::File(dir.join("no-such-file"))), Err(Why::NoNetwork));
}

#[test]
fn how_curl_ended_says_what_went_wrong_and_only_a_road_that_is_not_there_is_no_network() {
    // The exit of curl, what it comes to, and how often the stand-in is run for one reading: a failure of the road is asked again twice, what the host answered and a certificate are asked once, and
    // so is a run that used up its time (a person is looking at the page, and the next run would take as long).
    let table = [
        (22, Why::Refused, 1),
        (28, Why::TooSlow, 1),
        (60, Why::NotSecure, 1),
        (51, Why::NotSecure, 1),
        (6, Why::NoNetwork, 3),
        (7, Why::NoNetwork, 3),
        (18, Why::NoNetwork, 3),
        (52, Why::NoNetwork, 3),
    ];
    for (code, why, runs_wanted) in table {
        let dir = folder(&format!("acp-registry-exit-{code}"));
        assert_eq!(fetch(&address(curl_failing(&dir, code))), Err(why), "exit {code}");
        assert_eq!(runs(&dir), runs_wanted, "exit {code}");
    }
}

// ---- one mebibyte ----------------------------------------------------------------------------------------------------

/// A made-up registry padded with spaces to exactly `size` bytes.
fn padded_to(size: usize) -> Vec<u8> {
    let mut bytes = text_of(&made_up());
    assert!(bytes.len() < size);
    bytes.resize(size, b' ');
    bytes
}

#[test]
fn a_file_of_one_mebibyte_is_read_and_one_byte_more_is_too_big() {
    let dir = folder("acp-registry-size");
    let most = MOST_BYTES as usize;
    assert_eq!(fetch(&file_of(&dir, &padded_to(most))).map(|body| body.len()), Ok(most));
    assert_eq!(fetch(&file_of(&dir, &padded_to(most + 1))), Err(Why::TooBig));
    // The same by the program: what it says past the cap is not waited for, and nothing of it is kept.
    let big = curl_saying(&dir, &padded_to(most + 1));
    assert_eq!(fetch(&address(big)), Err(Why::TooBig));
    let fits = curl_saying(&folder("acp-registry-size-fits"), &padded_to(most));
    assert_eq!(fetch(&address(fits)).map(|body| body.len()), Ok(most));
}

#[test]
fn a_cache_that_has_grown_past_the_cap_is_not_read() {
    let dir = folder("acp-registry-cache-size");
    let cache = dir.join("acp-registry.json");
    let mut text = format!("{{\"fetched\":{NOW},\"registry\":{}}}", String::from_utf8(text_of(&made_up())).unwrap()).into_bytes();
    text.resize(MOST_BYTES as usize + 4096, b' ');
    std::fs::write(&cache, &text).unwrap();
    // Nobody answers (6, as the tests beside this one say it): a host that answered with an error (22) is `Why::Refused` and not a missing network.
    let nobody = curl_failing(&dir, 6);
    let look = look(&address(nobody), &cache, NOW, THIS);
    assert!(look.registry.rows.is_empty(), "a swollen file is no copy");
    assert_eq!(look.trouble, Some(Why::NoNetwork));
}

// ---- the rows --------------------------------------------------------------------------------------------------------

#[test]
fn the_rows_of_a_made_up_file_are_read_in_the_order_of_their_names() {
    let registry = read(&made_up());
    assert_eq!(registry.skipped, 0);
    let rows: Vec<(&str, &str, How, Vec<&str>)> = registry.rows.iter().map(|row| (row.id.as_str(), row.name.as_str(), row.how, words(row))).collect();
    assert_eq!(
        rows,
        [
            ("alpha", "Alpha Agent", How::Npx, vec!["npx", "-y", "@alpha/agent@1.2.3", "--acp"]),
            ("beta", "beta", How::Uvx, vec!["uvx", "beta-agent@0.3.0", "acp", "--quiet"]),
            // A binary is its name, as the agent's own archive puts it: the person brings it, Cursio fetches nothing.
            ("zeta", "Zeta Code", How::Binary, vec!["zeta", "--acp"]),
        ]
    );
    assert_eq!(registry.rows[0].about, "Alpha Agent does things for you.");
    assert_eq!(registry.rows[0].homepage, "https://alpha.example/");
}

#[test]
fn a_bare_list_of_agents_is_read_as_well_as_the_object_that_holds_one() {
    let agents = made_up()["agents"].clone();
    assert_eq!(read(&agents).rows.len(), 3);
    assert_eq!(rows_of(b"{\"agents\": []}", THIS), Ok(Registry::default()));
}

#[test]
fn a_file_that_is_not_a_registry_is_unreadable_and_never_a_crash() {
    for body in ["", "null", "42", "\"agents\"", "{}", "{\"agents\": 3}", "{\"agents\": {\"a\": 1}}", "not json", "<html>moved</html>"] {
        assert_eq!(rows_of(body.as_bytes(), THIS), Err(Why::Unreadable), "{body:?}");
    }
    // Nested a hundred thousand deep, which a parser that is not careful answers with a stack overflow.
    let deep = "[".repeat(100_000);
    assert_eq!(rows_of(deep.as_bytes(), THIS), Err(Why::Unreadable));
}

#[test]
fn a_file_cut_short_is_unreadable_at_every_place_it_is_cut() {
    let whole = text_of(&made_up());
    for at in 0..whole.len() {
        // A cut that leaves valid json (a number, the whole) is not the case here: the file is an object, so every proper start is not json.
        assert_eq!(rows_of(&whole[..at], THIS), Err(Why::Unreadable), "cut at {at}");
    }
    assert!(rows_of(&whole, THIS).is_ok());
}

#[test]
fn a_row_with_no_command_is_left_out_and_counted() {
    let mut value = made_up();
    let agents = value["agents"].as_array_mut().unwrap();
    agents.push(json!({"id": "no-way", "name": "No Way"}));
    agents.push(json!({"id": "empty", "name": "Empty", "distribution": {}}));
    agents.push(json!({"id": "no-package", "name": "No package", "distribution": {"npx": {"args": ["--acp"]}}}));
    agents.push(json!({"id": "not-text", "name": "Not text", "distribution": {"npx": {"package": 7}}}));
    agents.push(json!({"id": "not-a-list", "name": "Not a list", "distribution": {"npx": {"package": "x@1", "args": "--acp"}}}));
    agents.push(json!({"id": "no-cmd", "name": "No cmd", "distribution": {"binary": {"darwin-aarch64": {"archive": "https://x.example/a.tgz"}}}}));
    agents.push(json!({"id": "other-mac", "name": "Other Mac", "distribution": {"binary": {"windows-x86_64": {"cmd": "other.exe"}}}}));
    agents.push(json!("a string, not an agent"));
    agents.push(json!(null));
    agents.push(json!({"name": "No id", "distribution": {"npx": {"package": "x@1"}}}));
    let registry = read(&value);
    assert_eq!(registry.rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["alpha", "beta", "zeta"]);
    assert_eq!(registry.skipped, 10);
}

#[test]
fn a_binary_is_taken_for_this_platform_and_by_the_name_of_its_file() {
    let value = json!({"agents": [agent("g", "G", json!({"binary": {
        "darwin-x86_64": {"cmd": "./intel"},
        "darwin-aarch64": {"cmd": "./bin/g-agent", "args": ["acp"]}
    }}))]});
    assert_eq!(words(&read(&value).rows[0]), ["g-agent", "acp"]);
    assert_eq!(words(&rows_of(&text_of(&value), "darwin-x86_64").unwrap().rows[0]), ["intel"]);
    assert!(rows_of(&text_of(&value), "linux-aarch64").unwrap().rows.is_empty());
}

#[test]
fn what_starts_without_a_download_is_chosen_before_a_binary_and_a_bad_way_leaves_the_next() {
    let value = json!({"agents": [
        agent("both", "Both", json!({"binary": {"darwin-aarch64": {"cmd": "./both"}}, "npx": {"package": "both-pkg@2"}})),
        agent("second", "Second", json!({"npx": {"package": "--bad"}, "uvx": {"package": "second-pkg@1"}})),
    ]});
    let registry = read(&value);
    assert_eq!(words(&registry.rows[0]), ["npx", "-y", "both-pkg@2"]);
    assert_eq!(words(&registry.rows[1]), ["uvx", "second-pkg@1"]);
}

#[test]
fn a_word_that_could_be_taken_for_an_option_or_that_hides_what_it_says_is_not_a_command() {
    let hostile = [
        // The package is what npx takes first: a word that begins with a dash would be an option of npx, not what it runs.
        json!({"npx": {"package": "--package=evil"}}),
        json!({"npx": {"package": "-p"}}),
        json!({"uvx": {"package": "--from=evil"}}),
        json!({"binary": {"darwin-aarch64": {"cmd": "-rf"}}}),
        json!({"binary": {"darwin-aarch64": {"cmd": "../up"}}}),
        json!({"binary": {"darwin-aarch64": {"cmd": "has space"}}}),
        json!({"binary": {"darwin-aarch64": {"cmd": ".hidden"}}}),
        // White space, a control character or a sign that takes no room and reorders the line (a right-to-left override) in a word.
        json!({"npx": {"package": "two words"}}),
        json!({"npx": {"package": "tab\there"}}),
        json!({"npx": {"package": "line\nbreak"}}),
        json!({"npx": {"package": "esc\u{1b}[31m"}}),
        json!({"npx": {"package": "nul\u{0}x"}}),
        json!({"npx": {"package": "ok@1", "args": ["fine", "bidi\u{202e}evil"]}}),
        json!({"npx": {"package": "ok@1", "args": ["new\nline"]}}),
        json!({"npx": {"package": "ok@1", "args": ["zero\u{200b}width"]}}),
        // More words than the form takes, and a word longer than it takes.
        json!({"npx": {"package": "ok@1", "args": vec!["a"; 60]}}),
        json!({"npx": {"package": "ok@1", "args": ["x".repeat(401)]}}),
        json!({"npx": {"package": "p".repeat(401)}}),
        json!({"npx": {"package": ""}}),
    ];
    for (n, distribution) in hostile.into_iter().enumerate() {
        let value = json!({"agents": [agent("h", "Hostile", distribution.clone())]});
        let registry = read(&value);
        assert!(registry.rows.is_empty() && registry.skipped == 1, "{n}: {distribution}");
    }
}

#[test]
fn a_command_with_shell_characters_is_shown_as_text_and_is_one_quoted_line_that_reads_back_as_the_same_words() {
    let evil = "evil$(id);rm|cat&x>y`z`";
    let value = json!({"agents": [agent("e", "Evil", json!({"npx": {"package": evil, "args": ["--flag=a;b", "$HOME", "it's", "say \"hi\"", "back\\slash", "$(touch pwned)"]}}))]});
    let registry = read(&value);
    assert_eq!(registry.rows.len(), 1, "it is a row to read, shown as the text it is");
    let row = &registry.rows[0];
    assert_eq!(words(row), ["npx", "-y", evil, "--flag=a;b", "$HOME", "it's", "say \"hi\"", "back\\slash", "$(touch pwned)"]);
    // The line that the form shows puts each such word in quotes, and the form's own reader gives the very words back.
    let line = row.line();
    assert!(line.starts_with("npx -y \"evil$(id);rm"), "{line}");
    assert_eq!(catalogue::split_command_line(&line).unwrap(), row.command);
    // The form would take it as data: the program is `npx`, and every other word is a word of its own, never read by a shell.
    let own = catalogue::from_form(&row.form_name(), &line, "", &[]).expect("the form takes it");
    assert_eq!(own.command, "npx");
    assert_eq!(own.args, row.command[1..]);
    assert!(!std::path::Path::new("pwned").exists(), "nothing was run");
}

#[test]
fn a_word_of_the_command_with_a_space_or_a_quote_reads_back_as_one_word() {
    let value = json!({"agents": [agent("q", "Q", json!({"npx": {"package": "q@1", "args": ["a b", "'c'", "\"d\"", "", "e  f"]}}))]});
    let row = &read(&value).rows[0];
    assert_eq!(catalogue::split_command_line(&row.line()).unwrap(), row.command);
}

#[test]
fn the_text_of_a_row_is_one_line_with_no_control_sign_cut_whole_and_never_markup_that_is_read() {
    let one = |name: &str, about: &str| {
        let value = json!({"agents": [{"id": "t", "name": name, "description": about, "website": "https://t.example/", "distribution": {"npx": {"package": "t@1"}}}]});
        let row = read(&value).rows[0].clone();
        (row.name, row.about)
    };
    let (name, about) = one("  Tidy\u{202e}  \n Name\t", &format!("<b>bold</b>\n\nsecond\u{1b}[31m line\u{0} {}", "word ".repeat(100)));
    assert_eq!(name, "Tidy Name");
    assert!(!about.chars().any(|ch| ch.is_control() || ch == '\u{202e}'), "{about:?}");
    assert!(about.starts_with("<b>bold</b> second[31m line word"), "markup is only letters here: {about:?}");
    assert!(about.chars().count() <= MOST_ABOUT && !about.ends_with(' '), "{}", about.chars().count());
    // A family of emoji (five signs joined) that stands where the text is cut is whole or gone, never torn.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let (_, torn) = one("Family", &format!("{}{family}", "x".repeat(MOST_ABOUT - 3)));
    assert_eq!(torn, "x".repeat(MOST_ABOUT - 3), "the five signs would not all fit: none is kept");
    let (_, whole) = one("Family", &format!("{}{family}", "x".repeat(MOST_ABOUT - 5)));
    assert!(whole.ends_with(family), "five signs fit and the family stays whole");
    // What a name says is cut as the name of a row is, and a name of nothing but signs that are not seen is the id.
    let (long_name, _) = one(&"n".repeat(500), "");
    assert_eq!(long_name.chars().count(), MOST_NAME_SHOWN);
    assert_eq!(one("\u{200b}\u{202e}", "").0, "t");
}

#[test]
fn a_name_and_an_id_that_are_not_there_or_are_odd_give_the_row_what_it_can() {
    let value = json!({"agents": [
        {"id": "no-name", "distribution": {"npx": {"package": "n@1"}}},
        {"id": "odd name!", "name": "Odd", "distribution": {"npx": {"package": "o@1"}}},
        {"id": "-dash", "name": "Dash", "distribution": {"npx": {"package": "d@1"}}},
        {"id": "x".repeat(65), "name": "Long id", "distribution": {"npx": {"package": "l@1"}}},
        {"id": "numbers", "name": 7, "description": ["no"], "distribution": {"npx": {"package": "m@1"}}},
    ]});
    let registry = read(&value);
    let seen: Vec<(&str, &str, &str)> = registry.rows.iter().map(|row| (row.id.as_str(), row.name.as_str(), row.about.as_str())).collect();
    assert_eq!(seen, [("no-name", "no-name", ""), ("numbers", "numbers", "")]);
    assert_eq!(registry.skipped, 3);
}

#[test]
fn the_first_of_two_rows_with_one_id_is_kept_and_the_other_counted() {
    let value = json!({"agents": [
        agent("same", "First", json!({"npx": {"package": "first@1"}})),
        agent("same", "Second", json!({"npx": {"package": "second@1"}})),
    ]});
    let registry = read(&value);
    assert_eq!(registry.rows.len(), 1);
    assert_eq!(registry.rows[0].name, "First");
    assert_eq!(registry.skipped, 1);
}

#[test]
fn more_rows_than_the_most_are_not_read_and_are_counted() {
    let agents: Vec<Value> = (0..MOST_ROWS + 25).map(|n| agent(&format!("a{n}"), &format!("Agent {n}"), json!({"npx": {"package": format!("p{n}@1")}}))).collect();
    let registry = read(&json!({"agents": agents}));
    assert_eq!(registry.rows.len(), MOST_ROWS);
    assert_eq!(registry.skipped, 25);
}

#[test]
fn a_homepage_is_an_https_address_from_the_first_key_that_has_one_and_nothing_else() {
    let page = |keys: Value| {
        let mut value = agent("h", "H", json!({"npx": {"package": "h@1"}}));
        value.as_object_mut().unwrap().remove("website");
        for (key, address) in keys.as_object().unwrap() {
            value[key] = address.clone();
        }
        read(&json!({"agents": [value]})).rows[0].homepage.clone()
    };
    assert_eq!(page(json!({"website": "https://w.example/a"})), "https://w.example/a");
    assert_eq!(page(json!({"repository": "https://github.com/o/r"})), "https://github.com/o/r");
    assert_eq!(page(json!({"website": "https://w.example/", "repository": "https://github.com/o/r"})), "https://w.example/");
    // A page that is not https, that has no host, or that is odd is no homepage, and the next key is looked at.
    for bad in ["http://w.example/", "javascript:alert(1)", "file:///etc/passwd", "ftp://w.example/", "https://", "https:///x", "//w.example/", "w.example", "https://w.example/ x", "https://w.example/\n", "https://w\u{202e}.example/"] {
        assert_eq!(page(json!({"website": bad})), "", "{bad:?}");
        assert_eq!(page(json!({"website": bad, "repository": "https://github.com/o/r"})), "https://github.com/o/r", "{bad:?}");
    }
    assert_eq!(page(json!({"website": format!("https://w.example/{}", "a".repeat(300))})), "");
}

// ---- what the form is given ------------------------------------------------------------------------------------------

#[test]
fn the_name_for_the_form_is_one_that_the_form_takes_whatever_the_registry_called_the_agent() {
    for name in ["Alpha Agent", "Cline (VS Code)", "C++ Agent", "Agent -- two", "Ünïcode Agent", "100% Ready!", "<script>x</script>", "x".repeat(200).as_str(), "***", "  ", "--", "a--b"] {
        let value = json!({"agents": [{"id": "an-id", "name": name, "distribution": {"npx": {"package": "x@1"}}}]});
        let registry = read(&value);
        let Some(row) = registry.rows.first() else { panic!("{name:?} has a row") };
        let given = row.form_name();
        assert_eq!(catalogue::check_name(&given).as_deref(), Ok(given.as_str()), "{name:?} gave {given:?}");
    }
    let value = json!({"agents": [{"id": "an-id", "name": "***", "distribution": {"npx": {"package": "x@1"}}}]});
    assert_eq!(read(&value).rows[0].form_name(), "an-id", "a name of no letters is the id");
}

#[test]
fn every_row_of_the_made_up_file_is_one_that_the_form_would_take_as_it_is() {
    for row in read(&made_up()).rows {
        let own = catalogue::from_form(&row.form_name(), &row.line(), "", &[]).unwrap_or_else(|why| panic!("{}: {why}", row.id));
        assert_eq!(own.command, row.command[0]);
        assert_eq!(own.args, row.command[1..]);
        assert!(own.env.is_empty(), "what the registry may say about variables is never put in the form");
    }
}

// ---- which rows an agent is the same as -------------------------------------------------------------------------------

fn row_of(command: &[&str]) -> Row {
    Row { id: "r".into(), name: "R".into(), about: String::new(), homepage: String::new(), how: How::Npx, command: command.iter().map(|word| word.to_string()).collect() }
}

fn known(command: &[&str]) -> Vec<String> {
    command.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_row_is_known_by_the_command_of_an_agent_that_starts_the_same_one_whatever_version_it_says() {
    let row = row_of(&["npx", "-y", "@agentclientprotocol/claude-agent-acp@0.100.0"]);
    assert!(row.is_known_by(&known(&["npx", "-y", "@agentclientprotocol/claude-agent-acp@0.99.0"])), "the card pins an older version");
    assert!(row.is_known_by(&known(&["npx", "-y", "@agentclientprotocol/claude-agent-acp"])), "and one with none");
    assert!(row_of(&["npx", "-y", "pi-acp"]).is_known_by(&known(&["npx", "-y", "pi-acp@0.0.35"])));
    // Another package, another program, other words after the package, or another way to start it, is another agent.
    assert!(!row.is_known_by(&known(&["npx", "-y", "@agentclientprotocol/codex-acp@2.3.0"])));
    assert!(!row.is_known_by(&known(&["uvx", "-y", "@agentclientprotocol/claude-agent-acp@0.99.0"])));
    assert!(!row.is_known_by(&known(&["npx", "-y", "@agentclientprotocol/claude-agent-acp@0.99.0", "--acp"])));
    assert!(!row.is_known_by(&known(&["claude-agent-acp"])));
    assert!(!row.is_known_by(&[]));
    // A binary is known by its name and words.
    assert!(row_of(&["goose", "acp"]).is_known_by(&known(&["goose", "acp"])));
    assert!(!row_of(&["goose", "acp"]).is_known_by(&known(&["goose"])));
}

// ---- the words a person types ---------------------------------------------------------------------------------------

#[test]
fn what_is_typed_narrows_the_rows_to_the_ones_that_have_every_word_in_them_in_any_case() {
    let rows = read(&made_up()).rows;
    let ids = |query: &str| narrowed(&rows, query).iter().map(|row| row.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(""), ["alpha", "beta", "zeta"]);
    assert_eq!(ids("   "), ["alpha", "beta", "zeta"]);
    assert_eq!(ids("ALPHA"), ["alpha"]);
    assert_eq!(ids("zeta code"), ["zeta"]);
    assert_eq!(ids("code zeta"), ["zeta"]);
    assert_eq!(ids("does things"), ["alpha", "beta", "zeta"], "the words of what a row says of itself count");
    assert_eq!(ids("uvx"), ["beta"], "so does the program that starts it");
    assert_eq!(ids("agent"), ["alpha", "beta"], "Alpha Agent by its name, beta by the package that starts it");
    assert!(ids("alpha zeta").is_empty());
    assert!(ids("no such agent").is_empty());
}

// ---- the cache and the day ----------------------------------------------------------------------------------------

#[test]
fn a_copy_that_is_less_than_a_day_old_is_read_and_nothing_is_asked() {
    let dir = folder("acp-registry-fresh");
    let cache = dir.join("acp-registry.json");
    let program = curl_saying(&dir, &text_of(&made_up()));
    let source = address(program);
    // The first look asks, keeps the file and says it was just made.
    let first = look(&source, &cache, NOW, THIS);
    assert_eq!((first.asked, first.age, first.trouble), (true, Some(0), None));
    assert_eq!(first.registry.rows.len(), 3);
    assert_eq!(runs(&dir), 1);
    // Every look that follows within the day reads the file, and the stand-in is not run again.
    for later in [1, 60, 3600, FRESH_FOR - 1] {
        let again = look(&source, &cache, NOW + later, THIS);
        assert_eq!((again.asked, again.age, again.trouble), (false, Some(later), None), "after {later} s");
        assert_eq!(again.registry, first.registry);
    }
    assert_eq!(runs(&dir), 1, "no request inside the day");
}

#[test]
fn a_copy_that_is_a_day_old_is_asked_for_again_and_replaced() {
    let dir = folder("acp-registry-stale");
    let cache = dir.join("acp-registry.json");
    let source = address(curl_saying(&dir, &text_of(&made_up())));
    look(&source, &cache, NOW, THIS);
    let next = json!({"agents": [agent("only", "Only One", json!({"npx": {"package": "only@1"}}))]});
    std::fs::write(dir.join("answer"), text_of(&next)).unwrap();
    let again = look(&source, &cache, NOW + FRESH_FOR, THIS);
    assert_eq!((again.asked, again.age, again.trouble), (true, Some(0), None));
    assert_eq!(again.registry.rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["only"]);
    assert_eq!(runs(&dir), 2);
    // The new file is what is kept now.
    let kept = look(&source, &cache, NOW + FRESH_FOR + 5, THIS);
    assert_eq!((kept.asked, kept.age), (false, Some(5)));
    assert_eq!(kept.registry, again.registry);
}

#[test]
fn with_no_network_the_old_copy_is_shown_with_its_age_and_it_is_not_thrown_away() {
    let dir = folder("acp-registry-offline");
    let cache = dir.join("acp-registry.json");
    look(&address(curl_saying(&dir, &text_of(&made_up()))), &cache, NOW, THIS);
    let off = address(curl_failing(&dir, 6));
    let three_days = 3 * FRESH_FOR;
    let seen = look(&off, &cache, NOW + three_days, THIS);
    assert_eq!((seen.asked, seen.age, seen.trouble), (true, Some(three_days), Some(Why::NoNetwork)));
    assert_eq!(seen.registry.rows.len(), 3);
    // And the next look, still off, finds the same copy, with the age it has grown to.
    let later = look(&off, &cache, NOW + three_days + 100, THIS);
    assert_eq!((later.age, later.registry.rows.len()), (Some(three_days + 100), 3));
}

#[test]
fn with_no_network_and_no_copy_there_is_nothing_but_the_word_that_there_is_no_network() {
    let dir = folder("acp-registry-nothing");
    let cache = dir.join("acp-registry.json");
    let seen = look(&address(curl_failing(&dir, 6)), &cache, NOW, THIS);
    assert_eq!((seen.asked, seen.age, seen.trouble), (true, None, Some(Why::NoNetwork)));
    assert!(seen.registry.rows.is_empty());
    assert!(!cache.exists(), "nothing is kept for an answer that did not come");
}

#[test]
fn a_host_that_answers_badly_or_not_in_time_leaves_the_old_copy_and_is_told_for_what_it_is() {
    let dir = folder("acp-registry-badly");
    let cache = dir.join("acp-registry.json");
    look(&address(curl_saying(&dir, &text_of(&made_up()))), &cache, NOW, THIS);
    let before = std::fs::read(&cache).unwrap();
    for (code, why) in [(22, Why::Refused), (28, Why::TooSlow), (60, Why::NotSecure)] {
        let seen = look(&address(curl_failing(&dir, code)), &cache, NOW + 2 * FRESH_FOR, THIS);
        assert_eq!((seen.age, seen.trouble, seen.registry.rows.len()), (Some(2 * FRESH_FOR), Some(why), 3), "exit {code}");
        assert_eq!(std::fs::read(&cache).unwrap(), before, "exit {code}: the copy that was good is still the one that is kept");
    }
}

#[test]
fn an_answer_that_is_not_a_registry_is_told_and_is_never_kept_so_it_cannot_stand_for_a_day() {
    let dir = folder("acp-registry-wrong");
    let cache = dir.join("acp-registry.json");
    for answer in [&b"<html>Moved</html>"[..], b"{\"agents\": []}", b"{\"hello\": 1}", &text_of(&json!({"agents": [{"id": "a"}]}))[..]] {
        let seen = look(&address(curl_saying(&dir, answer)), &cache, NOW, THIS);
        assert_eq!((seen.age, seen.trouble), (None, Some(Why::Unreadable)), "{}", String::from_utf8_lossy(answer));
        assert!(!cache.exists(), "{}", String::from_utf8_lossy(answer));
    }
    // One that is too big is told as it is.
    let seen = look(&address(curl_saying(&dir, &padded_to(MOST_BYTES as usize + 1))), &cache, NOW, THIS);
    assert_eq!(seen.trouble, Some(Why::TooBig));
    assert!(!cache.exists());
}

#[test]
fn a_wrong_answer_leaves_the_good_old_copy_where_it_was_and_shows_it() {
    let dir = folder("acp-registry-keeps");
    let cache = dir.join("acp-registry.json");
    look(&address(curl_saying(&dir, &text_of(&made_up()))), &cache, NOW, THIS);
    let before = std::fs::read(&cache).unwrap();
    let seen = look(&address(curl_saying(&dir, b"<html>captive portal</html>")), &cache, NOW + 2 * FRESH_FOR, THIS);
    assert_eq!((seen.age, seen.trouble, seen.registry.rows.len()), (Some(2 * FRESH_FOR), Some(Why::Unreadable), 3));
    assert_eq!(std::fs::read(&cache).unwrap(), before);
}

#[test]
fn a_copy_that_is_damaged_or_dated_in_the_future_is_no_copy() {
    let dir = folder("acp-registry-damaged");
    let cache = dir.join("acp-registry.json");
    let body = String::from_utf8(text_of(&made_up())).unwrap();
    let source = address(curl_saying(&dir, body.as_bytes()));
    for text in [String::new(), "not json".to_string(), "{}".to_string(), format!("{{\"fetched\":{NOW}}}"), format!("{{\"fetched\":\"soon\",\"registry\":{body}}}"), format!("{{\"fetched\":{},\"registry\":{body}}}", NOW + 5000), format!("{{\"fetched\":{NOW},\"registry\":{{\"agents\":[]}}}}")] {
        std::fs::write(&cache, &text).unwrap();
        let before = runs(&dir);
        let seen = look(&source, &cache, NOW, THIS);
        assert_eq!((seen.asked, seen.trouble, seen.registry.rows.len()), (true, None, 3), "{text:.60}");
        assert_eq!(runs(&dir), before + 1, "{text:.60}");
    }
}

// Stays on Unix: what is asserted is the mode of the file, `0o600`, which only a Unix has (the twin below asserts the rest).
#[cfg(unix)]
#[test]
fn the_copy_is_one_file_whole_that_only_the_person_may_read_and_it_names_the_time_it_was_made() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = folder("acp-registry-file");
    let cache = dir.join("deeper").join("acp-registry.json");
    look(&address(curl_saying(&dir, &text_of(&made_up()))), &cache, NOW, THIS);
    let kept: Value = serde_json::from_slice(&std::fs::read(&cache).unwrap()).unwrap();
    assert_eq!(kept["fetched"], NOW);
    assert_eq!(kept["registry"], made_up());
    assert_eq!(std::fs::metadata(&cache).unwrap().permissions().mode() & 0o777, 0o600);
    let names: Vec<String> = std::fs::read_dir(cache.parent().unwrap()).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["acp-registry.json"], "nothing is left beside it");
}

#[cfg(windows)]
#[test]
fn the_copy_is_one_file_whole_and_it_names_the_time_it_was_made_on_windows() {
    let dir = folder("acp-registry-file");
    let cache = dir.join("deeper").join("acp-registry.json");
    look(&address(curl_saying(&dir, &text_of(&made_up()))), &cache, NOW, THIS);
    let kept: Value = serde_json::from_slice(&std::fs::read(&cache).unwrap()).unwrap();
    assert_eq!(kept["fetched"], NOW);
    assert_eq!(kept["registry"], made_up());
    let names: Vec<String> = std::fs::read_dir(cache.parent().unwrap()).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["acp-registry.json"], "nothing is left beside it");
}

#[test]
fn the_cache_lies_in_the_data_folder_of_cursio_under_one_name() {
    assert_eq!(cache_path(), crate::config::data_dir().join("acp-registry.json"));
}

#[test]
fn the_platform_is_named_as_the_registry_names_it() {
    let name = platform();
    assert!(["darwin", "linux", "windows"].iter().any(|os| name.starts_with(&format!("{os}-"))), "{name}");
    assert!(name.ends_with("-aarch64") || name.ends_with("-x86_64"), "{name}");
}

// ---- a file as a source ---------------------------------------------------------------------------------------------

#[test]
fn a_file_stands_in_for_the_address_through_the_same_look() {
    let dir = folder("acp-registry-file-source");
    let cache = dir.join("acp-registry.json");
    let seen = look(&file_of(&dir, &text_of(&made_up())), &cache, NOW, THIS);
    assert_eq!((seen.asked, seen.age, seen.trouble, seen.registry.rows.len()), (true, Some(0), None, 3));
    assert!(cache.exists());
}
