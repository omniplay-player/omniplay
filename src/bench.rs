//! Decode benchmark on public Widevine test content (Shaka "Sintel", 1080p H.264):
//!   cdm      = CDM decrypts and decodes (the only path Netflix keys allow)
//!   ffmpeg   = CDM decrypt-only + libavcodec decode (auto threads)
//!   ffmpeg1  = same, libavcodec single thread
//! Media is downloaded into memory first, so the timed loop has no network I/O.

#[cfg(unix)]
use crate::{cdm, ffdec, mp4};
#[cfg(unix)]
use anyhow::anyhow;
use anyhow::{bail, Result};
#[cfg(unix)]
use base64::{engine::general_purpose::STANDARD as B64, Engine};
#[cfg(unix)]
use std::time::Instant;

#[cfg(unix)]
const URL: &str = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/v-1080p-4500k-libx264.mp4";
#[cfg(unix)]
const PSSH: &str = "AAAAp3Bzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAAIcSEFF0U4YtQlb9i61PWEIgBNcSEPCTfpp3yFXwptQ4ZMXZ82USEE1LDKJawVjwucGYPFF+4rUSEJAqBRprNlaurBkm/A9dkjISECZHD0KW1F0Eqbq7RC4WmAAaDXdpZGV2aW5lX3Rlc3QiFnNoYWthX2NlYzViZmY1ZGM0MGRkYzlI49yVmwY=";
#[cfg(unix)]
const LICENSE: &str = "https://cwip-shaka-proxy.appspot.com/no_auth";

#[cfg(unix)]
fn cpu_secs() -> f64 {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    let t = |tv: libc::timeval| tv.tv_sec as f64 + tv.tv_usec as f64 / 1e6;
    t(ru.ru_utime) + t(ru.ru_stime)
}

#[cfg(unix)]
fn max_rss_mib() -> f64 {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    ru.ru_maxrss as f64 / 1024.0
}

#[cfg(unix)]
pub fn run(mode: &str, frames: usize, cdm_path: &str, storage: &std::path::Path) -> Result<()> {
    // Download moov + enough fragments.
    let mut r = std::io::BufReader::with_capacity(1 << 20, ureq::get(URL).call()?.into_reader());
    let mut moov = None;
    let mut frags: Vec<(Vec<u8>, usize)> = Vec::new();
    let mut count = 0;
    while count < frames {
        let Some(mut b) = mp4::read_box(&mut r)? else { break };
        match &b[4..8] {
            b"moov" => moov = Some(b),
            b"moof" => {
                let end = b.len();
                let mdat = mp4::read_box(&mut r)?.ok_or_else(|| anyhow!("no mdat"))?;
                b.extend_from_slice(&mdat);
                let vi = mp4::video_info(moov.as_ref().ok_or_else(|| anyhow!("no moov"))?)?;
                count += mp4::fragment_samples(&b, end, vi.crypto.as_ref())?.len();
                frags.push((b, end));
            }
            _ => {}
        }
    }
    let vi = mp4::video_info(&moov.ok_or_else(|| anyhow!("no moov"))?)?;
    let crypto = vi.crypto.clone().ok_or_else(|| anyhow!("stream not encrypted"))?;
    eprintln!("loaded {count} samples ({} fragments), {}x{}", frags.len(), vi.width, vi.height);

    let mut c = cdm::Cdm::load(cdm_path, storage)?;
    crate::testcontent::license_with_proxy(&mut c, &B64.decode(PSSH)?, LICENSE, None)?;

    let (param_sets, _) = mp4::avcc_annexb(&vi.avcc);
    let mut ff = match mode {
        "ffmpeg" => Some(ffdec::VideoDec::new_h264(&vi.avcc, 0)?),
        "ffmpeg1" => Some(ffdec::VideoDec::new_h264(&vi.avcc, 1)?),
        "cdm" => { c.init_video_h264(vi.width, vi.height, &[], false)?; None }
        _ => bail!("mode: cdm | ffmpeg | ffmpeg1"),
    };

    let (cpu0, t0) = (cpu_secs(), Instant::now());
    let mut decoded = 0usize;
    let mut out = Vec::new();
    let mut plain = Vec::new();
    let mut n = 0;
    'outer: for (b, end) in &frags {
        for mut s in mp4::fragment_samples(b, *end, Some(&crypto))? {
            if n == frames { break 'outer; }
            n += 1;
            let pts = s.dts as i64 + s.cto;
            let data = &b[s.off..s.off + s.size];
            match &mut ff {
                Some(dec) => {
                    if s.encrypted {
                        c.decrypt(&cdm::Sample { data, key_id: &crypto.kid, iv: &s.iv, subsamples: &s.subs, scheme: cdm::Scheme::Cenc }, pts, &mut plain)?;
                        dec.decode(Some(&plain), pts, &mut out)?;
                    } else {
                        dec.decode(Some(data), pts, &mut out)?;
                    }
                }
                None => {
                    let mut buf = data.to_vec();
                    if mp4::avc_to_annexb(&mut buf)? {
                        let mut v = param_sets.clone();
                        v.extend_from_slice(&buf);
                        buf = v;
                        if !s.subs.is_empty() { s.subs[0] += param_sets.len() as u32; }
                        else if s.encrypted { s.subs = vec![param_sets.len() as u32, s.size as u32]; }
                    }
                    let smp = cdm::Sample { data: &buf, key_id: &crypto.kid, iv: if s.encrypted { &s.iv } else { &[] }, subsamples: &s.subs, scheme: cdm::Scheme::Cenc };
                    if let Some(f) = c.decode(Some(&smp), pts)? { out.push(f); }
                }
            }
            decoded += out.len();
            out.clear();
        }
    }
    match &mut ff {
        Some(dec) => dec.decode(None, 0, &mut out)?,
        None => while let Some(f) = c.decode(None, 0)? { out.push(f) },
    }
    decoded += out.len();
    let (cpu, wall) = (cpu_secs() - cpu0, t0.elapsed().as_secs_f64());
    println!(
        "mode={mode} samples={n} frames={decoded} wall={wall:.2}s fps={:.0} cpu={cpu:.2}s cpu_per_frame={:.2}ms cores_busy={:.2} max_rss={:.0}MiB",
        decoded as f64 / wall, cpu * 1000.0 / decoded.max(1) as f64, cpu / wall, max_rss_mib()
    );
    Ok(())
}

/// Windows: build only (PUB-REPO).
#[cfg(not(unix))]
pub fn run(_mode: &str, _frames: usize, _cdm_path: &str, _storage: &std::path::Path) -> Result<()> {
    bail!("此平台不支援")
}
