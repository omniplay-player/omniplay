//! yt-play <video id> [secs] [--max-height <px>]: YouTube playback control plane (Y-PLAY).
//!
//! Runs `youtube_play::prepare`: helper, `player` request, format choice, `n` transform. Until
//! Y-PLAY-SABR is merged the command stops here: it prints the chosen video and audio format
//! (itag, height, codec) and exits 0. The task that merges later connects the engine.
//! Errors print one line on stderr and exit 1. `[secs]` is read for the later playback.
use anyhow::{Result, bail};
use omniplay::youtube_login;
use omniplay::youtube_play::{self, Config, UreqHttp};

const USAGE: &str = "usage: omniplay yt-play <video id> [secs] [--max-height <px>]";

/// Parsed command line.
#[derive(Debug, PartialEq, Eq)]
struct Args {
    id: String,
    secs: Option<u64>,
    max_height: Option<u32>,
}

fn parse(args: &[String]) -> Result<Args> {
    let mut id = None;
    let mut secs = None;
    let mut max_height = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--max-height" {
            let v = it.next().and_then(|v| v.parse::<u32>().ok()).filter(|v| *v > 0);
            match v {
                Some(v) => max_height = Some(v),
                None => bail!("--max-height needs a number of pixels\n{USAGE}"),
            }
        } else if a.starts_with('-') {
            bail!("unknown option: {a}\n{USAGE}");
        } else if id.is_none() {
            id = Some(a.clone());
        } else if secs.is_none() {
            secs = Some(a.parse::<u64>().map_err(|_| anyhow::anyhow!("secs is not a number: {a}\n{USAGE}"))?);
        } else {
            bail!("too many arguments\n{USAGE}");
        }
    }
    match id {
        Some(id) => Ok(Args { id, secs, max_height }),
        None => bail!("{USAGE}"),
    }
}

pub fn run(args: &[String]) -> Result<()> {
    let a = match parse(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let http = UreqHttp::new();
    let cfg = Config {
        bg: omniplay::youtube_bg::Config::default(),
        http: &http,
        cookies_file: youtube_login::cookies_file(),
        cache_dir: youtube_play::default_cache_dir(),
        max_height: a.max_height,
        log: youtube_play::log_stderr,
    };
    match youtube_play::prepare(&cfg, &a.id) {
        Ok(p) => {
            let (v, au) = (&p.selection.video, &p.selection.audio);
            println!("video itag={} height={} codec={}", v.itag, v.height, v.codec);
            println!("audio itag={} codec={}", au.itag, au.codec);
            Ok(())
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_id_secs_and_max_height() {
        assert_eq!(parse(&v(&["abc"])).unwrap(), Args { id: "abc".into(), secs: None, max_height: None });
        assert_eq!(
            parse(&v(&["abc", "60", "--max-height", "720"])).unwrap(),
            Args { id: "abc".into(), secs: Some(60), max_height: Some(720) }
        );
        assert_eq!(parse(&v(&["--max-height", "480", "abc"])).unwrap().max_height, Some(480));
        for bad in [&[][..], &["a", "x"], &["a", "1", "2"], &["a", "--max-height"], &["a", "--max-height", "0"], &["a", "--nope"]] {
            assert!(parse(&v(bad)).is_err(), "{bad:?}");
        }
    }
}
