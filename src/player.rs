//! Playback: one CDM thread + libmpv fed through an in-process stream protocol.
//! mpv opens `nfplay://<name>`; we fetch the encrypted fMP4, decrypt samples via
//! the CDM thread and hand clear bytes straight to mpv's demuxer (memory only).

use crate::cdm::{self, Cdm};
use crate::mp4;
use anyhow::{anyhow, bail, Result};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::thread::JoinHandle;
use std::time::Duration;

// ---- CDM thread ----------------------------------------------------------

struct SampleMsg {
    data: Vec<u8>,
    kid: Vec<u8>,
    iv: Vec<u8>,
    subs: Vec<u32>,
    cbcs: Option<(u32, u32)>,
}

impl SampleMsg {
    fn from(s: &mp4::EncSample) -> Self {
        SampleMsg {
            data: s.data.to_vec(),
            kid: s.kid.to_vec(),
            iv: s.iv.to_vec(),
            subs: s.subs.to_vec(),
            cbcs: (&s.crypto.scheme == b"cbcs").then_some((s.crypto.crypt, s.crypto.skip)),
        }
    }
    fn sample(&self) -> cdm::Sample<'_> {
        let scheme = match self.cbcs {
            Some((crypt, skip)) => cdm::Scheme::Cbcs { crypt, skip },
            None => cdm::Scheme::Cenc,
        };
        cdm::Sample { data: &self.data, key_id: &self.kid, iv: &self.iv, subsamples: &self.subs, scheme }
    }
}

enum Req {
    Decrypt(SampleMsg, SyncSender<Result<Vec<u8>>>),
    InitVideo { w: u32, h: u32, avcc: Vec<u8>, cbcs: bool, reply: SyncSender<Result<()>> },
    /// None = flush. Reply: frames produced (0 or more).
    Decode(Option<SampleMsg>, i64, SyncSender<Result<Vec<cdm::VideoFrame>>>),
    /// Stop the loop and destroy the CDM on its own thread.
    Shutdown,
}

#[derive(Clone)]
pub struct CdmHandle {
    tx: Sender<Req>,
    thread: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl CdmHandle {
    fn call<T>(&self, f: impl FnOnce(SyncSender<Result<T>>) -> Req) -> Result<T> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.tx.send(f(tx)).map_err(|_| anyhow!("CDM thread gone"))?;
        rx.recv().map_err(|_| anyhow!("CDM thread gone"))?
    }
    pub fn decrypt(&self, s: &mp4::EncSample) -> Result<Vec<u8>> {
        self.call(|tx| Req::Decrypt(SampleMsg::from(s), tx))
    }
    pub fn init_video(&self, w: u32, h: u32, avcc: Vec<u8>, cbcs: bool) -> Result<()> {
        self.call(|reply| Req::InitVideo { w, h, avcc, cbcs, reply })
    }
    pub fn decode(&self, s: Option<&mp4::EncSample>, ts: i64) -> Result<Vec<cdm::VideoFrame>> {
        self.call(|tx| Req::Decode(s.map(SampleMsg::from), ts, tx))
    }
    /// Destroy the CDM and wait for its thread to end. Call this before `main`
    /// returns: if the CDM is destroyed while `exit()` runs the library's static
    /// destructors, `nf_cdm_destroy` crashes inside libwidevinecdm (SIGSEGV).
    /// Clones held by other threads get "CDM thread gone" afterwards.
    pub fn shutdown(&self) {
        let Some(j) = self.thread.lock().unwrap().take() else { return };
        let _ = self.tx.send(Req::Shutdown);
        let _ = j.join();
    }
}

/// Start the CDM thread. `setup` runs on that thread (license exchange).
pub fn spawn_cdm<F, R>(path: String, dir: std::path::PathBuf, setup: F) -> Result<(CdmHandle, R)>
where
    F: FnOnce(&mut Cdm) -> Result<R> + Send + 'static,
    R: Send + 'static,
{
    let (tx, rx) = mpsc::channel::<Req>();
    let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<R>>(1);
    let thread = std::thread::spawn(move || {
        let mut c = match Cdm::load(&path, &dir).and_then(|mut c| setup(&mut c).map(|r| (c, r))) {
            Ok((c, r)) => { let _ = ready_tx.send(Ok(r)); c }
            Err(e) => { let _ = ready_tx.send(Err(e)); return; }
        };
        let mut out = Vec::new();
        loop {
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(req) => {
                    c.pump();
                    match req {
                        Req::Decrypt(m, reply) => {
                            let res = c.decrypt(&m.sample(), 0, &mut out).map(|_| out.clone());
                            let _ = reply.send(res);
                        }
                        Req::InitVideo { w, h, avcc, cbcs, reply } => {
                            let _ = reply.send(c.init_video_h264(w, h, &avcc, cbcs));
                        }
                        Req::Decode(m, ts, reply) => {
                            let res = match &m {
                                Some(m) => c.decode(Some(&m.sample()), ts).map(|f| f.into_iter().collect()),
                                None => {
                                    // Flush: drain until the decoder has nothing left.
                                    let mut v = Vec::new();
                                    loop {
                                        match c.decode(None, 0) {
                                            Ok(Some(f)) => v.push(f),
                                            Ok(None) => break Ok(v),
                                            Err(e) => break if v.is_empty() { Err(e) } else { Ok(v) },
                                        }
                                    }
                                }
                            };
                            let _ = reply.send(res);
                        }
                        Req::Shutdown => break,
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => c.pump(),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        c.deinit_video();
    });
    let r = ready_rx.recv()??;
    Ok((CdmHandle { tx, thread: Arc::new(Mutex::new(Some(thread))) }, r))
}

/// Video path for keys restricted to CDM-side decoding: the CDM decrypts and
/// decodes H.264; pictures go to mpv as a raw Y4M stream (memory only).
fn decode_video_stream(
    r: &mut dyn std::io::Read,
    cdm: &CdmHandle,
    fps: (u32, u32),
    emit: &mut dyn FnMut(Vec<u8>) -> Result<()>,
) -> Result<()> {
    let mut info: Option<mp4::VideoInfo> = None;
    let mut header_sent = false;
    let mut pending: std::collections::BTreeMap<i64, cdm::VideoFrame> = Default::default();
    let mut push = |f: cdm::VideoFrame, pending: &mut std::collections::BTreeMap<i64, cdm::VideoFrame>, keep: usize, header_sent: &mut bool, emit: &mut dyn FnMut(Vec<u8>) -> Result<()>| -> Result<()> {
        pending.insert(f.ts, f);
        while pending.len() > keep {
            let (_, f) = pending.pop_first().unwrap();
            if !*header_sent {
                emit(format!("YUV4MPEG2 W{} H{} F{}:{} Ip A1:1 C420jpeg\n", f.width, f.height, fps.0, fps.1).into_bytes())?;
                *header_sent = true;
            }
            let mut chunk = b"FRAME\n".to_vec();
            chunk.extend_from_slice(&f.data);
            emit(chunk)?;
        }
        Ok(())
    };
    const REORDER: usize = 8;
    while let Some(mut b) = mp4::read_box(r)? {
        match &b[4..8] {
            b"moov" => {
                let vi = mp4::video_info(&b)?;
                let cbcs = vi.crypto.as_ref().is_some_and(|c| &c.scheme == b"cbcs");
                cdm.init_video(vi.width, vi.height, Vec::new(), cbcs)?;
                info = Some(vi);
            }
            b"moof" => {
                let moof_end = b.len();
                let Some(mdat) = mp4::read_box(r)? else { bail!("moof without mdat") };
                b.extend_from_slice(&mdat);
                let vi = info.as_ref().ok_or_else(|| anyhow!("moof before moov"))?;
                let ts_scale = vi.timescale.max(1) as i64;
                let (param_sets, len_size) = mp4::avcc_annexb(&vi.avcc);
                if len_size != 4 { bail!("NAL length size {len_size} not supported"); }
                for mut s in mp4::fragment_samples(&b, moof_end, vi.crypto.as_ref())? {
                    let pts_us = (s.dts as i64 + s.cto) * 1_000_000 / ts_scale;
                    // Annex B like Chrome feeds the CDM; SPS/PPS before every IDR.
                    let mut buf = b[s.off..s.off + s.size].to_vec();
                    if mp4::avc_to_annexb(&mut buf)? {
                        let mut v = param_sets.clone();
                        v.extend_from_slice(&buf);
                        buf = v;
                        if s.subs.is_empty() && s.encrypted {
                            s.subs = vec![param_sets.len() as u32, s.size as u32 - 0];
                            s.subs[1] = s.size as u32; // whole original sample encrypted
                            s.subs[0] = param_sets.len() as u32;
                        } else if !s.subs.is_empty() {
                            s.subs[0] += param_sets.len() as u32;
                        }
                    }
                    let data = &buf[..];
                    let frames = match (&vi.crypto, s.encrypted) {
                        (Some(c), true) => cdm.decode(Some(&mp4::EncSample { data, kid: &c.kid, iv: &s.iv, subs: &s.subs, crypto: c }), pts_us)?,
                        _ => {
                            let clear = mp4::TrackCrypto { scheme: *b"cenc", kid: [0; 16], iv_size: 0, const_iv: vec![], crypt: 0, skip: 0 };
                            cdm.decode(Some(&mp4::EncSample { data, kid: &[], iv: &[], subs: &[], crypto: &clear }), pts_us)?
                        }
                    };
                    for f in frames {
                        push(f, &mut pending, REORDER, &mut header_sent, emit)?;
                    }
                }
            }
            _ => {}
        }
    }
    for f in cdm.decode(None, 0)? {
        push(f, &mut pending, REORDER, &mut header_sent, emit)?;
    }
    while !pending.is_empty() {
        let (_, f) = pending.pop_first().unwrap();
        push(f, &mut pending, 0, &mut header_sent, emit)?;
    }
    Ok(())
}

// ---- libmpv FFI ----------------------------------------------------------

#[repr(C)]
struct StreamCbInfo {
    cookie: *mut c_void,
    read_fn: Option<extern "C" fn(*mut c_void, *mut c_char, u64) -> i64>,
    seek_fn: Option<extern "C" fn(*mut c_void, i64) -> i64>,
    size_fn: Option<extern "C" fn(*mut c_void) -> i64>,
    close_fn: Option<extern "C" fn(*mut c_void)>,
    cancel_fn: Option<extern "C" fn(*mut c_void)>,
}

#[repr(C)]
struct MpvEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct MpvEndFile {
    reason: c_int,
    error: c_int,
}

#[link(name = "mpv")]
unsafe extern "C" {
    fn mpv_create() -> *mut c_void;
    fn mpv_initialize(h: *mut c_void) -> c_int;
    fn mpv_set_option_string(h: *mut c_void, name: *const c_char, val: *const c_char) -> c_int;
    fn mpv_command(h: *mut c_void, args: *const *const c_char) -> c_int;
    fn mpv_wait_event(h: *mut c_void, timeout: f64) -> *mut MpvEvent;
    fn mpv_terminate_destroy(h: *mut c_void);
    fn mpv_error_string(e: c_int) -> *const c_char;
    fn mpv_command_string(h: *mut c_void, args: *const c_char) -> c_int;
    fn mpv_stream_cb_add_ro(
        h: *mut c_void,
        proto: *const c_char,
        user: *mut c_void,
        open: extern "C" fn(*mut c_void, *mut c_char, *mut StreamCbInfo) -> c_int,
    ) -> c_int;
}

const MPV_EVENT_SHUTDOWN: c_int = 1;
const MPV_EVENT_END_FILE: c_int = 7;
const MPV_EVENT_FILE_LOADED: c_int = 8;
const MPV_ERROR_LOADING_FAILED: c_int = -13;

fn mpv_err(e: c_int) -> String {
    unsafe { CStr::from_ptr(mpv_error_string(e)).to_string_lossy().into_owned() }
}

// ---- Ctrl-C / SIGTERM ----------------------------------------------------

/// The mpv handle that Ctrl-C / SIGTERM should stop; None outside playback.
/// The handler uses the handle only while it holds this lock, and `Mpv::drop`
/// clears it under the same lock before it frees the handle.
static SIGNAL_MPV: Mutex<Option<usize>> = Mutex::new(None);
static SIGNAL_INIT: Once = Once::new();

/// Ctrl-C state. Changed only while `SIGNAL_MPV` is locked (handler and `play`).
struct SignalState {
    /// Ctrl-C seen while no mpv was registered; the next one exits at once.
    pending: AtomicBool,
    /// An mpv handle was registered (playback started) at least once.
    started: AtomicBool,
    /// Ctrl-C seen before playback started.
    interrupted: AtomicBool,
}

#[derive(Debug, PartialEq)]
enum SigAction {
    /// Ask this mpv handle to quit.
    Quit(usize),
    /// First Ctrl-C without mpv: tell the user, keep going (license release).
    Notify,
    /// Second Ctrl-C without mpv.
    Exit,
}

impl SignalState {
    const fn new() -> Self {
        SignalState { pending: AtomicBool::new(false), started: AtomicBool::new(false), interrupted: AtomicBool::new(false) }
    }
    fn on_signal(&self, mpv: Option<usize>) -> SigAction {
        if let Some(h) = mpv {
            return SigAction::Quit(h);
        }
        if self.pending.swap(true, Ordering::Relaxed) {
            return SigAction::Exit;
        }
        if !self.started.load(Ordering::Relaxed) {
            self.interrupted.store(true, Ordering::Relaxed);
        }
        SigAction::Notify
    }
    /// Playback is about to start. Returns false (do not start) after a Ctrl-C.
    fn start(&self) -> bool {
        if self.interrupted.load(Ordering::Relaxed) {
            return false;
        }
        self.started.store(true, Ordering::Relaxed);
        true
    }
    fn interrupted(&self) -> bool {
        self.interrupted.load(Ordering::Relaxed)
    }
}

static SIGNAL_STATE: SignalState = SignalState::new();

/// A license is held (set when `msl.license` returns a release link, cleared after its release).
/// The signal handler only reads it, so it needs no lock.
static LICENSE_HELD: AtomicBool = AtomicBool::new(false);

/// Record whether a license is held, for the Ctrl-C message.
pub fn set_license_held(held: bool) {
    LICENSE_HELD.store(held, Ordering::Relaxed);
}

/// Message for the first Ctrl-C when no mpv is running.
fn notify_text(license_held: bool) -> &'static str {
    if license_held {
        "[nfplay] finishing license release; press Ctrl-C again to quit now"
    } else {
        "[nfplay] stopping before license; press Ctrl-C again to quit now"
    }
}

/// True when Ctrl-C / SIGTERM came before mpv started (only after `install_signal_handler`).
/// `play` then returns at once without playing; the caller releases the license.
pub fn interrupted() -> bool {
    SIGNAL_STATE.interrupted()
}

/// Install the process-wide handler once (ctrlc allows only one handler).
/// Call it before the license request so that Ctrl-C cannot skip the release.
pub fn install_signal_handler() {
    SIGNAL_INIT.call_once(|| {
        let r = ctrlc::set_handler(move || {
            let slot = SIGNAL_MPV.lock().unwrap_or_else(|e| e.into_inner());
            match SIGNAL_STATE.on_signal(*slot) {
                // Ask mpv to quit so the caller can release the license.
                SigAction::Quit(h) => unsafe { mpv_command_string(h as *mut c_void, c"quit".as_ptr()); },
                // _exit skips atexit and static destructors, which would crash
                // a CDM that is still being destroyed (DEF-EXIT-SEGV).
                SigAction::Exit => unsafe { libc::_exit(130) },
                SigAction::Notify => eprintln!("{}", notify_text(LICENSE_HELD.load(Ordering::Relaxed))),
            }
        });
        if let Err(e) = r {
            eprintln!("[nfplay] Ctrl-C handler not installed: {e}");
            return;
        }
        // Remember ctrlc's actions: mpv_initialize (terminal=yes) replaces them (DEF-RC2-SIGINT).
        let mut saved = SIGNAL_SAVED.lock().unwrap_or_else(|e| e.into_inner());
        for sig in SIGNALS {
            let mut old: libc::sigaction = unsafe { std::mem::zeroed() };
            if unsafe { libc::sigaction(sig, std::ptr::null(), &mut old) } == 0 {
                saved.push((sig, old));
            }
        }
    });
}

/// Signals handled by ctrlc with the `termination` feature.
const SIGNALS: [c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];
static SIGNAL_SAVED: Mutex<Vec<(c_int, libc::sigaction)>> = Mutex::new(Vec::new());

/// Put back ctrlc's signal actions after mpv installed its own (terminal_setup_getch).
fn reclaim_signals() {
    for (sig, act) in SIGNAL_SAVED.lock().unwrap_or_else(|e| e.into_inner()).iter() {
        unsafe { libc::sigaction(*sig, act, std::ptr::null_mut()) };
    }
}

/// `mpv_initialize`, then make sure Ctrl-C / SIGTERM reach our handler, not mpv's.
/// With `input-terminal=yes`, mpv sets its own SIGINT/SIGQUIT/SIGTERM handler with
/// SA_RESETHAND: after one signal, the next one would kill the process before the
/// license release (DEF-RC2-SIGINT). SIGQUIT stays with mpv: ctrlc does not handle it,
/// and mpv's handler (quit, then the default action) is the better of the two.
unsafe fn initialize(h: *mut c_void) -> Result<()> {
    let rc = unsafe { mpv_initialize(h) };
    if rc < 0 { bail!("mpv_initialize: {}", mpv_err(rc)); }
    install_signal_handler();
    reclaim_signals();
    Ok(())
}

/// Owns an mpv handle: unregisters it from the signal handler, then frees it.
struct Mpv(*mut c_void);

impl Drop for Mpv {
    fn drop(&mut self) {
        let mut slot = SIGNAL_MPV.lock().unwrap_or_else(|e| e.into_inner());
        if *slot == Some(self.0 as usize) {
            *slot = None;
        }
        drop(slot);
        unsafe { mpv_terminate_destroy(self.0) };
    }
}

// ---- stream protocol -----------------------------------------------------

#[derive(Clone)]
pub enum Source {
    /// Encrypted fMP4, decrypted sample by sample (decrypt-only keys).
    Decrypt(String),
    /// Encrypted H.264 fMP4, decrypted and decoded by the CDM; served as Y4M.
    CdmDecode { url: String, fps: (u32, u32) },
}

struct Ctx {
    urls: HashMap<String, Source>,
    cdm: CdmHandle,
}

struct Stream {
    rx: Receiver<Vec<u8>>,
    cur: Vec<u8>,
    pos: usize,
}

extern "C" fn s_read(cookie: *mut c_void, buf: *mut c_char, n: u64) -> i64 {
    let s = unsafe { &mut *(cookie as *mut Stream) };
    while s.pos >= s.cur.len() {
        match s.rx.recv() {
            Ok(c) => { s.cur = c; s.pos = 0; }
            Err(_) => return 0, // EOF
        }
    }
    let k = (s.cur.len() - s.pos).min(n as usize);
    unsafe { std::ptr::copy_nonoverlapping(s.cur.as_ptr().add(s.pos), buf as *mut u8, k) };
    s.pos += k;
    k as i64
}

extern "C" fn s_close(cookie: *mut c_void) {
    drop(unsafe { Box::from_raw(cookie as *mut Stream) });
}

extern "C" fn s_open(user: *mut c_void, uri: *mut c_char, info: *mut StreamCbInfo) -> c_int {
    let ctx = unsafe { &*(user as *const Ctx) };
    let uri = unsafe { CStr::from_ptr(uri) }.to_string_lossy().into_owned();
    let name = uri.trim_start_matches("nfplay://").to_string();
    let Some(src) = ctx.urls.get(&name).cloned() else { return MPV_ERROR_LOADING_FAILED };
    let cdm = ctx.cdm.clone();
    let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(16);
    std::thread::spawn(move || {
        let res = (|| -> Result<()> {
            let url = match &src { Source::Decrypt(u) => u, Source::CdmDecode { url, .. } => url };
            let resp = ureq::get(url).call()?;
            let mut r = std::io::BufReader::with_capacity(1 << 20, resp.into_reader());
            let mut emit = |chunk| tx.send(chunk).map_err(|_| anyhow!("closed"));
            match &src {
                Source::Decrypt(_) => mp4::process_stream(&mut r, &mut |s| cdm.decrypt(s), &mut emit),
                Source::CdmDecode { fps, .. } => decode_video_stream(&mut r, &cdm, *fps, &mut emit),
            }
        })();
        if let Err(e) = res {
            if e.to_string() != "closed" {
                eprintln!("[nfplay] stream {name}: {e:#}");
            }
        }
    });
    let s = Box::new(Stream { rx, cur: Vec::new(), pos: 0 });
    unsafe {
        *info = StreamCbInfo {
            cookie: Box::into_raw(s) as *mut c_void,
            read_fn: Some(s_read),
            seek_fn: None,
            size_fn: None,
            close_fn: Some(s_close),
            cancel_fn: None,
        };
    }
    0
}

/// Play `video` (+ optional `audio`) encrypted fMP4 URLs. Blocks until playback ends.
pub fn play(cdm: CdmHandle, video: Source, audio: Option<Source>, subs: Option<&str>, extra: &[(&str, &str)]) -> Result<()> {
    let mut urls = HashMap::new();
    urls.insert("video".to_string(), video);
    let has_audio = audio.is_some();
    if let Some(a) = audio {
        urls.insert("audio".to_string(), a);
    }
    let ctx = Arc::new(Ctx { urls, cdm });
    unsafe {
        let h = mpv_create();
        if h.is_null() { bail!("mpv_create failed"); }
        // Dropped before `ctx` (declared later), on every return path.
        let mpv = Mpv(h);
        let set = |k: &str, v: &str| {
            let (k, v) = (CString::new(k).unwrap(), CString::new(v).unwrap());
            mpv_set_option_string(h, k.as_ptr(), v.as_ptr())
        };
        set("vo", "gpu");
        set("osc", "yes");
        set("input-default-bindings", "yes");
        set("input-vo-keyboard", "yes");
        set("terminal", "yes");
        set("input-terminal", "yes");
        set("msg-level", "all=warn,ffmpeg/demuxer=error,cplayer=error");
        // Video arrives as raw decoded pictures (3 MiB per 1080p frame): keep the cache small.
        set("cache", "yes");
        set("demuxer-max-bytes", "48MiB");
        set("demuxer-max-back-bytes", "0");
        for (k, v) in extra {
            set(k, v);
        }
        initialize(h)?;
        let started = {
            let mut slot = SIGNAL_MPV.lock().unwrap_or_else(|e| e.into_inner());
            let ok = SIGNAL_STATE.start();
            if ok { *slot = Some(h as usize); }
            ok
        };
        if !started {
            // Ctrl-C before playback: `mpv` is dropped, the caller releases the license.
            return Ok(());
        }
        let proto = CString::new("nfplay").unwrap();
        let rc = mpv_stream_cb_add_ro(h, proto.as_ptr(), Arc::as_ptr(&ctx) as *mut c_void, s_open);
        if rc < 0 { bail!("mpv_stream_cb_add_ro: {}", mpv_err(rc)); }
        let a0 = CString::new("loadfile").unwrap();
        let a1 = CString::new("nfplay://video").unwrap();
        let args = [a0.as_ptr(), a1.as_ptr(), std::ptr::null()];
        let rc = mpv_command(h, args.as_ptr());
        if rc < 0 { bail!("loadfile: {}", mpv_err(rc)); }
        let mut result = Ok(());
        loop {
            let ev = &*mpv_wait_event(h, -1.0);
            match ev.event_id {
                MPV_EVENT_SHUTDOWN => break,
                MPV_EVENT_FILE_LOADED if has_audio || subs.is_some() => {
                    // External audio track (a path-list option would split the URL at ':').
                    let c0 = CString::new("audio-add").unwrap();
                    let c1 = CString::new("nfplay://audio").unwrap();
                    let c2 = CString::new("select").unwrap();
                    let args = [c0.as_ptr(), c1.as_ptr(), c2.as_ptr(), std::ptr::null()];
                    let rc = mpv_command(h, args.as_ptr());
                    if rc < 0 { eprintln!("[nfplay] audio-add: {}", mpv_err(rc)); }
                    if let Some(u) = subs {
                        let c0 = CString::new("sub-add").unwrap();
                        let c1 = CString::new(u).unwrap();
                        let args = [c0.as_ptr(), c1.as_ptr(), c2.as_ptr(), std::ptr::null()];
                        let rc = mpv_command(h, args.as_ptr());
                        if rc < 0 { eprintln!("[nfplay] sub-add: {}", mpv_err(rc)); }
                    }
                }
                MPV_EVENT_END_FILE => {
                    let ef = &*(ev.data as *const MpvEndFile);
                    if ef.reason == 4 {
                        result = Err(anyhow!("playback error: {}", mpv_err(ef.error)));
                    }
                    break;
                }
                _ => {}
            }
        }
        drop(mpv);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::{notify_text, SigAction, SignalState};

    fn handler(sig: libc::c_int) -> (libc::sighandler_t, libc::c_int) {
        let mut a: libc::sigaction = unsafe { std::mem::zeroed() };
        assert_eq!(unsafe { libc::sigaction(sig, std::ptr::null(), &mut a) }, 0);
        (a.sa_sigaction, a.sa_flags)
    }

    /// Netflix order: handler first, then mpv with terminal input (DEF-RC2-SIGINT).
    #[test]
    fn ctrl_c_handler_survives_mpv_initialize() {
        use std::ffi::CString;
        super::install_signal_handler();
        let ours: Vec<_> = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP].map(handler).into();
        assert!(ours.iter().all(|(h, _)| *h != libc::SIG_DFL && *h != libc::SIG_IGN));
        unsafe {
            let h = super::mpv_create();
            assert!(!h.is_null());
            let mpv = super::Mpv(h);
            for (k, v) in [("vo", "null"), ("ao", "null"), ("terminal", "yes"), ("input-terminal", "yes")] {
                let (k, v) = (CString::new(k).unwrap(), CString::new(v).unwrap());
                super::mpv_set_option_string(h, k.as_ptr(), v.as_ptr());
            }
            super::initialize(h).unwrap();
            let after: Vec<_> = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP].map(handler).into();
            assert_eq!(after, ours, "mpv took a signal from ctrlc");
            assert_eq!(after[0].1 & libc::SA_RESETHAND, 0);
            drop(mpv);
        }
        assert_eq!(handler(libc::SIGINT).0, ours[0].0, "handler lost after mpv_terminate_destroy");
    }

    #[test]
    fn ctrl_c_text_with_and_without_license() {
        assert_eq!(notify_text(false), "[nfplay] stopping before license; press Ctrl-C again to quit now");
        assert_eq!(notify_text(true), "[nfplay] finishing license release; press Ctrl-C again to quit now");
    }

    #[test]
    fn ctrl_c_before_playback() {
        let s = SignalState::new();
        assert!(!s.interrupted());
        assert_eq!(s.on_signal(None), SigAction::Notify);
        assert!(s.interrupted());
        assert!(!s.start(), "playback must not start after Ctrl-C");
        assert_eq!(s.on_signal(None), SigAction::Exit);
    }

    #[test]
    fn ctrl_c_during_and_after_playback() {
        let s = SignalState::new();
        assert!(s.start());
        assert_eq!(s.on_signal(Some(7)), SigAction::Quit(7));
        assert!(!s.interrupted());
        // After mpv ended (license release): notify, then exit; not "before playback".
        assert_eq!(s.on_signal(None), SigAction::Notify);
        assert!(!s.interrupted());
        assert_eq!(s.on_signal(None), SigAction::Exit);
    }
}
