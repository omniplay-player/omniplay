//! Playback of `browse --fake` on Windows (X1-WIN-PLAY-TEST, lead decision 160): the public
//! PlayReady test content through path B ([`mfplay::Player`]) in a window of its own, over the
//! browse window, on its own thread. SL2000, a temporary session, requests only to the Microsoft
//! PlayReady test server. The hard limits are those of `mfplay` (REQ-XPL-032): no picture and no
//! sound comes into this process. A failure ends the playback; there is no other path.
//!
//! The screen over the video is the Linux playback screen (X1-windows-ui, REQ-XPL-035):
//! [`ui::Player`] in the UI layer ([`Overlay`]), with its keys, control bar, menus and
//! subtitles. Keys of the browse window go to it too. The test film has no subtitles and 1 audio
//! stream, so both get fake entries ([`mfmedia`]). `OMNIPLAY_NO_AUDIO=1`: the engine stays muted
//! (the system volume is not changed).
//!
//! Test only: `NFVIEW_WIN_PLAY_FAIL=mpd|license|segment` makes that step fail without sending
//! its request. `NFVIEW_WIN_PLAYER_SCRIPT` runs `NFVIEW_UI_SCRIPT` actions in the player.

use super::mfdash::{self, Level, Track};
use super::mfmedia::{self, Op, Remote, Shared, State, AUDIO_NAMES, SUB_LANGS};
use super::mfoverlay::Overlay;
use super::mfplay::{self, Media, Out, Player};
use crate::browse_external::{self as ext, Command, Event};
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
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, SetForegroundWindow, SetWindowPos, SetWindowTextW, SWP_NOZORDER};
use windows::core::PCWSTR;

/// Played media kept in the source buffers, in seconds.
const KEEP: f64 = 30.0;
/// The log line of the position, and the trim of the buffers.
const EVERY: Duration = Duration::from_secs(5);
/// No playing state this long after the start: a failure.
const START_LIMIT: Duration = Duration::from_secs(45);

type Wake = Arc<dyn Fn() + Send + Sync>;

struct Handle {
    cmds: Sender<Command>,
    events: Receiver<Event>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    over: bool,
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
    /// Stop, and wait for the session to close. A thread that is still in a request (at the
    /// start) is left to end by itself: it checks the flag before it opens a window.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let Some(t) = self.thread.take() else { return };
        let end = Instant::now() + Duration::from_secs(2);
        while !t.is_finished() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        if t.is_finished() {
            let _ = t.join();
        }
    }
}

/// The subtitle settings of the `browse` command.
#[derive(Clone, Debug)]
pub struct Style {
    pub sub_lang: String,
    pub sub_bg_opacity: u8,
}

/// The player of `browse` ([`ext::Player`]).
pub fn start(req: ext::Start, wake: Wake, style: Style) -> Box<dyn ext::Session> {
    let (cmds, rx) = channel();
    let (tx, events) = channel();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let spawned = std::thread::Builder::new().name("mfbrowse".into()).spawn(move || {
        let mut step = "讀取影片清單";
        let send = |e: Event| {
            let _ = tx.send(e);
            wake();
        };
        match run(&req, &style, &rx, &flag, &send, &mut step) {
            Ok(via) => {
                eprintln!("[mfplay] end via={via}");
                send(Event::Ended(via));
            }
            Err(e) => {
                eprintln!("[mfplay] playback failed: {e:#}");
                send(Event::Failed(ext::error_text(&format!("{step}失敗（{e}）"))));
            }
        }
    });
    let thread = spawned.inspect_err(|e| eprintln!("[mfplay] no thread: {e}")).ok();
    Box::new(Handle { cmds, events, stop, thread, over: false })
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
fn worker(idx: usize, t: Track, tx: Sender<(usize, u32, Result<Vec<u8>>)>) -> Sender<(u32, usize)> {
    let (ask, rx) = channel::<(u32, usize)>();
    std::thread::spawn(move || {
        let agent = mfdash::agent();
        while let Ok(mut ask) = rx.recv() {
            // After seeks only the newest request counts: the older ones are dropped unread.
            while let Ok(newer) = rx.try_recv() {
                ask = newer;
            }
            let (round, n) = ask;
            let s = &t.segments[n];
            let r = mfdash::fetch(&agent, &s.url).with_context(|| format!("segment {:.0} s of track {idx}", s.start));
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
    fn write(duration: f64) -> Result<(FakeSubs, Vec<SubSource>)> {
        let dir = std::env::temp_dir().join(format!("omniplay-test-subs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).context("test subtitle directory")?;
        let mut files = FakeSubs(Vec::new());
        let mut subs = Vec::new();
        for (lang, text) in SUB_LANGS {
            let path = dir.join(format!("{lang}.vtt"));
            std::fs::write(&path, mfmedia::fake_vtt(text, duration)).context("test subtitle file")?;
            files.0.push(path.clone());
            subs.push(SubSource { lang: lang.to_string(), forced: false, src: SubSrc::File(path) });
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

fn clock(s: f64) -> String {
    format!("{:02}:{:02}", s as u64 / 60, s as u64 % 60)
}

fn set_title(hwnd: HWND, s: &str) {
    let w: Vec<u16> = s.encode_utf16().chain([0]).collect();
    // SAFETY: our live window and a terminated string.
    let _ = unsafe { SetWindowTextW(hwnd, PCWSTR(w.as_ptr())) };
}

/// Play until the user goes back, the film ends or a step fails. `Ok`: how it ended.
/// `step`: the step under way, for the error text.
fn run(req: &ext::Start, style: &Style, cmds: &Receiver<Command>, stop: &AtomicBool, send: &impl Fn(Event), step: &mut &'static str) -> Result<&'static str> {
    let fail = std::env::var("NFVIEW_WIN_PLAY_FAIL").unwrap_or_default();
    let injected = |what: &str| -> Result<()> {
        if fail == what {
            bail!("test failure {what}");
        }
        Ok(())
    };
    let stopped = || stop.load(Ordering::SeqCst);
    mfplay::startup()?;
    let agent = mfdash::agent();
    eprintln!("[mfplay] content={}", mfdash::MPD_URL);
    injected("mpd")?;
    let mpd = String::from_utf8(mfdash::fetch(&agent, mfdash::MPD_URL).context("MPD")?).context("MPD text")?;
    let m = mfdash::parse_mpd(&mpd, mfdash::MPD_URL, mfdash::MAX_HEIGHT)?;
    let audio = m.audio.clone().ok_or_else(|| anyhow!("no audio track"))?;
    *step = "下載影片";
    let vinit = mfdash::fetch(&agent, &m.video.init).context("video init segment")?;
    let ainit = mfdash::fetch(&agent, &audio.init).context("audio init segment")?;
    let pssh = match mfdash::playready_pssh(&vinit) {
        Some(p) => p,
        None if !m.video.pro.is_empty() => mfdash::pssh_from_pro(&m.video.pro),
        None => bail!("no PlayReady pssh in the init segment or the MPD"),
    };
    if stopped() {
        return Ok("stop");
    }
    *step = "取得授權";
    let media = Media { video: m.video.mime.clone(), audio: Some(audio.mime.clone()), width: m.video.width, height: m.video.height, duration: m.duration };
    let (keys, level) = mfplay::media_keys(&[Level::Sl2000], &media)?;
    let over = browse_window();
    if stopped() {
        return Ok("stop");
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
    if req.fullscreen {
        player.set_fullscreen(true);
    }
    if crate::userenv::flag(crate::userenv::NO_AUDIO) {
        player.set_muted(true);
        eprintln!("[mfplay] muted");
    }
    player.push(0, Some(vinit));
    player.push(1, Some(ainit.clone()));

    // The screen over the video: declared after the player, so dropped before it.
    *step = "建立畫面";
    let shared: Shared = Rc::new(RefCell::new(State { duration: m.duration, speed: 1.0, tracks: AUDIO_NAMES.map(String::from).to_vec(), ..State::default() }));
    let mut overlay = Overlay::new(&player)?;
    let (subs_files, subs) = FakeSubs::write(m.duration)?;
    let cfg = ui::Config {
        title: req.title.clone(),
        bar_title: ui::BarTitle::movie(req.title.clone()),
        subs,
        subs_later: None,
        sub_lang: style.sub_lang.clone(),
        audio: Vec::new(),
        sub_bg_opacity: style.sub_bg_opacity,
        // No screenshot: the picture is protected.
        test_content: false,
        exit_on_error: false,
        episodes: None,
    };
    let mut screen = ui::Player::over(Box::new(Remote(shared.clone())), cfg, overlay.ctx());
    screen.set_loading();
    screen.set_test_script(&std::env::var("NFVIEW_WIN_PLAYER_SCRIPT").unwrap_or_default());
    *step = "取得授權";

    let tracks = [m.video.clone(), audio];
    let (tx, got) = channel();
    let ask = [worker(0, tracks[0].clone(), tx.clone()), worker(1, tracks[1].clone(), tx.clone())];
    let (mut next, mut busy, mut round) = ([0usize; 2], [false; 2], [0u32; 2]);
    // A seek or an audio switch until the position moves again: what, since when, from where.
    let mut waiting: Option<(&'static str, Instant, f64)> = None;
    let start = Instant::now();
    let (mut playing, mut last, mut title_at) = (false, Instant::now(), Instant::now());

    let via = loop {
        match player.step()? {
            Out::Closed => break "window",
            Out::Challenge(msg, _) => {
                injected("license")?;
                player.request_license(&msg, mfdash::license_url(level))?;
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
            break "stop";
        }

        for c in std::iter::from_fn(|| cmds.try_recv().ok()) {
            for pressed in [true, false] {
                overlay.push(egui::Event::Key { key: key_of(c), physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
            }
        }

        let no_picture = {
            let mut s = shared.borrow_mut();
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
        let screen_state = overlay.frame(&mut player, &mut screen, no_picture)?;

        let ops = std::mem::take(&mut shared.borrow_mut().ops);
        for op in ops {
            match op {
                Op::Pause(pause) => {
                    player.set_paused(pause);
                    eprintln!("[mfplay] {} t={:.1}", if pause { "pause" } else { "resume" }, player.time());
                }
                Op::Seek(to) => {
                    eprintln!("[mfplay] seek from={:.1} to={to:.1}", player.time());
                    player.seek(to)?;
                    // The queue was dropped, with it the init segment of a new audio stream
                    // that may not be in yet.
                    if matches!(waiting, Some(("audio switch", ..))) {
                        player.push(1, Some(ainit.clone()));
                    }
                    waiting = Some(("seek", Instant::now(), to));
                    for i in 0..2 {
                        round[i] += 1;
                        next[i] = mfdash::segment_at(&tracks[i], to);
                        busy[i] = false;
                    }
                }
                Op::Volume(v) => {
                    player.set_volume(f64::from(v));
                    eprintln!("[mfplay] volume={v:.2}");
                }
                Op::Speed(rate) => {
                    player.set_rate(rate);
                    eprintln!("[mfplay] rate={rate}");
                }
                Op::Audio(k) => {
                    let t = player.time();
                    eprintln!("[mfplay] audio switch track={} t={t:.1}", AUDIO_NAMES[k]);
                    // Both entries are the 1 audio stream of the test film.
                    player.switch_audio()?;
                    player.push(1, Some(ainit.clone()));
                    round[1] += 1;
                    next[1] = mfdash::segment_at(&tracks[1], t);
                    busy[1] = false;
                    waiting = Some(("audio switch", Instant::now(), t));
                }
            }
        }
        if let PlayerState::Closed(via) = screen_state {
            break via;
        }

        while let Ok((i, r, data)) = got.try_recv() {
            if r == round[i] {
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
            if next[i] >= tracks[i].segments.len() {
                player.push(i, None);
                continue;
            }
            if fail == "segment" {
                *step = "下載影片";
                injected("segment")?;
            }
            let _ = ask[i].send((round[i], next[i]));
            next[i] += 1;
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
            send(Event::Playing);
        }
        if !playing && start.elapsed() > START_LIMIT {
            bail!("no playback after {} s", START_LIMIT.as_secs());
        }
        if playing && title_at.elapsed() >= Duration::from_millis(500) {
            title_at = Instant::now();
            let state = if player.is_paused() { "　暫停" } else { "" };
            set_title(hwnd, &format!("{}　{} / {}{state}", req.title, clock(player.time()), clock(m.duration)));
        }
        if playing && last.elapsed() >= EVERY {
            last = Instant::now();
            let (shown, dropped) = player.frames();
            eprintln!("[mfplay] position t={:.1} paused={} frames={shown} dropped={dropped} ui_frames={}", player.time(), player.is_paused(), overlay.presented());
            player.trim(KEEP);
        }
    };
    // Saves the volume; the UI layer goes before the window.
    drop(screen);
    drop(overlay);
    drop(subs_files);
    if let Some((h, _)) = over {
        // SAFETY: a focus request; the window may be gone.
        let _ = unsafe { SetForegroundWindow(h) };
    }
    drop(player);
    eprintln!("[mfplay] session closed");
    Ok(via)
}
