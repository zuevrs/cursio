//! `cursio rail status`: what the rail's windows are, as the system has them, asked of the window that is running.
//!
//! The session server keeps the panes and knows nothing of windows; the window is another program, and it is the one
//! that can say which class its panel is, how high it sits, which Spaces it is on and whether it is on the one in
//! front. So the window listens on a socket of its own (`window.sock`, next to the session server's) for a question
//! from the command line, and answers it in words, or as JSON for a script. A scripted run has no window system to
//! ask, and says so.

use crate::browser::native::KeyFacts;
use crate::open_door::Door;
use crate::railplan::{PanelPlan, Policy, behaviour_words, level_words};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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
    /// `outside` of the config's `[rail]`: whether the agents that run outside Cursio (chats of Cursor, sessions in iTerm or over ssh) are on the rail. Off until it is turned on.
    pub outside: bool,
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
        out.push_str(&format!("rail_outside: {}\n", on(self.outside)));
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
                "rail_outside": self.outside,
                "over_another_apps_full_screen": self.meant.map(|plan| format!("{:?}", plan.expect).to_lowercase()),
                "panels": self.panels.iter().map(panel).collect::<Vec<_>>(),
            })
        };
        let mut text = serde_json::to_string_pretty(&value).unwrap_or_default();
        text.push('\n');
        text
    }
}

/// The keyboard of the window, for a script (`focus json`): what a letter needs to reach the window, as the system has it. A letter is typed through the window's own view
/// (`first_responder` is `GPUIView` then) and reaches nothing when the window itself has the keyboard, while a chord still does; the app not being in front, and secure keyboard
/// entry that some program holds, are the other things that keep keys from a window.
fn focus_json(scripted: bool, keys: Option<KeyFacts>, secure_input: bool) -> String {
    let value = match (scripted, keys) {
        (true, _) => json!({ "scripted": true, "note": "no window system" }),
        (false, None) => json!({ "scripted": false, "note": "no window to ask" }),
        (false, Some(keys)) => json!({
            "scripted": false,
            "app_active": keys.app_active,
            "key_window": keys.key_window,
            "window": keys.window,
            "first_responder": keys.first_responder,
            "in_page": keys.in_page,
            "marked_text": keys.marked_text,
            "secure_input": secure_input,
        }),
    };
    let mut text = serde_json::to_string_pretty(&value).unwrap_or_default();
    text.push('\n');
    text
}

/// What the window says to a question, given what it knows. The question is a line: `status`, `status json`, or `focus json`.
pub fn answer(question: &str, facts: impl FnOnce() -> Facts) -> String {
    match question.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["status"] => facts().words(),
        ["status", "json"] => facts().json(),
        ["focus", "json"] => {
            let scripted = facts().scripted;
            let keys = if scripted { None } else { crate::browser::native::keyboard_facts() };
            focus_json(scripted, keys, !scripted && crate::secure_input::system().is_enabled())
        }
        _ => format!("cursio: the window has no answer to {question:?}\n"),
    }
}

/// How long the window's main thread is given to make the answer of `focus json`: a window whose main thread takes longer than this is hung, which is not the same fault as a
/// keyboard path that is dead while the thread answers at once.
const MAIN_THREAD_LIMIT: Duration = Duration::from_secs(2);

/// Whether a question is the one that is told how long the main thread took.
fn asks_focus(question: &str) -> bool {
    question.split_whitespace().eq(["focus", "json"])
}

/// The answer to `focus json` with how long the main thread took to make it, `main_thread_ms`. The facts are made on the window's main thread (the door only hands the question to it),
/// so the time from the question to the answer, seen from the door's thread, is how long that thread took to come to it. `null` after `MAIN_THREAD_LIMIT`, and when what came back is not
/// the facts (the window is closing, or it did not answer in time): a line that says so stands in `note`.
fn with_main_thread_ms(answer: &str, took: Duration) -> String {
    let (mut value, answered) = match serde_json::from_str::<Value>(answer) {
        Ok(value @ Value::Object(_)) => (value, true),
        _ => (json!({ "note": answer.trim() }), false),
    };
    let ms = (answered && took < MAIN_THREAD_LIMIT).then_some(took.as_millis() as u64);
    value["main_thread_ms"] = json!(ms);
    let mut text = serde_json::to_string_pretty(&value).unwrap_or_default();
    text.push('\n');
    text
}

/// The most of a question that the window reads (`open_door::MOST_QUESTION`, which the command line holds a link to). The rail's questions are a few words, and a path that `cursio .` asks it to
/// open is longer (`open_door` writes a byte of a path as three at most).
const QUESTION_MOST: u64 = crate::open_door::MOST_QUESTION as u64;

/// What is answered to a line that was read. A line that fills the limit and has no end was cut, and a path that is cut short is another
/// path, so it is not answered as a question.
fn answer_to(line: &str, reply: impl Fn(&str) -> String) -> String {
    if line.len() as u64 >= QUESTION_MOST && !line.ends_with('\n') {
        return "cursio: that question is too long\n".to_string();
    }
    reply(line.trim())
}

/// The window begins to listen, on a thread of its own. `reply` is given each question (a line, without its end) and
/// says what to answer; it runs on the thread of the one who asks, so it must not wait for long.
pub fn serve(reply: impl Fn(&str) -> String + Send + 'static) -> std::io::Result<()> {
    serve_at(&socket_path(), reply)
}

fn serve_at(path: &Path, reply: impl Fn(&str) -> String + Send + 'static) -> std::io::Result<()> {
    #[cfg(unix)]
    use std::os::unix::fs::DirBuilderExt;
    if let Some(dir) = path.parent() {
        #[cfg(unix)]
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        // Windows: the folder is under the person's own profile, which the other accounts are shut out of.
        #[cfg(windows)]
        std::fs::create_dir_all(dir)?;
    }
    // Another window of this user, here, answers already: it is the one that is asked. (Not waited for: a window that was killed left a door that nothing listens at, and Windows
    // refuses that after two seconds.)
    if crate::os_socket::connect_quickly(path).is_ok() {
        return Ok(());
    }
    let listener = crate::peer::bind_private(path)?;
    std::thread::Builder::new().name("window answers".into()).spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                continue;
            };
            // Only the user who runs the window may ask it anything: a socket is a door.
            if !crate::peer::same_user(&stream) {
                continue;
            }
            // A question is a line and an answer is a page; they are taken one at a time.
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
            let mut line = String::new();
            if BufReader::new(&stream).take(QUESTION_MOST).read_line(&mut line).is_ok() {
                let asked = Instant::now();
                let mut text = answer_to(&line, &reply);
                if asks_focus(&line) {
                    text = with_main_thread_ms(&text, asked.elapsed());
                }
                let _ = (&stream).write_all(text.as_bytes());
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
    match crate::open_door::ask_at(path, question) {
        Door::Answered(text) => Ok(text),
        Door::Nobody => Err(format!("no Cursio window is running here (nothing answers at {})", path.display())),
        Door::Failed(why) => Err(why),
    }
}

const USAGE: &str = "usage: cursio rail status [--json]

What the rail's windows are, as the system has them, asked of the running window: the class of the panel, how high it
sits, which Spaces it is on (the words of NSWindowCollectionBehavior), whether it is on the Space in front, whether the
app has a Dock icon, `rail_everywhere` of the config, and `rail_outside`: whether the agents that run outside Cursio are on
the rail (off until it is turned on). A scripted run says \"scripted: no window system\".";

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
mod door_tests;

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
            outside: false,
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

    // MENDED to the new fact (his A1107a): the report has a line for the switch of the agents that run outside Cursio, `rail_outside`, after `rail_everywhere`.
    #[test]
    fn the_report_says_what_the_panel_is_in_words() {
        let text = facts(Policy::Accessory, true).words();
        assert_eq!(
            text,
            "rail: shown\n\
             activation policy: accessory (no Dock icon)\n\
             over_fullscreen: on\n\
             rail_everywhere: on\n\
             rail_outside: off\n\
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
    fn the_report_says_whether_the_agents_that_run_outside_cursio_are_on_the_rail_in_words_and_in_json() {
        // Off until a person turns it on: what a window of the default config says.
        let off = facts(Policy::Regular, false);
        assert!(off.words().contains("\nrail_outside: off\n"), "{}", off.words());
        let json: Value = serde_json::from_str(&answer("status json", || facts(Policy::Regular, false))).unwrap();
        assert_eq!(json["rail_outside"], false);
        // On, both say so, and the line sits beside `rail_everywhere` and not inside what the panels say.
        let on = Facts { outside: true, ..facts(Policy::Regular, false) };
        let text = on.words();
        assert!(text.contains("rail_everywhere: off\nrail_outside: on\n"), "{text}");
        let json: Value = serde_json::from_str(&answer("status json", || Facts { outside: true, ..facts(Policy::Regular, false) })).unwrap();
        assert_eq!(json["rail_outside"], true);
        // A scripted run has no window system to ask and says nothing of it, as of the rest.
        assert!(!Facts::scripted().words().contains("rail_outside"));
        assert!(USAGE.contains("`rail_outside`"), "the usage line names the switch");
    }

    #[test]
    fn a_question_that_is_not_known_is_told_so() {
        assert!(answer("fly", Facts::default).contains("no answer to \"fly\""));
        assert!(answer("", Facts::default).contains("no answer"));
    }

    fn keys(first_responder: &str) -> KeyFacts {
        KeyFacts { app_active: true, key_window: true, window: "GPUIWindow".to_string(), first_responder: first_responder.to_string(), in_page: false, marked_text: None }
    }

    #[test]
    fn the_door_says_who_has_the_keyboard() {
        let json: Value = serde_json::from_str(&focus_json(false, Some(keys("GPUIView")), false)).unwrap();
        assert_eq!(json["scripted"], false);
        assert_eq!(json["app_active"], true);
        assert_eq!(json["key_window"], true);
        assert_eq!(json["window"], "GPUIWindow");
        assert_eq!(json["first_responder"], "GPUIView");
        assert_eq!(json["in_page"], false);
        assert!(json["marked_text"].is_null(), "{json}");
        assert_eq!(json["secure_input"], false);
        // The window itself having the keyboard, where no letter is heard, is told by the class of the window.
        let lost: Value = serde_json::from_str(&focus_json(false, Some(keys("GPUIWindow")), true)).unwrap();
        assert_eq!(lost["first_responder"], "GPUIWindow");
        assert_eq!(lost["secure_input"], true);
    }

    #[test]
    fn a_scripted_run_and_a_window_that_cannot_be_asked_say_so_to_the_focus_question() {
        let scripted: Value = serde_json::from_str(&answer("focus json", Facts::scripted)).unwrap();
        assert_eq!(scripted["scripted"], true);
        assert_eq!(scripted["note"], "no window system");
        // A test has no window system either: nothing is asked of it.
        let none: Value = serde_json::from_str(&answer("focus json", Facts::default)).unwrap();
        assert_eq!(none["scripted"], false);
        assert_eq!(none["note"], "no window to ask");
        assert!(answer("focus", Facts::default).contains("no answer"));
    }

    #[test]
    fn the_time_the_main_thread_took_is_told_and_is_null_after_two_seconds() {
        let facts = focus_json(false, Some(keys("GPUIView")), false);
        let quick: Value = serde_json::from_str(&with_main_thread_ms(&facts, Duration::from_millis(37))).unwrap();
        assert_eq!(quick["main_thread_ms"], 37);
        assert_eq!(quick["first_responder"], "GPUIView");
        let slow: Value = serde_json::from_str(&with_main_thread_ms(&facts, Duration::from_millis(2100))).unwrap();
        assert!(slow["main_thread_ms"].is_null(), "{slow}");
        assert_eq!(slow["first_responder"], "GPUIView", "what the window said is still there");
        // A reply that is not the facts (the app gives up on the window after three seconds) is a note, and no time.
        let silent: Value = serde_json::from_str(&with_main_thread_ms("the window did not answer in time\n", Duration::from_millis(3000))).unwrap();
        assert!(silent["main_thread_ms"].is_null(), "{silent}");
        assert_eq!(silent["note"], "the window did not answer in time");
    }

    #[cfg(unix)]
    #[test]
    fn only_the_focus_question_is_told_how_long_the_main_thread_took() {
        let dir = std::env::temp_dir().join(format!("cursio-wf{}", std::process::id()));
        let path = dir.join("w.sock");
        serve_at(&path, |question| if question == "focus json" { focus_json(false, Some(keys("GPUIView")), false) } else { format!("you asked: {question}\n") }).unwrap();
        let told: Value = serde_json::from_str(&ask_at(&path, "focus json").unwrap()).unwrap();
        let ms = told["main_thread_ms"].as_u64().expect("a number: the reply came at once");
        assert!(ms < 2000, "{told}");
        assert_eq!(told["first_responder"], "GPUIView");
        assert_eq!(ask_at(&path, "status json").unwrap(), "you asked: status json\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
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
