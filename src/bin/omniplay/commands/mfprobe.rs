//! `omniplay mfprobe [secs] [--sl 2000|3000] [--no-audio] [--license-sl 2000|3000]` (X1-windows-mfprobe, T2, REQ-XPL-031): play
//! Microsoft's public PlayReady test content through path B (Media Engine, MSE, the Media
//! Engine's EME, DirectComposition) for `secs` seconds (default 60), then exit 0. Windows only:
//! other platforms print "此平台不支援" and exit 1. Requests go only to the Microsoft PlayReady
//! test server. `--no-audio` and `--license-sl` are diagnostics (X1-WIN-SL3000): no audio
//! track, and the `sl` of the license URL apart from the key system's level.
//!
//! `omniplay mfprobe --netflix --title <id> --config <file> --sl 2000|3000` (X1-WIN-T3P-PROBE,
//! REQ-XPL-033): 1 Netflix PlayReady license request, 60 s of playback, release. Needs the
//! Netflix lease (`tools/nflease.py run`). `--netflix --fake [secs]`: the same steps without any
//! request or window. See docs/platforms/windows/t3p-probe.md.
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
    netflix: Option<Netflix>,
}

/// The `--netflix` mode.
#[derive(Debug, PartialEq)]
enum Netflix {
    Fake,
    Real { title: u64, config: std::path::PathBuf },
}

const USAGE: &str = "usage: omniplay mfprobe [secs >= 11] [--sl 2000|3000] [--no-audio] [--license-sl 2000|3000]\n       omniplay mfprobe --netflix --title <id> --config <file> --sl 2000|3000\n       omniplay mfprobe --netflix --fake [secs]";

fn parse(args: &[String]) -> Result<Args> {
    let mut a = Args { secs: SECS, level: None, no_audio: false, license_sl: None, netflix: None };
    let (mut netflix, mut fake, mut title, mut config, mut secs) = (false, false, None, None, None);
    let mut it = args.iter();
    // A value never starts with `-`: `--config --fake` is not a file named `--fake`.
    let value = |v: Option<&String>| v.filter(|v| !v.starts_with('-')).cloned();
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
            "--netflix" => netflix = true,
            "--fake" => fake = true,
            "--title" => match value(it.next()).and_then(|v| v.parse::<u64>().ok()) {
                Some(n) => title = Some(n),
                None => bail!("--title takes a Netflix id"),
            },
            "--config" => match value(it.next()) {
                Some(f) => config = Some(f.into()),
                None => bail!("--config takes a file"),
            },
            s => match s.parse::<u64>() {
                Ok(n) if n >= 1 => secs = Some(n),
                _ => bail!("{USAGE}"),
            },
        }
    }
    if netflix {
        if a.no_audio || a.license_sl.is_some() {
            bail!("--no-audio and --license-sl are for the test content only");
        }
        a.netflix = Some(if fake {
            if title.is_some() || config.is_some() {
                bail!("--fake takes no --title and no --config");
            }
            a.secs = secs.unwrap_or(SECS);
            Netflix::Fake
        } else {
            if secs.is_some() {
                bail!("--netflix plays 60 s (REQ-XPL-033)");
            }
            // Every value is required: nothing is guessed, nothing is sent without them.
            match (title, config, a.level) {
                (Some(title), Some(config), Some(_)) => Netflix::Real { title, config },
                _ => bail!("--netflix needs --title, --config and --sl\n{USAGE}"),
            }
        });
    } else {
        if fake || title.is_some() || config.is_some() {
            bail!("--fake, --title and --config need --netflix");
        }
        match secs {
            Some(n) if n < 11 => bail!("{USAGE}"),
            Some(n) => a.secs = n,
            None => {}
        }
    }
    Ok(a)
}

/// `--netflix`: run the steps once. Ctrl-C and CTRL_BREAK release the license first.
#[cfg(windows)]
fn netflix(mode: &Netflix, secs: u64, level: Option<Level>) -> Result<()> {
    use omniplay::platform::windows::nfprobe::{self, Config, Fake};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    ctrlc::set_handler(move || {
        flag.store(true, Ordering::SeqCst);
        eprintln!("[mfplay] CTRL_BREAK or Ctrl-C received: release, then end");
    })?;
    let log = &mut |line: String| eprintln!("{line}");
    let result = match mode {
        Netflix::Fake => {
            eprintln!("[mfplay] fake mode: no request is sent");
            nfprobe::run(&mut Fake { secs }, "fake", &stop, log)
        }
        Netflix::Real { title, config } => {
            // Under `nflease.py run` of another service: refused before any request.
            omniplay::playguard::check_env("netflix").map_err(|e| anyhow::anyhow!(e.message()))?;
            let config = Config::load(config)?;
            let level = level.expect("parse: --sl is required");
            let mut steps = omniplay::platform::windows::mfnetflix::Netflix::new(config, *title, level);
            nfprobe::run(&mut steps, level.name(), &stop, log)
        }
    };
    // The license is released by now; return, no `process::exit` (REQ-XPL-033 (5e)).
    eprintln!("[mfplay] end");
    result.map_err(|e| anyhow::anyhow!("{}", nfprobe::safe_error(&format!("{e:#}"))))
}

pub fn run(args: &[String]) -> Result<()> {
    let a = parse(args)?;
    #[cfg(windows)]
    {
        if let Some(mode) = &a.netflix {
            return netflix(mode, a.secs, a.level);
        }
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
        let a = |secs, level| Args { secs, level, no_audio: false, license_sl: None, netflix: None };
        assert_eq!(p(&[]).unwrap(), a(60, None));
        assert_eq!(p(&["30"]).unwrap(), a(30, None));
        assert_eq!(p(&["--sl", "2000"]).unwrap(), a(60, Some(Level::Sl2000)));
        assert_eq!(p(&["90", "--sl", "3000"]).unwrap(), a(90, Some(Level::Sl3000)));
        assert_eq!(
            p(&["30", "--sl", "3000", "--no-audio", "--license-sl", "2000"]).unwrap(),
            Args { secs: 30, level: Some(Level::Sl3000), no_audio: true, license_sl: Some(Level::Sl2000), netflix: None }
        );
        assert!(p(&["--license-sl"]).is_err());
        assert!(p(&["--license-sl", "150"]).is_err());
        // The size line comes after 10 s of playback.
        assert!(p(&["10"]).is_err());
        assert!(p(&["--sl"]).is_err());
        assert!(p(&["--sl", "150"]).is_err());
        assert!(p(&["x"]).is_err());
    }

    #[test]
    fn netflix_args() {
        let n = |v: &[&str]| p(v).map(|a| a.netflix);
        assert_eq!(
            n(&["--netflix", "--title", "1", "--config", "c.json", "--sl", "2000"]).unwrap(),
            Some(Netflix::Real { title: 1, config: "c.json".into() })
        );
        assert_eq!(n(&["--netflix", "--fake"]).unwrap(), Some(Netflix::Fake));
        assert_eq!(p(&["--netflix", "--fake", "5"]).unwrap().secs, 5);
        // A missing value: refused before anything is sent.
        for bad in [
            &["--netflix"][..],
            &["--netflix", "--title", "1", "--config", "c.json"],
            &["--netflix", "--title", "1", "--sl", "2000"],
            &["--netflix", "--config", "c.json", "--sl", "2000"],
            &["--netflix", "--title", "1", "--config", "--fake", "--sl", "2000"],
            &["--netflix", "--title", "1", "--config", "c.json", "--sl", "2000", "30"],
            &["--netflix", "--fake", "--no-audio"],
            &["--netflix", "--fake", "--config", "c.json"],
            &["--fake"],
            &["--title", "1"],
        ] {
            assert!(n(bad).is_err(), "{bad:?}");
        }
    }
}
