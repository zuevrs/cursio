//! `help://` of omp 19.1.0 (backlog b3296): the address of a page of omp's own help (`help://bash/usage`). A read of one is the quiet row `Read bash docs`, as a read of a
//! page of `xd://` is (`device_rows.rs`), and never a file named `help://bash/usage` in the Thread or one more in the count of the files that were looked at. Each place
//! that has to know an address of omp's asks the one table (`dialect::OMP_URI_SCHEMES`): the title, the tally of the files and the quiet line that a device says of
//! itself each ask it, and each is pinned here for `help`.

use super::*;
use crate::acp::omp_rpc::{self, RpcEvent};
use crate::activity;

const PAGE: &str = "help://bash/usage";

/// The events of omp's own wire for one `read`, told to a Thread through ACP as the bridge tells them.
fn through_acp(talk: &mut Talk, log: &mut chat::ChatLog, events: &[RpcEvent]) {
    for event in events {
        for message in omp_rpc::translate_event_to_acp("sess-1", event, 1) {
            if let wire::Message::Notice { params, .. } = message
                && let Some(update) = params.get("update").cloned()
            {
                talk.update(update);
            }
        }
    }
    for event in talk.heard() {
        log.apply(event);
    }
}

#[test]
fn help_is_an_address_of_omp_and_a_neighbour_of_it_is_not() {
    for yes in [PAGE, "help://bash", "HELP://bash/usage", "  help://bash/usage  "] {
        assert!(dialect::is_omp_uri(yes), "{yes}");
        assert!(omp_rpc::is_omp_uri(yes), "{yes}");
    }
    for no in ["help://", "help:/bash", "help//bash", "helper://bash", "helpdesk://bash/usage", "src/help.rs", "help.md", "docs/help://bash"] {
        assert!(!dialect::is_omp_uri(no), "{no}");
    }
    assert_eq!(dialect::omp_uri_parts(PAGE), Some(("help", "bash/usage")));
    // A write to an address of the table is a call and never an edit of a file, so this is the table's too.
    for tool in ["write", "edit"] {
        assert_eq!(omp_rpc::tool_kind_for(tool, &json!({"path": PAGE})), "other", "{tool}");
    }
}

#[test]
fn a_read_of_a_help_page_is_titled_by_the_tool_it_is_about_as_a_device_page_is() {
    for (rest, title) in [("bash/usage", "Read bash docs"), ("bash", "Read bash docs"), ("bash/", "Read bash docs"), ("bash/usage/more", "Read bash docs"), ("/", "Read help:// docs")] {
        assert_eq!(dialect::omp_uri_read_title("help", rest), title, "{rest}");
        assert_eq!(omp_rpc::tool_title("read", &json!({"path": format!("help://{rest}")}), None), title, "the same on the path of {rest}");
    }
    // The route of omp's own ACP words the same row from the same table.
    let input = json!({"path": PAGE});
    assert_eq!(dialect::normalize_title("Read help://bash/usage", "read", Some("Read"), Some(&input), None), "Read bash docs");
    // What the agent gave as its reason is its own words, for this address as for every other.
    assert_eq!(omp_rpc::tool_title("read", &json!({"path": PAGE, "i": "Checking the flags of bash"}), None), "Checking the flags of bash");
    // The page of a device and an address that has no page of docs are worded as they were.
    assert_eq!(omp_rpc::tool_title("read", &json!({"path": "xd://agent_start"}), None), "Read agent_start docs");
    assert_eq!(omp_rpc::tool_title("read", &json!({"path": "skill://commit"}), None), "Read skill://commit");
}

#[test]
fn a_read_of_a_help_page_is_a_quiet_row_and_no_file_and_no_file_explored() {
    let mut talk = Talk::new(Options { chat: true, ..options(false) });
    talk.up();
    talk.says(chat::Input::Say { text: "how does bash work here".into(), files: vec![] });
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }

    let args = json!({"path": PAGE});
    let events = [
        RpcEvent::ToolExecutionStart { tool_call_id: "1-read_help".into(), tool_name: "read".into(), args: args.clone(), intent: None },
        RpcEvent::ToolExecutionEnd {
            tool_call_id: "1-read_help".into(),
            tool_name: "read".into(),
            result: json!({"content": [{"type": "text", "text": "# bash\nRuns a command."}]}),
            is_error: false,
        },
    ];
    through_acp(&mut talk, &mut log, &events);
    let tool = log
        .items
        .iter()
        .find_map(|item| match item {
            chat::Item::Tool(tool) if tool.id == "1-read_help" => Some(tool.clone()),
            _ => None,
        })
        .expect("a row for the read");

    assert_eq!(tool.kind, "read");
    assert_eq!(tool.title, "Read bash docs", "not the file named {PAGE}");
    assert!(!tool.details.iter().any(|detail| matches!(detail, chat::Detail::File(_))), "a page of help is no file of the Thread: {:?}", tool.details);
    assert!(omp_rpc::tool_locations(&args, None).is_empty(), "and it has no place in a file to be shown at");

    #[cfg(feature = "gui")]
    {
        let (verb, object) = crate::chat_tools::words(&tool, chat::ToolState::Done);
        assert_eq!(verb, "Read");
        assert!(object.contains("bash") && !object.contains("://"), "{object:?}");
    }

    let doing = activity::of_items(&log.items, false);
    assert_eq!(doing.tally.read, 0, "a page of help is no file that was looked at");
}

#[test]
fn the_tally_of_a_turn_asks_the_same_table_for_a_read_of_help() {
    let read = |title: &str, details: Vec<chat::Detail>| {
        chat::Item::Tool(chat::Tool {
            id: "t1".into(),
            title: title.into(),
            kind: "read".into(),
            state: chat::ToolState::Done,
            details,
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        })
    };
    let cases = [
        ("the address as the file of the row", read("Read help://bash/usage", vec![chat::Detail::File(PAGE.into())])),
        ("the address as the words of the row", read("Read help://bash/usage", Vec::new())),
        ("the docs of the tool", read("Read bash docs", Vec::new())),
    ];
    for (what, item) in &cases {
        let doing = activity::of_items(std::slice::from_ref(item), false);
        assert_eq!(doing.tally.read, 0, "{what}: a page of help is no file that was looked at");
    }
    // A file that has `help` in its name is one.
    let file = read("Read src/help.rs", vec![chat::Detail::File("src/help.rs".into())]);
    assert_eq!(activity::of_items(std::slice::from_ref(&file), false).tally.read, 1);
}

#[test]
fn the_fact_that_a_help_device_says_of_itself_is_a_quiet_line_as_the_others_are() {
    let quiet = crate::chat::quiet::is_machine_speech;
    for fact in ["help://: refreshed bash", "[help://: closed bash]", "help://: mounted bash"] {
        assert!(quiet(fact), "{fact}");
    }
    // A sentence after the label is a person's, a label with a verb and nothing named is no fact, and an address that omp does not know is no device.
    for words in ["help://: the pages are back and the next read is quick", "help://: mounted", "helper://: closed bash"] {
        assert!(!quiet(words), "{words}");
    }
}
