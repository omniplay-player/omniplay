//! Poster download, decode, disk cache and memory cache (B2).
//!
//! `Posters::get` never blocks: the first call queues the image and returns `Loading`.
//! Four worker threads take the newest request first (LIFO), read the disk cache or
//! download the image, check that it is a JPEG, PNG or WebP, decode it to RGBA8 and keep it
//! in the memory cache. The UI can call `get` on every frame.
//!
//! - Cache key: video id + width + height, not the URL (image URLs can change, B0 2.4).
//! - Disk cache: `$XDG_CACHE_HOME/omniplay/posters/<id>_<w>x<h>.<jpg|png|webp>`. Only image
//!   bytes are stored (REQ-BRW-071). Files expire 7 days after the last use (each hit
//!   sets the mtime). Over the limit (200 MiB), the least recently used files are deleted.
//! - Memory cache: decoded size (w * h * 4), limit 64 MiB. Over the limit, the entries
//!   with the oldest `get` are dropped. An `Arc<Decoded>` that a caller still holds
//!   after its entry was dropped is not counted in `mem bytes`.
//! - Logs never contain a query string (REQ-BRW-070). `NFVIEW_POSTER_DEBUG=1` prints the
//!   cache totals on each change.
use crate::catalog::inject_check;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

pub const DISK_LIMIT: u64 = 200 << 20;
pub const MEM_LIMIT: u64 = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub video_id: u64,
    pub width: u32,
    pub height: u32,
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}_{}x{}", self.video_id, self.width, self.height)
    }
}

/// A decoded image: RGBA8, `rgba.len() == width * height * 4`.
pub struct Decoded {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone)]
pub enum State {
    Loading,
    Ready(Arc<Decoded>),
    Failed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub mem_bytes: u64,
    pub mem_items: usize,
    pub disk_bytes: u64,
    pub disk_files: usize,
}

pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

pub struct Config {
    pub cache_dir: PathBuf,
    pub disk_limit: u64,
    pub mem_limit: u64,
    /// Disk files older than this (since the last use) are downloaded again.
    pub ttl: Duration,
    pub workers: usize,
    /// Pending requests. Over the limit, the oldest request is dropped.
    pub queue_limit: usize,
    pub max_bytes: u64,
    /// Largest decoded width or height.
    pub max_dim: u32,
    pub retry_delay: Duration,
    /// No new request for a failed key during this time.
    pub fail_backoff: Duration,
    pub read_timeout: Duration,
    /// Tests: also accept `http://`.
    pub allow_http: bool,
    /// test-poster: a source without a scheme is a local file.
    pub allow_files: bool,
    /// Print `[poster] mem bytes=...` on each change of the totals.
    pub debug: bool,
    pub log: Log,
}

/// `<cache home>/omniplay/posters` (`crate::platform`: Linux `$XDG_CACHE_HOME`, else
/// `~/.cache`; Windows `%LOCALAPPDATA%`).
/// The old `nfview/posters` directory is not moved, read or deleted.
pub fn default_cache_dir() -> PathBuf {
    cache_dir_from(crate::platform::cache_home())
}

fn cache_dir_from(cache_home: PathBuf) -> PathBuf {
    cache_home.join("omniplay/posters")
}

impl Default for Config {
    fn default() -> Self {
        Config {
            cache_dir: default_cache_dir(),
            disk_limit: DISK_LIMIT,
            mem_limit: MEM_LIMIT,
            ttl: Duration::from_secs(7 * 24 * 3600),
            workers: 4,
            queue_limit: 256,
            max_bytes: 8 << 20,
            max_dim: 4096,
            retry_delay: Duration::from_secs(1),
            fail_backoff: Duration::from_secs(60),
            read_timeout: crate::msl::HTTP_READ_TIMEOUT,
            allow_http: false,
            allow_files: false,
            debug: std::env::var("NFVIEW_POSTER_DEBUG").is_ok_and(|v| v == "1"),
            log: Arc::new(|s| eprintln!("{s}")),
        }
    }
}

enum Entry {
    Queued(String),
    Loading,
    /// Image and the tick of its last `get`.
    Ready(Arc<Decoded>, u64),
    Failed(Instant),
}

struct DiskFile {
    size: u64,
    /// Last use (download or hit).
    used: SystemTime,
}

struct Inner {
    entries: HashMap<Key, Entry>,
    /// Newest request at the back.
    queue: VecDeque<Key>,
    tick: u64,
    mem_bytes: u64,
    /// File name -> size and last use. Only `<key>.<jpg|png|webp>` files.
    disk: HashMap<String, DiskFile>,
    disk_bytes: u64,
    disk_ok: bool,
    stop: bool,
}

struct Shared {
    cfg: Config,
    agent: ureq::Agent,
    inner: Mutex<Inner>,
    work: Condvar,
}

pub struct Posters {
    shared: Arc<Shared>,
}

impl Posters {
    pub fn new(cfg: Config) -> Posters {
        let mut inner = Inner {
            entries: HashMap::new(),
            queue: VecDeque::new(),
            tick: 0,
            mem_bytes: 0,
            disk: HashMap::new(),
            disk_bytes: 0,
            disk_ok: true,
            stop: false,
        };
        match scan(&cfg.cache_dir) {
            Ok(files) => {
                inner.disk_bytes = files.values().map(|f| f.size).sum();
                inner.disk = files;
            }
            Err(e) => {
                (cfg.log)(&format!("[poster] cache dir {}: {e}, disk cache off", cfg.cache_dir.display()));
                inner.disk_ok = false;
            }
        }
        // Own agent (not msl::http_agent): https_only also rejects a redirect to http://.
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(crate::msl::HTTP_CONNECT_TIMEOUT)
            .timeout_read(cfg.read_timeout)
            .timeout_write(cfg.read_timeout)
            .https_only(!cfg.allow_http)
            .build();
        let shared = Arc::new(Shared { cfg, agent, inner: Mutex::new(inner), work: Condvar::new() });
        {
            let mut g = shared.lock();
            let mut unlink = Vec::new();
            shared.trim_disk(&mut g, None, &mut unlink);
            shared.release(g, unlink, None);
        }
        for i in 0..shared.cfg.workers.max(1) {
            let s = shared.clone();
            std::thread::Builder::new().name(format!("poster-{i}")).spawn(move || s.worker()).expect("spawn poster worker");
        }
        Posters { shared }
    }

    /// The image for `key`. Queues a download on the first call (or 60 s after a failure).
    /// `url` is used only when the image is not in the cache.
    pub fn get(&self, key: Key, url: &str) -> State {
        let s = &self.shared;
        let mut g = s.lock();
        g.tick += 1;
        let tick = g.tick;
        match g.entries.get_mut(&key) {
            Some(Entry::Ready(img, used)) => {
                *used = tick;
                return State::Ready(img.clone());
            }
            Some(Entry::Loading) => return State::Loading,
            Some(Entry::Queued(u)) => {
                if u != url {
                    *u = url.to_string();
                }
                // Move to the back: the newest request goes first.
                if let Some(i) = g.queue.iter().position(|k| *k == key) {
                    g.queue.remove(i);
                }
                g.queue.push_back(key);
                return State::Loading;
            }
            Some(Entry::Failed(at)) if at.elapsed() < s.cfg.fail_backoff => return State::Failed,
            Some(Entry::Failed(_)) | None => {}
        }
        g.entries.insert(key, Entry::Queued(url.to_string()));
        g.queue.push_back(key);
        while g.queue.len() > s.cfg.queue_limit.max(1) {
            // Drop the oldest request. The key goes back to "not requested".
            if let Some(old) = g.queue.pop_front() {
                g.entries.remove(&old);
            }
        }
        s.work.notify_one();
        State::Loading
    }

    pub fn stats(&self) -> Stats {
        stats(&self.shared.lock())
    }
}

impl Drop for Posters {
    fn drop(&mut self) {
        self.shared.lock().stop = true;
        self.shared.work.notify_all();
    }
}

fn stats(g: &Inner) -> Stats {
    Stats {
        mem_bytes: g.mem_bytes,
        mem_items: g.entries.values().filter(|e| matches!(e, Entry::Ready(..))).count(),
        disk_bytes: g.disk_bytes,
        disk_files: g.disk.len(),
    }
}

/// The key of a cache file name `<id>_<w>x<h>.<jpg|png|webp>`.
fn key_of(name: &str) -> Option<Key> {
    let (stem, ext) = name.rsplit_once('.')?;
    let (id, wh) = stem.split_once('_')?;
    let (w, h) = wh.split_once('x')?;
    if !EXTS.contains(&ext) {
        return None;
    }
    Some(Key { video_id: id.parse().ok()?, width: w.parse().ok()?, height: h.parse().ok()? })
}

fn is_cache_name(name: &str) -> bool {
    key_of(name).is_some()
}

fn scan(dir: &Path) -> std::io::Result<HashMap<String, DiskFile>> {
    fs::create_dir_all(dir)?;
    let mut files = HashMap::new();
    for e in fs::read_dir(dir)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with(".tmp-") {
            // Left over from a write that did not finish.
            let _ = fs::remove_file(e.path());
            continue;
        }
        let Ok(md) = e.metadata() else { continue };
        if md.is_file() && is_cache_name(&name) {
            files.insert(name, DiskFile { size: md.len(), used: md.modified().unwrap_or(SystemTime::UNIX_EPOCH) });
        }
    }
    Ok(files)
}

/// Cache file extensions, one per image format.
const EXTS: [&str; 3] = ["jpg", "png", "webp"];

/// File extension from the signature: JPEG `FF D8 FF`, PNG `89 50 4E 47 0D 0A 1A 0A`,
/// WebP `RIFF` <size> `WEBP`.
fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if b.len() >= 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

fn decode(b: &[u8], max_dim: u32) -> Result<Decoded, String> {
    let fmt = match sniff(b) {
        Some("jpg") => image::ImageFormat::Jpeg,
        Some("png") => image::ImageFormat::Png,
        Some(_) => image::ImageFormat::WebP,
        None => return Err("not a JPEG, PNG or WebP".into()),
    };
    let mut r = image::ImageReader::with_format(Cursor::new(b), fmt);
    let mut limits = image::Limits::default();
    // Checked from the header, before the pixel buffer is allocated.
    limits.max_image_width = Some(max_dim);
    limits.max_image_height = Some(max_dim);
    r.limits(limits);
    let img = r.decode().map_err(|e| format!("decode: {e}"))?.into_rgba8();
    Ok(Decoded { width: img.width(), height: img.height(), rgba: img.into_raw() })
}

fn mem_size(d: &Decoded) -> u64 {
    d.width as u64 * d.height as u64 * 4
}

enum Fail {
    /// Network error or HTTP 5xx: retry once.
    Retry(String),
    Final(String),
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn log(&self, s: &str) {
        (self.cfg.log)(s);
    }

    /// Release the lock, then delete the files in `unlink` and print `msg` and the totals.
    /// No file I/O and no log output while the lock is held.
    fn release(&self, g: MutexGuard<'_, Inner>, unlink: Vec<String>, msg: Option<String>) {
        let totals = self.cfg.debug.then(|| {
            let s = stats(&g);
            format!("[poster] mem bytes={} items={} disk bytes={} files={}", s.mem_bytes, s.mem_items, s.disk_bytes, s.disk_files)
        });
        drop(g);
        if let Some(m) = msg {
            self.log(&m);
        }
        for name in unlink {
            if let Err(e) = fs::remove_file(self.cfg.cache_dir.join(&name))
                && e.kind() != std::io::ErrorKind::NotFound
            {
                self.log(&format!("[poster] remove {name}: {e}"));
            }
        }
        if let Some(t) = totals {
            self.log(&t);
        }
    }

    fn worker(&self) {
        loop {
            let (key, url) = {
                let mut g = self.lock();
                loop {
                    if g.stop {
                        return;
                    }
                    if let Some(key) = g.queue.pop_back() {
                        match g.entries.insert(key, Entry::Loading) {
                            Some(Entry::Queued(url)) => break (key, url),
                            // Not reachable: only queued keys are in the queue.
                            Some(other) => {
                                g.entries.insert(key, other);
                            }
                            None => {
                                g.entries.remove(&key);
                            }
                        }
                        continue;
                    }
                    g = self.work.wait(g).unwrap_or_else(|e| e.into_inner());
                }
            };
            let r = self.load(key, &url);
            let mut g = self.lock();
            // Failed keys whose backoff is over go back to "not requested".
            let backoff = self.cfg.fail_backoff;
            g.entries.retain(|_, e| !matches!(e, Entry::Failed(at) if at.elapsed() >= backoff));
            match r {
                Ok(img) => {
                    g.tick += 1;
                    let tick = g.tick;
                    g.mem_bytes += mem_size(&img);
                    g.entries.insert(key, Entry::Ready(Arc::new(img), tick));
                    self.trim_mem(&mut g, key);
                    self.release(g, Vec::new(), None);
                }
                Err(e) => {
                    g.entries.insert(key, Entry::Failed(Instant::now()));
                    drop(g);
                    self.log(&format!("[poster] failed key={key} url={} {e}", display_url(&url)));
                }
            }
        }
    }

    /// Drop the least recently used images until the total is at most the limit.
    /// `keep` (the image just decoded) stays even when it alone is over the limit.
    fn trim_mem(&self, g: &mut Inner, keep: Key) {
        while g.mem_bytes > self.cfg.mem_limit {
            let oldest = g
                .entries
                .iter()
                .filter_map(|(k, e)| match e {
                    Entry::Ready(_, used) if *k != keep => Some((*used, *k)),
                    _ => None,
                })
                .min_by_key(|(used, _)| *used);
            let Some((_, k)) = oldest else { break };
            if let Some(Entry::Ready(img, _)) = g.entries.remove(&k) {
                g.mem_bytes -= mem_size(&img);
            }
        }
    }

    /// Drop the least recently used files from the index until the total is at most the
    /// limit. Files of a key that a worker is loading are skipped: that worker can write
    /// the same name before the file is deleted.
    fn trim_disk(&self, g: &mut Inner, keep: Option<&str>, unlink: &mut Vec<String>) {
        while g.disk_bytes > self.cfg.disk_limit {
            let oldest = g
                .disk
                .iter()
                .filter(|(n, _)| Some(n.as_str()) != keep)
                .filter(|(n, _)| !key_of(n).is_some_and(|k| matches!(g.entries.get(&k), Some(Entry::Loading))))
                .min_by_key(|(_, f)| f.used)
                .map(|(n, _)| n.clone());
            let Some(name) = oldest else { break };
            forget(g, &name, unlink);
        }
    }

    fn load(&self, key: Key, url: &str) -> Result<Decoded, String> {
        if let Some((name, bytes)) = self.disk_read(key) {
            match decode(&bytes, self.cfg.max_dim) {
                Ok(d) => {
                    self.log(&format!("[poster] disk hit key={key}"));
                    return Ok(d);
                }
                Err(e) => {
                    let mut g = self.lock();
                    let mut unlink = Vec::new();
                    forget(&mut g, &name, &mut unlink);
                    self.release(g, unlink, Some(format!("[poster] disk file {name}: {e}, removed")));
                }
            }
        }
        let t0 = Instant::now();
        let bytes = self.fetch(url)?;
        let ext = sniff(&bytes).ok_or("response is not a JPEG, PNG or WebP")?;
        let d = decode(&bytes, self.cfg.max_dim)?;
        self.log(&format!("[poster] fetch key={key} bytes={} ms={}", bytes.len(), t0.elapsed().as_millis()));
        self.disk_write(key, ext, &bytes);
        Ok(d)
    }

    /// A fresh cache file for `key`. Sets its mtime (last use).
    fn disk_read(&self, key: Key) -> Option<(String, Vec<u8>)> {
        let name = {
            let g = self.lock();
            let name = EXTS.iter().map(|e| format!("{key}.{e}")).find(|n| g.disk.contains_key(n))?;
            let used = g.disk[&name].used;
            if SystemTime::now().duration_since(used).unwrap_or_default() >= self.cfg.ttl {
                return None;
            }
            name
        };
        let path = self.cfg.cache_dir.join(&name);
        let r = (|| {
            let mut f = fs::File::options().read(true).write(true).open(&path)?;
            let mut b = Vec::new();
            (&mut f).take(self.cfg.max_bytes + 1).read_to_end(&mut b)?;
            let now = SystemTime::now();
            f.set_modified(now)?;
            Ok::<_, std::io::Error>((b, now))
        })();
        let mut g = self.lock();
        match r {
            Ok((b, now)) => {
                if let Some(f) = g.disk.get_mut(&name) {
                    f.used = now;
                }
                Some((name, b))
            }
            Err(e) => {
                let mut unlink = Vec::new();
                forget(&mut g, &name, &mut unlink);
                self.release(g, unlink, Some(format!("[poster] read {name}: {e}")));
                None
            }
        }
    }

    /// Write to a temporary file, then rename. Only called with JPEG, PNG or WebP bytes.
    fn disk_write(&self, key: Key, ext: &str, bytes: &[u8]) {
        if !self.lock().disk_ok {
            return;
        }
        let name = format!("{key}.{ext}");
        let tmp = self.cfg.cache_dir.join(format!(".tmp-{name}-{:?}", std::thread::current().id()));
        let dst = self.cfg.cache_dir.join(&name);
        if let Err(e) = fs::write(&tmp, bytes).and_then(|()| fs::rename(&tmp, &dst)) {
            let _ = fs::remove_file(&tmp);
            self.log(&format!("[poster] write {name}: {e}"));
            return;
        }
        let mut g = self.lock();
        if let Some(old) = g.disk.insert(name.clone(), DiskFile { size: bytes.len() as u64, used: SystemTime::now() }) {
            g.disk_bytes -= old.size;
        }
        g.disk_bytes += bytes.len() as u64;
        // The same key with another extension is now stale.
        let mut unlink = Vec::new();
        for e in EXTS.iter().filter(|e| **e != ext) {
            forget(&mut g, &format!("{key}.{e}"), &mut unlink);
        }
        self.trim_disk(&mut g, Some(&name), &mut unlink);
        self.release(g, unlink, None);
    }

    /// Download with one retry after `retry_delay`.
    fn fetch(&self, url: &str) -> Result<Vec<u8>, String> {
        let mut retried = false;
        loop {
            match self.fetch_once(url) {
                Ok(b) => return Ok(b),
                Err(Fail::Retry(e)) if !retried => {
                    self.log(&format!("[poster] {} {e}, retry in {} ms", display_url(url), self.cfg.retry_delay.as_millis()));
                    retried = true;
                    std::thread::sleep(self.cfg.retry_delay);
                }
                Err(Fail::Retry(e) | Fail::Final(e)) => return Err(e),
            }
        }
    }

    fn fetch_once(&self, url: &str) -> Result<Vec<u8>, Fail> {
        let max = self.cfg.max_bytes;
        let too_big = || Fail::Final(format!("image over {max} bytes"));
        let is_http = url.starts_with("https://") || (self.cfg.allow_http && url.starts_with("http://"));
        if !is_http {
            if !self.cfg.allow_files || url.contains("://") {
                return Err(Fail::Final("only https:// URLs".into()));
            }
            let mut b = Vec::new();
            fs::File::open(url)
                .and_then(|f| f.take(max + 1).read_to_end(&mut b))
                .map_err(|e| Fail::Final(format!("read file: {e}")))?;
            return if b.len() as u64 > max { Err(too_big()) } else { Ok(b) };
        }
        inject_check().map_err(Fail::Retry)?;
        // No cookies: the agent has no cookie store and none are set (B0 2.4).
        let resp = match self.agent.get(url).set("User-Agent", crate::msl::UA).call() {
            Ok(r) => r,
            // ureq error texts contain the URL with its query string: do not print them.
            // Retry only server errors; 4xx will not change.
            Err(ureq::Error::Status(code, _)) if code >= 500 => return Err(Fail::Retry(format!("HTTP {code}"))),
            Err(ureq::Error::Status(code, _)) => return Err(Fail::Final(format!("HTTP {code}"))),
            Err(ureq::Error::Transport(t)) if t.kind() == ureq::ErrorKind::InsecureRequestHttpsOnly => {
                return Err(Fail::Final("only https:// URLs (redirect)".into()));
            }
            Err(ureq::Error::Transport(t)) => {
                let what = if crate::msl::is_timeout(&t) { "timed out".to_string() } else { t.kind().to_string() };
                return Err(Fail::Retry(format!("network: {what}")));
            }
        };
        if resp.header("Content-Length").and_then(|v| v.parse::<u64>().ok()).is_some_and(|n| n > max) {
            return Err(too_big());
        }
        let mut b = Vec::new();
        resp.into_reader().take(max + 1).read_to_end(&mut b).map_err(|e| Fail::Retry(format!("read body: {}", e.kind())))?;
        if b.len() as u64 > max { Err(too_big()) } else { Ok(b) }
    }
}

/// Remove `name` from the disk index. The caller deletes the file after it releases the lock.
fn forget(g: &mut Inner, name: &str, unlink: &mut Vec<String>) {
    if let Some(f) = g.disk.remove(name) {
        g.disk_bytes -= f.size;
        unlink.push(name.to_string());
    }
}

/// The URL without its query string, for logs.
fn display_url(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Minimal HTTP/1.1 server. Records the request paths in order.
    struct Server {
        port: u16,
        paths: Arc<Mutex<Vec<String>>>,
    }

    type Route = Arc<dyn Fn(&str) -> (u16, Vec<u8>, Duration) + Send + Sync>;

    impl Server {
        fn start(route: Route) -> Server {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = l.local_addr().unwrap().port();
            let paths = Arc::new(Mutex::new(Vec::new()));
            let p = paths.clone();
            std::thread::spawn(move || {
                for c in l.incoming() {
                    let Ok(mut c) = c else { continue };
                    let mut req = Vec::new();
                    let mut buf = [0u8; 1024];
                    while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                        match c.read(&mut buf) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => req.extend_from_slice(&buf[..n]),
                        }
                    }
                    let line = String::from_utf8_lossy(&req).lines().next().unwrap_or("").to_string();
                    let path = line.split(' ').nth(1).unwrap_or("").to_string();
                    p.lock().unwrap().push(path.clone());
                    let (code, body, delay) = route(&path);
                    std::thread::sleep(delay);
                    let head = format!("HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = c.write_all(head.as_bytes()).and_then(|()| c.write_all(&body));
                }
            });
            Server { port, paths }
        }

        fn url(&self, path: &str) -> String {
            format!("http://127.0.0.1:{}{path}", self.port)
        }

        fn count(&self) -> usize {
            self.paths.lock().unwrap().len()
        }
    }

    fn png(w: u32, h: u32, seed: u32) -> Vec<u8> {
        // Noise does not compress: the file size is close to w * h * 4.
        let mut x = seed.wrapping_mul(2654435761).wrapping_add(1);
        let img = image::RgbaImage::from_fn(w, h, |_, _| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            image::Rgba(x.to_le_bytes())
        });
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn encode(w: u32, h: u32, fmt: image::ImageFormat) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([x as u8, y as u8, 128]));
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, fmt).unwrap();
        out.into_inner()
    }

    fn webp(w: u32, h: u32) -> Vec<u8> {
        encode(w, h, image::ImageFormat::WebP)
    }

    fn tmp_dir(name: &str) -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!(
            "nfposter-unit-{}-{name}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn cfg(dir: &Path, logs: &Arc<Mutex<Vec<String>>>) -> Config {
        let l = logs.clone();
        Config {
            cache_dir: dir.to_path_buf(),
            allow_http: true,
            retry_delay: Duration::from_millis(10),
            debug: true,
            log: Arc::new(move |s| l.lock().unwrap().push(s.to_string())),
            ..Config::default()
        }
    }

    fn key(id: u64) -> Key {
        Key { video_id: id, width: 0, height: 0 }
    }

    fn wait(p: &Posters, k: Key, url: &str) -> State {
        let t0 = Instant::now();
        loop {
            match p.get(k, url) {
                State::Loading if t0.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(5)),
                s => return s,
            }
        }
    }

    fn count(logs: &Arc<Mutex<Vec<String>>>, pat: &str) -> usize {
        logs.lock().unwrap().iter().filter(|l| l.contains(pat)).count()
    }

    fn dir_bytes(d: &Path) -> u64 {
        fs::read_dir(d).unwrap().map(|e| e.unwrap().metadata().unwrap().len()).sum()
    }

    fn image_server() -> Server {
        Server::start(Arc::new(|p: &str| {
            let n: u32 = p.trim_start_matches('/').split('?').next().unwrap().parse().unwrap_or(0);
            (200, png(40, 30, n), Duration::ZERO)
        }))
    }

    #[test]
    fn disk_hit_does_not_download() {
        let srv = image_server();
        let dir = tmp_dir("hit");
        let logs = Arc::new(Mutex::new(Vec::new()));
        {
            let p = Posters::new(cfg(&dir, &logs));
            let State::Ready(img) = wait(&p, key(1), &srv.url("/1")) else { panic!("not ready") };
            assert_eq!((img.width, img.height, img.rgba.len()), (40, 30, 40 * 30 * 4));
        }
        assert_eq!(srv.count(), 1);
        let p = Posters::new(cfg(&dir, &logs));
        assert!(matches!(wait(&p, key(1), &srv.url("/1")), State::Ready(_)));
        assert_eq!(srv.count(), 1, "second instance must read the disk cache");
        assert_eq!(count(&logs, "[poster] fetch key=1_0x0"), 1);
        assert_eq!(count(&logs, "[poster] disk hit key=1_0x0"), 1);
        assert!(dir.join("1_0x0.png").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn expired_file_is_downloaded_again() {
        let srv = image_server();
        let dir = tmp_dir("expired");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("2_0x0.png");
        fs::write(&path, png(40, 30, 2)).unwrap();
        let old = SystemTime::now() - Duration::from_secs(8 * 24 * 3600);
        fs::File::options().write(true).open(&path).unwrap().set_modified(old).unwrap();
        let logs = Arc::new(Mutex::new(Vec::new()));
        let p = Posters::new(cfg(&dir, &logs));
        assert!(matches!(wait(&p, key(2), &srv.url("/2")), State::Ready(_)));
        assert_eq!(srv.count(), 1);
        assert_eq!(count(&logs, "disk hit"), 0);
        let mtime = fs::metadata(&path).unwrap().modified().unwrap();
        assert!(mtime > old + Duration::from_secs(24 * 3600), "file rewritten");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn disk_limit_deletes_oldest() {
        let srv = Server::start(Arc::new(|p: &str| {
            let n: u32 = p.trim_start_matches('/').parse().unwrap_or(0);
            (200, png(256, 256, n), Duration::ZERO) // ~256 KiB each
        }));
        let dir = tmp_dir("disk");
        let logs = Arc::new(Mutex::new(Vec::new()));
        let limit = 1 << 20;
        let p = Posters::new(Config { disk_limit: limit, ..cfg(&dir, &logs) });
        for i in 1..=6 {
            assert!(matches!(wait(&p, key(i), &srv.url(&format!("/{i}"))), State::Ready(_)));
        }
        let s = p.stats();
        assert!(s.disk_bytes <= limit, "{s:?}");
        assert!(dir_bytes(&dir) <= limit);
        assert_eq!(dir_bytes(&dir), s.disk_bytes);
        assert!(!dir.join("1_0x0.png").exists(), "oldest file deleted");
        assert!(dir.join("6_0x0.png").exists(), "newest file kept");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mem_limit_drops_least_recently_used() {
        let srv = Server::start(Arc::new(|p: &str| {
            let n: u32 = p.trim_start_matches('/').parse().unwrap_or(0);
            (200, png(100, 100, n), Duration::ZERO)
        }));
        let dir = tmp_dir("mem");
        let logs = Arc::new(Mutex::new(Vec::new()));
        let one = 100 * 100 * 4;
        let p = Posters::new(Config { mem_limit: 3 * one, ..cfg(&dir, &logs) });
        let url = |i: u64| srv.url(&format!("/{i}"));
        for i in 1..=3 {
            assert!(matches!(wait(&p, key(i), &url(i)), State::Ready(_)));
        }
        assert!(matches!(p.get(key(1), &url(1)), State::Ready(_))); // 1 is now newer than 2
        assert!(matches!(wait(&p, key(4), &url(4)), State::Ready(_)));
        let s = p.stats();
        assert_eq!((s.mem_bytes, s.mem_items), (3 * one, 3));
        // 2 was dropped: the next get queues it again (from the disk cache).
        assert!(matches!(p.get(key(2), &url(2)), State::Loading));
        assert!(matches!(p.get(key(1), &url(1)), State::Ready(_)));
        let max = logs
            .lock()
            .unwrap()
            .iter()
            .filter_map(|l| l.strip_prefix("[poster] mem bytes=")?.split(' ').next()?.parse::<u64>().ok())
            .max()
            .unwrap();
        assert!(max <= 3 * one, "debug log max {max}");
        drop(p);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn non_image_is_not_stored() {
        let srv = Server::start(Arc::new(|_: &str| (200, b"<html>login</html>".to_vec(), Duration::ZERO)));
        let dir = tmp_dir("nonimage");
        let logs = Arc::new(Mutex::new(Vec::new()));
        let p = Posters::new(cfg(&dir, &logs));
        assert!(matches!(wait(&p, key(5), &srv.url("/5?token=abc")), State::Failed));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        assert_eq!(p.stats().disk_files, 0);
        assert!(logs.lock().unwrap().iter().all(|l| !l.contains("token=")), "{logs:?}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn too_large_fails() {
        let big = {
            let mut b = vec![0xFF, 0xD8, 0xFF];
            b.resize((8 << 20) + 1, 0);
            b
        };
        let wide = png(4097, 1, 7);
        let srv = Server::start(Arc::new(move |p: &str| {
            let body = if p == "/big" { big.clone() } else { wide.clone() };
            (200, body, Duration::ZERO)
        }));
        let dir = tmp_dir("large");
        let logs = Arc::new(Mutex::new(Vec::new()));
        let p = Posters::new(cfg(&dir, &logs));
        assert!(matches!(wait(&p, key(8), &srv.url("/big")), State::Failed));
        assert!(matches!(wait(&p, key(9), &srv.url("/wide")), State::Failed));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        assert_eq!(count(&logs, "over 8388608 bytes"), 1);
        assert_eq!(count(&logs, "failed key=9_0x0"), 1);
        assert_eq!(p.stats().mem_items, 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn failed_key_is_not_retried_within_backoff() {
        let srv = Server::start(Arc::new(|_: &str| (503, Vec::new(), Duration::ZERO)));
        let dir = tmp_dir("backoff");
        let logs = Arc::new(Mutex::new(Vec::new()));
        let p = Posters::new(cfg(&dir, &logs));
        let url = srv.url("/x");
        assert!(matches!(wait(&p, key(10), &url), State::Failed));
        assert_eq!(srv.count(), 2, "one retry");
        for _ in 0..5 {
            assert!(matches!(p.get(key(10), &url), State::Failed));
        }
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(srv.count(), 2, "no request within 60 s");

        let p = Posters::new(Config { fail_backoff: Duration::from_millis(50), ..cfg(&dir, &logs) });
        assert!(matches!(wait(&p, key(10), &url), State::Failed));
        std::thread::sleep(Duration::from_millis(60));
        assert!(matches!(p.get(key(10), &url), State::Loading), "requested again after the backoff");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn http_4xx_is_not_retried() {
        let srv = Server::start(Arc::new(|_: &str| (404, Vec::new(), Duration::ZERO)));
        let dir = tmp_dir("4xx");
        let logs = Arc::new(Mutex::new(Vec::new()));
        let p = Posters::new(cfg(&dir, &logs));
        assert!(matches!(wait(&p, key(13), &srv.url("/x")), State::Failed));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(srv.count(), 1, "no retry for 404");
        assert_eq!(count(&logs, "failed key=13_0x0 url=http://127.0.0.1"), 1);
        assert_eq!(count(&logs, "HTTP 404"), 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn failed_entry_is_removed_after_backoff() {
        let srv = Server::start(Arc::new(|p: &str| {
            if p == "/bad" { (404, Vec::new(), Duration::ZERO) } else { (200, png(8, 8, 1), Duration::ZERO) }
        }));
        let dir = tmp_dir("failsweep");
        let logs = Arc::new(Mutex::new(Vec::new()));
        let p = Posters::new(Config { fail_backoff: Duration::from_millis(50), ..cfg(&dir, &logs) });
        assert!(matches!(wait(&p, key(14), &srv.url("/bad")), State::Failed));
        assert!(p.shared.lock().entries.contains_key(&key(14)));
        std::thread::sleep(Duration::from_millis(60));
        assert!(matches!(wait(&p, key(15), &srv.url("/ok")), State::Ready(_)));
        assert!(!p.shared.lock().entries.contains_key(&key(14)), "expired Failed entry removed");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn newest_request_first_and_queue_limit() {
        let srv = Server::start(Arc::new(|p: &str| {
            let delay = if p == "/1" { Duration::from_millis(300) } else { Duration::ZERO };
            (200, png(8, 8, 1), delay)
        }));
        let dir = tmp_dir("lifo");
        let logs = Arc::new(Mutex::new(Vec::new()));
        let p = Posters::new(Config { workers: 1, queue_limit: 3, ..cfg(&dir, &logs) });
        let url = |i: u64| srv.url(&format!("/{i}"));
        p.get(key(1), &url(1));
        while srv.count() == 0 {
            std::thread::sleep(Duration::from_millis(1)); // worker busy with 1
        }
        for i in 2..=5 {
            p.get(key(i), &url(i)); // 2 is dropped: queue limit 3
        }
        p.get(key(3), &url(3)); // 3 is the newest request now
        let t0 = Instant::now();
        while srv.count() < 4 && t0.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(1)); // no get here: it would change the order
        }
        for i in [3, 4, 5] {
            assert!(matches!(wait(&p, key(i), &url(i)), State::Ready(_)));
        }
        assert_eq!(*srv.paths.lock().unwrap(), ["/1", "/3", "/5", "/4"]);
        assert!(!p.shared.lock().entries.contains_key(&key(2)), "dropped request is not requested");
        drop(p);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn https_only_by_default() {
        let dir = tmp_dir("https");
        let logs = Arc::new(Mutex::new(Vec::new()));
        let p = Posters::new(Config { allow_http: false, ..cfg(&dir, &logs) });
        assert!(matches!(wait(&p, key(11), "http://127.0.0.1:1/a"), State::Failed));
        assert!(matches!(wait(&p, key(12), "/etc/hostname"), State::Failed));
        assert_eq!(count(&logs, "only https:// URLs"), 2);
        // The agent itself rejects http:// (also when a redirect leads there).
        let srv = image_server();
        match p.shared.agent.get(&srv.url("/1")).call() {
            Err(ureq::Error::Transport(t)) => assert_eq!(t.kind(), ureq::ErrorKind::InsecureRequestHttpsOnly),
            _ => panic!("agent accepted http://"),
        }
        assert_eq!(srv.count(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn cache_dir_paths() {
        let at = |xdg: Option<&'static str>, home: Option<&'static str>| {
            let get = move |k: &str| match k {
                "XDG_CACHE_HOME" => xdg.map(Into::into),
                "HOME" => home.map(Into::into),
                _ => None,
            };
            cache_dir_from(crate::platform::xdg::cache_home(&get))
        };
        assert_eq!(at(Some("/x/cache"), Some("/home/u")), PathBuf::from("/x/cache/omniplay/posters"));
        assert_eq!(at(None, Some("/home/u")), PathBuf::from("/home/u/.cache/omniplay/posters"));
        assert_eq!(at(Some(""), Some("/home/u")), PathBuf::from("/home/u/.cache/omniplay/posters"));
    }

    #[test]
    fn sniff_formats() {
        assert_eq!(sniff(&encode(4, 4, image::ImageFormat::Jpeg)), Some("jpg"));
        assert_eq!(sniff(&png(4, 4, 1)), Some("png"));
        assert_eq!(sniff(&webp(4, 4)), Some("webp"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8L"), Some("webp"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WAVEfmt "), None);
        assert_eq!(sniff(b"RIFF\0\0\0\0WEB"), None);
        assert_eq!(sniff(b"<!DOCTYPE html>"), None);
    }

    #[test]
    fn webp_decodes() {
        let b = webp(34, 19);
        assert!(b.len() < 1024, "small fixture: {} bytes", b.len());
        let d = decode(&b, 4096).unwrap();
        assert_eq!((d.width, d.height, d.rgba.len()), (34, 19, 34 * 19 * 4));
        assert_eq!(&d.rgba[..4], &[0, 0, 128, 255]);
        assert!(decode(&webp(20, 1), 16).is_err(), "max_dim applies to WebP");
        assert_eq!(decode(b"<html>", 4096).err().as_deref(), Some("not a JPEG, PNG or WebP"));
    }

    #[test]
    fn webp_replaces_other_formats_on_disk() {
        let srv = Server::start(Arc::new(|_: &str| (200, webp(40, 30), Duration::ZERO)));
        let dir = tmp_dir("webp");
        fs::create_dir_all(&dir).unwrap();
        let old = SystemTime::now() - Duration::from_secs(8 * 24 * 3600);
        for (name, b) in [("3_0x0.jpg", encode(40, 30, image::ImageFormat::Jpeg)), ("3_0x0.png", png(40, 30, 3))] {
            fs::write(dir.join(name), b).unwrap();
            fs::File::options().write(true).open(dir.join(name)).unwrap().set_modified(old).unwrap();
        }
        let logs = Arc::new(Mutex::new(Vec::new()));
        {
            let p = Posters::new(cfg(&dir, &logs));
            let State::Ready(img) = wait(&p, key(3), &srv.url("/3")) else { panic!("not ready") };
            assert_eq!((img.width, img.height), (40, 30));
        }
        let mut names: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["3_0x0.webp"]);
        let p = Posters::new(cfg(&dir, &logs));
        assert_eq!(p.stats().disk_files, 1);
        assert!(matches!(wait(&p, key(3), &srv.url("/3")), State::Ready(_)));
        assert_eq!(srv.count(), 1, "second instance must read the WebP file");
        assert_eq!(count(&logs, "[poster] disk hit key=3_0x0"), 1);

        // A JPEG for the same key replaces the WebP file.
        p.shared.disk_write(key(3), "jpg", &encode(40, 30, image::ImageFormat::Jpeg));
        let names: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        assert_eq!(names, ["3_0x0.jpg"]);
        assert_eq!(p.stats().disk_files, 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn non_image_response_fails() {
        let srv = Server::start(Arc::new(|_: &str| (200, b"<!DOCTYPE html><html></html>".to_vec(), Duration::ZERO)));
        let dir = tmp_dir("html");
        let logs = Arc::new(Mutex::new(Vec::new()));
        let p = Posters::new(cfg(&dir, &logs));
        assert!(matches!(wait(&p, key(4), &srv.url("/4")), State::Failed));
        assert_eq!(count(&logs, "failed key=4_0x0"), 1);
        assert_eq!(count(&logs, "/4 response is not a JPEG, PNG or WebP"), 1);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cache_names() {
        assert!(is_cache_name("123_665x375.jpg"));
        assert!(is_cache_name("1_0x0.png"));
        assert!(is_cache_name("1_342x192.webp"));
        assert!(!is_cache_name("1_342x192.gif"));
        assert!(!is_cache_name("cookies.json"));
        assert!(!is_cache_name(".tmp-1_2x3.jpg-ThreadId(4)"));
        assert!(!is_cache_name("a_1x2.jpg"));
    }
}
