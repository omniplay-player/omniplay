//! Command list: one command per file, one line per command, alphabetical order.
use anyhow::{bail, Result};

mod browse;
mod catalog;
mod login;
mod play;
mod test_audio;
mod test_index;
mod test_play;
mod test_poster;
mod test_seek;
mod test_subs;
mod test_subs_render;
mod test_video;

type Run = fn(&[String]) -> Result<()>;

const COMMANDS: &[(&str, Run, &str)] = &[
    ("browse", browse::run, "[--fake <dir>]  browse window: home, details, seasons, search (B3)"),
    ("catalog", catalog::run, "<home|details|seasons|episodes|search|continue> [args]  Netflix catalog (B1)"),
    ("play", play::run, "<id|url>  Netflix title in the window (G7-PLAY)"),
    ("test-audio", test_audio::run, "[secs]  Sintel audio: CDM decrypt -> libav AAC -> cpal"),
    ("test-index", test_index::run, "<video|audio> [n]  Sintel seek index: sidx, Range download, tfdt check"),
    ("test-play", test_play::run, "[secs]  Sintel 1080p video + audio, synced to the audio clock"),
    ("test-poster", test_poster::run, "<url|file>...  poster fetch, decode, disk and memory cache (B2)"),
    ("test-seek", test_seek::run, "[script]  engine only (no window): seek, audio track switch, end of stream"),
    ("test-subs", test_subs::run, "[lang]  Sintel WebVTT: parse and print cues"),
    ("test-subs-render", test_subs_render::run, "<file|lang> [--at secs] [--from secs]  draw subtitles in a window"),
    ("test-video", test_video::run, "[secs]  Sintel 1080p: CDM decode -> wgpu window"),
];

pub fn run(cmd: &str, args: &[String]) -> Result<()> {
    if let Some((_, f, _)) = COMMANDS.iter().find(|(n, _, _)| *n == cmd) {
        return f(args);
    }
    eprintln!("usage: nfview <command>");
    for (n, _, h) in COMMANDS {
        eprintln!("  {n} {h}");
    }
    if cmd == "help" { Ok(()) } else { bail!("unknown command: {cmd}") }
}
