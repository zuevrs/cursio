//! The recordings in `src/vendors/traces/` are public, so none of them may carry the address of the computer that made it. The real wire of an agent says what it ran on (Grok Build's handshake has a `hostname`
//! field, and on a laptop it is the address on the local network); the recording is masked before it is saved, the way a user name is, and that field is the fixed sample `host`. This file keeps the next
//! recording from bringing an address back: it reads every file of the folder, and it reads no agent and starts none.

use std::path::{Path, PathBuf};

/// The dotted runs of numbers in `text` (`192.168.1.9`, `1.0.89`, `10.0.0.1.2`), each as it stands, and none that begins right after a letter (`v10.1.2.3` is a version, not an address).
fn dotted_runs(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut runs = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_digit() {
            at += 1;
            continue;
        }
        let start = at;
        while at < bytes.len() && (bytes[at].is_ascii_digit() || (bytes[at] == b'.' && bytes.get(at + 1).is_some_and(u8::is_ascii_digit))) {
            at += 1;
        }
        if start == 0 || !bytes[start - 1].is_ascii_alphanumeric() {
            runs.push(&text[start..at]);
        }
    }
    runs
}

/// Whether a run is exactly four numbers up to 255 and lies in a range of the local network: `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16` and the self-assigned `169.254.0.0/16`.
fn is_private(run: &str) -> bool {
    let numbers: Option<Vec<u8>> = run.split('.').map(|part| part.parse().ok()).collect();
    let Some(&[a, b, _, _]) = numbers.as_deref() else { return false };
    matches!((a, b), (10, _) | (192, 168) | (169, 254) | (172, 16..=31))
}

/// Every private-range address in `text`, in the order they stand.
fn private_addresses(text: &str) -> Vec<&str> {
    dotted_runs(text).into_iter().filter(|run| is_private(run)).collect()
}

/// Every file under `dir`, the folders inside it walked, in a fixed order.
fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(folder) = open.pop() {
        let listing = std::fs::read_dir(&folder).unwrap_or_else(|why| panic!("the folder {}: {why}", folder.display()));
        for entry in listing {
            let path = entry.expect("an entry of the folder").path();
            if path.is_dir() {
                open.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn an_address_of_the_local_network_is_found_wherever_it_stands_and_another_run_of_numbers_is_not() {
    for private in ["192.168.1.9", "192.168.0.1", "10.0.0.5", "10.255.255.254", "172.16.0.1", "172.31.255.254", "169.254.10.20"] {
        assert_eq!(private_addresses(private), [private], "{private} is an address of the local network");
    }
    for other in ["8.8.8.8", "160.79.104.10", "172.15.0.1", "172.32.0.1", "192.167.1.9", "11.0.0.1", "127.0.0.1", "1.0.89", "10.0.0", "10.0.0.256", "10.0.0.1.2", "1.10.0.0.1", "v10.0.0.1"] {
        assert!(private_addresses(other).is_empty(), "{other} is no address of the local network");
    }
    let quoted = r#"{"hostname":"192.168.1.9","port":8080,"peer":"10.1.2.3:443","agentVersion":"1.0.89"}"#;
    assert_eq!(private_addresses(quoted), ["192.168.1.9", "10.1.2.3"], "a quoted address and an address with a port are both found");
    let error = "read tcp 192.168.1.5:50123->160.79.104.10:443: wsarecv";
    assert_eq!(private_addresses(error), ["192.168.1.5"], "only the end of the connection that is on the local network");
}

#[test]
fn no_recording_in_the_trace_folder_holds_an_address_of_the_local_network() {
    let folder = crate::testkit::tree::root().join("core/src/vendors/traces");
    let files = files_under(&folder);
    assert!(files.len() >= 30, "the folder was walked: {} files", files.len());
    let mut dirty = Vec::new();
    for file in &files {
        let text = String::from_utf8_lossy(&std::fs::read(file).unwrap_or_else(|why| panic!("the file {}: {why}", file.display()))).into_owned();
        for (number, line) in text.lines().enumerate() {
            for address in private_addresses(line) {
                dirty.push(format!("{}:{} has {address}", file.strip_prefix(&folder).unwrap_or(file).display(), number + 1));
            }
        }
    }
    assert!(dirty.is_empty(), "a recording holds the address of the computer that made it; write the agent's `hostname` as the sample `host` and mask the rest the way the others are:\n{}", dirty.join("\n"));
}

#[test]
fn the_hostname_of_every_recorded_agent_is_the_fixed_sample() {
    let folder = crate::testkit::tree::root().join("core/src/vendors/traces");
    let mut seen = 0;
    for file in files_under(&folder).iter().filter(|file| file.extension().is_some_and(|ext| ext == "jsonl")) {
        let text = std::fs::read_to_string(file).unwrap_or_else(|why| panic!("the file {}: {why}", file.display()));
        for (number, line) in text.lines().enumerate() {
            let mut rest = line;
            while let Some(at) = rest.find("\"hostname\":") {
                rest = &rest[at + "\"hostname\":".len()..];
                seen += 1;
                assert!(rest.starts_with("\"host\""), "{}:{} says another hostname than the sample `host`: {}", file.display(), number + 1, rest.chars().take(24).collect::<String>());
            }
        }
    }
    assert!(seen >= 2, "the recordings of Grok say their hostname ({seen} found)");
}
