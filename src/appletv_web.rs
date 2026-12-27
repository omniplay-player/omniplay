//! Requests to the Apple TV web service, shared by playback and catalog (APPLETV-CATALOG).
//!
//! - `page_params`: the common query parameters of the catalog API, from the JSON in a page of the
//!   service (REQ-ATV-010).
//! - `send`: 1 request, no redirect followed. `agent` makes the HTTP client for it.
//! - The tokens come from `appletv_auth::Headers`; `without_tokens` leaves the general headers.
//!
//! No token, cookie or URL query goes to an error text.
use anyhow::{anyhow, bail, Result};
use serde_json::Value;
use std::io::Read;
use std::time::Duration;
use url::Url;

use crate::appletv_login::Cookies;
use crate::seek_index::{http_error, read_error};

pub(crate) const WEB: &str = "https://tv.apple.com";
/// Common query parameters of the catalog API, from the JSON in a page of the service.
pub(crate) const PARAMS: [&str; 7] = ["caller", "locale", "pfm", "sf", "utscf", "utsk", "v"];
pub(crate) const MAX_BODY: u64 = 10 << 20;
pub(crate) const MAX_REDIRECTS: usize = 3;

/// An error text for the user.
#[derive(Debug)]
pub(crate) struct Shown(String);

impl std::fmt::Display for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Shown {}

pub(crate) fn shown(text: impl Into<String>) -> anyhow::Error {
    Shown(text.into()).into()
}

/// (region, kind, name, id) of the path of a title page.
pub(crate) fn title_path(url: &Url) -> Option<(&str, &str, &str, &str)> {
    let parts: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
    let [region, kind, name, id] = parts[..] else { return None };
    let tail = id.strip_prefix("umc.cmc.")?;
    let ok = region.len() == 2 && region.bytes().all(|b| b.is_ascii_alphabetic()) && !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_alphanumeric());
    ok.then_some((region, kind, name, id))
}

/// The values of `PARAMS` from the JSON in the scripts of `html`. The place of the JSON is not
/// known, so they are found by name: the object that has all of them, else for each name the
/// only value it has in the page. An error names what is missing, never a value.
pub(crate) fn page_params(html: &str) -> Result<Vec<(&'static str, String)>> {
    let docs = script_json(html, 1);
    let mut objects = Vec::new();
    docs.iter().for_each(|d| collect_objects(d, &mut objects));
    if let Some(o) = objects.iter().find(|o| PARAMS.iter().all(|n| scalar(o.get(*n)).is_some())) {
        return Ok(PARAMS.iter().filter_map(|n| Some((*n, scalar(o.get(*n))?))).collect());
    }
    let mut out = Vec::new();
    let mut missing = Vec::new();
    for n in PARAMS {
        let mut values: Vec<String> = objects.iter().filter_map(|o| scalar(o.get(n))).collect();
        values.sort();
        values.dedup();
        match values.len() {
            1 => out.push((n, values.remove(0))),
            _ => missing.push(n),
        }
    }
    if !missing.is_empty() {
        return Err(shown(format!("服務的網頁沒有需要的參數（{}），已停止播放。", missing.join("、"))));
    }
    Ok(out)
}

/// The JSON values of each `<script>` of `html` (a JSON script, or `name = {...}`). Only the
/// first `max` brackets outside of a value are tried per script.
pub(crate) fn script_json(html: &str, max: usize) -> Vec<Value> {
    let mut out = Vec::new();
    for s in html.split("<script").skip(1) {
        let Some((_, body)) = s.split_once('>') else { continue };
        let mut rest = body.split("</script").next().unwrap_or("");
        for _ in 0..max {
            let Some(at) = rest.find(['{', '[']) else { break };
            rest = &rest[at..];
            let mut values = serde_json::Deserializer::from_str(rest).into_iter::<Value>();
            let value = values.next();
            let end = values.byte_offset();
            match value {
                Some(Ok(v)) => {
                    out.push(v);
                    rest = &rest[end..];
                }
                // Program text: the next bracket.
                _ => rest = &rest[1..],
            }
        }
    }
    out
}

pub(crate) fn collect_objects<'a>(v: &'a Value, out: &mut Vec<&'a serde_json::Map<String, Value>>) {
    match v {
        Value::Object(o) => {
            out.push(o);
            o.values().for_each(|v| collect_objects(v, out));
        }
        Value::Array(a) => a.iter().for_each(|v| collect_objects(v, out)),
        _ => {}
    }
}

/// A text that is not empty, or a number.
pub(crate) fn scalar(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

pub(crate) type HeaderList = Vec<(&'static str, String)>;
/// The `Set-Cookie` lines of answers, each with the address of its answer. Only in memory.
pub(crate) type SetCookies = Vec<(Url, Vec<String>)>;

/// `h` without the 2 tokens: the general headers of the browser.
pub(crate) fn without_tokens(h: HeaderList) -> HeaderList {
    h.into_iter().filter(|(k, _)| !matches!(*k, "authorization" | "media-user-token" | "x-apple-music-user-token")).collect()
}

pub(crate) struct Answer {
    pub(crate) status: u16,
    pub(crate) location: Option<String>,
    pub(crate) set_cookie: Vec<String>,
    pub(crate) body: Vec<u8>,
}

/// 1 request. Every HTTP status is an `Answer`. An error has no URL and no header.
pub(crate) fn send(agent: &ureq::Agent, url: &Url, headers: &HeaderList, body: Option<&[u8]>) -> Result<Answer> {
    let mut r = agent.request(if body.is_some() { "POST" } else { "GET" }, url.as_str());
    for (k, v) in headers {
        r = r.set(k, v);
    }
    let sent = match body {
        Some(b) => r.send_bytes(b),
        None => r.call(),
    };
    let resp = match sent {
        Ok(x) | Err(ureq::Error::Status(_, x)) => x,
        Err(e) => return Err(http_error(e)),
    };
    let (status, location) = (resp.status(), resp.header("location").map(str::to_string));
    let set_cookie = resp.all("set-cookie").into_iter().map(str::to_string).collect();
    let mut b = Vec::new();
    resp.into_reader().take(MAX_BODY + 1).read_to_end(&mut b).map_err(|e| anyhow!("{}", read_error(&e)))?;
    if b.len() as u64 > MAX_BODY {
        bail!("answer larger than {MAX_BODY} bytes");
    }
    Ok(Answer { status, location, set_cookie, body: b })
}

/// The body of an HTTP 200; `what` names the request in the error.
pub(crate) fn ok_body(a: Answer, what: &str) -> Result<Vec<u8>> {
    if a.status != 200 {
        bail!("{what}: HTTP {}", a.status);
    }
    Ok(a.body)
}

/// No redirect is followed: ureq would send the tokens and cookies on to the new host.
pub(crate) fn agent(timeout: Duration) -> ureq::AgentBuilder {
    ureq::AgentBuilder::new().timeout(timeout).redirects(0)
}

pub(crate) fn cookie_header(c: &Cookies, names: &[&str]) -> String {
    names.iter().filter_map(|n| Some(format!("{n}={}", c.get(n)?))).collect::<Vec<_>>().join("; ")
}

pub(crate) fn service_host(u: &Url) -> bool {
    u.scheme() == "https" && u.host_str().is_some_and(|h| h.ends_with(".apple.com"))
}
