//! Test-only catalog delay: NFVIEW_INJECT_NET_DELAY=<start s>:<duration s>:<ms>:<target> (M1,
//! REQ-MSV-002).
//!
//! `target` is `catalog.netflix` or `catalog.disney`. A catalog request of that service that
//! starts in the window [start, start + duration) (seconds from `Delay::start`) waits `ms`
//! milliseconds before it goes to the service's `Source`. The delay is one wrapper around the
//! `Source` (`Delayed`); the service code is not changed. A value that does not parse prints one
//! warning and is ignored.

use crate::catalog::{Details, Episode, Home, Page, Row, RowOutcome, Season, TitleRef};
use crate::service::{NavPage, PageError, Profile, ProfileError, Res, Secret, ServiceId, Source};
use anyhow::{bail, Result};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const ENV: &str = "NFVIEW_INJECT_NET_DELAY";

/// One delay window for the catalog of one service.
#[derive(Clone, Debug, PartialEq)]
pub struct Delay {
    pub start: f64,
    pub dur: f64,
    pub wait: Duration,
    pub target: ServiceId,
}

impl Delay {
    /// True when a request that starts `elapsed` seconds after the start waits.
    pub fn hits(&self, elapsed: f64) -> bool {
        elapsed >= self.start && elapsed < self.start + self.dur
    }
}

/// `<start s>:<duration s>:<ms>:<target>`, for example `0:30:10000:catalog.disney`.
pub fn parse(s: &str) -> Result<Delay> {
    let p: Vec<&str> = s.trim().split(':').map(str::trim).collect();
    let [start, dur, ms, target] = p.as_slice() else { bail!("expected <start>:<duration>:<ms>:<target>") };
    let num = |v: &str, what: &str| -> Result<f64> {
        match v.parse::<f64>() {
            Ok(x) if x.is_finite() && x >= 0.0 => Ok(x),
            _ => bail!("bad {what} {v:?}"),
        }
    };
    let (start, dur) = (num(start, "start")?, num(dur, "duration")?);
    let Ok(ms) = ms.parse::<u64>() else { bail!("bad ms {ms:?}") };
    let target = match *target {
        "catalog.netflix" => ServiceId::Netflix,
        "catalog.disney" => ServiceId::Disney,
        x => bail!("unknown target {x:?} (catalog.netflix, catalog.disney)"),
    };
    Ok(Delay { start, dur, wait: Duration::from_millis(ms), target })
}

/// The delay of `NFVIEW_INJECT_NET_DELAY`. None without the variable, or (after one warning)
/// when it does not parse.
pub fn from_env() -> Option<Delay> {
    let v = std::env::var(ENV).ok().filter(|v| !v.trim().is_empty())?;
    match parse(&v) {
        Ok(d) => {
            eprintln!("[netdelay] catalog.{} requests from {:.1} s for {:.1} s wait {} ms", d.target.name(), d.start, d.dur, d.wait.as_millis());
            Some(d)
        }
        Err(e) => {
            eprintln!("[netdelay] warning: {ENV}={v:?} ignored: {e:#}");
            None
        }
    }
}

/// `src` of `service`, wrapped in the delay when the delay targets that service.
pub fn wrap(service: ServiceId, src: Arc<dyn Source>, delay: Option<&Delay>, t0: Instant) -> Arc<dyn Source> {
    match delay {
        Some(d) if d.target == service => Arc::new(Delayed { inner: src, delay: d.clone(), t0 }),
        _ => src,
    }
}

/// A `Source` whose requests wait in the delay window, then go to `inner`.
pub struct Delayed {
    inner: Arc<dyn Source>,
    delay: Delay,
    t0: Instant,
}

impl Delayed {
    fn gate(&self, op: &str) {
        let at = self.t0.elapsed().as_secs_f64();
        if self.delay.hits(at) {
            eprintln!("[netdelay] catalog.{} {op} waits {} ms at {at:.3}s", self.delay.target.name(), self.delay.wait.as_millis());
            std::thread::sleep(self.delay.wait);
        }
    }
}

impl Source for Delayed {
    fn home(&self, rows: usize, per_row: usize) -> Res<Home> {
        self.gate("home");
        self.inner.home(rows, per_row)
    }
    fn page_events(&self) -> crate::service::PageEvents {
        self.inner.page_events()
    }
    fn notifications(&self) -> Option<Vec<crate::catalog_pinot::Notification>> {
        self.inner.notifications()
    }
    fn update_page(&self, event: crate::service::PageEvent, rows: usize, per_row: usize) -> Res<crate::service::PageUpdate> {
        self.gate("update");
        self.inner.update_page(event, rows, per_row)
    }
    fn row_op(&self, old: &Row, from: u32, rows: usize, per_row: usize) -> Res<RowOutcome> {
        self.gate("row");
        self.inner.row_op(old, from, rows, per_row)
    }
    fn details(&self, id: &str) -> Res<Details> {
        self.gate("details");
        self.inner.details(id)
    }
    fn seasons(&self, show_id: &str) -> Res<Vec<Season>> {
        self.gate("seasons");
        self.inner.seasons(show_id)
    }
    fn episodes(&self, season_id: &str, from: u32) -> Res<Page<Episode>> {
        self.gate("episodes");
        self.inner.episodes(season_id, from)
    }
    fn search(&self, term: &str, from: u32) -> Res<Page<TitleRef>> {
        self.gate("search");
        self.inner.search(term, from)
    }
    fn continue_watching(&self) -> Res<Option<Row>> {
        self.gate("continue");
        self.inner.continue_watching()
    }
    fn after_play(&self, id: &str) {
        self.inner.after_play(id)
    }
    /// Profile calls (P2) go to `inner` at once: no delay, no log.
    fn profiles(&self) -> Result<Vec<Profile>, ProfileError> {
        self.inner.profiles()
    }
    fn switch_profile(&self, id: &str, pin: Option<Secret>) -> Result<(), ProfileError> {
        self.inner.switch_profile(id, pin)
    }
    /// No request: no delay.
    fn pages(&self) -> Vec<NavPage> {
        self.inner.pages()
    }
    /// A page is fetched as the home: delayed as it.
    fn page(&self, kind: NavPage, rows: usize, per_row: usize) -> Result<Home, PageError> {
        self.gate("page");
        self.inner.page(kind, rows, per_row)
    }
    /// A genre page of the top bar (UX-NAV-GENRE): delayed as `page`.
    fn feed(&self, kind: NavPage, rows: usize, per_row: usize) -> Result<crate::catalog::FeedPage, PageError> {
        self.gate("page");
        self.inner.feed(kind, rows, per_row)
    }
    /// A grid page of the top bar (UX-NAV-DSN-GRID) and its cards: delayed as `page`.
    fn grid(&self, kind: NavPage) -> Result<crate::disney_grid::GridPage, PageError> {
        // A page that is not a grid page is asked for again as a genre or rows page: that one
        // delays, so this one adds no delay of its own.
        let r = self.inner.grid(kind);
        if r != Err(PageError::Unsupported) {
            self.gate("page");
        }
        r
    }
    fn grid_set(&self, tab: &crate::disney_grid::GridSetRef, after: Option<&str>) -> crate::service::Res<crate::disney_grid::GridSet> {
        self.gate("page");
        self.inner.grid_set(tab, after)
    }
    /// Read in the background while a title plays: no delay.
    fn postplay(&self, id: &str) -> Option<crate::catalog::PostPlay> {
        self.inner.postplay(id)
    }
    /// A catalog request (UX-CARD): delayed as the others.
    fn current(&self, ids: &[String]) -> Res<Vec<(String, crate::catalog::CurrentEp)>> {
        self.gate("current");
        self.inner.current(ids)
    }
    /// The catalog requests after the details (UX-DETAIL-SIMILAR, DEF-TRAILER-NOID): delayed as
    /// the others (op `similars`).
    fn detail_more(&self, id: &str) -> Res<crate::catalog::DetailMore> {
        self.gate("similars");
        self.inner.detail_more(id)
    }
    /// The open card's `DetailModal` (UX-HOVERCARD-NF): delayed as `detail_more`.
    fn card_modal(&self, id: &str) -> Res<Option<crate::catalog::DetailModal>> {
        self.gate("similars");
        self.inner.card_modal(id)
    }
    /// The person and genre pages (UX-DETAIL-LINKS): delayed as `page`.
    fn person(&self, id: u64) -> Result<crate::catalog::PersonPage, PageError> {
        self.gate("page");
        self.inner.person(id)
    }
    fn genre(&self, id: u64, rows: usize, per_row: usize) -> Result<crate::catalog::GenrePage, PageError> {
        self.gate("page");
        self.inner.genre(id, rows, per_row)
    }
    fn genre_more(&self, more: &crate::catalog::GenreMore, rows: usize, per_row: usize) -> Result<crate::catalog::GenrePage, PageError> {
        self.gate("page");
        self.inner.genre_more(more, rows, per_row)
    }
    /// No request: no delay.
    fn list_supported(&self) -> bool {
        self.inner.list_supported()
    }
    /// A catalog request (UX-MYLIST-NF): delayed as the others (op `list`).
    fn set_in_list(&self, id: &str, add: bool) -> Res<bool> {
        self.gate("list");
        self.inner.set_in_list(id, add)
    }
    /// No request: no delay.
    fn remind_supported(&self) -> bool {
        self.inner.remind_supported()
    }
    /// A catalog request (UX-REMIND): delayed as the others (op `list`).
    fn set_reminder(&self, id: &str, add: bool) -> Res<crate::service::Reminder> {
        self.gate("list");
        self.inner.set_reminder(id, add)
    }
    /// No request: no delay.
    fn thumb_supported(&self) -> bool {
        self.inner.thumb_supported()
    }
    /// A catalog request (UX-RATING-NF): delayed as the others (op `thumb`).
    fn set_thumb(&self, id: &str, up: bool) -> Res<bool> {
        self.gate("thumb");
        self.inner.set_thumb(id, up)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::CatalogError;

    #[test]
    fn parse_formats() {
        let d = parse("0:30:10000:catalog.disney").unwrap();
        assert_eq!(d, Delay { start: 0.0, dur: 30.0, wait: Duration::from_millis(10_000), target: ServiceId::Disney });
        let d = parse(" 1.5 : 2 : 0 : catalog.netflix ").unwrap();
        assert_eq!(d, Delay { start: 1.5, dur: 2.0, wait: Duration::ZERO, target: ServiceId::Netflix });
    }

    #[test]
    fn parse_errors() {
        for bad in [
            "",
            "0:30:10000",
            "0:30:10000:catalog.disney:x",
            "a:30:10000:catalog.disney",
            "0:b:10000:catalog.disney",
            "0:30:-1:catalog.disney",
            "0:30:1.5:catalog.disney",
            "-1:30:10:catalog.disney",
            "inf:30:10:catalog.disney",
            "NaN:30:10:catalog.disney",
            "0:30:10:catalog",
            "0:30:10:disney",
            "0:30:10:catalog.hulu",
            "0:30:10:media",
        ] {
            assert!(parse(bad).is_err(), "{bad:?} should not parse");
        }
    }

    #[test]
    fn window() {
        let d = parse("2:3:1:catalog.netflix").unwrap();
        assert!(!d.hits(1.999));
        assert!(d.hits(2.0));
        assert!(d.hits(4.999));
        assert!(!d.hits(5.0));
    }

    struct Fixed;
    impl Source for Fixed {
        fn home(&self, _: usize, _: usize) -> Res<Home> {
            Ok(Home { generation: 7, rows: Vec::new(), billboard: None })
        }
        fn row_op(&self, _: &Row, _: u32, _: usize, _: usize) -> Res<RowOutcome> {
            Err(CatalogError::StaleRow)
        }
        fn details(&self, id: &str) -> Res<Details> {
            Err(CatalogError::Api(id.into()))
        }
        fn seasons(&self, _: &str) -> Res<Vec<Season>> {
            Ok(Vec::new())
        }
        fn episodes(&self, _: &str, _: u32) -> Res<Page<Episode>> {
            Ok(Page { items: Vec::new(), next: None })
        }
        fn search(&self, _: &str, _: u32) -> Res<Page<TitleRef>> {
            Ok(Page { items: Vec::new(), next: Some(3) })
        }
        fn continue_watching(&self) -> Res<Option<Row>> {
            Ok(None)
        }
        fn pages(&self) -> Vec<NavPage> {
            vec![NavPage::Shows]
        }
        fn page(&self, kind: NavPage, _: usize, _: usize) -> Result<Home, PageError> {
            if kind == NavPage::Shows { Ok(Home { generation: 8, rows: Vec::new(), billboard: None }) } else { Err(PageError::Unsupported) }
        }
        fn postplay(&self, id: &str) -> Option<crate::catalog::PostPlay> {
            (id == "81697779").then(|| crate::catalog::PostPlay { next_id: "81697780".into(), next_start_ms: 5922, end_ms: Some(3_653_900) })
        }
        fn current(&self, ids: &[String]) -> Res<Vec<(String, crate::catalog::CurrentEp)>> {
            Ok(ids.iter().filter(|id| *id == "7").map(|id| (id.clone(), current_ep())).collect())
        }
        fn detail_more(&self, id: &str) -> Res<crate::catalog::DetailMore> {
            Ok(more(id))
        }
        fn list_supported(&self) -> bool {
            true
        }
        fn set_in_list(&self, id: &str, add: bool) -> Res<bool> {
            if id == "7" { Ok(add) } else { Err(CatalogError::Api(id.into())) }
        }
    }

    fn more(id: &str) -> crate::catalog::DetailMore {
        crate::catalog::DetailMore { modal: None, trailer_id: (id == "7").then(|| "9".into()), similars: Ok(if id == "7" { vec![similar()] } else { Vec::new() }) }
    }

    fn similar() -> crate::catalog::Similar {
        let item = TitleRef { id: "8".into(), kind: crate::catalog::Kind::Movie, title: String::new(), poster: None, runtime_s: Some(7620), bookmark_s: None, logo: None };
        crate::catalog::Similar { item, facts: Default::default(), synopsis: None }
    }

    /// UX-DETAIL-SIMILAR, DEF-TRAILER-NOID: `detail_more` of a wrapped source is the inner value
    /// (the default empty result of the trait would hide the section and the trailer), after the
    /// wait.
    #[test]
    fn similars_passes_through() {
        let src: Arc<dyn Source> = Arc::new(Fixed);
        let d = Delay { start: 0.0, dur: 60.0, wait: Duration::from_millis(20), target: ServiceId::Netflix };
        let w = wrap(ServiceId::Netflix, src, Some(&d), Instant::now());
        let at = Instant::now();
        assert_eq!(w.detail_more("7"), Ok(more("7")));
        assert!(at.elapsed() >= Duration::from_millis(20));
        assert_eq!(w.detail_more("1"), Ok(more("1")));
    }

    /// UX-MYLIST-NF: `list_supported` and `set_in_list` of a wrapped source are the inner values
    /// (the defaults would hide the button); `set_in_list` waits, `list_supported` does not.
    #[test]
    fn list_passes_through() {
        let src: Arc<dyn Source> = Arc::new(Fixed);
        let d = Delay { start: 0.0, dur: 60.0, wait: Duration::from_millis(20), target: ServiceId::Netflix };
        let w = wrap(ServiceId::Netflix, src, Some(&d), Instant::now());
        let at = Instant::now();
        assert!(w.list_supported());
        assert!(at.elapsed() < Duration::from_millis(20));
        assert_eq!(w.set_in_list("7", true), Ok(true));
        assert!(at.elapsed() >= Duration::from_millis(20));
        assert_eq!(w.set_in_list("7", false), Ok(false));
        assert_eq!(w.set_in_list("1", true), Err(CatalogError::Api("1".into())));
    }

    fn current_ep() -> crate::catalog::CurrentEp {
        crate::catalog::CurrentEp { id: "71".into(), season: Some(2), number: Some(4), title: "E".into(), runtime_s: Some(3540), bookmark_s: Some(1140) }
    }

    /// UX-CARD (lead decision 112 point 3): `current` of a wrapped source is the inner value
    /// (the default empty result of the trait would hide the card progress).
    #[test]
    fn current_passes_through() {
        let src: Arc<dyn Source> = Arc::new(Fixed);
        let d = Delay { start: 0.0, dur: 60.0, wait: Duration::from_millis(20), target: ServiceId::Netflix };
        let w = wrap(ServiceId::Netflix, src, Some(&d), Instant::now());
        assert_eq!(w.current(&["7".into(), "8".into()]), Ok(vec![("7".to_string(), current_ep())]));
    }

    /// DEF-NEXT-START-POS: `postplay` of a wrapped source is the inner value, with no wait
    /// (the default `None` of the trait would start the next episode at 0).
    #[test]
    fn postplay_passes_through() {
        let src: Arc<dyn Source> = Arc::new(Fixed);
        let d = Delay { start: 0.0, dur: 60.0, wait: Duration::from_millis(500), target: ServiceId::Netflix };
        let w = wrap(ServiceId::Netflix, src, Some(&d), Instant::now());
        let at = Instant::now();
        let p = w.postplay("81697779").expect("inner postplay");
        assert_eq!((p.next_id.as_str(), p.next_start_ms, p.end_ms), ("81697780", 5922, Some(3_653_900)));
        assert_eq!(w.postplay("1"), None);
        assert!(at.elapsed() < Duration::from_millis(500));
    }

    /// UX-NAV-DSN: `pages` passes through with no wait; `page` waits as the home.
    #[test]
    fn page_calls_pass_through() {
        let src: Arc<dyn Source> = Arc::new(Fixed);
        let d = Delay { start: 0.0, dur: 60.0, wait: Duration::from_millis(150), target: ServiceId::Disney };
        let w = wrap(ServiceId::Disney, src, Some(&d), Instant::now());
        let at = Instant::now();
        assert_eq!(w.pages(), [NavPage::Shows]);
        assert!(at.elapsed() < Duration::from_millis(150));
        assert_eq!(w.page(NavPage::Shows, 1, 1).unwrap().generation, 8);
        assert!(at.elapsed() >= Duration::from_millis(150));
        assert_eq!(w.page(NavPage::New, 1, 1), Err(PageError::Unsupported));
    }

    #[test]
    fn wrap_only_the_target_and_only_in_the_window() {
        let src: Arc<dyn Source> = Arc::new(Fixed);
        let d = Delay { start: 0.0, dur: 60.0, wait: Duration::from_millis(150), target: ServiceId::Disney };
        let t0 = Instant::now();
        // Another service: the same source, no wait.
        let n = wrap(ServiceId::Netflix, src.clone(), Some(&d), t0);
        assert!(Arc::ptr_eq(&n, &src));
        assert!(Arc::ptr_eq(&wrap(ServiceId::Disney, src.clone(), None, t0), &src));
        // The target: waits, then gives the inner result.
        let w = wrap(ServiceId::Disney, src.clone(), Some(&d), t0);
        let at = Instant::now();
        assert_eq!(w.home(1, 1).unwrap().generation, 7);
        assert!(at.elapsed() >= Duration::from_millis(150));
        assert_eq!(w.search("x", 0).unwrap().next, Some(3));
        // After the window: no wait.
        let late = Delay { start: 0.0, dur: 0.0, ..d };
        let w = wrap(ServiceId::Disney, src, Some(&late), t0);
        let at = Instant::now();
        assert!(matches!(w.details("x"), Err(CatalogError::Api(m)) if m == "x"));
        assert!(at.elapsed() < Duration::from_millis(150));
    }

    /// P2: the profile calls of a wrapped source give the results of the inner source.
    #[test]
    fn profile_calls_pass_through() {
        struct WithProfiles;
        impl Source for WithProfiles {
            fn home(&self, a: usize, b: usize) -> Res<Home> {
                Fixed.home(a, b)
            }
            fn row_op(&self, old: &Row, from: u32, a: usize, b: usize) -> Res<RowOutcome> {
                Fixed.row_op(old, from, a, b)
            }
            fn details(&self, id: &str) -> Res<Details> {
                Fixed.details(id)
            }
            fn seasons(&self, id: &str) -> Res<Vec<Season>> {
                Fixed.seasons(id)
            }
            fn episodes(&self, id: &str, from: u32) -> Res<Page<Episode>> {
                Fixed.episodes(id, from)
            }
            fn search(&self, t: &str, from: u32) -> Res<Page<TitleRef>> {
                Fixed.search(t, from)
            }
            fn continue_watching(&self) -> Res<Option<Row>> {
                Fixed.continue_watching()
            }
            fn profiles(&self) -> Result<Vec<Profile>, ProfileError> {
                Ok(vec![Profile { id: "P1".into(), name: "A".into(), kids: false, pin: true, avatar: None }])
            }
            fn switch_profile(&self, id: &str, pin: Option<Secret>) -> Result<(), ProfileError> {
                match (id, pin.as_ref().map(|p| p.expose() == "1")) {
                    ("P1", Some(true)) => Ok(()),
                    ("P1", _) => Err(ProfileError::WrongPin),
                    _ => Err(ProfileError::Unsupported),
                }
            }
        }
        let inner: Arc<dyn Source> = Arc::new(WithProfiles);
        let d = Delay { start: 0.0, dur: 60.0, wait: Duration::from_millis(500), target: ServiceId::Netflix };
        let w = wrap(ServiceId::Netflix, inner.clone(), Some(&d), Instant::now());
        assert!(!Arc::ptr_eq(&w, &inner));
        let at = Instant::now();
        assert_eq!(w.profiles(), inner.profiles());
        assert_eq!(w.switch_profile("P1", Some(Secret::new("1".into()))), Ok(()));
        assert_eq!(w.switch_profile("P1", Some(Secret::new("2".into()))), Err(ProfileError::WrongPin));
        assert_eq!(w.switch_profile("P1", None), inner.switch_profile("P1", None));
        assert_eq!(w.switch_profile("P9", None), Err(ProfileError::Unsupported));
        assert!(at.elapsed() < Duration::from_millis(500), "no delay on profile calls");
        // The default of a source without profiles is kept.
        let plain = wrap(ServiceId::Netflix, Arc::new(Fixed), Some(&d), Instant::now());
        assert_eq!(plain.profiles(), Err(ProfileError::Unsupported));
    }
}
