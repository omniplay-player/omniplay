//! test-subs: find Sintel WebVTT tracks in the DASH manifest, download one, parse, print cues.
use anyhow::{bail, Result};
use nfplay::{subs, testcontent};
use regex::Regex;

pub fn run(args: &[String]) -> Result<()> {
    let mpd = ureq::get(testcontent::DASH_MPD).call()?.into_string()?;
    let tracks = text_tracks(&mpd);
    let langs: Vec<&str> = tracks.iter().map(|(l, _)| l.as_str()).collect();

    let Some(lang) = args.first() else {
        println!("available languages: {}", langs.join(" "));
        return Ok(());
    };
    let Some((_, file)) = tracks.iter().find(|(l, _)| l == lang) else {
        println!("available languages: {}", langs.join(" "));
        bail!("no subtitle track for language: {lang}");
    };

    let url = format!("{}{file}", testcontent::BASE);
    println!("url: {url}");
    let track = subs::parse(&ureq::get(&url).call()?.into_string()?)?;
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

/// (lang, BaseURL) for every text AdaptationSet.
fn text_tracks(mpd: &str) -> Vec<(String, String)> {
    let set = Regex::new(r#"(?s)<AdaptationSet\b([^>]*)>(.*?)</AdaptationSet>"#).unwrap();
    let lang = Regex::new(r#"\blang="([^"]+)""#).unwrap();
    let base = Regex::new(r"<BaseURL>([^<]+)</BaseURL>").unwrap();
    set.captures_iter(mpd)
        .filter(|c| c[1].contains(r#"contentType="text""#))
        .filter_map(|c| {
            let l = lang.captures(&c[1])?[1].to_string();
            let b = base.captures(&c[2])?[1].trim().to_string();
            Some((l, b))
        })
        .collect()
}

fn ts(t: f64) -> String {
    let ms = (t * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}
