//! test-audio: Sintel English audio. CDM decrypt -> libavcodec AAC -> cpal.
//! Decrypted audio and PCM stay in memory only.

use anyhow::{anyhow, Result};
use omniplay::audio::{AacDecoder, AudioOut, Pcm, OUT_CH, OUT_RATE};
use omniplay::{cdm, mp4, storage_dir, testcontent, DEFAULT_CDM};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Sample Pcm::clock() against the wall clock once per second.
/// Wall time starts when the device has taken the first samples.
fn clock_monitor(pcm: Arc<Pcm>, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<(f64, usize)> {
    std::thread::spawn(move || {
        while pcm.clock() == 0.0 {
            if stop.load(Ordering::Relaxed) { return (0.0, 0); }
            std::thread::sleep(Duration::from_millis(1));
        }
        let t0 = Instant::now();
        let (mut max_err, mut n) = (0f64, 0usize);
        let mut next = t0 + Duration::from_secs(1);
        loop {
            let now = Instant::now();
            if next > now { std::thread::sleep(next - now); }
            next += Duration::from_secs(1);
            // Stop sampling once playback is done: the queue is empty and the clock no longer advances.
            if stop.load(Ordering::Relaxed) || pcm.queued_frames() == 0 { break; }
            let err = pcm.clock() - t0.elapsed().as_secs_f64();
            max_err = max_err.max(err.abs());
            n += 1;
        }
        (max_err, n)
    })
}

pub fn run(args: &[String]) -> Result<()> {
    let limit: Option<f64> = args.first().map(|s| s.parse()).transpose()?;

    let mut c = cdm::load_or_exit(DEFAULT_CDM, &storage_dir())?;
    testcontent::license(&mut c)?;

    let mut r = std::io::BufReader::with_capacity(1 << 16, ureq::get(testcontent::AUDIO_EN).call()?.into_reader());
    let mut info: Option<mp4::AudioInfo> = None;
    let mut dec: Option<AacDecoder> = None;
    let out = AudioOut::open()?;
    let stop = Arc::new(AtomicBool::new(false));
    let mon = clock_monitor(out.pcm.clone(), stop.clone());

    let (mut fed_ticks, mut pcm_frames, mut samples) = (0u64, 0u64, 0usize);
    let (mut peak, mut sumsq) = (0f32, 0f64);
    let mut plain = Vec::new();
    let mut pcm = Vec::new();
    'stream: while let Some(mut b) = mp4::read_box(&mut r)? {
        match &b[4..8] {
            b"moov" => {
                let ai = mp4::audio_info(&b)?;
                eprintln!(
                    "audio: asc={:02x?} timescale={} scheme={}",
                    ai.asc, ai.timescale,
                    ai.crypto.as_ref().map_or("clear".into(), |c| String::from_utf8_lossy(&c.scheme).into_owned())
                );
                dec = Some(AacDecoder::new(&ai.asc)?);
                info = Some(ai);
            }
            b"moof" => {
                let ai = info.as_ref().ok_or_else(|| anyhow!("moof before moov"))?;
                let d = dec.as_mut().unwrap();
                let end = b.len();
                let mdat = mp4::read_box(&mut r)?.ok_or_else(|| anyhow!("no mdat"))?;
                b.extend_from_slice(&mdat);
                for s in mp4::fragment_samples_with(&b, end, ai.crypto.as_ref(), 0, ai.track_id)? {
                    if let Some(l) = limit
                        && s.dts as f64 / ai.timescale as f64 >= l { break 'stream; }
                    let data = &b[s.off..s.off + s.size];
                    let au = match (&ai.crypto, s.encrypted) {
                        (Some(tc), true) => {
                            let scheme = match &tc.scheme {
                                b"cbcs" => cdm::Scheme::Cbcs { crypt: tc.crypt, skip: tc.skip },
                                _ => cdm::Scheme::Cenc,
                            };
                            let smp = cdm::Sample { data, key_id: &tc.kid, iv: &s.iv, subsamples: &s.subs, scheme };
                            c.decrypt(&smp, s.dts as i64, &mut plain)?;
                            &plain[..]
                        }
                        _ => data,
                    };
                    pcm.clear();
                    d.decode(Some(au), &mut pcm)?;
                    pcm_frames += (pcm.len() / OUT_CH) as u64;
                    for &v in &pcm {
                        peak = peak.max(v.abs());
                        sumsq += (v as f64) * (v as f64);
                    }
                    out.pcm.push(&pcm);
                    fed_ticks += s.dur as u64;
                    samples += 1;
                }
            }
            _ => {}
        }
    }
    drop(r);
    let ai = info.ok_or_else(|| anyhow!("no moov"))?;
    pcm.clear();
    dec.as_mut().ok_or_else(|| anyhow!("no decoder"))?.decode(None, &mut pcm)?;
    pcm_frames += (pcm.len() / OUT_CH) as u64;
    out.pcm.push(&pcm);

    // Wait for the queue to drain.
    while out.pcm.queued_frames() > 0 {
        std::thread::sleep(Duration::from_millis(20));
    }
    stop.store(true, Ordering::Relaxed);
    let (max_err, n_err) = mon.join().map_err(|_| anyhow!("monitor thread panicked"))?;

    let pcm_s = pcm_frames as f64 / OUT_RATE as f64;
    let track_s = fed_ticks as f64 / ai.timescale as f64;
    println!(
        "samples={samples} pcm={pcm_s:.4}s track={track_s:.4}s diff={:+.2}ms ({:+} frames @48k) played={:.4}s",
        (pcm_s - track_s) * 1000.0,
        pcm_frames as i64 - (track_s * OUT_RATE as f64).round() as i64,
        out.pcm.clock()
    );
    let rms = (sumsq / (pcm_frames as f64 * OUT_CH as f64).max(1.0)).sqrt();
    println!("level: peak={peak:.3} rms={rms:.4} (0 = silence)");
    println!("clock: max |Pcm::clock() - wall| = {:.1}ms over {n_err} samples", max_err * 1000.0);
    Ok(())
}
