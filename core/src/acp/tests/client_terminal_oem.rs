//! What a command of the client's terminal prints on a Windows console is bytes of the OEM code page of the computer (866 on a Russian one), which are not UTF-8: the agent is told
//! them in letters, in that page, as the words of an agent that starts are (`start_words_oem`), and not as replacement characters.

#[cfg(windows)]
use super::client_terminal::Run;
#[cfg(windows)]
use super::*;

/// The sentence of the system as a Russian Windows says it, and as the OEM code page 866 has its bytes.
#[cfg(windows)]
const RUSSIAN: &str = "Системе не удается найти указанный путь.";
#[cfg(windows)]
const IN_866: &[u8] = b"\x91\xa8\xe1\xe2\xa5\xac\xa5 \xad\xa5 \xe3\xa4\xa0\xa5\xe2\xe1\xef \xad\xa0\xa9\xe2\xa8 \xe3\xaa\xa0\xa7\xa0\xad\xad\xeb\xa9 \xaf\xe3\xe2\xec.";

/// What `terminal/output` says of the command `cmd /c type said.txt`, where the file holds `bytes` and a line end: the command copies the bytes as they are, so that what it prints
/// is what the test says and not what the language of this computer makes of a message of the system.
#[cfg(windows)]
fn output_of_a_command_that_prints(bytes: &[u8]) -> String {
    let scratch = crate::testkit::scratch::Scratch::new("client-terminal-oem");
    let folder = scratch.create().to_path_buf();
    std::fs::write(folder.join("said.txt"), [bytes, b"\r\n"].concat()).expect("a file");
    let mut run = Run::new();
    let made = run.call("terminal/create", json!({"command": "cmd", "args": ["/c", "type", "said.txt"], "cwd": folder.to_string_lossy()}));
    let terminal = made["result"]["terminalId"].as_str().unwrap_or_else(|| panic!("no terminal was made: {made}")).to_string();
    let ended = run.call("terminal/wait_for_exit", json!({"terminalId": terminal}));
    assert_eq!(ended["result"]["exitCode"], json!(0), "{ended}");
    let told = run.call("terminal/output", json!({"terminalId": terminal}));
    told["result"]["output"].as_str().unwrap_or_else(|| panic!("no output was told: {told}")).to_string()
}

#[cfg(windows)]
#[test]
fn what_a_command_prints_in_the_code_page_of_the_computer_is_told_in_its_letters_and_what_it_prints_in_utf8_as_it_said_it() {
    let output = output_of_a_command_that_prints(IN_866);
    // Where the page of this computer is the one the bytes are in, they are the sentence; in any page they are letters, and not replacement characters.
    if cli::oem_page() == Some(866) {
        assert_eq!(output, format!("{RUSSIAN}\r\n"));
    }
    assert!(cli::oem_page().is_none() || !output.contains('\u{fffd}'), "letters that UTF-8 has no place for came out as replacement characters: {output:?}");
    // What was UTF-8 is as it was said.
    assert_eq!(output_of_a_command_that_prints(RUSSIAN.as_bytes()), format!("{RUSSIAN}\r\n"));
}
