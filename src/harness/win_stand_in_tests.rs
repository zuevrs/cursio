//! The stand-in agents of the scenes on Windows (`release/windows/scenes/stand_in_*.ps1`). A Thread is shown against a program that is no agent: it must answer what a
//! Thread asks of an agent (`initialize`, `session/new`, `session/prompt` with a chunk of the answer, a tool call and the end of the turn, and `session/cancel`), and it must never
//! be able to reach a model, a network or a file of the project. The first tests read the text of the scripts, so that they run on every system (a Mac reads what a Windows PC runs);
//! the last one, which only a Windows build runs, starts the script as a Thread does and talks to it.

const ACP: &str = include_str!("../../release/windows/scenes/stand_in_acp.ps1");
const PLAIN: &str = include_str!("../../release/windows/scenes/stand_in_agent.ps1");
const TOOL: &str = include_str!("../../release/windows/tools/scene.ps1");

#[test]
fn the_stand_in_that_makes_a_tool_call_names_every_method_a_thread_asks_of_an_agent_and_every_word_of_a_turn() {
    for method in ["initialize", "session/new", "session/prompt", "session/cancel"] {
        assert!(ACP.contains(&format!("'{method}' {{")), "stand_in_acp.ps1 does not answer {method}");
    }
    for word in ["protocolVersion", "agentInfo", "agentCapabilities", "authMethods", "sessionId", "stopReason", "agent_message_chunk", "tool_call", "tool_call_update", "toolCallId"] {
        assert!(ACP.contains(word), "stand_in_acp.ps1 never says {word}");
    }
    for word in ["in_progress", "completed", "end_turn", "cancelled", "-32601"] {
        assert!(ACP.contains(&format!("'{word}'")) || word == "-32601" && ACP.contains(word), "stand_in_acp.ps1 never says {word}");
    }
    // What a turn is, in the order that an agent says it: some of the answer, the call, what it came to, more of the answer, the end.
    let said = ACP.find("Say $session \"You said").expect("it says the message back");
    let call = ACP.find("sessionUpdate = 'tool_call';").expect("it makes a tool call");
    let came_to = ACP.find("sessionUpdate = 'tool_call_update'").expect("it says what the call came to");
    let more = ACP.rfind("Say $session").expect("it says more");
    let end = ACP.rfind("Finish $got.id 'end_turn'").expect("it ends the turn");
    assert!(said < call && call < came_to && came_to < more && more < end, "the turn is not in the order of an agent's: {said} {call} {came_to} {more} {end}");
    // One message to a line: the JSON is compact, and each message is written and flushed whole.
    assert!(ACP.contains("ConvertTo-Json -Depth 10 -Compress") && ACP.contains("[Console]::Out.Flush()"));
    // The sixty lines of a long answer are one chunk of the answer, and a slow turn goes on until it is cancelled: both are what a scene wants to look at.
    assert!(ACP.contains("1..60") && ACP.contains("-match 'slow'") && ACP.contains("-match 'long'"));
    // A message that says `ask` is answered by the question of an agent that wants leave (the rail and the Thread have something to ask the person), with the two ways that an
    // agent offers to answer it, and the turn goes on with the one that was chosen: the words of the request and of what a client answers it with.
    for word in ["session/request_permission", "toolCall", "options", "optionId", "allow_once", "reject_once", "outcome", "selected"] {
        assert!(ACP.contains(word), "stand_in_acp.ps1 never says {word}");
    }
    assert!(ACP.contains("-match '\\bask\\b'"), "the question is asked of a message that has the word ask in it, and not of every word that has the letters in it");
    let asks = ACP.find("method = 'session/request_permission'").expect("it asks");
    let goes_on = ACP.find("You chose: ").expect("it says what was chosen");
    assert!(asks < goes_on, "the question is asked before the answer to it is told");
}

#[test]
fn the_stand_ins_are_ascii_for_the_powershell_that_reads_them_and_reach_nothing() {
    for (name, text) in [("stand_in_acp.ps1", ACP), ("stand_in_agent.ps1", PLAIN), ("scene.ps1", TOOL)] {
        assert!(text.bytes().all(|byte| byte < 128), "{name} is read by Windows PowerShell 5.1 as the PC's own code page: it is ASCII");
    }
    // No network, no program, no file of the project, no way to run text: what is said is the one thing that a stand-in does.
    let lower = ACP.to_ascii_lowercase();
    for word in [
        "invoke-webrequest",
        "invoke-restmethod",
        "invoke-expression",
        "invoke-command",
        "start-process",
        "start-job",
        "system.net",
        "webclient",
        "http:",
        "https:",
        "curl",
        "wget",
        "get-content",
        "set-content",
        "add-content",
        "out-file",
        "new-item",
        "remove-item",
        "copy-item",
        "[system.io.file]",
        "iex ",
        "&(",
        "& $",
    ] {
        assert!(!lower.contains(word), "stand_in_acp.ps1 has `{word}`: a stand-in reads no file, runs no program and reaches no network");
    }
}

#[test]
fn the_scene_tool_puts_a_copy_of_the_stand_in_in_every_world_and_starts_a_thread_of_it() {
    assert!(TOOL.contains("'stand_in_acp.ps1'"), "scene.ps1 does not copy stand_in_acp.ps1 into the world");
    assert!(TOOL.contains(".Replace('{{ACP}}', $acp)"), "scene.ps1 does not give a scene {{ACP}}");
    assert!(TOOL.contains("-File ' + $acp"), "a Thread of a scene is not started on the stand-in that makes a tool call");
    assert!(TOOL.contains(".Replace('{{THREAD}}', $thread)"));
    // The line is the one that the app itself writes, with Cursio's own program named by the variable of the pane, and not a name that a shell would find on its PATH: a scene that
    // typed `cursio acp` went round the first place a Thread stopped on Windows (`os_shell::with_bin_for`).
    assert!(TOOL.contains("$thread = '\"$CURSIO_BIN\" acp --name Stand-in -- powershell"), "the line of a Thread of a scene is not the line that the app writes");
    assert!(TOOL.contains("'stand_in_agent.ps1'"), "the first stand-in is still there for the scenes that name it");
    assert!(TOOL.contains("-NoProfile -ExecutionPolicy Bypass"), "the stand-in is started with no profile of the person's");
}

#[test]
fn the_scene_of_a_thread_starts_it_puts_a_file_on_a_message_sends_it_finds_in_the_answer_and_looks_at_three_widths() {
    let scene = include_str!("../../release/windows/scenes/13_thread.txt");
    let page = include_str!("../../release/windows/SCENES.md");
    let steps: Vec<&str> = scene.lines().filter(|line| !line.starts_with('#')).collect();
    let has = |start: &str| steps.iter().any(|line| line.starts_with(start));
    // The four steps that a Thread needs of the harness, in the order of a person's turn: it is started and ready, a file goes on the message, the message is typed and sent,
    // the turn is waited for to its end, and the answer is found.
    let at = |start: &str| steps.iter().position(|line| line.starts_with(start)).unwrap_or_else(|| panic!("13_thread.txt has no `{start}`"));
    assert!(has("chatstart {{THREAD}}") && has("attach {{PROJECT}}") && has("chatfind ") && has("chat {{OUT}}"));
    assert!(at("chatstart") < at("wait_for chat 30000 ready: yes") && at("wait_for chat 30000 ready: yes") < at("attach") && at("attach") < at("type ") && at("type ") < at("key enter"));
    assert!(at("key enter") < at("wait_for chat 30000 footer fine: done") && at("wait_for chat 30000 footer fine: done") < at("key ctrl-shift-f") && at("key ctrl-shift-f") < at("chatfind "));
    // Find is the chord that the keymap of Windows has for it, which is Control and Shift and F: Control and F alone is what a program in a pane is given.
    assert!(!has("key ctrl-f"), "Find is `ctrl-shift-f` on Windows (src/keymap/windows.rs)");
    // Three widths, the narrowest a window goes to, and a picture of each: the one of the first, the narrow one and the wide one.
    assert!(at("resize 560 ") < at("resize 1500 ") && steps.iter().filter(|line| line.starts_with("render ")).count() >= 4);
    assert!(scene.contains("#@ size 1180 760"));
    assert!(page.contains("`13_thread`") && page.contains("{{ACP}}") && page.contains("stand_in_acp.ps1"), "the page of the scenes does not say what a Thread scene runs against");
}

#[test]
fn the_scene_of_the_rail_asks_in_a_thread_and_uses_each_of_the_eight_steps_of_the_rail_after_the_question_is_there_to_be_shown() {
    let scene = include_str!("../../release/windows/scenes/14_rail.txt");
    let page = include_str!("../../release/windows/SCENES.md");
    let steps: Vec<&str> = scene.lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()).collect();
    let at = |start: &str| steps.iter().position(|line| line.starts_with(start)).unwrap_or_else(|| panic!("14_rail.txt has no `{start}`"));
    // The Thread is started on the stand-in and is ready, the message that has the word `ask` in it is sent, and the question is waited for: the rail has nothing to show before it.
    assert!(at("chatstart {{THREAD}}") < at("wait_for chat 30000 ready: yes") && at("wait_for chat 30000 ready: yes") < at("type please ask me") && at("type please ask me") < at("key enter"));
    assert!(at("key enter") < at("wait_for chat 30000 ask 1 permission") && at("wait_for chat 30000 ask 1 permission") < at("raildo inbox"));
    // Each of the eight steps of the rail is in the scene, and each is after the card was opened, which is what they are used on.
    for step in ["railclick", "raildo", "railhover", "railkey", "railpick", "railpointer", "railshot", "railtype"] {
        assert!(steps.iter().any(|line| line.split(' ').next() == Some(step)), "14_rail.txt does not use `{step}`");
    }
    for step in ["railhover card", "railclick card", "railtype ", "railkey card", "railpick 1", "railpointer ", "railshot card"] {
        assert!(at("raildo inbox") < at(step), "`{step}` comes before the card is open");
    }
    // A reply that is not one of the offers is refused, and said so in the report of the rail; the answer that is one is the banner's `allow`, and the turn is waited for to its end.
    assert!(at("railkey card enter") < at("rail {{OUT}}\\rail_refused.txt") && at("rail {{OUT}}\\rail_refused.txt") < at("railpick 1"));
    assert!(at("banner allow") < at("wait_for chat 30000 footer fine: done") && at("wait_for chat 30000 footer fine: done") < at("rail {{OUT}}\\rail_answered.txt"));
    // The rail is taken along its edge last: the pointer is pretended to be down on it, the rail is grabbed, and the pointer goes up the edge and lets go.
    assert!(at("rail {{OUT}}\\rail_answered.txt") < at("railpointer 1400 438 down") && at("railpointer 1400 438 down") < at("raildo grab") && at("raildo grab") < at("railpointer 1400 200 down"));
    assert!(at("railpointer 1400 200 down") < at("railpointer 1400 200 up") && at("railpointer 1400 200 up") < at("railpointer off") && at("railpointer off") < at("rail {{OUT}}\\rail_dragged.txt"));
    assert!(scene.contains("#@ size 1180 760"));
    assert!(page.contains("`14_rail`"), "the page of the scenes does not list the scene of the rail");
}

#[test]
fn the_scene_of_the_keys_of_a_thread_has_each_key_of_its_field_and_of_its_turn_and_the_file_with_carriage_returns_is_made_by_the_scene_tool() {
    let scene = include_str!("../../release/windows/scenes/15_thread_keys.txt");
    let page = include_str!("../../release/windows/SCENES.md");
    let steps: Vec<&str> = scene.lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()).collect();
    let at = |start: &str| steps.iter().position(|line| line.starts_with(start)).unwrap_or_else(|| panic!("15_thread_keys.txt has no `{start}`"));
    let after = |start: &str, from: usize| from + steps[from..].iter().position(|line| line.starts_with(start)).unwrap_or_else(|| panic!("15_thread_keys.txt has no `{start}` after step {from}"));
    // The field first: a new line, the moves by word, the deletes by word, and a paste of text that has `\r\n` in it, which the draft keeps and the field shows as three lines.
    assert!(at("wait_for chat 30000 ready: yes") < at("key shift-enter") && at("key shift-enter") < at("key ctrl-left") && at("key ctrl-left") < at("key ctrl-right"));
    assert!(at("key ctrl-right") < at("key ctrl-backspace") && at("key ctrl-backspace") < at("clipboard file {{WORLD}}\\crlf.txt") && at("clipboard file {{WORLD}}\\crlf.txt") < at("key ctrl-v"));
    assert!(at("key ctrl-v") < at("chat {{OUT}}\\keys_paste_crlf.txt") && at("chat {{OUT}}\\keys_paste_crlf.txt") < at("key enter"));
    // The bar over a selection is made by two clicks on a word of an answer; Control and C copies it and Control and Shift and L quotes it into the field.
    let sent = at("wait_for chat 30000 footer fine: done");
    let selected = after("dclick ", sent);
    assert!(selected < after("key ctrl-c", selected) && after("key ctrl-c", selected) < after("clipboard {{OUT}}\\keys_copied.txt", selected));
    let quoted = after("key ctrl-shift-l", selected);
    assert!(after("dclick ", after("key ctrl-c", selected)) < quoted && quoted < after("chat {{OUT}}\\keys_quoted.txt", quoted));
    assert!(!steps.iter().any(|line| *line == "key ctrl-l" || *line == "key ctrl-f"), "Quote is `ctrl-shift-l` and Find `ctrl-shift-f` on Windows (src/keymap/windows.rs)");
    // A turn that goes on: Control and C with words selected copies and the turn goes on, Escape takes the bar away and the turn goes on, the second Escape stops it.
    let slow = at("type please go slow");
    let working = after("wait_for chat 30000 working", slow);
    let copied = after("key ctrl-c", working);
    assert!(after("dclick ", working) < copied && copied < after("clipboard {{OUT}}\\keys_copied_while_working.txt", copied));
    let first = after("key escape", copied);
    let second = after("key escape", first + 1);
    assert!(after("chat {{OUT}}\\keys_working_after_copy.txt", copied) < first && first < after("chat {{OUT}}\\keys_working_after_first_escape.txt", first) && after("chat {{OUT}}\\keys_working_after_first_escape.txt", first) < second);
    assert!(second < after("chat {{OUT}}\\keys_stopped_by_second_escape.txt", second));
    // Control and C with nothing selected stops the next turn, on Windows where it is also the copy. This is the one a pin of the keys of a Thread did not have.
    let again = at("type again slow");
    let stopped = after("key ctrl-c", after("wait_for chat 30000 working", again));
    assert!(second < again && stopped < after("chat {{OUT}}\\keys_after_ctrl_c.txt", stopped));
    assert!(scene.contains("#@ size 1180 760") && steps.iter().any(|line| line.starts_with("render ")) && steps.iter().any(|line| line.starts_with("dump ")));
    assert!(page.contains("`15_thread_keys`"), "the page of the scenes does not list the scene of the keys of a Thread");
    // The file that is pasted is made by the scene tool, in the world of the scene, with a carriage return before each line feed.
    assert!(TOOL.contains("(Join-Path $world 'crlf.txt')") && TOOL.contains("`r`n"), "scene.ps1 does not make the file with carriage returns that the scene of the keys pastes");
}

#[test]
fn the_scene_of_a_thread_that_is_started_through_a_cmd_file_names_it_by_its_bare_name_and_the_scene_tool_makes_the_file_and_puts_its_folder_on_the_path() {
    let scene = include_str!("../../release/windows/scenes/17_thread_shim.txt");
    let page = include_str!("../../release/windows/SCENES.md");
    let steps: Vec<&str> = scene.lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()).collect();
    let at = |start: &str| steps.iter().position(|line| line.starts_with(start)).unwrap_or_else(|| panic!("17_thread_shim.txt has no `{start}`"));
    // The turn of the first Thread, by the other line: it is ready, a message is sent, and the end of the turn is waited for before the answer is kept.
    assert!(at("chatstart {{SHIM}}") < at("wait_for chat 30000 ready: yes") && at("wait_for chat 30000 ready: yes") < at("type ") && at("type ") < at("key enter"));
    assert!(at("key enter") < at("wait_for chat 30000 footer fine: done") && at("wait_for chat 30000 footer fine: done") < at("chat {{OUT}}\\shim_answered.txt"));
    assert!(scene.contains("#@ size 1180 760") && steps.iter().any(|line| line.starts_with("render ")) && steps.iter().any(|line| line.starts_with("dump ")));
    assert!(page.contains("`17_thread_shim`") && page.contains("{{SHIM}}"), "the page of the scenes does not list the scene of the file with `.cmd` or its token");
    // The line is the bare name of the program and `acp` after it, as an agent of a card is started, and the program is a file of a folder of the world that is on the PATH.
    assert!(TOOL.contains("$shim = '\"$CURSIO_BIN\" acp --name Shim -- standin acp'") && TOOL.contains(".Replace('{{SHIM}}', $shim)"), "scene.ps1 does not give a scene {{SHIM}}");
    assert!(TOOL.contains("'standin.cmd'") && TOOL.contains("%~dp0..\\stand_in_acp.ps1"), "scene.ps1 does not make the `.cmd` file of the stand-in beside its script");
    assert!(TOOL.contains("(Split-Path -Parent $Exe), $bin)"), "the folder of the `.cmd` file is not on the PATH of the app");
}

#[test]
fn the_scene_of_a_long_answer_waits_for_the_turn_and_keeps_the_boxes_and_a_picture_at_the_end_a_little_up_at_the_top_and_back_at_the_end() {
    let scene = include_str!("../../release/windows/scenes/18_thread_long.txt");
    let page = include_str!("../../release/windows/SCENES.md");
    let steps: Vec<&str> = scene.lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()).collect();
    let at = |start: &str| steps.iter().position(|line| line.starts_with(start)).unwrap_or_else(|| panic!("18_thread_long.txt has no `{start}`"));
    // The word `long` is the one that the stand-in answers by sixty lines.
    assert!(ACP.contains("'long'") && ACP.contains("1..60"), "the stand-in has no answer of sixty lines for the word `long`");
    assert!(at("chatstart {{THREAD}}") < at("wait_for chat 30000 ready: yes") && at("wait_for chat 30000 ready: yes") < at("type give me a long answer") && at("type give me a long answer") < at("key enter"));
    // At the end of the turn the boxes and a picture are kept, then the wheel takes the transcript up a little (a positive number is up), up to its first line, and down past its last.
    let done = at("wait_for chat 30000 footer fine: done");
    assert!(at("key enter") < done && done < at("controls {{OUT}}\\controls_end.txt") && at("controls {{OUT}}\\controls_end.txt") < at("render {{OUT}}\\long_end.png"));
    assert!(at("render {{OUT}}\\long_end.png") < at("scroll 700 380 6") && at("scroll 700 380 6") < at("controls {{OUT}}\\controls_up_a_little.txt"));
    assert!(at("controls {{OUT}}\\controls_up_a_little.txt") < at("scroll 700 380 200") && at("scroll 700 380 200") < at("controls {{OUT}}\\controls_top.txt"));
    assert!(at("controls {{OUT}}\\controls_top.txt") < at("scroll 700 380 -400") && at("scroll 700 380 -400") < at("controls {{OUT}}\\controls_back_at_the_end.txt"));
    assert!(steps.iter().filter(|line| line.starts_with("render ")).count() >= 4 && steps.iter().any(|line| line.starts_with("dump ")) && scene.contains("#@ size 1180 760"));
    assert!(page.contains("`18_thread_long`"), "the page of the scenes does not list the scene of a long answer");
}

/// The stand-in as a Thread starts an agent: a program on pipes. Only a Windows PC has the PowerShell that it is written for.
#[cfg(windows)]
mod run {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::sync::mpsc::{self, Receiver};
    use std::time::{Duration, Instant};

    fn script() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("release/windows/scenes/stand_in_acp.ps1")
    }

    fn start() -> (Child, ChildStdin, Receiver<serde_json::Value>) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let powershell = std::path::Path::new(&root).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let mut child = Command::new(powershell)
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(script())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("PowerShell starts");
        let to = child.stdin.take().expect("its input is a pipe");
        let from = child.stdout.take().expect("its output is a pipe");
        let (send, heard) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(from).lines().map_while(Result::ok) {
                let message: serde_json::Value = serde_json::from_str(&line).unwrap_or_else(|error| panic!("a line that is not JSON ({error}): {line:?}"));
                if send.send(message).is_err() {
                    return;
                }
            }
        });
        (child, to, heard)
    }

    fn say(to: &mut ChildStdin, message: serde_json::Value) {
        writeln!(to, "{message}").expect("the stand-in is there");
        to.flush().expect("and takes it");
    }

    /// The next message within the patience that a PowerShell that starts under an anti-virus needs.
    fn next(heard: &Receiver<serde_json::Value>) -> serde_json::Value {
        let patience = crate::testkit::slack_for(Duration::from_secs(40));
        heard.recv_timeout(patience).unwrap_or_else(|_| panic!("the stand-in said nothing within {patience:?}"))
    }

    fn update_of(message: &serde_json::Value) -> (&str, &serde_json::Value) {
        assert_eq!(message["method"], "session/update", "{message}");
        let update = &message["params"]["update"];
        (update["sessionUpdate"].as_str().unwrap_or_default(), update)
    }

    #[test]
    fn the_stand_in_that_makes_a_tool_call_answers_a_thread_as_an_agent_does_and_ends_when_its_input_does() {
        let (mut child, mut to, heard) = start();
        let request = |id: u64, method: &str, params: serde_json::Value| serde_json::json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});

        say(&mut to, request(1, "initialize", serde_json::json!({"protocolVersion": 1, "clientCapabilities": {}})));
        let started = next(&heard);
        assert_eq!((started["id"].clone(), started["result"]["protocolVersion"].clone(), started["result"]["agentInfo"]["name"].clone()), (1.into(), 1.into(), "standin".into()), "{started}");
        assert_eq!(started["result"]["authMethods"], serde_json::json!([]), "no sign-in is wanted: {started}");
        say(&mut to, request(2, "session/new", serde_json::json!({"cwd": "C:\\", "mcpServers": []})));
        let session = next(&heard);
        assert_eq!((session["id"].clone(), session["result"]["sessionId"].clone()), (2.into(), "standin-1".into()), "{session}");

        // A turn: the message said back (with letters that are not ASCII, which the pipe carries as UTF-8), a tool call begun and finished, more of the answer, and the end.
        say(&mut to, request(3, "session/prompt", serde_json::json!({"sessionId": "standin-1", "prompt": [{"type": "text", "text": "hello \u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}"}]})));
        let first = next(&heard);
        let (kind, update) = update_of(&first);
        assert_eq!((kind, update["content"]["text"].as_str()), ("agent_message_chunk", Some("You said: hello \u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}")), "{first}");
        let call = next(&heard);
        let (kind, update) = update_of(&call);
        assert_eq!((kind, update["title"].as_str(), update["kind"].as_str(), update["status"].as_str()), ("tool_call", Some("Read README.md"), Some("read"), Some("in_progress")), "{call}");
        let came_to = next(&heard);
        let (kind, finished) = update_of(&came_to);
        assert_eq!((kind, finished["toolCallId"].clone(), finished["status"].as_str()), ("tool_call_update", update["toolCallId"].clone(), Some("completed")), "{came_to}");
        let more = next(&heard);
        assert_eq!(update_of(&more).0, "agent_message_chunk", "{more}");
        let end = next(&heard);
        assert_eq!((end["id"].clone(), end["result"]["stopReason"].as_str()), (3.into(), Some("end_turn")), "{end}");

        // A turn that is slow goes on until it is cancelled, and ends as cancelled.
        say(&mut to, request(4, "session/prompt", serde_json::json!({"sessionId": "standin-1", "prompt": [{"type": "text", "text": "go slow"}]})));
        let chunk = next(&heard);
        assert_eq!(update_of(&chunk).0, "agent_message_chunk", "{chunk}");
        say(&mut to, serde_json::json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": "standin-1"}}));
        let began = Instant::now();
        let ended = loop {
            let message = next(&heard);
            if message.get("id").is_some() {
                break message;
            }
            assert_eq!(update_of(&message).0, "agent_message_chunk", "{message}");
            assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(15)), "the turn went on after the cancel");
        };
        assert_eq!((ended["id"].clone(), ended["result"]["stopReason"].as_str()), (4.into(), Some("cancelled")), "{ended}");

        // A long answer is sixty lines in one chunk.
        say(&mut to, request(5, "session/prompt", serde_json::json!({"sessionId": "standin-1", "prompt": [{"type": "text", "text": "a long one"}]})));
        let long = next(&heard);
        assert_eq!(update_of(&long).1["content"]["text"].as_str().map(|text| text.lines().count()), Some(60), "{long}");
        assert_eq!(next(&heard)["result"]["stopReason"], "end_turn");

        // A question is asked of the person, and the turn goes on with the way that was chosen, or with none when the question was dropped.
        for (id, outcome, said) in [(7, serde_json::json!({"outcome": "selected", "optionId": "allow-once"}), "You chose: allow-once."), (8, serde_json::json!({"outcome": "cancelled"}), "Nothing was chosen.")] {
            say(&mut to, request(id, "session/prompt", serde_json::json!({"sessionId": "standin-1", "prompt": [{"type": "text", "text": "please ask me"}]})));
            let first = next(&heard);
            assert_eq!(update_of(&first).1["content"]["text"].as_str(), Some("I have to ask first."), "{first}");
            let question = next(&heard);
            assert_eq!((question["id"].clone(), question["method"].as_str()), (9001.into(), Some("session/request_permission")), "{question}");
            let ways: Vec<(&str, &str)> = question["params"]["options"].as_array().expect("it offers ways to answer").iter().map(|way| (way["optionId"].as_str().unwrap_or_default(), way["kind"].as_str().unwrap_or_default())).collect();
            assert_eq!(ways, [("allow-once", "allow_once"), ("reject-once", "reject_once")], "{question}");
            assert_eq!(question["params"]["toolCall"]["title"], "Run a command", "{question}");
            say(&mut to, serde_json::json!({"jsonrpc": "2.0", "id": 9001, "result": {"outcome": outcome}}));
            let told = next(&heard);
            assert!(update_of(&told).1["content"]["text"].as_str().is_some_and(|text| text.contains(said)), "{told}");
            let end = next(&heard);
            assert_eq!((end["id"].clone(), end["result"]["stopReason"].as_str()), (id.into(), Some("end_turn")), "{end}");
        }
        // A question that the turn is cancelled in is not answered: the turn ends as cancelled.
        say(&mut to, request(9, "session/prompt", serde_json::json!({"sessionId": "standin-1", "prompt": [{"type": "text", "text": "ask again"}]})));
        assert_eq!(update_of(&next(&heard)).0, "agent_message_chunk");
        assert_eq!(next(&heard)["method"], "session/request_permission");
        say(&mut to, serde_json::json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": "standin-1"}}));
        let cancelled = next(&heard);
        assert_eq!((cancelled["id"].clone(), cancelled["result"]["stopReason"].as_str()), (9.into(), Some("cancelled")), "{cancelled}");
        // The word ask in the middle of a word is no question.
        say(&mut to, request(10, "session/prompt", serde_json::json!({"sessionId": "standin-1", "prompt": [{"type": "text", "text": "a task for you"}]})));
        let plain = next(&heard);
        assert_eq!(update_of(&plain).1["content"]["text"].as_str(), Some("You said: a task for you"), "{plain}");
        for _ in 0..3 {
            next(&heard);
        }
        let end = next(&heard);
        assert_eq!((end["id"].clone(), end["result"]["stopReason"].as_str()), (10.into(), Some("end_turn")), "{end}");

        // A request that it does not know is an error, so that a Thread that asks for more is told that it is not here.
        say(&mut to, request(6, "session/list", serde_json::json!({})));
        let refused = next(&heard);
        assert_eq!((refused["id"].clone(), refused["error"]["code"].clone()), (6.into(), (-32601).into()), "{refused}");

        // The end of its input is the end of it.
        drop(to);
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
        let status = loop {
            if let Some(status) = child.try_wait().expect("it can be asked") {
                break status;
            }
            if Instant::now() > until {
                let _ = child.kill();
                panic!("the stand-in did not end when its input did");
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        assert!(status.success(), "{status:?}");
    }
}
