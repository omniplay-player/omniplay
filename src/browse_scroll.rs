//! Smooth scrolling (UX-SMOOTH-SCROLL, REQ-UX-068, design: `docs/design/UX-SMOOTH-SCROLL.md`).
//!
//! One animation for every scroll: the home page (points), a home row (card columns), the
//! episode list of the details page (episode lines) and the long player menus (points). The
//! model keeps the target; the screen draws at `ScrollAnim::pos`. The position is a function
//! of time only (`Instant` passed in), not of the frame count, so it is unit tested here.
//! A new target while the animation runs starts from the current position: no jump back, and
//! the targets add up because the model adds them up.

use std::time::{Duration, Instant};

use eframe::egui::{Pos2, Rect, Vec2};

/// Ease-out cubic: fast first, then slow, from 0 at `t` 0 to 1 at `t` 1; never above 1.
pub fn ease_out(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

/// The slow-down of a fling (`docs/design/Y-SCROLL-MOMENTUM.md` section 4): `1 - (1 - t)^k`,
/// `ease_out` when `k` is 3, a constant slow-down when `k` is 2. The speed only falls.
fn slow_down(t: f32, k: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powf(k)
}

/// The speed of `slow_down` at `t` (its slope).
fn slow_speed(t: f32, k: f32) -> f32 {
    k * (1.0 - t.clamp(0.0, 1.0)).powf(k - 1.0)
}

/// The `k` of a fling that `fling_time` gives `fd`: 3, less when an end of the page is near, at
/// least 2 (the softest stop there is in that distance). Even the fastest release
/// (`MAX_SPEED`) slows down at `WHEEL_ACC` at most, as long as the distance allows it.
fn fling_power(fd: Duration) -> f32 {
    let part = fd.as_secs_f32() * WHEEL_ACC as f32 / (3.0 * crate::theme::flick::MAX_SPEED);
    if part >= 2.0 / 3.0 { 3.0 } else { (1.0 / (1.0 - part)).max(2.0) }
}

// The scroll curve of `scroll_to` (`docs/design/UX-SMOOTH-SCROLL.md` section 2, lead decision
// 129). Two stages: a guide moves to the target with a limited acceleration (full on, then full
// brake: it stops at the target); the shown position follows the guide on a critically damped
// spring. The spring's response to a step is never negative and adds up to 1, so the shown
// position never goes past the guide, its acceleration never goes past the guide's limit, and
// it has no jumps. Wheel steps in a row add to the guide's target without a restart.

/// The acceleration limit: `ACCEL` x the step / (time of the step)². 40 px in 200 ms: 6500 px/s².
const ACCEL: f64 = 6.5;
/// The spring rate: `SPRING` / (time of the step). 200 ms: 90 per second.
const SPRING: f64 = 18.0;
/// The animation ends (at the target) when the spring is this part of the largest step away.
const STOP: f64 = 0.005;

// The vertical wheel of the page and of the details page (DEF-WHEEL-SLOW, lead decision 157,
// `docs/design/DEF-WHEEL-SLOW.md`; it replaces the wheel inertia of decision 130). Each notch
// adds its distance to the target; the guide speeds up and slows down at the same rate, so one
// notch from rest stops in about 200 ms and the last of many stops 200 ms after it. A notch the
// other way first stops the movement (at `WHEEL_ACC`), then goes back by one notch. Points; the
// details page divides them by its line height.

/// One notch (`Line` unit) on the page, points: one notch of a browser.
pub const WHEEL_NOTCH: f32 = 120.0;
/// The speed-up of a notch, and the stop of a notch the other way (points/s²).
pub const WHEEL_ACC: f64 = 19500.0;
/// The slow-down after it (points/s²): the same, so a notch from rest stops in about 200 ms.
pub const WHEEL_DEC: f64 = 19500.0;
/// The speed limit of the wheel on a fling (points/s). A faster fling keeps its speed, not more.
pub const WHEEL_VMAX: f64 = 4000.0;

// The wheel inertia (Y-SCROLL-MOMENTUM, REQ-UX-099, `docs/design/Y-SCROLL-MOMENTUM.md` section
// 2; it replaces the 200 ms stop above, which stays for a notch on a drag or touchpad fling).
// A notch speeds the page up at `WHEEL_ACC`, then the page slows down on a long, soft curve.
// One notch from rest still moves one notch.

/// The speed a notch adds (points/s). It counts when the page then goes farther than the
/// notches so far (a fast spin).
pub const NOTCH_SPEED: f64 = 600.0;
/// The speed that `NOTCH_SPEED` adds up to at most (points/s).
pub const SPIN_VMAX: f64 = 4000.0;
/// The limit when the notches come faster than that (points/s).
pub const WHEEL_TOP: f64 = 8000.0;
/// The slow-down from speed `v` takes `COAST_MIN` + `COAST_PER_SPEED` x `v`, at most
/// `COAST_MAX` (seconds).
const COAST_MIN: f64 = 0.1;
const COAST_PER_SPEED: f64 = 0.00017;
const COAST_MAX: f64 = 1.15;
/// The parts of constant slow-down that make the curve.
const COAST_PARTS: usize = 4;
/// The wheel ends this close to its target (points): below it the last frame does not speed up.
const COAST_STOP: f64 = 0.02;

/// The guide: parts of constant acceleration (seconds, units/s²).
type Parts = [(f64, f64); 8];
const STILL: Parts = [(0.0, 0.0); 8];

/// A `scroll_to` movement (`ScrollAnim::smooth`). Units of the user (points, columns, lines).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Smooth {
    /// At `ScrollAnim::start`: the guide's position and speed, the shown position and speed.
    s: f64,
    sv: f64,
    p: f64,
    pv: f64,
    /// The guide from then: parts of constant acceleration (seconds, units/s²), then still.
    parts: Parts,
    /// The acceleration limit (units/s²); it stays while it moves.
    acc: f64,
    /// The spring rate (per second).
    w: f64,
    /// The largest step of this movement: the end threshold is `STOP` of it (the wheel inertia:
    /// `COAST_STOP`).
    step: f64,
    /// At the target from `start` + `end`.
    end: Duration,
    /// Wheel inertia (`ScrollAnim::wheel_to`): a fling for a press or a key (they stop it).
    wheel: bool,
}

/// The guide (`x`, `v`, acceleration `a`) and the spring (`p`, `pv`, rate `w`) after `dt`
/// seconds. Exact: the spring's response to a guide of constant acceleration is the guide's
/// curve `x - 2v/w + 3a/w²` plus `(c + d t) e^(-w t)`.
fn advance(st: [f64; 4], a: f64, w: f64, dt: f64) -> [f64; 4] {
    let [x, v, p, pv] = st;
    let c = p - (x - 2.0 * v / w + 3.0 * a / (w * w));
    let d = pv - (v - 2.0 * a / w) + w * c;
    let x2 = x + v * dt + a * dt * dt / 2.0;
    let v2 = v + a * dt;
    let e = (-w * dt).exp();
    let p2 = x2 - 2.0 * v2 / w + 3.0 * a / (w * w) + (c + d * dt) * e;
    let pv2 = v2 - 2.0 * a / w + (d - w * (c + d * dt)) * e;
    [x2, v2, p2, pv2]
}

/// The guide from `x` at `v` to a stop at `to` with acceleration `acc` at most: full on, then
/// full brake (the shortest time). The second part ends at `to` at speed 0. A target ahead that
/// `acc` cannot stop at (a step back while it moves fast): it brakes harder, just enough to
/// stop at `to`, never past it.
fn guide(x: f64, v: f64, to: f64, acc: f64) -> Parts {
    let mut parts = STILL;
    let d = to - x;
    let brake = v * v.abs() / (2.0 * acc);
    if v != 0.0 && d * v > 0.0 && brake.abs() >= d.abs() {
        parts[0] = (2.0 * d / v, -v * v / (2.0 * d));
        return parts;
    }
    let g = if d > brake { 1.0 } else { -1.0 };
    let top = (acc * g * d + v * v / 2.0).max(0.0).sqrt();
    parts[0] = (((top - g * v) / acc).max(0.0), g * acc);
    parts[1] = (top / acc, -g * acc);
    parts
}

/// The slow-down time from `v` (points/s).
fn coast_time(v: f64) -> f64 {
    (COAST_MIN + COAST_PER_SPEED * v).min(COAST_MAX)
}

/// The speed at the end of each part of the slow-down, as a part of the first speed:
/// `(1 - t)^m`. And the distance, as a part of first speed x time.
fn coast_shape(m: f64) -> ([f64; COAST_PARTS + 1], f64) {
    let n = COAST_PARTS as f64;
    let at: [f64; COAST_PARTS + 1] = std::array::from_fn(|i| (1.0 - i as f64 / n).powf(m));
    (at, at.windows(2).map(|w| (w[0] + w[1]) / 2.0 / n).sum())
}

/// How far the guide goes from speed `u` when a notch brings it to `top` (points, points/s).
fn coast_reach(u: f64, top: f64) -> f64 {
    (top * top - u * u) / (2.0 * WHEEL_ACC) + top * coast_time(top) * coast_shape(2.0).1
}

/// The guide of the wheel inertia over `d` points (> 0) from speed `u` (>= 0) to a stop: up to
/// the speed that `coast_reach`es `d`, then slower and slower. Already too fast for `d` (an end
/// of the page is near): no speed-up, a shorter slow-down, straighter where `WHEEL_ACC` needs it.
fn coast(d: f64, u: f64) -> [(f64, f64); COAST_PARTS + 2] {
    let mut parts = [(0.0, 0.0); COAST_PARTS + 2];
    let (mut lo, mut hi) = (u, WHEEL_TOP.max(u));
    let over = d - coast_reach(u, hi);
    if over >= 0.0 {
        parts[1] = (over / hi, 0.0);
        lo = hi;
    } else if coast_reach(u, u) < d {
        for _ in 0..50 {
            let mid = (lo + hi) / 2.0;
            if coast_reach(u, mid) < d { lo = mid } else { hi = mid }
        }
    }
    let top = lo;
    parts[0] = ((top - u) / WHEEL_ACC, WHEEL_ACC);
    let left = d - (top * top - u * u) / (2.0 * WHEEL_ACC) - parts[1].0 * top;
    let n = COAST_PARTS as f64;
    for m in [2.0, 1.8, 1.6, 1.4, 1.2, 1.0] {
        let (at, c) = coast_shape(m);
        let dt = left / (top * c) / n;
        for i in 0..COAST_PARTS {
            parts[i + 2] = (dt, -top * (at[i] - at[i + 1]) / dt);
        }
        if parts[2..].iter().all(|p| -p.1 <= WHEEL_ACC) {
            break;
        }
    }
    parts
}

/// The guide of the wheel from `x` at `v` to a stop at `to`. `soft`: the wheel inertia
/// (`coast`), `unit` points per unit. Else (on a drag or touchpad fling): on at `acc` up to the
/// top speed (at most `vmax`), on at that speed, then slow down at `dec` to stop at `to`.
/// `base`: a notch the other way; first it stops at `base` (where `acc` stops it, or sooner),
/// then goes to `to` from rest. Too fast to stop at `to` with `dec` (a fling, an end of the
/// page): it slows down harder, just enough to stop at `to`, never past it.
fn wheel_guide(x: f64, v: f64, to: f64, base: Option<f64>, unit: f64, soft: bool) -> Parts {
    let (acc, dec, vmax) = (WHEEL_ACC / unit, WHEEL_DEC / unit, (WHEEL_VMAX / unit).max(v.abs()));
    let mut parts = STILL;
    let (mut x, mut v, mut n) = (x, v, 0);
    let brake = |x: f64, v: f64| (v.abs() / acc, -v.signum() * acc, x + v * v.abs() / (2.0 * acc));
    if let Some(b) = base.filter(|_| v != 0.0) {
        let (t, a, at) = if (b - x) * v > 0.0 { (2.0 * (b - x) / v, -v * v / (2.0 * (b - x)), b) } else { brake(x, v) };
        parts[0] = (t, a);
        (x, v, n) = (at, 0.0, 1);
    }
    let d = to - x;
    if !soft && v != 0.0 && d * v > 0.0 && v * v / (2.0 * dec) >= d.abs() {
        parts[n] = (2.0 * d / v, -v * v / (2.0 * d));
        return parts;
    }
    if v != 0.0 && d * v <= 0.0 {
        let (t, a, at) = brake(x, v);
        parts[n] = (t, a);
        (x, v, n) = (at, 0.0, n + 1);
    }
    let d = to - x;
    if d == 0.0 {
        return parts;
    }
    let (g, u) = (d.signum(), v.abs());
    if soft {
        for (p, (t, a)) in parts[n..].iter_mut().zip(coast(d.abs() * unit, u * unit)) {
            *p = (t, g * a / unit);
        }
        return parts;
    }
    let top = ((d.abs() + u * u / (2.0 * acc)) / (0.5 / acc + 0.5 / dec)).sqrt().min(vmax).max(u);
    let (d1, d3) = ((top * top - u * u) / (2.0 * acc), top * top / (2.0 * dec));
    parts[n] = ((top - u) / acc, g * acc);
    parts[n + 1] = ((d.abs() - d1 - d3).max(0.0) / top, 0.0);
    parts[n + 2] = (top / dec, -g * dec);
    parts
}

impl Smooth {
    /// The state `secs` after the start (guide, guide speed, shown, shown speed), to `to`.
    fn at(&self, to: f64, secs: f64) -> [f64; 4] {
        let mut st = [self.s, self.sv, self.p, self.pv];
        let mut left = secs;
        for (t, a) in self.parts {
            let dt = t.min(left);
            st = advance(st, a, self.w, dt);
            left -= dt;
            if left <= 0.0 {
                return st;
            }
        }
        advance([to, 0.0, st[2], st[3]], 0.0, self.w, left)
    }

    /// When the shown position is `STOP` x `step` from `to` (and only closer from then on).
    fn end_time(&self, to: f64) -> Duration {
        let guide: f64 = self.parts.iter().map(|p| p.0).sum();
        let [_, _, p, pv] = self.at(to, guide);
        // The rest: e(t) = (c + d t) e^(-w t), below (|c| + |d| t) e^(-w t), which only falls
        // from max(0, 1/w - |c|/|d|) on.
        let (c, d, w) = (p - to, pv + self.w * (p - to), self.w);
        let lim = STOP * self.step;
        let from = if d == 0.0 { 0.0 } else { (1.0 / w - c.abs() / d.abs()).max(0.0) };
        let mut t = 0.0;
        while t < 5.0 && (t < from || (c.abs() + d.abs() * t) * (-w * t).exp() > lim) {
            t += 0.0005;
        }
        Duration::try_from_secs_f64(guide + t).unwrap_or(Duration::ZERO)
    }
}

/// One frame of a running animation, for the `[ui] scroll` log line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub pos: f32,
    pub target: f32,
    /// Milliseconds since the movement started (a new target while it moves keeps counting).
    pub ms: f64,
}

/// A scroll position moving to its target (`docs/design/UX-SMOOTH-SCROLL.md` section 1).
/// `scroll_to` moves on the two-stage curve (`Smooth`); `snap` and a fling (UX-FLICK-SCROLL) on
/// the ease-out curve: a fling goes straight to its target, a row's card (lead decision 135).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollAnim {
    /// The position when it started; with no animation the position (a held drag: not the
    /// target).
    from: f32,
    to: f32,
    /// Start of the animation to `to`; None: at `from`.
    start: Option<Instant>,
    dur: Duration,
    /// Start of the movement: the first `start` while it moved without a stop (for the log).
    began: Option<Instant>,
    /// A fling (`docs/design/UX-FLICK-SCROLL.md` section 3): a press or a key stops it.
    fling: bool,
    /// The curve of a fling and of `snap` (`slow_down`'s `k`).
    power: f32,
    /// The wheel inertia goes on from a fling of a drag or the touchpad (`wheel_to`): it is still
    /// that fling for a press (`origin`, DEF-FLING-CLICK).
    drag: bool,
    /// A `scroll_to` movement: on this curve, not on the ease-out curve.
    smooth: Option<Smooth>,
}

impl Default for ScrollAnim {
    fn default() -> Self {
        Self::at(0.0)
    }
}

impl ScrollAnim {
    /// At `pos`, no animation.
    pub const fn at(pos: f32) -> Self {
        ScrollAnim { from: pos, to: pos, start: None, dur: Duration::ZERO, began: None, fling: false, power: 3.0, drag: false, smooth: None }
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    /// The position at `now`.
    pub fn pos(&self, now: Instant) -> f32 {
        self.motion(now).0
    }

    /// The position and speed (units per second) at `now`, and the smooth state if it moves on
    /// the two-stage curve.
    fn motion(&self, now: Instant) -> (f32, f32, Option<[f64; 4]>) {
        let Some(s) = self.start else { return (self.from, 0.0, None) };
        let e = now.saturating_duration_since(s);
        if let Some(m) = self.smooth {
            if e >= m.end {
                return (self.to, 0.0, None);
            }
            let st = m.at(self.to as f64, e.as_secs_f64());
            return (st[2] as f32, st[3] as f32, Some(st));
        }
        let from = self.from;
        if self.dur.is_zero() || e >= self.dur {
            (self.to, 0.0, None)
        } else {
            let t = e.as_secs_f32() / self.dur.as_secs_f32();
            (from + (self.to - from) * slow_down(t, self.power), (self.to - from) / self.dur.as_secs_f32() * slow_speed(t, self.power), None)
        }
    }

    /// Move to `to` from the position at `now`, on the two-stage curve: one step of `dur` (a
    /// wheel step, a key, a page of a row) stops at the target in about `dur`. A new target
    /// while it moves keeps the position, the speed and the acceleration. The same target: no
    /// change (a running animation goes on). A target the other way stops the movement where
    /// it is and starts from rest; a step back to a target still ahead brakes harder, never past
    /// the target (`guide`).
    pub fn scroll_to(&mut self, to: f32, dur: Duration, now: Instant) {
        if to == self.to {
            return;
        }
        let m = self.motion(now);
        self.retarget(to, dur, now, m);
    }

    /// `scroll_to` from the motion `(pos, speed, smooth state)` at `now`. At the target at rest
    /// (also after a stop, `back`), or with no way to plan (a zero step, a zero time): at the
    /// target at once. No NaN or infinite time reaches a `Duration`.
    fn retarget(&mut self, to: f32, dur: Duration, now: Instant, (pos, speed, st): (f32, f32, Option<[f64; 4]>)) {
        let began = self.began.filter(|_| self.start.is_some());
        let secs = dur.as_secs_f64();
        let w = SPRING / secs;
        // The other way (REQ-UX-068 (5)): it stops where it is and goes back from rest, not on
        // past the position first. Also when the target is still ahead of the position but the
        // guide is already at it or past it: from rest, so the position never passes the target.
        let past = st.is_some_and(|[s, sv, ..]| sv != 0.0 && (to as f64 - s) * sv <= 0.0);
        let back = (to - pos) * speed < 0.0 || past;
        let (pos64, speed) = (pos as f64, if back { 0.0 } else { speed as f64 });
        if dur.is_zero() || pos == to && speed == 0.0 {
            self.go(pos, to, Duration::ZERO, None, now);
            return;
        }
        let st = st.filter(|_| !back);
        let (to64, prev) = (to as f64, self.smooth.filter(|_| st.is_some()));
        // The step: the change of the target while it moves on this curve, else the way to go.
        let step = match prev {
            Some(_) => (to64 - self.to as f64).abs(),
            None => (to64 - pos64).abs(),
        };
        let acc = (ACCEL * step / (secs * secs)).max(prev.map_or(0.0, |m| m.acc));
        let step = step.max(prev.map_or(0.0, |m| m.step));
        // Not on this curve yet: the guide leads so that the spring goes on at this speed.
        let [s, sv, p, pv] = st.unwrap_or([pos64 + 2.0 * speed / w, speed, pos64, speed]);
        let parts = guide(s, sv, to64, acc);
        let finite = acc > 0.0 && w.is_finite() && parts.iter().all(|(t, a)| t.is_finite() && a.is_finite());
        if !finite {
            self.go(pos, to, Duration::ZERO, None, now);
            return;
        }
        let mut m = Smooth { s, sv, p, pv, parts, acc, w, step, end: Duration::ZERO, wheel: false };
        m.end = m.end_time(to64);
        *self = ScrollAnim { from: pos, to, start: Some(now), dur, began: began.or(Some(now)), fling: false, power: 3.0, drag: false, smooth: Some(m) };
    }

    /// The guide's position and speed at `now` (units, units/s), for the wheel. Not on the
    /// two-stage curve (a fling, `snap`): it leads the position so that the spring goes on at
    /// this speed.
    fn lead(&self, now: Instant) -> (f32, f32, [f64; 4]) {
        let (pos, speed, st) = self.motion(now);
        let w = SPRING / crate::theme::scroll::STEP.as_secs_f64();
        let (p, v) = (pos as f64, speed as f64);
        (pos, speed, st.unwrap_or([p + 2.0 * v / w, v, p, v]))
    }

    /// A wheel notch the way `dir` (positive: forward) while it moves the other way: where it
    /// stops before it goes back (`wheel_to`'s `base`), braking at `WHEEL_ACC`, never past the
    /// current target (an end of the page, the end of a fling). None: it is still or moves the
    /// way of the notch; the notch adds to the target. `unit`: points per unit.
    pub fn wheel_stop(&self, dir: f32, unit: f32, now: Instant) -> Option<f32> {
        let [s, sv, ..] = self.lead(now).2;
        if sv == 0.0 || sv * dir as f64 >= 0.0 {
            return None;
        }
        let stop = (s + sv * sv.abs() / (2.0 * WHEEL_ACC / unit as f64)) as f32;
        Some(if sv > 0.0 { stop.min(self.to) } else { stop.max(self.to) })
    }

    /// Where a wheel notch of `d` units (signed) starts (decision 157): the `base` of
    /// `wheel_to` (`wheel_stop`, a notch the other way) and the point the notch adds to. On a
    /// drag or touchpad fling the fling ends: the target is the farther of one notch from the
    /// position and the point where `WHEEL_ACC` stops the fling (so no brake harder than the
    /// limit); the other way, it stops first (`base`), then goes back one notch. Else the notch
    /// adds to the target, and the target is farther when the page at the speed now plus
    /// `NOTCH_SPEED` coasts farther (REQ-UX-099 (1)).
    pub fn wheel_from(&self, d: f32, unit: f32, now: Instant) -> (Option<f32>, f32) {
        let base = self.wheel_stop(d, unit, now);
        if let Some(b) = base {
            return (base, b);
        }
        let [s, sv, ..] = self.lead(now).2;
        if self.origin() != Some(Origin::Drag) {
            let u = unit as f64;
            let v = sv.abs() * u;
            let top = (v + NOTCH_SPEED * (d.abs() * unit / WHEEL_NOTCH) as f64).min(SPIN_VMAX).max(v);
            let far = (s + d.signum() as f64 * coast_reach(v, top) / u) as f32;
            // The episode list stops on a whole line.
            let far = if unit == 1.0 { far } else { far.round() };
            return (None, if d > 0.0 { self.to.max(far - d) } else { self.to.min(far - d) });
        }
        let stop = (s + sv * sv.abs() / (2.0 * WHEEL_ACC / unit as f64)) as f32;
        let one = self.pos(now) + d;
        let to = if d > 0.0 { one.max(stop) } else { one.min(stop) };
        (None, to - d)
    }

    /// Wheel inertia (DEF-WHEEL-INERTIA): to the new target `to` from the motion at `now`, on
    /// the wheel's guide (`wheel_guide`) and the spring of `STEP`. The position, speed and
    /// acceleration go on with no jump (also from a fling). `base`: the notch goes the other
    /// way, it stops there first (`wheel_stop`). `unit`: points per unit (the page 1, the
    /// episode list its line height). Returns the top speed of the plan, points/s (the log).
    pub fn wheel_to(&mut self, to: f32, base: Option<f32>, unit: f32, now: Instant) -> f32 {
        if to == self.to && base.is_none() {
            return 0.0;
        }
        let began = self.began.filter(|_| self.start.is_some());
        let (pos, speed, [s, sv, p, pv]) = self.lead(now);
        let (u, dur) = (unit as f64, crate::theme::scroll::STEP);
        // A notch on a fling of a drag or the touchpad: still that fling (DEF-FLING-CLICK), and
        // it stops soon (decision 157).
        let drag = self.origin() == Some(Origin::Drag);
        let parts = wheel_guide(s, sv, to as f64, base.map(f64::from), u, !drag);
        let w = SPRING / dur.as_secs_f64();
        if pos == to && speed == 0.0 || !parts.iter().all(|(t, a)| t.is_finite() && a.is_finite()) {
            self.go(pos, to, Duration::ZERO, None, now);
            return 0.0;
        }
        let step = if drag { WHEEL_NOTCH as f64 } else { COAST_STOP / STOP } / u;
        let mut m = Smooth { s, sv, p, pv, parts, acc: WHEEL_ACC / u, w, step, end: Duration::ZERO, wheel: true };
        m.end = m.end_time(to as f64);
        *self = ScrollAnim { from: pos, to, start: Some(now), dur, began: began.or(Some(now)), fling: false, power: 3.0, drag, smooth: Some(m) };
        let mut top = sv.abs();
        let mut v = sv;
        for (t, a) in parts {
            v += t * a;
            top = top.max(v.abs());
        }
        (top * u) as f32
    }

    /// Where a page key counts its page from (Y-BROWSE-PAGEKEYS), `d` points signed: the target,
    /// so quick presses add up; on a drag or touchpad fling as a wheel notch (`wheel_from`).
    pub fn page_from(&self, d: f32, now: Instant) -> f32 {
        if self.origin() == Some(Origin::Drag) { self.wheel_from(d, 1.0, now).1 } else { self.to }
    }

    /// A page key: to `to` (points) on the curve and the limits of the wheel (`wheel_to`). When
    /// the movement cannot stop before `to`, or goes the other way, it stops first.
    pub fn page_to(&mut self, to: f32, now: Instant) {
        let v = self.lead(now).2[1] as f32;
        let base = self.wheel_stop(-v, 1.0, now).filter(|b| (to - b) * v < 0.0);
        self.wheel_to(to, base, 1.0, now);
    }

    /// From `from` to `to` in `dur` on the ease-out curve (no fling). `began`: the movement
    /// went on from then.
    fn go(&mut self, from: f32, to: f32, dur: Duration, began: Option<Instant>, now: Instant) {
        let start = (from != to && !dur.is_zero()).then_some(now);
        let began = start.and(began.or(start));
        *self = ScrollAnim { from: if start.is_some() { from } else { to }, to, start, dur, began, fling: false, power: 3.0, drag: false, smooth: None };
    }
    /// At `to` at once (no animation).
    pub fn jump(&mut self, to: f32) {
        *self = Self::at(to);
    }

    /// A drag holds the position at `pos` while the model's target is `to` (UX-FLICK-SCROLL: a
    /// row is dragged between two cards; its target is a whole card). No animation.
    pub fn hold(&mut self, pos: f32, to: f32) {
        *self = ScrollAnim { from: pos, to, ..Self::at(to) };
    }

    /// From the position at `now` (a held drag too) to the target in `dur`: a row aligns to a
    /// card after a drag.
    pub fn snap(&mut self, dur: Duration, now: Instant) {
        let to = self.to;
        self.go(self.pos(now), to, dur, None, now);
    }

    /// A fling from the position at `now` to the target `to` in `fd` on the ease-out curve, one
    /// move (lead decision 135: a row stops on its card, never past it and back). It starts at
    /// the release speed when `fd` is `fling_time`'s. A zero time or no way to go: at `to`.
    pub fn fling(&mut self, to: f32, fd: Duration, now: Instant) {
        let from = self.pos(now);
        if fd.is_zero() || from == to {
            self.jump(to);
            return;
        }
        // The same start speed with another `k`: the time in proportion to it.
        let power = fling_power(fd);
        *self = ScrollAnim { from, to, start: Some(now), dur: fd.mul_f32(power / 3.0), began: Some(now), fling: true, power, drag: false, smooth: None };
    }

    /// A fling still runs, or the wheel inertia (`wheel_to`): a press or a key stops it
    /// (REQ-UX-069).
    pub fn flinging(&self) -> bool {
        self.start.is_some() && (self.fling || self.smooth.is_some_and(|m| m.wheel))
    }

    /// What started the running fling (DEF-FLING-CLICK): the wheel, or a drag or the touchpad
    /// (also when a wheel notch went on from it). None: no fling.
    pub fn origin(&self) -> Option<Origin> {
        self.flinging().then_some(if self.fling || self.drag { Origin::Drag } else { Origin::Wheel })
    }

    /// A target changed without a user scroll: jump to it. Returns whether it jumped.
    pub fn follow(&mut self, to: f32) -> bool {
        let changed = to != self.to;
        if changed {
            self.jump(to);
        }
        changed
    }

    /// The frame at `now` while an animation runs (also its last frame, at the target).
    pub fn frame(&self, now: Instant) -> Option<Frame> {
        self.start?;
        let b = self.began?;
        Some(Frame { pos: self.pos(now), target: self.to, ms: now.saturating_duration_since(b).as_secs_f64() * 1000.0 })
    }

    /// End a finished animation (after its last frame was drawn). Returns whether it still runs.
    pub fn settle(&mut self, now: Instant) -> bool {
        let total = match self.smooth {
            Some(m) => m.end,
            None => self.dur,
        };
        if self.start.is_some_and(|s| now.saturating_duration_since(s) >= total) {
            *self = Self::at(self.to);
        }
        self.start.is_some()
    }

    pub fn running(&self) -> bool {
        self.start.is_some()
    }
}

/// Where a fling from `p` at `v` (units per second) ends with nothing in the way: the ease-out
/// curve of time `t` starts at 3 x distance / `t`, so that speed is `v`.
pub fn fling_end(p: f32, v: f32, t: Duration) -> f32 {
    p + v * t.as_secs_f32() / 3.0
}

/// The time of a fling from `p` to `end` that starts at `v`: `t` when `end` is `fling_end`,
/// shorter when the model cut the end (an end of the page or row) or a row's card is before
/// it, at most `t` (a card after it: a little faster start). Zero: `end` is not ahead (no
/// fling).
pub fn fling_time(p: f32, end: f32, v: f32, t: Duration) -> Duration {
    let s = if v == 0.0 { 0.0 } else { 3.0 * (end - p) / v };
    if s.is_finite() && s > 0.0 { Duration::from_micros((s.min(t.as_secs_f32()) * 1e6).round() as u64) } else { Duration::ZERO }
}

// ---------------------------------------------------------------------------------------------
// Drag and fling (UX-FLICK-SCROLL, REQ-UX-069, design: `docs/design/UX-FLICK-SCROLL.md`)

/// What a drag scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scroller {
    /// The home page (or a top bar page), up and down.
    Page,
    /// A home row, sideways.
    Row(usize),
    /// The episode list of the details page, up and down.
    Ep,
}

/// What is under the pointer when a gesture starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Under {
    /// The home page area (it scrolls up and down).
    pub page: bool,
    /// The cards of this row.
    pub row: Option<usize>,
    /// The episode list of the details page.
    pub ep: bool,
}

impl Under {
    pub fn any(&self) -> bool {
        self.page || self.row.is_some() || self.ep
    }
}

/// How a gesture ended, for the `[ui] fling` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    /// The mouse button (or the finger of a touch screen) was released.
    Drag,
    /// The touchpad sent `End` (or `Cancel`).
    Ended,
    /// No touchpad `End` `PAN_TIMEOUT` after its last move.
    Timeout,
}

impl Src {
    pub fn name(self) -> &'static str {
        match self {
            Src::Drag => "drag",
            Src::Ended => "ended",
            Src::Timeout => "timeout",
        }
    }
}

/// What started a fling (DEF-FLING-CLICK, `docs/design/UX-FLICK-SCROLL.md` section 3.4): a press
/// that stops a wheel fling still clicks; one that stops a drag or touchpad fling does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The wheel inertia (`ScrollAnim::wheel_to`) from rest or from another wheel fling.
    Wheel,
    /// The release of a drag or of a touchpad sequence (`ScrollAnim::fling`), and a wheel notch
    /// that went on from it.
    Drag,
}

impl Origin {
    /// For the `fling stop src=` log.
    pub fn name(self) -> &'static str {
        match self {
            Origin::Wheel => "wheel",
            Origin::Drag => "drag",
        }
    }
}

/// One press of the mouse (or touch screen), or one touchpad scroll sequence (`Start` to `End`).
/// Positions in logical pixels: the pointer, or the sum of the touchpad deltas.
#[derive(Clone, Debug)]
pub struct Gesture {
    /// A touchpad sequence: it scrolls from the first move (no 6 px threshold).
    pub pad: bool,
    under: Under,
    origin: Vec2,
    cur: Vec2,
    /// Decided once it moved past the threshold: the scroller (`Some(None)`: a drag that scrolls
    /// nothing, sideways off the rows).
    pub on: Option<Option<Scroller>>,
    horizontal: bool,
    /// The scroller's position (its own units) when the drag was decided.
    pub start: f32,
    /// The positions over time, for the speed.
    samples: Vec<(Instant, Vec2)>,
    /// The last move (or the start).
    pub last: Instant,
}

impl Gesture {
    /// A press at `pos`.
    pub fn press(pos: Vec2, under: Under, now: Instant) -> Self {
        Gesture { pad: false, under, origin: pos, cur: pos, on: None, horizontal: false, start: 0.0, samples: vec![(now, pos)], last: now }
    }

    /// A touchpad `Start` with the pointer over `under`.
    pub fn pan(under: Under, now: Instant) -> Self {
        Gesture { pad: true, ..Self::press(Vec2::ZERO, under, now) }
    }

    /// The pointer moved to `cur` (touchpad: by `cur - self.cur()`). Returns the scroller when
    /// the drag is decided in this move: past the threshold, the larger of the two moves gives
    /// the direction for the rest of the gesture (REQ-UX-069).
    pub fn to(&mut self, cur: Vec2, now: Instant) -> Option<Option<Scroller>> {
        self.cur = cur;
        self.last = now;
        self.samples.push((now, cur));
        if self.on.is_some() {
            return None;
        }
        let d = cur - self.origin;
        let limit = if self.pad { 0.0 } else { crate::theme::flick::DRAG_START };
        if d.length() <= limit {
            return None;
        }
        self.horizontal = d.x.abs() > d.y.abs();
        let u = self.under;
        let s = if self.horizontal {
            u.row.map(Scroller::Row)
        } else if u.ep {
            Some(Scroller::Ep)
        } else if u.page {
            Some(Scroller::Page)
        } else {
            None
        };
        self.on = Some(s);
        Some(s)
    }

    pub fn cur(&self) -> Vec2 {
        self.cur
    }

    /// The scroller moves this far (pixels, positive: forward, the page down or the row on to
    /// later cards): the pointer moved the other way.
    pub fn offset(&self) -> f32 {
        self.along(self.cur)
    }

    fn along(&self, p: Vec2) -> f32 {
        let d = self.origin - p;
        if self.horizontal { d.x } else { d.y }
    }

    /// The release speed (pixels per second, forward positive): the average over the `window`
    /// before `end` (since the start when it is younger).
    pub fn speed(&self, end: Instant, window: Duration) -> f32 {
        let p = self.offset();
        let at = end.checked_sub(window);
        match at.and_then(|a| self.samples.iter().rev().find(|(t, _)| *t <= a)) {
            Some(&(_, q)) => (p - self.along(q)) / window.as_secs_f32(),
            None => {
                let (t0, q) = self.samples[0];
                let dt = end.saturating_duration_since(t0).as_secs_f32();
                if dt > 0.0 { (p - self.along(q)) / dt } else { 0.0 }
            }
        }
    }
}

/// The gesture state of the browse window, and what the last frame drew for it.
#[derive(Clone, Debug, Default)]
pub struct Flick {
    pub g: Option<Gesture>,
    /// The current press stopped a fling: its release is no click.
    pub stopped: bool,
    /// This frame's release ended a drag or stopped a fling: the clicks of this frame are
    /// dropped (cards, buttons, episodes).
    pub no_click: bool,
    /// The home page area and each row's band of cards, from the last frame.
    pub area: Option<Rect>,
    pub rows: Vec<(usize, Rect)>,
    /// One card column of the rows (card width and gap), points.
    pub step: f32,
    /// The episode list of the details page, from the last frame.
    pub ep: Option<Rect>,
}

impl Flick {
    /// What is at `pos` on the home page (`home`) or the details page (`details`).
    pub fn under(&self, pos: Pos2, home: bool, details: bool) -> Under {
        if details {
            return Under { ep: self.ep.is_some_and(|r| r.contains(pos)), ..Under::default() };
        }
        if !home || !self.area.is_some_and(|a| a.contains(pos)) {
            return Under::default();
        }
        Under { page: true, row: self.rows.iter().find(|(_, r)| r.contains(pos)).map(|(ri, _)| *ri), ep: false }
    }

    /// A drag is on (past the threshold).
    pub fn dragging(&self) -> bool {
        self.g.as_ref().is_some_and(|g| g.on.is_some())
    }
}

/// The scroll targets of the browse model (`docs/design/UX-SMOOTH-SCROLL.md` section 3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Targets {
    /// Which page the home state shows (the top bar tab): another page jumps.
    pub page_key: String,
    /// `HomeState::scroll`, points.
    pub page: f32,
    /// `RowState::left` of each home row, columns.
    pub rows: Vec<f32>,
    /// The details page (title and season) and its `ep_top`, lines.
    pub ep: Option<(String, f32)>,
}

/// The animations of the browse screens: the page, each home row, the episode list.
#[derive(Clone, Debug, Default)]
pub struct Scrolls {
    page_key: String,
    pub page: ScrollAnim,
    pub rows: Vec<ScrollAnim>,
    ep_key: Option<String>,
    pub ep: ScrollAnim,
}

impl Scrolls {
    /// Bring the animations to the targets `t`. `smooth`: the targets changed by user input
    /// (an animation of `dur`); else they jump. Another page, another row count or another
    /// details page always jumps.
    pub fn sync(&mut self, t: &Targets, smooth: Option<Duration>, now: Instant) {
        let go = |a: &mut ScrollAnim, to: f32, smooth: Option<Duration>| match smooth {
            Some(d) => a.scroll_to(to, d, now),
            None => {
                a.follow(to);
            }
        };
        let same_page = self.page_key == t.page_key;
        if !same_page {
            self.page_key.clone_from(&t.page_key);
        }
        let page_smooth = smooth.filter(|_| same_page);
        go(&mut self.page, t.page, page_smooth);
        if self.rows.len() != t.rows.len() || !same_page {
            self.rows = t.rows.iter().map(|&c| ScrollAnim::at(c)).collect();
        } else {
            for (a, &c) in self.rows.iter_mut().zip(&t.rows) {
                go(a, c, page_smooth);
            }
        }
        match &t.ep {
            Some((k, e)) if self.ep_key.as_ref() == Some(k) => go(&mut self.ep, *e, smooth),
            Some((k, e)) => {
                self.ep_key = Some(k.clone());
                self.ep.jump(*e);
            }
            None => {
                self.ep_key = None;
                self.ep.jump(0.0);
            }
        }
    }

    /// End the finished animations (`ScrollAnim::settle`). Returns whether one still runs.
    pub fn settle(&mut self, now: Instant) -> bool {
        let mut any = self.page.settle(now) | self.ep.settle(now);
        for a in &mut self.rows {
            any |= a.settle(now);
        }
        any
    }
}

/// `[ui] scroll <what> pos=<px> target=<px> ms=<ms>` of `f`, positions times `unit` points.
pub fn log_line(what: &str, f: Frame, unit: f32) -> String {
    format!("[ui] scroll {what} pos={:.2} target={:.2} ms={:.2}", f.pos * unit, f.target * unit, f.ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: Duration = Duration::from_millis(200);

    fn ms(t0: Instant, n: u64) -> Instant {
        t0 + Duration::from_millis(n)
    }

    /// The ease-out curve (`snap`, fling) rises only, starts at 0, ends at 1 and stays at 1 or
    /// below.
    #[test]
    fn curve_monotonic_no_overshoot() {
        let mut last = ease_out(0.0);
        assert_eq!(last, 0.0);
        for i in 1..=1000 {
            let y = ease_out(i as f32 / 1000.0);
            assert!(y >= last && y <= 1.0, "{i}: {y}");
            last = y;
        }
        assert_eq!(ease_out(1.0), 1.0);
        assert_eq!(ease_out(2.0), 1.0);
        assert_eq!(ease_out(-1.0), 0.0);
        // Fast first: more than half the way in the first quarter of the time.
        assert!(ease_out(0.25) > 0.5);
    }

    /// The `[ui] scroll page` lines of wheel steps of 40 px (`steps` at `gap` ms) drawn at 60
    /// frames per second: (ms, pos, target) of each frame while it runs, the last one at the
    /// target, as the browse window logs them (0.01 px, 0.01 ms).
    fn wheel_lines(steps: u64, gap: u64, frame_us: u64) -> (Vec<(f64, f64, f64)>, f64) {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(0.0);
        let (mut lines, mut k, mut target) = (Vec::new(), 0, 0.0);
        for n in 0..400u64 {
            let now = t0 + Duration::from_micros(n * frame_us);
            while k < steps && t0 + Duration::from_millis(k * gap) <= now {
                target += 40.0;
                a.scroll_to(target, D, now);
                k += 1;
            }
            if let Some(f) = a.frame(now) {
                let r = |x: f64| (x * 100.0).round() / 100.0;
                lines.push((r(f.ms), r(f.pos as f64), f.target as f64));
            }
            if k == steps && !a.settle(now) {
                break;
            }
        }
        (lines, ((steps - 1) * gap) as f64)
    }

    /// The largest |acceleration| (px/s²) from the lines, as REQ-UX-068 (8) counts it: speeds of
    /// neighbouring lines, accelerations of neighbouring speeds.
    fn max_accel(lines: &[(f64, f64, f64)]) -> f64 {
        let v: Vec<(f64, f64)> = lines.windows(2).map(|w| ((w[1].1 - w[0].1) / (w[1].0 - w[0].0) * 1000.0, (w[0].0 + w[1].0) / 2.0)).collect();
        v.windows(2).map(|w| ((w[1].0 - w[0].0) / (w[1].1 - w[0].1) * 1000.0).abs()).fold(0.0, f64::max)
    }

    /// REQ-UX-068 (1) and (8): one wheel step, 5 steps 33 ms apart, 5 steps 100 ms apart. Each:
    /// the acceleration at most 9000 px/s² (`docs/design/UX-SMOOTH-SCROLL.md` section 2), at the
    /// target within 300 ms of the last step, `pos` one way only, never past the target. One
    /// step: at the target in 150 to 250 ms, 8 lines or more. Also at 50 and 144 frames per
    /// second, and 4 and 10 steps. The test limit is 7500, below 9000 for the timing of real
    /// frames.
    #[test]
    fn wheel_accel_limit_and_stop() {
        for frame_us in [16_667, 20_000, 6_944] {
            for (steps, gap) in [(1, 0), (5, 33), (5, 100), (10, 33), (4, 33)] {
                let (lines, last) = wheel_lines(steps, gap, frame_us);
                let what = format!("{steps} x {gap} ms at {frame_us} us");
                let acc = max_accel(&lines);
                assert!(acc <= 7500.0, "{what}: {acc:.0} px/s²");
                let &(ms, pos, target) = lines.last().unwrap();
                assert_eq!((pos, target), (40.0 * steps as f64, 40.0 * steps as f64), "{what}");
                assert!(ms - last <= 300.0, "{what}: stopped {:.1} ms after the last step", ms - last);
                assert!(lines.windows(2).all(|w| w[1].1 >= w[0].1 && w[1].1 <= w[1].2), "{what}: {lines:?}");
                if steps == 1 {
                    assert!((150.0..=250.0).contains(&ms), "{what}: {ms}");
                    assert!(lines.len() >= 8 || frame_us > 16_667, "{what}: {}", lines.len());
                }
            }
        }
    }

    /// REQ-PLAY-079 (4): the page keys, also pressed while the page moves (down twice, then up;
    /// `End`, then `Home`): at the target at the end, at most 20000 px/s², one way only when the
    /// keys go one way.
    #[test]
    fn page_keys_accel_limit() {
        for keys in [vec![(0u64, 640.0f32)], vec![(0, 40.0)], vec![(0, 9000.0)], vec![(0, 640.0), (100, 1280.0)], vec![(0, 640.0), (50, 0.0)], vec![(0, 640.0), (50, 1280.0), (200, 640.0)], vec![(0, 9000.0), (700, 0.0)]] {
            let t0 = Instant::now();
            let (mut a, mut lines) = (ScrollAnim::at(0.0), Vec::new());
            for n in 0..400u64 {
                let now = t0 + Duration::from_micros(n * 16_667);
                for (at, to) in &keys {
                    if (n * 16_667).checked_sub(at * 1000).is_some_and(|d| d < 16_667) {
                        let p = a.pos(now);
                        a.page_to(*to, now);
                        assert_eq!(a.pos(now), p, "{keys:?}: no jump");
                    }
                }
                lines.push((n as f64 * 16.667, a.pos(now) as f64, a.target() as f64));
                a.settle(now);
            }
            let acc = max_accel(&lines);
            assert!(acc <= 20000.0, "{keys:?}: {acc:.0} px/s²");
            assert_eq!(a.pos(t0 + Duration::from_secs(9)), keys.last().unwrap().1, "{keys:?}");
            assert!(!a.running());
            if keys.windows(2).all(|k| k[1].1 >= k[0].1) {
                assert!(lines.windows(2).all(|w| w[1].1 >= w[0].1), "{keys:?}");
            }
        }
    }

    /// The speed has no jumps: a new step changes the acceleration only, and only by little
    /// (no restart from the beginning of a curve). At the start and the end the speed is 0.
    #[test]
    fn speed_and_acceleration_continuous() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(0.0);
        a.scroll_to(40.0, D, t0);
        let near = |a: &ScrollAnim, t: Instant| {
            let (p0, v0, _) = a.motion(t);
            let (p1, v1, _) = a.motion(t + Duration::from_micros(100));
            (p0, v0, (v1 - v0) / 1e-4, p1)
        };
        let (_, v, acc, _) = near(&a, t0);
        assert!(v == 0.0 && acc.abs() < 100.0, "starts at rest: {v} {acc}");
        let (_, before, acc_before, _) = near(&a, ms(t0, 33));
        a.scroll_to(80.0, D, ms(t0, 33));
        let (_, after, acc_after, _) = near(&a, ms(t0, 33));
        assert!((after - before).abs() < 1e-3, "no speed jump: {before} {after}");
        assert!((acc_after - acc_before).abs() < 200.0, "{acc_before} {acc_after}");
        let end = a.smooth.unwrap().end;
        let (_, v, _, _) = near(&a, ms(t0, 33) + end - Duration::from_millis(1));
        assert!(v.abs() < 30.0, "slow at the end: {v} px/s");
    }

    /// A row page (the row arrows, `PAGE`) and other units: the same shape, its time scales
    /// with `dur`, not with the size of the step.
    #[test]
    fn duration_scales() {
        let t0 = Instant::now();
        for (to, dur, lo, hi) in [(5.0, Duration::from_millis(400), 300, 500), (0.17, D, 150, 250), (400.0, D, 150, 250)] {
            let mut a = ScrollAnim::at(0.0);
            a.scroll_to(to, dur, t0);
            let end = a.smooth.unwrap().end.as_millis();
            assert!((lo..=hi).contains(&end), "{to} in {dur:?}: {end} ms");
            assert_eq!(a.pos(t0 + a.smooth.unwrap().end), to);
            assert!(a.settle(t0 + a.smooth.unwrap().end - Duration::from_millis(1)));
            assert!(!a.settle(t0 + a.smooth.unwrap().end));
        }
    }

    /// From 0 to 100: every frame moves the same way, never past the target, at the target
    /// at its end, then it ends. The other way too.
    #[test]
    fn duration_and_direction() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(0.0);
        a.scroll_to(100.0, D, t0);
        assert!(a.running());
        let end = a.smooth.unwrap().end;
        let mut last = 0.0;
        for n in (0..=300).step_by(5) {
            let p = a.pos(ms(t0, n));
            assert!(p >= last && p <= 100.0, "{n}: {p}");
            last = p;
        }
        assert!(a.pos(t0 + end - Duration::from_millis(1)) < 100.0);
        assert_eq!(a.pos(t0 + end), 100.0);
        assert!(a.settle(t0 + end - Duration::from_millis(1)));
        let f = a.frame(t0 + end).unwrap();
        assert_eq!((f.pos, f.target), (100.0, 100.0));
        assert!(!a.settle(t0 + end));
        assert_eq!(a.frame(t0 + end), None);
        assert_eq!(a.pos(ms(t0, 1000)), 100.0);
        // Up (the negative way), 400 ms.
        let t1 = ms(t0, 1000);
        a.scroll_to(-60.0, Duration::from_millis(400), t1);
        let mut last = 100.0;
        for n in (0..=600).step_by(10) {
            let p = a.pos(ms(t1, n));
            assert!(p <= last && p >= -60.0, "{n}: {p}");
            last = p;
        }
        assert_eq!(a.pos(ms(t1, 600)), -60.0);
    }

    /// A new target while it runs: from the current position, the targets add up (3 wheel
    /// steps), never back.
    #[test]
    fn new_target_from_current_position() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(0.0);
        let mut target = 0.0;
        let mut last = 0.0;
        for k in 0..3u64 {
            let now = ms(t0, k * 30);
            let p = a.pos(now);
            assert!(p >= last);
            target += 40.0;
            a.scroll_to(target, D, now);
            assert_eq!(a.pos(now), p, "no jump at the new target");
            last = p;
        }
        assert_eq!(a.target(), 120.0);
        for n in 60..=400 {
            let p = a.pos(ms(t0, n));
            assert!(p >= last && p <= 120.0, "{n}: {p}");
            last = p;
        }
        assert_eq!(a.pos(ms(t0, 400)), 120.0);
    }

    /// The other way while it runs: up from where it is (REQ-UX-068 (5)), not first on to the
    /// old target; it starts from rest and stops at the new target.
    #[test]
    fn reverse_from_current_position() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(0.0);
        a.scroll_to(40.0, D, t0);
        let p = a.pos(ms(t0, 50));
        assert!(p > 0.0 && p < 40.0);
        a.scroll_to(0.0, D, ms(t0, 50));
        assert_eq!(a.pos(ms(t0, 50)), p);
        let mut last = p;
        for n in 51..=400 {
            let q = a.pos(ms(t0, n));
            assert!(q <= last && q >= 0.0, "{n}: {q}");
            last = q;
        }
        assert!(a.pos(ms(t0, 60)) < p);
        assert_eq!(a.pos(ms(t0, 400)), 0.0);
    }

    /// Review of #394: 3 steps down (0, 30, 60 ms), then 1 step up at 80 to 160 ms (target 80).
    /// Where the new target is still ahead, the position goes on to it and never past it; where
    /// it is behind, the position goes back to it. One way only from the new target on, at the
    /// target at the end.
    #[test]
    fn step_back_while_target_ahead() {
        // 80, 100, 120, 140, 160 ms (the review), and every 5 ms from 65 to 300.
        for at in [80u64, 100, 120, 140, 160].into_iter().chain((65..=300).step_by(5)) {
            let t0 = Instant::now();
            let mut a = ScrollAnim::at(0.0);
            for k in 0..3u64 {
                a.scroll_to(40.0 * (k + 1) as f32, D, ms(t0, 30 * k));
            }
            let p = a.pos(ms(t0, at));
            a.scroll_to(80.0, D, ms(t0, at));
            assert_eq!(a.pos(ms(t0, at)), p, "{at}: no jump");
            let ahead = p <= 80.0;
            let mut last = p;
            for n in at..=at + 600 {
                let q = a.pos(ms(t0, n));
                if ahead {
                    assert!(q >= last && q <= 80.0, "{at}: {n} ms: {q} (from {p})");
                } else {
                    assert!(q <= last && q >= 80.0, "{at}: {n} ms: {q} (from {p})");
                }
                last = q;
            }
            assert_eq!(a.pos(ms(t0, at + 600)), 80.0, "{at}");
            assert!(!a.settle(ms(t0, at + 600)), "{at}");
        }
    }

    /// Review 2 of #394: the guide past the new target (`past`) while the position is right at
    /// it. No plan from a zero step (NaN): at the target at once, no panic, nothing runs.
    #[test]
    fn past_at_target_no_nan() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(0.0);
        a.scroll_to(120.0, D, t0);
        // The guide at 81 moving on, the position at 80 moving on; the new target is 80.
        a.retarget(80.0, D, ms(t0, 100), (80.0, 50.0, Some([81.0, 100.0, 80.0, 50.0])));
        assert_eq!(a.pos(ms(t0, 100)), 80.0);
        assert_eq!(a.target(), 80.0);
        assert!(!a.settle(ms(t0, 100)));
        assert!(!a.running());
        // A zero step on another curve (a snap passing the target): at the target at once too.
        let mut b = ScrollAnim::at(0.0);
        b.retarget(5.0, D, t0, (5.0, 30.0, None));
        assert_eq!((b.pos(t0), b.running()), (5.0, false));
        // The guide never gets a zero acceleration.
        for (x, v, to) in [(0.0, 0.0, 0.0), (1.0, 2.0, 1.0), (1.0, -2.0, 1.0)] {
            assert!(guide(x, v, to, 1.0).iter().all(|(t, a)| t.is_finite() && a.is_finite()), "{x} {v} {to}");
        }
    }

    /// `follow` and `jump`: no animation; the same target leaves a running animation alone.
    #[test]
    fn follow_jumps() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(5.0);
        assert!(!a.follow(5.0));
        a.scroll_to(10.0, D, t0);
        assert!(!a.follow(10.0));
        assert!(a.running());
        a.scroll_to(10.0, D, ms(t0, 100));
        assert_eq!(a.frame(ms(t0, 100)).unwrap().ms, 100.0, "same target: not restarted");
        // A new target while it moves: the log time goes on from the first start.
        a.scroll_to(20.0, D, ms(t0, 150));
        assert_eq!(a.frame(ms(t0, 150)).unwrap().ms, 150.0);
        assert!(a.pos(ms(t0, 300)) < 20.0);
        assert!(!a.settle(ms(t0, 500)));
        a.scroll_to(30.0, D, ms(t0, 600));
        assert_eq!(a.frame(ms(t0, 600)).unwrap().ms, 0.0, "after a stop: from 0");
        assert!(a.follow(3.0));
        assert!(!a.running());
        assert_eq!(a.pos(t0), 3.0);
        // A zero duration is a jump.
        a.scroll_to(9.0, Duration::ZERO, t0);
        assert!(!a.running());
        assert_eq!(a.pos(t0), 9.0);
    }

    /// `scroll_to` during a `snap` (ease-out) goes on at the snap's speed, from where it is.
    #[test]
    fn scroll_to_after_snap() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(2.0);
        a.hold(2.4, 2.0);
        a.snap(D, t0);
        let (p, v, _) = a.motion(ms(t0, 50));
        a.scroll_to(1.0, D, ms(t0, 50));
        let (q, w, _) = a.motion(ms(t0, 50));
        assert!((p - q).abs() < 1e-5 && (v - w).abs() < 1e-3, "{p} {q} {v} {w}");
        assert!(a.running() && !a.flinging());
        assert_eq!(a.pos(ms(t0, 600)), 1.0);
    }

    /// `Scrolls::sync`: smooth for the same page and rows; another page, row count or details
    /// page jumps; without `smooth` everything jumps.
    #[test]
    fn sync_smooth_or_jump() {
        let t0 = Instant::now();
        let t = |key: &str, page: f32, rows: &[f32], ep: Option<(&str, f32)>| Targets { page_key: key.into(), page, rows: rows.to_vec(), ep: ep.map(|(k, e)| (k.to_string(), e)) };
        let mut s = Scrolls::default();
        s.sync(&t("home", 0.0, &[0.0, 0.0], None), None, t0);
        s.sync(&t("home", 40.0, &[0.0, 3.0], Some(("a:1", 0.0))), Some(D), t0);
        assert!(s.page.running() && s.rows[1].running() && !s.rows[0].running());
        assert_eq!((s.page.pos(t0), s.rows[1].pos(t0)), (0.0, 0.0));
        // The details page opened: its list starts where it is, no animation.
        assert!(!s.ep.running());
        s.sync(&t("home", 40.0, &[0.0, 3.0], Some(("a:1", 2.0))), Some(D), t0);
        assert!(s.ep.running());
        // Another season: a jump.
        s.sync(&t("home", 40.0, &[0.0, 3.0], Some(("a:2", 0.0))), Some(D), t0);
        assert_eq!((s.ep.running(), s.ep.pos(t0)), (false, 0.0));
        // Not by the input: a jump.
        s.sync(&t("home", 80.0, &[0.0, 3.0], None), None, t0);
        assert_eq!((s.page.running(), s.page.pos(t0)), (false, 80.0));
        // Another row count: every row jumps.
        s.sync(&t("home", 80.0, &[1.0, 3.0, 2.0], None), Some(D), t0);
        assert!(s.rows.iter().all(|a| !a.running()));
        assert_eq!(s.rows[2].pos(t0), 2.0);
        // Another page (top bar tab): a jump also with `smooth`.
        s.sync(&t("shows", 0.0, &[0.0, 0.0, 0.0], None), Some(D), t0);
        assert!(!s.page.running() && s.rows.iter().all(|a| !a.running()));
        assert_eq!(s.page.pos(t0), 0.0);
        // `settle` ends finished animations only.
        s.sync(&t("shows", 40.0, &[0.0, 0.0, 0.0], None), Some(D), t0);
        assert!(s.settle(t0 + Duration::from_millis(100)));
        assert!(!s.settle(t0 + Duration::from_millis(400)));
    }

    // ---- UX-FLICK-SCROLL ----

    use crate::theme::flick::{DRAG_START, FLING, MIN_SPEED, SPEED_WINDOW};

    /// A fling at 3000 px/s from 0: it starts at that speed, moves one way only, never past its
    /// end, stops within 2 s (at `FLING`), then ends (no more frames).
    #[test]
    fn fling_monotonic_stops_in_time() {
        assert!(FLING <= Duration::from_secs(2));
        let t0 = Instant::now();
        let v = 3000.0;
        let end = fling_end(0.0, v, FLING);
        assert_eq!(end, 1500.0);
        let fd = fling_time(0.0, end, v, FLING);
        assert_eq!(fd, FLING);
        let mut a = ScrollAnim::at(0.0);
        a.fling(end, fd, t0);
        assert!(a.flinging() && a.running());
        // The start speed is the release speed (within 2 %).
        let v0 = a.pos(ms(t0, 2)) / 0.002;
        assert!((v0 - v).abs() < v * 0.02, "{v0}");
        let mut last = 0.0;
        for n in (0..=2000).step_by(5) {
            let p = a.pos(ms(t0, n));
            assert!(p >= last && p <= end, "{n}: {p}");
            last = p;
        }
        assert_eq!(a.pos(ms(t0, 1500)), end);
        assert!(a.settle(ms(t0, 1499)));
        assert!(!a.settle(ms(t0, 1500)));
        assert!(!a.flinging());
        assert_eq!(a.frame(ms(t0, 1600)), None);
        // The other way (up), same rules.
        let end = fling_end(500.0, -900.0, FLING);
        let mut a = ScrollAnim::at(500.0);
        a.fling(end, fling_time(500.0, end, -900.0, FLING), t0);
        let mut last = 500.0;
        for n in (0..=2000).step_by(5) {
            let p = a.pos(ms(t0, n));
            assert!(p <= last && p >= end, "{n}: {p}");
            last = p;
        }
    }

    /// The model cut the fling at an end of the page: the same start speed, a shorter time, it
    /// stops at the end and never goes past it.
    #[test]
    fn fling_stops_at_end() {
        let t0 = Instant::now();
        let (p, v) = (100.0, 3000.0);
        let kept = 400.0; // the page end, before fling_end (1600)
        let fd = fling_time(p, kept, v, FLING);
        assert_eq!(fd, Duration::from_millis(300));
        let mut a = ScrollAnim::at(p);
        a.fling(kept, fd, t0);
        let v0 = (a.pos(ms(t0, 2)) - p) / 0.002;
        assert!((v0 - v).abs() < v * 0.02, "{v0}");
        for n in 0..=2000 {
            assert!(a.pos(ms(t0, n)) <= kept);
        }
        assert_eq!(a.pos(ms(t0, 300)), kept);
        assert!(!a.settle(ms(t0, 300)));
        // Already at the end: no fling, no time.
        assert_eq!(fling_time(kept, kept, v, FLING), Duration::ZERO);
        let mut b = ScrollAnim::at(kept);
        b.fling(kept, Duration::ZERO, t0);
        assert!(!b.running());
        assert_eq!(fling_time(0.0, 10.0, 0.0, FLING), Duration::ZERO);
    }

    /// Lead decision 135: a row's fling goes straight to its card (the nearest to its natural
    /// end 3.3) in one move: one way only, never past the card, at the card when it stops; the
    /// target is that card all the time. It starts at the release speed.
    #[test]
    fn row_fling_one_move() {
        let t0 = Instant::now();
        let (p, v) = (1.0, 4.6); // columns, columns/s: natural end 1 + 4.6 x 1.5 / 3 = 3.3
        assert!((fling_end(p, v, FLING) - 3.3).abs() < 1e-6);
        let fd = fling_time(p, 3.0, v, FLING + D);
        assert_eq!(fd, Duration::from_micros(1_304_348), "3 x 2 / 4.6 s: shorter than FLING");
        let mut a = ScrollAnim::at(p);
        a.fling(3.0, fd, t0);
        assert_eq!(a.target(), 3.0);
        assert!(!a.follow(3.0), "the model's target: no jump");
        let v0 = (a.pos(ms(t0, 2)) - p) / 0.002;
        assert!((v0 - v).abs() < v * 0.02, "{v0}");
        let mut last = p;
        for n in 0..=2000 {
            let x = a.pos(ms(t0, n));
            assert!(x >= last && x <= 3.0, "{n}: {x}");
            last = x;
        }
        assert!(a.flinging());
        assert!(a.settle(ms(t0, 1304)));
        assert!(!a.settle(ms(t0, 1305)));
        assert_eq!(a.pos(ms(t0, 1305)), 3.0);
        // A card after the natural end: the time is at most FLING + STEP (in 2 s).
        assert_eq!(fling_time(p, 4.0, 1.0, FLING + D), FLING + D);
        // A card behind: no fling (the caller aligns in `STEP`).
        assert_eq!(fling_time(p, 0.9, v, FLING + D), Duration::ZERO);
        // The log time counts from the release.
        a.fling(5.0, fd, t0);
        assert_eq!(a.frame(ms(t0, 50)).unwrap().ms, 50.0);
    }

    /// A drag holds the row between two cards (the target stays the model's card); the release
    /// aligns from there.
    #[test]
    fn hold_then_snap() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(2.0);
        a.hold(2.4, 2.0);
        assert_eq!((a.pos(t0), a.target(), a.running()), (2.4, 2.0, false));
        a.scroll_to(2.0, D, t0);
        assert_eq!(a.pos(t0), 2.4, "same target: still held");
        assert!(!a.settle(t0));
        assert_eq!(a.pos(t0), 2.4, "settle keeps a hold");
        a.snap(D, t0);
        assert!(a.running());
        assert_eq!(a.pos(t0), 2.4);
        assert_eq!(a.pos(ms(t0, 200)), 2.0);
        assert!(!a.settle(ms(t0, 200)));
        // Stopped where it is: a jump there.
        a.fling(9.0, FLING, t0);
        let p = a.pos(ms(t0, 100));
        a.jump(p);
        assert_eq!((a.pos(ms(t0, 500)), a.running()), (p, false));
    }

    fn v(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }

    /// The 6 px threshold: 4 px is still a press (a click), 10 px is a drag. The larger move
    /// gives the direction: up and down the page (or the episode list), sideways the row under
    /// the press; sideways off the rows nothing (REQ-UX-069 (4), (7)).
    #[test]
    fn gesture_threshold_and_direction() {
        let t0 = Instant::now();
        let on_row = Under { page: true, row: Some(2), ep: false };
        let mut g = Gesture::press(v(100.0, 300.0), on_row, t0);
        assert_eq!(g.to(v(100.0, 296.0), ms(t0, 10)), None);
        assert_eq!(g.to(v(100.0 + DRAG_START, 300.0), ms(t0, 20)), None, "exactly 6 px: not yet");
        assert_eq!(g.on, None);
        assert_eq!(g.to(v(100.0, 290.0), ms(t0, 30)), Some(Some(Scroller::Page)));
        assert_eq!(g.offset(), 10.0, "up 10: the page 10 down");
        assert_eq!(g.to(v(140.0, 250.0), ms(t0, 40)), None, "decided once");
        assert_eq!(g.offset(), 50.0);
        // Diagonal, 100 sideways and 20 down, on a row: the row only.
        let mut g = Gesture::press(v(500.0, 300.0), on_row, t0);
        assert_eq!(g.to(v(400.0, 320.0), ms(t0, 10)), Some(Some(Scroller::Row(2))));
        assert_eq!(g.offset(), 100.0, "left 100: the row on to later cards");
        // Sideways off the rows: a drag of nothing.
        let mut g = Gesture::press(v(500.0, 100.0), Under { page: true, ..Under::default() }, t0);
        assert_eq!(g.to(v(450.0, 100.0), ms(t0, 10)), Some(None));
        // The episode list: up and down only.
        let ep = Under { ep: true, ..Under::default() };
        let mut g = Gesture::press(v(500.0, 400.0), ep, t0);
        assert_eq!(g.to(v(500.0, 380.0), ms(t0, 10)), Some(Some(Scroller::Ep)));
        let mut g = Gesture::press(v(500.0, 400.0), ep, t0);
        assert_eq!(g.to(v(480.0, 400.0), ms(t0, 10)), Some(None));
        // A touchpad scrolls from its first move.
        let mut g = Gesture::pan(Under { page: true, ..Under::default() }, t0);
        assert_eq!(g.to(v(0.0, -1.0), ms(t0, 10)), Some(Some(Scroller::Page)));
        assert_eq!(g.offset(), 1.0, "egui's minus: the page down");
    }

    /// The release speed is the average over the 100 ms before the release (REQ-UX-069 (1),
    /// (2)): 300 px in 300 ms, then 200 ms still: 0, below `MIN_SPEED`. 300 px in 100 ms: fast.
    #[test]
    fn release_speed() {
        let t0 = Instant::now();
        let u = Under { page: true, ..Under::default() };
        let mut g = Gesture::press(v(500.0, 600.0), u, t0);
        for k in 1..=30u64 {
            g.to(v(500.0, 600.0 - 10.0 * k as f32), ms(t0, 10 * k));
        }
        assert_eq!(g.offset(), 300.0);
        assert_eq!(g.speed(ms(t0, 500), SPEED_WINDOW), 0.0);
        assert!((g.speed(ms(t0, 300), SPEED_WINDOW) - 1000.0).abs() < 1.0);
        let mut g = Gesture::press(v(500.0, 600.0), u, t0);
        for k in 1..=10u64 {
            g.to(v(500.0, 600.0 - 30.0 * k as f32), ms(t0, 10 * k));
        }
        let s = g.speed(ms(t0, 100), SPEED_WINDOW);
        assert!((s - 3000.0).abs() < 1.0, "{s}");
        // Younger than the window: since the press.
        let s = g.speed(ms(t0, 60), SPEED_WINDOW);
        assert!((s - 5000.0).abs() < 1.0, "{s}");
        assert!(MIN_SPEED > 0.0 && g.speed(t0, SPEED_WINDOW) == 0.0);
    }

    /// What is under a press: the home page area and its rows, or the episode list.
    #[test]
    fn under_pointer() {
        let area = Rect::from_min_max(Pos2::new(0.0, 80.0), Pos2::new(1280.0, 720.0));
        let f = Flick { area: Some(area), rows: vec![(3, Rect::from_min_max(Pos2::new(0.0, 300.0), Pos2::new(1280.0, 435.0)))], ep: Some(Rect::from_min_max(Pos2::new(100.0, 400.0), Pos2::new(900.0, 700.0))), ..Flick::default() };
        assert_eq!(f.under(Pos2::new(10.0, 350.0), true, false), Under { page: true, row: Some(3), ep: false });
        assert_eq!(f.under(Pos2::new(10.0, 200.0), true, false), Under { page: true, row: None, ep: false });
        assert!(!f.under(Pos2::new(10.0, 40.0), true, false).any(), "the top bar");
        assert!(!f.under(Pos2::new(10.0, 350.0), false, false).any(), "the search page");
        assert_eq!(f.under(Pos2::new(200.0, 500.0), true, true), Under { ep: true, ..Under::default() });
        assert!(!f.under(Pos2::new(10.0, 350.0), true, true).any(), "details: off the list");
    }

    // ---- DEF-WHEEL-INERTIA: the wheel inertia (REQ-UX-069 (12), lead decision 130) ----

    /// One wheel notch as the browse window does it (`App::wheel_inertia`): `d` points forward,
    /// from where a notch the other way stops, else from the target; the target kept in
    /// `0..=end`. Returns the top speed of the plan.
    fn notch(a: &mut ScrollAnim, d: f32, end: f32, now: Instant) -> f32 {
        let (base, from) = a.wheel_from(d, 1.0, now);
        let to = (from + d).clamp(0.0, end);
        a.wheel_to(to, base, 1.0, now)
    }

    /// The `[ui] scroll page` lines (ms, pos, target) at `frame_us` of notches `(ms, points)`
    /// from `a` at `t0`, with the log's precision, until it stops (at most 6 s). `end`: the
    /// end of the page.
    fn inertia_lines(mut a: ScrollAnim, notches: &[(u64, f32)], end: f32, frame_us: u64, t0: Instant) -> Vec<(f64, f64, f64)> {
        let (mut lines, mut k) = (Vec::new(), 0);
        for n in 0..(6_000_000 / frame_us) {
            let now = t0 + Duration::from_micros(n * frame_us);
            while k < notches.len() && t0 + Duration::from_millis(notches[k].0) <= now {
                notch(&mut a, notches[k].1, end, now);
                k += 1;
            }
            if let Some(f) = a.frame(now) {
                let r = |x: f64| (x * 100.0).round() / 100.0;
                lines.push((r(f.ms), r(f.pos as f64), f.target as f64));
            }
            if k == notches.len() && !a.settle(now) {
                break;
            }
        }
        lines
    }

    /// The largest acceleration (px/s²) of the same run, from the model's own speed at every
    /// frame: no rounding of the log. The change of speed from frame to frame over the time.
    fn exact_accel(mut a: ScrollAnim, notches: &[(u64, f32)], end: f32, frame_us: u64, t0: Instant) -> f64 {
        let (mut k, mut prev, mut top) = (0, None::<f64>, 0.0f64);
        for n in 0..(6_000_000 / frame_us) {
            let now = t0 + Duration::from_micros(n * frame_us);
            while k < notches.len() && t0 + Duration::from_millis(notches[k].0) <= now {
                notch(&mut a, notches[k].1, end, now);
                k += 1;
            }
            let v = a.motion(now).1 as f64;
            if let Some(p) = prev {
                top = top.max((v - p).abs() / (frame_us as f64 / 1e6));
            }
            prev = Some(v);
            if k == notches.len() && !a.settle(now) {
                break;
            }
        }
        top
    }

    /// The speeds (px/s) of neighbouring lines, as REQ-UX-068 (8) counts them.
    fn speeds(lines: &[(f64, f64, f64)]) -> Vec<f64> {
        lines.windows(2).map(|w| (w[1].1 - w[0].1) / (w[1].0 - w[0].0) * 1000.0).collect()
    }

    /// The speeds only fall from the largest one on (0.7 px/s: the log's rounding at 60 frames
    /// per second, more at more frames). Returns the time of the largest.
    fn falls_after_top(lines: &[(f64, f64, f64)], what: &str) -> f64 {
        let v = speeds(lines);
        let i = (0..v.len()).fold(0, |b, i| if v[i] > v[b] { i } else { b });
        for k in i + 1..v.len() {
            let slack = 25.0 / (lines[k + 1].0 - lines[k].0);
            assert!(v[k] <= v[k - 1] + slack && v[k] >= 0.0, "{what}: at {:.0} ms {:.1} -> {:.1} px/s", lines[k].0, v[k - 1], v[k]);
        }
        lines[i + 1].0
    }

    /// REQ-UX-099 (1), (3): one notch from rest is one notch and stops within 400 ms. Many
    /// notches: at least the notches, within 1.5 s of the last. The last notch speeds it up for
    /// a moment, then the speed only falls. `pos` one way only, never past the target, the
    /// acceleration at most 20000 px/s². At 60, 50 and 144 frames per second.
    #[test]
    fn wheel_inertia_notches() {
        for frame_us in [16_667, 20_000, 6_944] {
            for (n, gap) in [(1, 0), (2, 33), (5, 33), (5, 100), (5, 250), (10, 33), (30, 33), (30, 17)] {
                let notches: Vec<(u64, f32)> = (0..n).map(|k| (k * gap, WHEEL_NOTCH)).collect();
                let lines = inertia_lines(ScrollAnim::at(0.0), &notches, 1e6, frame_us, Instant::now());
                let what = format!("{n} x {gap} ms at {frame_us} us");
                let total = WHEEL_NOTCH as f64 * n as f64;
                let &(ms, pos, target) = lines.last().unwrap();
                assert!((pos - target).abs() <= 0.01, "{what}: {pos} {target}");
                assert!(if n == 1 { pos == total } else { pos >= total }, "{what}: {pos}");
                assert!(lines.windows(2).all(|w| w[1].1 >= w[0].1 && w[1].1 <= w[1].2 + 0.01), "{what}");
                let exact = exact_accel(ScrollAnim::at(0.0), &notches, 1e6, frame_us, Instant::now());
                assert!(exact <= 20_000.0, "{what}: {exact:.0} px/s²");
                let top = speeds(&lines).into_iter().fold(0.0, f64::max);
                assert!(top <= WHEEL_TOP, "{what}: {top:.0} px/s");
                let last = ((n - 1) * gap) as f64;
                // The part after the last notch only.
                let i = lines.iter().position(|l| l.0 >= last).unwrap();
                let up = falls_after_top(&lines[i..], &what) - last;
                eprintln!("{what}: total {pos} px, stops {:.0} ms after the last, slows down from {up:.0} ms after it, top {top:.0} px/s, acc {exact:.0} px/s²", ms - last);
                assert!(up <= 120.0, "{what}: speeds up for {up:.0} ms");
                let limit = if n == 1 { 400.0 } else { 1500.0 };
                assert!(ms - last <= limit, "{what}: stops {:.1} ms after the last", ms - last);
            }
        }
    }

    /// REQ-UX-099 (1): the details page (136 px lines): one notch is one line within 400 ms,
    /// many notches stop on a whole line, at least as many.
    #[test]
    fn wheel_inertia_whole_lines() {
        for n in [1u64, 5] {
            let t0 = Instant::now();
            let mut a = ScrollAnim::at(0.0);
            for k in 0..n {
                let now = ms(t0, 33 * k);
                let (base, from) = a.wheel_from(1.0, 136.0, now);
                a.wheel_to(from + 1.0, base, 136.0, now);
            }
            let to = a.target();
            assert!(to.fract() == 0.0 && to >= n as f32 && (n > 1 || to == 1.0), "{n}: {to}");
            let limit = if n == 1 { 400 } else { 1500 };
            assert_eq!(a.pos(ms(t0, 33 * (n - 1) + limit)), to, "{n}");
        }
    }

    /// REQ-UX-099 (2), (3), (4) (a): a fling at every speed, free or toward an end of the page
    /// at every distance: it starts at the release speed, the speed only falls, it stops within
    /// 2 s, never past the end, at speed 0. The slow-down is at most 20000 px/s² where the
    /// distance allows it. Closer than `v² / 40000` nothing stops in time at that limit (lead,
    /// #904): then the least slow-down that stops at the end, still never past it.
    #[test]
    fn fling_slows_down_to_the_end() {
        let t0 = Instant::now();
        for v in [200.0f32, 1000.0, 3000.0, 5000.0, 8000.0] {
            let free = fling_end(0.0, v, FLING);
            for part in [0.02, 0.1, 0.2, 0.3, 0.4, 0.45, 0.5, 0.6, 0.8, 1.0] {
                let end = free * part;
                let mut a = ScrollAnim::at(0.0);
                a.fling(end, fling_time(0.0, end, v, FLING), t0);
                let what = format!("{v} px/s, {end:.0} px");
                assert!((a.motion(t0).1 - v).abs() <= v * 0.001, "{what}");
                assert!(a.dur <= Duration::from_secs(2));
                let need = v * v / (2.0 * end);
                let (mut p0, mut v0) = (0.0, v);
                for n in 1..=2000 {
                    let (p, w, _) = a.motion(ms(t0, n));
                    assert!(p >= p0 && p <= end && w <= v0 && w >= 0.0, "{what}: {n} ms {p} {w}");
                    assert!((v0 - w) * 1000.0 <= (need * 1.01).max(20_000.0) + 1.0, "{what}: {n} ms {} px/s²", (v0 - w) * 1000.0);
                    (p0, v0) = (p, w);
                }
                assert_eq!((p0, v0), (end, 0.0), "{what}");
            }
        }
    }

    /// REQ-UX-069 (12) (c): 5 notches down, one up while it moves: the speed goes down to 0 and
    /// then up the other way, no jump of `pos`, the acceleration as for one notch. It ends one
    /// notch above where it stopped.
    #[test]
    fn wheel_inertia_other_way() {
        for back in [150, 300, 700] {
            let notches = [(0, 120.0), (33, 120.0), (66, 120.0), (99, 120.0), (132, 120.0), (back, -120.0)];
            let lines = inertia_lines(ScrollAnim::at(1000.0), &notches, 1e6, 16_667, Instant::now());
            let v = speeds(&lines);
            let turn = v.iter().position(|&x| x < 0.0).expect("it goes back");
            let top = v.iter().map(|x| x.abs()).fold(0.0, f64::max);
            assert!(turn > 0 && v[0] > 0.0);
            assert!(v[turn..].iter().all(|&x| x <= 0.0), "{back}: once back, back only");
            assert!(lines.windows(2).all(|w| (w[1].1 - w[0].1).abs() <= top * (w[1].0 - w[0].0) / 1000.0 + 0.02));
            let acc = max_accel(&lines);
            assert!(acc <= 20000.0, "{back}: {acc:.0}");
            let far = lines.iter().map(|l| l.1).fold(0.0, f64::max);
            assert!(far > 1000.0 + 50.0, "{back}: {far}");
            let &(ms, pos, _) = lines.last().unwrap();
            assert!((pos - (far - 120.0)).abs() <= 3.0, "{back}: {pos} {far}");
            eprintln!("back at {back} ms: turns at {:.0} ms, far {far:.1}, ends {pos} at {ms:.0} ms, acc {acc:.0}", lines[turn].0);
        }
    }

    /// REQ-UX-099 (4) (a): fast notches toward the end of the page slow down before it, never
    /// past it, no bounce, at most 20000 px/s². At the top, a notch up does nothing.
    #[test]
    fn wheel_inertia_end_of_page() {
        let notches: Vec<(u64, f32)> = (0..10).map(|k| (k * 33, WHEEL_NOTCH)).collect();
        for end in [30.0, 130.0, 450.0, 1000.0, 1250.0, 1800.0] {
            let lines = inertia_lines(ScrollAnim::at(0.0), &notches, end, 16_667, Instant::now());
            assert!(lines.windows(2).all(|w| w[1].1 >= w[0].1 && w[1].1 <= end as f64), "{end}: no bounce");
            assert_eq!(lines.last().unwrap().1, end as f64);
            let last = speeds(&lines).pop().unwrap();
            assert!(last <= 60.0, "{end}: {last} px/s at the end");
            let acc = exact_accel(ScrollAnim::at(0.0), &notches, end, 16_667, Instant::now());
            assert!(acc <= 20_000.0, "{end}: {acc:.0} px/s²");
        }
        let mut a = ScrollAnim::at(0.0);
        assert_eq!(notch(&mut a, -100.0, 450.0, Instant::now()), 0.0);
        assert!(!a.running());
    }

    /// Lead decision 157 (supplement), REQ-UX-069 (12) (g): a notch during a drag or touchpad
    /// fling ends the fling, `pos` with no jump, never past the target, the acceleration at most
    /// 20000 px/s². The same way: the target is the farther of one notch from the position and
    /// the point where `WHEEL_ACC` stops the fling; it stops within 300 ms. The other way: it
    /// stops first, then goes one notch back, within 400 ms.
    #[test]
    fn wheel_during_fling() {
        let t0 = Instant::now();
        let v = 3000.0;
        let fling = || {
            let mut a = ScrollAnim::at(0.0);
            let end = fling_end(0.0, v, FLING);
            a.fling(end, FLING, t0);
            a
        };
        for at in [100, 400, 1000] {
            let p0 = fling().pos(ms(t0, at)) as f64;
            for d in [120.0, -120.0] {
                let lines = inertia_lines(fling(), &[(at, d)], 1e6, 16_667, t0);
                let s = speeds(&lines);
                let i = lines.iter().position(|l| l.0 >= at as f64).unwrap();
                let top = s.iter().map(|x| x.abs()).fold(0.0, f64::max);
                assert!(lines.windows(2).all(|w| (w[1].1 - w[0].1).abs() <= top * (w[1].0 - w[0].0) / 1000.0 + 0.02), "{at}: no jump");
                assert!(s[i - 1] > 0.0 && s[i] != 0.0, "{at}: not stopped first {:?}", &s[i - 2..i + 3]);
                let &(end_ms, pos, target) = lines.last().unwrap();
                assert!((pos - target).abs() <= 1.0, "{at}: {pos} {target}");
                let after = end_ms - at as f64;
                // The model's own speed at every frame, from the notch: the limit of 20000 px/s².
                let mut a = fling();
                notch(&mut a, d, 1e6, ms(t0, at));
                let mut prev = a.motion(ms(t0, at)).1 as f64;
                let mut acc = 0.0f64;
                for k in 1..1500 {
                    let v = a.motion(ms(t0, at) + Duration::from_micros(k * 16_667)).1 as f64;
                    acc = acc.max((v - prev).abs() / 0.016_667);
                    prev = v;
                }
                eprintln!("fling {v} px/s, notch {d} at {at} ms: from {p0:.1} to {pos:.1} ({:+.1}), stops {after:.0} ms after, speed {:.0} -> {:.0} px/s, acc {acc:.0} px/s²", pos - p0, s[i - 1], s[i]);
                assert!(acc <= 20_000.0, "{at} {d}: {acc:.0} px/s²");
                if d > 0.0 {
                    let stop = p0 + s[i - 1] * s[i - 1] / (2.0 * WHEEL_ACC);
                    assert!(pos >= (p0 + d as f64).max(stop) - 25.0, "{at}: farther of a notch and the brake point: {pos} {p0} {stop}");
                    assert!(lines[i..].windows(2).all(|w| w[1].1 >= w[0].1 && w[1].1 <= target + 0.01), "{at}: only on, not past");
                    assert!(after <= 300.0, "{at}: {after}");
                } else {
                    assert!(after <= 400.0, "{at}: {after}");
                }
            }
        }
    }

    /// DEF-FLING-CLICK: a fling remembers what started it. The wheel from rest or on the wheel:
    /// `Wheel`. A drag or touchpad fling (`fling`), also with wheel notches on it: `Drag`. No
    /// fling (a `scroll_to`, a stop, the end): none.
    #[test]
    fn fling_origin() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(0.0);
        assert_eq!(a.origin(), None);
        a.wheel_to(100.0, None, 1.0, t0);
        assert_eq!(a.origin(), Some(Origin::Wheel));
        a.wheel_to(200.0, None, 1.0, ms(t0, 100));
        assert_eq!(a.origin(), Some(Origin::Wheel), "a notch on the wheel inertia");
        a.settle(ms(t0, 5000));
        assert_eq!(a.origin(), None, "ended");
        let mut b = ScrollAnim::at(0.0);
        b.fling(fling_end(0.0, 3000.0, FLING), FLING, t0);
        assert_eq!(b.origin(), Some(Origin::Drag));
        let to = b.target() + 100.0;
        b.wheel_to(to, None, 1.0, ms(t0, 300));
        assert!(b.flinging());
        assert_eq!(b.origin(), Some(Origin::Drag), "a notch on a drag fling");
        b.wheel_to(to + 100.0, None, 1.0, ms(t0, 400));
        assert_eq!(b.origin(), Some(Origin::Drag), "and another");
        let p = b.pos(ms(t0, 500));
        b.jump(p);
        assert_eq!(b.origin(), None, "stopped");
        b.wheel_to(p + 100.0, None, 1.0, ms(t0, 600));
        assert_eq!(b.origin(), Some(Origin::Wheel), "a new wheel fling after the stop");
        let mut c = ScrollAnim::at(0.0);
        c.scroll_to(40.0, D, t0);
        assert_eq!(c.origin(), None);
        assert_eq!((Origin::Wheel.name(), Origin::Drag.name()), ("wheel", "drag"));
    }

    /// A press or a key stops the wheel inertia as a fling (`flinging`); a plain `scroll_to` is
    /// no fling. The episode list (lines of 92 px): one notch is one line, in the same time.
    #[test]
    fn wheel_inertia_is_a_fling_and_scales() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(0.0);
        a.wheel_to(100.0, None, 1.0, t0);
        assert!(a.flinging());
        let mut b = ScrollAnim::at(0.0);
        b.scroll_to(40.0, D, t0);
        assert!(!b.flinging());
        let mut e = ScrollAnim::at(0.0);
        e.wheel_to(1.0, None, 92.0, t0);
        let (mut ta, mut te) = (0, 0);
        for n in 0..3000 {
            if a.pos(ms(t0, n)) < 100.0 {
                ta = n;
            }
            if e.pos(ms(t0, n)) < 1.0 {
                te = n;
            }
        }
        assert!(ta.abs_diff(te) < 120, "{ta} {te}");
        assert!(te < 2000);
    }

    #[test]
    fn log_format() {
        let f = Frame { pos: 1.5, target: 3.0, ms: 16.67 };
        assert_eq!(log_line("row=2", f, 10.0), "[ui] scroll row=2 pos=15.00 target=30.00 ms=16.67");
    }
}
