//! Safe-ish wrapper over the Widevine CDM through the C++ shim (cdm/shim.cpp).
//! Single-threaded: every call must come from the thread that created the Cdm.
//! Content keys never leave the CDM; we only get key ids and statuses.

use anyhow::{anyhow, bail, Context, Result};
use libloading::Library;
use std::cell::RefCell;
use std::ffi::c_void;
use std::path::Path;
use std::rc::Rc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[repr(C)]
struct HostCb {
    ctx: *mut c_void,
    on_initialized: extern "C" fn(*mut c_void, bool),
    on_new_session: extern "C" fn(*mut c_void, u32, *const u8, u32),
    on_resolve: extern "C" fn(*mut c_void, u32),
    on_reject: extern "C" fn(*mut c_void, u32, u32, u32, *const u8, u32),
    on_message: extern "C" fn(*mut c_void, *const u8, u32, u32, *const u8, u32),
    on_key: extern "C" fn(*mut c_void, *const u8, u32, u32),
    set_timer: extern "C" fn(*mut c_void, i64, *mut c_void),
}

#[repr(C)]
pub struct Input<'a> {
    data: *const u8,
    data_size: u32,
    scheme: u32,
    key_id: *const u8,
    key_id_size: u32,
    iv: *const u8,
    iv_size: u32,
    subsamples: *const u32,
    num_subsamples: u32,
    crypt_byte_block: u32,
    skip_byte_block: u32,
    timestamp: i64,
    _p: std::marker::PhantomData<&'a ()>,
}

pub enum Scheme {
    Cenc,
    Cbcs { crypt: u32, skip: u32 },
}

/// One encrypted sample. `subsamples` is a flat list of (clear, cipher) pairs.
pub struct Sample<'a> {
    pub data: &'a [u8],
    pub key_id: &'a [u8],
    pub iv: &'a [u8],
    pub subsamples: &'a [u32],
    pub scheme: Scheme,
}

unsafe extern "C" {
    fn nf_cdm_create(create: *mut c_void, cb: HostCb, dir: *const i8) -> *mut c_void;
    fn nf_cdm_initialize(h: *mut c_void, distinctive: bool, persistent: bool);
    fn nf_cdm_set_server_cert(h: *mut c_void, pid: u32, d: *const u8, n: u32);
    fn nf_cdm_create_session(h: *mut c_void, pid: u32, d: *const u8, n: u32);
    fn nf_cdm_update_session(h: *mut c_void, pid: u32, s: *const u8, sn: u32, r: *const u8, rn: u32);
    fn nf_cdm_timer_expired(h: *mut c_void, ctx: *mut c_void);
    fn nf_cdm_decrypt(h: *mut c_void, i: *const Input, out: *mut u8, cap: u32, n: *mut u32) -> u32;
    fn nf_cdm_destroy(h: *mut c_void);
    fn nf_cdm_init_video(h: *mut c_void, codec: u32, profile: u32, w: i32, hh: i32, extra: *const u8, n: u32, scheme: u32) -> u32;
    fn nf_cdm_deinit_video(h: *mut c_void);
    fn nf_cdm_reset_decoder(h: *mut c_void, stream: u32);
    fn nf_cdm_decode(h: *mut c_void, i: *const Input, cb: extern "C" fn(*mut c_void, i64, u32, i32, i32, *const u8, *const u32, *const u32), ctx: *mut c_void) -> u32;
}

#[derive(Default)]
struct State {
    initialized: Option<bool>,
    new_session: Option<String>,
    resolved: Vec<u32>,
    rejected: Vec<(u32, String)>,
    messages: Vec<(u32, Vec<u8>)>,
    keys: Vec<(Vec<u8>, u32)>,
    timers: Vec<(Instant, usize)>,
}

type Shared = RefCell<State>;
fn st<'a>(ctx: *mut c_void) -> &'a Shared {
    unsafe { &*(ctx as *const Shared) }
}
fn bytes<'a>(p: *const u8, n: u32) -> &'a [u8] {
    if p.is_null() || n == 0 { &[] } else { unsafe { std::slice::from_raw_parts(p, n as usize) } }
}

extern "C" fn cb_init(c: *mut c_void, ok: bool) { st(c).borrow_mut().initialized = Some(ok); }
extern "C" fn cb_new(c: *mut c_void, _p: u32, s: *const u8, n: u32) {
    st(c).borrow_mut().new_session = Some(String::from_utf8_lossy(bytes(s, n)).into());
}
extern "C" fn cb_resolve(c: *mut c_void, p: u32) { st(c).borrow_mut().resolved.push(p); }
extern "C" fn cb_reject(c: *mut c_void, p: u32, e: u32, sys: u32, m: *const u8, n: u32) {
    let msg = format!("exception {e} system_code {sys}: {}", String::from_utf8_lossy(bytes(m, n)));
    st(c).borrow_mut().rejected.push((p, msg));
}
extern "C" fn cb_msg(c: *mut c_void, _s: *const u8, _sn: u32, t: u32, m: *const u8, n: u32) {
    st(c).borrow_mut().messages.push((t, bytes(m, n).to_vec()));
}
extern "C" fn cb_key(c: *mut c_void, k: *const u8, n: u32, status: u32) {
    let mut s = st(c).borrow_mut();
    let kid = bytes(k, n).to_vec();
    if std::env::var_os("NFPLAY_DEBUG").is_some() {
        eprintln!("[cdm] key {} status {status}", kid.iter().map(|b| format!("{b:02x}")).collect::<String>());
    }
    s.keys.retain(|(id, _)| *id != kid);
    s.keys.push((kid, status));
}
extern "C" fn cb_timer(c: *mut c_void, ms: i64, ctx: *mut c_void) {
    if std::env::var_os("NFPLAY_DEBUG").is_some() { eprintln!("[cdm] set_timer {ms} ms"); }
    let at = Instant::now() + Duration::from_millis(ms.max(0) as u64);
    st(c).borrow_mut().timers.push((at, ctx as usize));
}

pub struct Cdm {
    h: *mut c_void,
    state: Rc<Shared>,
    next_pid: u32,
    session: Option<String>,
}

/// The CDM library, loaded once and never unloaded.
/// Widevine starts internal threads during Initialize that keep running for
/// about 1 s, also after `Destroy`. `dlclose` would unmap their code and they
/// crash (SIGSEGV, DEF-CDM-EARLY-DESTROY). Chrome also keeps the CDM loaded
/// until the process exits.
static MODULE: Mutex<Option<(String, &'static Library)>> = Mutex::new(None);

fn module(path: &str) -> Result<&'static Library> {
    let mut m = MODULE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((p, lib)) = &*m {
        if p != path {
            bail!("CDM {p} is already loaded; cannot load {path}");
        }
        return Ok(lib);
    }
    let lib = unsafe { Library::new(path) }.with_context(|| format!("load {path}"))?;
    unsafe {
        let init: libloading::Symbol<unsafe extern "C" fn()> = lib.get(b"InitializeCdmModule_4")?;
        init();
    }
    let lib: &'static Library = Box::leak(Box::new(lib));
    *m = Some((path.to_string(), lib));
    Ok(lib)
}

pub const KEY_USABLE: u32 = 0;
pub const MSG_LICENSE_REQUEST: u32 = 0;
pub const MSG_INDIVIDUALIZATION: u32 = 3;

impl Cdm {
    pub fn load(path: &str, storage_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(storage_dir)?;
        let state: Rc<Shared> = Rc::new(RefCell::new(State::default()));
        unsafe {
            let lib = module(path)?;
            let create: libloading::Symbol<*mut c_void> = lib.get(b"CreateCdmInstance")?;
            let cb = HostCb {
                ctx: Rc::as_ptr(&state) as *mut c_void,
                on_initialized: cb_init,
                on_new_session: cb_new,
                on_resolve: cb_resolve,
                on_reject: cb_reject,
                on_message: cb_msg,
                on_key: cb_key,
                set_timer: cb_timer,
            };
            let dir = std::ffi::CString::new(storage_dir.to_string_lossy().as_bytes())?;
            let h = nf_cdm_create(*create, cb, dir.as_ptr());
            if h.is_null() {
                bail!("CreateCdmInstance returned null");
            }
            let mut c = Cdm { h, state, next_pid: 1, session: None };
            nf_cdm_initialize(c.h, true, true);
            c.wait(|s| s.initialized.is_some())?;
            if c.state.borrow().initialized != Some(true) {
                bail!("CDM Initialize failed");
            }
            Ok(c)
        }
    }

    /// Fire due timers until `done` holds or a timeout passes.
    fn wait(&mut self, done: impl Fn(&State) -> bool) -> Result<()> {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            if done(&self.state.borrow()) {
                return Ok(());
            }
            self.pump();
            if Instant::now() > end {
                bail!("CDM timeout");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn pump(&mut self) {
        let now = Instant::now();
        let due: Vec<usize> = {
            let mut s = self.state.borrow_mut();
            let (d, keep): (Vec<_>, Vec<_>) = s.timers.drain(..).partition(|(t, _)| *t <= now);
            s.timers = keep;
            d.into_iter().map(|(_, c)| c).collect()
        };
        for c in due {
            unsafe { nf_cdm_timer_expired(self.h, c as *mut c_void) };
        }
    }

    fn promise(&mut self, f: impl FnOnce(*mut c_void, u32)) -> Result<()> {
        let pid = self.next_pid;
        self.next_pid += 1;
        f(self.h, pid);
        self.wait(|s| s.resolved.contains(&pid) || s.rejected.iter().any(|(p, _)| *p == pid))?;
        if let Some((_, m)) = self.state.borrow().rejected.iter().find(|(p, _)| *p == pid) {
            bail!("CDM promise rejected: {m}");
        }
        Ok(())
    }

    pub fn set_server_certificate(&mut self, cert: &[u8]) -> Result<()> {
        self.promise(|h, pid| unsafe { nf_cdm_set_server_cert(h, pid, cert.as_ptr(), cert.len() as u32) })
    }

    /// Create a session from a Widevine PSSH box and return the license challenge.
    pub fn license_challenge(&mut self, pssh: &[u8]) -> Result<Vec<u8>> {
        let pid = self.next_pid;
        self.next_pid += 1;
        self.state.borrow_mut().messages.clear();
        unsafe { nf_cdm_create_session(self.h, pid, pssh.as_ptr(), pssh.len() as u32) };
        self.wait(|s| {
            s.rejected.iter().any(|(p, _)| *p == pid)
                || (s.new_session.is_some() && !s.messages.is_empty())
        })?;
        let s = self.state.borrow();
        if let Some((_, m)) = s.rejected.iter().find(|(p, _)| *p == pid) {
            bail!("CreateSession rejected: {m}");
        }
        self.session = s.new_session.clone();
        let (t, m) = s.messages.last().unwrap();
        if *t != MSG_LICENSE_REQUEST {
            bail!("unexpected CDM message type {t} (3 = individualization)");
        }
        Ok(m.clone())
    }

    pub fn update(&mut self, license: &[u8]) -> Result<()> {
        let sid = self.session.clone().ok_or_else(|| anyhow!("no session"))?;
        self.promise(|h, pid| unsafe {
            nf_cdm_update_session(h, pid, sid.as_ptr(), sid.len() as u32, license.as_ptr(), license.len() as u32)
        })
    }

    pub fn session_id(&self) -> Option<&str> {
        self.session.as_deref()
    }

    /// (key id, status) for every key the CDM reported.
    pub fn keys(&self) -> Vec<(Vec<u8>, u32)> {
        self.state.borrow().keys.clone()
    }

    /// Decrypt one sample into `out` (same length as the input).
    ///
    /// Like inputstream.adaptive, the CDM only receives cipher bytes with a
    /// single {0, n} subsample: for cenc all cipher ranges are concatenated
    /// into one block (CTR keystream is continuous across subsamples); for
    /// cbcs each cipher range is decrypted separately with the same IV.
    /// Passing clear bytes through the CDM makes it reject some samples (kNoKey).
    pub fn decrypt(&mut self, s: &Sample, ts: i64, out: &mut Vec<u8>) -> Result<()> {
        out.clear();
        out.extend_from_slice(s.data);
        let ranges: Vec<(usize, usize)> = if s.subsamples.is_empty() {
            vec![(0, s.data.len())]
        } else {
            let mut v = Vec::new();
            let mut p = 0usize;
            for pair in s.subsamples.chunks(2) {
                p += pair[0] as usize;
                let n = pair[1] as usize;
                if n > 0 { v.push((p, n)); }
                p += n;
            }
            if p != s.data.len() { bail!("subsamples cover {p} of {} bytes", s.data.len()); }
            v
        };
        match s.scheme {
            Scheme::Cenc => {
                let cipher: Vec<u8> = ranges.iter().flat_map(|&(p, n)| s.data[p..p + n].iter().copied()).collect();
                if cipher.is_empty() { return Ok(()); }
                let plain = self.decrypt_block(&cipher, s, 1, 0, 0, ts)?;
                let mut q = 0;
                for &(p, n) in &ranges {
                    out[p..p + n].copy_from_slice(&plain[q..q + n]);
                    q += n;
                }
            }
            Scheme::Cbcs { crypt, skip } => {
                for &(p, n) in &ranges {
                    let plain = self.decrypt_block(&s.data[p..p + n], s, 2, crypt, skip, ts)?;
                    out[p..p + n].copy_from_slice(&plain);
                }
            }
        }
        Ok(())
    }

    fn decrypt_block(&mut self, data: &[u8], s: &Sample, scheme: u32, crypt: u32, skip: u32, ts: i64) -> Result<Vec<u8>> {
        let subs = [0u32, data.len() as u32];
        let input = Input {
            data: data.as_ptr(),
            data_size: data.len() as u32,
            scheme,
            key_id: s.key_id.as_ptr(),
            key_id_size: s.key_id.len() as u32,
            iv: s.iv.as_ptr(),
            iv_size: s.iv.len() as u32,
            subsamples: subs.as_ptr(),
            num_subsamples: 1,
            crypt_byte_block: crypt,
            skip_byte_block: skip,
            timestamp: ts,
            _p: std::marker::PhantomData,
        };
        let mut buf = vec![0u8; data.len()];
        let mut n = 0u32;
        let rc = unsafe { nf_cdm_decrypt(self.h, &input, buf.as_mut_ptr(), buf.len() as u32, &mut n) };
        if rc != 0 {
            bail!("CDM Decrypt status {rc} (2 = no key)");
        }
        if n as usize != data.len() { bail!("CDM returned {n} bytes for {}", data.len()); }
        Ok(buf)
    }
}

/// CDM decoder stream (`cdm::StreamType`).
#[derive(Clone, Copy, Debug)]
pub enum StreamType {
    Audio = 0,
    Video = 1,
}

/// A decoded picture, packed I420 (Y, then U, then V; no padding).
pub struct VideoFrame {
    pub ts: i64,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

const FMT_I420: u32 = 2;
const FMT_YV12: u32 = 1;

extern "C" fn frame_cb(ctx: *mut c_void, ts: i64, fmt: u32, w: i32, h: i32, base: *const u8, offs: *const u32, strides: *const u32) {
    let slot = unsafe { &mut *(ctx as *mut Option<VideoFrame>) };
    let (w, h) = (w as usize, h as usize);
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let offs = unsafe { std::slice::from_raw_parts(offs, 3) };
    let strides = unsafe { std::slice::from_raw_parts(strides, 3) };
    // Output order is always Y, U, V; YV12 stores V before U.
    let order = if fmt == FMT_YV12 { [0, 2, 1] } else { [0, 1, 2] };
    let mut data = Vec::with_capacity(w * h + 2 * cw * ch);
    for &p in &order {
        let (pw, ph) = if p == 0 { (w, h) } else { (cw, ch) };
        for row in 0..ph {
            let start = offs[p] as usize + row * strides[p] as usize;
            data.extend_from_slice(unsafe { std::slice::from_raw_parts(base.add(start), pw) });
        }
    }
    if fmt != FMT_I420 && fmt != FMT_YV12 {
        eprintln!("[cdm] unexpected video format {fmt}");
    }
    *slot = Some(VideoFrame { ts, width: w as u32, height: h as u32, data });
}

impl Cdm {
    /// Configure the CDM's internal H.264 decoder (avcC as extra data).
    pub fn init_video_h264(&mut self, width: u32, height: u32, avcc: &[u8], cbcs: bool) -> Result<()> {
        let profile = match avcc.get(1) {
            Some(66) => 2,
            Some(77) => 3,
            Some(88) => 4,
            Some(100) => 5,
            _ => 1,
        };
        let rc = unsafe {
            nf_cdm_init_video(self.h, 2, profile, width as i32, height as i32, avcc.as_ptr(), avcc.len() as u32, if cbcs { 2 } else { 1 })
        };
        if rc != 0 { bail!("InitializeVideoDecoder status {rc}"); }
        Ok(())
    }

    pub fn deinit_video(&mut self) {
        unsafe { nf_cdm_deinit_video(self.h) };
    }

    /// `ResetDecoder`: drop the frames and input queued in the decoder (seek, decode error).
    /// The decoder stays configured; the next sample must start at a key frame.
    pub fn reset_decoder(&mut self, stream: StreamType) {
        unsafe { nf_cdm_reset_decoder(self.h, stream as u32) };
    }

    /// Decrypt + decode one sample inside the CDM. `None` flushes the decoder.
    /// Returns a frame when the decoder produced one.
    pub fn decode(&mut self, s: Option<&Sample>, ts: i64) -> Result<Option<VideoFrame>> {
        let mut slot: Option<VideoFrame> = None;
        let empty: [u8; 0] = [];
        let (scheme, crypt, skip) = match s.map(|s| &s.scheme) {
            Some(Scheme::Cbcs { crypt, skip }) => (2, *crypt, *skip),
            Some(Scheme::Cenc) => (1, 0, 0),
            None => (0, 0, 0),
        };
        let input = match s {
            Some(s) => Input {
                data: s.data.as_ptr(),
                data_size: s.data.len() as u32,
                scheme: if s.iv.is_empty() { 0 } else { scheme },
                key_id: s.key_id.as_ptr(),
                key_id_size: s.key_id.len() as u32,
                iv: s.iv.as_ptr(),
                iv_size: s.iv.len() as u32,
                subsamples: s.subsamples.as_ptr(),
                num_subsamples: (s.subsamples.len() / 2) as u32,
                crypt_byte_block: crypt,
                skip_byte_block: skip,
                timestamp: ts,
                _p: std::marker::PhantomData,
            },
            None => Input {
                data: std::ptr::null(), data_size: 0, scheme: 0, key_id: empty.as_ptr(), key_id_size: 0,
                iv: empty.as_ptr(), iv_size: 0, subsamples: std::ptr::null(), num_subsamples: 0,
                crypt_byte_block: 0, skip_byte_block: 0, timestamp: 0, _p: std::marker::PhantomData,
            },
        };
        let rc = unsafe { nf_cdm_decode(self.h, &input, frame_cb, &mut slot as *mut _ as *mut c_void) };
        match rc {
            0 => Ok(slot),
            1 => Ok(None), // kNeedMoreData
            _ => bail!("DecryptAndDecodeFrame status {rc} (2 = no key, 5 = decode error)"),
        }
    }
}

impl Drop for Cdm {
    fn drop(&mut self) {
        unsafe { nf_cdm_destroy(self.h) };
    }
}
