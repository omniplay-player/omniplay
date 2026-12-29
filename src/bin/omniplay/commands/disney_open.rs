//! Disney+ playback start shared by `play` and `browse` (M3, REQ-MSV-020): the account
//! (`connect`), the steps of `disney_play::open_with` with the playback screen settings and the
//! progress link (`open`), and the messages for the user (`error`).
//! `open_test`: the public Axinom cbcs HLS test content (as `test-hls cbcs`) in place of a
//! Disney+ title, for `browse --fake` (no Disney+ request).

use super::play::user_error;
use anyhow::{anyhow, bail, Result};
use omniplay::browse::Opened;
use omniplay::disney_auth::DisneyError;
use omniplay::disney_play::{self, Account, Net, TitleRef};
use omniplay::hls;
use omniplay::cdm::Cdm;
use omniplay::nfsource::{AudioSource, LicenseProvider, Source, Track};
use omniplay::playreport::Link;
use omniplay::testcontent::{self, HlsLicense};
use omniplay::ui::{self, SubSource, SubSrc};
use std::path::Path;
use std::sync::Arc;

/// The playlists step: master playlist URL to the chosen tracks. Tests give fixtures.
pub type Playlists = Arc<dyn Fn(&str) -> Result<hls::Title> + Send + Sync>;

/// The real playlists step: `hls::open` with the web client's resolution limit.
pub fn playlists() -> Playlists {
    Arc::new(|url| hls::open(&testcontent::agent(), url, disney_play::MAX_RESOLUTION))
}

/// The account: public login page and SDK configuration (`Account::connect`). The login data
/// file is read at each request. An error: the detail to the log, a general message; on
/// Windows its own message (`DisneyError::UnsupportedOs`).
pub fn connect(net: Arc<dyn Net>, login: &Path) -> Result<Arc<Account>> {
    let account = Account::connect(net, login).map_err(|e| match e.downcast_ref::<DisneyError>() {
        Some(DisneyError::UnsupportedOs) => e,
        _ => user_error(e, "無法連線到服務。請檢查網路後重新播放。"),
    })?;
    Ok(Arc::new(account))
}

/// Open `t` (`disney_play::open_with`: ad plan check, playback URL, playlists): the engine
/// source, the playback screen settings, and the progress reports through `Link::observer`.
/// An error is the message for the user (`error`).
pub fn open(account: &Arc<Account>, t: &TitleRef, opacity: u8, playlists: &Playlists) -> Result<Opened> {
    let o = disney_play::open_with(account, t, |url| playlists(url)).map_err(error)?;
    let audio = audio_names(&o.source);
    let cfg = config(t.id(), o.subs, audio, opacity);
    let p = o.progress.clone();
    Ok(Opened { source: o.source, cfg, link: Link::observer(Arc::new(move |s| p.observe(s))), audio_source: o.audio_source, quality: None, ads: None })
}

/// The title of a `browse` title id (`disney_play::TitleRef::from_catalog_id`, DEF-DSN-DEEPLINK):
/// a movie or show page id `entity-<id>` is `TitleRef::Page` (`getPage` first); an episode's
/// `deeplinkId` (a UUID, no prefix) is `TitleRef::Deeplink` (no `getPage`).
pub fn title_ref(id: &str) -> Option<TitleRef> {
    TitleRef::from_catalog_id(id)
}

/// `browse --fake`: the public Axinom cbcs HLS test content (`testcontent::HLS_CBCS`) with its
/// own license server, as `test-hls cbcs`. No Disney+ request; progress reports only in the
/// log (`Link::fake`). `NFVIEW_FAKE_LICENSE_ERR=disney:<kind>` works here too (`HlsLicense`).
/// `NFVIEW_FAKE_PROGRESS_DELAY_MS=<ms>`: a `disney_play::Progress` whose events take that long
/// and send nothing, ended by the license release as a Disney+ title (`FakeProgressLicense`).
pub fn open_test(id: &str, opacity: u8) -> Result<Opened> {
    let test = &testcontent::HLS_CBCS;
    let title = hls::open(&testcontent::agent(), test.master, disney_play::MAX_RESOLUTION).map_err(|e| user_error(e, "無法開始播放。請檢查網路後重新播放。"))?;
    if title.protection == hls::Protection::Clear || title.pssh.is_empty() {
        bail!("這部片沒有可用的加密資訊，目前不支援，已停止播放。");
    }
    let sel = &title.selection;
    let lang = |r: &hls::Rendition| r.lang.clone().unwrap_or_else(|| r.name.clone());
    let audio: Vec<AudioSource> = sel.audio.iter().filter_map(|r| Some(AudioSource { lang: lang(r), name: lang(r), track: Track { url: r.uri.clone()?, sidx: None } })).collect();
    let subs = sel.subtitles.iter().filter_map(|r| Some((lang(r), r.forced, r.uri.clone()?))).collect();
    let license = HlsLicense { test, raw_cert: false };
    let (license, link): (Box<dyn LicenseProvider>, Link) = match disney_play::fake_progress_delay() {
        Some(d) => {
            eprintln!("[browse] fake progress events of {} ms", d.as_millis());
            let send: disney_play::EventSender = Arc::new(move |_| {
                std::thread::sleep(d);
                Ok(())
            });
            let progress = disney_play::Progress::new(send, disney_play::new_uuid(), id.to_string());
            let p = progress.clone();
            (Box::new(FakeProgressLicense { inner: license, progress }), Link::observer(Arc::new(move |s| p.observe(s))))
        }
        None => (Box::new(license), Link::fake()),
    };
    let source = Source { name: test.name.into(), video: Track { url: sel.video.uri.clone(), sidx: None }, video_alternates: Vec::new(), audio, pssh: title.pssh.clone(), license };
    let mut cfg = config(id, subs, audio_names(&source), opacity);
    cfg.title = format!("omniplay browse {id}");
    cfg.test_content = true;
    Ok(Opened { source, cfg, link, audio_source: None, quality: None, ads: None })
}

/// The test content's license with the progress reports of `NFVIEW_FAKE_PROGRESS_DELAY_MS`:
/// `release` ends them first, as `disney_play::DisneyLicense`.
struct FakeProgressLicense {
    inner: HlsLicense,
    progress: Arc<disney_play::Progress>,
}

impl LicenseProvider for FakeProgressLicense {
    fn license(&mut self, c: &mut Cdm, pssh: &[u8]) -> Result<()> {
        self.inner.license(c, pssh)
    }

    fn release(&mut self) -> bool {
        self.progress.end();
        self.inner.release()
    }
}

fn audio_names(source: &Source) -> Vec<String> {
    source.audio.iter().map(|a| a.name.clone()).collect()
}

/// A `disney_play` error before the window: a `PlayError` or a message of the playlist check
/// as it is (written for the user); anything else is logged, and the user gets a general message.
pub fn error(e: anyhow::Error) -> anyhow::Error {
    if let Some(p) = e.downcast_ref::<disney_play::PlayError>() {
        eprintln!("[play] {p:?}");
        // The type stays: `browse` opens the re-login screen for `PlayError::Auth`.
        return anyhow::Error::new(p.clone());
    }
    let msg = format!("{e:#}");
    if msg.starts_with("這部片") {
        return anyhow!("{msg}");
    }
    user_error(e, "無法開始播放。請檢查網路後重新播放。")
}

/// Playback screen settings of a Disney+ title. The HLS subtitle playlists are read in the
/// ui's background thread, as `test-hls`. No bar title: `disney_play::open` reads no title
/// name, season or episode (REQ-UX-020: none shown); `browse` sets it from the catalog.
pub fn config(id: &str, subs: Vec<(String, bool, String)>, audio: Vec<String>, opacity: u8) -> ui::Config {
    let list = move || -> Vec<SubSource> {
        let agent = testcontent::agent();
        let mut out = Vec::new();
        for (lang, forced, url) in subs {
            match hls::subtitle_segments(&agent, &url) {
                Ok(segs) => out.push(SubSource { name: lang.clone(), lang, forced, kind: omniplay::player_next::SubKind::Regular, src: SubSrc::Segments(segs) }),
                Err(e) => eprintln!("[play] warning: subtitle playlist {lang} not read ({})", omniplay::seek_index::redact_queries(&format!("{e:#}"))),
            }
        }
        out
    };
    ui::Config {
        title: format!("omniplay play {id}"),
        bar_title: ui::BarTitle::default(),
        subs: Vec::new(),
        subs_later: Some(Box::new(list)),
        sub_lang: ui::sub_lang(),
        sub_memory: None,
        audio,
        sub_bg_opacity: opacity,
        test_content: false,
        exit_on_error: false,
        episodes: None,
        intro: None,
        recap: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_refs_of_catalog_ids() {
        let t = title_ref("entity-00000000-0000-4000-8000-000000000001").unwrap();
        assert_eq!(t, TitleRef::Page("entity-00000000-0000-4000-8000-000000000001".into()));
        let t = title_ref("entity-abc_12").unwrap();
        assert_eq!(t, TitleRef::Page("entity-abc_12".into()));
        // DEF-DSN-DEEPLINK: an episode's deeplinkId plays without getPage.
        let t = title_ref("00000000-0000-4000-8000-0000000000e1").unwrap();
        assert_eq!(t, TitleRef::Deeplink("00000000-0000-4000-8000-0000000000e1".into()));
        for bad in ["", "entity-", "entity-a&b=c", "entity-a/b", "81034", "season-1"] {
            assert!(title_ref(bad).is_none(), "{bad}");
        }
    }

    /// DEF-DSN-WIN-ENTRY: the message of the screen, and no request (the public login page too).
    #[cfg(windows)]
    #[test]
    fn windows_connect_sends_nothing() {
        struct NoNet;
        impl Net for NoNet {
            fn send(&self, _: &disney_play::Request) -> Result<(u16, Vec<u8>)> {
                panic!("a request on Windows")
            }
        }
        let e = connect(Arc::new(NoNet), Path::new("no-such-login.json")).err().unwrap();
        assert_eq!(e.to_string(), "Windows 版還不支援 Disney+");
    }

    #[test]
    fn errors_for_the_user() {
        // DEF-NF-205000: the same text, and the type is kept (also under a context).
        let e = error(anyhow::Error::from(disney_play::PlayError::Auth).context("step"));
        assert_eq!(format!("{e:#}"), format!("{}", disney_play::PlayError::Auth));
        assert_eq!(e.downcast_ref::<disney_play::PlayError>(), Some(&disney_play::PlayError::Auth));
        let e = error(disney_play::PlayError::Quota.into());
        assert_eq!(e.to_string(), disney_play::PlayError::Quota.to_string());
        let e = error(anyhow!("這部片的加密方式不支援（x），已停止播放。"));
        assert!(e.to_string().starts_with("這部片"));
        let e = error(anyhow!("Disney+ getDeeplink: no playback action"));
        assert_eq!(e.to_string(), "無法開始播放。請檢查網路後重新播放。");
    }
}
