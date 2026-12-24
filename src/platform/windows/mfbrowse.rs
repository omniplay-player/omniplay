//! Playback of `browse` on Windows through path B ([`mfplay::Player`]) in a window of its own,
//! over the browse window, on its own thread. The content is `mfcontent`: the public PlayReady
//! test content (`browse --fake`, X1-WIN-PLAY-TEST, lead decision 160) or a Netflix title
//! (X1-windows-play, REQ-XPL-034). SL2000, a temporary session. The hard limits are those of
//! `mfplay` (REQ-XPL-032): no picture and no sound comes into this process. A failure ends the
//! playback; there is no other path. After a sleep or a hardware context reset the key session
//! is made again (`nfsession`).
//!
//! Keys (player window or browse window): Space/K pause, Left/Right 10 s, M mute, F full screen,
//! Esc leave full screen or back, Q back. `OMNIPLAY_NO_AUDIO=1`: the engine starts muted (the
//! system volume is not changed). Test only (test content): `NFVIEW_WIN_PLAY_FAIL`
//! (`mfcontent::Test`).

use super::mfcontent::{Content, Login, Netflix, Opened, Segments, Test};
use super::mfdash;
use super::mfplay::{self, Out, Player};
use super::nfprobe::safe_error;
use super::nfsession::{self, Outcome, SleepWatch};
use crate::browse_external::{self as ext, Command, Event};
use crate::playreport::Snapshot;
use anyhow::{anyhow, bail, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, SetForegroundWindow, SetWindowPos, SetWindowTextW, SWP_NOZORDER};
use windows::core::PCWSTR;

/// Played media kept in the source buffers, in seconds.
const KEEP: f64 = 30.0;
/// The log line of the position, and the trim of the buffers.
const EVERY: Duration = Duration::from_secs(5);
/// No playing state this long after the start: a failure.
const START_LIMIT: Duration = Duration::from_secs(45);
/// A drop waits this long for a thread without a license, and this long for one with a license
/// request or a license: the release has to go out before the program ends.
const STOP_GRACE: Duration = Duration::from_secs(2);
const RELEASE_LIMIT: Duration = Duration::from_secs(60);

type Wake = Arc<dyn Fn() + Send + Sync>;

struct Handle {
    cmds: Sender<Command>,
    events: Receiver<Event>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    over: bool,
    /// A license is being asked for or is held (`nfsession::Held`).
    busy: Arc<AtomicBool>,
}

impl ext::Session for Handle {
    fn poll(&mut self) -> Option<Event> {
        match self.events.try_recv() {
            Ok(e) => {
                self.over |= !matches!(e, Event::Playing);
                Some(e)
            }
            // The thread ended without its last event (a panic).
            Err(TryRecvError::Disconnected) if !self.over => {
                self.over = true;
                Some(Event::Failed(ext::error_text("播放器意外結束")))
            }
            Err(_) => None,
        }
    }

    fn send(&mut self, c: Command) {
        let _ = self.cmds.send(c);
    }
}

impl Drop for Handle {
    /// Stop, and wait for the session to close and its license to be released. A thread that
    /// is still in a request before the license is left to end by itself: it checks the flag
    /// before it asks for one or opens a window.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let Some(t) = self.thread.take() else { return };
        if !nfsession::wait_end(t, &self.busy, STOP_GRACE, RELEASE_LIMIT) && self.busy.load(Ordering::SeqCst) {
            eprintln!("[mfplay] the session did not end in {} s", RELEASE_LIMIT.as_secs());
        }
    }
}

/// The player of `browse --fake` ([`ext::Player`]): the test content.
pub fn start(req: ext::Start, wake: Wake) -> Box<dyn ext::Session> {
    spawn(req, wake, |_, _| Box::new(Test))
}

/// The player of `browse` with the real account: the Netflix title of `req`.
pub fn netflix(login: Login) -> ext::Player {
    Arc::new(move |req: ext::Start, wake: Wake| {
        let login = login.clone();
        spawn(req, wake, move |req, busy| Box::new(Netflix::new(login, req.play.clone(), busy)))
    })
}

fn spawn(req: ext::Start, wake: Wake, content: impl FnOnce(&ext::Start, Arc<AtomicBool>) -> Box<dyn Content> + Send + 'static) -> Box<dyn ext::Session> {
    let (cmds, rx) = channel();
    let (tx, events) = channel();
    let stop = Arc::new(AtomicBool::new(false));
    let busy = Arc::new(AtomicBool::new(false));
    let (flag, held) = (stop.clone(), busy.clone());
    let spawned = std::thread::Builder::new().name("mfbrowse".into()).spawn(move || {
        let mut step = "開始播放";
        let send = |e: Event| {
            let _ = tx.send(e);
            wake();
        };
        let mut content = content(&req, held);
        match run(content.as_mut(), &req, &rx, &flag, &send, &mut step) {
            Ok(via) => {
                eprintln!("[mfplay] end via={via}");
                send(Event::Ended(via));
            }
            Err(e) => {
                let e = safe_error(&format!("{e:#}"));
                eprintln!("[mfplay] playback failed: {e}");
                send(Event::Failed(ext::error_text(&format!("{step}失敗（{e}）"))));
            }
        }
    });
    let thread = spawned.inspect_err(|e| eprintln!("[mfplay] no thread: {e}")).ok();
    Box::new(Handle { cmds, events, stop, thread, over: false, busy })
}

/// The window in front, when it is one of this process (the browse window).
fn browse_window() -> Option<(HWND, RECT)> {
    // SAFETY: queries on the foreground window, which may be any window or none.
    unsafe {
        let h = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let mut r = RECT::default();
        (pid == std::process::id() && GetWindowRect(h, &mut r).is_ok()).then_some((h, r))
    }
}

/// The segment download of 1 track: a thread that answers each `(generation, index)`.
fn worker(idx: usize, t: Arc<dyn Segments>, tx: Sender<(usize, u32, Result<Vec<u8>>)>) -> Sender<(u32, usize)> {
    let (ask, rx) = channel::<(u32, usize)>();
    std::thread::spawn(move || {
        while let Ok(mut ask) = rx.recv() {
            // After seeks only the newest request counts: the older ones are dropped unread.
            while let Ok(newer) = rx.try_recv() {
                ask = newer;
            }
            let (round, n) = ask;
            let r = t.fetch(n).map_err(|e| anyhow!("track {idx}: {e:#}"));
            if tx.send((idx, round, r)).is_err() {
                return;
            }
        }
    });
    ask
}

fn command_of(vk: u16) -> Option<Command> {
    Some(match vk {
        0x20 | 0x4B => Command::PlayPause,
        0x25 => Command::SeekBy(-ext::SEEK_STEP),
        0x27 => Command::SeekBy(ext::SEEK_STEP),
        0x4D => Command::Mute,
        0x46 => Command::Fullscreen,
        0x1B => Command::Escape,
        0x51 => Command::Quit,
        _ => return None,
    })
}

fn clock(s: f64) -> String {
    format!("{:02}:{:02}", s as u64 / 60, s as u64 % 60)
}

fn set_title(hwnd: HWND, s: &str) {
    let w: Vec<u16> = s.encode_utf16().chain([0]).collect();
    // SAFETY: our live window and a terminated string.
    let _ = unsafe { SetWindowTextW(hwnd, PCWSTR(w.as_ptr())) };
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetTickCount64() -> u64;
    fn QueryUnbiasedInterruptTime(time: *mut u64) -> i32;
}

/// Milliseconds since the computer started: with the time it slept, and without.
fn uptime() -> (u64, u64) {
    let mut awake = 0u64;
    // SAFETY: 2 calls of kernel32 that only write the out value.
    let total = unsafe {
        QueryUnbiasedInterruptTime(&mut awake);
        GetTickCount64()
    };
    (total, awake / 10_000)
}

/// What stays over a rebuild of the key session.
#[derive(Default)]
struct Keep {
    playing_sent: bool,
    muted: bool,
    fullscreen: bool,
    paused: bool,
}

/// Play until the user goes back, the film ends or a step fails. `Ok`: how it ended.
/// `step`: the step under way, for the error text.
fn run(content: &mut dyn Content, req: &ext::Start, cmds: &Receiver<Command>, stop: &AtomicBool, send: &impl Fn(Event), step: &mut &'static str) -> Result<&'static str> {
    mfplay::startup()?;
    // The end events of the playback before go out before this one starts.
    crate::events::wait_sent();
    let mut keep = Keep { muted: crate::userenv::flag(crate::userenv::NO_AUDIO), fullscreen: req.fullscreen, ..Keep::default() };
    if keep.muted {
        eprintln!("[mfplay] muted");
    }
    let over = browse_window();
    let via = nfsession::run_sessions(f64::from(req.play.start_s), |at, again| {
        session(content, req, cmds, stop, send, step, &mut keep, over, at, again)
    });
    if let Some((h, _)) = over {
        // SAFETY: a focus request; the window may be gone.
        let _ = unsafe { SetForegroundWindow(h) };
    }
    via
}

/// 1 key session, from `at` seconds. It has released its license and closed its CDM session
/// when it returns.
#[allow(clippy::too_many_arguments)]
fn session(
    content: &mut dyn Content,
    req: &ext::Start,
    cmds: &Receiver<Command>,
    stop: &AtomicBool,
    send: &impl Fn(Event),
    step: &mut &'static str,
    keep: &mut Keep,
    over: Option<(HWND, RECT)>,
    at: f64,
    again: bool,
) -> Result<Outcome> {
    let stopped = || stop.load(Ordering::SeqCst);
    let Some(Opened { media, pssh, inits, tracks, level }) = content.open(at, again, step, &stopped)? else {
        return Ok(Outcome::Ended("stop"));
    };
    let duration = media.duration;
    let at = at.min((duration - 0.5).max(0.0));
    if stopped() {
        return Ok(Outcome::Ended("stop"));
    }
    *step = "取得授權";
    let (keys, level) = mfplay::media_keys(&[level], &media)?;
    if stopped() {
        return Ok(Outcome::Ended("stop"));
    }
    let mut player = Player::new(keys, media, &pssh, &req.title)?;
    let hwnd = player.hwnd();
    // SAFETY: position and focus of our new window.
    unsafe {
        if let Some((_, r)) = over {
            let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER);
        }
        let _ = SetForegroundWindow(hwnd);
    }
    if keep.fullscreen {
        player.set_fullscreen(true);
    }
    player.set_muted(keep.muted);
    player.start_at(at);
    let [vinit, ainit] = inits;
    player.push(0, Some(vinit));
    player.push(1, Some(ainit));

    let mut last_at = at;
    let mut slept = false;
    let r = drive(content, req, &mut player, &tracks, level, cmds, stop, send, step, keep, duration, at, &mut last_at, &mut slept);
    // Stop and release first, then the CDM session (the drop of the player).
    content.end(slept);
    drop(player);
    eprintln!("[mfplay] session closed");
    match r {
        Ok(Some(via)) => Ok(Outcome::Ended(via)),
        // Slept.
        Ok(None) => Ok(Outcome::Rebuild { at: last_at }),
        Err(e) if keep.playing_sent && nfsession::hardware_reset(&format!("{e:#}")) => {
            eprintln!("[mfplay] hardware context reset: {}", safe_error(&format!("{e:#}")));
            Ok(Outcome::Rebuild { at: last_at })
        }
        Err(e) => Err(e),
    }
}

/// The loop of 1 key session. `Some`: how the playback ended. `None`: the computer slept.
#[allow(clippy::too_many_arguments)]
fn drive(
    content: &mut dyn Content,
    req: &ext::Start,
    player: &mut Player,
    tracks: &[Arc<dyn Segments>; 2],
    level: mfdash::Level,
    cmds: &Receiver<Command>,
    stop: &AtomicBool,
    send: &impl Fn(Event),
    step: &mut &'static str,
    keep: &mut Keep,
    duration: f64,
    at: f64,
    last_at: &mut f64,
    slept: &mut bool,
) -> Result<Option<&'static str>> {
    let stopped = || stop.load(Ordering::SeqCst);
    let hwnd = player.hwnd();
    let (tx, got) = channel();
    let ask = [worker(0, tracks[0].clone(), tx.clone()), worker(1, tracks[1].clone(), tx)];
    let mut next = [tracks[0].at(at), tracks[1].at(at)];
    let (mut busy, mut round) = ([false; 2], 0u32);
    let start = Instant::now();
    let (mut playing, mut last, mut title_at, mut seeks) = (false, Instant::now(), Instant::now(), 0u64);
    let (total, awake) = uptime();
    let mut watch = SleepWatch::new(total, awake);

    loop {
        let (total, awake) = uptime();
        if watch.slept(total, awake) && playing {
            eprintln!("[mfplay] the computer slept: t={last_at:.1}");
            *slept = true;
            return Ok(None);
        }
        match player.step()? {
            Out::Closed => return Ok(Some("window")),
            Out::Challenge(msg, kind) => {
                if content.key_message(player, &msg, kind, level, &stopped)? {
                    *step = "播放";
                }
            }
            Out::License(Ok(lic)) => {
                eprintln!("{}", mfdash::line_len("license", lic.len()));
                if let Err(code) = player.update(&lic) {
                    eprintln!("{}", mfdash::line_license_error(&code));
                    bail!("code={code}");
                }
                eprintln!("{}", mfdash::line_license_ok(level));
                *step = "播放";
            }
            Out::License(Err(code)) => {
                eprintln!("{}", mfdash::line_license_error(&code));
                bail!("code={code}");
            }
            Out::Nothing => {}
        }
        if stopped() {
            return Ok(Some("stop"));
        }

        let keys: Vec<Command> = player.pressed().into_iter().filter_map(command_of).collect();
        let mut back = None;
        for c in keys.into_iter().chain(std::iter::from_fn(|| cmds.try_recv().ok())) {
            match c {
                Command::Escape if player.is_fullscreen() => player.set_fullscreen(false),
                Command::Escape => back = Some("Esc"),
                Command::Quit => back = Some("Q"),
                Command::Fullscreen => player.set_fullscreen(!player.is_fullscreen()),
                Command::Mute => {
                    keep.muted = !keep.muted;
                    player.set_muted(keep.muted);
                    eprintln!("[mfplay] mute {}", if keep.muted { "on" } else { "off" });
                }
                // Before the first frame there is nothing to pause or seek.
                Command::PlayPause if playing => {
                    let pause = !player.is_paused();
                    player.set_paused(pause);
                    keep.paused = pause;
                    eprintln!("[mfplay] {} t={:.1}", if pause { "pause" } else { "resume" }, player.time());
                }
                Command::SeekBy(d) if playing => {
                    let from = player.time();
                    let to = mfdash::seek_target(from, d, duration);
                    eprintln!("[mfplay] seek from={from:.1} to={to:.1}");
                    player.seek(to)?;
                    seeks += 1;
                    round += 1;
                    for i in 0..2 {
                        next[i] = tracks[i].at(to);
                        busy[i] = false;
                    }
                }
                Command::PlayPause | Command::SeekBy(_) => {}
            }
        }
        keep.fullscreen = player.is_fullscreen();
        if let Some(via) = back {
            return Ok(Some(via));
        }

        while let Ok((i, r, data)) = got.try_recv() {
            if r == round {
                busy[i] = false;
                *step = "下載影片";
                player.push(i, Some(data?));
                *step = "播放";
            }
        }
        for i in 0..2 {
            if busy[i] || !player.wants(i) {
                continue;
            }
            if next[i] >= tracks[i].count() {
                player.push(i, None);
                continue;
            }
            let _ = ask[i].send((round, next[i]));
            next[i] += 1;
            busy[i] = true;
        }

        if !playing && player.played().is_some() {
            playing = true;
            if keep.paused {
                player.set_paused(true);
            }
            if !std::mem::replace(&mut keep.playing_sent, true) {
                send(Event::Playing);
            }
        }
        if !playing && start.elapsed() > START_LIMIT {
            bail!("no playback after {} s", START_LIMIT.as_secs());
        }
        if playing {
            *last_at = player.time();
            content.tick(Snapshot { position_s: Some(*last_at), paused: player.is_paused(), ended: player.ended(), audio_track: 0, seeks });
        }
        if player.ended() {
            return Ok(Some("ended"));
        }
        if playing && title_at.elapsed() >= Duration::from_millis(500) {
            title_at = Instant::now();
            let state = if player.is_paused() { "　暫停" } else { "" };
            set_title(hwnd, &format!("{}　{} / {}{state}", req.title, clock(player.time()), clock(duration)));
        }
        if playing && last.elapsed() >= EVERY {
            last = Instant::now();
            let (shown, dropped) = player.frames();
            eprintln!("[mfplay] position t={:.1} paused={} frames={shown} dropped={dropped}", player.time(), player.is_paused());
            player.trim(KEEP);
        }
    }
}
