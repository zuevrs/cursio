use super::*;
use std::sync::atomic::AtomicU32;
use std::time::Instant;

/// A server that is only a record of what it was asked to do.
#[derive(Default)]
struct Fake {
    sizes: Mutex<HashMap<u32, (u16, u16)>>,
    printed: Mutex<HashMap<u32, Vec<u8>>>,
    typing: Mutex<HashMap<u32, Sender<Vec<u8>>>>,
    told: Mutex<Vec<Reply>>,
    removed: Mutex<Vec<u32>>,
}

impl Host for Fake {
    fn add_pane(&self, id: u32, cols: u16, rows: u16, _scrollback: usize) -> Option<Receiver<Vec<u8>>> {
        lock(&self.sizes).insert(id, (cols, rows));
        let (tx, rx) = mpsc::channel();
        lock(&self.typing).insert(id, tx);
        Some(rx)
    }
    fn feed(&self, id: u32, bytes: &[u8]) {
        lock(&self.printed).entry(id).or_default().extend_from_slice(bytes);
    }
    fn resize_pane(&self, id: u32, cols: u16, rows: u16) {
        lock(&self.sizes).insert(id, (cols, rows));
    }
    fn remove_pane(&self, id: u32) {
        lock(&self.sizes).remove(&id);
        lock(&self.typing).remove(&id);
        lock(&self.removed).push(id);
    }
    fn tell(&self, reply: Reply) {
        lock(&self.told).push(reply);
    }
}

impl Fake {
    fn state(&self) -> Option<State> {
        lock(&self.told).iter().rev().find_map(|reply| match reply {
            Reply::Text { pane, text } => heard(*pane, text),
            _ => None,
        })
    }

    fn printed(&self, id: u32) -> String {
        String::from_utf8_lossy(lock(&self.printed).get(&id).map(Vec::as_slice).unwrap_or_default()).into_owned()
    }

    fn type_on(&self, id: u32, bytes: &[u8]) {
        lock(&self.typing).get(&id).expect("a pane to type on").send(bytes.to_vec()).unwrap();
    }
}

/// A tmux server of this test's own: a socket name and a temporary folder that nothing else knows, so that the tmux the
/// person who runs the tests uses is never touched.
struct Private {
    tmux: PathBuf,
    dir: PathBuf,
    socket: String,
}

static SERVERS: AtomicU32 = AtomicU32::new(0);

impl Private {
    fn start() -> Option<Private> {
        let tmux = find_tmux()?;
        let n = SERVERS.fetch_add(1, Ordering::Relaxed);
        // (Short: a unix socket's path is limited.)
        let dir = PathBuf::from(format!("/tmp/ct-s{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).ok()?;
        Some(Private { tmux, dir, socket: format!("cursio-test-{}-{n}", std::process::id()) })
    }

    fn env(&self) -> Vec<(String, String)> {
        vec![("TMUX_TMPDIR".into(), self.dir.to_string_lossy().into_owned())]
    }

    fn run(&self, args: &[&str]) -> (bool, String) {
        let mut command = tmux_command(&self.tmux, Some(&self.socket), &self.env());
        let output = command.arg("-f").arg("/dev/null").args(args).stdin(Stdio::null()).output().expect("tmux runs");
        (output.status.success(), String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn ask(&self, target: &str) -> Attach {
        Attach {
            target: Some(target.into()),
            socket: Some(self.socket.clone()),
            cols: 100,
            rows: 30,
            cell_w: 8,
            cell_h: 17,
            scrollback: 1000,
        }
    }
}

impl Drop for Private {
    fn drop(&mut self) {
        self.run(&["kill-server"]);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(15) {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("gave up waiting for: {what}");
}

#[test]
fn the_state_of_a_pane_is_read_and_its_past_is_written_as_one_piece() {
    let modes = read_modes("12\t5\t3\t1\t0\t1\t0\t0\t1").expect("nine fields");
    assert_eq!(
        modes,
        Modes {
            history: 12,
            x: 5,
            y: 3,
            cursor_shown: true,
            app_cursor: false,
            mouse_standard: true,
            mouse_button: false,
            mouse_any: false,
            mouse_sgr: true
        }
    );
    assert_eq!(read_modes("12\t5"), None);
    assert_eq!(read_modes("x\t5\t3\t1\t0\t1\t0\t0\t1"), None);

    let history = vec![b"old one".to_vec(), b"old two".to_vec()];
    let screen = vec![b"top".to_vec(), b"\x1b[31mred".to_vec(), b"".to_vec()];
    let bytes = replay(&Modes { y: 1, x: 3, cursor_shown: false, mouse_button: true, mouse_sgr: true, ..Modes::default() }, &history, &screen, 3);
    let text = String::from_utf8(bytes).unwrap();
    assert_eq!(
        text,
        "old one\x1b[0m\r\nold two\x1b[0m\r\ntop\x1b[0m\r\n\x1b[31mred\x1b[0m\r\n\x1b[0m\x1b[2;4H\x1b[?25l\x1b[?1002h\x1b[?1006h"
    );
    // More lines than rows are not drawn (the screen may be told at a size other than the one it was captured at).
    let long = vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()];
    let text = String::from_utf8(replay(&Modes::default(), &[], &long, 2)).unwrap();
    assert!(text.starts_with("a\x1b[0m\r\nb\x1b[0m\x1b[1;1H"), "{text:?}");
}

#[test]
fn an_attachment_that_cannot_be_had_says_why() {
    let Some(tmux) = Private::start() else {
        eprintln!("SKIP: tmux is not installed");
        return;
    };
    // No server at all.
    let host = Arc::new(Fake::default());
    let links = Mutex::new(Links::default());
    let failed = attach_with(host.clone(), &links, &tmux.ask("work"), &tmux.env()).expect_err("there is no tmux server here");
    assert!(!failed.is_empty(), "the reason is told");
    assert_eq!(sessions_with(Some(&tmux.socket), &tmux.env()), Ok(Vec::new()), "no server is no sessions");

    // A server, and a session that is not in it.
    assert!(tmux.run(&["new-session", "-d", "-s", "work", "-x", "80", "-y", "24", "cat"]).0);
    let failed = attach_with(host.clone(), &links, &tmux.ask("nosuch"), &tmux.env()).expect_err("there is no such session");
    assert!(failed.contains("nosuch"), "{failed}");
    let rows = sessions_with(Some(&tmux.socket), &tmux.env()).expect("sessions");
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].name.as_str(), rows[0].windows, rows[0].attached), ("work", 1, 0));
}

#[test]
fn a_session_of_a_real_tmux_is_followed_typed_into_changed_and_let_go() {
    let Some(tmux) = Private::start() else {
        eprintln!("SKIP: tmux is not installed");
        return;
    };
    assert!(tmux.run(&["new-session", "-d", "-s", "work", "-x", "80", "-y", "24", "sh -c 'echo past-marker; exec cat'"]).0);
    let host = Arc::new(Fake::default());
    let links = Mutex::new(Links::default());
    let link = attach_with(host.clone(), &links, &tmux.ask("work"), &tmux.env()).expect("attached");

    // One window with one pane, laid out for the client's size.
    wait_until("the first window", || host.state().is_some_and(|s| s.windows.len() == 1 && s.windows[0].panes.len() == 1));
    let state = host.state().unwrap();
    assert_eq!((state.link, state.session.as_str()), (link, "work"));
    let pane = state.windows[0].panes[0];
    let id = tmuxcc::cursio_pane(link, pane);
    assert_eq!(lock(&host.sizes).get(&id), Some(&(100, 30)), "tmux laid the window out for the size the window gave");

    // What the pane had printed before is written to it.
    wait_until("the past of the pane", || host.printed(id).contains("past-marker"));

    // What is typed reaches the program, and what the program says comes back.
    host.type_on(id, b"hello-typed\r");
    wait_until("the typing in tmux", || tmux.run(&["capture-pane", "-p", "-t", &format!("%{pane}")]).1.contains("hello-typed"));
    wait_until("the echo", || host.printed(id).matches("hello-typed").count() >= 2);

    // A split makes a pane, and tmux's layout is what comes back.
    act(&links, link, &Op::Split { pane, side_by_side: true, cwd: None }).unwrap();
    wait_until("the second pane", || host.state().is_some_and(|s| s.windows[0].panes.len() == 2));
    let state = host.state().unwrap();
    let both = state.windows[0].layout.clone().expect("a layout");
    let panes = both.panes();
    assert_eq!(panes.len(), 2);
    assert_eq!(panes[0].2, panes[1].2, "side by side: as tall as each other");
    assert!(panes[0].1 + panes[1].1 < 100 + 1, "and together as wide as the window: {panes:?}");
    let other = state.windows[0].panes.iter().copied().find(|other| *other != pane).unwrap();
    wait_until("the new pane's past", || lock(&host.sizes).contains_key(&tmuxcc::cursio_pane(link, other)));

    // A name that is hostile is a name.
    let hostile = "a\"b $(echo pwn)#{pane_id}\\;x";
    act(&links, link, &Op::Rename { window: state.windows[0].id, name: hostile.into() }).unwrap();
    wait_until("the name", || host.state().is_some_and(|s| s.windows[0].name == hostile));

    // Another window, and one less.
    act(&links, link, &Op::NewWindow { cwd: None }).unwrap();
    wait_until("the second window", || host.state().is_some_and(|s| s.windows.len() == 2));
    let state = host.state().unwrap();
    act(&links, link, &Op::KillWindow { window: state.windows[1].id }).unwrap();
    wait_until("one window again", || host.state().is_some_and(|s| s.windows.len() == 1));

    // Let go: the session carries on where it was.
    act(&links, link, &Op::Detach).unwrap();
    wait_until("the end", || host.state().is_some_and(|s| s.ended.is_some()));
    assert!(tmux.run(&["has-session", "-t", "work"]).0, "the session is still there");
    assert!(act(&links, link, &Op::NewWindow { cwd: None }).is_err(), "an attachment that is over does nothing");
}

#[test]
fn the_state_of_a_session_is_told_as_a_text_that_only_a_session_is_heard_in() {
    let state = State { link: 3, session: "work".into(), active: Some(1), windows: Vec::new(), ended: None };
    let Reply::Text { pane, text } = told(&state) else { panic!("it is told as a text") };
    assert_eq!(heard(pane, &text), Some(state));
    assert_eq!(heard(pane - 1, &text), None, "the text of a pane is not a state");
    assert_eq!(heard(pane, "{not a state"), None);
}

#[test]
fn an_ended_link_is_removed_from_links_after_its_linger_window() {
    let host = Arc::new(Fake::default());
    let links = Mutex::new(Links::default());
    let all = lock(&links).all.clone();
    let (lines, _rx) = mpsc::channel();
    let link = Arc::new(Link {
        id: 1,
        host: host.clone(),
        all: Arc::downgrade(&all),
        keep: Duration::from_millis(20),
        lines,
        scrollback: 100,
        pid: 0,
        gone: Arc::new(AtomicBool::new(true)),
        inner: Mutex::new(Inner {
            model: Model::default(),
            pending: Pending::default(),
            panes: HashMap::new(),
            early: HashMap::new(),
            told: None,
            ended: None,
            refused: None,
            ready: None,
        }),
        errors: Mutex::new(String::new()),
    });
    lock(&all).insert(1, link.clone());
    link.closed();
    assert_eq!(states(&links).len(), 1, "told while lingering");
    wait_until("the ended link is forgotten", || states(&links).is_empty());
}
