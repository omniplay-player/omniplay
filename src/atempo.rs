//! Playback speed (UX-SPEED, REQ-UX-025): time stretch of the decoded audio with the
//! libavfilter `atempo` filter, so the pitch stays the same. No own stretch algorithm.
//!
//! `Stretch` sits between the AAC decoder and `Pcm::push_at` on the audio decode thread.
//! At speed 1 it passes the samples through unchanged (no filter). It keeps the last
//! `HISTORY_FRAMES` of decoded PCM, so a speed change can process the queued part again
//! at the new speed (`Pcm::respeed`): the change is heard within `RESPEED_KEEP_FRAMES` and
//! no fragment is downloaded again. Decrypted audio stays in this process's memory.

use anyhow::Result;
use std::collections::VecDeque;

use crate::audio::{OUT_CH, OUT_RATE};

/// Speeds of the speed menu, slowest first (REQ-UX-025). Every play starts at 1x.
pub const SPEEDS: [f64; 5] = [0.5, 0.75, 1.0, 1.25, 1.5];

/// Speeds of a YouTube video (REQ-PLAY-074).
pub const SPEEDS_YOUTUBE: [f64; 8] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

/// Index of `speed` in `list` (1x when it is not there).
pub fn index_of(list: &[f64], speed: f64) -> usize {
    let at = |x: f64| list.iter().position(|s| *s == x);
    at(speed).or_else(|| at(1.0)).unwrap_or(0)
}

/// The speed one step faster (`up`) or slower than `speed` in `list`; at the end the same.
pub fn step(list: &[f64], speed: f64, up: bool) -> f64 {
    let i = index_of(list, speed);
    list[if up { (i + 1).min(list.len() - 1) } else { i.saturating_sub(1) }]
}

/// The slowest tempo of one `atempo` filter; a slower speed runs through two.
#[cfg(not(windows))]
const TEMPO_MIN: f64 = 0.5;

/// Input frame size for `atempo` (an AAC frame).
#[cfg(not(windows))]
const PART_FRAMES: usize = 1024;

/// Decoded PCM kept for a speed change: more than the PCM queue (1 s of output, up to
/// 2 s of media at 2x) plus the filter's own buffer.
const HISTORY_FRAMES: usize = 3 * OUT_RATE as usize;

/// Output frames that play on at the old speed after a speed change (`Pcm::respeed`): the
/// time to process the rest again and push it.
pub const RESPEED_KEEP_FRAMES: usize = OUT_RATE as usize / 10;

/// Menu text of a speed: `0.5 倍`, `1 倍`, `1.25 倍`.
pub fn label(speed: f64) -> String {
    format!("{} 倍", speed_s(speed))
}

/// A speed without trailing zeros: `0.5`, `1`, `1.25` (log lines).
pub fn speed_s(speed: f64) -> String {
    let s = format!("{speed:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// One `atempo` filter graph: `abuffer` (f32 stereo 48 kHz) -> `atempo` -> `aformat`
/// (the same format) -> `abuffersink`.
#[cfg(not(windows))]
pub struct Atempo {
    graph: *mut crate::av_sys::AVFilterGraph,
    src: *mut crate::av_sys::AVFilterContext,
    sink: *mut crate::av_sys::AVFilterContext,
    frame: *mut crate::av_sys::AVFrame,
    /// Input frames so far (pts of the next input frame, time base 1/48000).
    pts: i64,
}

#[cfg(not(windows))]
unsafe impl Send for Atempo {}

#[cfg(not(windows))]
impl Atempo {
    pub fn new(speed: f64) -> Result<Self> {
        use crate::av_sys::*;
        use anyhow::{anyhow, bail};
        use std::ffi::CString;
        let cs = |s: &str| CString::new(s).unwrap();
        unsafe {
            let graph = avfilter_graph_alloc();
            if graph.is_null() {
                bail!("avfilter_graph_alloc failed");
            }
            let mut a = Atempo { graph, src: std::ptr::null_mut(), sink: std::ptr::null_mut(), frame: av_frame_alloc(), pts: 0 };
            if a.frame.is_null() {
                bail!("av_frame_alloc failed");
            }
            let fmt = format!("sample_fmts=flt:channel_layouts=stereo:sample_rates={OUT_RATE}");
            let src_args = format!("sample_rate={OUT_RATE}:sample_fmt=flt:channel_layout=stereo:time_base=1/{OUT_RATE}");
            let first = speed.max(TEMPO_MIN);
            let tempo = [format!("tempo={first}"), format!("tempo={}", speed / first)];
            let mut chain = vec![("abuffer", "in", Some(src_args.as_str())), ("atempo", "tempo", Some(tempo[0].as_str()))];
            if speed < TEMPO_MIN {
                chain.push(("atempo", "tempo2", Some(tempo[1].as_str())));
            }
            chain.extend([("aformat", "fmt", Some(fmt.as_str())), ("abuffersink", "out", None)]);
            let last = chain.len() - 1;
            let mut ctx = vec![std::ptr::null_mut(); chain.len()];
            for (i, (filter, name, args)) in chain.into_iter().enumerate() {
                let f = avfilter_get_by_name(cs(filter).as_ptr());
                if f.is_null() {
                    bail!("libavfilter has no {filter} filter");
                }
                let args = args.map(cs);
                let r = avfilter_graph_create_filter(&mut ctx[i], f, cs(name).as_ptr(), args.as_ref().map_or(std::ptr::null(), |a| a.as_ptr()), std::ptr::null_mut(), graph);
                if r < 0 {
                    bail!("{filter}: {}", av_err(r));
                }
            }
            for i in 0..last {
                let r = avfilter_link(ctx[i], 0, ctx[i + 1], 0);
                if r < 0 {
                    bail!("avfilter_link: {}", av_err(r));
                }
            }
            let r = avfilter_graph_config(graph, std::ptr::null_mut());
            if r < 0 {
                return Err(anyhow!("atempo graph: {}", av_err(r)));
            }
            (a.src, a.sink) = (ctx[0], ctx[last]);
            Ok(a)
        }
    }

    /// Feed interleaved stereo `input` and append the output there is so far to `out`. In
    /// parts of `PART_FRAMES`: `atempo` holds an output frame back until it is full, and its
    /// size follows the input frame's.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) -> Result<()> {
        for part in input.chunks(PART_FRAMES * OUT_CH) {
            self.process_part(part, out)?;
        }
        Ok(())
    }

    fn process_part(&mut self, input: &[f32], out: &mut Vec<f32>) -> Result<()> {
        use crate::av_sys::*;
        use anyhow::bail;
        if input.is_empty() {
            return Ok(());
        }
        let n = input.len() / OUT_CH;
        unsafe {
            let f = &mut *self.frame;
            f.format = AVSampleFormat::AV_SAMPLE_FMT_FLT as i32;
            f.sample_rate = OUT_RATE as i32;
            av_channel_layout_default(&mut f.ch_layout, OUT_CH as i32);
            f.nb_samples = n as i32;
            f.pts = self.pts;
            let r = av_frame_get_buffer(self.frame, 0);
            if r < 0 {
                bail!("av_frame_get_buffer: {}", av_err(r));
            }
            std::ptr::copy_nonoverlapping(input.as_ptr(), (*self.frame).data[0] as *mut f32, n * OUT_CH);
            // Takes the frame's buffer (the frame is reset).
            let r = av_buffersrc_add_frame_flags(self.src, self.frame, 0);
            av_frame_unref(self.frame);
            if r < 0 {
                bail!("atempo input: {}", av_err(r));
            }
        }
        self.pts += n as i64;
        self.drain(out)
    }

    /// End of the input: append the rest of the output to `out`. No input after this.
    pub fn finish(&mut self, out: &mut Vec<f32>) -> Result<()> {
        use crate::av_sys::*;
        let r = unsafe { av_buffersrc_add_frame_flags(self.src, std::ptr::null_mut(), 0) };
        if r < 0 {
            anyhow::bail!("atempo end: {}", av_err(r));
        }
        self.drain(out)
    }

    fn drain(&mut self, out: &mut Vec<f32>) -> Result<()> {
        use crate::av_sys::*;
        loop {
            let r = unsafe { av_buffersink_get_frame(self.sink, self.frame) };
            if r == crate::audio::EAGAIN || r == crate::audio::AVERROR_EOF {
                return Ok(());
            }
            if r < 0 {
                anyhow::bail!("atempo output: {}", av_err(r));
            }
            unsafe {
                let f = &*self.frame;
                let n = f.nb_samples as usize * OUT_CH;
                out.extend_from_slice(std::slice::from_raw_parts(f.data[0] as *const f32, n));
                av_frame_unref(self.frame);
            }
        }
    }
}

#[cfg(not(windows))]
impl Drop for Atempo {
    fn drop(&mut self) {
        use crate::av_sys::*;
        unsafe {
            av_frame_free(&mut self.frame);
            avfilter_graph_free(&mut self.graph);
        }
    }
}

#[cfg(not(windows))]
fn av_err(r: i32) -> String {
    let mut b = [0 as std::ffi::c_char; 128];
    unsafe {
        crate::av_sys::av_strerror(r, b.as_mut_ptr(), b.len());
        std::ffi::CStr::from_ptr(b.as_ptr()).to_string_lossy().into_owned()
    }
}

/// Windows: build only (PUB-REPO), no libav.
#[cfg(windows)]
pub struct Atempo;

#[cfg(windows)]
impl Atempo {
    pub fn new(_speed: f64) -> Result<Self> {
        anyhow::bail!("not supported on Windows")
    }
    pub fn process(&mut self, _input: &[f32], _out: &mut Vec<f32>) -> Result<()> {
        Ok(())
    }
    pub fn finish(&mut self, _out: &mut Vec<f32>) -> Result<()> {
        Ok(())
    }
}

/// Media time in µs -> media frames at `OUT_RATE` (rounded).
fn us_to_frames(us: i64) -> i64 {
    ((us as i128 * OUT_RATE as i128 + 500_000).div_euclid(1_000_000)) as i64
}

/// Media frames -> media time in µs (rounded).
fn frames_to_us(f: f64) -> i64 {
    (f * 1e6 / OUT_RATE as f64).round() as i64
}

/// The speed stage of the audio decode thread: decoded PCM in, PCM at the current speed out,
/// with the media time of the first output sample of each batch (for `Pcm::push_at`).
pub struct Stretch {
    speed: f64,
    /// None at speed 1 (no filter), else made at the first input after a start or change.
    filter: Option<Atempo>,
    /// Media position in frames of the next filter output sample: the position of the
    /// filter's first input plus its output so far times the speed.
    out_at: f64,
    /// The last decoded PCM (interleaved) and the media position in frames of its first frame.
    hist: VecDeque<f32>,
    hist_start: i64,
    /// The input has ended (`finish`): a speed change processes the rest and finishes again.
    ended: bool,
}

impl Default for Stretch {
    fn default() -> Self {
        Self::new()
    }
}

impl Stretch {
    pub fn new() -> Self {
        Stretch { speed: 1.0, filter: None, out_at: 0.0, hist: VecDeque::new(), hist_start: 0, ended: false }
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// A new generation (start, seek, track switch): forget the old PCM. The speed stays.
    pub fn restart(&mut self) {
        self.filter = None;
        self.hist.clear();
        self.ended = false;
    }

    /// Decoded `input` whose first frame is at media time `at_us`. Appends the output to
    /// `out` (cleared first) and gives the media time in µs of its first sample.
    pub fn feed(&mut self, at_us: i64, input: &[f32], out: &mut Vec<f32>) -> Result<i64> {
        out.clear();
        let at = us_to_frames(at_us);
        self.remember(at, input);
        if self.speed == 1.0 {
            out.extend_from_slice(input);
            return Ok(at_us);
        }
        self.run(at, input, out)
    }

    /// The decoder's last PCM went through `feed`: append the filter's rest to `out` (cleared
    /// first) and give its media time.
    pub fn finish(&mut self, out: &mut Vec<f32>) -> Result<Option<i64>> {
        out.clear();
        self.ended = true;
        let Some(f) = self.filter.as_mut() else { return Ok(None) };
        let at = frames_to_us(self.out_at);
        f.finish(out)?;
        self.out_at += (out.len() / OUT_CH) as f64 * self.speed;
        Ok(Some(at))
    }

    /// Change the speed. `from_us`: the queued PCM after this media time was dropped
    /// (`Pcm::respeed`): the kept decoded PCM from there is processed again at the new speed
    /// into `out` (cleared first), whose media time is returned. None: nothing to process
    /// again (the speed applies to the next input). Gives also whether the kept PCM reached
    /// back to `from_us` (false: the part before the kept PCM is missing).
    pub fn set_speed(&mut self, speed: f64, from_us: Option<i64>, out: &mut Vec<f32>) -> Result<(Option<i64>, bool)> {
        out.clear();
        self.speed = speed;
        self.filter = None;
        let Some(from_us) = from_us else { return Ok((None, true)) };
        let from = us_to_frames(from_us);
        let covered = from >= self.hist_start;
        let skip = ((from - self.hist_start).max(0) as usize * OUT_CH).min(self.hist.len());
        let again: Vec<f32> = self.hist.iter().skip(skip).copied().collect();
        let start = self.hist_start + (skip / OUT_CH) as i64;
        if again.is_empty() {
            return Ok((None, covered));
        }
        let at = if speed == 1.0 {
            out.extend_from_slice(&again);
            frames_to_us(start as f64)
        } else {
            self.run(start, &again, out)?
        };
        if self.ended && let Some(f) = self.filter.as_mut() {
            let mut rest = Vec::new();
            f.finish(&mut rest)?;
            self.out_at += (rest.len() / OUT_CH) as f64 * self.speed;
            out.extend_from_slice(&rest);
        }
        Ok((Some(at), covered))
    }

    /// Through the filter (made at the first input, at media frame `at`).
    fn run(&mut self, at: i64, input: &[f32], out: &mut Vec<f32>) -> Result<i64> {
        if self.filter.is_none() {
            self.filter = Some(Atempo::new(self.speed)?);
            self.out_at = at as f64;
        }
        let first = frames_to_us(self.out_at);
        self.filter.as_mut().unwrap().process(input, out)?;
        self.out_at += (out.len() / OUT_CH) as f64 * self.speed;
        Ok(first)
    }

    /// Keep `input` (at media frame `at`) in the history. A gap or an overlap starts it again.
    fn remember(&mut self, at: i64, input: &[f32]) {
        let end = self.hist_start + (self.hist.len() / OUT_CH) as i64;
        if self.hist.is_empty() || (at - end).abs() > 2 {
            self.hist.clear();
            self.hist_start = at;
        }
        self.hist.extend(input.iter().copied());
        let over = (self.hist.len() / OUT_CH).saturating_sub(HISTORY_FRAMES);
        if over > 0 {
            self.hist.drain(..over * OUT_CH);
            self.hist_start += over as i64;
        }
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    /// Stereo sine at `hz`, `secs` long.
    fn tone(hz: f64, secs: f64) -> Vec<f32> {
        let n = (secs * OUT_RATE as f64) as usize;
        (0..n).flat_map(|i| {
            let v = (0.5 * (2.0 * std::f64::consts::PI * hz * i as f64 / OUT_RATE as f64).sin()) as f32;
            [v, v]
        })
        .collect()
    }

    /// Main frequency of the left channel by zero crossings (rising), over the middle part.
    fn main_hz(s: &[f32]) -> f64 {
        let l: Vec<f32> = s.iter().step_by(OUT_CH).copied().collect();
        let (a, b) = (l.len() / 4, l.len() * 3 / 4);
        let ups: Vec<usize> = (a + 1..b).filter(|&i| l[i - 1] < 0.0 && l[i] >= 0.0).collect();
        let (first, last) = (ups[0], *ups.last().unwrap());
        (ups.len() - 1) as f64 * OUT_RATE as f64 / (last - first) as f64
    }

    /// Fed in AAC-sized parts (1024 frames), as the decode thread does.
    fn stretch(speed: f64, input: &[f32]) -> Vec<f32> {
        let mut st = Stretch::new();
        let mut buf = Vec::new();
        st.set_speed(speed, None, &mut buf).unwrap();
        let mut all = Vec::new();
        let mut at = 0i64;
        for part in input.chunks(1024 * OUT_CH) {
            st.feed(at, part, &mut buf).unwrap();
            all.extend_from_slice(&buf);
            at += (part.len() / OUT_CH) as i64 * 1_000_000 / OUT_RATE as i64;
        }
        st.finish(&mut buf).unwrap();
        all.extend_from_slice(&buf);
        all
    }

    /// REQ-UX-025 acceptance 2: a 1 kHz tone at 0.5x and 1.5x keeps its frequency (error
    /// < 2%), and its length is the original length divided by the speed (error < 2%).
    #[test]
    fn pitch_kept_length_scaled() {
        let src = tone(1000.0, 4.0);
        let src_hz = main_hz(&src);
        let src_len = (src.len() / OUT_CH) as f64;
        for speed in [0.25, 0.5, 1.5, 2.0] {
            let out = stretch(speed, &src);
            let hz = main_hz(&out);
            let len = (out.len() / OUT_CH) as f64;
            let want = src_len / speed;
            let (hz_err, len_err) = ((hz - src_hz).abs() / src_hz, (len - want).abs() / want);
            println!("speed={speed} hz={hz:.1} (source {src_hz:.1}, error {:.3}%) frames={len} (want {want:.0}, error {:.3}%)", hz_err * 100.0, len_err * 100.0);
            assert!(hz_err < 0.02, "speed {speed}: {hz} Hz");
            assert!(len_err < 0.02, "speed {speed}: {len} frames, want {want}");
        }
    }

    /// REQ-UX-025 acceptance 3: at 1x no filter is made and the samples are unchanged.
    #[test]
    fn normal_speed_passes_through() {
        let src = tone(440.0, 0.5);
        let mut st = Stretch::new();
        let mut out = Vec::new();
        assert_eq!(st.feed(1_000_000, &src, &mut out).unwrap(), 1_000_000);
        assert!(st.filter.is_none());
        assert_eq!(out, src);
        assert_eq!(st.finish(&mut out).unwrap(), None);
        assert!(out.is_empty());
    }

    /// A speed change processes the kept PCM from the cut point again; the media time of the
    /// output starts there.
    #[test]
    fn speed_change_processes_again_from_the_cut() {
        let src = tone(440.0, 2.0);
        let mut st = Stretch::new();
        let mut out = Vec::new();
        for (k, part) in src.chunks(1024 * OUT_CH).enumerate() {
            st.feed(k as i64 * 1024 * 1_000_000 / OUT_RATE as i64, part, &mut out).unwrap();
        }
        // Cut at 1.5 s: 0.5 s of PCM is processed again at 1.5x.
        let (at, covered) = st.set_speed(1.5, Some(1_500_000), &mut out).unwrap();
        assert!(covered);
        assert_eq!(at, Some(1_500_000));
        let n = (out.len() / OUT_CH) as f64;
        assert!(n > 0.0 && n <= 0.5 * OUT_RATE as f64 / 1.5 + 1.0, "{n}");
        // The next input goes on after it.
        let next = tone(440.0, 0.1);
        let at = st.feed(2_000_000, &next, &mut out).unwrap();
        assert!(at > 1_500_000 && at <= 2_000_000, "{at}");
        // Before the kept PCM: not covered.
        let (_, covered) = st.set_speed(1.0, Some(0), &mut out).unwrap();
        assert!(covered, "2 s are kept");
        let (_, covered) = st.set_speed(1.0, Some(-5_000_000), &mut out).unwrap();
        assert!(!covered);
    }

    #[test]
    fn labels() {
        let l: Vec<String> = SPEEDS.iter().map(|s| label(*s)).collect();
        assert_eq!(l, ["0.5 倍", "0.75 倍", "1 倍", "1.25 倍", "1.5 倍"]);
        assert_eq!((step(&SPEEDS, 1.5, true), step(&SPEEDS, 0.5, false)), (1.5, 0.5), "the ends");
        assert_eq!(SPEEDS[index_of(&SPEEDS, 1.0)], 1.0);
        assert_eq!(SPEEDS[index_of(&SPEEDS, 1.75)], 1.0, "not in the list");
    }
}
