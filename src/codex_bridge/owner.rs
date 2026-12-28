//! A local read of the Thread that the private relay saw the adapter open. A steering target is not evidence:
//! it can come from an unsolicited notice, a search result, or the requested id before a resume has succeeded.
use super::*;

const QUERY: &str = "cursio/confirmedThread";
const WITHIN: Duration = Duration::from_secs(1);

/// Compare the whole value on this same child socket. A resume of even the same id needs a fresh agreement.
/// This does not identify a login or grant permission to start a call.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct ConfirmedThread {
    pub(crate) thread_id: String,
    pub(crate) generation: String,
    /// An empty Thread already has an id but no saved exchange for the voice service.
    #[serde(default)]
    pub(crate) history: bool,
}

pub(super) fn nonce() -> Option<String> {
    let mut bytes = [0; 16];
    crate::os_fs::random_bytes(&mut bytes)?;
    Some(format!("{:032x}", u128::from_be_bytes(bytes)))
}

fn thread_id(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| !s.is_empty() && s.len() <= 256 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')))
}

/// Compare the exact directory the two processes started on without putting a path on the socket.
/// A default home and an explicit override must agree in kind as well as name.
fn profile_of(request: &str, profile: Option<&Path>) -> Option<String> {
    let path = match profile {
        Some(dir) => dir.to_path_buf(),
        None => PathBuf::from(crate::os_paths::home_var()?).join(".codex"),
    };
    if !path.is_absolute() {
        return None;
    }
    Some(home_check(request, &crate::os_fs::canonical(path).ok()?, profile.is_some()))
}

fn home_check(request: &str, path: &Path, managed: bool) -> String {
    let mut bytes = request.as_bytes().to_vec();
    bytes.push(u8::from(managed));
    bytes.extend_from_slice(path.as_os_str().as_encoded_bytes());
    crate::sha256::hex(&bytes)
}

/// A blocking, read-only exchange on the child socket. No fallback to the adapter or to another server.
pub(crate) fn confirmed_thread(socket: &Path, profile: Option<&Path>) -> Option<ConfirmedThread> {
    exchange(socket, profile, None)
}

/// Wait off the engine thread. The result describes discovery only and never grants access.
pub(crate) fn refresh_catalog(socket: &Path, profile: Option<&Path>, expected: &ConfirmedThread, offered: Option<[bool; crate::mcp::assistant::NAMES.len()]>) -> bool {
    exchange(socket, profile, Some((expected, offered))).is_some_and(|reply| {
        reply.thread_id == expected.thread_id && reply.generation == expected.generation
    })
}

fn exchange(socket: &Path, profile: Option<&Path>, refresh: Option<(&ConfirmedThread, Option<[bool; crate::mcp::assistant::NAMES.len()]>)>) -> Option<ConfirmedThread> {
    if !crate::peer::own_socket(socket) {
        return None;
    }
    let mut stream = UnixStream::connect(socket).ok()?;
    if !crate::peer::same_user(&stream) {
        return None;
    }
    stream.set_read_timeout(Some(if refresh.is_some() { Duration::from_secs(5) } else { WITHIN })).ok()?;
    stream.set_write_timeout(Some(WITHIN)).ok()?;
    let id = nonce()?;
    let home = profile_of(&id, profile)?;
    let mut request = json!({"method": QUERY, "id": id, "home": home});
    if let Some((owner, offered)) = refresh {
        request["catalog"] = json!({"threadId":owner.thread_id, "generation":owner.generation, "offered":offered});
    }
    writeln!(stream, "{request}").ok()?;
    stream.flush().ok()?;
    let mut line = String::new();
    io::BufReader::new(stream.take(4096)).read_line(&mut line).ok()?;
    let v: Value = serde_json::from_str(&line).ok()?;
    if !line.ends_with('\n') || v["id"] != id || v.get("method").is_some() || v.get("error").is_some() {
        return None;
    }
    let generation = v["result"]["generation"].as_str()?;
    if generation.len() != 32 || !generation.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(ConfirmedThread {
        thread_id: thread_id(&v["result"]["threadId"])?.into(), generation: generation.into(),
        history: v["result"]["history"] == true,
    })
}

#[derive(Default)]
pub(super) struct Owner {
    managed: bool,
    initialize: Option<Value>,
    home: Option<PathBuf>,
    opening: Option<(Value, Option<String>)>,
    current: Option<ConfirmedThread>,
    openai: bool,
    spoken: Option<String>,
    since_reply: usize,
    page: Option<(Value, bool)>,
}

// Keep no text. A tool call, a thought or a progress update is not a reply.
fn answer_text(item: &Value) -> bool {
    item["type"] == "agentMessage" && matches!(item["phase"].as_str(), None | Some("final_answer" | "finalAnswer"))
        && item["text"].as_str().is_some_and(|text| !text.trim().is_empty())
}

fn answered(turn: &Value) -> bool {
    turn["status"] == "completed" && turn["items"].as_array().is_some_and(|items| items.iter().any(answer_text))
}

impl Owner {
    pub(super) fn local(managed: bool) -> Self {
        Self { managed, ..Self::default() }
    }

    fn forget_thread(&mut self) {
        self.current = None;
        self.opening = None;
        self.openai = false;
        self.spoken = None;
        self.since_reply = 0;
        self.page = None;
    }

    pub(super) fn adapter(&mut self, v: &Value, ephemeral: &[String]) {
        let method = v["method"].as_str();
        let id = &v["id"];
        if method.is_some() && self.opening.as_ref().is_some_and(|(request, _)| request == id) {
            self.opening = None; // A reused request number makes an answer ambiguous.
            return;
        }
        let params = &v["params"];
        match method {
            Some("initialize") => {
                *self = Self::local(self.managed);
                let client = params.pointer("/clientInfo/name").and_then(Value::as_str);
                let experimental = params.pointer("/capabilities/experimentalApi").and_then(Value::as_bool);
                if (id.is_string() || id.is_number()) && client == Some("cursio") && experimental == Some(true) {
                    self.initialize = Some(id.clone());
                }
            }
            Some("thread/start" | "thread/resume") => {
                if method == Some("thread/start") && params["ephemeral"] == true {
                    return;
                }
                self.forget_thread();
                if !(id.is_i64() || id.is_u64() || id.is_string()) || !params.is_object() {
                    return;
                }
                let requested = thread_id(&params["threadId"]);
                if method == Some("thread/resume") && requested.is_none() {
                    return;
                }
                self.opening = Some((id.clone(), requested.map(str::to_owned)));
            }
            // The adapter resumes with excludeTurns, then pages through the replies it shows. Never ask
            // the server for another page here. Only the newest page can provide evidence for voice.
            Some("thread/turns/list") if self.openai && self.current.as_ref().is_some_and(|o| {
                params["threadId"] == o.thread_id && !o.history && params["itemsView"] == "full"
            }) => {
                let asc = params["sortDirection"] == "asc";
                if (asc || params["cursor"].is_null()) && (id.is_string() || id.is_number()) {
                    self.page = Some((id.clone(), asc));
                }
            }
            Some("turn/start") => {
                let target = thread_id(&params["threadId"]);
                if !ephemeral.iter().any(|name| Some(name.as_str()) == target)
                    && self.current.as_ref().is_none_or(|owner| Some(owner.thread_id.as_str()) != target)
                {
                    self.forget_thread();
                }
            }
            Some("thread/unsubscribe") => {
                let target = thread_id(&params["threadId"]);
                if !ephemeral.iter().any(|name| Some(name.as_str()) == target)
                    && self.current.as_ref().is_none_or(|o| target.is_none_or(|id| id == o.thread_id))
                {
                    self.forget_thread();
                }
            }
            Some("thread/rollback") if self.current.as_ref().is_some_and(|o| params["threadId"] == o.thread_id) => {
                self.page = None;
                self.spoken = None;
                if let Some(owner) = self.current.as_mut() { owner.history = false }
            }
            Some("thread/fork" | "account/logout" | "account/login/start") => self.forget_thread(),
            _ => {}
        }
    }

    pub(super) fn server(&mut self, v: &Value, ephemeral: &[String]) {
        if let Some(method) = v.get("method") {
            let target = thread_id(&v["params"]["threadId"]);
            let closed = matches!(method.as_str(), Some("thread/closed" | "thread/archived"))
                && !ephemeral.iter().any(|name| Some(name.as_str()) == target)
                && self.current.as_ref().is_none_or(|o| target.is_none_or(|id| id == o.thread_id));
            // Codex only sends workspaceRoutingReady to the connection whose owner generation
            // was unchanged throughout discovery. It may arrive after the initial resume.
            let routing_ready = method == "account/updated" && v.get("id").is_none()
                && v["params"]["reason"] == "workspaceRoutingReady" && v["params"]["authMode"] == "chatgpt"
                && v["params"]["planType"].as_str().is_some_and(|plan| !plan.is_empty());
            if (method == "account/updated" && !routing_ready) || closed {
                self.forget_thread();
            } else if self.openai && let Some(owner) = self.current.as_mut()
                && target == Some(owner.thread_id.as_str())
            {
                let params = &v["params"];
                match method.as_str() {
                    Some("item/completed") if answer_text(&params["item"]) => {
                        self.spoken = params["turnId"].as_str().map(str::to_owned);
                    }
                    Some("turn/completed") => {
                        let turn = &params["turn"];
                        let spoken = self.spoken.take().is_some_and(|id| turn["id"] == id);
                        if answered(turn) || spoken && turn["status"] == "completed" {
                            self.since_reply = 0;
                            owner.history = true;
                        } else {
                            self.since_reply = self.since_reply.saturating_add(1);
                            owner.history &= self.since_reply < 6;
                        }
                    }
                    _ => {}
                }
            }
            return;
        }
        if self.page.as_ref().is_some_and(|(id, _)| id == &v["id"]) {
            if let Some((_, asc)) = self.page.take() && v.get("error").is_none()
                && let Some(owner) = self.current.as_mut() && let Some(page) = v["result"]["data"].as_array()
            {
                let recent = if asc {
                    if !v["result"]["nextCursor"].is_null() { return }
                    page.iter().rev().take(6).position(answered)
                } else {
                    page.iter().take(6).position(answered)
                };
                if !owner.history && let Some(n) = recent {
                    self.since_reply = n;
                    owner.history = true;
                }
            }
            return;
        }
        if self.initialize.as_ref() == Some(&v["id"]) {
            self.initialize = None;
            if v.get("error").is_none() && let Some(home) = v["result"]["codexHome"].as_str().map(Path::new).filter(|p| p.is_absolute()) {
                self.home = crate::os_fs::canonical(home).ok();
            }
            return;
        }
        if !self.opening.as_ref().is_some_and(|(request, _)| request == &v["id"]) {
            return;
        }
        let Some((_, requested)) = self.opening.take() else { return };
        let thread = &v["result"]["thread"];
        let Some(id) = thread_id(&thread["id"]) else { return };
        if v.get("error").is_some() || thread["ephemeral"] != false || ephemeral.iter().any(|name| name == id)
            || requested.as_deref().is_some_and(|want| want != id)
        {
            return;
        }
        self.openai = thread["modelProvider"] == "openai";
        let recent = thread["turns"].as_array().and_then(|turns| turns.iter().rev().take(6).position(answered));
        self.since_reply = recent.unwrap_or_default();
        let history = self.openai && recent.is_some();
        self.current = nonce().map(|generation| ConfirmedThread { thread_id: id.into(), generation, history });
    }
}

const CATALOG_PREFIX: &str = "cursio:catalog:";

pub(super) struct CatalogRead {
    wire: Value,
    request: String,
    generation: String,
    offered: Option<[bool; crate::mcp::assistant::NAMES.len()]>,
    reply: UnixStream,
    started: Instant,
}

/// A named, thread-scoped status read can return an error or the previous catalog after a failed refresh.
fn listed(value: &Value, offered: Option<[bool; crate::mcp::assistant::NAMES.len()]>) -> bool {
    let Some(rows) = value["result"]["data"].as_array() else { return false };
    let [row] = rows.as_slice() else { return false };
    if value.get("error").is_some() || !value["result"]["nextCursor"].is_null()
        || row["name"] != crate::mcp_setup::NAME || !row["toolsError"].is_null()
        || (!row["runtimeStatus"].is_null() && row["runtimeStatus"] != "connected") {
        return false;
    }
    let Some(tools) = row["tools"].as_object() else { return false };
    offered.is_none_or(|names| crate::mcp::assistant::NAMES.map(|name| tools.contains_key(name)) == names)
}

pub(super) fn catalog_reply(active: &Mutex<ActiveTurn>, line: &str) -> bool {
    if !line.contains(CATALOG_PREFIX) { return false }
    let Ok(value) = serde_json::from_str::<Value>(line) else { return false };
    if value.get("method").is_some() { return false }
    let mut state = active.lock().unwrap_or_else(|e| e.into_inner());
    let Some(at) = state.catalog_queries.iter().position(|read| read.wire == value["id"]) else {
        // Late replies to expired private reads must not reach the ACP adapter.
        return value["id"].as_str().and_then(|id| id.strip_prefix(CATALOG_PREFIX))
            .is_some_and(|id| id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit()));
    };
    let mut read = state.catalog_queries.swap_remove(at);
    let owner = state.owner.as_ref().and_then(|owner| owner.current.as_ref());
    let Some(owner) = owner.filter(|owner| owner.generation == read.generation) else { return true };
    let answer = json!({"id":read.request, "result":{"threadId":owner.thread_id,"generation":owner.generation,"history":owner.history}});
    drop(state);
    if listed(&value, read.offered) && read.reply.set_write_timeout(Some(WITHIN)).is_ok() {
        let _ = writeln!(read.reply, "{answer}");
    }
    true
}

/// Consume this method locally even on a shared relay. Only the private relay can ask its server for a catalog.
pub(super) fn answer(active: &Mutex<ActiveTurn>, line: &str, ended: &AtomicBool, out: &Out, socket: &UnixStream) -> Option<Value> {
    let request: Value = serde_json::from_str(line).ok()?;
    if request["method"] != QUERY {
        return None;
    }
    let Some(id) = request["id"].as_str().filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())) else {
        return Some(Value::Null);
    };
    let mut active = active.lock().unwrap_or_else(|e| e.into_inner());
    let owner = active.owner.as_ref()
        .filter(|o| o.home.as_ref().is_some_and(|home| request["home"] == home_check(id, home, o.managed)))
        .and_then(|owner| owner.current.as_ref()).filter(|_| !ended.load(Ordering::Acquire));
    let result = owner.map(|o| json!({"threadId":o.thread_id, "generation":o.generation, "history":o.history}));
    if let Some(expected) = request.get("catalog") {
        let Some(owner) = owner.filter(|o| expected["threadId"] == o.thread_id && expected["generation"] == o.generation) else {
            return Some(Value::Null);
        };
        // Never fall back to a global list. A stale request, a busy relay or a refused status read cannot mark the lease ready.
        let generation = owner.generation.clone();
        let thread = owner.thread_id.clone();
        let Ok(offered) = serde_json::from_value(expected["offered"].clone()) else { return Some(Value::Null) };
        let Ok(reply) = socket.try_clone() else { return Some(Value::Null) };
        active.catalog_queries.retain(|read| read.started.elapsed() < Duration::from_secs(5));
        if active.catalog_queries.len() >= 4 { return Some(Value::Null) }
        let Some(token) = nonce() else { return Some(Value::Null) };
        let wire = json!(format!("{CATALOG_PREFIX}{token}"));
        let read = json!({"id":wire,"method":"mcpServerStatus/list","params":{
            "threadId":thread, "serverName":crate::mcp_setup::NAME, "detail":"toolsAndAuthOnly"
        }});
        active.catalog_queries.push(CatalogRead { wire, request: id.into(), generation, offered, reply, started: Instant::now() });
        if out.send(&read.to_string()).is_err() {
            active.catalog_queries.pop();
        }
        return Some(Value::Null);
    }
    Some(json!({"id":id, "result":result}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(id: u64, name: &str) -> Value {
        json!({"method":"thread/resume","id":id,"params":{"threadId":name}})
    }

    fn result(id: u64, name: &str) -> Value {
        json!({"id":id, "result":{"thread":{"id":name,"ephemeral":false}}})
    }

    #[test]
    fn only_a_matching_answer_to_the_latest_request_can_confirm_a_thread() {
        let active = Mutex::new(ActiveTurn { owner: Some(Owner::default()), ..ActiveTurn::default() });
        let ask = |v: Value| { note_client_line(&active, &v.to_string(), None); };
        let hear = |v: Value| { note_server_line(&active, &v.to_string()); };
        let current = || active.lock().unwrap().owner.as_ref().unwrap().current.clone();
        ask(open(1, "early"));
        ask(open(2, "late"));
        hear(result(1, "early"));
        hear(json!({"method":"thread/started","params":{"thread":{"id":"late", "ephemeral":false}}}));
        assert!(current().is_none());
        hear(result(2, "wrong"));
        hear(result(2, "late"));
        assert!(current().is_none());
        ask(open(3, "late"));
        hear(result(3, "late"));
        let first = current().unwrap();
        assert_eq!(first.thread_id, "late");
        ask(json!({"method":"thread/start","id":4,"params":{"ephemeral":true}}));
        hear(json!({"id":4,"result":{"thread":{"id":"title","ephemeral":true}}}));
        ask(json!({"method":"turn/start","id":5,"params":{"threadId":"title"}}));
        ask(json!({"method":"thread/unsubscribe","id":9,"params":{"threadId":"title"}}));
        hear(json!({"method":"thread/closed","params":{"threadId":"title"}}));
        assert!(current().as_ref() == Some(&first));
        ask(open(6, "late"));
        assert!(current().is_none());
        hear(result(6, "late"));
        assert_ne!(current().unwrap().generation, first.generation);
        ask(json!({"method":"turn/start","id":7,"params":{"threadId":"another"}}));
        assert!(current().is_none());
        ask(open(8, "late"));
        hear(json!({"method":"account/updated","params":{}}));
        hear(result(8, "late"));
        assert!(current().is_none());
    }

    #[test]
    fn late_routing_notification_preserves_the_original_resume_but_cannot_restore_it() {
        let mut owner = Owner::local(false);
        let ready = json!({"method":"account/updated","params":{
            "reason":"workspaceRoutingReady","authMode":"chatgpt","planType":"pro"
        }});
        for other in [json!({"reason":"login","authMode":"chatgpt","planType":"pro"}),
                      json!({"reason":"workspaceRoutingReady","authMode":null,"planType":"pro"}),
                      json!({"reason":"workspaceRoutingReady","authMode":"chatgpt"})] {
            owner.adapter(&open(1, "here"), &[]);
            owner.server(&ready, &[]);
            owner.server(&result(1, "here"), &[]);
            let bound = owner.current.clone().unwrap();
            owner.server(&ready, &[]);
            assert_eq!(owner.current.as_ref(), Some(&bound));
            owner.server(&json!({"method":"account/updated","params":other}), &[]);
            owner.server(&ready, &[]);
            assert!(owner.current.is_none());
        }
    }

    #[test]
    fn history_needs_a_finished_reply_in_this_thread_or_its_own_latest_page() {
        let mut owner = Owner::local(false);
        let mut opened = result(1, "here");
        opened["result"]["thread"]["modelProvider"] = json!("openai");
        let text = json!({"type":"agentMessage","phase":"final_answer","text":"Hello"});
        let page = json!({"id":2,"result":{"data":[{"status":"completed","items":[text]}],"nextCursor":null}});
        let has = |o: &Owner| o.current.as_ref().unwrap().history;
        owner.adapter(&json!({"method":"thread/start","id":1,"params":{}}), &[]);
        owner.server(&opened, &[]);
        assert!(!has(&owner));
        let end = |id: &str, status: &str| json!({"method":"turn/completed","params":{"threadId":"here","turn":{"id":id,"status":status}}});
        for (thread, status, expected) in [("other","completed",false), ("here","failed",false), ("here","completed",true)] {
            owner.server(&json!({"method":"item/completed","params":{"threadId":thread,"turnId":"t","item":text}}), &[]);
            assert!(!has(&owner));
            owner.server(&end("t", status), &[]);
            assert_eq!(has(&owner), expected);
        }
        let ask = json!({"method":"thread/turns/list","id":2,"params":{"threadId":"here","itemsView":"full","sortDirection":"asc"}});
        owner.adapter(&open(1, "here"), &[]);
        owner.server(&opened, &[]);
        assert!(!has(&owner));
        owner.adapter(&ask, &[]);
        owner.adapter(&open(1, "here"), &[]);
        owner.server(&opened, &[]);
        owner.server(&page, &[]);
        assert!(!has(&owner), "late page from the previous generation");
        owner.adapter(&ask, &[]);
        owner.server(&page, &[]);
        assert!(has(&owner));
        for n in 0..6 {
            owner.server(&end(&n.to_string(), "failed"), &[]);
        }
        assert!(!has(&owner), "the six most recent turns no longer contain an answer");
    }

    #[test]
    fn catalog_tracking_does_not_replace_an_adapter_override() {
        let mut command = Command::new("adapter");
        catalog_config(&mut command, &|key| key == "CODEX_CONFIG");
        assert!(command.get_envs().next().is_none());
        catalog_config(&mut command, &|_| false);
        let setting = command.get_envs().find_map(|(name, value)| (name == "CODEX_CONFIG").then_some(value)).flatten().unwrap();
        assert_eq!(serde_json::from_str::<Value>(setting.to_str().unwrap()).unwrap(), json!({"features":{"mcp_tool_list_changed":true}}));
        command.env("CODEX_CONFIG", "{}");
        catalog_config(&mut command, &|_| false);
        assert!(command.get_envs().any(|(name, value)| name == "CODEX_CONFIG" && value == Some(std::ffi::OsStr::new("{}"))));
    }

    #[test]
    fn a_failed_or_stale_inventory_is_not_a_refreshed_assistant_catalog() {
        let mut response = json!({"result":{"data":[{"name":"cursio","tools":{"assistant_status":{}}}]}});
        // The inventory now includes independently restricted assistant tools.
        let expected = Some(crate::mcp::assistant::NAMES.map(|name| matches!(name, "assistant_hand" | "assistant_status")));
        assert!(!listed(&response, expected));
        response["result"]["data"][0]["tools"]["assistant_hand"] = json!({});
        assert!(listed(&response, expected));
        assert!(!listed(&response, Some([false; crate::mcp::assistant::NAMES.len()])));
        for status in ["starting", "disabled", "failed"] {
            response["result"]["data"][0]["runtimeStatus"] = json!(status);
            assert!(!listed(&response, expected));
        }
        response["result"]["data"][0]["runtimeStatus"] = json!("connected");
        assert!(listed(&response, expected));
        response["result"]["data"][0]["toolsError"] = json!("no connection");
        assert!(!listed(&response, expected));
        assert!(!listed(&json!({"error":{"code":-1}}), None));
    }

    #[cfg(unix)]
    #[test]
    fn the_private_socket_confirms_locally_and_refreshes_only_the_named_catalog() {
        for private in [true, false] {
            let path = steer_socket_for_child();
            let socket = path.clone();
            let (mut client, adapter) = UnixStream::pair().unwrap();
            let (mut daemon, server) = UnixStream::pair().unwrap();
            let wait = crate::testkit::slack_for(Duration::from_secs(5));
            client.set_read_timeout(Some(wait)).unwrap();
            daemon.set_read_timeout(Some(wait)).unwrap();
            let link = Link::connect_within(server.try_clone().unwrap(), server, Framing::Lines, Proxy(None), Duration::ZERO).unwrap();
            let child = std::thread::spawn(move || {
                let input = io::BufReader::new(adapter.try_clone().unwrap());
                pump_on(input, adapter, link, Some(&socket), private.then(|| Owner::local(true)))
            });
            let crossed = |from: &mut UnixStream, to: &UnixStream, v: Value| {
                writeln!(from, "{v}").unwrap();
                let mut line = String::new();
                io::BufReader::new(to).read_line(&mut line).unwrap();
                assert_eq!(serde_json::from_str::<Value>(&line).unwrap(), v);
            };
            let scratch = crate::testkit::scratch::Scratch::new("codex-relay");
            let profile = Some(scratch.create());
            crossed(&mut client, &daemon, json!({"method":"initialize","id":0,"params":{
                "clientInfo":{"name":"cursio"},"capabilities":{"experimentalApi":true}
            }}));
            crossed(&mut daemon, &client, json!({"id":0,"result":{"codexHome":profile}}));
            crossed(&mut client, &daemon, json!({"method":"thread/start","id":1,"params":{}}));
            crossed(&mut daemon, &client, result(1, "real"));
            let until = Instant::now() + wait;
            while !crate::peer::own_socket(&path) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(crate::peer::own_socket(&path));
            assert!(confirmed_thread(&path, Some(&path)).is_none());
            let found = confirmed_thread(&path, profile);
            assert_eq!(found.as_ref().map(|t| t.thread_id.as_str()), private.then_some("real"));
            let mut first = ConfirmedThread { thread_id:"real".into(), history:false, generation:"0".repeat(32) };
            assert!(!refresh_catalog(&path, profile, &first, None));
            if let Some(owner) = found {
                first = owner;
                assert!(!refresh_catalog(&path, Some(&path), &first, None));
                let (query, owner, home) = (path.clone(), first.clone(), profile.map(Path::to_owned));
                let offered = crate::mcp::assistant::NAMES.map(|name| name == "assistant_hand");
                let inventory = std::thread::spawn(move || refresh_catalog(&query, home.as_deref(), &owner, Some(offered)));
                let mut line = String::new();
                io::BufReader::new(&daemon).read_line(&mut line).unwrap();
                let call: Value = serde_json::from_str(&line).unwrap();
                assert_eq!(call["method"], "mcpServerStatus/list");
                assert_eq!(call["params"], json!({"threadId":"real","serverName":"cursio","detail":"toolsAndAuthOnly"}));
                assert!(!inventory.is_finished());
                writeln!(daemon, "{}", json!({"id":call["id"], "result":{"data":[{"name":"cursio","tools":{"assistant_hand":{}}}]}})).unwrap();
                assert!(inventory.join().unwrap());
                // The catalog reply is private. The adapter receives only the next notification.
                crossed(&mut daemon, &client, json!({"method":"test/next"}));
            }
            crossed(&mut client, &daemon, open(2, "another"));
            assert!(confirmed_thread(&path, profile).is_none());
            crossed(&mut daemon, &client, result(2, "another"));
            assert_eq!(confirmed_thread(&path, profile).is_some(), private);
            assert!(!refresh_catalog(&path, profile, &first, None));
            crossed(&mut daemon, &client, json!({"method":"account/updated","params":{}}));
            assert!(confirmed_thread(&path, profile).is_none());
            crossed(&mut client, &daemon, json!({"method":"thread/list","id":3,"params":{}}));
            drop(client);
            assert_eq!(child.join().unwrap(), 0);
            assert!(confirmed_thread(&path, profile).is_none());
        }
    }
}
