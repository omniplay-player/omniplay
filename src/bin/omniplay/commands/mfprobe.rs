//! `omniplay mfprobe [secs] [--sl 2000|3000] [--no-audio] [--license-sl 2000|3000]` (X1-windows-mfprobe, T2, REQ-XPL-031): play
//! Microsoft's public PlayReady test content through path B (Media Engine, MSE, the Media
//! Engine's EME, DirectComposition) for `secs` seconds (default 60), then exit 0. Windows only:
//! other platforms print "此平台不支援" and exit 1. Requests go only to the Microsoft PlayReady
//! test server. `--no-audio` and `--license-sl` are diagnostics (X1-WIN-SL3000): no audio
//! track, and the `sl` of the license URL apart from the key system's level.
use anyhow::{bail, Result};
use omniplay::platform::windows::mfdash::Level;

/// Default run time (REQ-XPL-031: 60 s).
const SECS: u64 = 60;

#[derive(Debug, PartialEq)]
struct Args {
    secs: u64,
    level: Option<Level>,
    no_audio: bool,
    license_sl: Option<Level>,
}

fn parse(args: &[String]) -> Result<Args> {
    let mut a = Args { secs: SECS, level: None, no_audio: false, license_sl: None };
    let mut it = args.iter();
    while let Some(x) = it.next() {
        match x.as_str() {
            "--sl" => match it.next().and_then(|v| Level::parse(v)) {
                Some(l) => a.level = Some(l),
                None => bail!("--sl takes 2000 or 3000"),
            },
            "--no-audio" => a.no_audio = true,
            "--license-sl" => match it.next().and_then(|v| Level::parse(v)) {
                Some(l) => a.license_sl = Some(l),
                None => bail!("--license-sl takes 2000 or 3000"),
            },
            s => match s.parse::<u64>() {
                Ok(n) if n >= 11 => a.secs = n,
                _ => bail!("usage: omniplay mfprobe [secs >= 11] [--sl 2000|3000] [--no-audio] [--license-sl 2000|3000]"),
            },
        }
    }
    Ok(a)
}

pub fn run(args: &[String]) -> Result<()> {
    let a = parse(args)?;
    #[cfg(windows)]
    {
        omniplay::platform::windows::mfplay::probe(&omniplay::platform::windows::mfplay::Options { secs: a.secs, level: a.level, no_audio: a.no_audio, license_sl: a.license_sl })
    }
    #[cfg(not(windows))]
    {
        let _ = a;
        eprintln!("{}", omniplay::platform::windows::NOT_SUPPORTED);
        std::process::exit(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(v: &[&str]) -> Result<Args> {
        parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn args() {
        let a = |secs, level| Args { secs, level, no_audio: false, license_sl: None };
        assert_eq!(p(&[]).unwrap(), a(60, None));
        assert_eq!(p(&["30"]).unwrap(), a(30, None));
        assert_eq!(p(&["--sl", "2000"]).unwrap(), a(60, Some(Level::Sl2000)));
        assert_eq!(p(&["90", "--sl", "3000"]).unwrap(), a(90, Some(Level::Sl3000)));
        assert_eq!(
            p(&["30", "--sl", "3000", "--no-audio", "--license-sl", "2000"]).unwrap(),
            Args { secs: 30, level: Some(Level::Sl3000), no_audio: true, license_sl: Some(Level::Sl2000) }
        );
        assert!(p(&["--license-sl"]).is_err());
        assert!(p(&["--license-sl", "150"]).is_err());
        // The size line comes after 10 s of playback.
        assert!(p(&["10"]).is_err());
        assert!(p(&["--sl"]).is_err());
        assert!(p(&["--sl", "150"]).is_err());
        assert!(p(&["x"]).is_err());
    }
}
