//! nfpoc: development-only POC commands (not installed by a release).

use omniplay::{bench, cdm, mp4, netflix, storage_dir, DEFAULT_CDM};

use anyhow::{bail, Result};
use base64::Engine;
use std::io::Read;


// Public Widevine test content (Shaka demo assets) and its no-auth license proxy.
const TEST_PSSH: &str =
    "AAAAPnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAAB4iFnNoYWthX2NlYzJmNjRhYTc4OTBhMTFI49yVmwY=";
const TEST_LICENSE_URL: &str = "https://cwip-shaka-proxy.appspot.com/no_auth";


fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn test_license() -> Result<()> {
    let mut c = cdm::Cdm::load(DEFAULT_CDM, &storage_dir())?;
    println!("CDM initialized");
    let pssh = base64::engine::general_purpose::STANDARD.decode(TEST_PSSH)?;
    let challenge = c.license_challenge(&pssh)?;
    println!("challenge: {} bytes", challenge.len());
    let resp = ureq::post(TEST_LICENSE_URL)
        .set("Content-Type", "application/octet-stream")
        .send_bytes(&challenge)?;
    let mut license = Vec::new();
    resp.into_reader().read_to_end(&mut license)?;
    println!("license: {} bytes", license.len());
    c.update(&license)?;
    let keys = c.keys();
    for (kid, status) in &keys {
        println!("key {} status {}", hex(kid), if *status == cdm::KEY_USABLE { "usable".into() } else { status.to_string() });
    }
    if !keys.iter().any(|(_, s)| *s == cdm::KEY_USABLE) {
        bail!("no usable key");
    }
    Ok(())
}

fn shaka_license(c: &mut cdm::Cdm) -> Result<()> {
    let pssh = base64::engine::general_purpose::STANDARD.decode(TEST_PSSH)?;
    let challenge = c.license_challenge(&pssh)?;
    let resp = ureq::post(TEST_LICENSE_URL)
        .set("Content-Type", "application/octet-stream")
        .send_bytes(&challenge)?;
    let mut license = Vec::new();
    resp.into_reader().read_to_end(&mut license)?;
    c.update(&license)
}

/// Decrypt a local test file (public test content) and count failures; output discarded.
fn test_decrypt(path: &str) -> Result<()> {
    let mut c = cdm::Cdm::load(DEFAULT_CDM, &storage_dir())?;
    shaka_license(&mut c)?;
    let mut f = std::io::BufReader::new(std::fs::File::open(path)?);
    let (mut ok, mut fail, mut idx) = (0, 0, 0usize);
    let mut out = Vec::new();
    mp4::process_stream(
        &mut f,
        &mut |s| {
            idx += 1;
            let scheme = cdm::Scheme::Cenc;
            let r = c.decrypt(&cdm::Sample { data: s.data, key_id: s.kid, iv: s.iv, subsamples: s.subs, scheme }, 0, &mut out);
            match r {
                Ok(()) => ok += 1,
                Err(e) => { fail += 1; if fail <= 5 { eprintln!("sample {idx}: {e} len={} subs={:?}", s.data.len(), s.subs); } }
            }
            Ok(s.data.to_vec())
        },
        &mut |_| Ok(()),
    )?;
    println!("ok {ok} fail {fail}");
    Ok(())
}

const USAGE: &str = "usage: nfpoc test-license | test-decrypt <file> | probe <title-id|watch-url> | bench [cdm|ffmpeg|ffmpeg1] [frames]";

fn main() -> Result<()> {
    // REQ-CLI-060: nfpoc uses new or old directories as found and never moves them.
    omniplay::migrate::lookup_only();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match (args.first().map(String::as_str), args.get(1)) {
        (Some("test-license"), _) => test_license(),
        (Some("test-decrypt"), Some(path)) => test_decrypt(path),
        (Some("probe"), Some(title)) => netflix::probe(title, DEFAULT_CDM, storage_dir()),
        (Some("bench"), _) => bench::run(
            args.get(1).map(String::as_str).unwrap_or("cdm"),
            args.get(2).and_then(|n| n.parse().ok()).unwrap_or(3000),
            DEFAULT_CDM,
            &storage_dir(),
        ),
        _ => bail!(USAGE),
    }
}
