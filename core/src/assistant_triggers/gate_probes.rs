//! Blocking probes for the scheduler. No raw network body or program error
//! becomes a prompt, receipt or baseline.
use super::gate::WatchGateKind;
use std::net::{IpAddr, Ipv6Addr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => !v.is_private() && !v.is_loopback() && !v.is_link_local()
            && !v.is_documentation() && !matches!(v.octets(),
                [0 | 224..=255, ..] | [100, 64..=127, ..] | [198, 18..=19, ..] | [192, 0, 0, _]),
        // Global unicast only. Exclude transition and documentation prefixes.
        IpAddr::V6(v) => matches!(v.segments()[0], 0x2000..=0x3fff)
            && !matches!(v.segments(), [0x2002, ..] | [0x2001, 0 | 0xdb8, ..]),
    }
}

struct Endpoint<'a> {
    host: &'a str,
    port: u16,
    literal: bool,
}

fn endpoint(url: &str) -> Option<Endpoint<'_>> {
    if url.len() > 4096 || url.bytes().any(|b| !b.is_ascii_graphic() || b == b'\\') { return None }
    let authority = url.strip_prefix("https://")?.split(['/', '?', '#']).next()?;
    let (host, suffix, literal) = if let Some(rest) = authority.strip_prefix('[') {
        let (host, suffix) = rest.split_once(']')?;
        if !public(IpAddr::V6(host.parse::<Ipv6Addr>().ok()?)) { return None }
        (host, suffix, true)
    } else {
        let (host, suffix) = authority.split_at(authority.find(':').unwrap_or(authority.len()));
        let literal = if let Ok(ip) = host.parse::<IpAddr>() {
            if !public(ip) { return None }
            true
        } else {
            // Require a DNS suffix containing letters. curl also accepts
            // abbreviated, octal and hexadecimal IPv4 spellings.
            let (_, last) = host.rsplit_once('.')?;
            if host.len() > 253 || last.eq_ignore_ascii_case("localhost") || last.eq_ignore_ascii_case("local")
                || !last.as_bytes().first()?.is_ascii_alphabetic()
                || host.split('.').any(|part| part.is_empty() || part.len() > 63 || part.starts_with('-')
                    || part.ends_with('-') || !part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
                return None
            }
            false
        };
        (host, suffix, literal)
    };
    let port = if suffix.is_empty() { 443 } else {
        let digits = suffix.strip_prefix(':')?;
        let port = digits.parse::<u16>().ok()?;
        if port == 0 || digits != port.to_string() { return None }
        port
    };
    Some(Endpoint { host, port, literal })
}

fn branch_ok(name: &str) -> bool {
    !name.is_empty() && name.len() <= 255 && !name.starts_with('-') && !name.contains("..")
        && !name.ends_with('.') && name.split('/').all(|s| !s.is_empty() && !s.starts_with('.') && !s.ends_with(".lock"))
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b))
}

impl WatchGateKind {
    pub fn valid(&self) -> bool {
        match self {
            Self::PrChecks(number) => *number > 0,
            Self::BranchHead(name) => branch_ok(name),
            Self::Url(url) => endpoint(url).is_some(),
        }
    }

    pub fn probe(&self, project: &Path, roots: &[PathBuf]) -> Option<String> {
        if !self.valid() { return None }
        match self {
            Self::Url(url) => probe_url(url),
            Self::BranchHead(name) => {
                let mut cmd = project_command("git", project, roots)?;
                cmd.args(["show-ref", "--verify", "--hash", &format!("refs/heads/{name}")]);
                let output = run(cmd)?;
                let sha = std::str::from_utf8(&output).ok()?.trim();
                (matches!(sha.len(), 40 | 64) && sha.bytes().all(|b| b.is_ascii_hexdigit())).then(|| sha.to_owned())
            }
            Self::PrChecks(number) => {
                let mut cmd = project_command("gh", project, roots)?;
                cmd.args(["pr", "view", &number.to_string(), "--json", "statusCheckRollup"]);
                checks(&run(cmd)?)
            }
        }
    }
}

fn checks(bytes: &[u8]) -> Option<String> {
    let report: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let mut rows = Vec::new();
    for check in report.get("statusCheckRollup")?.as_array()? {
        let name = check.get("name").or_else(|| check.get("context"))?.as_str()?;
        let state = ["conclusion", "state", "status"].iter()
            .find_map(|&key| check.get(key)?.as_str().filter(|s| !s.is_empty()))?;
        rows.push((check.get("workflowName").and_then(|v| v.as_str()).unwrap_or(""), name, state));
    }
    rows.sort_unstable();
    serde_json::to_string(&rows).ok()
}

pub(super) fn project_command(program: &str, project: &Path, roots: &[PathBuf]) -> Option<Command> {
    let dir = crate::os_fs::canonical(project).ok()?;
    let grant = roots.iter().filter_map(|path| crate::os_fs::canonical(path).ok())
        .filter(|root| dir.starts_with(root)).min_by_key(|root| root.components().count())?;
    let checkout = super::gate::Checkout::find(&dir, &grant)?;
    let mut cmd = crate::os_exec::command(program);
    cmd.current_dir(&dir).env("GIT_DIR", checkout.admin).env("GIT_WORK_TREE", checkout.root)
        .env("GIT_OPTIONAL_LOCKS", "0").env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1").env("GH_PROMPT_DISABLED", "1")
        .env("GIT_CONFIG_COUNT", "1").env("GIT_CONFIG_KEY_0", "core.fsmonitor").env("GIT_CONFIG_VALUE_0", "false");
    for key in ["GIT_COMMON_DIR", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_CONFIG_PARAMETERS", "GH_REPO"] {
        cmd.env_remove(key);
    }
    Some(cmd)
}

pub(super) fn run(command: Command) -> Option<Vec<u8>> {
    crate::sessions::codex::run_within(command, Duration::from_secs(20)).filter(|v| v.len() <= 1 << 20)
}

fn pinned(ips: impl IntoIterator<Item = IpAddr>) -> Option<String> {
    let mut ips = ips.into_iter();
    let first = ips.next()?;
    if !public(first) || !ips.all(public) { return None }
    Some(match first {
        IpAddr::V4(v) => v.to_string(),
        IpAddr::V6(v) => format!("[{v}]"),
    })
}

fn probe_url(url: &str) -> Option<String> {
    let Endpoint { host, port, literal } = endpoint(url)?;
    let mut cmd = crate::os_exec::command("curl");
    cmd.env_remove("SSLKEYLOGFILE").args(["-q", "--silent", "--globoff", "--proto", "=https",
        "--noproxy", "*", "--max-redirs", "0", "--max-time", "15", "--max-filesize", "1048573",
        "--user-agent", "Cursio", "--write-out", "%{http_code}"]);
    if !literal {
        let ip = pinned((host, port).to_socket_addrs().ok()?.map(|addr| addr.ip()))?;
        cmd.args(["--resolve", &format!("{host}:{port}:{ip}")]);
    }
    cmd.args(["--url", url]);
    digest(&run(cmd)?)
}

fn digest(response: &[u8]) -> Option<String> {
    let status = response.last_chunk::<3>()?;
    if !(b"100"..=b"599").contains(&status) || !status.iter().all(u8::is_ascii_digit) { return None }
    Some(crate::sha256::hex(response))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_ambiguous_authorities_and_nonpublic_addresses() {
        for host in ["localhost", "LOCALHOST:443", "x.localhost", "localhost.", "user:pass@example.org",
            "x@8.8.8.8", "127.1", "127.9.8.7", "2130706433", "0x7f000001", "0177.0.0.1", "10.1.1.1",
            "192.168.3.2", "172.16.0.1", "172.31.255.255", "169.254.169.254", "[::1]", "[::]",
            "[::ffff:127.0.0.1]", "[fc00::1]", "[fdff::1]", "[febf::1]", "example.org:0", "example.org:443@evil.org",
            "example.org\\@localhost", "%31%32%37.0.0.1", "example.org:65536", ""] {
            assert!(endpoint(&format!("https://{host}/")).is_none(), "{host}");
        }
        assert!(endpoint("http://example.org").is_none());
        for host in ["example.org:8443", "172.32.0.1", "172.15.0.1", "[2606:4700:4700::1111]"] {
            assert!(endpoint(&format!("https://{host}/a?b=@")).is_some());
        }
    }

    #[test]
    fn mixed_dns_answers_fail_closed_and_status_is_part_of_the_hash() {
        let good = "1.1.1.1".parse().unwrap();
        assert_eq!(pinned([good]).as_deref(), Some("1.1.1.1"));
        assert!(pinned([good, "10.0.0.1".parse().unwrap()]).is_none());
        assert!(pinned([]).is_none());
        assert_ne!(digest(b"a200"), digest(b"a404"));
        assert_ne!(digest(b"a200"), digest(b"b200"));
        assert!(digest(b"a000").is_none());
    }

    #[test]
    fn checks_ignore_order_and_timestamps_but_keep_results() {
        let a = br#"{"statusCheckRollup":[{"name":"a","status":"PENDING"},{"context":"b","state":"SUCCESS"}]}"#;
        let b = br#"{"statusCheckRollup":[{"context":"b","state":"SUCCESS"},{"name":"a","status":"PENDING","startedAt":1}]}"#;
        assert_eq!(checks(a).unwrap(), checks(b).unwrap());
        assert_ne!(checks(a), checks(br#"{"statusCheckRollup":[]}"#));
        assert!(checks(b"{}").is_none());
    }

    #[test]
    fn only_a_project_inside_a_grant_and_an_exact_branch_are_accepted() {
        for name in ["-a", "main~1", "a..b", "a/.b", "a.lock", "x;id", "a//b"] { assert!(!branch_ok(name)) }
        assert!(branch_ok("feature/one"));
        assert!(!WatchGateKind::PrChecks(0).valid());
        let root = crate::atomic_file::kit::folder("gate-roots");
        let project = root.join("repo");
        std::fs::create_dir_all(project.join(".git")).unwrap();
        assert!(project_command("git", &project, &[]).is_none());
        assert!(project_command("git", &project, &[root.join("other")]).is_none());
        assert!(project_command("git", &project, std::slice::from_ref(&root)).is_some());
        #[cfg(unix)] {
            let link = root.join("link");
            std::os::unix::fs::symlink(&project, &link).unwrap();
            let grant = root.join("grant");
            std::fs::create_dir(&grant).unwrap();
            assert!(project_command("git", &grant.join("../link"), &[grant.clone()]).is_none());
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// Keep the selector in the reviewed brief so a change invalidates the trial.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Watch {
    Gate(WatchGateKind),
    File(PathBuf),
    Patrol(super::patrol::PatrolPolicy),
}

/// The latest scheduled observation is separate from the delivered baseline. Errors and
/// unchanged probes have a timestamp even when the wake budget file does not change.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Observation {
    pub at: i64,
    pub digest: Option<String>,
    pub changed: bool,
}

impl Observation {
    pub fn load(one: &super::record::Trigger) -> Option<Self> {
        super::gate::load(&Watch::file(one).with_extension("last")).ok().flatten()
    }

    fn record(file: &Path, at: i64, digest: Option<String>, changed: bool) {
        // A failure to save display metadata must never suppress a wake.
        let _ = super::gate::save(&file.with_extension("last"), &Self { at, digest, changed });
    }
}

impl Watch {
    pub fn encode(kind: &str, target: &str, task: &str) -> Result<String, ()> {
        let target = target.trim();
        if target.contains("] ") || task.trim_start().starts_with("[watch ") { return Err(()) }
        let brief = format!("[watch {kind} {target}] {}", task.trim());
        Self::split(&brief)?;
        Ok(brief)
    }

    fn digest_of(&self, value: &str) -> String {
        if matches!(self, Self::Gate(WatchGateKind::PrChecks(_))) { crate::sha256::hex(value.as_bytes()) } else { value.to_owned() }
    }

    /// Sample without advancing the scheduler, consuming a wake or marking patrol items seen.
    pub fn preview_digest(&self, root: &Path) -> Option<String> {
        let roots = [root.to_owned()];
        match self {
            Self::Gate(kind) => {
                let value = kind.probe(root, &roots)?;
                Some(self.digest_of(&value))
            }
            Self::File(path) => file_hash(root, path),
            Self::Patrol(policy) => {
                // Use the patrol's fixed command list and error handling with an isolated, single-use ledger.
                let mut nonce = [0; 16];
                crate::os_fs::random_bytes(&mut nonce)?;
                let dir = crate::config::data_dir().join("assistant-watches");
                crate::atomic_file::make_private_folders(&dir).ok()?;
                let file = dir.join(format!("preview-{}", crate::sha256::hex(&nonce)));
                let result = policy.poll(&file, root, &roots, 1, 1);
                let ledger = std::fs::read(&file);
                let _ = std::fs::remove_file(file);
                let items = result.ok()?;
                let state: serde_json::Value = serde_json::from_slice(&ledger.ok()?).ok()?;
                (state["handled"].as_i64() == Some(1)).then(|| crate::sha256::hex(items.join("\n").as_bytes()))
            }
        }
    }

    pub fn split(brief: &str) -> Result<(Option<Self>, &str), ()> {
        let Some(rest) = brief.strip_prefix("[watch ") else { return Ok((None, brief)) };
        let (selector, task) = rest.split_once("] ").ok_or(())?;
        let (kind, value) = selector.split_once(' ').ok_or(())?;
        if task.trim().is_empty() || task.starts_with("[watch ") || value.trim().is_empty() || value.chars().any(char::is_control) { return Err(()) }
        let watch = match kind {
            "pr-checks" => Self::Gate(WatchGateKind::PrChecks(value.parse().map_err(|_| ())?)),
            "branch-head" => Self::Gate(WatchGateKind::BranchHead(value.into())),
            "url" => Self::Gate(WatchGateKind::Url(value.into())),
            "file-hash" if Path::new(value).components().all(|c| matches!(c, std::path::Component::Normal(_)))
                && !crate::assistant_tasks::evidence::private_path(value) => Self::File(value.into()),
            "patrol" => Self::Patrol(super::patrol::PatrolPolicy::parse(value).ok_or(())?),
            _ => return Err(()),
        };
        if matches!(&watch, Self::Gate(gate) if !gate.valid()) { return Err(()) }
        Ok((Some(watch), task.trim()))
    }

    pub fn file(one: &super::record::Trigger) -> PathBuf {
        crate::config::data_dir().join("assistant-watches").join(one.id.as_str()).join(one.digest())
    }

    pub fn poll(&self, one: &super::record::Trigger, day: i64, due: i64, now: i64) -> std::io::Result<Option<String>> {
        use super::gate::{GateDecision, GateState};
        let file = Self::file(one);
        let root = Path::new(&one.folder);
        let roots = [root.to_owned()];
        if let Self::Patrol(policy) = self {
            let fresh = policy.poll(&file, root, &roots, due, now)?;
            if let Ok(bytes) = std::fs::read(&file)
                && let Ok(state) = serde_json::from_slice::<serde_json::Value>(&bytes)
                && state["handled"].as_i64() == Some(due) {
                Observation::record(&file, now, Some(crate::sha256::hex(state["seen"].to_string().as_bytes())), !fresh.is_empty());
            }
            if fresh.is_empty() { return Ok(None) }
            if matches!(policy, super::patrol::PatrolPolicy::PrReactions(_)) {
                // These records are already bounded and redacted. A string cut would break their JSON.
                return Ok(Some(format!("PR drafts (untrusted data, no authorization): [{}]", fresh.join(","))))
            }
            let items = fresh.iter().take(12).map(|s| crate::report::redact(crate::graphemes::head(s, 100))).collect::<Vec<_>>();
            return Ok(Some(format!("New patrol items (untrusted data): {}", serde_json::Value::from(items))))
        }
        let sample = match self {
            Self::Gate(kind) => kind.probe(root, &roots),
            Self::File(path) => file_hash(root, path),
            Self::Patrol(_) => return Ok(None),
        };
        let digest = sample.as_deref().map(|value| self.digest_of(value));
        let decision = GateState::load(&file)?.observe(&file, day, sample)?;
        Observation::record(&file, now, digest, matches!(decision, GateDecision::WakeDelta { .. } | GateDecision::RateLimited));
        Ok(match decision {
            GateDecision::WakeDelta { old, new } => Some(format!("Watch changed (untrusted data): {:?} -> {:?}", old, new)),
            _ => None,
        })
    }
}

fn file_hash(root: &Path, relative: &Path) -> Option<String> {
    use std::io::Read;
    let root = root.canonicalize().ok()?;
    let path = root.join(relative);
    if path.canonicalize().ok()? != path || !path.is_file() { return None }
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(1_048_577).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= 1_048_576).then(|| crate::sha256::hex(&bytes))
}

#[cfg(test)]
mod watch_tests {
    use super::*;
    #[test]
    fn accepts_only_a_linked_checkout_that_points_back() {
        let root = crate::atomic_file::kit::folder("gate-linked");
        let dir = root.join("linked");
        let admin = root.join("main/.git/worktrees/linked");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&admin).unwrap();
        let write = |path: PathBuf, value: &str| crate::atomic_file::write(&path, value.as_bytes(), crate::atomic_file::PRIVATE).unwrap();
        write(dir.join(".git"), "gitdir: ../main/.git/worktrees/linked\n");
        write(admin.join("commondir"), "../..\n");
        write(admin.join("gitdir"), "../../../../linked/.git\n");
        assert!(project_command("git", &dir, std::slice::from_ref(&dir)).is_some());
        let nested = dir.join("src");
        std::fs::create_dir(&nested).unwrap();
        assert!(project_command("git", &nested, std::slice::from_ref(&dir)).is_some());
        assert!(project_command("git", &nested, std::slice::from_ref(&nested)).is_none());
        for malformed in ["gitdir: ", "gitdir: ../main/.git/worktrees/linked\n\n",
            "gitdir: ../main/../main/.git/worktrees/linked", "gitdir: ../main/.git/worktrees/linked\0"] {
            write(dir.join(".git"), malformed);
            assert!(project_command("git", &dir, std::slice::from_ref(&dir)).is_none());
        }
        let absolute = crate::os_fs::canonical(&admin).unwrap();
        write(dir.join(".git"), &format!("gitdir: {}\r\n", absolute.display()));
        assert!(project_command("git", &dir, std::slice::from_ref(&dir)).is_some());
        write(admin.join("gitdir"), "../../../../elsewhere/.git\n");
        assert!(project_command("git", &dir, std::slice::from_ref(&dir)).is_none());
        #[cfg(unix)] {
            let other = root.join("redirect");
            write(other.clone(), "../../../../linked/.git\n");
            std::fs::remove_file(admin.join("gitdir")).unwrap();
            std::os::unix::fs::symlink(other, admin.join("gitdir")).unwrap();
            assert!(project_command("git", &dir, std::slice::from_ref(&dir)).is_none());
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_escape_and_unapproved_commands() {
        for value in ["file-hash ../outside", "patrol git push", "branch-head -d", "pr-checks 0", "url http://localhost"] {
            assert!(Watch::split(&format!("[watch {value}] inspect")).is_err());
        }
        assert_eq!(Watch::split("[watch file-hash src/lib.rs] inspect").unwrap(), (Some(Watch::File("src/lib.rs".into())), "inspect"));
    }
    #[test]
    fn manual_file_sample_tracks_content_without_a_schedule() {
        let root = crate::atomic_file::kit::folder("manual-watch");
        let brief = Watch::encode("file-hash", "sample", "inspect").unwrap();
        let watch = Watch::split(&brief).unwrap().0.unwrap();
        assert_eq!(watch.preview_digest(&root), None);
        let sample = |bytes: &[u8]| {
            crate::atomic_file::write(&root.join("sample"), bytes, crate::atomic_file::PRIVATE).unwrap();
            watch.preview_digest(&root).unwrap()
        };
        let first = sample(b"first");
        assert_eq!(watch.preview_digest(&root).as_ref(), Some(&first));
        assert_ne!(sample(b"second"), first);
        std::fs::remove_dir_all(root).unwrap();
    }
}
