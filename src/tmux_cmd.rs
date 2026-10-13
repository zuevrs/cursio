//! `cursio tmux`: attaches a session of tmux to the session server, so that every window of it shows the windows of that
//! session as tabs (`tmuxsrv` does the listening, `workspace/tmux.rs` the tabs), and lists the sessions a tmux server has.
//! A person at a window does the same from the palette ("Attach to tmux Session..."); this is for scripts, and for a
//! computer that is only reached by ssh (`--machine`).

use crate::server;
use crate::tmuxcc::Attach;
use crate::wire::{Reply, Request};

const USAGE: &str = "\
usage: cursio tmux attach [NAME] [--socket NAME] [--machine NAME]
       cursio tmux sessions [--socket NAME] [--machine NAME] [--json]

attach follows the session NAME of tmux (without one, the one tmux would pick) as tabs of the windows of Cursio, one for each
window of the session; closing the tabs lets go of the session, which goes on where it is. sessions lists what a tmux
server has. --socket NAME is tmux's -L: another server of tmux than the default one.
";

pub fn command(args: &[String]) -> i32 {
    let mut socket = None;
    let mut json = false;
    let mut words: Vec<String> = Vec::new();
    let mut args = args.iter();
    while let Some(word) = args.next() {
        match word.as_str() {
            "--help" | "-h" => {
                print!("{USAGE}");
                return 0;
            }
            "--json" => json = true,
            "--socket" => match args.next() {
                Some(name) => socket = Some(name.clone()),
                None => {
                    eprintln!("cursio tmux: --socket wants the name of a tmux server");
                    return 2;
                }
            },
            other => match other.strip_prefix("--socket=") {
                Some(name) => socket = Some(name.to_string()),
                None => words.push(word.clone()),
            },
        }
    }
    match words.first().map(String::as_str) {
        Some("attach") => attach(words.get(1).cloned(), socket),
        Some("sessions") | Some("ls") => sessions(socket, json),
        _ => {
            eprint!("{USAGE}");
            2
        }
    }
}

fn attach(target: Option<String>, socket: Option<String>) -> i32 {
    let mut line = match server::Line::open(true) {
        Ok(line) => line,
        Err(error) => {
            eprintln!("cursio tmux: there is no session server to attach with: {error}");
            return 1;
        }
    };
    // The windows say how much room they have once they have laid the session out.
    let ask = Attach { target, socket, cols: 120, rows: 40, cell_w: 8, cell_h: 17, scrollback: 10_000 };
    match line.call(&Request::Tmux(ask)) {
        Ok(Reply::TmuxAttached { link }) => {
            println!("attached (tmux session {link} of this server)");
            0
        }
        Ok(Reply::Error { message, .. }) => {
            eprintln!("cursio tmux: {message}");
            1
        }
        Ok(_) => {
            eprintln!("cursio tmux: the server answered something else");
            1
        }
        Err(error) => {
            eprintln!("cursio tmux: {error}");
            1
        }
    }
}

fn sessions(socket: Option<String>, json: bool) -> i32 {
    let mut line = match server::Line::open(true) {
        Ok(line) => line,
        Err(error) => {
            eprintln!("cursio tmux: there is no session server to ask: {error}");
            return 1;
        }
    };
    match line.call(&Request::TmuxSessions { socket }) {
        Ok(Reply::TmuxSessions(rows)) => {
            if json {
                println!("{}", serde_json::to_string(&rows).unwrap_or_default());
            } else if rows.is_empty() {
                println!("no tmux sessions");
            } else {
                for row in rows {
                    println!("{}", session_line(&row));
                }
            }
            0
        }
        Ok(Reply::Error { message, .. }) => {
            eprintln!("cursio tmux: {message}");
            1
        }
        Ok(_) => {
            eprintln!("cursio tmux: the server answered something else");
            1
        }
        Err(error) => {
            eprintln!("cursio tmux: {error}");
            1
        }
    }
}

fn session_line(row: &crate::tmuxcc::SessionRow) -> String {
    let name: String = row.name.chars().map(|ch| if ch.is_control() { '?' } else { ch }).collect();
    let windows = if row.windows == 1 { "window" } else { "windows" };
    format!("{name}\t{} {windows}\t{} attached", row.windows, row.attached)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_session_lines_replace_control_characters() {
        let row = crate::tmuxcc::SessionRow { id: 0, name: "a\x1bb\nc".into(), windows: 1, attached: 2 };
        assert_eq!(session_line(&row), "a?b?c\t1 window\t2 attached");
    }
}
