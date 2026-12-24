//! Playback of `browse` in a window of the platform (X1-WIN-PLAY-TEST): the interface between
//! the browse window and the player. Portable and without a platform call. The only player is
//! `platform::windows::mfbrowse` (path B), set by `browse` on Windows: PlayReady test content
//! with `--fake`, else the Netflix title. Without one `browse` plays in its own window with the
//! engine, as before.
//!
//! The player runs on its own thread. The browse window sends it [`Command`]s and reads its
//! [`Event`]s; dropping the [`Session`] stops it.

use eframe::egui::Key;
use std::sync::Arc;

/// Seek step of the arrow keys, in seconds (as the player of the browse window).
pub const SEEK_STEP: f64 = 10.0;

/// What to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    /// Window title.
    pub title: String,
    /// The browse window is full screen: the player starts full screen too.
    pub fullscreen: bool,
    /// The title: ids and start position (the test content does not use them).
    pub play: crate::playreport::Title,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    PlayPause,
    /// Seconds, negative: back.
    SeekBy(f64),
    Mute,
    Fullscreen,
    /// `Esc`: leave full screen, else stop.
    Escape,
    /// `Q`: stop.
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The first playing state: the loading screen ends.
    Playing,
    /// The player closed (`ended`, `Esc`, `Q`, `window`).
    Ended(&'static str),
    /// The playback failed: the message for the user.
    Failed(String),
}

pub trait Session {
    /// The next event, without waiting.
    fn poll(&mut self) -> Option<Event>;
    fn send(&mut self, c: Command);
}

/// Starts a player. `wake`: called after each event.
pub type Player = Arc<dyn Fn(Start, Arc<dyn Fn() + Send + Sync>) -> Box<dyn Session> + Send + Sync>;

/// The command of a key, as the keys of the playback screen.
pub fn command(k: Key) -> Option<Command> {
    Some(match k {
        Key::Space | Key::K => Command::PlayPause,
        Key::ArrowLeft => Command::SeekBy(-SEEK_STEP),
        Key::ArrowRight => Command::SeekBy(SEEK_STEP),
        Key::M => Command::Mute,
        Key::F => Command::Fullscreen,
        Key::Escape => Command::Escape,
        Key::Q => Command::Quit,
        _ => return None,
    })
}

/// The keys [`command`] takes.
pub const KEYS: [Key; 8] = [Key::Space, Key::K, Key::ArrowLeft, Key::ArrowRight, Key::M, Key::F, Key::Escape, Key::Q];

/// The error screen text of a failed playback. `what`: the step and the error code only.
pub fn error_text(what: &str) -> String {
    format!("無法播放：{what}。按 Esc 返回。")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_commands() {
        for k in KEYS {
            assert!(command(k).is_some(), "{k:?}");
        }
        assert_eq!(command(Key::ArrowLeft), Some(Command::SeekBy(-10.0)));
        assert_eq!(command(Key::Enter), None);
        assert!(error_text("license 0x8004B821").ends_with("按 Esc 返回。"));
    }
}
