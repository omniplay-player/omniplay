//! Playback of `browse` on Windows through path B ([`mfplay::Player`]) in a window of its own,
//! over the browse window, on its own thread. The content is `mfcontent`: the public PlayReady
//! test content (`browse --fake`, X1-WIN-PLAY-TEST, lead decision 160) or a Netflix title
//! (X1-windows-play, REQ-XPL-034). SL2000, a temporary session. The hard limits are those of
//! `mfplay` (REQ-XPL-032): no picture and no sound comes into this process. A failure ends the
//! playback; there is no other path. After a sleep or a hardware context reset the key session
//! is made again (`nfsession`).
//!
//! The screen over the video is the Linux playback screen (X1-windows-ui, REQ-XPL-035):
//! [`ui::Player`] in the UI layer ([`Overlay`]), with its keys, control bar, menus and
//! subtitles. Keys of the browse window go to it too. `Q` and the end of the film are as on
//! Linux: `Q` while playing goes back, the end shows the post-play screen, where `Q` ends the
//! program. The audio menu has
//! the tracks of the title (the test content: fake entries, [`mfmedia::Fakes`]). The subtitle
//! menu has the subtitle tracks of a Netflix title (the test content: fake files).
//! `OMNIPLAY_NO_AUDIO=1`: the engine stays muted (the system volume is not changed).
//!
//! Test only (test content): `NFVIEW_WIN_PLAY_FAIL` and `NFVIEW_WIN_PLAY_CLEAR`
//! (`mfcontent::Test`).
//! `NFVIEW_WIN_PLAYER_SCRIPT` runs `NFVIEW_UI_SCRIPT` actions in the player.

use super::mfcontent::{AudioChoice, Content, Login, Netflix, Opened, Segments, Test};
use super::mfdash;
use super::mfmedia::{self, Fakes, Op, Remote, Shared, State};
use super::mfoverlay::Overlay;
use super::mfplay::{self, Out, Player};
use super::nfprobe::safe_error;
use super::nfsession::{self, Outcome, SleepWatch};
use crate::browse_external::{self as ext, Command, Event};
use crate::playreport::Snapshot;
use crate::service::ServiceId;
use crate::ui::{self, PlayerState, SubSource, SubSrc};
use anyhow::{anyhow, bail, Context, Result};
use eframe::egui::{self, Key, Modifiers};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, SetForegroundWindow, SetWindowTextW};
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

/// The subtitle settings of the `browse` command. The language is read at each start (`screen`).
#[derive(Clone, Debug)]
pub struct Style {
    pub sub_bg_opacity: u8,
}

/// The player of `browse --fake` ([`ext::Player`]): the test content.
pub fn start(req: ext::Start, wake: Wake, style: Style) -> Box<dyn ext::Session> {
    spawn(req, wake, style, |_, _| Box::new(Test))
}

/// The player of `browse` with the real account: the Netflix title of `req`.
pub fn netflix(login: Login, style: Style) -> ext::Player {
    Arc::new(move |req: ext::Start, wake: Wake| {
        let login = login.clone();
        spawn(req, wake, style.clone(), move |req, busy| Box::new(Netflix::new(login, req.play.clone(), busy)))
    })
}

fn spawn(req: ext::Start, wake: Wake, style: Style, content: impl FnOnce(&ext::Start, Arc<AtomicBool>) -> Box<dyn Content> + Send + 'static) -> Box<dyn ext::Session> {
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
        match run(content.as_mut(), &req, &style, &rx, &flag, &send, &mut step) {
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

/// The segment download of 1 track: a thread that answers each `(generation, index)`; no index:
/// the init segment.
fn worker(idx: usize, t: Arc<dyn Segments>, tx: Sender<(usize, u32, Result<Vec<u8>>)>) -> Sender<(u32, Option<usize>)> {
    let (ask, rx) = channel::<(u32, Option<usize>)>();
    std::thread::spawn(move || {
        while let Ok(mut ask) = rx.recv() {
            // After seeks only the newest request counts: the older ones are dropped unread.
            while let Ok(newer) = rx.try_recv() {
                ask = newer;
            }
            let (round, n) = ask;
            let r = n.map_or_else(|| t.init(), |n| t.fetch(n)).map_err(|e| anyhow!("track {idx}: {e:#}"));
            if tx.send((idx, round, r)).is_err() {
                return;
            }
        }
    });
    ask
}

/// The key of a command of the browse window, as the player screen takes it.
fn key_of(c: Command) -> Key {
    match c {
        Command::PlayPause => Key::Space,
        Command::SeekBy(d) if d < 0.0 => Key::ArrowLeft,
        Command::SeekBy(_) => Key::ArrowRight,
        Command::Mute => Key::M,
        Command::Fullscreen => Key::F,
        Command::Escape => Key::Escape,
        Command::Quit => Key::Q,
    }
}

/// The fake subtitle files of the test film, in a directory of this process.
struct FakeSubs(Vec<PathBuf>);

impl FakeSubs {
    /// No entries: no directory and no file.
    fn write(entries: &[(&str, &str)], duration: f64) -> Result<(FakeSubs, Vec<SubSource>)> {
        let dir = std::env::temp_dir().join(format!("omniplay-test-subs-{}", std::process::id()));
        if !entries.is_empty() {
            std::fs::create_dir_all(&dir).context("test subtitle directory")?;
        }
        let mut files = FakeSubs(Vec::new());
        let mut subs = Vec::new();
        for &(lang, text) in entries {
            let path = dir.join(format!("{lang}.vtt"));
            std::fs::write(&path, mfmedia::fake_vtt(text, duration)).context("test subtitle file")?;
            files.0.push(path.clone());
            subs.push(SubSource { lang: lang.to_string(), name: lang.to_string(), forced: false, kind: crate::player_next::SubKind::Regular, src: SubSrc::File(path) });
        }
        Ok((files, subs))
    }
}

impl Drop for FakeSubs {
    fn drop(&mut self) {
        for f in &self.0 {
            let _ = std::fs::remove_file(f);
        }
        if let Some(dir) = self.0.first().and_then(|f| f.parent()) {
            let _ = std::fs::remove_dir(dir);
        }
    }
}

/// The subtitle menu entries after "關閉": the tracks of the title, then the fake files of the
/// test content.
fn sub_entries(mut subs: Vec<SubSource>, fakes: Fakes, duration: f64) -> Result<(FakeSubs, Vec<SubSource>)> {
    let (files, fake) = FakeSubs::write(fakes.subs, duration)?;
    subs.extend(fake);
    Ok((files, subs))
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
    /// The choices in the screen, which is made again for each key session.
    speed: Option<f64>,
    sub: Option<String>,
    /// The name of the audio track the user chose.
    audio: Option<String>,
}

/// The entry of the chosen audio track in a new list; the first (the default) without one.
fn kept_audio(names: &[String], chosen: Option<&str>) -> usize {
    chosen.and_then(|c| names.iter().position(|n| n == c)).unwrap_or(0)
}

/// Play until the user goes back, the film ends or a step fails. `Ok`: how it ended.
/// `step`: the step under way, for the error text.
fn run(content: &mut dyn Content, req: &ext::Start, style: &Style, cmds: &Receiver<Command>, stop: &AtomicBool, send: &impl Fn(Event), step: &mut &'static str) -> Result<&'static str> {
    mfplay::startup()?;
    // The end events of the playback before go out before this one starts.
    crate::events::wait_sent();
    let mut keep = Keep { muted: crate::userenv::flag(crate::userenv::NO_AUDIO), fullscreen: req.fullscreen, ..Keep::default() };
    if keep.muted {
        eprintln!("[mfplay] muted");
    }
    let over = browse_window();
    let via = nfsession::run_sessions(f64::from(req.play.start_s), |at, again| {
        session(content, req, style, cmds, stop, send, step, &mut keep, over, at, again)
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
    style: &Style,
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
    let Some(Opened { media, pssh, inits, video, audio, subs, level }) = content.open(at, again, step, &stopped)? else {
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
    let mut player = Player::new(keys, media, pssh.as_deref(), &req.title)?;
    let hwnd = player.hwnd();
    player.place(over.map(|(_, r)| r));
    // SAFETY: focus of our new window.
    let _ = unsafe { SetForegroundWindow(hwnd) };
    if keep.fullscreen {
        player.set_fullscreen(true);
    }
    player.set_muted(keep.muted);
    player.start_at(at);
    let [vinit, ainit] = inits;
    player.push(0, Some(vinit));
    let names: Vec<String> = audio.iter().map(|a| a.name.clone()).collect();
    let chosen = kept_audio(&names, keep.audio.as_deref());
    // Another track than the first: its init segment comes from the download thread.
    let has_ainit = chosen == 0;
    if has_ainit {
        player.push(1, Some(ainit));
    }

    let mut last_at = at;
    let mut slept = false;
    // The screen is made and dropped in here: the UI layer goes before the player.
    let r = screen(content.fakes(), subs, req, style, &mut player, duration, step, keep, names, chosen).and_then(|mut view| {
        drive(content, req, &mut player, &mut view, &video, &audio, chosen, has_ainit, level, cmds, stop, send, step, keep, duration, at, &mut last_at, &mut slept)
    });
    // Stop and release first, then the CDM session (the drop of the player).
    content.end(slept);
    let ended = player.ended();
    drop(player);
    eprintln!("[mfplay] session closed");
    match r {
        Ok(Some(via)) => Ok(Outcome::Ended(via)),
        // Slept.
        Ok(None) => Ok(Outcome::Rebuild { at: last_at }),
        Err(e) if keep.playing_sent && nfsession::hardware_reset(&format!("{e:#}")) => {
            eprintln!("[mfplay] hardware context reset: {}", safe_error(&format!("{e:#}")));
            Ok(nfsession::after_reset(ended, last_at))
        }
        Err(e) => Err(e),
    }
}

/// The screen over the video of 1 key session. Field order is drop order: the screen (it saves
/// the volume), its UI layer, the subtitle files.
struct View {
    screen: ui::Player,
    overlay: Overlay,
    shared: Shared,
    _subs: FakeSubs,
}

#[allow(clippy::too_many_arguments)]
fn screen(fakes: Fakes, subs: Vec<SubSource>, req: &ext::Start, style: &Style, player: &mut Player, duration: f64, step: &mut &'static str, keep: &Keep, tracks: Vec<String>, track: usize) -> Result<View> {
    let before = std::mem::replace(step, "建立畫面");
    let audio_count = tracks.len();
    let shared: Shared = Rc::new(RefCell::new(State { duration, speed: keep.speed.unwrap_or(1.0), tracks, track, ..State::default() }));
    let overlay = Overlay::new(player)?;
    let (files, subs) = sub_entries(subs, fakes, duration)?;
    eprintln!("[mfplay] tracks audio={audio_count} subs={}", subs.len());
    let mut cfg = ui::Config {
        title: req.title.clone(),
        bar_title: ui::BarTitle::movie(req.title.clone()),
        subs,
        subs_later: None,
        sub_lang: ui::sub_lang(),
        sub_memory: None,
        audio: Vec::new(),
        sub_bg_opacity: style.sub_bg_opacity,
        // No screenshot: the picture is protected.
        test_content: false,
        exit_on_error: false,
        episodes: None,
        intro: None,
        recap: None,
    }
    .remembering(ServiceId::Netflix);
    // A new key session of the same play: the choice made in it.
    if let Some(want) = &keep.sub {
        cfg.sub_lang = want.clone();
    }
    let mut screen = ui::Player::over(Box::new(Remote(shared.clone())), cfg, overlay.ctx());
    screen.set_loading();
    screen.set_test_script(&std::env::var("NFVIEW_WIN_PLAYER_SCRIPT").unwrap_or_default());
    *step = before;
    Ok(View { screen, overlay, shared, _subs: files })
}

/// The loop of 1 key session. `Some`: how the playback ended. `None`: the computer slept.
#[allow(clippy::too_many_arguments)]
fn drive(
    content: &mut dyn Content,
    req: &ext::Start,
    player: &mut Player,
    view: &mut View,
    video: &Arc<dyn Segments>,
    audio: &[AudioChoice],
    // The audio track that plays, and whether its init segment is in the player.
    mut chosen: usize,
    has_ainit: bool,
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
    let mut tracks = [video.clone(), audio[chosen].track.clone()];
    let mut ask = [worker(0, tracks[0].clone(), tx.clone()), worker(1, tracks[1].clone(), tx.clone())];
    // `None`: the init segment of the track comes first (it has no index before it).
    let mut next = [Some(tracks[0].at(at)), has_ainit.then(|| tracks[1].at(at))];
    let (mut busy, mut round) = ([false; 2], [0u32; 2]);
    // A seek or an audio switch until the position moves again: what, since when, from where.
    let mut waiting: Option<(&'static str, Instant, f64)> = None;
    let start = Instant::now();
    let (mut playing, mut last, mut title_at, mut seeks) = (false, Instant::now(), Instant::now(), 0u64);
    let (total, awake) = uptime();
    let mut watch = SleepWatch::new(total, awake);

    loop {
        let (total, awake) = uptime();
        if watch.slept(total, awake) && playing {
            eprintln!("[mfplay] the computer slept: t={last_at:.1}");
            *slept = true;
        }
        // At the end of the film nothing is left to play: a replay makes the new session.
        if *slept && !player.ended() {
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

        for c in std::iter::from_fn(|| cmds.try_recv().ok()) {
            for pressed in [true, false] {
                view.overlay.push(egui::Event::Key { key: key_of(c), physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
            }
        }

        let no_picture = {
            let mut s = view.shared.borrow_mut();
            if s.picture.is_none() {
                s.picture = player.picture();
            }
            if s.picture.is_some() {
                s.position = player.time();
                s.paused = player.is_paused();
                s.ended = player.ended();
                s.buffered_end = player.buffered();
            }
            s.picture.is_none()
        };
        let screen_state = view.overlay.frame(player, &mut view.screen, no_picture)?;
        keep.sub = view.screen.sub_choice().or(keep.sub.take());

        let ops = std::mem::take(&mut view.shared.borrow_mut().ops);
        for op in ops {
            match op {
                Op::Pause(pause) => {
                    player.set_paused(pause);
                    keep.paused = pause;
                    eprintln!("[mfplay] {} t={:.1}", if pause { "pause" } else { "resume" }, player.time());
                }
                Op::Seek(to) => {
                    eprintln!("[mfplay] seek from={:.1} to={to:.1}", player.time());
                    player.seek(to)?;
                    seeks += 1;
                    waiting = Some(("seek", Instant::now(), to));
                    for i in 0..2 {
                        round[i] += 1;
                        next[i] = next[i].map(|_| tracks[i].at(to));
                        busy[i] = false;
                    }
                }
                Op::Volume(v) => {
                    player.set_volume(f64::from(v));
                    eprintln!("[mfplay] volume={v:.2}");
                }
                Op::Speed(rate) => {
                    keep.speed = Some(rate);
                    player.set_rate(rate);
                    eprintln!("[mfplay] rate={rate}");
                }
                Op::Audio(k) => {
                    let Some(a) = audio.get(k) else { continue };
                    let t = player.time();
                    eprintln!("[mfplay] audio switch track={} t={t:.1}", a.name);
                    player.switch_audio()?;
                    chosen = k;
                    keep.audio = Some(a.name.clone());
                    // A download thread of its own: the old one may still be in a request.
                    tracks[1] = a.track.clone();
                    ask[1] = worker(1, tracks[1].clone(), tx.clone());
                    round[1] += 1;
                    next[1] = None;
                    busy[1] = false;
                    waiting = Some(("audio switch", Instant::now(), t));
                }
            }
        }
        keep.fullscreen = player.is_fullscreen();
        if let PlayerState::Closed(via) = screen_state {
            return Ok(Some(via));
        }

        while let Ok((i, r, data)) = got.try_recv() {
            if r == round[i] {
                busy[i] = false;
                *step = "下載影片";
                let data = data?;
                if next[i].is_none() {
                    next[i] = Some(tracks[i].at(player.time()));
                    player.push_init(i, data);
                } else {
                    player.push(i, Some(data));
                }
                *step = "播放";
            }
        }
        for i in 0..2 {
            if busy[i] {
                continue;
            }
            if let Some(n) = next[i] {
                if !player.wants(i) {
                    continue;
                }
                // After a seek into buffered media: skip what is held (DEF-WIN-SEEK-STALL).
                let m = mfdash::next_segment(n, player.held_end(i), |t| tracks[i].at(t));
                if m != n {
                    eprintln!("[mfplay] track {i} buffered: segment {n} to {m}");
                    next[i] = Some(m);
                }
                if m >= tracks[i].count() {
                    player.push(i, None);
                    continue;
                }
            }
            let _ = ask[i].send((round[i], next[i]));
            next[i] = next[i].map(|n| n + 1);
            busy[i] = true;
        }

        if let Some((what, at, from)) = waiting
            && !player.is_paused()
            && player.time() > from + 0.2
        {
            waiting = None;
            eprintln!("[mfplay] {what} resumed ms={} moved={:.1}", at.elapsed().as_millis(), player.time() - from);
        }
        if !playing && player.played().is_some() {
            playing = true;
            if keep.paused {
                player.set_paused(true);
            }
            if let Some(rate) = keep.speed {
                player.set_rate(rate);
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
            content.tick(Snapshot { position_s: Some(*last_at), paused: player.is_paused(), ended: player.ended(), audio_track: chosen, seeks });
        }
        if playing && title_at.elapsed() >= Duration::from_millis(500) {
            title_at = Instant::now();
            let state = if player.is_paused() { "　暫停" } else { "" };
            set_title(hwnd, &format!("{}　{} / {}{state}", req.title, clock(player.time()), clock(duration)));
        }
        if playing && last.elapsed() >= EVERY {
            last = Instant::now();
            let (shown, dropped) = player.frames();
            eprintln!("[mfplay] position t={:.1} paused={} frames={shown} dropped={dropped} ui_frames={}", player.time(), player.is_paused(), view.overlay.presented());
            eprintln!("{}", player.audio_stats().line(player.time()));
            player.trim(KEEP);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mfcontent::sub_sources;
    use super::*;

    /// A rebuild of the key session goes on with the chosen track, by name.
    #[test]
    fn kept_audio_by_name() {
        let names = ["English", "中文", "日本語"].map(String::from);
        assert_eq!(kept_audio(&names, None), 0);
        assert_eq!(kept_audio(&names, Some("日本語")), 2);
        assert_eq!(kept_audio(&names, Some("gone")), 0);
    }

    /// X1-WIN-NF-SUBS-UI: the menu has every subtitle track of the manifest (the screen adds
    /// "關閉"), with no file; `browse --fake` keeps the fake files.
    #[test]
    fn subtitle_entries() {
        let m = crate::nfsource::fake::manifest();
        let t = crate::nfsource::from_manifest(&m, Some(mfdash::MAX_HEIGHT)).unwrap();
        assert!(!t.texts.is_empty());
        let (files, subs) = sub_entries(sub_sources(&t), Fakes::default(), 60.0).unwrap();
        assert!(files.0.is_empty());
        assert_eq!(subs.len(), t.texts.len());
        for (s, x) in subs.iter().zip(&t.texts) {
            assert_eq!((&s.lang, s.forced), (&x.lang, x.forced));
            assert!(matches!(&s.src, SubSrc::Url(u) if *u == x.url));
        }

        let (files, subs) = sub_entries(Vec::new(), Test.fakes(), 60.0).unwrap();
        let want: Vec<&str> = Test.fakes().subs.iter().map(|&(lang, _)| lang).collect();
        assert_eq!(subs.iter().map(|s| s.lang.as_str()).collect::<Vec<_>>(), want);
        assert_eq!(files.0.len(), want.len());
        assert!(subs.iter().all(|s| matches!(&s.src, SubSrc::File(p) if p.is_file())));
    }
}
