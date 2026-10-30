//! A script that is fed while it runs (`serve DIR [IDLE_MS]`, fix140 m1): the monkey (a program of the tools, `monkey.py`) writes the steps of the
//! next chunk after it has read what the window shows for the last one, so that it presses what is drawn and never a name it made up.
//!
//! `serve` is the last step of the script that a run starts with. From then on, when the steps in hand are done, the run waits for the file
//! `DIR/chunk-NNNN.txt` (NNNN counts from 0001), runs its lines as steps of the same script, and writes `DIR/chunk-NNNN.done` (the number of lines it
//! ran) when the last of them is done: the file that a reader of the window's own files (`describe`, `controls`, `chat` ...) waits for before it reads
//! them. A chunk is written whole and put in place by a rename, so a half-written one is never read. A run that gets no chunk for IDLE_MS (60 s when
//! left out) ends the app, so that a monkey that died leaves no window behind. Nothing here runs for a script without the step.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How often the folder is looked at while the run waits for its next chunk.
const LOOK_EVERY: Duration = Duration::from_millis(20);
/// How long a run waits for a chunk when the step does not say.
const IDLE_AFTER: Duration = Duration::from_secs(60);

/// The steps still to run, and the folder that more are fed from once these are done.
pub(super) struct Feed {
    pending: VecDeque<String>,
    serving: Option<Serving>,
}

struct Serving {
    dir: PathBuf,
    idle: Duration,
    /// The number of the chunk that is to be read next.
    next: u32,
    /// The chunk whose lines are being run: its `.done` is written when they are.
    running: Option<u32>,
}

impl Feed {
    pub(super) fn new(script: &str) -> Self {
        Self { pending: script.lines().map(str::to_string).collect(), serving: None }
    }

    /// The step `serve DIR [IDLE_MS]`: what comes after the steps in hand is read from DIR.
    pub(super) fn serve(&mut self, rest: &str) -> Result<(), String> {
        let (dir, idle) = parse(rest)?;
        self.serving = Some(Serving { dir, idle, next: 1, running: None });
        Ok(())
    }

    /// The next line of the script: one that is in hand, else the first of the next chunk. None when the script is over (it has no `serve`), or when
    /// no chunk came in time (the app is quit then).
    pub(super) async fn next(&mut self, cx: &mut gpui_kit::AsyncApp) -> Option<String> {
        loop {
            if let Some(line) = self.pending.pop_front() {
                return Some(line);
            }
            let serving = self.serving.as_mut()?;
            if let Some(done) = serving.running.take() {
                // The last line of the chunk has run: whoever wrote the chunk is told.
                write_done(&serving.dir, done);
            }
            let began = Instant::now();
            let lines = loop {
                if let Some(lines) = take_chunk(&serving.dir, serving.next) {
                    break lines;
                }
                if began.elapsed() >= serving.idle {
                    eprintln!("cursio: serve: no chunk came in {} ms, the app ends", serving.idle.as_millis());
                    cx.update(|cx| cx.quit());
                    return None;
                }
                cx.background_executor().timer(LOOK_EVERY).await;
            };
            serving.running = Some(serving.next);
            serving.next += 1;
            self.pending.extend(lines);
        }
    }
}

/// `DIR [IDLE_MS]`, as the step says it.
fn parse(rest: &str) -> Result<(PathBuf, Duration), String> {
    let mut words = rest.split_whitespace();
    let dir = words.next().ok_or_else(|| "it wants a folder: serve DIR [IDLE_MS]".to_string())?;
    let idle = match words.next() {
        None => IDLE_AFTER,
        Some(ms) => Duration::from_millis(ms.parse().map_err(|_| format!("IDLE_MS is a number of milliseconds, not {ms:?}"))?),
    };
    if words.next().is_some() {
        return Err("it takes a folder and a time only: serve DIR [IDLE_MS]".to_string());
    }
    Ok((PathBuf::from(dir), idle))
}

fn chunk_path(dir: &Path, number: u32) -> PathBuf {
    dir.join(format!("chunk-{number:04}.txt"))
}

fn done_path(dir: &Path, number: u32) -> PathBuf {
    dir.join(format!("chunk-{number:04}.done"))
}

/// The lines of chunk `number`, if its file is there. The chunk is the file's lines and nothing more: a blank line or a `#` is a step that does nothing.
fn take_chunk(dir: &Path, number: u32) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(chunk_path(dir, number)).ok()?;
    Some(text.lines().map(str::to_string).collect())
}

/// Chunk `number` has run: its `.done` says so, whole or not at all (a rename), so that a reader never finds it half written.
fn write_done(dir: &Path, number: u32) {
    let (done, partial) = (done_path(dir, number), dir.join(format!("chunk-{number:04}.partial")));
    if std::fs::write(&partial, "done\n").and_then(|()| std::fs::rename(&partial, &done)).is_err() {
        eprintln!("cursio: serve: cannot write {}", done.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_step_names_a_folder_and_may_name_a_time() {
        assert_eq!(parse("/tmp/x").unwrap(), (PathBuf::from("/tmp/x"), IDLE_AFTER));
        assert_eq!(parse("/tmp/x 2500").unwrap(), (PathBuf::from("/tmp/x"), Duration::from_millis(2500)));
        assert!(parse("").is_err(), "no folder");
        assert!(parse("/tmp/x soon").unwrap_err().contains("milliseconds"));
        assert!(parse("/tmp/x 5 6").is_err(), "a word too many");
    }

    #[test]
    fn a_chunk_is_read_by_its_number_and_a_missing_one_is_not_there_yet() {
        let dir = std::env::temp_dir().join(format!("cursio-serve-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(take_chunk(&dir, 1), None);
        std::fs::write(chunk_path(&dir, 1), "wait 10\ndescribe /tmp/d.txt\n").unwrap();
        assert_eq!(take_chunk(&dir, 1), Some(vec!["wait 10".to_string(), "describe /tmp/d.txt".to_string()]));
        assert_eq!(take_chunk(&dir, 2), None, "the next chunk is another file");
        write_done(&dir, 1);
        assert_eq!(std::fs::read_to_string(done_path(&dir, 1)).unwrap(), "done\n");
        assert!(!dir.join("chunk-0001.partial").exists(), "the half-written name is gone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_steps_in_hand_come_first_and_a_script_with_no_serve_has_only_those() {
        let feed = Feed::new("wait 1\n\nserve /tmp/x\nwait 2");
        assert_eq!(feed.pending.iter().map(String::as_str).collect::<Vec<_>>(), ["wait 1", "", "serve /tmp/x", "wait 2"]);
        assert!(feed.serving.is_none());
    }

    #[test]
    fn serve_starts_at_chunk_one() {
        let mut feed = Feed::new("");
        feed.serve("/tmp/x 100").unwrap();
        let serving = feed.serving.as_ref().unwrap();
        assert_eq!((serving.next, serving.running, serving.idle), (1, None, Duration::from_millis(100)));
        assert!(feed.serve("").is_err());
    }
}
