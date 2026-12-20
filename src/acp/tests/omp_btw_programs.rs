//! Side questions of omp with a real program on the other end of a pipe (`omp_btw.rs` uses it): the copies of `omp` that a person has on the disk after an update that did not reach the
//! one that the PATH finds first, each a script of its own that answers the three commands (`btw`, `btw_cancel`, `get_btw_history`) line by line the way that release of omp does. Nothing
//! here is omp and no agent runs: the scripts are written from the wire of the releases (`vendors/fixtures/omp_wire_frames.txt`, and the source of `rpc-mode.ts` that was read), so that what
//! the engine and the bridge do with a program that is a process (its pipes, its lines, its end) is not only what a stand-in written beside them says.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// An omp of 18.6.1, the last published release before side questions: each of the three commands is answered as any command that it has not got is, with its own `id`. The script reads one
/// line, says what it says, and then `END`, the mark that the test reads to know that it has said all (omp says nothing of the kind).
pub(super) const BEFORE_SIDE_QUESTIONS: &str = r#"
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -E 's/.*"id":("[^"]*"|[0-9]+).*/\1/')
  kind=$(printf '%s' "$line" | sed -E 's/.*"type":"([a-z_]+)".*/\1/')
  printf '{"id":%s,"type":"response","command":"%s","success":false,"error":"Unknown command: %s"}\n' "$id" "$kind" "$kind"
  printf 'END\n'
done
"#;

/// An omp of 19.7.1, in the order that its source writes the frames: a question is a record that is told as `btw_record` when it begins, the response to the command follows at once with the
/// record as it was then (the turn starts after the response, so that the response never trails the frames of the turn), then `btw_delta` for each piece of the answer and `btw_record` when it
/// ends; `get_btw_history` lists the records it has, and a command that it has not got is answered as an unknown one. Only the three of the side questions are asked of it.
pub(super) const WITH_SIDE_QUESTIONS: &str = r#"
n=0
last=
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -E 's/.*"id":("[^"]*"|[0-9]+).*/\1/')
  kind=$(printf '%s' "$line" | sed -E 's/.*"type":"([a-z_]+)".*/\1/')
  case "$kind" in
    btw)
      n=$((n + 1))
      question=$(printf '%s' "$line" | sed -E 's/.*"question":"([^"]*)".*/\1/')
      record() { printf '{"id":"btw-%s","leafId":"leaf-1","question":"%s","answer":"%s","status":"%s","createdAt":1700000000001,"updatedAt":1700000000002}' "$n" "$question" "$1" "$2"; }
      began=$(record '' running)
      printf '{"type":"btw_record","record":%s}\n' "$began"
      printf '{"id":%s,"type":"response","command":"btw","success":true,"data":{"record":%s}}\n' "$id" "$began"
      printf '{"type":"btw_delta","recordId":"btw-%s","delta":"Because "}\n' "$n"
      printf '{"type":"btw_delta","recordId":"btw-%s","delta":"of the lock."}\n' "$n"
      last=$(record 'Because of the lock.' complete)
      printf '{"type":"btw_record","record":%s}\n' "$last"
      ;;
    get_btw_history)
      printf '{"id":%s,"type":"response","command":"get_btw_history","success":true,"data":{"records":[%s]}}\n' "$id" "$last"
      ;;
    btw_cancel)
      printf '{"id":%s,"type":"response","command":"btw_cancel","success":true,"data":{"cancelled":true}}\n' "$id"
      ;;
    *)
      printf '{"id":%s,"type":"response","command":"%s","success":false,"error":"Unknown command: %s"}\n' "$id" "$kind" "$kind"
      ;;
  esac
  printf 'END\n'
done
"#;

/// A folder with a program called `omp` in it that is the script `script`, as a copy of omp is on a PATH: the folder is what the PATH names. The program is run by a shell that reads it
/// (`Program::run`), for a file that was written a moment ago may not be run at once.
pub(super) fn folder_with_omp(folder: &Path, script: &str) -> PathBuf {
    std::fs::create_dir_all(folder).expect("a folder for the copy of omp");
    let file = folder.join("omp");
    std::fs::write(&file, script).expect("the copy of omp is written");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).expect("the copy of omp can be run");
    folder.to_path_buf()
}

/// A copy of omp that runs, with its end of the pipes: what is written to it, and the lines that it prints, which a thread reads so that a copy that says nothing is a failure of the test
/// and not a hang of it.
pub(super) struct Program {
    child: Child,
    to: ChildStdin,
    from: mpsc::Receiver<String>,
}

impl Program {
    /// The copy at `file` is started.
    pub(super) fn run(file: &Path) -> Program {
        let mut child = Command::new("sh").arg(file).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("the copy of omp starts");
        let to = child.stdin.take().expect("its input");
        let out = child.stdout.take().expect("its output");
        let (tx, from) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Program { child, to, from }
    }

    /// One line is written to it, and the lines that it prints in answer to it are given, in order, up to the mark that says it is done.
    pub(super) fn ask(&mut self, line: &str) -> Vec<String> {
        writeln!(self.to, "{line}").and_then(|()| self.to.flush()).expect("the copy of omp reads what it is told");
        let mut said = Vec::new();
        loop {
            match self.from.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))) {
                Ok(line) if line == "END" => return said,
                Ok(line) => said.push(line),
                Err(why) => panic!("the copy of omp did not finish its answer to {line} ({why}): {said:?}"),
            }
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
