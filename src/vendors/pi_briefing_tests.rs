//! The extension that Cursio puts in pi's folder (`extensions/pi.ts`), run under node as pi runs it, with a stand-in `cursio` that answers `hint --start`: in a pane of Cursio it adds the
//! words of the briefing to the system prompt that pi hands it, from one asking of the command, and it leaves as they were a prompt that holds the words already, a start with nothing to
//! say, a place that is not a pane of Cursio and a pane with no `cursio` to ask. The way that Cursio's own start line carries the words is `briefing_flag_tests`; the channels meet in the
//! one text, `Config::session_note`, which `cursio hint --start` prints (`hint::start_tests`) and which this test hands to the stand-in.

#[cfg(unix)]
#[test]
fn pi_extension_adds_the_briefing_to_the_prompt_of_a_run_in_a_pane_once_and_leaves_every_other_case_as_it_was() {
    use crate::config::Config;
    use serde_json::{Value, json};

    let Some(node) = ["node", "/opt/homebrew/bin/node", "/usr/local/bin/node"]
        .into_iter()
        .find(|bin| std::process::Command::new(bin).arg("-v").output().is_ok_and(|o| o.status.success()))
    else {
        return;
    };
    let note = Config { tell_agents: true, ..Config::default() }.session_note().expect("with `tell_agents` on there is a note");
    let note_word: &str = &note;

    let dir = crate::testkit::scratch::fresh("pi-briefing");
    let extension = dir.join("cursio.ts");
    std::fs::write(&extension, crate::plugins::Which::Pi.source()).unwrap();
    let asked = dir.join("asked");

    // A shell script and not a node program, for the reason that the other test of this extension gives (`mcp_library`): the extension waits a few seconds for the answer, and a runtime that
    // loads its modules is the dearest part of that on a busy machine.
    let fake_cursio = dir.join("fake-cursio");
    crate::testkit::stage::executable(
        &fake_cursio,
        r#"#!/bin/sh
# Answers `hint --start` as `cursio` does: the words of the note while there are any (agents are let be told) and a pane of Cursio is asking, nothing otherwise. A line is added to
# $ASKED each time it is asked.
case "$*" in
  "hint --start")
    echo asked >> "$ASKED"
    if [ -n "$CURSIO_PANE" ] && [ -n "$NOTE" ]; then printf '%s\n' "$NOTE"; fi
    ;;
  *)
    exit 3
    ;;
esac
"#,
    );
    crate::testkit::stage::first_run(&fake_cursio);

    // pi tells the terminal through /dev/tty, except where the platform has none, and then through standard output. The runner says it has none and keeps what was written, so that the run
    // neither writes into the terminal of whoever runs this test nor loses what the extension reported.
    let runner = dir.join("run.mjs");
    std::fs::write(
        &runner,
        format!(
            r#"import ext from {extension:?};
Object.defineProperty(process, "platform", {{ value: "win32" }});
const handlers = new Map();
ext({{ on(name, fn) {{ handlers.set(name, fn); }} }});
const said = [];
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk) => {{ said.push(String(chunk)); return true; }};
const ask = handlers.get("before_agent_start");
const prompt = process.env.RUN_PROMPT;
const first = ask ? ask({{ prompt: "hi", systemPrompt: prompt }}) : "no handler";
const second = ask ? ask({{ prompt: "and again", systemPrompt: prompt }}) : "no handler";
process.stdout.write = write;
console.log(JSON.stringify({{ events: [...handlers.keys()], first: first ?? null, second: second ?? null, said }}));
"#,
            extension = extension.to_string_lossy()
        ),
    )
    .unwrap();

    let run = |envs: &[(&str, &str)]| -> Value {
        let mut cmd = std::process::Command::new(node);
        cmd.arg(&runner).env("CURSIO_BIN", &fake_cursio).env("ASKED", &asked);
        for gone in ["CURSIO_TOOLS", "CURSIO_CHAT", "CURSIO_MCP_ARGS", "CURSIO_CONFIG", "WARP_CLI_AGENT_PROTOCOL_VERSION", "CURSIO_PANE", "NOTE", "RUN_PROMPT"] {
            cmd.env_remove(gone);
        }
        for (key, value) in envs {
            cmd.env(key, value);
        }
        let _ = std::fs::remove_file(&asked);
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let times_asked = || std::fs::read_to_string(&asked).map(|log| log.lines().count()).unwrap_or(0);
    let told_the_terminal = |said: &Value| -> usize {
        said["said"].as_array().unwrap().iter().filter(|line| line.as_str().unwrap().contains("warp://cli-agent") && line.as_str().unwrap().contains("\"event\":\"prompt_submit\"")).count()
    };

    let base = "You are pi, a coding agent.";
    let pane = [("WARP_CLI_AGENT_PROTOCOL_VERSION", "1"), ("CURSIO_PANE", "7")];

    // 1. In a pane of Cursio the words are added to the prompt of the run as they are, for each prompt, and the command was asked once for both. The status is told as it always was.
    let added = run(&[pane[0], pane[1], ("NOTE", note_word), ("RUN_PROMPT", base)]);
    let expected = format!("{base}\n\n{note}");
    let expected_word: &str = &expected;
    assert!(added["events"].as_array().unwrap().iter().any(|event| event == "before_agent_start"), "{added}");
    assert_eq!(added["first"], json!({"systemPrompt": expected}), "{added}");
    assert_eq!(added["second"], json!({"systemPrompt": expected}), "{added}");
    assert_eq!(times_asked(), 1, "the words are asked of `cursio` once for a run of pi, not for each prompt");
    assert_eq!(told_the_terminal(&added), 2, "{added}");

    // 2. A prompt that holds the words already (the flag of Cursio's own start line put them there) is left as it is: no second copy.
    let held = run(&[pane[0], pane[1], ("NOTE", note_word), ("RUN_PROMPT", expected_word)]);
    assert_eq!((&held["first"], &held["second"]), (&Value::Null, &Value::Null), "{held}");

    // 3. Nothing to say (the person has not let agents be told): the prompt goes as it was, and the status is still told.
    let silent = run(&[pane[0], pane[1], ("RUN_PROMPT", base)]);
    assert_eq!((&silent["first"], &silent["second"]), (&Value::Null, &Value::Null), "{silent}");
    assert_eq!(times_asked(), 1);
    assert_eq!(told_the_terminal(&silent), 2, "{silent}");

    // 4. Outside a pane of Cursio the extension does nothing at all: it takes no hook, and `cursio` is not asked.
    let outside = run(&[("NOTE", note_word), ("RUN_PROMPT", base)]);
    assert_eq!(outside["events"], json!([]), "{outside}");
    assert_eq!(outside["first"], json!("no handler"), "{outside}");
    assert_eq!(times_asked(), 0, "a pi that is not in a pane of Cursio asks nothing of it");

    // 5. A `cursio` that is there and fails: pi starts as it always did, and the status is still told.
    let failing = dir.join("failing-cursio");
    crate::testkit::stage::executable(&failing, "#!/bin/sh\nexit 3\n");
    crate::testkit::stage::first_run(&failing);
    let failed = run(&[pane[0], pane[1], ("NOTE", note_word), ("RUN_PROMPT", base), ("CURSIO_BIN", failing.to_str().unwrap())]);
    assert_eq!((&failed["first"], &failed["second"]), (&Value::Null, &Value::Null), "{failed}");
    assert_eq!(told_the_terminal(&failed), 2, "{failed}");

    // 5b. A pane whose `cursio` is not there at all. MENDED to the new fact: this case stood as "pi starts as it always did", with the status told, from a path that was not there. The program
    // that the pane names being gone, the extension now takes no hook and says nothing (`extension_program_gone_tests` holds it for both extensions).
    let lost = run(&[pane[0], pane[1], ("NOTE", note_word), ("RUN_PROMPT", base), ("CURSIO_BIN", "/nonexistent/cursio")]);
    assert_eq!(lost["events"], json!([]), "{lost}");
    assert_eq!(lost["first"], json!("no handler"), "{lost}");
    assert_eq!(told_the_terminal(&lost), 0, "{lost}");

    // 6. A prompt that pi did not hand over is not made up: the words are added to something, never put in its place.
    let none = run(&[pane[0], pane[1], ("NOTE", note_word)]);
    assert_eq!((&none["first"], &none["second"]), (&Value::Null, &Value::Null), "{none}");
}
