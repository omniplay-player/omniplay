//! Safe-ish wrapper over the Widevine CDM through the C++ shim (cdm/shim.cpp).
//! A `Cdm` belongs to one thread (the owner). The promise calls run on a short-lived thread
//! while the owner waits for them, so only one thread uses the CDM at a time (see `call`).
//! Content keys never leave the CDM; we only get key ids and statuses.
//!
//! Time limit (REQ-PLAY-086): the 4 promise calls (set service certificate, create session,
//! update, close session) end within `CALL_LIMIT`, also when the CDM call itself does not
//! return. The call runs on a short-lived thread while the owner thread waits for it; the owner
//! does not use the CDM until the call has returned, so the CDM is never used by 2 threads at
//! once. After a timeout the instance is not used again (`dead`), and `Drop` does not destroy
//! it, because the CDM can still be inside the call.
//!
//! Sessions: a `Cdm` can have several open sessions (`open_session`), for services with one
//! license per key. The CDM finds the key of a sample by its key id, so the keys of all open
//! sessions can be used. `license_challenge`, `update`, `update_service_certificate` and
//! `close_session` act on the session opened last. Session ids are never printed.

use anyhow::{anyhow, bail, Context, Result};
use libloading::Library;
use std::ffi::c_void;
use std::path::Path;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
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
    on_expiry: extern "C" fn(*mut c_void, f64),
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

/// The functions of `cdm/shim.cpp`. Windows does not build it (REQ-XPL-030): there each one is
/// a stub that is never called, because `Cdm::load` returns `NoCdm` before any call.
macro_rules! shim {
    ($(fn $name:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)?;)*) => {
        #[cfg(not(windows))]
        unsafe extern "C" {
            $(fn $name($($arg: $ty),*) $(-> $ret)?;)*
        }
        $(
            #[cfg(windows)]
            unsafe extern "C" fn $name($(_: $ty),*) $(-> $ret)? {
                unreachable!("no CDM instance without the CDM path (REQ-XPL-030)")
            }
        )*
    };
}

shim! {
    fn nf_cdm_create(create: *mut c_void, cb: HostCb, dir: *const i8) -> *mut c_void;
    fn nf_cdm_initialize(h: *mut c_void, distinctive: bool, persistent: bool);
    fn nf_cdm_set_server_cert(h: *mut c_void, pid: u32, d: *const u8, n: u32);
    fn nf_cdm_create_session(h: *mut c_void, pid: u32, d: *const u8, n: u32);
    fn nf_cdm_update_session(h: *mut c_void, pid: u32, s: *const u8, sn: u32, r: *const u8, rn: u32);
    fn nf_cdm_close_session(h: *mut c_void, pid: u32, s: *const u8, sn: u32);
    fn nf_cdm_timer_expired(h: *mut c_void, ctx: *mut c_void);
    fn nf_cdm_decrypt(h: *mut c_void, i: *const Input, out: *mut u8, cap: u32, n: *mut u32) -> u32;
    fn nf_cdm_destroy(h: *mut c_void);
    fn nf_cdm_init_video(h: *mut c_void, codec: u32, profile: u32, w: i32, hh: i32, extra: *const u8, n: u32, scheme: u32) -> u32;
    fn nf_cdm_deinit_video(h: *mut c_void);
    fn nf_cdm_reset_decoder(h: *mut c_void, stream: u32);
    fn nf_cdm_decode(h: *mut c_void, i: *const Input, cb: extern "C" fn(*mut c_void, i64, u32, i32, i32, *const u8, *const u32, *const u32), ctx: *mut c_void) -> u32;
}

/// The shim functions of the promise calls and timers. Unit tests use a fake CDM instead.
struct Api {
    set_server_cert: unsafe extern "C" fn(*mut c_void, u32, *const u8, u32),
    create_session: unsafe extern "C" fn(*mut c_void, u32, *const u8, u32),
    update_session: unsafe extern "C" fn(*mut c_void, u32, *const u8, u32, *const u8, u32),
    close_session: unsafe extern "C" fn(*mut c_void, u32, *const u8, u32),
    timer_expired: unsafe extern "C" fn(*mut c_void, *mut c_void),
    destroy: unsafe extern "C" fn(*mut c_void),
}

static SHIM: Api = Api {
    set_server_cert: nf_cdm_set_server_cert,
    create_session: nf_cdm_create_session,
    update_session: nf_cdm_update_session,
    close_session: nf_cdm_close_session,
    timer_expired: nf_cdm_timer_expired,
    destroy: nf_cdm_destroy,
};

/// Time limit of one promise call: the call and its promise together (REQ-PLAY-086).
pub const CALL_LIMIT: Duration = Duration::from_secs(10);

#[derive(Default)]
struct State {
    initialized: Option<bool>,
    new_session: Option<String>,
    resolved: Vec<u32>,
    rejected: Vec<(u32, String)>,
    /// Session messages: (session id, message type, message).
    messages: Vec<(String, u32, Vec<u8>)>,
    keys: Vec<(Vec<u8>, u32)>,
    timers: Vec<(Instant, usize)>,
    /// `OnExpirationChange`: the license expiry in Unix seconds (`expiry_of`).
    expiry: Option<f64>,
}

impl State {
    /// The last message of session `sid`. Another open session can send messages too.
    fn message_of(&self, sid: &str) -> Option<(u32, &Vec<u8>)> {
        self.messages.iter().rev().find(|(s, ..)| s == sid).map(|(_, t, m)| (*t, m))
    }
}

/// Written by the callbacks, which can run on the thread of a promise call.
type Shared = Mutex<State>;
/// The state behind a callback's `ctx`. The `'static` is not checked by the compiler. It holds
/// because `ctx` points into the `Arc<Shared>` of a `Cdm`, which lives as long as the CDM
/// instance (a dead instance keeps it for the rest of the process, see `Drop`), and a callback
/// uses the guard only while it runs.
fn st(ctx: *mut c_void) -> MutexGuard<'static, State> {
    lock(unsafe { &*(ctx as *const Shared) })
}
fn lock(s: &Shared) -> MutexGuard<'_, State> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}
fn bytes<'a>(p: *const u8, n: u32) -> &'a [u8] {
    if p.is_null() || n == 0 { &[] } else { unsafe { std::slice::from_raw_parts(p, n as usize) } }
}

extern "C" fn cb_init(c: *mut c_void, ok: bool) { st(c).initialized = Some(ok); }
extern "C" fn cb_new(c: *mut c_void, _p: u32, s: *const u8, n: u32) {
    st(c).new_session = Some(String::from_utf8_lossy(bytes(s, n)).into());
}
extern "C" fn cb_resolve(c: *mut c_void, p: u32) { st(c).resolved.push(p); }
extern "C" fn cb_reject(c: *mut c_void, p: u32, e: u32, sys: u32, m: *const u8, n: u32) {
    let msg = format!("exception {e} system_code {sys}: {}", String::from_utf8_lossy(bytes(m, n)));
    st(c).rejected.push((p, msg));
}
extern "C" fn cb_msg(c: *mut c_void, s: *const u8, sn: u32, t: u32, m: *const u8, n: u32) {
    let sid = String::from_utf8_lossy(bytes(s, sn)).into();
    st(c).messages.push((sid, t, bytes(m, n).to_vec()));
}
extern "C" fn cb_key(c: *mut c_void, k: *const u8, n: u32, status: u32) {
    let mut s = st(c);
    let kid = bytes(k, n).to_vec();
    if std::env::var_os("NFPLAY_DEBUG").is_some() {
        eprintln!("[cdm] key {} status {status}", kid.iter().map(|b| format!("{b:02x}")).collect::<String>());
    }
    s.keys.retain(|(id, _)| *id != kid);
    s.keys.push((kid, status));
}
/// `OnExpirationChange` time (Unix seconds) as a license expiry: 0, a negative or a non-finite
/// value means no expiry (the CDM gives 0 for a license without a limit).
fn expiry_of(t: f64) -> Option<f64> {
    (t.is_finite() && t > 0.0).then_some(t)
}
extern "C" fn cb_expiry(c: *mut c_void, t: f64) {
    st(c).expiry = expiry_of(t);
}
extern "C" fn cb_timer(c: *mut c_void, ms: i64, ctx: *mut c_void) {
    if std::env::var_os("NFPLAY_DEBUG").is_some() { eprintln!("[cdm] set_timer {ms} ms"); }
    let at = Instant::now() + Duration::from_millis(ms.max(0) as u64);
    st(c).timers.push((at, ctx as usize));
}

/// One open CDM session. Only `Cdm` makes it; the id itself is not printed (`Debug`).
#[derive(Clone, PartialEq, Eq)]
pub struct SessionId(String);

impl std::fmt::Debug for SessionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionId(..)")
    }
}

struct Session {
    id: SessionId,
    /// The session waits for a service certificate: `CloseSession` never completes on it.
    needs_cert: bool,
}

pub struct Cdm {
    h: *mut c_void,
    api: &'static Api,
    state: Arc<Shared>,
    next_pid: u32,
    /// The open sessions, in the order they were opened.
    sessions: Vec<Session>,
    /// The session opened last. None after it is closed, also when others are still open.
    last: Option<SessionId>,
    /// A CDM call or promise passed `CALL_LIMIT`: the instance is not used again.
    dead: bool,
    /// A CDM call has not returned: the CDM is still in use by its `cdm-call` thread.
    in_call: bool,
}

/// `license_challenge` error: the CDM is in privacy mode and asks for a service certificate
/// (Widevine `SignedMessage` type 4) instead of a license. `.0` is the request for the license
/// server. Give the server's answer to `update_service_certificate` (same session).
#[derive(Debug)]
pub struct ServiceCertificateRequest(pub Vec<u8>);

impl std::fmt::Display for ServiceCertificateRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CDM asks for a service certificate (privacy mode)")
    }
}

impl std::error::Error for ServiceCertificateRequest {}

/// The CDM's service certificate request: a `SignedMessage` of type 4 with no body.
pub const SERVICE_CERT_REQUEST: [u8; 2] = [0x08, 0x04];

/// Error unless `cert` starts like a `SignedDrmCertificate` (field 1, bytes: `0x0a`). The
/// message names the kind of input and its length only, never its content (lead decision 76).
fn check_service_certificate(cert: &[u8]) -> Result<()> {
    let n = cert.len();
    match cert.first() {
        Some(0x0a) => Ok(()),
        None => bail!("service certificate format: empty (need SignedDrmCertificate)"),
        Some(0x08) => {
            // Field 1 as a varint: a `SignedMessage` and its type.
            let mut t = 0u64;
            let mut kind = None;
            for (i, b) in cert[1..].iter().take(10).enumerate() {
                t |= u64::from(b & 0x7f) << (7 * i);
                if b & 0x80 == 0 {
                    kind = Some(t);
                    break;
                }
            }
            match kind {
                Some(t) => bail!("service certificate format: SignedMessage type {t}, {n} bytes (need field 2)"),
                None => bail!("service certificate format: SignedMessage, {n} bytes (need field 2)"),
            }
        }
        Some(b) => bail!("service certificate format: first byte 0x{b:02x}, {n} bytes (need SignedDrmCertificate)"),
    }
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

/// `Cdm::load` for the commands other than `browse`: in a build without the CDM path
/// (`NoCdm`), the 1 error line and exit 1, as before (REQ-XPL-030).
pub fn load_or_exit(path: &str, storage_dir: &Path) -> Result<Cdm> {
    Cdm::load(path, storage_dir).inspect_err(exit_if_no_cdm)
}

/// The commands other than `browse`: end with the 1 error line and exit 1 on `NoCdm`.
pub fn exit_if_no_cdm(e: &anyhow::Error) {
    if crate::platform::windows::is_no_cdm(e) {
        crate::platform::windows::no_cdm();
    }
}

/// The CDM check before an engine start of a command other than `browse` (REQ-XPL-030): a
/// source whose license provider does not say clear always takes the CDM path
/// (`engine::clear_path`), so without the CDM path (`available` false: Windows) the command
/// ends with the 1 error line and exit 1 before any download, as before.
pub fn check_or_exit(content: &crate::nfsource::Source) {
    if let Err(e) = check(content, AVAILABLE) {
        exit_if_no_cdm(&e.into());
    }
}

/// Whether this build has the Widevine CDM path: not on Windows (REQ-XPL-030).
pub const AVAILABLE: bool = cfg!(not(windows));

/// `NoCdm` when `content` needs the CDM (its provider does not say clear) and `available` is false.
pub fn check(content: &crate::nfsource::Source, available: bool) -> std::result::Result<(), crate::platform::windows::NoCdm> {
    if available || content.license.clear_manifest() {
        Ok(())
    } else {
        Err(crate::platform::windows::NoCdm)
    }
}

/// The playback error of a failed `Cdm::load` (the engine's CDM thread): in `browse` it shows
/// on the error screen of the player. `NoCdm` (Windows): the platform text (UX-WIN-CDM-ERROR,
/// REQ-XPL-030 (7a)); else the text as before.
pub fn load_failed(e: &anyhow::Error) -> String {
    if crate::platform::windows::is_no_cdm(e) {
        crate::platform::windows::NO_CDM_SCREEN.to_string()
    } else {
        format!("無法載入 CDM，已停止播放（{e:#}）。請確認已安裝 Chrome。")
    }
}

pub const KEY_USABLE: u32 = 0;
pub const MSG_LICENSE_REQUEST: u32 = 0;
pub const MSG_INDIVIDUALIZATION: u32 = 3;

impl Cdm {
    #[cfg_attr(windows, allow(unreachable_code, unused_variables))]
    pub fn load(path: &str, storage_dir: &Path) -> Result<Self> {
        // Windows: no Widevine CDM path (REQ-XPL-030), no libav (decision 54). The error, not an
        // exit: `browse` shows it and goes on (UX-WIN-CDM-ERROR), the other commands end
        // (`load_or_exit`).
        #[cfg(windows)]
        return Err(crate::platform::windows::NoCdm.into());
        std::fs::create_dir_all(storage_dir)?;
        let state: Arc<Shared> = Arc::new(Mutex::new(State::default()));
        unsafe {
            let lib = module(path)?;
            let create: libloading::Symbol<*mut c_void> = lib.get(b"CreateCdmInstance")?;
            let cb = HostCb {
                ctx: Arc::as_ptr(&state) as *mut c_void,
                on_initialized: cb_init,
                on_new_session: cb_new,
                on_resolve: cb_resolve,
                on_reject: cb_reject,
                on_message: cb_msg,
                on_key: cb_key,
                set_timer: cb_timer,
                on_expiry: cb_expiry,
            };
            let dir = std::ffi::CString::new(storage_dir.to_string_lossy().as_bytes())?;
            let h = nf_cdm_create(*create, cb, dir.as_ptr());
            if h.is_null() {
                bail!("CreateCdmInstance returned null");
            }
            let mut c = Cdm { h, api: &SHIM, state, next_pid: 1, sessions: Vec::new(), last: None, dead: false, in_call: false };
            nf_cdm_initialize(c.h, true, true);
            c.wait(Instant::now() + CALL_LIMIT, |s| s.initialized.is_some())?;
            if lock(&c.state).initialized != Some(true) {
                bail!("CDM Initialize failed");
            }
            Ok(c)
        }
    }

    /// Error when an earlier call passed the time limit.
    fn alive(&self) -> Result<()> {
        if self.dead {
            bail!("CDM timeout earlier: this CDM instance is not used again");
        }
        Ok(())
    }

    /// Fire due timers until `done` holds; `CDM timeout` after `end`.
    fn wait(&mut self, end: Instant, done: impl Fn(&State) -> bool) -> Result<()> {
        loop {
            if done(&lock(&self.state)) {
                return Ok(());
            }
            self.pump();
            if Instant::now() > end {
                self.dead = true;
                bail!("CDM timeout");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn pump(&mut self) {
        if self.dead {
            return;
        }
        let now = Instant::now();
        let due: Vec<usize> = {
            let mut s = lock(&self.state);
            let (d, keep): (Vec<_>, Vec<_>) = s.timers.drain(..).partition(|(t, _)| *t <= now);
            s.timers = keep;
            d.into_iter().map(|(_, c)| c).collect()
        };
        for c in due {
            unsafe { (self.api.timer_expired)(self.h, c as *mut c_void) };
        }
    }

    /// Run the CDM call `f(api, handle)` on its own thread and wait until it returns, at the
    /// latest until `end`. When it has not returned, this instance is dead: the thread keeps
    /// the call, and nothing else uses the CDM.
    fn call(&mut self, end: Instant, f: impl FnOnce(&'static Api, *mut c_void) + Send + 'static) -> Result<()> {
        self.alive()?;
        // SAFETY: the CDM handle goes to the `cdm-call` thread as a plain address. Only one
        // thread uses the CDM at a time: this (owner) thread makes no CDM call and fires no
        // `TimerExpired` (`pump`) from here until `recv_timeout` has seen the call return.
        // When it has not returned in time, `dead` is set before this returns, and a dead
        // instance makes no CDM call again (`alive`, `pump`, `Drop`). The host callbacks run
        // on the `cdm-call` thread and write `state`, a `Mutex`: the owner reads it only
        // through the same `Mutex` (`wait`, after the call has returned or the limit passed).
        let (api, h) = (self.api, self.h as usize);
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new().name("cdm-call".into()).spawn(move || {
            f(api, h as *mut c_void);
            let _ = tx.send(());
        })?;
        match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok(()) => Ok(()),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.dead = true;
                self.in_call = true;
                bail!("CDM timeout")
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                self.dead = true;
                bail!("CDM call thread ended without returning")
            }
        }
    }

    /// One promise call with the time limit: `f(api, handle, promise id)`.
    fn promise(&mut self, f: impl FnOnce(&'static Api, *mut c_void, u32) + Send + 'static) -> Result<()> {
        self.promise_until(Instant::now() + CALL_LIMIT, f)
    }

    /// `promise` that ends at `end`.
    fn promise_until(&mut self, end: Instant, f: impl FnOnce(&'static Api, *mut c_void, u32) + Send + 'static) -> Result<()> {
        let pid = self.next_pid;
        self.next_pid += 1;
        self.call(end, move |api, h| f(api, h, pid))?;
        self.wait(end, |s| s.resolved.contains(&pid) || s.rejected.iter().any(|(p, _)| *p == pid))?;
        if let Some((_, m)) = lock(&self.state).rejected.iter().find(|(p, _)| *p == pid) {
            bail!("CDM promise rejected: {m}");
        }
        Ok(())
    }

    /// Install a service certificate: a `SignedDrmCertificate` (first byte `0x0a`). Any other
    /// input, for example a whole `SignedMessage`, is an error and does not reach the CDM.
    pub fn set_server_certificate(&mut self, cert: &[u8]) -> Result<()> {
        self.alive()?;
        check_service_certificate(cert)?;
        let d = cert.to_vec();
        self.promise(move |api, h, pid| unsafe { (api.set_server_cert)(h, pid, d.as_ptr(), d.len() as u32) })
    }

    /// Create a session from a Widevine PSSH box and return the license challenge.
    /// Privacy mode: the error is a `ServiceCertificateRequest` (find it with `downcast_ref`).
    /// Sessions that are already open stay open (`close_all`).
    pub fn license_challenge(&mut self, pssh: &[u8]) -> Result<Vec<u8>> {
        self.open_session(pssh).map(|(_, challenge)| challenge)
    }

    /// Open one more session from a Widevine PSSH box; returns it and its license challenge.
    /// The other open sessions do not change. Privacy mode: the error is a
    /// `ServiceCertificateRequest`; the session is open then, see `last_session`.
    pub fn open_session(&mut self, pssh: &[u8]) -> Result<(SessionId, Vec<u8>)> {
        self.alive()?;
        let end = Instant::now() + CALL_LIMIT;
        let pid = self.next_pid;
        self.next_pid += 1;
        {
            let mut s = lock(&self.state);
            s.messages.clear();
            s.new_session = None;
        }
        let d = pssh.to_vec();
        self.call(end, move |api, h| unsafe { (api.create_session)(h, pid, d.as_ptr(), d.len() as u32) })?;
        self.wait(end, |s| {
            s.rejected.iter().any(|(p, _)| *p == pid)
                || s.new_session.as_deref().is_some_and(|sid| s.message_of(sid).is_some())
        })?;
        let s = lock(&self.state);
        if let Some((_, m)) = s.rejected.iter().find(|(p, _)| *p == pid) {
            bail!("CreateSession rejected: {m}");
        }
        let id = SessionId(s.new_session.clone().unwrap());
        let (t, m) = s.message_of(&id.0).unwrap();
        let needs_cert = *m == SERVICE_CERT_REQUEST;
        self.sessions.push(Session { id: id.clone(), needs_cert });
        self.last = Some(id.clone());
        eprintln!("[cdm] session opened n={} (message type {t}, {} bytes)", self.sessions.len(), m.len());
        if needs_cert {
            return Err(ServiceCertificateRequest(m.clone()).into());
        }
        if t != MSG_LICENSE_REQUEST {
            bail!("unexpected CDM message type {t} (3 = individualization)");
        }
        Ok((id, m.clone()))
    }

    /// Give a license to the session opened last.
    pub fn update(&mut self, license: &[u8]) -> Result<()> {
        self.alive()?;
        let id = self.last_or_err()?;
        self.update_session(&id, license)
    }

    /// Give a license to session `id`.
    pub fn update_session(&mut self, id: &SessionId, license: &[u8]) -> Result<()> {
        self.update_until(Instant::now() + CALL_LIMIT, id, license)
    }

    fn update_until(&mut self, end: Instant, id: &SessionId, msg: &[u8]) -> Result<()> {
        self.alive()?;
        let i = self.position(id)?;
        let (sid, d) = (id.0.clone(), msg.to_vec());
        self.promise_until(end, move |api, h, pid| unsafe {
            (api.update_session)(h, pid, sid.as_ptr(), sid.len() as u32, d.as_ptr(), d.len() as u32)
        })?;
        self.sessions[i].needs_cert = false;
        Ok(())
    }

    /// The session opened last, while it is open.
    pub fn last_session(&self) -> Option<SessionId> {
        self.last.clone()
    }

    fn last_or_err(&self) -> Result<SessionId> {
        self.last_session().ok_or_else(|| anyhow!("no session"))
    }

    fn position(&self, id: &SessionId) -> Result<usize> {
        self.sessions.iter().position(|s| s.id == *id).ok_or_else(|| anyhow!("session is not open"))
    }

    /// Privacy mode, as in EME: give the license server's answer to the
    /// `ServiceCertificateRequest` (the whole `SignedMessage`) to the same session with
    /// `UpdateSession`. The CDM installs the certificate and asks for the license on that
    /// session: returns this license challenge. One time limit for the update and the message.
    /// (`CloseSession` on a session that waits for a service certificate never completes.)
    pub fn update_service_certificate(&mut self, answer: &[u8]) -> Result<Vec<u8>> {
        let end = Instant::now() + CALL_LIMIT;
        lock(&self.state).messages.clear();
        self.alive()?;
        let id = self.last_or_err()?;
        self.update_until(end, &id, answer)?;
        self.wait(end, |s| s.message_of(&id.0).is_some())?;
        let i = self.position(&id)?;
        let s = lock(&self.state);
        let (t, m) = s.message_of(&id.0).unwrap();
        eprintln!("[cdm] service certificate installed; session message type {t}, {} bytes", m.len());
        if *m == SERVICE_CERT_REQUEST {
            self.sessions[i].needs_cert = true;
            bail!("CDM asks for a service certificate again (answer {} bytes not accepted)", answer.len());
        }
        if t != MSG_LICENSE_REQUEST {
            bail!("unexpected CDM message type {t} (3 = individualization)");
        }
        Ok(m.clone())
    }

    /// Close the session opened last (`CloseSession`). Afterwards there is no last session, but
    /// sessions opened before it stay open (`close_all`).
    pub fn close_session(&mut self) -> Result<()> {
        self.alive()?;
        let id = self.last_or_err()?;
        self.close_session_id(&id)
    }

    /// Close only session `id`. It is not tried again, also when closing fails.
    pub fn close_session_id(&mut self, id: &SessionId) -> Result<()> {
        self.alive()?;
        let i = self.position(id)?;
        let sid = self.sessions.remove(i).id.0;
        if self.last.as_ref() == Some(id) {
            self.last = None;
        }
        self.promise(move |api, h, pid| unsafe { (api.close_session)(h, pid, sid.as_ptr(), sid.len() as u32) })?;
        eprintln!("[cdm] session closed n={}", self.sessions.len());
        Ok(())
    }

    /// Close all open sessions in the order they were opened; returns how many were closed.
    /// When one fails, the others are still closed and the first error is returned. Each close
    /// has its own `CALL_LIMIT`. `Drop` does not call this: it only destroys the instance, which
    /// ends its sessions. Two cases send no `CloseSession`:
    /// - a session that waits for a service certificate: the call would never complete;
    /// - the sessions after a close call that did not return: the CDM is still in that call, and
    ///   only one thread can use it.
    pub fn close_all(&mut self) -> Result<usize> {
        self.alive()?;
        let ids: Vec<SessionId> = self.sessions.iter().filter(|s| !s.needs_cert).map(|s| s.id.clone()).collect();
        let (mut closed, mut first, mut timed_out) = (0, None, false);
        for id in &ids {
            match self.close_session_id(id) {
                Ok(()) => closed += 1,
                Err(e) if self.in_call => {
                    first.get_or_insert(e.context("CloseSession did not return: the other sessions are not closed"));
                    break;
                }
                Err(e) => {
                    let e = if self.dead { e.context("CloseSession returned without an answer") } else { e };
                    first.get_or_insert(e);
                    // Only the promise is late: the call has returned, so the CDM can take the
                    // next close. The instance is dead again after the loop.
                    timed_out |= std::mem::take(&mut self.dead);
                }
            }
        }
        self.dead |= timed_out;
        first.map_or(Ok(closed), Err)
    }

    /// The id of the session opened last, for the license protocol of a service. Do not print it.
    pub fn session_id(&self) -> Option<&str> {
        self.last.as_ref().map(|s| s.0.as_str())
    }

    /// Expiry of the license in Unix seconds, as the CDM reported it (`OnExpirationChange`).
    /// None: no report yet, or no expiry (0 or not finite). Only the time: no key data.
    pub fn expiry(&self) -> Option<f64> {
        lock(&self.state).expiry
    }

    /// (key id, status) for every key the CDM reported.
    pub fn keys(&self) -> Vec<(Vec<u8>, u32)> {
        lock(&self.state).keys.clone()
    }

    /// Decrypt one sample into `out` (same length as the input).
    ///
    /// Like inputstream.adaptive, the CDM only receives cipher bytes with a
    /// single {0, n} subsample: for cenc all cipher ranges are concatenated
    /// into one block (CTR keystream is continuous across subsamples); for
    /// cbcs each cipher range is decrypted separately with the same IV.
    /// Passing clear bytes through the CDM makes it reject some samples (kNoKey).
    pub fn decrypt(&mut self, s: &Sample, ts: i64, out: &mut Vec<u8>) -> Result<()> {
        self.alive()?;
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
            return Err(Status { call: "CDM Decrypt", code: rc, hint: "2 = no key" }.into());
        }
        if n as usize != data.len() { bail!("CDM returned {n} bytes for {}", data.len()); }
        Ok(buf)
    }
}

// ---- license exchange with a license server (lead decision 77 and its addition) ----

/// Byte counts of one `license_exchange` (no content).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exchange {
    /// Service certificate, when the CDM asked for one (privacy mode).
    pub cert: Option<usize>,
    pub challenge: usize,
    pub license: usize,
}

/// Request and install a license for `pssh` on one session. `post` sends one CDM message to
/// the license server and returns its answer (a raw Widevine message, no wrapper).
/// CDM privacy mode, as in EME: when the first message is the service certificate request
/// (`ServiceCertificateRequest`), it goes to the same server through `post`, and the answer goes
/// to the same session (`update_service_certificate`), which then asks for the license.
/// Error when the CDM reports no usable key after `update`. Used by the test content and by
/// the services whose license server takes the raw challenge (Disney+).
pub fn license_exchange(c: &mut Cdm, pssh: &[u8], post: &mut dyn FnMut(&[u8]) -> Result<Vec<u8>>) -> Result<Exchange> {
    let mut cert = None;
    let ch = match c.license_challenge(pssh) {
        Ok(ch) => ch,
        Err(e) => {
            let Some(ServiceCertificateRequest(req)) = e.downcast_ref() else { return Err(e) };
            let resp = post(req)?;
            eprintln!("[cdm] service certificate {} bytes to the same session (privacy mode)", resp.len());
            cert = Some(resp.len());
            c.update_service_certificate(&resp)?
        }
    };
    let lic = post(&ch)?;
    c.update(&lic)?;
    usable(&c.keys(), lic.len())?;
    Ok(Exchange { cert, challenge: ch.len(), license: lic.len() })
}

/// Error when no key in `keys` is usable. `n`: license length, for the message.
pub fn usable(keys: &[(Vec<u8>, u32)], n: usize) -> Result<()> {
    if keys.iter().any(|(_, st)| *st == KEY_USABLE) {
        return Ok(());
    }
    bail!("license has no usable key ({n} bytes, {} keys)", keys.len())
}

/// `cdm::Status` 2: the license has no usable key for the sample (expired, or not in it).
pub const STATUS_NO_KEY: u32 = 2;

/// A `Decrypt` or `DecryptAndDecodeFrame` call returned a status other than success.
#[derive(Debug)]
pub struct Status {
    pub call: &'static str,
    pub code: u32,
    hint: &'static str,
}

impl Status {
    /// Status 2 (no key), made up: the `no-key` test injection (`NFVIEW_INJECT_EXPIRED`).
    pub fn injected_no_key() -> Self {
        Status { call: "DecryptAndDecodeFrame (injected)", code: STATUS_NO_KEY, hint: "2 = no key" }
    }
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} status {} ({})", self.call, self.code, self.hint)
    }
}

impl std::error::Error for Status {}

/// `e` (or an error under it) is a CDM status 2 (no key).
pub fn is_no_key(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.downcast_ref::<Status>().is_some_and(|s| s.code == STATUS_NO_KEY))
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
        self.alive()?;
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
        if self.dead {
            return;
        }
        unsafe { nf_cdm_deinit_video(self.h) };
    }

    /// `ResetDecoder`: drop the frames and input queued in the decoder (seek, decode error).
    /// The decoder stays configured; the next sample must start at a key frame.
    pub fn reset_decoder(&mut self, stream: StreamType) {
        if self.dead {
            return;
        }
        unsafe { nf_cdm_reset_decoder(self.h, stream as u32) };
    }

    /// Decrypt + decode one sample inside the CDM. `None` flushes the decoder.
    /// Returns a frame when the decoder produced one.
    pub fn decode(&mut self, s: Option<&Sample>, ts: i64) -> Result<Option<VideoFrame>> {
        self.alive()?;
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
            _ => Err(Status { call: "DecryptAndDecodeFrame", code: rc, hint: "2 = no key, 5 = decode error" }.into()),
        }
    }
}

impl Drop for Cdm {
    fn drop(&mut self) {
        if self.dead {
            // The CDM can still be inside a call, and call back later: keep the instance and
            // the callback state (`ctx`) for the rest of the process.
            std::mem::forget(self.state.clone());
            return;
        }
        unsafe { (self.api.destroy)(self.h) };
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// UX-WIN-CDM-ERROR: the playback error text of a failed load, and the check before an
    /// engine start of the commands other than browse.
    #[test]
    fn no_cdm_text_and_check() {
        use crate::platform::windows::{NoCdm, NO_CDM_SCREEN};
        assert_eq!(load_failed(&anyhow::Error::new(NoCdm)), NO_CDM_SCREEN);
        assert_eq!(load_failed(&anyhow!("no such file")), "無法載入 CDM，已停止播放（no such file）。請確認已安裝 Chrome。", "Linux text unchanged");
        #[cfg(not(windows))]
        const { assert!(AVAILABLE, "Linux has the CDM path") };
        let enc = crate::testcontent::sintel().source();
        assert_eq!(check(&enc, true), Ok(()));
        assert_eq!(check(&enc, false), Err(NoCdm), "encrypted content without the CDM path");
        let clear = crate::nfsource::Source { license: Box::new(Clear), ..crate::testcontent::sintel().source() };
        assert_eq!(check(&clear, false), Ok(()), "a clear manifest: the engine decides on its init segments");
    }

    struct Clear;
    impl crate::nfsource::LicenseProvider for Clear {
        fn license(&mut self, _: &mut Cdm, _: &[u8]) -> Result<()> {
            Ok(())
        }
        fn release(&mut self) -> bool {
            true
        }
        fn clear_manifest(&self) -> bool {
            true
        }
    }

    /// Fake CDM calls that come back after 60 s (REQ-PLAY-086 acceptance 1).
    unsafe extern "C" fn slow4(_: *mut c_void, _: u32, _: *const u8, _: u32) {
        std::thread::sleep(Duration::from_secs(60));
    }
    unsafe extern "C" fn slow6(_: *mut c_void, _: u32, _: *const u8, _: u32, _: *const u8, _: u32) {
        std::thread::sleep(Duration::from_secs(60));
    }
    /// Fake CDM calls that return at once and resolve the promise. The handle is the state.
    unsafe extern "C" fn ok4(h: *mut c_void, pid: u32, _: *const u8, _: u32) {
        cb_resolve(h, pid);
    }
    unsafe extern "C" fn ok6(h: *mut c_void, pid: u32, _: *const u8, _: u32, _: *const u8, _: u32) {
        cb_resolve(h, pid);
    }
    /// New session "s<pid>" whose license request is the init data itself.
    unsafe extern "C" fn session_echo(h: *mut c_void, pid: u32, d: *const u8, n: u32) {
        let sid = format!("s{pid}");
        cb_new(h, pid, sid.as_ptr(), sid.len() as u32);
        cb_msg(h, sid.as_ptr(), sid.len() as u32, MSG_LICENSE_REQUEST, d, n);
    }
    /// Returns at once and never resolves the promise.
    unsafe extern "C" fn silent4(_: *mut c_void, _: u32, _: *const u8, _: u32) {}
    unsafe extern "C" fn no_timer(_: *mut c_void, _: *mut c_void) {}
    unsafe extern "C" fn no_destroy(_: *mut c_void) {}

    static SLOW: Api = Api {
        set_server_cert: slow4,
        create_session: slow4,
        update_session: slow6,
        close_session: slow4,
        timer_expired: no_timer,
        destroy: no_destroy,
    };
    static FAST: Api = Api {
        set_server_cert: ok4,
        create_session: session_echo,
        update_session: ok6,
        close_session: ok4,
        timer_expired: no_timer,
        destroy: no_destroy,
    };
    /// UpdateSession answers with a session message: the input itself (privacy mode tests).
    unsafe extern "C" fn update_echo(h: *mut c_void, pid: u32, s: *const u8, sn: u32, d: *const u8, n: u32) {
        cb_msg(h, s, sn, MSG_LICENSE_REQUEST, d, n);
        cb_resolve(h, pid);
    }
    static PRIVACY: Api = Api {
        set_server_cert: slow4,
        create_session: session_echo,
        update_session: update_echo,
        close_session: slow4,
        timer_expired: no_timer,
        destroy: no_destroy,
    };
    static SILENT: Api = Api {
        set_server_cert: silent4,
        create_session: silent4,
        update_session: slow6,
        close_session: silent4,
        timer_expired: no_timer,
        destroy: no_destroy,
    };

    fn fake(api: &'static Api) -> Cdm {
        let state: Arc<Shared> = Arc::new(Mutex::new(State::default()));
        let h = Arc::as_ptr(&state) as *mut c_void;
        let id = SessionId("s0".into());
        let sessions = vec![Session { id: id.clone(), needs_cert: false }];
        Cdm { h, api, state, next_pid: 1, sessions, last: Some(id), dead: false, in_call: false }
    }

    /// A CDM for the tests of other modules: every call works at once.
    pub(crate) fn fast() -> Cdm {
        fake(&FAST)
    }

    /// Without the start session "s0" of `fake`.
    fn fake_empty(api: &'static Api) -> Cdm {
        let mut c = fake(api);
        c.sessions.clear();
        c.last = None;
        c
    }

    /// CDM calls per fake instance (key: the handle), from the `cdm-call` threads.
    type Calls = Arc<Mutex<Vec<String>>>;
    static RECORDERS: Mutex<Vec<(usize, Calls)>> = Mutex::new(Vec::new());
    fn record(h: *mut c_void, what: &str, s: *const u8, n: u32) {
        let r = RECORDERS.lock().unwrap();
        let (_, calls) = r.iter().rev().find(|(k, _)| *k == h as usize).unwrap();
        calls.lock().unwrap().push(format!("{what} {}", String::from_utf8_lossy(bytes(s, n))));
    }

    /// `f` reports `CDM timeout` 10 to 12 s after the start; then the instance is not used.
    fn times_out(api: &'static Api, f: impl FnOnce(&mut Cdm) -> Result<()>) {
        let mut c = fake(api);
        let t = Instant::now();
        let e = f(&mut c).unwrap_err();
        let took = t.elapsed();
        assert_eq!(e.to_string(), "CDM timeout");
        assert!(took >= Duration::from_secs(10) && took <= Duration::from_secs(12), "{took:?}");
        let t = Instant::now();
        let e = c.update(b"x").unwrap_err();
        assert!(e.to_string().contains("not used again"), "{e}");
        assert!(c.decode(None, 0).is_err());
        // The stuck call thread is not joined: dropping the instance returns at once, and the
        // test process ends while the fake call still sleeps.
        drop(c);
        assert!(t.elapsed() < Duration::from_secs(1));
    }

    const CERT: &[u8] = &[0x0a, 0x03, 1, 2, 3];

    #[test]
    fn set_server_certificate_times_out() {
        times_out(&SLOW, |c| c.set_server_certificate(CERT));
    }

    #[test]
    fn license_challenge_times_out() {
        times_out(&SLOW, |c| c.license_challenge(b"pssh").map(|_| ()));
    }

    #[test]
    fn update_times_out() {
        times_out(&SLOW, |c| c.update(b"license"));
    }

    #[test]
    fn close_session_times_out() {
        times_out(&SLOW, |c| c.close_session());
    }

    #[test]
    fn promise_without_answer_times_out() {
        times_out(&SILENT, |c| c.set_server_certificate(CERT));
    }

    #[test]
    fn promise_calls_with_an_answering_cdm() {
        let mut c = fake(&FAST);
        c.set_server_certificate(CERT).unwrap();
        assert_eq!(c.license_challenge(b"challenge").unwrap(), b"challenge");
        assert_eq!(c.session_id(), Some("s2"));
        c.update(b"license").unwrap();
        c.close_session().unwrap();
        assert_eq!(c.session_id(), None);
        assert!(c.update(b"license").is_err());
    }

    #[test]
    fn service_certificate_request_is_an_error() {
        let mut c = fake(&FAST);
        let e = c.license_challenge(&SERVICE_CERT_REQUEST).unwrap_err();
        assert_eq!(e.to_string(), "CDM asks for a service certificate (privacy mode)");
        assert_eq!(e.downcast_ref::<ServiceCertificateRequest>().unwrap().0, SERVICE_CERT_REQUEST);
        assert_eq!(c.session_id(), Some("s1"));
    }

    #[test]
    fn privacy_mode_on_the_same_session() {
        let mut c = fake(&PRIVACY);
        let e = c.license_challenge(&SERVICE_CERT_REQUEST).unwrap_err();
        let req = e.downcast_ref::<ServiceCertificateRequest>().unwrap().0.clone();
        assert_eq!(req, SERVICE_CERT_REQUEST);
        // The fake CDM answers the update with the update itself as the next message.
        assert_eq!(c.update_service_certificate(b"license request").unwrap(), b"license request");
        assert_eq!(c.session_id(), Some("s1"));
        let e = c.update_service_certificate(&SERVICE_CERT_REQUEST).unwrap_err();
        assert!(e.to_string().contains("again"), "{e}");
    }

    /// UpdateSession: an answer starting with `L` is a license (one usable key); any other
    /// answer is a service certificate, after which the session asks for the license.
    unsafe extern "C" fn update_license(h: *mut c_void, pid: u32, s: *const u8, sn: u32, d: *const u8, n: u32) {
        if bytes(d, n).first() == Some(&b'L') {
            cb_key(h, [7u8; 16].as_ptr(), 16, KEY_USABLE);
        } else {
            cb_msg(h, s, sn, MSG_LICENSE_REQUEST, b"challenge".as_ptr(), 9);
        }
        cb_resolve(h, pid);
    }
    static EXCHANGE: Api = Api {
        set_server_cert: slow4,
        create_session: session_echo,
        update_session: update_license,
        close_session: ok4,
        timer_expired: no_timer,
        destroy: no_destroy,
    };

    #[test]
    fn license_exchange_plain_and_privacy_mode() {
        // Plain: one request, the challenge.
        let mut c = fake(&EXCHANGE);
        let mut sent: Vec<Vec<u8>> = Vec::new();
        let x = license_exchange(&mut c, b"pssh", &mut |m| {
            sent.push(m.to_vec());
            Ok(b"LICENSE".to_vec())
        })
        .unwrap();
        assert_eq!(sent, [b"pssh".to_vec()]);
        assert_eq!(x, Exchange { cert: None, challenge: 4, license: 7 });
        // Privacy mode: the certificate request, then the challenge, on the same session.
        let mut c = fake(&EXCHANGE);
        let mut sent: Vec<Vec<u8>> = Vec::new();
        let x = license_exchange(&mut c, &SERVICE_CERT_REQUEST, &mut |m| {
            sent.push(m.to_vec());
            Ok(if m == SERVICE_CERT_REQUEST { b"CERT".to_vec() } else { b"LIC".to_vec() })
        })
        .unwrap();
        assert_eq!(sent, [SERVICE_CERT_REQUEST.to_vec(), b"challenge".to_vec()]);
        assert_eq!(x, Exchange { cert: Some(4), challenge: 9, license: 3 });
        assert_eq!(c.session_id(), Some("s1"));
        // The server's error stops the exchange.
        let mut c = fake(&EXCHANGE);
        let e = license_exchange(&mut c, b"pssh", &mut |_| bail!("HTTP 403")).unwrap_err();
        assert_eq!(e.to_string(), "HTTP 403");
    }

    #[test]
    fn license_without_a_usable_key_is_an_error() {
        // A service certificate installed as a license: no keys at all.
        let e = usable(&[], 714).unwrap_err();
        assert_eq!(e.to_string(), "license has no usable key (714 bytes, 0 keys)");
        // Keys, none usable (for example output restricted).
        assert!(usable(&[(vec![1; 16], 1), (vec![2; 16], 2)], 900).is_err());
        assert!(usable(&[(vec![1; 16], 1), (vec![2; 16], KEY_USABLE)], 900).is_ok());
    }

    #[test]
    fn expiry_zero_is_none() {
        let c = fake(&FAST);
        let h = c.h;
        assert_eq!(c.expiry(), None);
        cb_expiry(h, 1_900_000_000.5);
        assert_eq!(c.expiry(), Some(1_900_000_000.5));
        // 0: the license has no expiry (DEF-PAUSE-EXPIRE 6.1 f).
        cb_expiry(h, 0.0);
        assert_eq!(c.expiry(), None);
        for t in [f64::NAN, f64::INFINITY, -1.0] {
            cb_expiry(h, t);
            assert_eq!(c.expiry(), None, "{t}");
        }
    }

    #[test]
    fn no_key_status_is_typed() {
        let e: anyhow::Error = Status { call: "DecryptAndDecodeFrame", code: 2, hint: "2 = no key, 5 = decode error" }.into();
        assert_eq!(e.to_string(), "DecryptAndDecodeFrame status 2 (2 = no key, 5 = decode error)");
        assert!(is_no_key(&e));
        assert!(is_no_key(&e.context("video fragment 3")));
        let e: anyhow::Error = Status { call: "CDM Decrypt", code: 5, hint: "2 = no key" }.into();
        assert!(!is_no_key(&e));
        assert!(!is_no_key(&anyhow!("DecryptAndDecodeFrame status 2")));
        assert!(is_no_key(&Status::injected_no_key().into()));
    }

    #[test]
    fn update_service_certificate_times_out() {
        times_out(&SLOW, |c| c.update_service_certificate(b"answer").map(|_| ()));
    }

    unsafe extern "C" fn rec_update(h: *mut c_void, pid: u32, s: *const u8, sn: u32, d: *const u8, n: u32) {
        record(h, &format!("update {}", String::from_utf8_lossy(bytes(d, n))), s, sn);
        cb_resolve(h, pid);
    }
    unsafe extern "C" fn rec_close(h: *mut c_void, pid: u32, s: *const u8, sn: u32) {
        record(h, "close", s, sn);
        cb_resolve(h, pid);
    }
    /// Closing "s1" is rejected.
    unsafe extern "C" fn rec_close_s1_rejected(h: *mut c_void, pid: u32, s: *const u8, sn: u32) {
        record(h, "close", s, sn);
        if bytes(s, sn) == b"s1" { cb_reject(h, pid, 1, 2, b"no".as_ptr(), 2) } else { cb_resolve(h, pid) }
    }
    /// The promise for closing "s1" never resolves.
    unsafe extern "C" fn rec_close_s1_silent(h: *mut c_void, pid: u32, s: *const u8, sn: u32) {
        record(h, "close", s, sn);
        if bytes(s, sn) != b"s1" { cb_resolve(h, pid) }
    }
    /// The call for closing "s1" does not return.
    unsafe extern "C" fn rec_close_s1_stuck(h: *mut c_void, pid: u32, s: *const u8, sn: u32) {
        record(h, "close", s, sn);
        if bytes(s, sn) == b"s1" { std::thread::sleep(Duration::from_secs(60)) } else { cb_resolve(h, pid) }
    }
    /// A new session, during which session "s1" sends a message of its own.
    unsafe extern "C" fn session_echo_noise(h: *mut c_void, pid: u32, d: *const u8, n: u32) {
        unsafe { session_echo(h, pid, d, n) };
        if pid > 1 {
            cb_msg(h, b"s1".as_ptr(), 2, 1, b"renewal".as_ptr(), 7);
        }
    }
    unsafe extern "C" fn rec_destroy(h: *mut c_void) {
        record(h, "destroy", std::ptr::null(), 0);
    }
    const REC: Api = Api {
        set_server_cert: ok4,
        create_session: session_echo,
        update_session: rec_update,
        close_session: rec_close,
        timer_expired: no_timer,
        destroy: rec_destroy,
    };
    static RECORD: Api = REC;
    static NOISE: Api = Api { create_session: session_echo_noise, ..REC };
    static CLOSE_REJECTED: Api = Api { close_session: rec_close_s1_rejected, ..REC };
    static CLOSE_SILENT: Api = Api { close_session: rec_close_s1_silent, ..REC };
    static CLOSE_STUCK: Api = Api { close_session: rec_close_s1_stuck, ..REC };

    /// A fake CDM with the open sessions "s1" and "s2", and its recorded calls.
    fn two_sessions(api: &'static Api) -> (Cdm, Calls, SessionId, SessionId) {
        let mut c = fake_empty(api);
        let calls = Calls::default();
        RECORDERS.lock().unwrap().push((c.h as usize, calls.clone()));
        let (a, ch) = c.open_session(b"A").unwrap();
        assert_eq!(ch, b"A");
        let (b, ch) = c.open_session(b"B").unwrap();
        assert_eq!(ch, b"B");
        assert_ne!(a, b);
        (c, calls, a, b)
    }
    fn taken(calls: &Calls) -> Vec<String> {
        std::mem::take(&mut *calls.lock().unwrap())
    }

    #[test]
    fn two_sessions_update_and_close_separately() {
        let (mut c, calls, a, b) = two_sessions(&RECORD);
        c.update_session(&a, b"LA").unwrap();
        c.update_session(&b, b"LB").unwrap();
        assert_eq!(taken(&calls), ["update LA s1", "update LB s2"]);
        c.close_session_id(&a).unwrap();
        c.update_session(&b, b"LB2").unwrap();
        assert_eq!(taken(&calls), ["close s1", "update LB2 s2"]);
        // A closed session: an error, no CDM call, and no session id in the text.
        for e in [c.update_session(&a, b"x").unwrap_err(), c.close_session_id(&a).unwrap_err()] {
            assert_eq!(e.to_string(), "session is not open");
        }
        assert_eq!(format!("{a:?}"), "SessionId(..)");
        assert_eq!(taken(&calls), [""; 0]);
    }

    #[test]
    fn close_all_in_order_then_empty() {
        let (mut c, calls, ..) = two_sessions(&RECORD);
        assert_eq!(c.close_all().unwrap(), 2);
        assert_eq!(taken(&calls), ["close s1", "close s2"]);
        assert!(c.sessions.is_empty());
        assert_eq!(c.session_id(), None);
        assert_eq!(c.close_all().unwrap(), 0);
        drop(c);
        assert_eq!(taken(&calls), ["destroy "], "no session is closed twice");
    }

    #[test]
    fn old_calls_act_on_the_last_session() {
        let (mut c, calls, a, b) = two_sessions(&RECORD);
        assert_eq!(c.last_session(), Some(b));
        c.update(b"L").unwrap();
        c.close_session().unwrap();
        assert_eq!(taken(&calls), ["update L s2", "close s2"]);
        // As before: no session after `close_session`. The first one is still open.
        assert_eq!(c.session_id(), None);
        assert_eq!(c.update(b"L").unwrap_err().to_string(), "no session");
        assert_eq!(c.close_session().unwrap_err().to_string(), "no session");
        c.update_session(&a, b"LA").unwrap();
        assert_eq!(taken(&calls), ["update LA s1"]);
    }

    #[test]
    fn drop_only_destroys() {
        let (c, calls, ..) = two_sessions(&RECORD);
        drop(c);
        assert_eq!(taken(&calls), ["destroy "]);
    }

    #[test]
    fn close_all_skips_a_session_that_waits_for_a_certificate() {
        let (mut c, calls, ..) = two_sessions(&RECORD);
        assert!(c.open_session(&SERVICE_CERT_REQUEST).unwrap_err().is::<ServiceCertificateRequest>());
        assert_eq!(c.session_id(), Some("s3"));
        assert_eq!(c.close_all().unwrap(), 2);
        assert_eq!(taken(&calls), ["close s1", "close s2"]);
        // After the answer the session is closed as the others.
        let (mut c, calls, ..) = two_sessions(&RECORD);
        c.open_session(&SERVICE_CERT_REQUEST).unwrap_err();
        c.update_session(&c.last_session().unwrap(), b"CERT").unwrap();
        assert_eq!(c.close_all().unwrap(), 3);
        assert_eq!(taken(&calls), ["update CERT s3", "close s1", "close s2", "close s3"]);
    }

    #[test]
    fn message_of_another_session_is_not_the_challenge() {
        // `two_sessions` checks that the challenge of "s2" is its own, not the later "renewal".
        two_sessions(&NOISE);
    }

    #[test]
    fn close_all_goes_on_after_a_rejected_close() {
        let (mut c, calls, ..) = two_sessions(&CLOSE_REJECTED);
        let e = c.close_all().unwrap_err();
        assert!(e.to_string().starts_with("CDM promise rejected"), "{e}");
        assert_eq!(taken(&calls), ["close s1", "close s2"]);
        drop(c);
        assert_eq!(taken(&calls), ["destroy "]);
    }

    #[test]
    fn close_all_goes_on_after_a_late_promise() {
        let (mut c, calls, ..) = two_sessions(&CLOSE_SILENT);
        let t = Instant::now();
        assert_eq!(format!("{:#}", c.close_all().unwrap_err()), "CloseSession returned without an answer: CDM timeout");
        assert!(t.elapsed() <= Duration::from_secs(12), "{:?}", t.elapsed());
        assert_eq!(taken(&calls), ["close s1", "close s2"]);
        // The instance is dead: not used again and not destroyed.
        assert!(c.open_session(b"C").unwrap_err().to_string().contains("not used again"));
        drop(c);
        assert_eq!(taken(&calls), [""; 0]);
    }

    #[test]
    fn close_all_stops_when_the_cdm_does_not_return() {
        let (mut c, calls, ..) = two_sessions(&CLOSE_STUCK);
        let t = Instant::now();
        assert_eq!(
            format!("{:#}", c.close_all().unwrap_err()),
            "CloseSession did not return: the other sessions are not closed: CDM timeout"
        );
        assert!(t.elapsed() <= Duration::from_secs(12), "{:?}", t.elapsed());
        drop(c);
        assert_eq!(taken(&calls), ["close s1"], "one thread at a time in the CDM");
    }

    #[test]
    fn new_session_methods_time_out() {
        times_out(&SLOW, |c| c.open_session(b"pssh").map(|_| ()));
        times_out(&SLOW, |c| c.update_session(&c.last_session().unwrap(), b"license"));
        times_out(&SLOW, |c| c.close_session_id(&c.last_session().unwrap()));
    }

    #[test]
    fn service_certificate_format() {
        assert!(check_service_certificate(CERT).is_ok());
        let mut whole = vec![0x08, 0x05, 0x12];
        whole.resize(714, 0x55);
        assert_eq!(
            check_service_certificate(&whole).unwrap_err().to_string(),
            "service certificate format: SignedMessage type 5, 714 bytes (need field 2)"
        );
        assert_eq!(
            check_service_certificate(&[0x30, 0x82]).unwrap_err().to_string(),
            "service certificate format: first byte 0x30, 2 bytes (need SignedDrmCertificate)"
        );
        assert!(check_service_certificate(&[]).is_err());
        // A wrong format does not reach the CDM: the slow fake would take 60 s.
        let mut c = fake(&SLOW);
        let t = Instant::now();
        assert!(c.set_server_certificate(&whole).is_err());
        assert!(t.elapsed() < Duration::from_secs(1));
    }
}
