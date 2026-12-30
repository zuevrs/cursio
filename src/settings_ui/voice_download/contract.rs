use std::io::{self, Read};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Fault {
    Input,
    Network,
    Size,
    Integrity,
    Storage,
    Busy,
    Cancelled,
    Selected,
}
impl From<io::Error> for Fault {
    fn from(_: io::Error) -> Self {
        Self::Storage
    }
}
pub(super) type Result<T> = std::result::Result<T, Fault>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Source {
    pub url: String,
    pub hashes: [String; 2],
}

fn digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Source {
    pub fn parse([url, model, config]: [&str; 3]) -> Result<Self> {
        // A public, direct file and its adjacent .json. Exclude credentials,
        // queries, fragments, ambiguous authorities and curl's URL glob syntax.
        let (host, path) = url.strip_prefix("https://").and_then(|s| s.split_once('/')).ok_or(Fault::Input)?;
        if url.len() > 4096
            || host.len() > 253
            || !host.contains('.')
            || host.split('.').any(|label| {
                label.is_empty()
                    || label.len() > 63
                    || label.starts_with('-')
                    || label.ends_with('-')
                    || !label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
            || !host.rsplit('.').next().is_some_and(|s| s.bytes().any(|b| b.is_ascii_alphabetic()))
            || !path.ends_with(".onnx")
            || path.split('/').any(|s| matches!(s, "" | "." | ".." | ".onnx"))
            || !path.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~/".contains(&b))
            || !digest(model)
            || !digest(config)
            || model.eq_ignore_ascii_case(config)
        {
            return Err(Fault::Input);
        }
        Ok(Self { url: url.into(), hashes: [model.to_ascii_lowercase(), config.to_ascii_lowercase()] })
    }

    pub(super) fn urls(&self) -> [String; 2] {
        [self.url.clone(), format!("{}.json", self.url)]
    }

    pub fn key(&self) -> String {
        self.hashes.join("-")
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Plan {
    pub source: Source,
    pub sizes: [u64; 2],
}

pub(super) trait Transport {
    fn size(&self, url: &str) -> Result<u64>;
    fn get(
        &self,
        url: &str,
        from: u64,
        size: u64,
        receive: &mut dyn FnMut(&mut dyn Read, u64) -> Result<()>,
    ) -> Result<()>;
}
