//! The reader of what the agents said, for the index that the search goes through (`read_messages`), given the file of a session that a Windows program saved: the mark of a UTF-8 file
//! in front of the first line, and the line ends of Windows. Every other reader of these files takes the mark off the first line (`os_fs::drop_mark`: the preview, the prompts of a session,
//! the list), because a line that begins with it is not JSON; this one threw the line away, so that the person's first words of every session of such a file were in no search.

use super::*;
use serde_json::json;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-session-index-mark-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const PRODUCTS: [Product; 4] = [Product::Claude, Product::Codex, Product::Omp, Product::Pi];

/// What `product` writes for the first words of the person and for the answer to them.
fn session(product: Product) -> [String; 2] {
    match product {
        Product::Claude => [
            json!({"type": "user", "message": {"role": "user", "content": "first ask"}}).to_string(),
            json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "the answer"}]}}).to_string(),
        ],
        Product::Codex => [
            json!({"type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "first ask"}]}}).to_string(),
            json!({"type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "the answer"}]}}).to_string(),
        ],
        _ => [
            json!({"type": "message", "message": {"role": "user", "content": "first ask"}}).to_string(),
            json!({"type": "message", "message": {"role": "assistant", "content": [{"type": "text", "text": "the answer"}]}}).to_string(),
        ],
    }
}

fn words(said: &[Said]) -> Vec<&str> {
    said.iter().map(|said| &*said.text).collect()
}

/// Where a Windows program saved the file the first line is a line of it; a Unix reads the mark as a part of the line (`os_fs::drop_mark` leaves it), so there the first words are the ones
/// that are lost.
#[test]
fn the_first_words_of_a_file_that_a_windows_program_saved_with_the_mark_in_front_are_in_the_index() {
    for product in PRODUCTS {
        let dir = folder(product.key());
        let file = dir.join("s.jsonl");
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(session(product).join("\n").as_bytes());
        bytes.push(b'\n');
        std::fs::write(&file, bytes).unwrap();
        let said = read_messages(product, &file).unwrap();
        let wanted: &[&str] = if cfg!(windows) { &["first ask", "the answer"] } else { &["the answer"] };
        assert_eq!(words(&said), wanted, "{}", product.key());
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_file_without_the_mark_gives_its_first_words_on_every_system() {
    for product in PRODUCTS {
        let dir = folder(&format!("plain-{}", product.key()));
        let file = dir.join("s.jsonl");
        std::fs::write(&file, format!("{}\n", session(product).join("\n"))).unwrap();
        assert_eq!(words(&read_messages(product, &file).unwrap()), ["first ask", "the answer"], "{}", product.key());
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn lines_that_end_as_a_windows_program_ends_them_give_the_same_words() {
    for product in PRODUCTS {
        let dir = folder(&format!("crlf-{}", product.key()));
        let file = dir.join("s.jsonl");
        std::fs::write(&file, format!("{}\r\n", session(product).join("\r\n"))).unwrap();
        assert_eq!(words(&read_messages(product, &file).unwrap()), ["first ask", "the answer"], "{}", product.key());
        let _ = std::fs::remove_dir_all(dir);
    }
}
