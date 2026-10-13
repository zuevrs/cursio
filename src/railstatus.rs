//! `cursio rail status`: what the rail's windows are, as the system has them, asked of the window that is running.
//!
//! The session server keeps the panes and knows nothing of windows; the window is another program, and it is the one
//! that can say which class its panel is, how high it sits, which Spaces it is on and whether it is on the one in
//! front. So the window listens on a socket of its own (`window.sock`, next to the session server's) for a question
//! from the command line, and answers it in words, or as JSON for a script. A scripted run has no window system to
//! ask, and says so.

use crate::railplan::{PanelPlan, Policy, behaviour_words, level_words};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Where the window listens for questions from the command line.
pub fn socket_path() -> PathBuf {
    crate::config::data_dir().join("window.sock")
}

/// One of the rail's windows, as the system has it.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelFacts {
    /// `pill` or `card`.
    pub which: String,
    /// The class of the window object.
    pub class: String,
    /// Whether it is an `NSPanel` (a window that does not take the keyboard from the app that has it).
    pub is_panel: bool,
    pub level: i64,
    /// `NSWindowCollectionBehavior`, as the system numbers it.
    pub behaviour: u64,
    pub floating: bool,
    pub hides_on_deactivate: bool,
    pub can_hide: bool,
    pub visible: bool,
    pub on_active_space: bool,
    /// x, y, width, height, in the system's own coordinates.
    pub frame: [f64; 4],
    /// The screen it is on, by name.
    pub screen: Option<String>,
}

/// What the window knows of the rail.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// A scripted run has no window system to ask.
    pub scripted: bool,
    pub policy: Option<Policy>,
    pub over_fullscreen: bool,
    /// `rail_everywhere` of the config.
    pub everywhere: bool,
    /// Whether the rail is on the screen at all just now.
    pub shown: bool,
    /// What its windows were asked to be, to be read beside what they are.
    pub meant: Option<PanelPlan>,
    pub panels: Vec<PanelFacts>,
}

/// What of a window is not what it was asked to be, in words.
pub fn differences(plan: &PanelPlan, panel: &PanelFacts) -> Vec<&'static str> {
    let mut differs = Vec::new();
    if panel.level != plan.level {
        differs.push("level");
    }
    if panel.behaviour != plan.behaviour {
        differs.push("collection");
    }
    if panel.floating != plan.floating {
        differs.push("floating panel");
    }
    if panel.hides_on_deactivate != plan.hides_on_deactivate {
        differs.push("hides on deactivate");
    }
    if panel.can_hide != plan.can_hide {
        differs.push("can hide");
    }
    differs
}

fn yes(on: bool) -> &'static str {
    if on { "yes" } else { "no" }
}

impl Facts {
    pub fn scripted() -> Facts {
        Facts { scripted: true, ..Facts::default() }
    }

    /// The report, as `cursio rail status` prints it.
    pub fn words(&self) -> String {
        if self.scripted {
            return "scripted: no window system\n".to_string();
        }
        let on = |on: bool| if on { "on" } else { "off" };
        let mut out = format!("rail: {}\n", if self.shown { "shown" } else { "away" });
        out.push_str(&format!("activation policy: {}\n", self.policy.map_or("unknown", Policy::word)));
        out.push_str(&format!("over_fullscreen: {}\n", on(self.over_fullscreen)));
        out.push_str(&format!("rail_everywhere: {}\n", on(self.everywhere)));
        if let Some(plan) = &self.meant {
            out.push_str(&format!("asked of the system: level {}; {}", level_words(plan.level), behaviour_words(plan.behaviour)));
            out.push_str(if plan.floating { "; floating panel\n" } else { "\n" });
            out.push_str(&format!("over another app's full screen: {}\n", plan.expect.word()));
        }
        for which in ["pill", "card"] {
            let Some(panel) = self.panels.iter().find(|panel| panel.which == which) else {
                out.push_str(&format!("{which}: none\n"));
                continue;
            };
            out.push_str(&format!("{which}: {} ({})\n", panel.class, if panel.is_panel { "an NSPanel" } else { "NOT an NSPanel" }));
            out.push_str(&format!("  level: {}\n", level_words(panel.level)));
            out.push_str(&format!("  collection: {}\n", behaviour_words(panel.behaviour)));
            out.push_str(&format!(
                "  floating panel: {}, hides on deactivate: {}, can hide: {}\n",
                yes(panel.floating),
                yes(panel.hides_on_deactivate),
                yes(panel.can_hide)
            ));
            out.push_str(&format!("  visible: {}, on the active Space: {}\n", yes(panel.visible), yes(panel.on_active_space)));
            let [x, y, w, h] = panel.frame;
            out.push_str(&format!("  frame: {x:.0} {y:.0} {w:.0} {h:.0}\n"));
            out.push_str(&format!("  screen: {}\n", panel.screen.as_deref().unwrap_or("none")));
            if let Some(plan) = &self.meant {
                let differs = differences(plan, panel);
                if differs.is_empty() {
                    out.push_str("  as asked: yes\n");
                } else {
                    out.push_str(&format!("  as asked: no, differs in {}\n", differs.join(", ")));
                }
            }
        }
        out
    }

    /// The same, for a script.
    pub fn json(&self) -> String {
        let panel = |panel: &PanelFacts| -> Value {
            json!({
                "which": panel.which,
                "class": panel.class,
                "is_panel": panel.is_panel,
                "level": panel.level,
                "collection": behaviour_words(panel.behaviour),
                "collection_bits": panel.behaviour,
                "floating": panel.floating,
                "hides_on_deactivate": panel.hides_on_deactivate,
                "can_hide": panel.can_hide,
                "visible": panel.visible,
                "on_active_space": panel.on_active_space,
                "frame": panel.frame,
                "screen": panel.screen,
                "differs": self.meant.as_ref().map(|plan| differences(plan, panel)),
            })
        };
        let value = if self.scripted {
            json!({ "scripted": true, "note": "no window system" })
        } else {
            json!({
                "scripted": false,
                "rail": if self.shown { "shown" } else { "away" },
                "activation_policy": self.policy.map(|policy| format!("{policy:?}").to_lowercase()),
                "over_fullscreen": self.over_fullscreen,
                "rail_everywhere": self.everywhere,
                "over_another_apps_full_screen": self.meant.map(|plan| format!("{:?}", plan.expect).to_lowercase()),
                "panels": self.panels.iter().map(panel).collect::<Vec<_>>(),
            })
        };
        let mut text = serde_json::to_string_pretty(&value).unwrap_or_default();
        text.push('\n');
        text
    }
}

/// What the window says to a question, given what it knows. The question is a line: `status`, or `status json`.
pub fn answer(question: &str, facts: impl FnOnce() -> Facts) -> String {
    match question.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["status"] => facts().words(),
        ["status", "json"] => facts().json(),
        _ => format!("cursio: the window has no answer to {question:?}\n"),
    }
}

/// Only the user who runs the window may ask it anything: a socket is a door.
#[cfg(not(target_os = "linux"))]
fn same_user(stream: &UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    let (mut uid, mut gid) = (0, 0);
    // SAFETY: out-pointers are valid for the call.
    let status = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
    // SAFETY: getuid cannot fail.
    status == 0 && uid == unsafe { libc::getuid() }
}

/// Only the user who runs the window may ask it anything: a socket is a door.
#[cfg(target_os = "linux")]
fn same_user(stream: &UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    // SAFETY: a zeroed credentials struct is a valid value, and the kernel fills it in through pointers that are valid
    // for the call.
    unsafe {
        let mut credentials: libc::ucred = std::mem::zeroed();
        let mut size = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        let status = libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut credentials).cast(),
            &mut size,
        );
        status == 0 && credentials.uid == libc::getuid()
    }
}

/// The window begins to listen, on a thread of its own. `reply` is given each question (a line, without its end) and
/// says what to answer; it runs on the thread of the one who asks, so it must not wait for long.
pub fn serve(reply: impl Fn(&str) -> String + Send + 'static) -> std::io::Result<()> {
    serve_at(&socket_path(), reply)
}

fn serve_at(path: &Path, reply: impl Fn(&str) -> String + Send + 'static) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    if let Some(dir) = path.parent() {
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    }
    // Another window of this user, here, answers already: it is the one that is asked.
    if UnixStream::connect(path).is_ok() {
        return Ok(());
    }
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    std::thread::Builder::new().name("window answers".into()).spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                continue;
            };
            if !same_user(&stream) {
                continue;
            }
            // A question is a line and an answer is a page; they are taken one at a time.
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
            let mut line = String::new();
            if BufReader::new(&stream).take(256).read_line(&mut line).is_ok() {
                let _ = (&stream).write_all(reply(line.trim()).as_bytes());
            }
        }
    })?;
    Ok(())
}

/// Asks the window that runs here a question, and gives what it answered.
pub fn ask(question: &str) -> Result<String, String> {
    ask_at(&socket_path(), question)
}

fn ask_at(path: &Path, question: &str) -> Result<String, String> {
    let mut stream = UnixStream::connect(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused => {
            format!("no Cursio window is running here (nothing answers at {})", path.display())
        }
        _ => format!("cannot ask the window at {}: {error}", path.display()),
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    writeln!(stream, "{question}").map_err(|error| format!("cannot ask the window: {error}"))?;
    let mut text = String::new();
    stream.read_to_string(&mut text).map_err(|error| format!("the window did not answer: {error}"))?;
    if text.is_empty() {
        return Err("the window answered nothing".to_string());
    }
    Ok(text)
}

const USAGE: &str = "usage: cursio rail status [--json]

What the rail's windows are, as the system has them, asked of the running window: the class of the panel, how high it
sits, which Spaces it is on (the words of NSWindowCollectionBehavior), whether it is on the Space in front, whether the
app has a Dock icon, and `rail_everywhere` of the config. A scripted run says \"scripted: no window system\".";

/// `cursio rail ...`: what it prints, and the status to leave with.
pub fn run(args: &[String]) -> i32 {
    let json = args.iter().any(|arg| arg == "--json");
    let words: Vec<&str> = args.iter().map(String::as_str).filter(|arg| *arg != "--json").collect();
    match words.as_slice() {
        ["status"] => match ask(if json { "status json" } else { "status" }) {
            Ok(text) => {
                print!("{text}");
                0
            }
            Err(why) => {
                eprintln!("cursio: {why}");
                1
            }
        },
        ["help"] | ["-h"] | ["--help"] => {
            println!("{USAGE}");
            0
        }
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::railplan::panel_plan;

    fn pill(plan: &PanelPlan) -> PanelFacts {
        PanelFacts {
            which: "pill".to_string(),
            class: "GPUIPanel".to_string(),
            is_panel: true,
            level: plan.level,
            behaviour: plan.behaviour,
            floating: plan.floating,
            hides_on_deactivate: plan.hides_on_deactivate,
            can_hide: plan.can_hide,
            visible: true,
            on_active_space: true,
            frame: [1432.0, 400.4, 48.0, 213.6],
            screen: Some("Built-in Retina Display".to_string()),
        }
    }

    fn facts(policy: Policy, everywhere: bool) -> Facts {
        let plan = panel_plan(policy, everywhere);
        Facts {
            scripted: false,
            policy: Some(policy),
            over_fullscreen: policy == Policy::Accessory,
            everywhere,
            shown: true,
            meant: Some(plan),
            panels: vec![pill(&plan)],
        }
    }

    #[test]
    fn a_scripted_run_says_it_has_no_window_system() {
        assert_eq!(Facts::scripted().words(), "scripted: no window system\n");
        assert_eq!(answer("status", Facts::scripted), "scripted: no window system\n");
        let json: Value = serde_json::from_str(&answer("status json", Facts::scripted)).unwrap();
        assert_eq!(json["scripted"], true);
        assert_eq!(json["note"], "no window system");
    }

    #[test]
    fn the_report_says_what_the_panel_is_in_words() {
        let text = facts(Policy::Accessory, true).words();
        assert_eq!(
            text,
            "rail: shown\n\
             activation policy: accessory (no Dock icon)\n\
             over_fullscreen: on\n\
             rail_everywhere: on\n\
             asked of the system: level 25 (status); canJoinAllSpaces stationary ignoresCycle fullScreenAuxiliary; floating panel\n\
             over another app's full screen: yes (believed: on every Space, and the app has no Dock icon)\n\
             pill: GPUIPanel (an NSPanel)\n\
             \x20 level: 25 (status)\n\
             \x20 collection: canJoinAllSpaces stationary ignoresCycle fullScreenAuxiliary\n\
             \x20 floating panel: yes, hides on deactivate: no, can hide: no\n\
             \x20 visible: yes, on the active Space: yes\n\
             \x20 frame: 1432 400 48 214\n\
             \x20 screen: Built-in Retina Display\n\
             \x20 as asked: yes\n\
             card: none\n"
        );
    }

    #[test]
    fn what_the_system_did_not_give_is_said() {
        let mut report = facts(Policy::Regular, true);
        report.panels[0].level = 3;
        report.panels[0].behaviour = crate::railplan::space::ACTIVE_SPACE;
        report.panels[0].on_active_space = false;
        report.panels[0].class = "NSWindow".to_string();
        report.panels[0].is_panel = false;
        report.panels[0].screen = None;
        report.shown = false;
        let text = report.words();
        assert!(text.contains("rail: away\n"), "{text}");
        assert!(text.contains("pill: NSWindow (NOT an NSPanel)\n"), "{text}");
        assert!(text.contains("  level: 3 (floating)\n"), "{text}");
        assert!(text.contains("  collection: moveToActiveSpace\n"), "{text}");
        assert!(text.contains("on the active Space: no\n"), "{text}");
        assert!(text.contains("  screen: none\n"), "{text}");
        assert!(text.contains("  as asked: no, differs in level, collection\n"), "{text}");
        // A Dock icon and a rail that is on every Space: doubtful, and said so.
        assert!(text.contains("over another app's full screen: doubtful"), "{text}");
    }

    #[test]
    fn the_card_is_reported_when_there_is_one() {
        let mut report = facts(Policy::Regular, false);
        let mut card = report.panels[0].clone();
        card.which = "card".to_string();
        report.panels.push(card);
        let text = report.words();
        assert!(text.contains("card: GPUIPanel (an NSPanel)\n"), "{text}");
        assert!(!text.contains("card: none"), "{text}");
        assert!(text.contains("rail_everywhere: off\n") && text.contains("over another app's full screen: no (the rail is not asked"), "{text}");
    }

    #[test]
    fn a_script_reads_the_same_facts_as_json() {
        let json: Value = serde_json::from_str(&answer("status json", || facts(Policy::Accessory, true))).unwrap();
        assert_eq!(json["scripted"], false);
        assert_eq!(json["activation_policy"], "accessory");
        assert_eq!(json["rail"], "shown");
        assert_eq!(json["rail_everywhere"], true);
        assert_eq!(json["over_another_apps_full_screen"], "yes");
        assert_eq!(json["panels"][0]["class"], "GPUIPanel");
        assert_eq!(json["panels"][0]["level"], 25);
        assert_eq!(json["panels"][0]["collection"], "canJoinAllSpaces stationary ignoresCycle fullScreenAuxiliary");
        assert_eq!(json["panels"][0]["on_active_space"], true);
        assert_eq!(json["panels"][0]["differs"], json!([]));
    }

    #[test]
    fn a_question_that_is_not_known_is_told_so() {
        assert!(answer("fly", Facts::default).contains("no answer to \"fly\""));
        assert!(answer("", Facts::default).contains("no answer"));
    }

    #[test]
    fn the_window_answers_a_question_put_from_the_command_line() {
        let dir = std::env::temp_dir().join(format!("cursio-w{}", std::process::id()));
        let path = dir.join("w.sock");
        serve_at(&path, |question| format!("you asked: {question}\n")).unwrap();
        assert_eq!(ask_at(&path, "status").unwrap(), "you asked: status\n");
        assert_eq!(ask_at(&path, "status json").unwrap(), "you asked: status json\n");
        // The socket is the user's alone.
        let mode = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&path).unwrap().permissions());
        assert_eq!(mode & 0o077, 0, "{mode:o}");
        // Nothing listening: it says so.
        let _ = std::fs::remove_dir_all(&dir);
        let error = ask_at(&path, "status").unwrap_err();
        assert!(error.contains("no Cursio window is running here"), "{error}");
    }
}
