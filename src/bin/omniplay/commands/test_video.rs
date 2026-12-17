//! test-video [secs]: Sintel 1080p, CDM DecryptAndDecodeFrame -> wgpu window.
//! Frames are shown on the system monotonic clock by pts. Audio sync is task G3-SYNC.
//! Env: NFVIEW_INJECT_DECODE_ERR=<fragment no.,...> (as `test-play`, REQ-PLAY-083): the
//! fragment is skipped and the decoder reset; `FAIL_LIMIT` in a row stop the play.
//! A decoder error is shown for `ui::ERROR_EXIT_AFTER`, then the window closes: stderr gets
//! `decoder error: <message>`, exit code 1 (REQ-PLAY-087).

use anyhow::{anyhow, bail, Result};
use eframe::egui;
use omniplay::nfsource::LicenseProvider;
use omniplay::ui::{self, ErrorExit, ErrorExitStep};
use omniplay::{cdm, mp4, subs_render, testcontent, video_out::VideoOut};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Reorder depth for B-frames (same as player.rs) and channel depth.
const REORDER: usize = 8;
/// The UI holds only the next frame; the channel is the buffer. Each 1080p frame is 2.4 MiB.
const LOOKAHEAD: usize = 1;
/// Wait this long after the first frame before starting the clock, so the channel fills.
const PREBUFFER: Duration = Duration::from_millis(500);
/// Injected decode errors in a row that stop the play (same as the engine, REQ-PLAY-083).
const FAIL_LIMIT: u32 = 3;

#[derive(Default)]
struct Stats {
    shown: u64,
    dropped: u64,
    first: Option<Instant>,
    last: Option<Instant>,
}

pub fn run(args: &[String]) -> Result<()> {
    let secs: f64 = args.first().map(|s| s.parse()).transpose()?.unwrap_or(60.0);
    let inject = match std::env::var("NFVIEW_INJECT_DECODE_ERR") {
        Ok(v) => v.split(',').filter(|s| !s.trim().is_empty()).map(|s| s.trim().parse()).collect::<Result<Vec<u32>, _>>()?,
        Err(_) => Vec::new(),
    };
    if !inject.is_empty() {
        eprintln!("[test-video] injecting decode errors at video fragments {inject:?}");
    }
    let error: Arc<Mutex<Option<String>>> = Arc::default();
    let (tx, rx) = mpsc::sync_channel::<cdm::VideoFrame>(REORDER);
    let starved = Arc::new(AtomicBool::new(false));
    let stop = Arc::new(AtomicBool::new(false));
    let stats = Arc::new(Mutex::new(Stats::default()));
    let mut decoder = None;

    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("omniplay test-video").with_inner_size(omniplay::theme::window_size()),
        ..Default::default()
    };
    let res = eframe::run_native(
        "omniplay",
        opts,
        Box::new(|cc| {
            let rs = cc.wgpu_render_state.as_ref().ok_or_else(|| anyhow!("wgpu backend not available"))?;
            // The error message is Chinese (CJK font mapped, not read: G4-FONTMEM).
            subs_render::install_fonts(&cc.egui_ctx);
            let (ctx, st, sp, err) = (cc.egui_ctx.clone(), starved.clone(), stop.clone(), error.clone());
            decoder = Some(std::thread::spawn(move || {
                let r = decode(tx, ctx.clone(), st, sp, inject, err);
                // tx is dropped now; wake the UI so it sees the end (or the error) at once.
                ctx.request_repaint();
                r
            }));
            Ok(Box::new(App {
                rx,
                queue: VecDeque::new(),
                done: false,
                video: VideoOut::new(rs),
                start: None,
                first_seen: None,
                limit_us: (secs * 1e6) as i64,
                starved,
                stats: stats.clone(),
                error: error.clone(),
                error_exit: ErrorExit::new(true),
            }))
        }),
    );

    // Stop the decoder and wait until it has dropped the Cdm before main returns.
    // exit() runs libwidevinecdm's static destructors; a Cdm destroyed at the same
    // time on another thread crashes (DEF-EXIT-SEGV). The app and its receiver are
    // gone now, so a decoder blocked in send() gets an error and leaves.
    stop.store(true, Ordering::SeqCst);
    let dec_res = match decoder.map(|h| h.join()) {
        Some(Ok(r)) => r,
        Some(Err(_)) => Err(anyhow!("decoder thread panicked")),
        None => Ok(()),
    };
    res.map_err(|e| anyhow!("eframe: {e}"))?;
    let s = stats.lock().unwrap();
    let span = match (s.first, s.last) {
        (Some(a), Some(b)) => (b - a).as_secs_f64(),
        _ => 0.0,
    };
    let fps = if span > 0.0 { (s.shown - 1) as f64 / span } else { 0.0 };
    println!("shown={} dropped={} span={span:.2}s avg_fps={fps:.2}", s.shown, s.dropped);
    // A decoder error makes the exit code non-zero (qa checks it).
    dec_res
}

/// Decoder thread. The whole CDM lives here (CDM objects do not cross threads).
/// Returns when the stream ends, `stop` is set, or the UI drops the receiver.
/// An error is printed and put in `error` before `tx` is dropped, so the UI shows it
/// instead of closing at the end of the frames.
fn decode(tx: SyncSender<cdm::VideoFrame>, ctx: egui::Context, starved: Arc<AtomicBool>, stop: Arc<AtomicBool>, inject: Vec<u32>, error: Arc<Mutex<Option<String>>>) -> Result<()> {
    let r = decode_with(&tx, ctx, starved, stop, &inject);
    if let Err(e) = &r {
        *error.lock().unwrap() = Some(format!("{e:#}"));
    }
    drop(tx);
    r.map_err(|_| anyhow!("decoder failed (cause printed above)"))
}

fn decode_with(tx: &SyncSender<cdm::VideoFrame>, ctx: egui::Context, starved: Arc<AtomicBool>, stop: Arc<AtomicBool>, inject: &[u32]) -> Result<()> {
    let mut c = cdm::Cdm::load(omniplay::DEFAULT_CDM, &omniplay::storage_dir())?;
    let r = testcontent::license(&mut c).and_then(|()| {
        let r = stream(&mut c, tx, ctx, starved, stop, inject);
        // License end, as the engine logs it (REQ-PLAY-090; the proxy has no release request).
        testcontent::ProxyLicense.release();
        r
    });
    // Print before the Cdm is destroyed, so the cause is on stderr even if destroy crashes.
    if let Err(e) = &r {
        eprintln!("decoder error: {e:#}");
    }
    drop(c);
    r
}

fn stream(c: &mut cdm::Cdm, tx: &SyncSender<cdm::VideoFrame>, ctx: egui::Context, starved: Arc<AtomicBool>, stop: Arc<AtomicBool>, inject: &[u32]) -> Result<()> {
    // Read timeout: a stalled network must not block join() after the window closes.
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(10))
        .build();
    let mut r = std::io::BufReader::with_capacity(1 << 20, agent.get(testcontent::VIDEO_1080P).call()?.into_reader());

    let mut pending: BTreeMap<i64, cdm::VideoFrame> = BTreeMap::new();
    // Returns false when the UI has closed.
    let send = |f: cdm::VideoFrame| -> bool {
        if tx.send(f).is_err() {
            return false;
        }
        if starved.swap(false, Ordering::SeqCst) {
            ctx.request_repaint();
        }
        true
    };
    let mut info: Option<mp4::VideoInfo> = None;
    // Fragment number (from 1, as the engine counts) and injected errors in a row.
    let (mut seq, mut fails_in_row, mut errors) = (0u32, 0u32, 0u32);
    while let Some(mut b) = mp4::read_box(&mut r)? {
        match &b[4..8] {
            b"moov" => {
                let vi = mp4::video_info(&b)?;
                let cbcs = vi.crypto.as_ref().is_some_and(|c| &c.scheme == b"cbcs");
                c.init_video_h264(vi.width, vi.height, &[], cbcs)?;
                eprintln!("video {}x{} timescale {}", vi.width, vi.height, vi.timescale);
                info = Some(vi);
            }
            b"moof" => {
                let moof_end = b.len();
                let Some(mdat) = mp4::read_box(&mut r)? else { bail!("moof without mdat") };
                b.extend_from_slice(&mdat);
                seq += 1;
                if inject.contains(&seq) {
                    errors += 1;
                    fails_in_row += 1;
                    c.reset_decoder(cdm::StreamType::Video);
                    eprintln!("[test-video] video fragment {seq}: injected decode error (NFVIEW_INJECT_DECODE_ERR); fragment skipped, decoder reset (decode errors={errors}, in a row={fails_in_row})");
                    if fails_in_row >= FAIL_LIMIT {
                        bail!("影片連續 {FAIL_LIMIT} 個片段解碼失敗，已停止播放。請關閉視窗後重新播放；如果一直發生，請回報問題。");
                    }
                    continue;
                }
                fails_in_row = 0;
                let vi = info.as_ref().ok_or_else(|| anyhow!("moof before moov"))?;
                let ts_scale = vi.timescale.max(1) as i64;
                let (param_sets, len_size) = mp4::avcc_annexb(&vi.avcc);
                if len_size != 4 {
                    bail!("NAL length size {len_size} not supported");
                }
                for mut s in mp4::fragment_samples(&b, moof_end, vi.crypto.as_ref())? {
                    if stop.load(Ordering::SeqCst) {
                        return Ok(());
                    }
                    let pts_us = (s.dts as i64 + s.cto) * 1_000_000 / ts_scale;
                    // Annex B like Chrome feeds the CDM; SPS/PPS before every IDR.
                    let mut buf = b[s.off..s.off + s.size].to_vec();
                    if mp4::avc_to_annexb(&mut buf)? {
                        let mut v = param_sets.clone();
                        v.extend_from_slice(&buf);
                        buf = v;
                        if !s.subs.is_empty() {
                            s.subs[0] += param_sets.len() as u32;
                        } else if s.encrypted {
                            s.subs = vec![param_sets.len() as u32, s.size as u32];
                        }
                    }
                    let (kid, scheme): (&[u8], _) = match &vi.crypto {
                        Some(cr) if &cr.scheme == b"cbcs" => (&cr.kid, cdm::Scheme::Cbcs { crypt: cr.crypt, skip: cr.skip }),
                        Some(cr) => (&cr.kid, cdm::Scheme::Cenc),
                        None => (&[], cdm::Scheme::Cenc),
                    };
                    let iv: &[u8] = if s.encrypted { &s.iv } else { &[] };
                    let smp = cdm::Sample { data: &buf, key_id: kid, iv, subsamples: &s.subs, scheme };
                    if let Some(f) = c.decode(Some(&smp), pts_us)? {
                        pending.insert(f.ts, f);
                        while pending.len() > REORDER {
                            if !send(pending.pop_first().unwrap().1) {
                                return Ok(());
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    while let Some(f) = c.decode(None, 0)? {
        pending.insert(f.ts, f);
    }
    for (_, f) in pending {
        if !send(f) {
            break;
        }
    }
    Ok(())
}

struct App {
    rx: Receiver<cdm::VideoFrame>,
    queue: VecDeque<cdm::VideoFrame>,
    /// Decoder finished (channel disconnected).
    done: bool,
    video: VideoOut,
    /// (monotonic start, pts of first frame in µs)
    start: Option<(Instant, i64)>,
    first_seen: Option<Instant>,
    limit_us: i64,
    starved: Arc<AtomicBool>,
    stats: Arc<Mutex<Stats>>,
    /// The decoder's error message, set before it drops the sender.
    error: Arc<Mutex<Option<String>>>,
    /// Close the window `ui::ERROR_EXIT_AFTER` after the error is shown (REQ-PLAY-087).
    error_exit: ErrorExit,
}

impl App {
    fn refill(&mut self) {
        while self.queue.len() < LOOKAHEAD {
            match self.rx.try_recv() {
                Ok(f) => self.queue.push_back(f),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.done = true;
                    break;
                }
            }
        }
    }

    /// Pick the newest frame that is due, drop older due frames, upload it.
    /// Returns the delay until the next frame, or None when nothing is queued.
    fn advance(&mut self, frame: &eframe::Frame, ctx: &egui::Context) -> Option<Duration> {
        let now = Instant::now();
        self.refill();
        if self.start.is_none() {
            // Pre-buffer so network jitter at start does not cause drops.
            let Some(f) = self.queue.front() else {
                // Decoder ended before the first frame (CDM, license, network or moov error).
                if self.done {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                return None;
            };
            let first = *self.first_seen.get_or_insert(now);
            if now - first < PREBUFFER && !self.done {
                return Some(PREBUFFER - (now - first));
            }
            self.start = Some((now, f.ts));
        }
        let (t0, p0) = self.start.unwrap();
        let clock = (now - t0).as_micros() as i64 + p0;
        let mut show: Option<cdm::VideoFrame> = None;
        loop {
            if self.queue.is_empty() {
                self.refill();
            }
            match self.queue.front() {
                Some(f) if f.ts <= clock => {
                    if show.replace(self.queue.pop_front().unwrap()).is_some() {
                        self.stats.lock().unwrap().dropped += 1;
                    }
                }
                _ => break,
            }
        }
        if let Some(f) = show {
            if let Some(rs) = frame.wgpu_render_state() {
                self.video.upload(rs, f.width, f.height, &f.data);
            }
            let mut s = self.stats.lock().unwrap();
            s.shown += 1;
            s.first.get_or_insert(now);
            s.last = Some(now);
        }
        if clock - p0 >= self.limit_us || (self.done && self.queue.is_empty()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return None;
        }
        let until_limit = (p0 + self.limit_us - clock).max(0) as u64;
        self.queue.front().map(|f| Duration::from_micros(((f.ts - clock).max(0) as u64).min(until_limit)))
    }
}

impl eframe::App for App {
    fn on_exit(&mut self) {
        // Drop the receiver now so a decoder blocked in send() wakes up and exits.
        self.rx = mpsc::sync_channel(0).1;
        self.queue.clear();
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 1.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        omniplay::theme::log_window_inner(&ctx);
        let error = self.error.lock().unwrap().clone();
        if let Some(msg) = error {
            // Stopped on an error: the last frame and the message, then close.
            self.video.paint(ui);
            ui::draw_message(ui, &msg);
            match self.error_exit.poll(Instant::now()) {
                ErrorExitStep::Wait(d) => ctx.request_repaint_after(d),
                _ => {
                    if self.error_exit.first_close() {
                        eprintln!("[test-video] closing after the decoder error");
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            return;
        }
        match self.advance(frame, &ctx) {
            Some(d) => ctx.request_repaint_after(d),
            None if !self.done => {
                // Queue empty: ask the decoder to wake us on its next send, then re-check
                // so a frame sent in between is not missed.
                self.starved.store(true, Ordering::SeqCst);
                self.refill();
                if !self.queue.is_empty() {
                    self.starved.store(false, Ordering::SeqCst);
                    ctx.request_repaint();
                } else {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            }
            None => {}
        }
        self.video.paint(ui);
    }
}
