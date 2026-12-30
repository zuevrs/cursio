//! Adapter and steering requests cannot open or feed a call. A private
//! owner connection can accept an explicit invitation from the application.
//! Only the existing listener receives tools and approvals. An isolated
//! conversation uses a separate temporary Thread without project access.
#[cfg(any(target_os = "macos", windows, test))]
pub(super) mod media;

use serde_json::{json, Value};

/// The realtime requests that begin or feed a call. A call spends the person's plan or credits, and it is these that are shut: ending a call (`thread/realtime/stop`), reading the voices that the
/// server's own build knows (`thread/realtime/listVoices`, which is answered from the build and asks nothing of any account) and reading the history of a Thread (`thread/realtime/list`) are not.
const SPENDING: [&str; 4] = ["thread/realtime/start", "thread/realtime/appendAudio", "thread/realtime/appendText", "thread/realtime/appendSpeech"];

/// What the sender of a refused request is told.
const WHY: &str = "Start a Codex Live voice call from the call controls in Cursio";

/// A line on its way to Codex that asks for a call: `Some` where the relay will not carry it, with the answer for the sender (none for a notification, which has no one to answer to).
pub(super) fn shut(line: &str) -> Option<Option<String>> {
    // Forwarded JSON can escape a slash or a letter in the method name.
    // Skip decoding only if neither spelling can name a voice request.
    if !line.contains("thread/realtime/") && !line.contains('\\') {
        return None;
    }
    let value = serde_json::from_str::<Value>(line).ok()?;
    let method = value.get("method")?.as_str()?;
    SPENDING.contains(&method).then(|| value.get("id").map(|id| json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": WHY}}).to_string()))
}

#[cfg(test)]
mod tests;

// An invitation exists only between the explicit press and the second owner
// read. Neither the adapter nor a steering line can supply a realtime RPC.
#[cfg(any(target_os = "macos", windows))]
pub(super) mod lane {
    use super::super::*;
    use std::net::Shutdown;
    #[cfg(unix)]
    use std::os::unix::net::UnixListener as Listener;
    #[cfg(windows)]
    use crate::os_socket::Listener;

    fn address(owner: &ConfirmedThread) -> PathBuf {
        let digest = crate::sha256::hex(owner.generation.as_bytes());
        #[cfg(unix)]
        // SAFETY: geteuid takes no arguments and cannot fail.
        let uid = unsafe { libc::geteuid() };
        #[cfg(windows)]
        let uid = 0;
        steer_socket_in(&std::env::temp_dir(), uid, &format!("live-{}", &digest[..32]))
    }

    pub struct Invitation {
        pub(super) owner: ConfirmedThread,
        listener: Listener,
        path: PathBuf,
    }

    impl Invitation {
        pub fn new(owner: &ConfirmedThread) -> Option<Self> {
            let path = address(owner);
            let listener = crate::peer::bind_private(&path).ok()?;
            listener.set_nonblocking(true).ok()?;
            Some(Self { owner: owner.clone(), listener, path })
        }

        pub fn matches(&self, owner: &ConfirmedThread) -> bool {
            self.owner.generation == owner.generation && self.owner.thread_id == owner.thread_id
        }

        pub(in crate::codex_bridge) fn accept(&self, stop: &AtomicBool) -> Option<(UnixStream, String)> {
            let until = Instant::now() + STEER_LINE_WITHIN * 2;
            while Instant::now() < until && !stop.load(Ordering::Acquire) {
                match self.listener.accept() {
                    Ok((socket, _)) => {
                        if !crate::peer::same_user(&socket) { continue }
                        socket.set_nonblocking(false).ok()?;
                        socket.set_read_timeout(Some(STEER_LINE_WITHIN)).ok()?;
                        let mut hello = String::new();
                        io::BufReader::new((&socket).take(1024)).read_line(&mut hello).ok()?;
                        if hello.trim_end() != self.owner.generation { continue }
                        socket.set_read_timeout(None).ok()?;
                        return Some((socket, self.owner.thread_id.clone()))
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(10)),
                    _ => return None,
                }
            }
            None
        }
    }

    impl Drop for Invitation {
        fn drop(&mut self) { let _ = std::fs::remove_file(&self.path); }
    }

    // Only the owning application may receive the private lane. A process
    // merely able to query the steering socket is not a voice client.
    fn application(socket: &UnixStream, _path: &Path) -> Option<()> {
        if !crate::peer::same_user(socket) { return None }
        #[cfg(target_os = "macos")]
        let file = {
            let pid = crate::peer::pid(socket)?;
            let mut path = [0u8; 4096];
            // SAFETY: proc_pidpath is bounded by the supplied writable buffer.
            let n = unsafe { libc::proc_pidpath(pid as i32, path.as_mut_ptr().cast(), path.len() as u32) };
            if n <= 0 { return None }
            PathBuf::from(std::ffi::OsStr::from_bytes(&path[..n as usize]))
        };
        #[cfg(windows)]
        let file = crate::os_query::program_of(crate::os_socket::loopback::key_file_pid(_path)?)?.file;
        (file.canonicalize().ok()? == std::env::current_exe().ok()?.canonicalize().ok()?).then_some(())
    }

    pub(in crate::codex_bridge) struct Lane {
        token: String,
        thread: String,
        session: Option<String>,
        started: bool,
        socket: UnixStream,
        events: mpsc::SyncSender<String>,
    }

    impl Lane {
        pub(in crate::codex_bridge) fn revoke(&self) {
            let _ = self.socket.shutdown(Shutdown::Both);
        }
    }

    impl Drop for Lane {
        fn drop(&mut self) { let _ = self.socket.shutdown(Shutdown::Both); }
    }

    #[derive(serde::Deserialize)]
    #[serde(tag = "method", deny_unknown_fields)]
    enum VoiceRequest {
        #[serde(rename = "account/read")]
        Account { id: i64, params: Value },
        #[serde(rename = "account/rateLimits/read")]
        Limits { id: i64, params: Value },
        #[serde(rename = "account/voiceSettings/read")]
        Settings { id: i64, params: Value },
        #[serde(rename = "thread/realtime/listVoices")]
        Voices { id: i64, params: Value },
        #[serde(rename = "thread/realtime/start")]
        Start { id: i64, params: Value },
        #[serde(rename = "thread/realtime/stop")]
        Stop { id: i64, params: Value },
    }

    impl VoiceRequest {
        fn request(self, lane: &mut Lane) -> Option<Value> {
            let (id, method, params) = match self {
                Self::Account { id, params } if params == json!({"refreshToken":false}) => (id,"account/read",params),
                Self::Limits { id, params } if params == json!({}) => (id,"account/rateLimits/read",params),
                Self::Settings { id, params } if params == json!({}) => (id,"account/voiceSettings/read",params),
                Self::Voices { id, params } if params == json!({}) => (id,"thread/realtime/listVoices",params),
                Self::Start { id: 8, params } if lane.session.is_none() && params["threadId"] == lane.thread => {
                    let sdp = params["transport"]["sdp"].as_str().filter(|s| s.contains("m=audio") && s.len() <= 65536)?;
                    let session = params["realtimeSessionId"].as_str().filter(|s| !s.is_empty() && s.len() <= 128)?;
                    let start = subscription::owner_start(&lane.thread, session, sdp);
                    if params != start { return None }
                    lane.session = Some(session.into());
                    (8, "thread/realtime/start", start)
                }
                Self::Stop { id: 9, params } if lane.session.is_some() && params == json!({"threadId":lane.thread}) =>
                    (9,"thread/realtime/stop",params),
                _ => return None,
            };
            Some(json!({"id":format!("{}{id}",lane.token),"method":method,"params":params}))
        }
    }

    pub(in crate::codex_bridge) fn offer(active: &Arc<Mutex<ActiveTurn>>, ended: &Arc<AtomicBool>,
        out: &Out, query: &str, answer: &Value) -> Option<()> {
        let result = answer.get("result")?;
        let owner = ConfirmedThread {
            thread_id: result["threadId"].as_str()?.into(),
            generation: result["generation"].as_str()?.into(),
            history: result["history"].as_bool()?,
        };
        let path = address(&owner);
        if !crate::peer::own_socket(&path) { return None }
        let mut socket = crate::os_socket::connect_quickly(&path).ok()?;
        application(&socket, &path)?;
        socket.set_write_timeout(Some(STEER_LINE_WITHIN)).ok()?;
        let token = format!("cursio:voice:{}:", owner::nonce()?);
        let (events, rx) = mpsc::sync_channel::<String>(64);
        let mut writer = socket.try_clone().ok()?;
        let lane = Lane { token: token.clone(), thread: owner.thread_id.clone(), session: None, started: false,
            socket: socket.try_clone().ok()?, events };
        let (active, ended, out, query) = (active.clone(), ended.clone(), out.clone(), query.to_owned());
        std::thread::spawn(move || {
            let mut stopping = false;
            let run = || -> Option<()> {
                // Acknowledge the invitation immediately. No command can
                // reach the server until the retiring lane has released it.
                writeln!(socket, "{}", owner.generation).ok()?;
                // Keep stop and closed on the retiring connection. Never hold
                // the adapter or steering reader while the old reply drains.
                let until = Instant::now() + Duration::from_secs(3);
                loop {
                    {
                        let mut state = active.lock().ok()?;
                        if state.voice.is_none() {
                            state.voice = Some(lane);
                            break
                        }
                    }
                    if Instant::now() >= until { return None }
                    std::thread::sleep(Duration::from_millis(10));
                }
                std::thread::spawn(move || {
                    for event in rx {
                        if writeln!(writer, "{event}").is_err() { break }
                    }
                    let _ = writer.shutdown(Shutdown::Both);
                });
                let mut reader = io::BufReader::new(&socket);
                loop {
                    let mut line = String::new();
                    (&mut reader).take(131072).read_line(&mut line).ok()?;
                    if !line.ends_with('\n') { return None }
                    let command: VoiceRequest = serde_json::from_str(&line).ok()?;
                    let check = owner::answer(&active, &query, &ended, &out, &socket)?;
                    if check["result"]["generation"] != owner.generation { return None }
                    let mut state = active.lock().ok()?;
                    let lane = state.voice.as_mut().filter(|lane| lane.token == token)?;
                    let request = command.request(lane)?;
                    stopping = request["method"] == "thread/realtime/stop";
                    drop(state);
                    out.send(&request.to_string()).ok()?;
                    if stopping {
                        // Retain this receiver through the stop reply and closed.
                        let _ = socket.set_read_timeout(Some(STEER_LINE_WITHIN));
                        let _ = reader.take(1).read_line(&mut String::new());
                        return Some(())
                    }
                }
            };
            let _ = run();
            if let Ok(state) = active.lock()
                && state.voice.as_ref().is_some_and(|lane| lane.token == token) {
                let started = state.voice.as_ref().is_some_and(|lane| lane.session.is_some());
                drop(state);
                if started && !stopping {
                    let _ = out.send(&json!({"id":format!("{token}drop"),"method":"thread/realtime/stop",
                        "params":{"threadId":owner.thread_id}}).to_string());
                }
                if let Ok(mut state) = active.lock()
                    && state.voice.as_ref().is_some_and(|lane| lane.token == token) {
                    state.voice = None;
                }
            }
        });
        Some(())
    }

    pub(in crate::codex_bridge) fn route(active: &Mutex<ActiveTurn>, line: &str) -> bool {
        if !line.contains("cursio:voice:") && !line.contains("thread/realtime/") && !line.contains("account/")
            && !line.contains("thread/closed") && !line.contains("thread/archived") { return false }
        let Ok(mut frame) = serde_json::from_str::<Value>(line) else { return false };
        let request = frame["id"].as_str().filter(|_| frame.get("method").is_none())
            .filter(|s| s.starts_with("cursio:voice:"));
        let Ok(mut state) = active.lock() else { return request.is_some() };
        let Some(lane) = &mut state.voice else { return request.is_some() };
        let private = request.is_some();
        if let Some(id) = request {
            let Some(number) = id.strip_prefix(&lane.token).and_then(|s| s.parse::<i64>().ok()) else { return true };
            frame["id"] = json!(number);
        } else {
            if frame.get("id").is_some() { return false }
            let p = &frame["params"];
            match frame["method"].as_str() {
                Some("thread/closed" | "thread/archived") if p["threadId"] == lane.thread => {
                    lane.revoke();
                    return false
                }
                Some("account/updated" | "account/rateLimits/updated") => {}
                Some(method) if method.starts_with("thread/realtime/") && p["threadId"] == lane.thread => {
                    let Some(session) = &lane.session else { return false };
                    if !subscription::belongs(&frame, session) { return false }
                    if method == "thread/realtime/started" && p["realtimeSessionId"] == session.as_str() {
                        lane.started = true;
                    }
                    if !lane.started && !matches!(method, "thread/realtime/started" | "thread/realtime/sdp" | "thread/realtime/error") {
                        return false
                    }
                }
                _ => return false,
            }
        }
        if lane.events.try_send(frame.to_string()).is_err() { let _ = lane.socket.shutdown(Shutdown::Both); }
        private
    }

    #[cfg(test)]
    #[test]
    fn only_a_confirmed_private_owner_can_start_and_old_replies_stay_private() {
        let home = crate::os_fs::canonical(std::env::temp_dir()).unwrap();
        let active = Arc::new(Mutex::new(ActiveTurn { owner:Some(owner::Owner::local(false)), ..Default::default() }));
        for (request, response) in [
            (json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"cursio"},"capabilities":{"experimentalApi":true}}}),
             json!({"id":1,"result":{"codexHome":home}})),
            (json!({"id":2,"method":"thread/resume","params":{"threadId":"t"}}),
             json!({"id":2,"result":{"thread":{"id":"t","ephemeral":false,"modelProvider":"openai"}}})),
        ] {
            note_client_line(&active, &request.to_string(), None);
            note_server_line(&active, &response.to_string());
        }
        let (mut fake, writer) = UnixStream::pair().unwrap();
        fake.set_read_timeout(Some(STEER_LINE_WITHIN)).unwrap();
        let out = Out { writer:Arc::new(Mutex::new(Some(Box::new(writer)))), framing:Framing::Lines };
        let ended = Arc::new(AtomicBool::new(false));
        let id = owner::nonce().unwrap();
        let mut bytes = id.as_bytes().to_vec();
        bytes.push(0);
        bytes.extend_from_slice(home.as_os_str().as_encoded_bytes());
        let query = json!({"method":"cursio/confirmedThread","id":id,"home":crate::sha256::hex(&bytes)}).to_string();
        let answer = owner::answer(&active, &query, &ended, &out, &fake).unwrap();
        let owner = ConfirmedThread { thread_id:"t".into(), history:false,
            generation:answer["result"]["generation"].as_str().unwrap().into() };
        assert!(offer(&active,&ended,&out,&query,&answer).is_none());
        let mut old = Value::Null;
        for generation in ["a","b"] {
            let invite = Invitation::new(&owner).unwrap();
            offer(&active,&ended,&out,&query,&answer).unwrap();
            let (mut client, thread) = invite.accept(&ended).unwrap();
            drop(invite);
            client.set_read_timeout(Some(STEER_LINE_WITHIN)).unwrap();
            let params = subscription::owner_start(&thread,generation,"m=audio");
            let start = json!({"id":8,"method":"thread/realtime/start","params":params}).to_string();
            assert!(super::shut(&start).unwrap().is_some());
            writeln!(client, "{start}").unwrap();
            let mut line = String::new();
            io::BufReader::new(&mut fake).read_line(&mut line).unwrap();
            let sent: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(sent["params"],params);
            if !old.is_null() {
                assert!(route(&active,&old.to_string()));
                route(&active,&json!({"method":"thread/realtime/closed","params":{"threadId":"t"}}).to_string());
            }
            old = json!({"id":sent["id"],"result":{"session":generation}});
            assert!(route(&active,&old.to_string()));
            line.clear();
            io::BufReader::new(&client).read_line(&mut line).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&line).unwrap(), json!({"id":8,"result":{"session":generation}}));
            assert!(!route(&active,&json!({"method":"item/commandExecution/requestApproval","id":8}).to_string()));
            let stop = json!({"id":9,"method":"thread/realtime/stop","params":{"threadId":"t"}});
            writeln!(client, "{stop}").unwrap();
            line.clear();
            io::BufReader::new(&mut fake).read_line(&mut line).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["method"], "thread/realtime/stop");
            drop(client);
        }
    }
}
