//! test-seek: drive the engine without a window: seek, audio track switch, end of stream (G6-SEEK).
//!
//! `test-seek [script] [--content sintel|angel]`. Script: `<secs>:<action>;...`, seconds from
//! the start of the command (the same clock as `NFVIEW_INJECT_NET_ERR`). Actions:
//! `seek=<secs>`, `back=<secs>`, `fwd=<secs>`, `pause`, `play`, `track=<lang>`, `quit`.
//! Without a script: play to the end, then quit.
//! The engine is driven by `View::tick` at least 24 times a second (sooner when the next
//! frame is due earlier), with audio (cpal): run it with tools/headless.sh.
//! Prints one `[seek]` line per seek (with `frame_ms`: call to the first frame at the target;
//! a seek while paused is printed once that frame is shown, `resume_ms=-`), one `[track]`
//! line per track switch (after 2 s of play,
//! or when a later event supersedes it; an event not complete at the end is printed the same
//! way with `pending=1`), and at the end the `test-play` statistics plus
//! `ended=<0|1> played=<secs> duration=<secs>`.
//! Env: OMNIPLAY_NO_AUDIO=1 (monotonic clock), NFVIEW_AUDIO_STATS=1, NFVIEW_INJECT_NET_ERR.

use anyhow::{anyhow, bail, Context, Result};
use omniplay::engine::{Engine, EventReport, Options, View};
use omniplay::{netinject, testcontent};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Longest wait between two ticks (24 fps).
const MAX_TICK: Duration = Duration::from_micros(41_667);

#[derive(Debug, Clone, PartialEq)]
enum Action {
    Seek(f64),
    Back(f64),
    Fwd(f64),
    Pause,
    Play,
    Track(String),
    Quit,
}

fn parse_action(a: &str) -> Result<Action> {
    let num = |v: &str| -> Result<f64> {
        let x: f64 = v.trim().parse().with_context(|| format!("bad number {v:?}"))?;
        if !x.is_finite() {
            bail!("bad number {v:?}");
        }
        Ok(x)
    };
    Ok(match a.trim().split_once('=') {
        Some(("seek", v)) => Action::Seek(num(v)?),
        Some(("back", v)) => Action::Back(num(v)?),
        Some(("fwd", v)) => Action::Fwd(num(v)?),
        Some(("track", v)) if !v.trim().is_empty() => Action::Track(v.trim().to_string()),
        None if a.trim() == "pause" => Action::Pause,
        None if a.trim() == "play" => Action::Play,
        None if a.trim() == "quit" => Action::Quit,
        _ => bail!("unknown action {a:?}"),
    })
}

/// `<secs>:<action>;...`, sorted by time (stable for equal times).
fn parse_script(s: &str) -> Result<VecDeque<(f64, String, Action)>> {
    let mut v = Vec::new();
    for item in s.split(';').map(str::trim).filter(|x| !x.is_empty()) {
        let (t, a) = item.split_once(':').ok_or_else(|| anyhow!("script item {item:?}: no ':'"))?;
        let t: f64 = t.trim().parse().with_context(|| format!("script item {item:?}: bad time"))?;
        if !t.is_finite() || t < 0.0 {
            bail!("script item {item:?}: bad time");
        }
        v.push((t, a.trim().to_string(), parse_action(a).with_context(|| format!("script item {item:?}"))?));
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(v.into())
}

fn opt(v: Option<f64>, prec: usize) -> String {
    v.map_or("-".into(), |x| format!("{x:.prec$}"))
}

fn print_event(e: &EventReport, pending: bool) {
    let sup = match (e.superseded, pending) {
        (true, _) => " superseded=1",
        (false, true) => " pending=1",
        (false, false) => "",
    };
    match &e.track {
        None => println!(
            "[seek] target={:.3} clamped={:.3} first_pts={} frame_ms={} resume_ms={} sync_p95_2s={} from={:.3}{sup}",
            e.target,
            e.clamped,
            opt(e.first_pts, 3),
            opt(e.frame_ms, 0),
            opt(e.resume_ms, 0),
            opt(e.sync_p95_2s, 1),
            e.from
        ),
        Some(lang) => println!(
            "[track] lang={lang} clock={:.3} frame_ms=- resume_ms={} gap_ms={} sync_p95_2s={}{sup}",
            e.clamped,
            opt(e.resume_ms, 0),
            opt(e.gap_ms, 0),
            opt(e.sync_p95_2s, 1)
        ),
    }
}

fn apply(view: &mut View, a: &Action) -> Result<()> {
    let pos = view.position().unwrap_or(0.0);
    match a {
        Action::Seek(t) => view.seek(*t),
        Action::Back(d) => view.seek(pos - d),
        Action::Fwd(d) => view.seek(pos + d),
        Action::Pause => view.pause(true),
        Action::Play => view.pause(false),
        Action::Track(lang) => {
            let langs = view.audio_tracks();
            let i = langs.iter().position(|l| l == lang).ok_or_else(|| anyhow!("no audio track {lang:?} (have {})", langs.join(" ")))?;
            view.set_audio_track(i);
        }
        Action::Quit => {}
    }
    Ok(())
}

pub fn run(args: &[String]) -> Result<()> {
    netinject::init();
    let t0 = Instant::now();
    let mut script_s = String::new();
    let mut content_name = "sintel".to_string();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--content" => content_name = it.next().ok_or_else(|| anyhow!("--content needs sintel or angel"))?.clone(),
            _ if !a.starts_with("--") => script_s = a.clone(),
            _ => bail!("unknown option: {a}"),
        }
    }
    let mut script = parse_script(&script_s)?;
    let content = match content_name.as_str() {
        "sintel" => testcontent::sintel(),
        "angel" => testcontent::angel()?,
        x => bail!("--content {x}: use sintel or angel"),
    };
    println!("[seek] content={} video={}", content.name, content.video);
    println!("[seek] audio tracks: {}", content.audio.iter().map(|t| t.lang.as_str()).collect::<Vec<_>>().join(" "));
    for (i, t) in content.audio.iter().enumerate() {
        println!("[seek] audio track {i}: lang={} url={}", t.lang, t.url);
    }
    let no_audio = omniplay::userenv::flag(omniplay::userenv::NO_AUDIO);
    let source = content.source();
    // Without the CDM path (Windows): 1 error line, exit 1, as before (REQ-XPL-030).
    omniplay::cdm::check_or_exit(&source);
    let (engine, mut view) = Engine::start(Options { limit_secs: f64::INFINITY, no_audio, inject_decode_err: Vec::new(), content: source })?;
    let to_end = script.is_empty();

    let mut result = Ok(());
    'run: loop {
        let el = t0.elapsed().as_secs_f64();
        while script.front().is_some_and(|(t, _, _)| *t <= el) {
            let (_, raw, a) = script.pop_front().unwrap();
            eprintln!("[seek] t={el:.3} action={raw} pos={}", opt(view.position(), 3));
            if a == Action::Quit {
                break 'run;
            }
            if let Err(e) = apply(&mut view, &a) {
                result = Err(e);
                break 'run;
            }
        }
        let tick = view.tick();
        while let Some(e) = view.take_event() {
            print_event(&e, false);
        }
        let Some(wait) = tick.wait else {
            eprintln!("[seek] t={:.3} playback over (error or limit)", t0.elapsed().as_secs_f64());
            break;
        };
        if to_end && view.ended() {
            eprintln!("[seek] t={:.3} ended; quit (no script)", t0.elapsed().as_secs_f64());
            break;
        }
        std::thread::sleep(wait.min(MAX_TICK));
    }
    while let Some(e) = view.take_event() {
        print_event(&e, false);
    }
    if let Some(e) = view.take_pending_event() {
        print_event(&e, true);
    }
    let (ended, played, dur) = (view.ended(), view.position(), view.duration());
    // Stop the engine and join the CDM thread before returning (DEF-EXIT-SEGV).
    let report = engine.finish();
    print!("{report}");
    println!("ended={} played={} duration={}", ended as u8, opt(played, 3), opt(dur, 3));
    drop(view);
    result?;
    if let Some(e) = report.error {
        bail!("playback stopped: {e}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_parse() {
        let s = parse_script("6:back=10; 3:seek=300;9:fwd=10;10:pause;11:play;12:track=de;13:quit").unwrap();
        let acts: Vec<Action> = s.iter().map(|x| x.2.clone()).collect();
        assert_eq!(
            acts,
            vec![
                Action::Seek(300.0),
                Action::Back(10.0),
                Action::Fwd(10.0),
                Action::Pause,
                Action::Play,
                Action::Track("de".into()),
                Action::Quit
            ]
        );
        assert!(parse_script("").unwrap().is_empty());
        for bad in ["3", "x:seek=1", "-1:seek=1", "3:seek=", "3:jump=1", "3:track=", "3:seek=inf"] {
            assert!(parse_script(bad).is_err(), "{bad}");
        }
    }
}
