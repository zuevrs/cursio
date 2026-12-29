//! A call that the agent tells again with the words it told it with is the call that it was: read as the kind that it was read as, and shown as that kind is shown. dsh tells every call with the kind `other` and the
//! name of its tool for a title (`read`, `write`, `bash`), so the kind is read from that name and from the input (`dialect::canonical_kind`). Once the title is worded for a window (`Read /tmp/work/hello.txt`) it
//! says no more which kind the call is, and a telling that said `other` once more took the call back to it: the lines of a file that it read were shown with their numbers, and the file that it wrote with no
//! change in it. The frames are those of `dsh-0.0.1-read`, `-edit` and `-history`.

use super::*;
use crate::vendors::VendorId;

/// A transcript that reads what dsh says as its card says it.
fn dsh() -> Transcript {
    let mut transcript = Transcript::default();
    transcript.quirks = Some(VendorId::Dsh.spec().acp_quirks);
    transcript
}

/// What dsh answers its read tool with: the path, the lines of the file each after its number, and the note of the end.
const FILE: &str = "<path>/tmp/work/hello.txt</path>\n<type>file</type>\n<content>\n1: hello from the fixture\n2: second line\n\n(End of file - total 2 lines)\n</content>";

/// How dsh begins a call: the name of the tool for a title, the kind `other`, and what it was given.
fn begins(title: &str, input: Value) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": "T1", "title": title, "kind": "other", "status": "in_progress", "rawInput": input})
}

/// How dsh ends it: no title and no kind, only how it stands and what it gave back.
fn ends(words: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": "T1", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

#[test]
fn a_call_that_the_agent_tells_twice_is_the_kind_that_it_was_when_it_was_told_once() {
    for (title, input, kind) in [
        ("read", json!({"file_path": "/tmp/work/hello.txt"}), "read"),
        ("write", json!({"file_path": "/tmp/work/a.txt", "content": "one\ntwo\nthree\n"}), "edit"),
        ("bash", json!({"command": "echo done", "description": "Print done"}), "execute"),
        ("glob", json!({"pattern": "*"}), "search"),
    ] {
        let mut transcript = dsh();
        transcript.update(&begins(title, input.clone()));
        assert_eq!(transcript.tools["T1"].kind, kind, "{title}: told once");
        transcript.update(&begins(title, input));
        assert_eq!(transcript.tools["T1"].kind, kind, "{title}: told twice");
    }
}

#[test]
fn what_a_read_gave_back_is_shown_without_its_numbers_whether_the_call_was_told_once_or_twice() {
    let told = |times: usize| {
        let mut transcript = dsh();
        for _ in 0..times {
            transcript.update(&begins("read", json!({"file_path": "/tmp/work/hello.txt"})));
        }
        transcript.update(&ends(FILE))
    };
    let once = told(1);
    assert_eq!(told(2), once);
    let shown = format!("{once:?}");
    assert!(shown.contains("hello from the fixture") && !shown.contains("1: hello"), "the lines of the file with no numbers in front of them: {shown}");
}

#[test]
fn a_kind_that_the_agent_says_after_the_call_began_is_taken_and_said_again_it_stays() {
    let mut transcript = dsh();
    transcript.update(&json!({"sessionUpdate": "tool_call", "toolCallId": "T1", "title": "Run the checks", "kind": "other", "status": "in_progress"}));
    assert_eq!(transcript.tools["T1"].kind, "other");
    let says = json!({"sessionUpdate": "tool_call_update", "toolCallId": "T1", "kind": "execute", "status": "in_progress"});
    transcript.update(&says);
    assert_eq!(transcript.tools["T1"].kind, "execute");
    transcript.update(&says);
    assert_eq!(transcript.tools["T1"].kind, "execute");
}
