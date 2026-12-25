//! Profile menu of the browse window (P2, `docs/multiservice/plan.md` 8.3, REQ-PRF-010～016,
//! REQ-UX-040).
//!
//! - The menu calls only `Source::profiles` and `Source::switch_profile`; it does not know the
//!   service. Netflix and Disney+ have profiles; a service whose `profiles` gives `Unsupported`
//!   (the Disney+ fake of `--fake`) has no menu and no switch entry, and its home loads at once.
//!   A list that fails, or that gives no answer in `START_TIMEOUT`, also loads the home (the
//!   profile of the session stays). The start switch to a remembered profile has no timeout of
//!   its own: its reply always comes back to the start flow (the network timeouts of the
//!   service end it); a failed one opens the menu.
//! - At start, each service with profiles: a remembered profile (`services.json`, `svcconfig`)
//!   that is in the list is switched to without a menu (a PIN profile that needs its PIN opens
//!   the menu with the PIN box). No remembered profile, or one not in the list (REQ-PRF-012):
//!   the full-screen menu, one service at a time in `ServiceId` order (REQ-PRF-020): the menu of
//!   a service opens only after every service before it is settled (its list came, and it needs
//!   no menu or its menu is done), whatever order the lists come back in. The home of the
//!   service loads only after its profile is set (`Profiles::ready`).
//! - From the browse page, the switch menu of one service (`open_switch`). A switch reloads only
//!   that service (`Profiles::changed`, `Model::profile_changed`).
//! - The chosen profile id goes to `services.json` (`profile` field). Nothing else is stored.
//! - PIN (REQ-PRF-015, 016): typed digits go straight into a `Secret` (no `String`, no egui text
//!   field). The box shows one mask character per digit. The `Secret` moves into the switch
//!   request and is dropped (zeroed) after it; a wrong PIN empties the box and keeps it open;
//!   cancel keeps the profile. No PIN comes from arguments or environment variables.
//! - Logs (REQ-PRF-017) name a profile only as `#n` (its place in the list, from 1): no id, no
//!   name, no PIN.
//! - Every profile call runs on a worker thread (`Worker`); the UI thread never waits.

use crate::browse::Sources;
use crate::browse_relogin::{self, Watch};
use crate::service::{Profile, ProfileError, Secret, ServiceId};
use crate::svcconfig::{Remembered, ServicesConfig};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// A profile list with no answer after this long: the service counts as settled (its home loads
/// with the session's profile), so the menus of the services after it do not wait for ever. A
/// later list is dropped. Only the list is timed (review F3): the start switch is not, so its
/// reply is never taken for the reply of a menu.
pub const START_TIMEOUT: Duration = Duration::from_secs(30);

/// Most digits of a PIN (Netflix PINs have 4). The `Secret` is made with this capacity and never
/// grows, so no copy of the digits is left in freed memory.
pub const PIN_MAX: usize = 8;
/// Mask character of one typed digit.
pub const MASK: char = '●';

/// A profile call to run on a worker thread.
pub enum Req {
    List(ServiceId),
    Switch { service: ServiceId, index: usize, id: String, pin: Option<Secret> },
}

/// The result of a `Req`.
pub enum Reply {
    Listed(ServiceId, Result<Vec<Profile>, ProfileError>),
    Switched { service: ServiceId, index: usize, result: Result<(), ProfileError> },
}

/// What a `Req` was, for its error reply.
enum FailReply {
    List(ServiceId),
    Switch(ServiceId, usize),
}

/// Runs `Req`s on worker threads (one thread per request) and wakes the UI with each reply.
pub struct Worker {
    sources: Sources,
    tx: Sender<Reply>,
    rx: Receiver<Reply>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Worker {
    pub fn new(sources: Sources, wake: Arc<dyn Fn() + Send + Sync>) -> Worker {
        let (tx, rx) = mpsc::channel();
        Worker { sources, tx, rx, wake }
    }

    pub fn run(&self, req: Req) {
        let service = match &req {
            Req::List(s) | Req::Switch { service: s, .. } => *s,
        };
        // The reply when no thread starts (review N2): the page goes on as after a failed call.
        let fallback = match &req {
            Req::List(s) => FailReply::List(*s),
            Req::Switch { service, index, .. } => FailReply::Switch(*service, *index),
        };
        let (src, tx, wake) = (self.sources.get(&service).cloned(), self.tx.clone(), self.wake.clone());
        let work = move || {
            let reply = match req {
                Req::List(s) => Reply::Listed(s, src.map_or(Err(ProfileError::Unsupported), |src| src.profiles())),
                // The PIN moves into the call and is dropped (zeroed) when it returns.
                Req::Switch { service, index, id, pin } => Reply::Switched { service, index, result: src.map_or(Err(ProfileError::Unsupported), |src| src.switch_profile(&id, pin)) },
            };
            let _ = tx.send(reply);
            wake();
        };
        if let Err(e) = std::thread::Builder::new().name("browse-profile".into()).spawn(work) {
            // The closure (and a PIN in it) is dropped with the error.
            eprintln!("[browse] cannot start a profile thread: {e}");
            let err = || ProfileError::Failed(crate::catalog::CatalogError::Api(format!("cannot start a profile thread: {e}")));
            let reply = match fallback {
                FailReply::List(s) => Reply::Listed(s, Err(err())),
                FailReply::Switch(service, index) => Reply::Switched { service, index, result: Err(err()) },
            };
            let _ = self.tx.send(reply);
            (self.wake)();
        }
    }

    pub fn poll(&self) -> Vec<Reply> {
        self.rx.try_iter().collect()
    }
}

/// The PIN box of the menu.
pub struct PinBox {
    /// The profile (index into the list).
    pub index: usize,
    pub pin: Secret,
    /// The last PIN sent was wrong: the box shows the message.
    pub wrong: bool,
}

/// The open menu.
pub struct Menu {
    pub service: ServiceId,
    /// First choice at start: no cancel (Esc does nothing).
    pub first: bool,
    pub focus: usize,
    /// Tiles per line (set by the renderer).
    pub cols: usize,
    pub pin: Option<PinBox>,
    /// A switch request is in flight: input waits.
    pub busy: bool,
    pub error: Option<&'static str>,
}

/// A key of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKey {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Backspace,
    Digit(u8),
}

/// Where a service is in the start flow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Its list is asked for.
    Listing,
    /// The switch to the remembered profile is in flight (no menu).
    Startup,
    /// Waits for its first-choice menu (with the profile whose PIN box opens), or shows it.
    Menu(Option<usize>),
    /// Settled: the home loads (or loaded).
    Done,
}

struct Svc {
    list: Vec<Profile>,
    current: Option<usize>,
    supported: bool,
    stage: Stage,
    /// Start of the `Listing` stage (`START_TIMEOUT`).
    since: Instant,
}

/// Profile state of the window. The app runs `reqs`, loads the homes of `ready`, reloads the
/// services of `changed` and prints `logs` (all drained by the app).
pub struct Profiles {
    svcs: BTreeMap<ServiceId, Svc>,
    pub menu: Option<Menu>,
    pub reqs: Vec<Req>,
    pub ready: Vec<ServiceId>,
    pub changed: Vec<ServiceId>,
    pub logs: Vec<String>,
    /// `services.json`.
    path: PathBuf,
    /// `NFVIEW_UI_LAYOUT=1`: the last `[ui] layout profile` line of each element (printed when it
    /// changes).
    layout: Option<BTreeMap<String, String>>,
}

/// `#n` of profile `i` (from 1).
fn no(i: usize) -> String {
    format!("#{}", i + 1)
}

impl Profiles {
    /// Ask every service of `services` for its profiles. `path`: `services.json`.
    pub fn new(services: &[ServiceId], path: PathBuf) -> Profiles {
        let mut p = Profiles { svcs: BTreeMap::new(), menu: None, reqs: Vec::new(), ready: Vec::new(), changed: Vec::new(), logs: Vec::new(), path, layout: std::env::var("NFVIEW_UI_LAYOUT").is_ok_and(|v| v == "1").then(BTreeMap::new) };
        let now = Instant::now();
        for &s in services {
            p.svcs.insert(s, Svc { list: Vec::new(), current: None, supported: false, stage: Stage::Listing, since: now });
            p.reqs.push(Req::List(s));
        }
        p
    }

    fn log(&mut self, msg: String) {
        self.logs.push(msg);
    }

    /// The service has profiles (it has a switch entry).
    pub fn supported(&self, service: ServiceId) -> bool {
        self.svcs.get(&service).is_some_and(|s| s.supported)
    }

    /// Name of the current profile of `service` (shown on the page; never logged).
    pub fn current_name(&self, service: ServiceId) -> Option<&str> {
        let s = self.svcs.get(&service)?;
        s.current.and_then(|i| s.list.get(i)).map(|p| p.name.as_str())
    }

    /// The profiles of `service`.
    pub fn list(&self, service: ServiceId) -> &[Profile] {
        self.svcs.get(&service).map_or(&[], |s| s.list.as_slice())
    }

    pub fn current(&self, service: ServiceId) -> Option<usize> {
        self.svcs.get(&service).and_then(|s| s.current)
    }

    /// The PIN box is open (the app then drops text input events, `strip_text`).
    pub fn pin_open(&self) -> bool {
        self.menu.as_ref().is_some_and(|m| m.pin.is_some())
    }

    /// `START_TIMEOUT`: a service whose list has not answered is settled.
    pub fn tick(&mut self, now: Instant) {
        let late: Vec<ServiceId> = self.svcs.iter().filter(|(_, s)| s.stage == Stage::Listing && now.saturating_duration_since(s.since) >= START_TIMEOUT).map(|(id, _)| *id).collect();
        for service in late {
            if let Some(s) = self.svcs.get_mut(&service) {
                s.stage = Stage::Done;
            }
            self.log(format!("profile service={} no answer in {} s; session profile kept", service.name(), START_TIMEOUT.as_secs()));
            self.ready.push(service);
        }
        self.open_next();
    }

    /// Time until the next `START_TIMEOUT` check, while a service waits for its list.
    pub fn deadline(&self, now: Instant) -> Option<Duration> {
        self.svcs.values().filter(|s| s.stage == Stage::Listing).map(|s| (s.since + START_TIMEOUT).saturating_duration_since(now)).min()
    }

    fn set_stage(&mut self, service: ServiceId, stage: Stage) {
        if let Some(s) = self.svcs.get_mut(&service) {
            s.stage = stage;
            s.since = Instant::now();
        }
    }

    pub fn reply(&mut self, r: Reply) {
        match r {
            Reply::Listed(service, r) => self.listed(service, r),
            Reply::Switched { service, index, result } => self.switched(service, index, result),
        }
        self.open_next();
    }

    fn listed(&mut self, service: ServiceId, r: Result<Vec<Profile>, ProfileError>) {
        let name = service.name();
        if self.svcs.get(&service).map(|s| s.stage) != Some(Stage::Listing) {
            self.log(format!("profile service={name} late list reply dropped"));
            return;
        }
        let list = match r {
            Ok(l) if !l.is_empty() => l,
            Ok(_) | Err(ProfileError::Unsupported) => {
                self.log(format!("profile service={name} none (no menu)"));
                self.set_stage(service, Stage::Done);
                self.ready.push(service);
                return;
            }
            Err(e) => {
                self.log(format!("profile service={name} list not loaded ({e}); session profile kept"));
                self.set_stage(service, Stage::Done);
                self.ready.push(service);
                return;
            }
        };
        let cfg = match ServicesConfig::load(&self.path) {
            Ok(c) => c,
            Err(e) => {
                self.log(format!("profile service={name} services.json not read ({:?})", e.kind()));
                ServicesConfig::default()
            }
        };
        let remembered = cfg.remembered(service, &list);
        self.log(format!("profile service={name} list count={}", list.len()));
        let Some(s) = self.svcs.get_mut(&service) else { return };
        s.supported = true;
        s.list = list;
        match remembered {
            Remembered::Use(i) => {
                let id = s.list[i].id.clone();
                self.set_stage(service, Stage::Startup);
                self.log(format!("profile service={name} remembered {}", no(i)));
                self.reqs.push(Req::Switch { service, index: i, id, pin: None });
            }
            Remembered::NotSet => {
                self.set_stage(service, Stage::Menu(None));
                self.log(format!("profile service={name} not chosen yet: menu"));
            }
            Remembered::Reselect => {
                self.set_stage(service, Stage::Menu(None));
                self.log(format!("profile service={name} remembered profile not in the list: menu"));
            }
        }
    }

    fn switched(&mut self, service: ServiceId, index: usize, result: Result<(), ProfileError>) {
        let name = service.name();
        let Some(s) = self.svcs.get_mut(&service) else { return };
        if s.stage == Stage::Startup {
            match result {
                Ok(()) => {
                    s.current = Some(index);
                    s.stage = Stage::Done;
                    self.log(format!("profile service={name} {} in use", no(index)));
                    self.ready.push(service);
                }
                Err(ProfileError::WrongPin) => {
                    s.stage = Stage::Menu(Some(index));
                    self.log(format!("profile service={name} {} needs its PIN: menu", no(index)));
                }
                Err(e) => {
                    s.stage = Stage::Menu(None);
                    self.log(format!("profile service={name} {} not switched ({e}): menu", no(index)));
                }
            }
            return;
        }
        // Only the reply of the request the menu sent (review F3).
        let Some(m) = self.menu.as_mut().filter(|m| m.service == service && m.busy) else {
            self.log(format!("profile service={name} switch reply not asked for by a menu: dropped"));
            return;
        };
        m.busy = false;
        match result {
            Ok(()) => {
                s.current = Some(index);
                s.stage = Stage::Done;
                let id = s.list[index].id.clone();
                let first = m.first;
                self.menu = None;
                self.log(format!("profile service={name} switched {}", no(index)));
                self.remember(service, &id);
                if first { self.ready.push(service) } else { self.changed.push(service) }
            }
            Err(ProfileError::WrongPin) => {
                match &mut m.pin {
                    Some(b) => {
                        b.wrong = true;
                        b.pin = Secret::with_capacity(PIN_MAX);
                    }
                    None => m.error = Some("這個設定檔需要 PIN。"),
                }
                self.log(format!("profile service={name} {} wrong PIN", no(index)));
            }
            Err(e) => {
                m.pin = None;
                m.error = Some("無法切換設定檔。請再試一次。");
                self.log(format!("profile service={name} {} not switched ({e})", no(index)));
            }
        }
    }

    /// Write the profile id of `service` to `services.json` (keeps the other fields).
    fn remember(&mut self, service: ServiceId, id: &str) {
        let r = ServicesConfig::load(&self.path).and_then(|mut c| {
            c.set_profile(service, id);
            c.save(&self.path)
        });
        match r {
            Ok(()) => self.log(format!("profile service={} remembered in services.json", service.name())),
            Err(e) => self.log(format!("profile service={} services.json not written ({:?})", service.name(), e.kind())),
        }
    }

    /// Open the next first-choice menu, if no menu is open: the first service in `ServiceId`
    /// order that is not settled, when it waits for its menu (F1, REQ-PRF-020). A service before
    /// it that still waits for an answer holds the menus of the services after it.
    fn open_next(&mut self) {
        if self.menu.is_some() {
            return;
        }
        let Some((service, pin)) = self.svcs.iter().find(|(_, s)| s.stage != Stage::Done).and_then(|(id, s)| match s.stage {
            Stage::Menu(pin) => Some((*id, pin)),
            _ => None,
        }) else {
            return;
        };
        let n = self.list(service).len();
        self.menu = Some(Menu { service, first: true, focus: pin.unwrap_or(0), cols: n.max(1), pin: None, busy: false, error: None });
        self.log(format!("profile service={} menu first count={n}", service.name()));
        if let Some(i) = pin {
            self.open_pin(i);
        }
    }

    /// Open the switch menu of `service` (REQ-PRF-013). False when another menu is open or the
    /// service has no profiles.
    pub fn open_switch(&mut self, service: ServiceId) -> bool {
        if self.menu.is_some() || !self.supported(service) || self.svcs.get(&service).is_some_and(|s| s.stage != Stage::Done) {
            return false;
        }
        let n = self.list(service).len();
        self.menu = Some(Menu { service, first: false, focus: self.current(service).unwrap_or(0), cols: n.max(1), pin: None, busy: false, error: None });
        self.log(format!("profile service={} menu switch count={n}", service.name()));
        true
    }

    fn open_pin(&mut self, index: usize) {
        let Some(m) = self.menu.as_mut() else { return };
        m.pin = Some(PinBox { index, pin: Secret::with_capacity(PIN_MAX), wrong: false });
        m.error = None;
        let name = m.service.name();
        self.log(format!("profile service={name} {} PIN box", no(index)));
    }

    /// Pick profile `index` of the menu (Enter or a click).
    pub fn pick(&mut self, index: usize) {
        let Some(m) = self.menu.as_mut() else { return };
        if m.busy || m.pin.is_some() {
            return;
        }
        let service = m.service;
        let Some(p) = self.list(service).get(index) else { return };
        let pin = p.pin;
        if let Some(m) = self.menu.as_mut() {
            m.focus = index;
        }
        if pin {
            self.open_pin(index);
        } else {
            self.send(index, None);
        }
    }

    fn send(&mut self, index: usize, pin: Option<Secret>) {
        let Some(m) = self.menu.as_mut() else { return };
        let service = m.service;
        m.busy = true;
        m.error = None;
        let Some(id) = self.list(service).get(index).map(|p| p.id.clone()) else { return };
        self.log(format!("profile service={} switch {}", service.name(), no(index)));
        self.reqs.push(Req::Switch { service, index, id, pin });
    }

    /// Send the typed PIN (Enter or the OK button). The box empties.
    pub fn pin_ok(&mut self) {
        let Some(m) = self.menu.as_mut() else { return };
        let Some(b) = m.pin.as_mut().filter(|b| !b.pin.is_empty()) else { return };
        if m.busy {
            return;
        }
        let pin = std::mem::replace(&mut b.pin, Secret::with_capacity(PIN_MAX));
        let index = b.index;
        self.send(index, Some(pin));
    }

    /// Close the PIN box (Esc or the cancel button): the profile stays as it was.
    pub fn pin_cancel(&mut self) {
        let Some(m) = self.menu.as_mut() else { return };
        if m.busy {
            return;
        }
        if let Some(b) = m.pin.take() {
            let name = m.service.name();
            self.log(format!("profile service={name} {} PIN cancelled; profile unchanged", no(b.index)));
        }
    }

    /// The service was removed from the browse window (M6): its profile state goes, and its
    /// menu closes (an open PIN box with it: the `Secret` is zeroed on drop). Its requests not
    /// yet sent go too. A list or switch reply that comes later takes the "late reply dropped"
    /// way: no menu, not ready.
    pub fn remove(&mut self, service: ServiceId) {
        if self.svcs.remove(&service).is_none() {
            return;
        }
        if self.menu.as_ref().is_some_and(|m| m.service == service) {
            self.menu = None;
        }
        self.reqs.retain(|r| match r {
            Req::List(s) | Req::Switch { service: s, .. } => *s != service,
        });
        self.ready.retain(|s| *s != service);
        self.changed.retain(|s| *s != service);
        self.log(format!("profile service={} removed", service.name()));
        self.open_next();
    }

    /// The login data of `service` was replaced (another program logged in, or the M5 re-login
    /// screen found a new login; DEF-DSN-NOPLAYBACK): run the start flow again. The profiles
    /// are listed (the token may be of another profile), the remembered profile is switched to
    /// (a PIN profile opens the PIN box, as at start), and the home loads after that
    /// (`ready`). False when nothing starts: no profiles for the service, or its flow or a
    /// menu of it is running.
    pub fn recheck(&mut self, service: ServiceId) -> bool {
        let busy_menu = self.menu.as_ref().is_some_and(|m| m.service == service);
        match self.svcs.get(&service) {
            Some(s) if s.supported && s.stage == Stage::Done && !busy_menu => {}
            _ => return false,
        }
        self.set_stage(service, Stage::Listing);
        self.reqs.push(Req::List(service));
        self.log(format!("profile service={} relogin: recheck", service.name()));
        true
    }

    /// The service was added back (M6): its profiles are asked for again, then the start flow of
    /// P2 (the remembered profile without a menu, else the first-choice menu).
    pub fn add(&mut self, service: ServiceId) {
        if self.svcs.contains_key(&service) {
            return;
        }
        self.svcs.insert(service, Svc { list: Vec::new(), current: None, supported: false, stage: Stage::Listing, since: Instant::now() });
        self.reqs.push(Req::List(service));
        self.log(format!("profile service={} added: list", service.name()));
    }

    /// Close the switch menu (Esc). The first-choice menu stays.
    pub fn close(&mut self) {
        let Some(m) = self.menu.as_ref() else { return };
        if m.first || m.busy {
            return;
        }
        let name = m.service.name();
        self.menu = None;
        self.log(format!("profile service={name} menu closed; profile unchanged"));
        self.open_next();
    }

    pub fn key(&mut self, k: MenuKey) {
        let Some(service) = self.menu.as_ref().map(|m| m.service) else { return };
        let n = self.list(service).len();
        let Some(m) = self.menu.as_mut() else { return };
        if let Some(b) = m.pin.as_mut() {
            match k {
                MenuKey::Digit(d) if d <= 9 && b.pin.len() < PIN_MAX && !m.busy => {
                    b.pin.push(char::from(b'0' + d));
                    b.wrong = false;
                }
                MenuKey::Backspace if !m.busy => {
                    // `Secret` has no pop: copy all but the last digit into a new one; the old one
                    // is zeroed on drop.
                    let mut new = Secret::with_capacity(PIN_MAX);
                    let n = b.pin.len().saturating_sub(1);
                    for c in b.pin.expose().chars().take(n) {
                        new.push(c);
                    }
                    b.pin = new;
                }
                MenuKey::Enter => self.pin_ok(),
                MenuKey::Esc => self.pin_cancel(),
                _ => {}
            }
            return;
        }
        let (i, c) = (m.focus, m.cols.max(1));
        let next = match k {
            MenuKey::Left if i % c > 0 => i - 1,
            MenuKey::Right if i % c + 1 < c && i + 1 < n => i + 1,
            MenuKey::Up if i >= c => i - c,
            MenuKey::Down if i + c < n => i + c,
            MenuKey::Enter => return self.pick(i),
            MenuKey::Esc => return self.close(),
            _ => i,
        };
        if next != i && !m.busy {
            m.focus = next;
            let name = m.service.name();
            self.log(format!("profile service={name} focus {}", no(next)));
        }
    }
}

/// Finds out that another program replaced the login data file while the window runs
/// (DEF-DSN-NOPLAYBACK). Only the modification time is read (`browse_relogin::mtime`): the file
/// is never opened, and no log line has its path. A change that this program made itself (a
/// profile switch) is taken as the baseline by `rebase`, so it does not count. A token
/// refresh counts as a change: the profile flow then runs again with no other effect than
/// one list request and a reload of the home.
#[derive(Default)]
pub struct LoginWatch {
    files: BTreeMap<ServiceId, Seen>,
}

struct Seen {
    file: PathBuf,
    mtime: Option<SystemTime>,
    /// Wakes the UI when the file changes (its `take_changed` gates `poll`). None: `poll` reads
    /// the modification time at each call.
    watch: Option<Watch>,
}

impl LoginWatch {
    /// No thread: `poll` reads the modification time at each call.
    pub fn new(files: impl IntoIterator<Item = (ServiceId, PathBuf)>) -> LoginWatch {
        LoginWatch { files: files.into_iter().map(|(s, file)| (s, Seen { mtime: browse_relogin::mtime(&file), file, watch: None })).collect() }
    }

    /// As `new`, with a check thread of each file (`Watch`) that calls `wake` after a change.
    pub fn start(files: impl IntoIterator<Item = (ServiceId, PathBuf)>, wake: Arc<dyn Fn() + Send + Sync>) -> LoginWatch {
        let mut w = LoginWatch::new(files);
        for (s, f) in w.files.iter_mut() {
            f.watch = Some(Watch::start(*s, f.file.clone(), browse_relogin::CHECK_EVERY, wake.clone()));
        }
        w
    }

    /// The services whose login data file was replaced since the last call (or `rebase`).
    pub fn poll(&mut self) -> Vec<ServiceId> {
        let mut out = Vec::new();
        for (s, f) in self.files.iter_mut() {
            if f.watch.as_ref().is_some_and(|w| !w.take_changed()) {
                continue;
            }
            // The time is read and compared with the own write under 1 lock (DEF-RELOGIN-POLL-RACE).
            let (now, external) = crate::disney_auth::external_change(&f.file, f.mtime);
            if now != f.mtime {
                f.mtime = now;
                if !external {
                    eprintln!("[relogin] service={} login file written by this program, skipped", s.name());
                    continue;
                }
                out.push(*s);
            }
        }
        out
    }

    /// The file as it is now is the baseline: the change was made by this program, or is
    /// handled.
    pub fn rebase(&mut self, service: ServiceId) {
        if let Some(f) = self.files.get_mut(&service) {
            f.mtime = browse_relogin::mtime(&f.file);
        }
    }
}

/// Drop the text input events while the PIN box is open, after writing zeros over their text:
/// a typed digit then exists only as a key event and in the `Secret` (REQ-PRF-016).
pub fn strip_text(events: &mut Vec<egui::Event>) {
    for e in events.iter_mut() {
        let text = match e {
            egui::Event::Text(t) | egui::Event::Paste(t) => Some(t),
            egui::Event::Ime(egui::ImeEvent::Commit(t)) | egui::Event::Ime(egui::ImeEvent::Preedit { text: t, .. }) => Some(t),
            _ => None,
        };
        if let Some(t) = text {
            // Zero bytes are valid UTF-8, so the string stays valid.
            // SAFETY: only 0 bytes are written.
            unsafe { t.as_bytes_mut() }.fill(0);
        }
    }
    events.retain(|e| !matches!(e, egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Ime(egui::ImeEvent::Commit(_) | egui::ImeEvent::Preedit { .. })));
}

/// What a click in the menu asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Pick(usize),
    PinOk,
    PinCancel,
    Close,
    /// The "設定" button: the app opens the settings screen (UX-MERGED-MODE).
    Settings,
}

// Style constants (colours, font sizes, gaps, radii, sizes) live in `theme::profile`. Layout:
// `docs/design/UX-STYLE-PROFILE.md`.
use crate::theme::home::{FOCUS, FOCUS_W};
use crate::theme::profile::{
    ACCENT, AVATAR, AVATAR_NAME_GAP, BADGE_BG, BADGE_INSET, BADGE_PAD, BG, BTN, BTN_HOVER_BG, BTN_PAD, CLOSE_BG, CLOSE_GAP, CLOSE_H, CLOSE_HOVER_BG, CLOSE_PAD, DIM, EDGE, FG, FONT_BADGE,
    FONT_BUTTON, FONT_CLOSE, FONT_HINT, FONT_INITIAL, FONT_NAME, FONT_PIN_MASK, FONT_PIN_MSG, FONT_PIN_TITLE, FONT_STATUS, FONT_TITLE, GAP, GROUP_DROP, LINE_STEP, NAME, NAME_H, PIN_FIELD_BG, PIN_PANEL_BG,
    PIN_SCRIM, RADIUS_AVATAR, RADIUS_BADGE, RADIUS_BTN, RADIUS_CLOSE, RADIUS_PIN_FIELD, RADIUS_PIN_PANEL, TILE_BG, TITLE_GAP, TITLE_H,
};

/// Profile buttons per line in a window `width` wide: at least `EDGE` at each side, 1 to `n`.
fn columns(width: f32, n: usize) -> usize {
    (((width - 2.0 * EDGE + GAP) / (BTN[0] + GAP)).floor().max(1.0) as usize).clamp(1, n.max(1))
}

/// The rectangles of the menu in `area` (`docs/design/UX-STYLE-PROFILE.md` 2).
struct Layout {
    cols: usize,
    rows: usize,
    title: Rect,
    /// The profile buttons, in list order.
    btns: Vec<Rect>,
    /// Centre y of the close row.
    close_y: f32,
}

impl Layout {
    fn new(area: Rect, n: usize) -> Layout {
        let cols = columns(area.width(), n);
        let rows = n.div_ceil(cols).max(1);
        let grid_h = rows as f32 * BTN[1] + (rows - 1) as f32 * GAP;
        let grid_w = cols as f32 * BTN[0] + (cols - 1) as f32 * GAP;
        // The close row counts also when there is no close button: the buttons stay in place.
        let group_h = TITLE_H + TITLE_GAP + grid_h + CLOSE_GAP + CLOSE_H;
        let top = (area.top() + (area.height() - group_h) / 2.0 + GROUP_DROP).max(area.top() + EDGE);
        let title = Rect::from_min_size(Pos2::new(area.left(), top), Vec2::new(area.width(), TITLE_H));
        let left = area.center().x - grid_w / 2.0;
        let grid_top = title.bottom() + TITLE_GAP;
        let btns = (0..n).map(|i| Rect::from_min_size(Pos2::new(left + (i % cols) as f32 * (BTN[0] + GAP), grid_top + (i / cols) as f32 * (BTN[1] + GAP)), Vec2::new(BTN[0], BTN[1]))).collect();
        Layout { cols, rows, title, btns, close_y: grid_top + grid_h + CLOSE_GAP + CLOSE_H / 2.0 }
    }
}

/// The avatar of a profile button `b`.
fn avatar_rect(b: Rect) -> Rect {
    Rect::from_min_size(b.min + Vec2::splat(BTN_PAD), Vec2::splat(AVATAR))
}

/// The name box of a profile button `b`.
fn name_rect(b: Rect) -> Rect {
    Rect::from_min_size(Pos2::new(b.left() + BTN_PAD, avatar_rect(b).bottom() + AVATAR_NAME_GAP), Vec2::new(AVATAR, NAME_H))
}

/// One line of `text` at most `width` wide, ended with "…" when longer.
fn one_line(painter: &egui::Painter, text: String, font: FontId, color: Color32, width: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
    job.wrap = egui::text::TextWrapping { max_width: width, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    painter.layout_job(job)
}

/// `rgba(r,g,b,a)` of `c` for the layout line, `a` from 0 to 1.
fn rgba(c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    format!("rgba({r},{g},{b},{:.2})", a as f32 / 255.0)
}

/// `x,y,w,h` of `r` for the layout line.
fn xywh(r: Rect) -> String {
    let n = |v: f32| format!("{}", (v * 10.0).round() / 10.0);
    format!("{},{},{},{}", n(r.left()), n(r.top()), n(r.width()), n(r.height()))
}

/// The bold family of the UI font when it is installed (title weight 700), else the regular one.
fn title_font(ctx: &egui::Context) -> (FontId, u16) {
    let bold = egui::FontFamily::Name(crate::subs_render::FAMILY_BOLD.into());
    let has_bold = ctx.fonts(|f| f.definitions().font_data.contains_key("subs-cjk-bold") && f.definitions().families.contains_key(&bold));
    if has_bold {
        (FontId::new(FONT_TITLE, bold), 700)
    } else {
        (FontId::proportional(FONT_TITLE), 400)
    }
}

/// State word of a button for the layout line.
fn state(hover: bool, focus: bool) -> &'static str {
    match (focus, hover) {
        (true, true) => "focus+hover",
        (true, false) => "focus",
        (false, true) => "hover",
        (false, false) => "normal",
    }
}

/// Draw the full-screen menu (REQ-UX-040, REQ-STY-009): the title, a centred group of profile
/// buttons (avatar picture or the first character of the name, and the name), the close button
/// of the switch menu, the key hint and the busy or error text. `avatar` gives the texture of a
/// profile picture when it is loaded. Neutral colours only (no service logo or colours).
pub fn draw(ui: &mut egui::Ui, area: Rect, p: &mut Profiles, avatar: &mut dyn FnMut(&egui::Context, ServiceId, &Profile) -> Option<egui::TextureId>) -> Option<Click> {
    let m = p.menu.as_ref()?;
    let service = m.service;
    let list = p.list(service).to_vec();
    let current = p.current(service);
    let n = list.len();
    let lay = Layout::new(area, n);
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, BG);
    let mut lines: Vec<(String, String)> = Vec::new();
    let log = p.layout.is_some();
    let (title_font, title_weight) = title_font(ui.ctx());
    let title = format!("{} 設定檔", service.label());
    let tg = painter.layout_no_wrap(title, title_font, FG);
    let title_r = Rect::from_center_size(lay.title.center(), Vec2::new(tg.size().x, TITLE_H));
    painter.galley(Pos2::new(title_r.left(), title_r.center().y - tg.size().y / 2.0), tg, FG);
    if log {
        let group = lay.btns.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(Rect::from_center_size(area.center(), Vec2::ZERO));
        let (l, r) = (group.left() - area.left(), area.right() - group.right());
        lines.push(("screen".into(), format!("screen={} bg={} cols={} rows={} group={} margin_l={l:.1} margin_r={r:.1} gap={GAP}", xywh(area), rgba(BG), lay.cols, lay.rows, xywh(group))));
        lines.push(("title".into(), format!("title={} font={FONT_TITLE} weight={title_weight} color={}", xywh(title_r), rgba(FG))));
    }
    let hint = if m.first { "選擇要使用的設定檔（方向鍵與 Enter，或用滑鼠點選）" } else { "切換設定檔（Esc：關閉）" };
    let (focus, busy, error, pin_open) = (m.focus, m.busy, m.error, m.pin.is_some());
    let mut click = None;
    for (i, prof) in list.iter().enumerate() {
        let b = lay.btns[i];
        let resp = ui.interact(b, egui::Id::unique(("profile-tile", i)), Sense::click());
        let hover = !pin_open && resp.hovered();
        if resp.clicked() && !pin_open {
            click = Some(Click::Pick(i));
        }
        if hover {
            painter.rect_filled(b, RADIUS_BTN, BTN_HOVER_BG);
        }
        let av = avatar_rect(b);
        match avatar(ui.ctx(), service, prof) {
            Some(tex) => {
                egui::Image::from_texture(egui::load::SizedTexture::new(tex, av.size())).corner_radius(RADIUS_AVATAR).paint_at(ui, av);
            }
            None => {
                painter.rect_filled(av, RADIUS_AVATAR, TILE_BG);
                let initial: String = prof.name.chars().next().map(String::from).unwrap_or_default();
                painter.text(av.center(), Align2::CENTER_CENTER, initial, FontId::proportional(FONT_INITIAL), FG);
            }
        }
        // A badge at the place `at` gives for its size; returns its rectangle.
        let badge = |text: &str, at: &dyn Fn(Vec2) -> Pos2| {
            let g = painter.layout_no_wrap(text.to_string(), FontId::proportional(FONT_BADGE), FG);
            let pad = Vec2::new(BADGE_PAD[0], BADGE_PAD[1]);
            let r = Rect::from_min_size(at(g.size() + 2.0 * pad), g.size() + 2.0 * pad);
            painter.rect_filled(r, RADIUS_BADGE, BADGE_BG);
            painter.galley(r.min + pad, g, FG);
            r
        };
        let top_right = |y: f32| move |s: Vec2| Pos2::new(av.right() - BADGE_INSET - s.x, y);
        let mut y = av.top() + BADGE_INSET;
        if prof.pin {
            // The lock mark of REQ-PRF-010, as text.
            y = badge("PIN 鎖", &top_right(y)).bottom() + BADGE_INSET;
        }
        if prof.kids {
            badge("兒童", &top_right(y));
        }
        if current == Some(i) {
            badge("使用中", &|s: Vec2| Pos2::new(av.center().x - s.x / 2.0, av.bottom() - BADGE_INSET - s.y));
        }
        let focused = i == focus;
        if focused {
            crate::browse_home::focus_ring(&painter, b, RADIUS_BTN);
        }
        let name_color = if hover || focused { FG } else { NAME };
        let nr = name_rect(b);
        let g = one_line(&painter, prof.name.clone(), FontId::proportional(FONT_NAME), name_color, nr.width());
        painter.galley(Pos2::new(nr.center().x - g.size().x / 2.0, nr.center().y - g.size().y / 2.0), g, name_color);
        if log {
            lines.push((format!("btn{i}"), format!("btn={} rect={} radius={RADIUS_BTN} pad={BTN_PAD} state={} bg={} avatar={} avatar_radius={RADIUS_AVATAR} name={} name_font={FONT_NAME} name_weight=400 name_color={}", i + 1, xywh(b), state(hover, focused), if hover { rgba(BTN_HOVER_BG) } else { "none".into() }, xywh(av), xywh(nr), rgba(name_color))));
        }
    }
    if log {
        lines.push(("focus".into(), format!("focus={} ring={} ring_w={FOCUS_W} ring_radius={RADIUS_BTN}", focus + 1, rgba(FOCUS))));
    }
    if !m.first && !pin_open {
        let label = "關閉（Esc）";
        let g = painter.layout_no_wrap(label.to_string(), FontId::proportional(FONT_CLOSE), FG);
        let r = Rect::from_center_size(Pos2::new(area.center().x, lay.close_y), Vec2::new(g.size().x + 2.0 * CLOSE_PAD[1], CLOSE_H));
        let resp = ui.interact(r, egui::Id::unique("profile-close"), Sense::click());
        let bg = if resp.hovered() { CLOSE_HOVER_BG } else { CLOSE_BG };
        painter.rect_filled(r, RADIUS_CLOSE, bg);
        painter.galley(r.center() - g.size() / 2.0, g, FG);
        if resp.clicked() {
            click = Some(Click::Close);
        }
        // The settings entry (UX-MERGED-MODE, REQ-MSV-070): right of the close button.
        let g2 = painter.layout_no_wrap("設定（S）".to_string(), FontId::proportional(FONT_CLOSE), FG);
        let r2 = Rect::from_center_size(Pos2::new(r.right() + 12.0 + (g2.size().x + 2.0 * CLOSE_PAD[1]) / 2.0, lay.close_y), Vec2::new(g2.size().x + 2.0 * CLOSE_PAD[1], CLOSE_H));
        let resp2 = ui.interact(r2, egui::Id::unique("profile-settings"), Sense::click());
        painter.rect_filled(r2, RADIUS_CLOSE, if resp2.hovered() { CLOSE_HOVER_BG } else { CLOSE_BG });
        painter.galley(r2.center() - g2.size() / 2.0, g2, FG);
        if resp2.clicked() {
            click = Some(Click::Settings);
        }
        if log {
            lines.push(("close".into(), format!("close={} radius={RADIUS_CLOSE} pad={},{} font={FONT_CLOSE} weight=400 color={} bg={} state={}", xywh(r), CLOSE_PAD[0], CLOSE_PAD[1], rgba(FG), rgba(bg), state(resp.hovered(), false))));
        }
    }
    let hint_y = lay.close_y + CLOSE_H / 2.0 + LINE_STEP;
    painter.text(Pos2::new(area.center().x, hint_y), Align2::CENTER_CENTER, hint, FontId::proportional(FONT_HINT), NAME);
    if busy && !pin_open {
        painter.text(Pos2::new(area.center().x, hint_y + LINE_STEP), Align2::CENTER_CENTER, "切換中…", FontId::proportional(FONT_STATUS), NAME);
    } else if let Some(e) = error {
        painter.text(Pos2::new(area.center().x, hint_y + LINE_STEP), Align2::CENTER_CENTER, e, FontId::proportional(FONT_STATUS), FG);
    }
    if let Some(b) = m.pin.as_ref() {
        let name = list.get(b.index).map_or(String::new(), |p| p.name.clone());
        let panel = Rect::from_center_size(area.center(), Vec2::new(460.0, 270.0));
        painter.rect_filled(area, 0.0, PIN_SCRIM);
        painter.rect_filled(panel, RADIUS_PIN_PANEL, PIN_PANEL_BG);
        painter.text(Pos2::new(panel.center().x, panel.top() + 36.0), Align2::CENTER_CENTER, format!("輸入「{name}」的 PIN"), FontId::proportional(FONT_PIN_TITLE), FG);
        // Mask characters only (REQ-PRF-015): the count of digits, never the digits.
        let field = Rect::from_center_size(Pos2::new(panel.center().x, panel.top() + 96.0), Vec2::new(260.0, 48.0));
        painter.rect_filled(field, RADIUS_PIN_FIELD, PIN_FIELD_BG);
        painter.rect_stroke(field, RADIUS_PIN_FIELD, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
        let masked: String = std::iter::repeat_n(MASK, b.pin.len()).collect();
        painter.text(field.center(), Align2::CENTER_CENTER, masked, FontId::proportional(FONT_PIN_MASK), FG);
        let msg = if busy {
            "確認中…"
        } else if b.wrong {
            "PIN 錯誤。再輸入 1 次，或按「取消」。"
        } else {
            "用數字鍵輸入 PIN。"
        };
        painter.text(Pos2::new(panel.center().x, panel.top() + 150.0), Align2::CENTER_CENTER, msg, FontId::proportional(FONT_PIN_MSG), if b.wrong { FG } else { DIM });
        let ok = Rect::from_center_size(Pos2::new(panel.center().x - 80.0, panel.bottom() - 44.0), Vec2::new(140.0, 40.0));
        let cancel = Rect::from_center_size(Pos2::new(panel.center().x + 80.0, panel.bottom() - 44.0), Vec2::new(140.0, 40.0));
        if ui.put(ok, egui::Button::new(egui::RichText::new("確定（Enter）").size(FONT_BUTTON))).clicked() {
            click = Some(Click::PinOk);
        }
        if ui.put(cancel, egui::Button::new(egui::RichText::new("取消（Esc）").size(FONT_BUTTON))).clicked() {
            click = Some(Click::PinCancel);
        }
    }
    if let Some(m) = p.menu.as_mut() {
        m.cols = lay.cols;
    }
    if let Some(last) = p.layout.as_mut() {
        for (kind, line) in lines {
            if last.get(&kind) != Some(&line) {
                eprintln!("[ui] layout profile {line}");
                last.insert(kind, line);
            }
        }
    }
    click
}

/// Apply a `Click` of `draw`.
pub fn click(p: &mut Profiles, c: Click) {
    match c {
        Click::Pick(i) => p.pick(i),
        Click::PinOk => p.pin_ok(),
        Click::PinCancel => p.pin_cancel(),
        Click::Close => p.close(),
        Click::Settings => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::{FakeSource, Source};
    use crate::catalog::CatalogError;
    use serde_json::Value;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")
    }

    fn fake() -> FakeSource {
        let mut f = FakeSource::load(&fixtures()).unwrap();
        f.delay = std::time::Duration::ZERO;
        f
    }

    /// The fixture's fake profiles: (id, PIN) of each.
    fn fixture_profiles() -> Vec<(String, Option<String>)> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join("profiles.json")).unwrap()).unwrap();
        v["profiles"].as_array().unwrap().iter().map(|p| (p["id"].as_str().unwrap().to_string(), p["pin"].as_str().map(str::to_string))).collect()
    }

    fn pin_profile() -> (usize, String) {
        fixture_profiles().into_iter().enumerate().find_map(|(i, (_, pin))| pin.map(|p| (i, p))).unwrap()
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("browse-profile-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("omniplay/services.json")
    }

    /// Run the requests of `p` on `src` (on this thread) until none is left.
    fn drive(p: &mut Profiles, src: &dyn Source) {
        while !p.reqs.is_empty() {
            for r in std::mem::take(&mut p.reqs) {
                let reply = match r {
                    Req::List(s) => Reply::Listed(s, src.profiles()),
                    Req::Switch { service, index, id, pin } => Reply::Switched { service, index, result: src.switch_profile(&id, pin) },
                };
                p.reply(reply);
            }
        }
    }

    fn typed(p: &mut Profiles, digits: &str) {
        for c in digits.chars() {
            p.key(MenuKey::Digit(c.to_digit(10).unwrap() as u8));
        }
    }

    const NF: ServiceId = ServiceId::Netflix;

    /// REQ-PRF-010, 011: no remembered profile gives the menu; the home waits for the choice; the
    /// choice is written (id only) and used at the next start without a menu.
    #[test]
    fn first_menu_then_remembered() {
        let path = tmp("first");
        let src = fake();
        let mut p = Profiles::new(&[NF], path.clone());
        drive(&mut p, &src);
        let m = p.menu.as_ref().expect("menu");
        assert!(m.first);
        assert_eq!(m.service, NF);
        assert!(p.ready.is_empty(), "home waits for the choice");
        assert_eq!(p.list(NF).len(), fixture_profiles().len());
        assert!(p.list(NF).len() >= 2 && p.list(NF).iter().any(|x| x.pin) && p.list(NF).iter().any(|x| x.kids));
        // Esc does not close the first menu.
        p.key(MenuKey::Esc);
        assert!(p.menu.is_some());
        p.key(MenuKey::Right);
        p.key(MenuKey::Enter);
        drive(&mut p, &src);
        assert!(p.menu.is_none());
        assert_eq!(p.ready, vec![NF]);
        assert!(p.changed.is_empty());
        assert_eq!(p.current(NF), Some(1));
        let ids = fixture_profiles();
        let cfg = ServicesConfig::load(&path).unwrap();
        assert_eq!(cfg.profile(NF), Some(ids[1].0.as_str()));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains(&p.list(NF)[1].name), "no profile name in services.json");

        // Next start: no menu, the remembered profile is switched to.
        let mut q = Profiles::new(&[NF], path.clone());
        drive(&mut q, &src);
        assert!(q.menu.is_none());
        assert_eq!(q.ready, vec![NF]);
        assert_eq!(q.current(NF), Some(1));
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    /// REQ-PRF-012: a remembered id that is not in the list gives the menu, and no error line.
    #[test]
    fn remembered_not_in_list_gives_menu() {
        let path = tmp("gone");
        let mut cfg = ServicesConfig::default();
        cfg.set_profile(NF, "NOT-IN-THE-LIST");
        cfg.save(&path).unwrap();
        let mut p = Profiles::new(&[NF], path.clone());
        drive(&mut p, &fake());
        assert!(p.menu.as_ref().is_some_and(|m| m.first));
        assert!(p.ready.is_empty());
        let logs = p.logs.join("\n").to_lowercase();
        assert!(!logs.contains("error") && !logs.contains("fail"), "{logs}");
        assert!(!logs.contains("not-in-the-list"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    /// A service without profiles: no menu, no switch entry, the home loads at once.
    #[test]
    fn unsupported_loads_at_once() {
        let path = tmp("none");
        let disney = FakeSource::load_disney(&fixtures()).unwrap().unwrap();
        let mut p = Profiles::new(&[ServiceId::Disney], path.clone());
        drive(&mut p, &disney);
        assert!(p.menu.is_none());
        assert_eq!(p.ready, vec![ServiceId::Disney]);
        assert!(!p.supported(ServiceId::Disney));
        assert!(!p.open_switch(ServiceId::Disney));
        assert!(!path.exists(), "nothing written");
    }

    /// REQ-PRF-015: wrong PIN keeps the box with the message; cancel keeps the profile; the
    /// right PIN switches. The box shows only the count of digits.
    #[test]
    fn pin_wrong_cancel_right() {
        let path = tmp("pin");
        let src = fake();
        let mut p = Profiles::new(&[NF], path.clone());
        drive(&mut p, &src);
        p.key(MenuKey::Enter);
        drive(&mut p, &src);
        p.ready.clear();
        assert_eq!(p.current(NF), Some(0));
        let (pi, pin) = pin_profile();
        assert!(p.open_switch(NF));
        p.pick(pi);
        assert!(p.pin_open());
        assert!(p.reqs.is_empty(), "nothing sent before the PIN");
        // Wrong PIN: a different digit string of the same length.
        let wrong: String = pin.chars().map(|c| if c == '1' { '2' } else { '1' }).collect();
        typed(&mut p, &wrong);
        assert_eq!(p.menu.as_ref().unwrap().pin.as_ref().unwrap().pin.len(), wrong.len());
        p.key(MenuKey::Enter);
        assert!(p.pin_open() && p.menu.as_ref().unwrap().pin.as_ref().unwrap().pin.is_empty(), "the box empties on send");
        drive(&mut p, &src);
        let b = p.menu.as_ref().unwrap().pin.as_ref().expect("still in the PIN box");
        assert!(b.wrong);
        assert_eq!(p.current(NF), Some(0));
        // Backspace removes one digit.
        typed(&mut p, "12");
        p.key(MenuKey::Backspace);
        assert_eq!(p.menu.as_ref().unwrap().pin.as_ref().unwrap().pin.expose(), "1");
        // Cancel: no switch, the profile stays.
        p.key(MenuKey::Esc);
        assert!(!p.pin_open());
        assert!(p.menu.is_some());
        p.key(MenuKey::Esc);
        assert!(p.menu.is_none());
        assert_eq!(p.current(NF), Some(0));
        assert!(p.changed.is_empty());
        // Again with the right PIN.
        assert!(p.open_switch(NF));
        p.pick(pi);
        typed(&mut p, &pin);
        p.key(MenuKey::Enter);
        drive(&mut p, &src);
        assert!(p.menu.is_none());
        assert_eq!(p.current(NF), Some(pi));
        assert_eq!(p.changed, vec![NF]);
        // REQ-PRF-016: no PIN and no id in the logs or in services.json.
        let ids = fixture_profiles();
        let logs = p.logs.join("\n");
        let file = std::fs::read_to_string(&path).unwrap();
        for s in [pin.as_str(), wrong.as_str()] {
            assert!(!logs.contains(s) && !file.contains(s), "PIN {s} found");
        }
        for (id, _) in &ids {
            assert!(!logs.contains(id.as_str()), "id in logs");
        }
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    /// A remembered PIN profile at start: its switch needs the PIN, so the menu opens with the
    /// PIN box of that profile.
    #[test]
    fn remembered_pin_profile_asks_pin() {
        let path = tmp("rpin");
        let (pi, pin) = pin_profile();
        let ids = fixture_profiles();
        let mut cfg = ServicesConfig::default();
        cfg.set_profile(NF, &ids[pi].0);
        cfg.save(&path).unwrap();
        let src = fake();
        let mut p = Profiles::new(&[NF], path.clone());
        drive(&mut p, &src);
        let m = p.menu.as_ref().expect("menu");
        assert!(m.first && m.pin.as_ref().is_some_and(|b| b.index == pi));
        typed(&mut p, &pin);
        p.key(MenuKey::Enter);
        drive(&mut p, &src);
        assert_eq!(p.ready, vec![NF]);
        assert_eq!(p.current(NF), Some(pi));
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    /// A failed switch shows a message on the menu; a failed list loads the home.
    #[test]
    fn failures() {
        let path = tmp("fail");
        let mut p = Profiles::new(&[NF], path.clone());
        p.reqs.clear();
        p.reply(Reply::Listed(NF, Err(ProfileError::Failed(CatalogError::Network))));
        assert!(p.menu.is_none());
        assert_eq!(p.ready, vec![NF]);
        assert!(!p.supported(NF));

        let src = fake();
        let mut p = Profiles::new(&[NF], path.clone());
        drive(&mut p, &src);
        p.key(MenuKey::Enter);
        let Some(Req::Switch { service, index, .. }) = p.reqs.pop() else { panic!("switch") };
        p.reply(Reply::Switched { service, index, result: Err(ProfileError::Failed(CatalogError::Network)) });
        let m = p.menu.as_ref().unwrap();
        assert!(m.error.is_some() && !m.busy);
        assert!(p.ready.is_empty() && p.current(NF).is_none());
        assert!(!path.exists());
    }

    /// Text events are zeroed and dropped while the PIN box is open.
    #[test]
    fn strip_text_events() {
        let mut ev = vec![egui::Event::Text("5".into()), egui::Event::Key { key: egui::Key::Num5, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }, egui::Event::Paste("99".into())];
        strip_text(&mut ev);
        assert_eq!(ev.len(), 1);
        assert!(matches!(ev[0], egui::Event::Key { key: egui::Key::Num5, .. }));
    }

    /// REQ-STY-009: at 913×901 the menu sits where the web page has it (UX-OBS-3 item 7): title
    /// y 363, buttons 96×125 from y 417 with gaps of 8, avatar 72 at +12, name at y 512, close row
    /// at y 578; the group has the same space left and right. Other sizes: same values, centred.
    #[test]
    fn layout_913x901() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(913.0, 901.0));
        for n in [3, 4, 5] {
            let l = Layout::new(area, n);
            assert_eq!((l.cols, l.rows), (n, 1));
            assert_eq!(l.title.top(), 363.0);
            assert_eq!(l.title.height(), 38.0);
            let (first, last) = (l.btns[0], l.btns[n - 1]);
            assert_eq!(first.top(), 417.0);
            assert_eq!(first.size(), Vec2::new(96.0, 125.0));
            assert_eq!(l.btns[1].left() - first.right(), 8.0);
            assert!((first.left() - (913.0 - last.right())).abs() < 0.01, "centred");
            assert_eq!(avatar_rect(first), Rect::from_min_size(first.min + Vec2::splat(12.0), Vec2::splat(72.0)));
            assert_eq!(name_rect(first).top(), 512.0);
            assert_eq!(l.close_y - 20.0, 578.0);
        }
        // The 5 buttons of the web page: x 201 (observed), here 200.5.
        assert!((Layout::new(area, 5).btns[0].left() - 201.0).abs() <= 1.0);
        let wide = Rect::from_min_size(Pos2::ZERO, Vec2::new(1888.0, 951.0));
        let l = Layout::new(wide, 3);
        assert_eq!(l.btns[0].size(), Vec2::new(96.0, 125.0));
        assert!((l.btns[0].left() - (1888.0 - l.btns[2].right())).abs() < 0.01);
        // Narrow: more lines, at least 24 at the sides.
        let narrow = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 600.0));
        let l = Layout::new(narrow, 4);
        assert_eq!((l.cols, l.rows), (2, 2));
        assert_eq!(l.btns[2].top() - l.btns[0].bottom(), 8.0);
        assert!(l.btns[0].left() >= 24.0 && l.title.top() >= 24.0);
    }

    /// Grid moves stay in the list.
    #[test]
    fn grid_moves() {
        let path = tmp("grid");
        let mut p = Profiles::new(&[NF], path);
        drive(&mut p, &fake());
        let n = p.list(NF).len();
        p.menu.as_mut().unwrap().cols = 2;
        p.key(MenuKey::Down);
        assert_eq!(p.menu.as_ref().unwrap().focus, 2.min(n - 1));
        p.key(MenuKey::Right);
        p.key(MenuKey::Right);
        p.key(MenuKey::Down);
        p.key(MenuKey::Down);
        assert!(p.menu.as_ref().unwrap().focus < n);
        p.key(MenuKey::Up);
        p.key(MenuKey::Up);
        p.key(MenuKey::Left);
        assert_eq!(p.menu.as_ref().unwrap().focus, 0);
    }

    const DS: ServiceId = ServiceId::Disney;

    /// F1, REQ-PRF-020: 2 services with profiles; the Disney+ list comes first, but the first
    /// menu is the Netflix one, and the Disney+ menu opens after the Netflix choice.
    #[test]
    fn menus_in_service_order() {
        let path = tmp("order");
        let list = fake().profiles().unwrap();
        let mut p = Profiles::new(&[DS, NF], path.clone());
        p.reqs.clear();
        p.reply(Reply::Listed(DS, Ok(list.clone())));
        assert!(p.menu.is_none(), "Disney+ waits for Netflix");
        assert!(p.ready.is_empty());
        p.reply(Reply::Listed(NF, Ok(list)));
        assert_eq!(p.menu.as_ref().map(|m| m.service), Some(NF));
        p.key(MenuKey::Enter);
        let Some(Req::Switch { service, index, .. }) = p.reqs.pop() else { panic!("switch") };
        assert_eq!(service, NF);
        p.reply(Reply::Switched { service, index, result: Ok(()) });
        assert_eq!(p.ready, vec![NF]);
        let m = p.menu.as_ref().expect("Disney+ menu");
        assert!(m.service == DS && m.first);
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    /// F1: a list with no answer holds the next menus at most `START_TIMEOUT`; then its home
    /// loads, the next menu opens, and the late answer is dropped.
    #[test]
    fn slow_list_times_out() {
        let path = tmp("slow");
        let list = fake().profiles().unwrap();
        let mut p = Profiles::new(&[NF, DS], path.clone());
        p.reqs.clear();
        p.reply(Reply::Listed(DS, Ok(list.clone())));
        let now = Instant::now();
        assert!(p.deadline(now).is_some_and(|d| d <= START_TIMEOUT));
        p.tick(now);
        assert!(p.menu.is_none() && p.ready.is_empty(), "no time out yet");
        p.tick(now + START_TIMEOUT);
        assert_eq!(p.ready, vec![NF]);
        assert!(!p.supported(NF));
        assert_eq!(p.menu.as_ref().map(|m| m.service), Some(DS));
        assert_eq!(p.deadline(now), None);
        p.reply(Reply::Listed(NF, Ok(list)));
        assert_eq!(p.menu.as_ref().map(|m| m.service), Some(DS));
        assert_eq!(p.ready, vec![NF]);
        assert!(p.logs.iter().any(|l| l.contains("late list reply dropped")));
        assert!(p.logs.iter().any(|l| l.contains(&format!("no answer in {} s", START_TIMEOUT.as_secs()))));
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    /// Every request gets a reply on the channel (a service without a source: `Unsupported`).
    #[test]
    fn worker_replies() {
        let src: Arc<dyn Source> = Arc::new(fake());
        let w = Worker::new(crate::browse::Sources::from([(NF, src)]), Arc::new(|| {}));
        w.run(Req::List(NF));
        w.run(Req::List(DS));
        let end = Instant::now() + Duration::from_secs(10);
        let mut got = Vec::new();
        while got.len() < 2 && Instant::now() < end {
            got.extend(w.poll());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(got.len(), 2);
        assert!(got.iter().any(|r| matches!(r, Reply::Listed(s, Ok(_)) if *s == NF)));
        assert!(got.iter().any(|r| matches!(r, Reply::Listed(s, Err(ProfileError::Unsupported)) if *s == DS)));
    }

    /// F3: `tick` never times out the start switch to a remembered profile; its late reply still
    /// goes to the start flow (the profile in use, the home loads, then the next menu).
    #[test]
    fn startup_switch_has_no_timeout() {
        let path = tmp("startup");
        let list = fake().profiles().unwrap();
        let mut cfg = ServicesConfig::default();
        cfg.set_profile(NF, &list[1].id);
        cfg.save(&path).unwrap();
        let mut p = Profiles::new(&[NF, DS], path.clone());
        p.reqs.clear();
        p.reply(Reply::Listed(NF, Ok(list.clone())));
        assert!(matches!(p.reqs.as_slice(), [Req::Switch { service: NF, index: 1, .. }]));
        p.reqs.clear();
        p.reply(Reply::Listed(DS, Ok(list)));
        let now = Instant::now();
        assert_eq!(p.deadline(now), None, "nothing timed while the start switch runs");
        p.tick(now + 10 * START_TIMEOUT);
        assert!(p.ready.is_empty() && p.menu.is_none(), "Netflix still switching: no time out, Disney+ waits");
        assert!(!p.open_switch(NF));
        p.reply(Reply::Switched { service: NF, index: 1, result: Ok(()) });
        assert_eq!(p.ready, vec![NF]);
        assert_eq!(p.current(NF), Some(1));
        assert_eq!(p.menu.as_ref().map(|m| m.service), Some(DS));
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    /// F3: a switch reply that the open menu did not ask for (nothing sent yet) does not close
    /// the menu and does not change `services.json`.
    #[test]
    fn switch_reply_not_asked_for_is_dropped() {
        let path = tmp("unasked");
        let src = fake();
        let mut p = Profiles::new(&[NF], path.clone());
        drive(&mut p, &src);
        // First menu, nothing sent: the reply does not close it and writes no file.
        p.reply(Reply::Switched { service: NF, index: 1, result: Ok(()) });
        assert!(p.menu.as_ref().is_some_and(|m| m.service == NF && !m.busy));
        assert!(p.ready.is_empty() && !path.exists());
        p.key(MenuKey::Enter);
        drive(&mut p, &src);
        assert_eq!(p.current(NF), Some(0));
        let before = std::fs::read_to_string(&path).unwrap();
        assert!(p.open_switch(NF));
        p.reply(Reply::Switched { service: NF, index: 2, result: Ok(()) });
        let m = p.menu.as_ref().expect("menu still open");
        assert!(!m.busy && m.service == NF);
        assert_eq!(p.current(NF), Some(0));
        assert!(p.changed.is_empty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        assert!(p.logs.iter().any(|l| l.contains("not asked for by a menu: dropped")));
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    /// M6: after `remove`, a late list or switch reply opens no menu and marks nothing ready;
    /// requests not yet sent go; an open PIN box closes; the menu of the next service opens.
    #[test]
    fn remove_drops_late_replies() {
        let path = tmp("remove");
        let list = fake().profiles().unwrap();
        // Late list reply: dropped.
        let mut p = Profiles::new(&[NF, DS], path.clone());
        p.remove(NF);
        assert!(p.reqs.iter().all(|r| matches!(r, Req::List(s) if *s == DS)), "the Netflix list request goes");
        p.reply(Reply::Listed(NF, Ok(list.clone())));
        assert!(p.menu.is_none() && p.ready.is_empty() && !p.supported(NF));
        assert!(p.logs.iter().any(|l| l == "profile service=netflix late list reply dropped"));
        // Disney+ no longer waits for Netflix.
        p.reply(Reply::Listed(DS, Ok(list.clone())));
        assert_eq!(p.menu.as_ref().map(|m| m.service), Some(DS));
        // Late start switch reply: dropped.
        let mut cfg = ServicesConfig::default();
        cfg.set_profile(NF, &list[0].id);
        cfg.save(&path).unwrap();
        let mut p = Profiles::new(&[NF], path.clone());
        p.reqs.clear();
        p.reply(Reply::Listed(NF, Ok(list.clone())));
        assert!(matches!(p.reqs.as_slice(), [Req::Switch { service: NF, .. }]));
        p.remove(NF);
        assert!(p.reqs.is_empty());
        p.reply(Reply::Switched { service: NF, index: 0, result: Ok(()) });
        assert!(p.menu.is_none() && p.ready.is_empty() && p.current(NF).is_none());
        // An open PIN box closes; the late reply is dropped.
        let src = fake();
        let path2 = tmp("remove-pin");
        let mut p = Profiles::new(&[NF], path2.clone());
        drive(&mut p, &src);
        p.key(MenuKey::Enter);
        drive(&mut p, &src);
        let (pi, _) = pin_profile();
        assert!(p.open_switch(NF));
        p.pick(pi);
        typed(&mut p, "12");
        assert!(p.pin_open());
        p.remove(NF);
        assert!(p.menu.is_none() && !p.pin_open());
        p.reply(Reply::Switched { service: NF, index: pi, result: Ok(()) });
        assert!(p.changed.is_empty() && p.menu.is_none());
        // Logs: the service id only, no profile id or name.
        for l in &p.logs {
            for x in &list {
                assert!(!l.contains(&x.id) && !l.contains(&x.name), "{l}");
            }
        }
        for d in [path, path2] {
            let _ = std::fs::remove_dir_all(d.parent().unwrap().parent().unwrap());
        }
    }

    /// M6: `add` runs the P2 start flow again: the remembered profile without a menu, else the
    /// first-choice menu.
    #[test]
    fn add_runs_start_flow() {
        let path = tmp("add");
        let src = fake();
        let mut p = Profiles::new(&[NF], path.clone());
        drive(&mut p, &src);
        p.key(MenuKey::Right);
        p.key(MenuKey::Enter);
        drive(&mut p, &src);
        p.ready.clear();
        p.remove(NF);
        p.add(NF);
        p.add(NF);
        assert!(matches!(p.reqs.as_slice(), [Req::List(NF)]), "one list request");
        // Remembered (#2 from the menu above): switched to without a menu.
        drive(&mut p, &src);
        assert!(p.menu.is_none());
        assert_eq!(p.ready, vec![NF]);
        assert_eq!(p.current(NF), Some(1));
        // Nothing remembered: the first-choice menu; the home waits.
        let path2 = tmp("add-none");
        let mut q = Profiles::new(&[], path2.clone());
        q.add(NF);
        drive(&mut q, &src);
        assert!(q.menu.as_ref().is_some_and(|m| m.first && m.service == NF));
        assert!(q.ready.is_empty());
        for d in [path, path2] {
            let _ = std::fs::remove_dir_all(d.parent().unwrap().parent().unwrap());
        }
    }

    /// A source whose login data file can be replaced (DEF-DSN-NOPLAYBACK): `token` is the index
    /// of the profile of the token. A switch to it sends no request (as `DisneyCatalog`); other
    /// switches go to the fake (the PIN check) and move the token. `calls` records the requests.
    struct TokenSource {
        inner: FakeSource,
        token: std::sync::Mutex<usize>,
        calls: std::sync::Mutex<Vec<String>>,
    }

    impl TokenSource {
        fn new() -> TokenSource {
            TokenSource { inner: fake(), token: std::sync::Mutex::new(0), calls: Default::default() }
        }
        /// Another program logged in: the token is of profile `i`.
        fn replace_login(&self, i: usize) {
            *self.token.lock().unwrap() = i;
        }
        fn token(&self) -> usize {
            *self.token.lock().unwrap()
        }
        fn calls(&self) -> Vec<String> {
            std::mem::take(&mut *self.calls.lock().unwrap())
        }
    }

    impl Source for TokenSource {
        fn home(&self, rows: usize, per_row: usize) -> crate::service::Res<crate::catalog::Home> {
            self.inner.home(rows, per_row)
        }
        fn row_op(&self, old: &crate::catalog::Row, from: u32, rows: usize, per_row: usize) -> crate::service::Res<crate::catalog::RowOutcome> {
            self.inner.row_op(old, from, rows, per_row)
        }
        fn details(&self, id: &str) -> crate::service::Res<crate::catalog::Details> {
            self.inner.details(id)
        }
        fn seasons(&self, show_id: &str) -> crate::service::Res<Vec<crate::catalog::Season>> {
            self.inner.seasons(show_id)
        }
        fn episodes(&self, season_id: &str, from: u32) -> crate::service::Res<crate::catalog::Page<crate::catalog::Episode>> {
            self.inner.episodes(season_id, from)
        }
        fn search(&self, term: &str, from: u32) -> crate::service::Res<crate::catalog::Page<crate::catalog::TitleRef>> {
            self.inner.search(term, from)
        }
        fn continue_watching(&self) -> crate::service::Res<Option<crate::catalog::Row>> {
            self.inner.continue_watching()
        }
        fn profiles(&self) -> Result<Vec<Profile>, ProfileError> {
            self.calls.lock().unwrap().push("list".into());
            self.inner.profiles()
        }
        fn switch_profile(&self, id: &str, pin: Option<Secret>) -> Result<(), ProfileError> {
            let list = self.inner.profiles()?;
            let i = list.iter().position(|p| p.id == id).unwrap();
            if self.token() == i {
                self.calls.lock().unwrap().push(format!("current #{}", i + 1));
                return Ok(());
            }
            self.calls.lock().unwrap().push(format!("switch #{}", i + 1));
            // The service wants the PIN of a PIN profile for every switch to it.
            if let Some(want) = &fixture_profiles()[i].1
                && pin.as_ref().is_none_or(|p| p.expose() != want.as_str())
            {
                return Err(ProfileError::WrongPin);
            }
            *self.token.lock().unwrap() = i;
            Ok(())
        }
    }

    /// Two profiles without a PIN (`a`, `b`) of the fixture.
    fn plain_profiles() -> (usize, usize) {
        let v: Vec<usize> = fixture_profiles().iter().enumerate().filter(|(_, (_, pin))| pin.is_none()).map(|(i, _)| i).collect();
        (v[0], v[1])
    }

    /// A fake login data file in a temp directory; the path is not compared as text.
    fn login_file(tag: &str) -> PathBuf {
        let dir = tmp(tag).parent().unwrap().to_path_buf();
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("login.json");
        std::fs::write(&f, "fake-login-data").unwrap();
        assert!(f.exists());
        f
    }

    /// Another program replaces the file: its modification time moves `secs` s on.
    fn touch(f: &std::path::Path, secs: u64) {
        let t = browse_relogin::mtime(f).unwrap() + Duration::from_secs(secs);
        std::fs::OpenOptions::new().write(true).open(f).unwrap().set_modified(t).unwrap();
    }

    /// DEF-DSN-NOPLAYBACK 1: the login data file is replaced while the window runs (the new token
    /// is of another profile): the watch sees the new modification time, the profile flow lists
    /// the profiles again, switches back to the remembered one, and then loads the home. Only
    /// the modification time is read; no id, name or path is in the logs.
    #[test]
    fn replaced_login_lists_again_and_switches_back() {
        let path = tmp("replaced");
        let (a, b) = plain_profiles();
        let ids = fixture_profiles();
        let mut cfg = ServicesConfig::default();
        cfg.set_profile(NF, &ids[a].0);
        cfg.save(&path).unwrap();
        let src = TokenSource::new();
        src.replace_login(a);
        let mut p = Profiles::new(&[NF], path.clone());
        drive_token(&mut p, &src);
        assert_eq!((p.current(NF), p.ready.clone()), (Some(a), vec![NF]));
        p.ready.clear();
        p.logs.clear();
        src.calls();

        let file = login_file("replaced-login");
        let mut w = LoginWatch::new([(NF, file.clone())]);
        assert!(w.poll().is_empty(), "nothing replaced yet");
        // The file is replaced; the new token is of profile `b`.
        touch(&file, 10);
        src.replace_login(b);
        assert_eq!(w.poll(), vec![NF]);
        assert!(w.poll().is_empty(), "reported once");
        // The home does not load before the profile flow is over.
        assert!(p.recheck(NF));
        assert!(p.ready.is_empty() && p.changed.is_empty());
        assert!(matches!(p.reqs.as_slice(), [Req::List(NF)]));
        drive_token(&mut p, &src);
        assert_eq!(src.calls(), ["list", &format!("switch #{}", a + 1)], "listed again, switched back");
        assert_eq!(src.token(), a);
        assert_eq!((p.current(NF), p.ready.clone(), p.menu.is_none()), (Some(a), vec![NF], true));
        // The log has the flow and `#n` only.
        let logs = p.logs.join("\n");
        assert!(logs.contains("profile service=netflix relogin: recheck"), "{logs}");
        for (id, _) in &ids {
            assert!(!logs.contains(id.as_str()), "id in the logs");
        }
        for pr in p.list(NF) {
            assert!(!logs.contains(pr.name.as_str()), "name in the logs");
        }
        // The token already of the remembered profile: no switch request.
        p.ready.clear();
        assert!(p.recheck(NF));
        drive_token(&mut p, &src);
        assert_eq!(src.calls(), ["list", &format!("current #{}", a + 1)]);
        assert_eq!(p.ready, vec![NF]);
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
        let _ = std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap());
    }

    /// `drive` for a `TokenSource`.
    fn drive_token(p: &mut Profiles, src: &TokenSource) {
        drive(p, src);
    }

    /// A change this program made (a profile switch rewrites the file) is the baseline, not a
    /// replacement; a change after it is one. A service with no file never reports.
    #[test]
    fn own_write_is_not_a_replacement() {
        let file = login_file("own");
        let mut w = LoginWatch::new([(NF, file.clone()), (ServiceId::Disney, file.with_file_name("none.json"))]);
        touch(&file, 5);
        w.rebase(NF);
        assert!(w.poll().is_empty(), "own write");
        touch(&file, 5);
        assert_eq!(w.poll(), vec![NF]);
        w.rebase(ServiceId::Netflix);
        assert!(w.poll().is_empty());
        let _ = std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap());
    }

    /// TD-DSN-TOKEN-SELFWRITE: a token refresh by this program (`save_tokens`) is not a
    /// replacement; a write by another program after it is.
    #[test]
    fn own_write_token_refresh_is_skipped() {
        let file = login_file("own-write");
        let tokens = |a: &str| crate::disney_auth::Tokens { access: crate::disney_auth::Secret::new(a), refresh: crate::disney_auth::Secret::new("r"), expires_at: 1 };
        crate::disney_auth::save_tokens(&file, &tokens("a1")).unwrap();
        let old = SystemTime::now() - Duration::from_secs(100);
        std::fs::OpenOptions::new().write(true).open(&file).unwrap().set_modified(old).unwrap();
        let mut w = LoginWatch::new([(ServiceId::Disney, file.clone())]);
        assert!(w.poll().is_empty());
        crate::disney_auth::save_tokens(&file, &tokens("a2")).unwrap();
        assert!(crate::disney_auth::own_write(&file).is_some());
        assert!(w.poll().is_empty(), "own write skipped");
        touch(&file, 7);
        assert_eq!(w.poll(), vec![ServiceId::Disney], "external write");
        assert!(w.poll().is_empty());
        let _ = std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap());
    }

    /// DEF-RELOGIN-POLL-RACE: without a `Watch`, `poll` skips this program's own write and
    /// reports an external change of the time.
    #[test]
    fn poll_without_watch_uses_external_change() {
        let file = login_file("poll-race");
        let tokens = crate::disney_auth::Tokens { access: crate::disney_auth::Secret::new("a"), refresh: crate::disney_auth::Secret::new("r"), expires_at: 1 };
        crate::disney_auth::save_tokens(&file, &tokens).unwrap();
        let old = SystemTime::now() - Duration::from_secs(100);
        std::fs::OpenOptions::new().write(true).open(&file).unwrap().set_modified(old).unwrap();
        let mut w = LoginWatch::new([(ServiceId::Disney, file.clone())]);
        crate::disney_auth::save_tokens(&file, &tokens).unwrap();
        assert!(w.poll().is_empty(), "own write");
        touch(&file, 9);
        assert_eq!(w.poll(), vec![ServiceId::Disney], "external time");
        let _ = std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap());
    }

    /// DEF-DSN-NOPLAYBACK 2: the remembered profile has a PIN: the profile flow after a replaced
    /// login opens the PIN box and the home does not load until the PIN is right.
    #[test]
    fn replaced_login_remembered_pin_opens_pin_box() {
        let path = tmp("replaced-pin");
        let (pi, pin) = pin_profile();
        let (a, _) = plain_profiles();
        let ids = fixture_profiles();
        let mut cfg = ServicesConfig::default();
        cfg.set_profile(NF, &ids[pi].0);
        cfg.save(&path).unwrap();
        let src = TokenSource::new();
        src.replace_login(a);
        let mut p = Profiles::new(&[NF], path.clone());
        drive_token(&mut p, &src);
        assert!(p.pin_open(), "the start asks the PIN");
        typed(&mut p, &pin);
        p.pin_ok();
        drive_token(&mut p, &src);
        assert_eq!((p.current(NF), p.ready.clone()), (Some(pi), vec![NF]));
        p.ready.clear();
        // Another program logged in as another profile.
        src.replace_login(a);
        assert!(p.recheck(NF));
        drive_token(&mut p, &src);
        assert!(p.pin_open(), "the PIN box opens");
        assert!(p.ready.is_empty() && p.changed.is_empty(), "no home, no play before the PIN");
        assert_eq!(src.token(), a, "not switched without the PIN");
        typed(&mut p, &pin);
        p.pin_ok();
        drive_token(&mut p, &src);
        assert!(p.menu.is_none());
        assert_eq!((p.current(NF), p.ready.clone(), src.token()), (Some(pi), vec![NF], pi));
        let logs = p.logs.join("\n");
        assert!(!logs.contains(pin.as_str()));
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    /// `recheck` starts only for a service with profiles whose flow is over and has no menu.
    #[test]
    fn recheck_only_when_settled() {
        let path = tmp("recheck-state");
        let src = TokenSource::new();
        let mut p = Profiles::new(&[NF], path.clone());
        assert!(!p.recheck(NF), "list not back yet");
        assert!(!p.recheck(ServiceId::Disney), "not in the window");
        drive_token(&mut p, &src);
        assert!(p.menu.as_ref().is_some_and(|m| m.first));
        assert!(!p.recheck(NF), "the first-choice menu is open");
        p.key(MenuKey::Enter);
        drive_token(&mut p, &src);
        assert!(p.open_switch(NF));
        assert!(!p.recheck(NF), "a switch menu is open");
        p.close();
        assert!(p.recheck(NF));
        // A service without profiles: no flow.
        let disney = FakeSource::load_disney(&fixtures()).unwrap().unwrap();
        let mut q = Profiles::new(&[ServiceId::Disney], tmp("recheck-none"));
        drive(&mut q, &disney);
        assert!(!q.recheck(ServiceId::Disney));
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }
}
