//! A far computer that is a folder of the test, for what goes over ssh to an agent of a computer that is not open: a program that stands in for ssh and one that stands in for the Cursio that
//! ssh runs there, both scripts of `sh`. What the far side shows is a file for each pane (the question, then its offers as `N. label`), and what it saw is in files too: how many times ssh was
//! started, what Cursio there was asked and what it pressed. A test reads those, so that it knows what the far side did and not only what the window was told. Nothing reaches a network, and
//! no agent is started: the real ssh is never run (and were it run, the options of `machine` end it at once).

use crate::config::MachineConfig;
use crate::testkit::scratch::Scratch;
use std::path::{Path, PathBuf};

/// ssh, as the far computer's door: what it does with the command it was given is the file `mode` of the folder. `drop` is a connection that falls before the command is there (nothing
/// is pressed), `lose_reply` one that falls after the command ran (it was pressed, and no word of it comes back), `late` one that holds the command for `late_for` seconds before it goes
/// on, `moves_on` one that holds the command while the agent there goes on (what the pane shows and how many times its agent has said anything become what the `next.` files say,
/// `Peer::later`) and then lets it through, and anything else lets it through. A run with no words is only the first run of the program, which the system looks at before it lets it go
/// (`Peer::new` pays that), and it counts for nothing.
const SSH: &str = r#"#!/bin/sh
STATE='@STATE@'
[ $# -gt 0 ] || exit 0
echo call >> "$STATE/ssh.log"
for last; do :; done
mode=$(cat "$STATE/mode" 2>/dev/null)
case "$mode" in
  drop)
    echo "client_loop: send disconnect: Connection reset by peer" >&2
    exit 255 ;;
  lose_reply)
    sh -c "$last" > /dev/null 2>&1
    echo "client_loop: send disconnect: Broken pipe" >&2
    exit 255 ;;
  late)
    sleep "$(cat "$STATE/late_for" 2>/dev/null || echo 2)"
    exec sh -c "$last" ;;
  moves_on)
    for next in "$STATE"/next.*; do
      [ -f "$next" ] || continue
      name=${next##*/}
      cp "$next" "$STATE/${name#next.}"
    done
    exec sh -c "$last" ;;
  *)
    exec sh -c "$last" ;;
esac
"#;

/// Cursio there, which knows three things: `answer PANE` alone reads what the pane asks (its file as it is: the question, then its offers), which is what the card of the rail reads its offers by;
/// and `answer --label LABEL [--said N] PANE N` presses offer N of what the pane asks when that offer says LABEL (the pane's file is the question and its
/// offers), and, with `--said`, only while the agent in the pane has said N times (the file `said.PANE`: none is 0), as `cursio answer` reads it after the screen; and then the question is
/// answered (the file is emptied). It is as `cursio answer` is for a pane that asks, and for one that does not or that asks something else. And `send [--force] [--said N] -- PANE WORDS` types
/// the words (a line of `typed.log`): with `--said` only while the agent in the pane has said N times, as `cursio send` reads it before it types, and a pane that asks (its file is not empty)
/// refuses words that are not forced, as the server's typing guard does where the agent waits for its person. Typed words are what the agent was waiting for: the file is emptied. With `--intent I` (after `--said`) the press or the typing is made once for the pane, the intent and the count, as the server there does it: a second send with the same three is told that it went, and
/// does nothing (`intents.log`). Where the file `old` is, it is a Cursio from before `--said` and `--intent`, which refuses the words and presses and types nothing.
const CURSIO: &str = r#"#!/bin/sh
STATE='@STATE@'
[ $# -gt 0 ] || exit 0
echo "$*" >> "$STATE/cursio.log"
if [ "$1" = answer ] && [ "$2" != --label ]; then
  cat "$STATE/screen.$2" 2>/dev/null
  exit 0
fi
if [ "$1" = send ]; then
  shift
  force=
  said=
  intent=
  while [ $# -gt 0 ]; do
    case "$1" in
      --force) force=1; shift ;;
      --said)
        if [ -f "$STATE/old" ]; then
          echo "cursio: --said is not an option of this command" >&2
          exit 2
        fi
        said=$2
        shift 2 ;;
      --intent)
        if [ -f "$STATE/old" ]; then
          echo "cursio: --intent is not an option of this command" >&2
          exit 2
        fi
        intent=$2
        shift 2 ;;
      --) shift; break ;;
      *) break ;;
    esac
  done
  pane=$1
  shift
  if [ -n "$said" ] && [ "$said" != "$(cat "$STATE/said.$pane" 2>/dev/null || echo 0)" ]; then
    echo "cursio: it asks something else now: pane $pane has said something since the words were written" >&2
    exit 1
  fi
  if [ -s "$STATE/screen.$pane" ] && [ -z "$force" ]; then
    echo "cursio: refused: the agent is waiting for you; answer it first" >&2
    exit 2
  fi
  if [ -n "$intent" ]; then
    if grep -qxF "$pane|$intent|$said" "$STATE/intents.log" 2>/dev/null; then
      exit 0
    fi
    echo "$pane|$intent|$said" >> "$STATE/intents.log"
  fi
  echo "$pane|$*" >> "$STATE/typed.log"
  : > "$STATE/screen.$pane"
  exit 0
fi
if [ "$1" != answer ] || [ "$2" != --label ]; then
  echo "cursio: the stand-in has nothing for $1" >&2
  exit 2
fi
label=$3
shift 3
said=
if [ "$1" = --said ]; then
  if [ -f "$STATE/old" ]; then
    echo "cursio: --said is not an option of this command" >&2
    exit 2
  fi
  said=$2
  shift 2
fi
intent=
if [ "$1" = --intent ]; then
  if [ -f "$STATE/old" ]; then
    echo "cursio: --intent is not an option of this command" >&2
    exit 2
  fi
  intent=$2
  shift 2
fi
pane=$1
n=$2
screen="$STATE/screen.$pane"
if [ ! -s "$screen" ]; then
  echo "cursio: nothing is being asked in pane $pane" >&2
  exit 1
fi
offer=$(sed -n "$((n + 1))p" "$screen")
if [ "$offer" != "$n. $label" ]; then
  echo "cursio: it asks something else now: option $n of pane $pane is not the one that was picked" >&2
  exit 1
fi
if [ -n "$said" ] && [ "$said" != "$(cat "$STATE/said.$pane" 2>/dev/null || echo 0)" ]; then
  echo "cursio: it asks something else now: pane $pane has said something since option $n was picked" >&2
  exit 1
fi
if [ -n "$intent" ]; then
  if grep -qxF "$pane|$intent|$said" "$STATE/intents.log" 2>/dev/null; then
    exit 0
  fi
  echo "$pane|$intent|$said" >> "$STATE/intents.log"
fi
echo "$pane|$label|$n|$(sed -n 1p "$screen")" >> "$STATE/presses.log"
: > "$screen"
exit 0
"#;

/// The far computer `box`, in a folder that goes when this does.
pub(super) struct Peer {
    dir: Scratch,
    ssh: PathBuf,
    cursio: PathBuf,
}

impl Peer {
    pub(super) fn new(name: &str) -> Peer {
        let dir = Scratch::new(name);
        let home = dir.create().to_path_buf();
        let state = home.join("state");
        std::fs::create_dir_all(&state).unwrap();
        let said = state.to_str().expect("a folder whose name is text").to_string();
        // The scripts hold the folder in single quotes, and the far command runs the program by its name as the settings give it: a name with a quote or a blank in it is not one for this.
        assert!(!said.contains(|c: char| c == '\'' || c.is_whitespace()), "{said}");
        let cursio = crate::testkit::stage::executable(&home.join("cursio"), CURSIO.replace("@STATE@", &said));
        let ssh = crate::testkit::stage::executable(&home.join("ssh"), SSH.replace("@STATE@", &said));
        // The first run of a program that was just written is held back by the system, one program at a time: it is paid here, and not by a send that is given a short time.
        crate::testkit::stage::first_run(&cursio);
        crate::testkit::stage::first_run(&ssh);
        Peer { dir, ssh, cursio }
    }

    fn state(&self) -> PathBuf {
        self.dir.path().join("state")
    }

    /// The program that stands in for ssh (`testkit::remote::program_in_test`).
    pub(super) fn ssh(&self) -> &str {
        self.ssh.to_str().expect("a path of text")
    }

    /// The Computer as the settings have it: Cursio there is the stand-in. The options are for the day the real ssh is run by mistake: it is not to reach anything, and says so at once.
    pub(super) fn machine(&self) -> MachineConfig {
        MachineConfig {
            name: "box".into(),
            host: "box.test".into(),
            command: Some(self.cursio.to_str().expect("a path of text").to_string()),
            ssh_args: ["-F", "/dev/null", "-o", "ProxyCommand=false"].map(String::from).to_vec(),
            watch: false,
        }
    }

    /// How the door behaves from now on (see `SSH`).
    pub(super) fn mode(&self, mode: &str) {
        std::fs::write(self.state().join("mode"), mode).unwrap();
    }

    /// How many seconds the door holds a command in `late` mode.
    pub(super) fn late_for(&self, seconds: u32) {
        std::fs::write(self.state().join("late_for"), seconds.to_string()).unwrap();
    }

    /// What the pane asks now: the question and its offers, in the order they are numbered.
    pub(super) fn screen(&self, pane: u32, question: &str, offers: &[&str]) {
        std::fs::write(self.state().join(format!("screen.{pane}")), dialog(question, offers)).unwrap();
    }

    /// How many times the agent in the pane has said anything to the server there: what a press that is held to its question is checked by. An agent that was never given a number has said nothing, 0.
    pub(super) fn said(&self, pane: u32, times: u64) {
        std::fs::write(self.state().join(format!("said.{pane}")), times.to_string()).unwrap();
    }

    /// What the pane asks, and how many times its agent has said anything, by the time a command that is held up on the way is there (the `moves_on` mode of the door): the agent has
    /// gone on, and asks again, in the same words with the same offers if the test says so.
    pub(super) fn later(&self, pane: u32, question: &str, offers: &[&str], said: u64) {
        std::fs::write(self.state().join(format!("next.screen.{pane}")), dialog(question, offers)).unwrap();
        std::fs::write(self.state().join(format!("next.said.{pane}")), said.to_string()).unwrap();
    }

    /// The Cursio there is one from before `--said`: it refuses the word, and presses nothing.
    pub(super) fn is_old(&self) {
        std::fs::write(self.state().join("old"), "").unwrap();
    }

    /// The pane asks nothing now.
    pub(super) fn quiet(&self, pane: u32) {
        std::fs::write(self.state().join(format!("screen.{pane}")), "").unwrap();
    }

    /// How many times ssh was started.
    pub(super) fn calls(&self) -> usize {
        lines(&self.state().join("ssh.log")).len()
    }

    /// What Cursio there was asked, one line for each time, as it was given the words.
    pub(super) fn asked(&self) -> Vec<String> {
        lines(&self.state().join("cursio.log"))
    }

    /// What was pressed there: `pane|label|number|the question it was pressed on`.
    pub(super) fn presses(&self) -> Vec<String> {
        lines(&self.state().join("presses.log"))
    }

    /// What was typed there as words: `pane|the words`.
    pub(super) fn typed(&self) -> Vec<String> {
        lines(&self.state().join("typed.log"))
    }

    /// The presses and typings that were made for an intent there: `pane|intent|count`, one line for each that was carried out (a send that was made again for the same is not in it twice).
    pub(super) fn intents(&self) -> Vec<String> {
        lines(&self.state().join("intents.log"))
    }
}

/// What a pane's file holds of a question: the question, then its offers as `N. label`.
fn dialog(question: &str, offers: &[&str]) -> String {
    let mut text = format!("{question}\n");
    for (at, offer) in offers.iter().enumerate() {
        text.push_str(&format!("{}. {offer}\n", at + 1));
    }
    text
}

fn lines(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file).map(|text| text.lines().map(str::to_string).collect()).unwrap_or_default()
}
