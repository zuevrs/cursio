//! Mac diagnostic call on a dedicated, ephemeral Codex thread. Never forward a
//! start from an adapter. Both the credentials and the media stay with Codex.
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, &'static str>;
const PACKAGE: &str = "/Applications/ChatGPT.app/Contents/Resources/codex-cli";
const MAX: usize = 131072;
const SECOND: Duration = Duration::from_secs(1);

struct Pipe {
    child: Child,
    input: ChildStdin,
    output: Receiver<Value>,
    media: bool,
    until: Instant,
}

impl Drop for Pipe {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn read_message(reader: &mut impl BufRead, media: bool) -> Option<Value> {
    let mut bytes = vec![];
    if media {
        let mut size = [0; 4];
        reader.read_exact(&mut size).ok()?;
        let n = u32::from_be_bytes(size) as usize;
        if !(1..=MAX).contains(&n) { return None }
        bytes.resize(n, 0);
        reader.read_exact(&mut bytes).ok()?;
    } else {
        reader.take(8 * 1024 * 1024).read_until(b'\n', &mut bytes).ok()?;
        if bytes.last() != Some(&b'\n') { return None }
    }
    serde_json::from_slice(&bytes).ok()
}

impl Pipe {
    fn open(media: bool, folder: &Path, home: &Path) -> Result<Self> {
        let path = Path::new(PACKAGE).join(if media { "codex-resources/voice/bin/codex-voice-host" }
            else { "CodexCLI.app/Contents/MacOS/codex" });
        if path.canonicalize().ok().as_ref() != Some(&path) { return Err("Missing Codex package") }
        let mut cmd = Command::new(&path);
        cmd.env_clear().env("PATH", "/usr/bin:/bin").env("HOME", home).env("TMPDIR", folder);
        if media {
            cmd.current_dir(PACKAGE);
            for name in ["GST_PLUGIN_PATH", "GST_PLUGIN_PATH_1_0", "GST_PLUGIN_SYSTEM_PATH", "GST_PLUGIN_SYSTEM_PATH_1_0"] {
                cmd.env(name, "");
            }
            cmd.env("GST_REGISTRY", "/dev/null").env("GST_REGISTRY_UPDATE", "no").env("GST_REGISTRY_FORK", "no");
        } else {
            cmd.current_dir(folder).args(["app-server","--stdio","--forced-login-method","chatgpt","-c","mcp_servers={}"]);
        }
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "Codex could not start")?;
        let input = child.stdin.take().ok_or("stdin")?;
        let mut reader = BufReader::new(child.stdout.take().ok_or("stdout")?);
        let (tx, output) = mpsc::sync_channel(64);
        let pipe = Self { child, input, output, media, until: Instant::now() + SECOND * 40 };
        std::thread::Builder::new().name("voice control".into()).spawn(move || {
            while let Some(message) = read_message(&mut reader, media) {
                if tx.send(message).is_err() { break }
            }
        }).map_err(|_| "Voice reader")?;
        Ok(pipe)
    }

    fn send(&mut self, message: Value) -> Result<()> {
        let mut bytes = serde_json::to_vec(&message).map_err(|_| "Invalid voice request")?;
        if self.media {
            if bytes.len() > MAX { return Err("Voice frame too long") }
            self.input.write_all(&(bytes.len() as u32).to_be_bytes()).map_err(|_| "Voice host closed")?;
        } else { bytes.push(b'\n') }
        self.input.write_all(&bytes).and_then(|_| self.input.flush()).map_err(|_| "Codex closed")
    }

    fn read(&self) -> Result<Value> {
        self.output.recv_timeout(self.until.saturating_duration_since(Instant::now()).min(SECOND * 12))
            .map_err(|_| if self.media { "No voice host reply" } else { "No app server reply" })
    }

    fn host(&mut self, message: Value, expected: &'static str) -> Result<Value> {
        self.send(message)?;
        let reply = self.read()?;
        if reply["type"] != expected { return Err(expected) }
        Ok(reply)
    }

    fn rpc(&mut self, id: u64, method: &'static str, params: Value) -> Result<Value> {
        self.send(json!({"id":id,"method":method,"params":params}))?;
        loop {
            let v = self.read()?;
            if v["id"] == id { return v.get("result").cloned().ok_or(method) }
            if v.get("id").is_some() || (id > 2 && v["method"] == "account/updated") { return Err("Session changed") }
        }
    }
}

fn included(v: &Value) -> bool {
    let limit = &v["rateLimits"];
    let credit = &limit["credits"];
    v["ordinaryUsageAllowed"] == true && limit["spendControlReached"] == false
        && credit["hasCredits"] == false && credit["unlimited"] == false && credit["balance"] == "0"
        && limit["primary"].is_object() && ["primary","secondary"].iter().all(|&key| {
            limit[key].is_null() || limit[key]["usedPercent"].as_u64().is_some_and(|p| p < 95)
        })
}

fn check(server: &mut Pipe, id: u64) -> Result<()> {
    if server.rpc(id,"account/read",json!({"refreshToken":false}))?["account"]["type"] != "chatgpt" {
        return Err("Sign in to Codex with ChatGPT")
    }
    if !included(&server.rpc(id+1,"account/rateLimits/read",json!({}))?) { return Err("No verified plan allowance") }
    Ok(())
}

fn session_id() -> Result<String> {
    let mut bytes = [0u8;16];
    crate::os_fs::random_bytes(&mut bytes).ok_or("Voice session id")?;
    bytes[6] = 0x40 | (bytes[6] & 15);
    bytes[8] = 0x80 | (bytes[8] & 63);
    let id = format!("{:032x}", u128::from_be_bytes(bytes));
    Ok(format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]))
}

// A rolling notification never repeats ordinaryUsageAllowed. The full check immediately
// before connect is mandatory. Missing fields keep that approval only for this short call.
fn within_snapshot(params: &Value) -> bool {
    let v = &params["rateLimits"];
    let credit = &v["credits"];
    v.is_object() && (params["ordinaryUsageAllowed"].is_null() || params["ordinaryUsageAllowed"] == true)
        && (v["spendControlReached"].is_null() || v["spendControlReached"] == false)
        && (credit.is_null() || (credit["hasCredits"] == false && credit["unlimited"] == false && credit["balance"] == "0"))
        && ["primary","secondary"].iter().all(|&key| {
            v[key].is_null() || v[key]["usedPercent"].as_u64().is_some_and(|p| p < 95)
        })
}

fn event(v: &Value, thread: &str) -> Result<()> {
    if !v["id"].is_null() { return Err("Unexpected server request") }
    if let Some(id) = v.pointer("/params/threadId").and_then(Value::as_str) && id != thread {
        return Err("Wrong voice thread")
    }
    match v["method"].as_str() {
        Some("account/updated") => Err("Account changed"),
        Some("thread/realtime/error") => Err("Realtime server error"),
        Some("thread/realtime/closed") => Err("Remote close"),
        Some("turn/started") => Err("Unexpected task"),
        Some("account/rateLimits/updated") if !within_snapshot(&v["params"]) => Err("Plan limit changed"),
        _ => Ok(()),
    }
}

fn connect(server: &mut Pipe, host: &mut Pipe, thread: &str, session: &str, sdp: &str) -> Result<()> {
    let end = Instant::now() + SECOND * 25;
    server.until = end;
    host.until = end;
    println!("Starting Codex Voice V3");
    server.send(json!({"id":8,"method":"thread/realtime/start","params":{
        "threadId":thread,"version":"v3","outputModality":"audio","realtimeSessionId":session,
        "initialItems":[{"role":"developer","text":"Wait for the question. Reply with just the answer in Russian. Do not start tasks."}],
        "includeStartupContext":false,"clientManagedHandoffs":false,"transport":{"type":"webrtc","sdp":sdp}
    }}))?;
    let (mut accepted, mut started, mut answer) = (false,false,None);
    while !accepted || !started || answer.is_none() {
        let v = server.read()?;
        if v["id"] == 8 {
            if !v["error"].is_null() {
                eprintln!("Start rejected, code {}",v["error"]["code"].as_i64().unwrap_or_default());
                return Err("Realtime start declined")
            }
            accepted = v.get("result").is_some();
            continue
        }
        event(&v, thread)?;
        let p = &v["params"];
        match v["method"].as_str() {
            Some("thread/realtime/started") => {
                if p["threadId"] != thread || p["version"] != "v3" || p["realtimeSessionId"] != session { return Err("Voice identity mismatch") }
                started = true;
            }
            Some("thread/realtime/sdp") => {
                if p["threadId"] != thread || answer.is_some() { return Err("Unexpected voice answer") }
                answer = Some(p["sdp"].as_str().filter(|s| !s.is_empty() && s.len() <= 65536).ok_or("Voice answer")?.to_owned());
            }
            _ => {}
        }
    }
    host.host(json!({"type":"applyAnswer","sdp":answer}),"transportReady")?;
    println!("WebRTC connected");
    host.host(json!({"type":"openDevices","selection":{}}),"devicesOpened")?;
    if end.saturating_duration_since(Instant::now()) < SECOND * 4 { return Err("Call time limit") }
    host.host(json!({"type":"setAudioControls","controls":{"microphoneMuted":false,"speakerSuppressed":false}}),"audioControlsApplied")?;
    println!("Listening");
    let (mut heard,mut spoke) = (false,false);
    let mut last = None;
    while Instant::now() < end {
        loop {
            match server.output.try_recv() {
                Ok(v) => event(&v,thread)?,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return Err("Voice server disconnected"),
            }
        }
        let state = host.host(json!({"type":"inspectAudio"}),"audioState")?;
        if !heard && state["state"]["microphonePeak"].as_u64().unwrap_or_default() > 80 {
            println!("Microphone signal");
            heard = true;
        }
        if state["state"]["speakerPeak"].as_u64().unwrap_or_default() > 80 {
            if !spoke { println!("Speaker signal"); }
            spoke = true;
            last = Some(Instant::now());
        }
        if last.is_some_and(|at| at.elapsed() > SECOND * 2) { break }
        std::thread::sleep(Duration::from_millis(80));
    }
    if heard && spoke { Ok(()) } else { Err("No two-way audio confirmed") }
}

fn start(folder: &Path, home: &Path, call: bool) -> Result<()> {
    let mut server = Pipe::open(false,folder,home)?;
    server.rpc(1,"initialize",json!({"clientInfo":{"name":"cursio","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true}}))?;
    server.send(json!({"method":"initialized","params":{}}))?;
    check(&mut server,2)?;
    let voices = server.rpc(4,"thread/realtime/listVoices",json!({}))?;
    let n = voices["voices"]["v3"].as_array().filter(|v| !v.is_empty()).ok_or("Missing V3 voices")?.len();
    println!("ChatGPT plan available. {n} V3 voices.");
    let mut host = Pipe::open(true,folder,home)?;
    let manifest = std::fs::read(Path::new(PACKAGE).join("codex-resources/voice/manifest.json")).map_err(|_| "Voice package")?;
    let meta: Value = serde_json::from_slice(&manifest).map_err(|_| "Voice manifest")?;
    host.host(json!({"type":"hello","protocol":1,"buildCommit":meta["buildCommit"]}),"ready")?;
    host.host(json!({"type":"initializeRuntime"}),"runtimeReady")?;
    let lock = home.join("Library/Application Support/com.openai.codex/voice.lock");
    host.host(json!({"type":"claimVoice","lockPath":{"Unix":lock.as_os_str().as_encoded_bytes()}}),"voiceClaimed")?;
    let offer = host.host(json!({"type":"startTransport"}),"offer")?;
    let sdp = offer["sdp"].as_str().filter(|s| s.contains("m=audio") && s.len() <= 65536).ok_or("Missing voice offer")?;
    println!("Local WebRTC audio offer ready");
    if !call {
        host.host(json!({"type":"close"}),"closed")?;
        return Ok(())
    }
    let thread = server.rpc(5,"thread/start",json!({
        "ephemeral":true,"isolatedDynamicTools":true,"environments":[],"dynamicTools":[],
        "baseInstructions":"This is a voice-only conversation. Answer the spoken question in Russian.",
        "cwd":folder,"sandbox":"read-only","approvalPolicy":"never","modelProvider":"openai",
        "allowProviderModelFallback":false,"developerInstructions":"Short audio check. Answer briefly in Russian. Do not start tasks, read files or use tools.",
        "config":{"web_search":"disabled","mcp_servers":{}}
    }))?;
    if thread["isolatedDynamicTools"] != true { return Err("Missing voice isolation") }
    if thread["modelProvider"] != "openai" { return Err("Wrong provider") }
    let id = thread["thread"]["id"].as_str().filter(|s| !s.is_empty()).ok_or("No voice thread")?;
    check(&mut server,6)?;
    let result = connect(&mut server,&mut host,id,&session_id()?,sdp);
    host.until = Instant::now()+SECOND;
    let _ = host.host(json!({"type":"setAudioControls","controls":{"microphoneMuted":true,"speakerSuppressed":true}}),"audioControlsApplied");
    server.until = Instant::now()+SECOND*2;
    let _ = server.send(json!({"id":9,"method":"thread/realtime/stop","params":{"threadId":id}}));
    let _ = host.host(json!({"type":"close"}),"closed");
    while Instant::now() < server.until {
        let Ok(line) = server.read() else { break };
        if (line["id"] == 9 && line.get("result").is_some()) || line["method"] == "thread/realtime/closed" {
            println!("Codex call closed");
            return result
        }
    }
    result.and(Err("Stop not confirmed"))
}

pub(super) fn run(call: bool) -> i32 {
    let Some(home) = std::env::var_os("HOME") else { return 1 };
    let Ok(tag) = session_id() else { return 1 };
    let folder = std::env::temp_dir().join(format!("cursio-voice-{tag}"));
    if crate::peer::private_folder(&folder).is_err() { return 1 }
    let result = start(&folder,Path::new(&home),call);
    let _ = std::fs::remove_dir(&folder);
    match result {
        Ok(()) => 0,
        Err(stage) => { eprintln!("Codex voice: {stage}"); 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decline_unknown_quota_or_extra_credits() {
        let mut v = json!({"ordinaryUsageAllowed":true,"rateLimits":{"spendControlReached":false,
            "credits":{"hasCredits":false,"unlimited":false,"balance":"0"},"primary":{"usedPercent":32}}});
        assert!(included(&v));
        v["rateLimits"]["secondary"] = json!({"usedPercent":100});
        assert!(!included(&v));
        v["rateLimits"]["secondary"] = Value::Null;
        v["rateLimits"]["credits"]["hasCredits"] = json!(true);
        assert!(!included(&v));
        assert!(!included(&Value::Null));
    }

    #[test]
    fn only_a_checked_call_can_keep_its_allowance_on_a_sparse_update() {
        let mut v = json!({"method":"account/rateLimits/updated","params":{"rateLimits":{
            "credits":null,"primary":{"usedPercent":33},"secondary":null
        }}});
        assert!(!included(&v["params"]));
        assert!(event(&v,"a").is_ok());
        v["params"]["rateLimits"]["secondary"] = json!({"usedPercent":95});
        assert!(event(&v,"a").is_err());
        v["params"]["rateLimits"] = json!({"credits":{"hasCredits":true}});
        assert!(event(&v,"a").is_err());
        v["params"]["rateLimits"] = json!({"spendControlReached":true});
        assert!(event(&v,"a").is_err());
    }

    #[test]
    fn do_not_keep_devices_on_after_a_thread_or_identity_change() {
        for v in [json!({"method":"account/updated"}),json!({"method":"thread/realtime/sdp","params":{"threadId":"b"}}),
            json!({"method":"turn/started"}),json!({"method":"thread/realtime/error"})] {
            assert!(event(&v,"a").is_err());
        }
    }
}
