//! test-subs: find Sintel WebVTT tracks in the DASH manifest, download one, parse, print cues.
use anyhow::{bail, Result};
use omniplay::{subs, testcontent};

pub fn run(args: &[String]) -> Result<()> {
    let tracks = testcontent::text_tracks()?;
    let langs: Vec<&str> = tracks.iter().map(|t| t.lang.as_str()).collect();

    let Some(lang) = args.first() else {
        println!("available languages: {}", langs.join(" "));
        return Ok(());
    };
    let Some(t) = tracks.iter().find(|t| &t.lang == lang) else {
        println!("available languages: {}", langs.join(" "));
        bail!("no subtitle track for language: {lang}");
    };

    println!("url: {}", t.url);
    let track = subs::parse(&testcontent::agent().get(&t.url).call()?.into_string()?)?;
    println!("cues: {}", track.cues().len());
    for c in track.cues().iter().take(5) {
        let text: Vec<String> = c
            .lines
            .iter()
            .map(|l| l.iter().map(|s| s.text.as_str()).collect())
            .collect();
        println!("{} --> {}  {}", ts(c.start), ts(c.end), text.join(" / "));
    }
    Ok(())
}

fn ts(t: f64) -> String {
    let ms = (t * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}
