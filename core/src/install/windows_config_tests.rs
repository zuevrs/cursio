//! Where the config of Cursio is on Windows, and what is said of an agent that is not found (b1553). Windows keeps the config in `%APPDATA%\cursio`
//! (`os_paths::config_dir`), and the extension that Cursio puts in pi's folder looked for it in `~/.config/cursio` as a Unix has it, so a tools level that a
//! person set was never read there. And `cursio hooks install` said `%USERPROFILE%\.cursor does not exist` of Cursor Agent when the folder was there (it is
//! the editor's too) and the program was not.

use super::*;

#[test]
fn an_agent_that_is_not_found_is_blamed_for_what_is_not_there() {
    let cursor = r"%USERPROFILE%\.cursor";
    // Cursor's folder is the editor's, which a person has without the agent: the folder is there and the program is not.
    assert_eq!(
        not_here("Cursor Agent", cursor, true, Some(("cursor-agent", false))),
        Some("Cursor Agent: not found (cursor-agent is not on this computer)".to_string())
    );
    // A folder that is not there is said of itself, and an agent whose program is not asked for is said no more than that.
    assert_eq!(not_here("Cursor Agent", cursor, false, Some(("cursor-agent", true))), Some(format!("Cursor Agent: not found ({cursor} does not exist)")));
    assert_eq!(not_here("Cursor Agent", cursor, false, Some(("cursor-agent", false))), Some(format!("Cursor Agent: not found ({cursor} does not exist)")));
    assert_eq!(not_here("Gemini CLI", r"%USERPROFILE%\.gemini", false, None), Some(r"Gemini CLI: not found (%USERPROFILE%\.gemini does not exist)".to_string()));
    // Here: the folder, and the program where the card asks for it.
    assert_eq!(not_here("Cursor Agent", cursor, true, Some(("cursor-agent", true))), None);
    assert_eq!(not_here("Gemini CLI", r"%USERPROFILE%\.gemini", true, None), None);
}

#[test]
fn the_extension_of_pi_looks_for_the_config_of_cursio_in_the_one_place_that_says_where_it_is() {
    let source = include_str!("../../../extensions/pi.ts");
    // One function says where the folder is, with the folder of Windows in it, and the config is looked for below it by name and by nothing else.
    let start = source.find("function configFolder()").expect("one function says where the folder of the config is");
    assert_eq!(source.matches("function configFolder()").count(), 1);
    let body = &source[start..];
    let body = &body[..body.find("\n}\n").expect("the function ends")];
    for said in ["process.platform === \"win32\"", "process.env.APPDATA", "\"AppData\"", "\"Roaming\"", "process.env.XDG_CONFIG_HOME", "\".config\""] {
        assert!(body.contains(said), "the function does not say {said}: {body}");
    }
    assert!(
        body.find("process.env.APPDATA") < body.find("process.env.XDG_CONFIG_HOME"),
        "Windows has its own folder, and the `.config` of a Unix is only for what is not Windows: {body}"
    );
    assert_eq!(source.matches("\".config\"").count(), 1, "no other place says it: {source}");
    assert!(source.contains("join(configFolder(), \"cursio\", \"config.toml\")"), "the config is looked for below that folder");
    assert!(source.contains("process.env.CURSIO_CONFIG ||"), "a file that is named is still the one that is read");
}
