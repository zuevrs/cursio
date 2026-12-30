//! One anonymous curl process per hop. Only pinned pairs can redirect. Bound the pipe ourselves:
//! older system curl versions cannot enforce a limit for a chunked body.
use super::catalog;
use super::store::{Fault, Plan, Result, Transport};
use crate::speech::local::cancel::Cancel;
use std::io::{BufRead, BufReader, Read};
use std::process::Stdio;
use std::sync::mpsc;
use std::time::Duration;

pub(super) struct Https<'a> {
    stop: &'a Cancel,
    pinned: Option<&'a Plan>,
}

#[derive(Debug, PartialEq)]
enum Response<T> {
    File(T),
    Redirect(String),
}

// The JSON sidecar commonly uses a relative resolve-cache URL. Rebuild
// that path from the pinned asset. Never join arbitrary relative paths.
fn target(origin: &str, location: &str) -> Result<String> {
    let bad = Fault::Network;
    // The speech downloader handles HTTPS, repository hosts, relative paths
    // and the URL length bound. Restrict its result to these delivery routes.
    let url = crate::speech::local::fetch::followed(location, origin).ok_or(bad)?;
    if !url.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~:/?&=+%!,;@$'()*".contains(&b)) {
        return Err(bad);
    }
    let path = origin.strip_prefix("https://huggingface.co/").ok_or(bad)?;
    let (repo, file) = path.split_once("/resolve/").ok_or(bad)?;
    let (revision, name) = file.split_once('/').ok_or(bad)?;
    let bare = url.split('?').next().ok_or(bad)?;
    let (host, asset) = bare.strip_prefix("https://").and_then(|s| s.split_once('/')).ok_or(bad)?;
    if host == "huggingface.co" {
        // The repository can encode its file name as one path element.
        // Compare with the pinned name. Never decode arbitrary path segments.
        let cache = format!("api/resolve-cache/models/{repo}/{revision}/");
        let key = asset.strip_prefix(&cache).ok_or(bad)?;
        if key == name || key == name.replace('/', "%2F") || key == name.replace('/', "%2f") {
            return Ok(url);
        }
        return Err(bad);
    }
    let trusted = match host {
        "cas-bridge.xethub.hf.co" | "us.aws.cdn.hf.co" => asset.starts_with("xet-bridge-us/"),
        "cdn-lfs.huggingface.co" | "cdn-lfs.hf.co" | "cdn-lfs-us-1.hf.co" | "cdn-lfs-eu-1.hf.co" => true,
        _ => false,
    };
    if !trusted || asset.split('/').any(|p| matches!(p, "" | "." | ".."))
        || !asset.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-._~".contains(&b))
    {
        return Err(bad);
    }
    Ok(url)
}

fn follow<T>(
    origin: &str,
    pinned: bool,
    mut hop: impl FnMut(&str) -> Result<Response<T>>,
) -> Result<T> {
    let mut url = origin.to_owned();
    for _ in 0..=3 {
        match hop(&url)? {
            Response::File(value) => return Ok(value),
            Response::Redirect(location) if pinned => url = target(origin, &location)?,
            Response::Redirect(_) => return Err(Fault::Network),
        }
    }
    Err(Fault::Network)
}

fn headers(input: &mut impl BufRead, from: u64) -> Result<Response<(u64, u64)>> {
    let mut head = input.take(16 * 1024);
    let mut line = Vec::new();
    let mut status = None;
    let mut length = None;
    let mut range = None;
    let mut location = None;
    loop {
        line.clear();
        if head.read_until(b'\n', &mut line).map_err(|_| Fault::Network)? == 0 {
            return Err(Fault::Network);
        }
        if line == b"\r\n" {
            break;
        }
        let text = std::str::from_utf8(&line).map_err(|_| Fault::Network)?
            .strip_suffix("\r\n").ok_or(Fault::Network)?;
        if text.bytes().any(|b| b.is_ascii_control() && b != b'\t') {
            return Err(Fault::Network);
        }
        if status.is_none() {
            let mut fields = text.split_ascii_whitespace();
            if !matches!(fields.next(), Some("HTTP/1.0" | "HTTP/1.1" | "HTTP/2" | "HTTP/3")) {
                return Err(Fault::Network);
            }
            let code = fields.next().filter(|s| s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit()))
                .ok_or(Fault::Network)?
                .parse::<u16>()
                .map_err(|_| Fault::Network)?;
            if !matches!(code, 200 | 301 | 302 | 303 | 307 | 308) && !(from > 0 && code == 206) {
                return Err(Fault::Network);
            }
            status = Some(code);
            continue;
        }
        let (key, value) = text.split_once(':').ok_or(Fault::Network)?;
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err(Fault::Network);
        }
        let value = value.trim_matches([' ', '\t']);
        match key.to_ascii_lowercase().as_str() {
            "content-length" if length.is_none() && value.bytes().all(|b| b.is_ascii_digit()) => length = Some(value.parse::<u64>().map_err(|_| Fault::Size)?),
            "content-range" if range.is_none() => range = Some(value.to_owned()),
            "location" if location.is_none() => location = Some(value.to_owned()),
            "location" => return Err(Fault::Network),
            "transfer-encoding" | "content-length" | "content-range" => return Err(Fault::Size),
            "content-encoding" if !value.eq_ignore_ascii_case("identity") => return Err(Fault::Network),
            _ => {}
        }
    }
    if matches!(status, Some(301 | 302 | 303 | 307 | 308)) {
        if range.is_some() {
            return Err(Fault::Network);
        }
        return location.map(Response::Redirect).ok_or(Fault::Network);
    }
    if location.is_some() {
        return Err(Fault::Network);
    }
    let bytes = length.ok_or(Fault::Size)?;
    match status {
        Some(200) if range.is_none() => Ok(Response::File((0, bytes))),
        Some(206) if bytes > 0 => {
            let total = from.checked_add(bytes).ok_or(Fault::Size)?;
            let span = range.as_deref().and_then(|line| line.split_once(' '));
            if !matches!(span, Some((unit, value)) if unit.eq_ignore_ascii_case("bytes") && value == format!("{from}-{}/{total}", total - 1)) {
                return Err(Fault::Size);
            }
            Ok(Response::File((from, total)))
        }
        _ => Err(Fault::Network),
    }
}

impl<'a> Https<'a> {
    pub fn new(stop: &'a Cancel, pinned: Option<&'a Plan>) -> Result<Self> {
        if let Some(plan) = pinned
            && !catalog::VOICES.iter().any(|voice| voice.plan() == *plan)
        {
            return Err(Fault::Input);
        }
        Ok(Self { stop, pinned })
    }

    /// Reuse the anonymous, cancellable single-hop transport. Only the
    /// compiled release URLs may redirect to GitHub's release asset host.
    pub(super) fn engine(&self, pin: &crate::speech::providers::packs::runtime::Archive, path: &std::path::Path) -> Option<()> {
        let read = |body: &mut dyn Read, start, size| {
            if start != 0 || size != pin.size { return Err(Fault::Size) }
            crate::atomic_file::write_quick_in_parts(path, crate::atomic_file::PRIVATE, |file| {
                if std::io::copy(&mut body.take(size + 1), file)? != size {
                    return Err(std::io::ErrorKind::InvalidData.into());
                }
                Ok(())
            })?;
            Ok(())
        };
        match self.hop(pin.url, false, 0, read).ok()? {
            Response::File(()) => Some(()),
            Response::Redirect(url) if pin.url.starts_with("https://github.com/")
                && url.starts_with("https://release-assets.githubusercontent.com/github-production-release-asset/") => {
                matches!(self.hop(&url, false, 0, read), Ok(Response::File(()))).then_some(())
            }
            _ => None,
        }
    }

    fn request<T>(
        &self,
        url: &str,
        size: u64,
        head: bool,
        from: u64,
        read: impl FnOnce(&mut dyn Read, u64, u64) -> Result<T>,
    ) -> Result<T> {
        if let Some(plan) = self.pinned {
            let [model, config] = plan.source.urls();
            if head || !((url == model && size == plan.sizes[0]) || (url == config && size == plan.sizes[1])) {
                return Err(Fault::Input);
            }
        }
        let mut read = Some(read);
        follow(url, self.pinned.is_some(), |next| {
            self.hop(next, head, from, |body, start, total| {
                read.take().ok_or(Fault::Network)?(body, start, total)
            })
        })
    }

    fn hop<T>(
        &self,
        url: &str,
        head: bool,
        from: u64,
        read: impl FnOnce(&mut dyn Read, u64, u64) -> Result<T>,
    ) -> Result<Response<T>> {
        if self.stop.is_cancelled() {
            return Err(Fault::Cancelled);
        }
        if url.bytes().any(|b| !b.is_ascii_graphic() || matches!(b, b'"' | b'\\')) {
            return Err(Fault::Network);
        }
        #[cfg(target_os = "macos")]
        let mut command = crate::os_exec::download_https();
        #[cfg(windows)]
        let mut command = {
            let mut command = crate::os_exec::command(crate::speech::providers::packs::runtime::system_tool("curl.exe"));
            command.args(["-q", "--silent", "--globoff", "--proto", "=https", "--max-redirs", "0",
                "--connect-timeout", "15", "--speed-limit", "1024", "--speed-time", "30",
                "--user-agent", "Cursio", "--suppress-connect-headers"]).env_clear()
                .env("SystemRoot", std::env::var("SystemRoot").unwrap_or_default());
            command
        };
        if head {
            command.args(["--head", "--max-time", "45"]);
        } else {
            command.args(["--include", "--max-time", "1800"]);
        }
        if from > 0 {
            command.arg("--range").arg(format!("{from}-"));
        }
        // Signed locations must not appear in argv, diagnostics or logs.
        // Both URL grammars exclude quotes, backslashes and control bytes.
        use std::io::Write as _;
        let mut child = command
            .args(["--config", "-"])
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| Fault::Network)?;
        let input = format!("url = \"{url}\"\n");
        if !child.stdin.take().is_some_and(|mut pipe| pipe.write_all(input.as_bytes()).is_ok()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Fault::Network);
        }
        let pipe = child.stdout.take().ok_or(Fault::Network)?;
        let (send, receive) = mpsc::channel();
        // A blocked DNS lookup or read must be cancellable, too. The monitor
        // owns and reaps curl even when parsing fails before the body begins.
        let status = std::thread::scope(|scope| {
            let monitor = scope.spawn(move || {
                loop {
                    match receive.recv_timeout(Duration::from_millis(100)) {
                        Ok(true) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) if !self.stop.is_cancelled() => continue,
                        _ => {
                            let _ = child.kill();
                            break;
                        }
                    }
                }
                child.wait().is_ok_and(|s| s.success())
            });
            let mut reader = BufReader::new(pipe);
            let result = headers(&mut reader, from).and_then(|response| match response {
                Response::Redirect(location) => Ok(Response::Redirect(location)),
                Response::File((start, total)) => read(&mut reader, start, total).map(Response::File),
            });
            drop(reader);
            let _ = send.send(matches!(result, Ok(Response::File(_))));
            drop(send);
            // The monitor deliberately stops a redirect before its body.
            if monitor.join().unwrap_or(false) || matches!(result, Ok(Response::Redirect(_))) {
                result
            } else {
                result.and(Err(Fault::Network))
            }
        });
        if self.stop.is_cancelled() { Err(Fault::Cancelled) } else { status }
    }
}

impl Transport for Https<'_> {
    fn size(&self, url: &str) -> Result<u64> {
        self.request(url, 0, true, 0, |_, _, size| Ok(size))
    }
    fn get(
        &self,
        url: &str,
        from: u64,
        size: u64,
        receive: &mut dyn FnMut(&mut dyn Read, u64) -> Result<()>,
    ) -> Result<()> {
        self.request(url, size, false, from, |body, start, total| {
            if total != size {
                return Err(Fault::Size);
            }
            receive(body, start)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_matching_range_can_be_appended() {
        let parse = |s: &str| headers(&mut s.as_bytes(), 5);
        assert_eq!(parse("HTTP/2 206\r\nContent-Range: bytes 5-9/10\r\nContent-Length: 5\r\n\r\n"), Ok(Response::File((5, 10))));
        assert_eq!(parse("HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n"), Ok(Response::File((0, 10))));
        for head in [
            "HTTP/2 302\r\nContent-Length: 6\r\n\r\n",
            "HTTP/2 206\r\nContent-Range: bytes 4-9/10\r\nContent-Length: 6\r\n\r\n",
            "HTTP/2 200\r\nContent-Length: 3\r\nContent-Length: 4\r\n\r\n",
            "HTTP/2 200\r\nTransfer-Encoding: chunked\r\n\r\n",
        ] {
            assert!(parse(head).is_err());
        }
    }

    #[test]
    fn only_a_pinned_pair_can_follow_and_only_within_the_hop_budget() {
        let plan = catalog::VOICES[0].plan();
        let stop = Cancel::new();
        assert!(Https::new(&stop, Some(&plan)).is_ok());
        assert!(Https::new(&stop, None).unwrap().pinned.is_none());
        let road = Https::new(&stop, Some(&plan)).unwrap();
        let [model, config] = plan.source.urls();
        assert_eq!(road.size(&model), Err(Fault::Input));
        for (url, size) in [(&config, plan.sizes[0]), (&model, plan.sizes[1]), (&format!("{model}.bak"), plan.sizes[0])] {
            assert_eq!(road.get(url, 0, size, &mut |_, _| unreachable!()), Err(Fault::Input));
        }
        let mut changed = plan.clone();
        changed.source.hashes.swap(0, 1);
        assert!(Https::new(&stop, Some(&changed)).is_err());
        changed = plan.clone();
        changed.source.url.push_str(".onnx");
        assert!(Https::new(&stop, Some(&changed)).is_err());
        changed = plan.clone();
        changed.sizes[1] += 1;
        assert!(Https::new(&stop, Some(&changed)).is_err());
        for pinned in [false, true] {
            let mut calls = 0;
            let result: Result<()> = follow(&plan.source.url, pinned, |_| {
                calls += 1;
                Ok(Response::Redirect("https://cdn-lfs.hf.co/repeated".into()))
            });
            assert_eq!(result, Err(Fault::Network));
            assert_eq!(calls, if pinned { 4 } else { 1 });
        }
    }

    #[test]
    fn only_the_pinned_asset_may_use_an_encoded_cache_key() {
        let origin = "https://huggingface.co/owner/repo/resolve/commit/path/to/model.onnx.json";
        let cache = "/api/resolve-cache/models/owner/repo/commit/path%2Fto%2Fmodel.onnx.json";
        assert!(target(origin, cache).is_ok());
        for other in ["other", "%2e%2e", "%252F", "to%00"] {
            assert!(target(origin, &cache.replace("to%2F", &format!("{other}%2F"))).is_err());
        }
        let object = "https://us.aws.cdn.hf.co/xet-bridge-us/files/data?expires=60";
        assert!(target(origin, object).is_ok());
        for other in ["us.aws.cdn.hf.co.example.org", "us.aws.cdn.hf.co:9443", "unlisted.hf.co"] {
            assert!(target(origin, &object.replace("us.aws.cdn.hf.co", other)).is_err());
        }
    }

    #[test]
    fn signed_range_and_relative_config_redirects_are_checked_before_reading() {
        let [model, config] = catalog::VOICES[0].plan().source.urls();
        let signed = "https://cas-bridge.xethub.hf.co/xet-bridge-us/abcd/123?Policy=foo%2Bbar&Signature=a-b_~";
        let mut replies = [
            format!("HTTP/2 302\r\nLocation: {signed}\r\nSet-Cookie: discard=1\r\n\r\nunused"),
            "HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: bytes 8-11/12\r\n\r\ntail".into(),
        ].into_iter();
        let mut seen = Vec::new();
        let tail = follow(&model, true, |url| {
            seen.push(url.to_owned());
            let response = replies.next().unwrap();
            let mut bytes = response.as_bytes();
            match headers(&mut bytes, 8)? {
                Response::Redirect(next) => Ok(Response::Redirect(next)),
                Response::File((8, 12)) => Ok(Response::File(bytes.to_vec())),
                _ => Err(Fault::Size),
            }
        }).unwrap();
        assert_eq!(seen, [model.as_str(), signed]);
        assert_eq!(tail, b"tail");
        let path = config.strip_prefix("https://huggingface.co/").unwrap().replace("/resolve/", "/");
        let cache = format!("/api/resolve-cache/models/{path}?etag=%22abcd%22");
        assert_eq!(target(&config, &cache).unwrap(), format!("https://huggingface.co{cache}"));
        assert!(target(&model, &cache).is_err());
        for link in [
            "https://huggingface.co/other", "https://cdn-lfs.hf.co.evil.example/a",
            "https://user@cdn-lfs.hf.co/a", "https://cdn-lfs.hf.co:443/a", "//cdn-lfs.hf.co/a",
            "http://cdn-lfs.hf.co/a", "https://127.0.0.1/a", "https://cdn-lfs.hf.co/%2e%2e/a",
            "https://cdn-lfs.hf.co/a#fragment", "https://cdn-lfs.hf.co/a?x=\nheader",
            "https://cdn-lfs.hf.co/a?x=\"quoted\"", "https://cdn-lfs.hf.co/a?x=\\",
        ] {
            assert!(target(&model, link).is_err());
        }
        for bad in [
            "HTTP/2 302\r\nLocation: a\r\nLocation: b\r\n\r\n",
            "HTTP/2 307\r\nLocation: a\r\nContent-Range: bytes 1-2/3\r\n\r\n",
            "HTTP/2 200\r\nContent-Length: 42\r\nLocation: b\r\n\r\n",
            "HTTP/2 302\r\nLocation: a\r\n injected\r\n\r\n",
        ] {
            assert!(headers(&mut bad.as_bytes(), 0).is_err());
        }
    }
}
