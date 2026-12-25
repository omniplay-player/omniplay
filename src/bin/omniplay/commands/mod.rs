//! Command list: one command per file, one line per command, alphabetical order.
use anyhow::{bail, Result};

mod browse;
mod catalog;
mod disney_open;
mod jsc_worker;
mod login;
mod mfprobe;
mod play;
mod test_audio;
mod test_hls;
mod test_index;
mod test_play;
mod test_poster;
mod test_seek;
mod test_subs;
mod test_subs_render;
mod test_video;
mod yt_play;

type Run = fn(&[String]) -> Result<()>;

/// User commands: first part of the help (REQ-CLI-010, 050). No command opens `browse`.
const USER: &[(&str, Run, &str)] = &[
    ("browse", browse::run, "[--fake <dir>]  browse window: home, details, seasons, search (same as no command)"),
    ("login", login::run, "<service> [--cdp <host:port> | --from-browser]  log in (services: netflix, disney; disney opens a browser window, --cdp: a running Chrome; --from-browser: paste the web refresh token)"),
    ("logout", login::run_logout, "youtube  remove the YouTube login (cookie file)"),
    ("play", play::run, "<url|id>  play a title in the window (Netflix /watch/<id> or /title/<id> URL, or a Netflix id; Disney+ /browse/entity-<id> or /play/<id> URL, or entity-<id>)"),
];

/// Development commands: second part of the help.
const DEV: &[(&str, Run, &str)] = &[
    ("catalog", catalog::run, "<home|details|seasons|episodes|search|continue> [args]  Netflix catalog (B1)"),
    ("mfprobe", mfprobe::run, "[secs] [--sl 2000|3000]  Windows: PlayReady test content via Media Engine, MSE, EME (REQ-XPL-031); --netflix [--fake]: Netflix license probe (REQ-XPL-033)"),
    ("test-audio", test_audio::run, "[secs]  Sintel audio: CDM decrypt -> libav AAC -> cpal"),
    ("test-hls", test_hls::run, "<cenc|cbcs> [secs]  public HLS test content (Angel One cenc, Axinom cbcs): playlists, segments, CDM"),
    ("test-index", test_index::run, "<video|audio> [n]  Sintel seek index: sidx, Range download, tfdt check"),
    ("test-play", test_play::run, "[secs]  Sintel 1080p video + audio, synced to the audio clock"),
    ("test-poster", test_poster::run, "<url|file>...  poster fetch, decode, disk and memory cache (B2)"),
    ("test-seek", test_seek::run, "[script]  engine only (no window): seek, audio track switch, end of stream"),
    ("test-subs", test_subs::run, "[lang]  Sintel WebVTT: parse and print cues"),
    ("test-subs-render", test_subs_render::run, "<file|lang> [--at secs] [--from secs]  draw subtitles in a window"),
    ("test-video", test_video::run, "[secs]  Sintel 1080p: CDM decode -> wgpu window"),
    ("yt-play", yt_play::run, "<video id> [secs] [--max-height <px>]  YouTube: play a video in the window (helper, player request, SABR)"),
];

/// Help text: user commands, then the development commands.
fn help() -> String {
    let mut h = String::from("usage: omniplay [command]\n");
    h.push_str("  (no command) [--fake <dir>]  browse window, same as browse\n");
    h.push_str("  --sub-twterms <on|off>  Traditional Chinese subtitles: Taiwan terms on or off, any command (env OMNIPLAY_SUB_TWTERMS=1|0; panel item 台灣用語; default on)\n");
    h.push_str("  --sub-twterms-log  log each word Taiwan terms changed and its count, any command (env OMNIPLAY_SUB_TWTERMS_LOG=1|0; default off)\n");
    for (n, _, d) in USER {
        h.push_str(&format!("  {n} {d}\n"));
    }
    h.push_str("\n開發用 (development):\n");
    for (n, _, d) in DEV {
        h.push_str(&format!("  {n} {d}\n"));
    }
    h
}

/// Fake data mode (REQ-CLI-063): `browse --fake`, `play --fake` and every `test-*` command use
/// the `omniplay/fake/` state directories, never the user's real state files.
fn fake_mode(cmd: &str, args: &[String]) -> bool {
    cmd.starts_with("test-") || (matches!(cmd, "browse" | "play") && args.iter().any(|a| a == "--fake"))
}

/// Run `cmd`. `help`: the help on stdout. Unknown command: the help on stderr and an error.
pub fn run(cmd: &str, args: &[String]) -> Result<()> {
    if let Some((_, f, _)) = USER.iter().chain(DEV).find(|(n, _, _)| *n == cmd) {
        omniplay::userenv::init_fake(fake_mode(cmd, args));
        return f(args);
    }
    // Hidden: the child process of the YouTube solver (Y-JSC-ISOLATE). Not in the help.
    if cmd == "jsc-worker" {
        return jsc_worker::run(args);
    }
    if cmd == "help" {
        print!("{}", help());
        return Ok(());
    }
    eprint!("{}", help());
    bail!("unknown command: {cmd}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_mode_commands() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(fake_mode("browse", &a(&["--fake", "tests/fixtures/browse"])));
        assert!(fake_mode("play", &a(&["--fake"])));
        assert!(fake_mode("test-play", &a(&["20"])));
        assert!(fake_mode("test-poster", &[]));
        assert!(!fake_mode("browse", &[]));
        assert!(!fake_mode("play", &a(&["80100172"])));
        assert!(!fake_mode("catalog", &a(&["home"])));
        assert!(!fake_mode("login", &a(&["netflix"])));
    }

    #[test]
    fn help_has_two_parts() {
        let h = help();
        let (user, dev) = h.split_once("開發用").expect("development part");
        for n in ["browse", "login", "logout", "play"] {
            assert!(user.contains(&format!("  {n} ")), "{n}");
        }
        assert!(!user.contains("test-") && !user.contains("catalog"));
        assert!(DEV.iter().all(|(n, _, _)| n.starts_with("test-") || matches!(*n, "catalog" | "mfprobe" | "yt-play")));
        assert!(DEV.iter().all(|(n, _, _)| dev.contains(&format!("  {n} "))));
        // REQ-DSN-033: `omniplay login --help` lists `--from-browser`.
        assert!(user.contains("--from-browser"));
        // REQ-PLAY-059: the Taiwan terms option and its variable.
        assert!(user.contains("--sub-twterms") && user.contains("OMNIPLAY_SUB_TWTERMS"));
        // REQ-PLAY-064: the word pair log option and its variable.
        assert!(user.contains("--sub-twterms-log") && user.contains("OMNIPLAY_SUB_TWTERMS_LOG"));
    }
}
