//! test-index: Sintel seek index. Read ftyp, moov and sidx with HTTP Range requests, then
//! open random fragments with `open_from` and check that each moof starts there, that its
//! tfdt equals the index start time, and that moof + mdat size equals the index size.
//! No CDM, no decryption, no window.

use anyhow::{anyhow, bail, Result};
use omniplay::{mp4, seek_index, testcontent};
use rand::{rngs::StdRng, seq::index, SeedableRng};
use std::io::Read;
use std::time::Instant;

const SEED: u64 = 0x5EE6;

pub fn run(args: &[String]) -> Result<()> {
    let (name, url) = match args.first().map(String::as_str) {
        Some("video") => ("video", testcontent::VIDEO_1080P),
        Some("audio") => ("audio", testcontent::AUDIO_EN),
        _ => bail!("usage: omniplay test-index <video|audio> [n]"),
    };
    let n: usize = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(10);
    let agent = testcontent::agent();

    let t0 = Instant::now();
    let (init, idx) = seek_index::load(&agent, url, None)?;
    let frags = &idx.fragments;
    let ts = idx.timescale as f64;
    let total = idx.duration_secs();
    println!(
        "{name}: init={} bytes timescale={} fragments={} total={total:.3}s load={}ms",
        init.len(), idx.timescale, frags.len(), t0.elapsed().as_millis()
    );
    let show = |i: usize| {
        let f = &frags[i];
        println!("  #{i}: start={:.3}s dur={:.3}s offset={} size={}", f.start as f64 / ts, f.dur as f64 / ts, f.offset, f.size);
    };
    for i in 0..frags.len().min(3) { show(i); }
    if frags.len() > 4 { println!("  ..."); }
    if frags.len() > 3 { show(frags.len() - 1); }

    let mut fails = 0;
    let max_frag = frags.iter().map(|f| f.dur).max().unwrap_or(0) as f64 / ts;
    match mp4::movie_duration(&init)? {
        Some(movie) => {
            let diff = (total - movie).abs();
            let ok = diff < max_frag;
            if !ok { fails += 1; }
            println!("duration: index={total:.3}s movie={movie:.3}s diff={diff:.3}s max_fragment={max_frag:.3}s {}", if ok { "ok" } else { "FAIL" });
        }
        None => {
            fails += 1;
            println!("duration: no mehd/mvhd duration FAIL");
        }
    }

    let mut picks = index::sample(&mut StdRng::seed_from_u64(SEED), frags.len(), n.min(frags.len())).into_vec();
    picks.sort_unstable();
    let mut good = 0;
    for &i in &picks {
        let f = &frags[i];
        let mut r = seek_index::open_from(&agent, url, &idx, i)?;
        let moof = mp4::read_box(&mut r)?.ok_or_else(|| anyhow!("fragment {i}: empty response"))?;
        let mut h = [0u8; 8];
        r.read_exact(&mut h)?;
        drop(r);
        let tfdt = mp4::moof_tfdt(&moof, None)?;
        let unit = moof.len() as u64 + u32::from_be_bytes(h[..4].try_into().unwrap()) as u64;
        let ok = tfdt as i64 == f.start && &h[4..8] == b"mdat" && unit == f.size as u64;
        if ok { good += 1; } else { fails += 1; }
        println!(
            "  #{i}: offset={} start={} tfdt={tfdt} moof+{}={unit} size={} {}",
            f.offset, f.start, String::from_utf8_lossy(&h[4..8]), f.size, if ok { "ok" } else { "FAIL" }
        );
    }
    println!("tfdt: {good}/{} match; range requests: {} (all 206)", picks.len(), seek_index::range_requests());
    if fails > 0 { bail!("test-index {name}: {fails} check(s) failed"); }
    Ok(())
}
