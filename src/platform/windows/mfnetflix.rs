//! The real steps of the Netflix probe (X1-WIN-T3P-PROBE, REQ-XPL-033), Windows only: the site
//! page, the MSL handshake, the manifest, 1 license request, 60 s of playback through the
//! player of `mfplay` (path B), the release. The order and the log are in [`super::nfprobe`].
//!
//! Hard limits (REQ-XPL-032, REQ-XPL-022): the encrypted segments go to the system's MSE as
//! they come; the challenge and the license are opaque bytes, never written or logged. No
//! cookie, token, stream URL or ESN in the log. A second key message is not sent.

use super::mfdash::{self, Level};
use super::mfplay::{self, Media, Out, Player, Sink};
use super::nfprobe::{self, Challenge, Config, Steps};
use crate::msl::{self, Cookies, Msl, Site, SiteError};
use crate::seek_index::{self, SegIndex};
use anyhow::{anyhow, bail, Context, Result};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Playback time with a license (REQ-XPL-033).
const PLAY: Duration = Duration::from_secs(60);
/// Nothing plays after this long: the run ends (and releases).
const NO_PLAY: Duration = Duration::from_secs(90);
/// The release waits this long for its answer: the program ends within 10 s of a `CTRL_BREAK`
/// (REQ-XPL-033 (5b)).
const RELEASE_WAIT: Duration = Duration::from_secs(8);

pub struct Netflix {
    config: Config,
    title: u64,
    level: Level,
    session: Option<Session>,
}

/// What [`Netflix::prepare`] leaves for the later steps.
struct Session {
    msl: Msl,
    player: Player,
    license_href: String,
    xid: String,
    sid: String,
}

/// What the release needs.
pub struct Link {
    href: String,
    sid: String,
}

/// One stream to feed to the engine.
pub(super) struct Stream {
    pub(super) url: String,
    pub(super) init: Vec<u8>,
    pub(super) index: SegIndex,
}

impl Stream {
    pub(super) fn load(agent: &ureq::Agent, url: &str, sidx: Option<(u64, u32)>) -> Result<Stream> {
        let (init, index) = seek_index::load(agent, url, sidx)?;
        Ok(Stream { url: url.to_string(), init, index })
    }

    /// Append the init segment and the fragments of the first [`PLAY`] (+1), on a thread.
    fn download(self, agent: ureq::Agent, idx: usize, sink: Sink) {
        std::thread::spawn(move || {
            if !sink.segment(idx, Some(self.init)) {
                return;
            }
            let n = (self.index.locate(PLAY.as_secs_f64()) + 2).min(self.index.fragments.len());
            for i in 0..n {
                let mut b = Vec::new();
                let r = seek_index::open_fragment(&agent, &self.url, &self.index, i, 0)
                    .and_then(|mut r| r.read_to_end(&mut b).map_err(|e| anyhow!("{}", seek_index::read_error(&e))));
                if let Err(e) = r {
                    sink.fail(format!("fragment {i} of track {idx}: {e:#}"));
                    return;
                }
                if !sink.segment(idx, Some(b)) {
                    return;
                }
            }
            sink.segment(idx, None);
        });
    }
}

/// `avc1.PPCCLL` from the `avcC` box of an H.264 init segment.
pub(super) fn avc_codec(init: &[u8]) -> Result<String> {
    let at = init.windows(4).position(|w| w == b"avcC").context("no avcC in the video init segment")?;
    let b = init.get(at + 5..at + 8).context("short avcC")?;
    Ok(format!("avc1.{:02X}{:02X}{:02X}", b[0], b[1], b[2]))
}

/// The `cenc` init data: the PlayReady `pssh` of the init segment, else the manifest's
/// `drmHeader` (a `pssh` box, or a PlayReady Object).
pub(super) fn init_data(init: &[u8], header: &[u8]) -> Result<Vec<u8>> {
    if let Some(p) = mfdash::playready_pssh(init).or_else(|| mfdash::playready_pssh(header)) {
        return Ok(p);
    }
    if header.is_empty() || header.get(4..8) == Some(b"pssh") {
        bail!("no PlayReady pssh in the init segment or the manifest");
    }
    Ok(mfdash::pssh_from_pro(header))
}

impl Netflix {
    pub fn new(config: Config, title: u64, level: Level) -> Netflix {
        Netflix { config, title, level, session: None }
    }

    fn session(&mut self) -> Result<&mut Session> {
        self.session.as_mut().context("no session")
    }
}

impl Steps for Netflix {
    type Link = Link;

    /// An empty challenge: `stop` was set.
    fn prepare(&mut self, stop: &AtomicBool) -> Result<Vec<u8>> {
        let stopped = || stop.load(Ordering::SeqCst);
        let client = self.config.client.clone();
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(msl::HTTP_CONNECT_TIMEOUT)
            .timeout_read(msl::HTTP_READ_TIMEOUT)
            .user_agent(&client.user_agent)
            .build();
        mfplay::startup()?;
        let cookies = Cookies::load()?;
        let site = Site::fetch_as(&agent, msl::BROWSE_URL, &cookies, &client.user_agent).map_err(|e| match e {
            SiteError::NotLoggedIn(m) => anyhow!("not logged in: {m}"),
            e => anyhow!("{e}"),
        })?;
        // The ESN of the requests starts as the site says (REQ-XPL-025); it has to be the one
        // of the config. Only its first 2 parts are printed.
        let prefix: String = site.esn.split('-').take(2).flat_map(|p| [p, "-"]).collect();
        if prefix != self.config.esn_prefix {
            bail!("the site's ESN prefix {prefix:?} is not esnPrefix of the config");
        }
        if stopped() {
            return Ok(Vec::new());
        }
        let mut msl = Msl::handshake_as(cookies, msl::shared(site), client)?;
        msl.keep_license_error_body();
        if stopped() {
            return Ok(Vec::new());
        }
        let m = msl.manifest_unchallenged(self.title).context("manifest request")?;
        eprintln!("[mfplay] manifest ok: movieId {} duration {} ms", m["movieId"], m["duration"]);
        let license_href = m["links"]["license"]["href"].as_str().context("manifest has no license link")?.to_string();
        let t = crate::nfsource::from_manifest(&m, Some(mfdash::MAX_HEIGHT))?;
        let audio = &t.audio[t.default_audio];
        eprintln!("[mfplay] video {} {}x{} | audio {} {}", t.video.stream.profile, t.video.width, t.video.height, audio.lang, audio.stream.profile);
        let video = Stream::load(&agent, &t.video.stream.url, t.video.stream.sidx).context("video index")?;
        let audio = Stream::load(&agent, &audio.stream.url, audio.stream.sidx).context("audio index")?;
        let pssh = init_data(&video.init, &crate::netflix::title_pssh(&m))?;
        let media = Media {
            video: format!("video/mp4; codecs=\"{}\"", avc_codec(&video.init)?),
            // The config's audio profiles are HE-AAC (`from_manifest` takes only those).
            audio: Some("audio/mp4; codecs=\"mp4a.40.5\"".to_string()),
            width: t.video.width,
            height: t.video.height,
            duration: t.duration_ms as f64 / 1000.0,
        };
        if stopped() {
            return Ok(Vec::new());
        }
        let (keys, _) = mfplay::media_keys(&[self.level], &media)?;
        let mut player = Player::new(keys, media, Some(&pssh), "omniplay mfprobe")?;
        video.download(agent.clone(), 0, player.sink());
        audio.download(agent, 1, player.sink());
        let start = Instant::now();
        let message = loop {
            if stopped() {
                return Ok(Vec::new());
            }
            match player.step()? {
                Out::Challenge(m, kind) => {
                    // Before the 1 license request: another type (individualization) ends here.
                    nfprobe::license_request_only(kind)?;
                    break m;
                }
                Out::Closed => bail!("window closed before the key message"),
                _ => {}
            }
            if start.elapsed() > Duration::from_secs(30) {
                bail!("no key message");
            }
        };
        let challenge = match self.config.challenge {
            Challenge::Message => message,
            Challenge::Soap => mfdash::license_request(&message)?.0,
        };
        let sid = player.session_id()?;
        self.session = Some(Session { msl, player, license_href, xid: msl::new_xid(), sid });
        Ok(challenge)
    }

    fn license(&mut self, challenge: &[u8]) -> Result<(Vec<u8>, Option<Link>)> {
        let s = self.session()?;
        let (license, href) = s.msl.license(&s.license_href, challenge, &s.sid, &s.xid)?;
        Ok((license, href.map(|href| Link { href, sid: s.sid.clone() })))
    }

    fn apply(&mut self, license: &[u8]) -> Result<()> {
        self.session()?.player.update(license).map_err(|code| anyhow!("key update failed code={code}"))
    }

    fn play(&mut self, stop: &AtomicBool) -> Result<()> {
        let player = &mut self.session()?.player;
        let start = Instant::now();
        loop {
            if stop.load(Ordering::SeqCst) {
                eprintln!("[mfplay] interrupted");
                return Ok(());
            }
            match player.step()? {
                Out::Closed => return Ok(()),
                Out::Challenge(..) => eprintln!("[mfplay] another key message: not sent (1 request only)"),
                _ => {}
            }
            if player.played().is_some_and(|p| p >= PLAY) {
                eprintln!("[mfplay] {} s done", PLAY.as_secs());
                return Ok(());
            }
            if player.played().is_none() && start.elapsed() > NO_PLAY {
                bail!("no playback");
            }
        }
    }

    fn release(&mut self, link: &Link) -> Result<()> {
        let s = self.session()?;
        s.msl.limit_requests(RELEASE_WAIT);
        s.msl.release(&link.href, &link.sid, &s.xid)
    }
}
