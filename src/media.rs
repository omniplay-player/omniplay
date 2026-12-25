//! What the playback screen ([`crate::ui::Player`]) needs from a player (X1-windows-ui,
//! REQ-XPL-035). Two implementations: `engine::View` (decoded pictures in this process) and
//! the Media Engine of Windows (`platform::windows::mfmedia`, protected pictures that never
//! come into this process). The control bar, the menus, the keys and the subtitles are the
//! same for both.

use crate::engine::{EventReport, Tick, View};

pub trait Media {
    fn tick(&mut self) -> Tick;

    /// Pixel size of a picture another layer shows (under the UI), once it shows one. `None`:
    /// the pictures come in [`Tick::frame`], or there is no picture yet.
    fn picture(&self) -> Option<(u32, u32)> {
        None
    }

    fn display_size(&self) -> Option<(u32, u32)>;
    fn set_waker(&self, f: Box<dyn Fn() + Send + Sync>);
    fn error(&self) -> Option<String>;
    fn net_error(&self) -> Option<String>;
    fn ended(&self) -> bool;
    fn pause(&mut self, on: bool);
    fn is_paused(&self) -> bool;
    fn expired(&self) -> Option<(&'static str, f64)>;
    fn fail_expired(&self);
    fn set_volume(&self, v: f32);
    fn set_speed(&mut self, speed: f64);
    fn speed(&self) -> f64;
    fn has_audio(&self) -> bool;
    fn position(&self) -> Option<f64>;
    fn buffered_end(&self) -> Option<f64>;
    fn duration(&self) -> Option<f64>;
    fn audio_tracks(&self) -> Vec<String>;
    fn audio_track(&self) -> usize;
    fn seek(&mut self, t: f64);
    fn set_audio_track(&mut self, i: usize);
    fn take_event(&mut self) -> Option<EventReport>;
    /// The video format of the source changed (YouTube quality menu): load the video track again
    /// from the position now, the sound goes on. Only the engine does it.
    fn reload_video(&mut self) {}
    /// Show the next or the previous frame while paused (REQ-PLAY-073); the result comes from
    /// [`Media::take_step`]. Err: why it cannot, nothing changes. Only the engine does it.
    fn step_frame(&mut self, _next: bool) -> Result<(), &'static str> {
        Err("unsupported")
    }
    /// The pts in µs of the frame a step showed, or why there is none. Once per step.
    fn take_step(&mut self) -> Option<Result<i64, &'static str>> {
        None
    }
}

impl Media for View {
    fn tick(&mut self) -> Tick {
        View::tick(self)
    }
    fn display_size(&self) -> Option<(u32, u32)> {
        View::display_size(self)
    }
    fn set_waker(&self, f: Box<dyn Fn() + Send + Sync>) {
        View::set_waker(self, f)
    }
    fn error(&self) -> Option<String> {
        View::error(self)
    }
    fn net_error(&self) -> Option<String> {
        View::net_error(self)
    }
    fn ended(&self) -> bool {
        View::ended(self)
    }
    fn pause(&mut self, on: bool) {
        View::pause(self, on)
    }
    fn is_paused(&self) -> bool {
        View::is_paused(self)
    }
    fn expired(&self) -> Option<(&'static str, f64)> {
        View::expired(self)
    }
    fn fail_expired(&self) {
        View::fail_expired(self)
    }
    fn set_volume(&self, v: f32) {
        View::set_volume(self, v)
    }
    fn set_speed(&mut self, speed: f64) {
        View::set_speed(self, speed)
    }
    fn speed(&self) -> f64 {
        View::speed(self)
    }
    fn has_audio(&self) -> bool {
        View::has_audio(self)
    }
    fn position(&self) -> Option<f64> {
        View::position(self)
    }
    fn buffered_end(&self) -> Option<f64> {
        View::buffered_end(self)
    }
    fn duration(&self) -> Option<f64> {
        View::duration(self)
    }
    fn audio_tracks(&self) -> Vec<String> {
        View::audio_tracks(self)
    }
    fn audio_track(&self) -> usize {
        View::audio_track(self)
    }
    fn seek(&mut self, t: f64) {
        View::seek(self, t)
    }
    fn set_audio_track(&mut self, i: usize) {
        View::set_audio_track(self, i)
    }
    fn take_event(&mut self) -> Option<EventReport> {
        View::take_event(self)
    }
    fn reload_video(&mut self) {
        View::reload_video(self)
    }
    fn step_frame(&mut self, next: bool) -> Result<(), &'static str> {
        View::step_frame(self, next)
    }
    fn take_step(&mut self) -> Option<Result<i64, &'static str>> {
        View::take_step(self)
    }
}
