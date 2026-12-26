//! Multi-service identifiers: ServiceId, TitleKey (TD-MULTISRC, docs/multiservice/plan.md section 4).
//!
//! - `ServiceId`: the streaming service a title comes from: Netflix, Disney+ (M1), Apple TV. The order of
//!   the variants is the order of the home page sections (REQ-MSV-002).
//! - `TitleKey`: a title (or a season) of one service. The id is the service's own id as a
//!   string. Netflix ids are `u64` in the catalog; they become strings only at the `Source`
//!   boundary (`TitleKey::netflix`, `netflix_id`).
//! - `Source`: the catalog calls the browse pages use. Each service has one. Ids in the calls
//!   are the service's own ids (`TitleKey::id`); the data types are those of `catalog`.
//! - `Profile`, `ProfileError`, `Secret`: profile selection (P1, docs/multiservice/plan.md 8.3).
//!   A profile id never goes into a log line or an error message (REQ-PRF-017).
//! - `NavPage`, `PageError`: the top bar pages other than the home (UX-NAV-BAR, REQ-UX-060,
//!   docs/ux-flow/research-nav.md section 6).
//! - My list (UX-MYLIST, REQ-UX-007): `Source::list_supported` and `Source::set_in_list`. A
//!   service without them shows no 我的清單 button.
//! - Reminder (UX-REMIND, REQ-UX-082): `Source::remind_supported` and `Source::set_reminder`. A
//!   service without them shows no 提醒我 bell.

use crate::catalog::{CatalogError, Details, Episode, Home, Page, Row, RowOutcome, Season, TitleRef};

pub type Res<T> = Result<T, CatalogError>;

/// A page event of the home that the service decides on (REQ-UX-089, lead decision 164).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageEvent {
    /// The user left the player (`PinotExitPlayerEventListener`): `UpdatePage`.
    ExitPlayer,
    /// The page's timeout came (`PinotTimeoutEventListener`): the whole page is read again.
    Timeout,
}

impl PageEvent {
    /// The name in the log lines `page update event=<name>` and `page refresh event=<name>`.
    pub fn name(self) -> &'static str {
        match self {
            PageEvent::ExitPlayer => "exit-player",
            PageEvent::Timeout => "timeout",
        }
    }
}

/// The events the home data of a service has now (`Source::page_events`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageEvents {
    /// The home data has an exit-player event with an action.
    pub exit_player: bool,
    /// Time to the earliest timeout event in the future. None: no such event.
    pub timeout_in: Option<std::time::Duration>,
}

/// The result of `Source::update_page`.
#[derive(Debug)]
pub enum PageUpdate {
    /// The service gave no new page: nothing changes.
    Unchanged,
    /// New rows for some rows of the home (same list ids); the other rows stay.
    Modified(Home),
    /// The page was read again: all rows.
    Reloaded(Home),
}

/// The error of the default `Source::set_in_list` (the service has no my list).
pub const LIST_UNSUPPORTED: &str = "my list: not supported by this service";

/// The answer of `Source::set_reminder` (UX-REMIND).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reminder {
    /// The reminder is set after the call (`isInRemindMeList`).
    pub on: bool,
    /// The title is in my list after the call (`isInPlaylist`), when the answer says.
    pub in_list: Option<bool>,
}

/// The error of the default `Source::set_reminder` (the service has no reminders).
pub const REMIND_UNSUPPORTED: &str = "reminder: not supported by this service";

/// The error of the default `Source::set_thumb` (the service has no rating).
pub const THUMB_UNSUPPORTED: &str = "thumb rating: not supported by this service";

/// A streaming service.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ServiceId {
    Netflix,
    Disney,
    YouTube,
    AppleTv,
}

impl ServiceId {
    /// Lower-case name (for logs and file names; never shown in the UI as a brand).
    pub fn name(self) -> &'static str {
        match self {
            ServiceId::Netflix => "netflix",
            ServiceId::Disney => "disney",
            ServiceId::YouTube => "youtube",
            ServiceId::AppleTv => "appletv",
        }
    }

    /// Plain-text service name for the source label of a home section and for login prompts
    /// only (REQ-MSV-004, 062, lead decision 73). Drawn in the normal text colour.
    pub fn label(self) -> &'static str {
        match self {
            ServiceId::Netflix => "Netflix",
            ServiceId::Disney => "Disney+",
            ServiceId::YouTube => "YouTube",
            ServiceId::AppleTv => "Apple TV",
        }
    }
}

/// A title (or a season) of one service.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TitleKey {
    pub service: ServiceId,
    pub id: String,
}

impl TitleKey {
    pub fn new(service: ServiceId, id: impl Into<String>) -> TitleKey {
        TitleKey { service, id: id.into() }
    }

    /// A Netflix title from its catalog id.
    pub fn netflix(id: u64) -> TitleKey {
        TitleKey::new(ServiceId::Netflix, id.to_string())
    }

    /// The catalog id of a Netflix title. None for another service or an id that is not one.
    pub fn netflix_id(&self) -> Option<u64> {
        if self.service != ServiceId::Netflix {
            return None;
        }
        netflix_id(&self.id)
    }
}

/// A Netflix id string as the catalog's `u64`. Only the form `u64::to_string` gives (no sign,
/// no leading zero), so each `u64` has exactly one string.
pub fn netflix_id(id: &str) -> Option<u64> {
    let n: u64 = id.parse().ok()?;
    (n.to_string() == id).then_some(n)
}

/// One profile of a service account (REQ-PRF-030). `Debug` shows neither the id nor the name,
/// so the value can go into a log line or a panic message (REQ-PRF-017).
#[derive(Clone, PartialEq, Eq)]
pub struct Profile {
    /// The service's profile id (Netflix: `guid`).
    pub id: String,
    /// Display name, HTML entities decoded.
    pub name: String,
    pub kids: bool,
    /// The profile has a PIN: `Source::switch_profile` needs one.
    pub pin: bool,
    pub avatar: Option<String>,
}

impl std::fmt::Debug for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Profile")
            .field("id", &"<redacted>")
            .field("name", &"<redacted>")
            .field("kids", &self.kids)
            .field("pin", &self.pin)
            .field("avatar", &self.avatar.is_some())
            .finish()
    }
}

/// Why a profile call failed. Messages carry no profile id and no PIN.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileError {
    /// The service has no profiles (the default `Source` methods).
    Unsupported,
    /// The PIN was wrong (or missing for a profile with a PIN). Nothing was switched.
    WrongPin,
    /// Any other failure.
    Failed(CatalogError),
}

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProfileError::Unsupported => f.write_str("profiles: not supported by this service"),
            ProfileError::WrongPin => f.write_str("profiles: wrong PIN"),
            ProfileError::Failed(e) => write!(f, "profiles: {e}"),
        }
    }
}

impl std::error::Error for ProfileError {}

impl From<CatalogError> for ProfileError {
    fn from(e: CatalogError) -> Self {
        ProfileError::Failed(e)
    }
}

/// A top bar page other than the home (UX-NAV, REQ-UX-060). Each page is rows of titles, as the
/// home. The names are the plain Chinese names of the pages, never a service name (REQ-UX-050).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NavPage {
    Shows,
    Movies,
    New,
    My,
    Languages,
    /// The page of a genre or a trait, opened from the details page (UX-DETAIL-LINKS): the key
    /// of its view state (`Model::nav`). Not in `ALL`: no top bar item, no `Source::page`.
    Genre,
}

impl NavPage {
    pub const ALL: [NavPage; 5] = [NavPage::Shows, NavPage::Movies, NavPage::New, NavPage::My, NavPage::Languages];

    /// Lower-case name (logs, `--fake` file names).
    pub fn name(self) -> &'static str {
        match self {
            NavPage::Shows => "shows",
            NavPage::Movies => "movies",
            NavPage::New => "new",
            NavPage::My => "my",
            NavPage::Languages => "languages",
            NavPage::Genre => "genre",
        }
    }

    /// The name in the top bar.
    pub fn label(self) -> &'static str {
        match self {
            NavPage::Shows => "節目",
            NavPage::Movies => "電影",
            NavPage::New => "最新熱門",
            // The page of 我的清單 (lead decision 106 point 3, REQ-UX-060): no 我的頁面 item.
            NavPage::My => "我的清單",
            NavPage::Languages => "按照語言瀏覽",
            NavPage::Genre => "類型",
        }
    }
}

/// Why a `Source::page` call failed.
#[derive(Debug, Clone, PartialEq)]
pub enum PageError {
    /// The service does not have this page (the default `Source::page`).
    Unsupported,
    /// Any other failure.
    Failed(CatalogError),
}

impl std::fmt::Display for PageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PageError::Unsupported => f.write_str("page: not supported by this service"),
            PageError::Failed(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for PageError {}

impl From<CatalogError> for PageError {
    fn from(e: CatalogError) -> Self {
        PageError::Failed(e)
    }
}

/// A secret string (a profile PIN, REQ-PRF-033). `Debug` and `Display` print `<redacted>`.
/// Not `Clone`. On drop the bytes are overwritten with zeros.
pub struct Secret(String);

impl Secret {
    pub fn new(s: String) -> Secret {
        Secret(s)
    }

    /// An empty secret that can take `capacity` bytes without moving (no copy left behind).
    pub fn with_capacity(capacity: usize) -> Secret {
        Secret(String::with_capacity(capacity))
    }

    /// The value. Pass it only to the request that needs it.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Append to the value. Keep the total within the capacity given to `with_capacity`.
    pub fn push_str(&mut self, s: &str) {
        self.0.push_str(s);
    }

    pub fn push(&mut self, c: char) {
        self.0.push(c);
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        // SAFETY: zero bytes are valid UTF-8; the String is dropped right after.
        let bytes = unsafe { self.0.as_mut_vec() };
        for b in bytes.iter_mut() {
            // SAFETY: `b` is a valid, aligned, exclusive reference.
            unsafe { std::ptr::write_volatile(b, 0) };
        }
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<redacted>")
    }
}

impl std::fmt::Display for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<redacted>")
    }
}

/// The catalog calls the browse pages use. `catalog::Catalog` is the Netflix one.
pub trait Source: Send + Sync {
    fn home(&self, rows: usize, per_row: usize) -> Res<Home>;
    fn row_op(&self, old: &Row, from: u32, rows: usize, per_row: usize) -> Res<RowOutcome>;
    fn details(&self, id: &str) -> Res<Details>;
    fn seasons(&self, show_id: &str) -> Res<Vec<Season>>;
    fn episodes(&self, season_id: &str, from: u32) -> Res<Page<Episode>>;
    fn search(&self, term: &str, from: u32) -> Res<Page<TitleRef>>;
    fn continue_watching(&self) -> Res<Option<Row>>;
    /// After a playback of `id`: forget cached data that the playback changed.
    fn after_play(&self, _id: &str) {}
    /// The profiles of the account, in the service's display order.
    fn profiles(&self) -> Result<Vec<Profile>, ProfileError> {
        Err(ProfileError::Unsupported)
    }
    /// Make `id` the profile of all later calls (catalog and playback). `pin` is needed for a
    /// profile with a PIN; it is sent only to the PIN check and dropped (zeroed) after it.
    fn switch_profile(&self, _id: &str, _pin: Option<Secret>) -> Result<(), ProfileError> {
        Err(ProfileError::Unsupported)
    }
    /// The top bar pages this service has (UX-NAV-BAR). Sends no request: the top bar shows a
    /// page when one service has it. Default: none.
    fn pages(&self) -> Vec<NavPage> {
        Vec::new()
    }
    /// The rows of top bar page `kind`, as `home` gives the home: asked for only when the user
    /// opens the page. Rows of the page go to `row_op` as home rows do. Default: `Unsupported`.
    fn page(&self, _kind: NavPage, _rows: usize, _per_row: usize) -> Result<Home, PageError> {
        Err(PageError::Unsupported)
    }
    /// The page `kind` as a genre page (UX-NAV-GENRE, REQ-UX-060 (1)): its first rows and the
    /// billboard, where the next rows are, and the genres of its 類型 menu. Tried before `page`
    /// when the user opens the page; `Unsupported` (the default): `page` gives the rows. A
    /// wrapper of another `Source` must pass this on.
    fn feed(&self, _kind: NavPage, _rows: usize, _per_row: usize) -> Result<crate::catalog::FeedPage, PageError> {
        Err(PageError::Unsupported)
    }
    /// The page `kind` as a grid page with tabs (UX-NAV-DSN-GRID, REQ-UX-090): the tabs, not
    /// their cards. Tried before `feed` when the user opens the page; `Unsupported` (the
    /// default): `feed` or `page` gives it. A wrapper of another `Source` must pass this on.
    fn grid(&self, _kind: NavPage) -> Result<crate::disney_grid::GridPage, PageError> {
        Err(PageError::Unsupported)
    }
    /// The cards of one tab of a grid page, from `after` on (None: the first ones). Asked for
    /// when the user opens a tab not read before, and when the grid is scrolled to its end. A
    /// wrapper of another `Source` must pass this on.
    fn grid_set(&self, _tab: &crate::disney_grid::GridSetRef, _after: Option<&str>) -> Res<crate::disney_grid::GridSet> {
        Err(CatalogError::Api("grid: unsupported".into()))
    }
    /// The postplay data of episode `id` while it plays (DEF-NEXT-START-POS, REQ-UX-036): where
    /// the next episode starts. Default: None (the service has no such data). A wrapper of
    /// another `Source` must pass this on, or the next episode silently starts at 0.
    fn postplay(&self, _id: &str) -> Option<crate::catalog::PostPlay> {
        None
    }
    /// The current episode of each show of `ids`, in one request (UX-CARD, lead decision 112):
    /// its title, season, episode number, runtime and bookmark for the card. A show without one
    /// is not in the result. Default: empty (the service has no such data; the card shows no
    /// progress). A wrapper of another `Source` must pass this on.
    fn current(&self, _ids: &[String]) -> Res<Vec<(String, crate::catalog::CurrentEp)>> {
        Ok(Vec::new())
    }
    /// The service can add titles to my list and remove them (UX-MYLIST, REQ-UX-007). Sends no
    /// request. False: the browse pages show no 我的清單 button. Default: false. A wrapper of
    /// another `Source` must pass this on.
    fn list_supported(&self) -> bool {
        false
    }
    /// Add title `id` to my list (`add`) or remove it: one request, sent only when the user
    /// presses the button. Returns whether the title is in the list after the call. Default: an
    /// error (`LIST_UNSUPPORTED`), no request. A wrapper of another `Source` must pass this on.
    fn set_in_list(&self, _id: &str, _add: bool) -> Res<bool> {
        Err(CatalogError::Api(LIST_UNSUPPORTED.into()))
    }
    /// The service can set a reminder for a title that is not out yet (UX-REMIND, REQ-UX-082).
    /// Sends no request. False: no 提醒我 bell. Default: false. A wrapper of another `Source`
    /// must pass this on.
    fn remind_supported(&self) -> bool {
        false
    }
    /// Set the reminder of title `id` (`add`) or take it off: one request, sent only when the
    /// user presses the bell. Returns the state after the call. Default: an
    /// error (`REMIND_UNSUPPORTED`), no request. A wrapper of another `Source` must pass this on.
    fn set_reminder(&self, _id: &str, _add: bool) -> Res<Reminder> {
        Err(CatalogError::Api(REMIND_UNSUPPORTED.into()))
    }
    /// The service can rate a title 讚 (UX-RATING-NF, REQ-UX-008). Sends no request. False: the
    /// browse pages show no 讚 button. Default: false. A wrapper of another `Source` must pass
    /// this on.
    fn thumb_supported(&self) -> bool {
        false
    }
    /// Rate title `id` 讚 (`up`) or take the rating back: one request, sent only when the user
    /// presses the button. Returns whether the title is rated 讚 after the call. Default: an
    /// error (`THUMB_UNSUPPORTED`), no request. A wrapper of another `Source` must pass this on.
    fn set_thumb(&self, _id: &str, _up: bool) -> Res<bool> {
        Err(CatalogError::Api(THUMB_UNSUPPORTED.into()))
    }
    /// What the details page of title `id` gets after its details, sent once per page (not for a
    /// direct play): the trailer id (UX-TRAILER-BTN) and the "類似影片" (UX-DETAIL-SIMILAR,
    /// REQ-UX-012) in the service's order. Netflix: `DetailModal`, then
    /// `VideoDetailsModalSimilars` with its similar ids (lead decisions 138, 140). Default: no
    /// trailer, no card, no request (the service has no such data). A wrapper of another
    /// `Source` must pass this on.
    fn detail_more(&self, _id: &str) -> Res<crate::catalog::DetailMore> {
        Ok(crate::catalog::DetailMore { modal: None, trailer_id: None, similars: Ok(Vec::new()) })
    }
    /// What the open card of title `id` reads (UX-HOVERCARD-NF): the `DetailModal` alone, no
    /// similars, trailers or title group, cached so that the details page does not send it again.
    /// None: the service has none (the card then reads `details`, as Disney+). A wrapper of
    /// another `Source` must pass this on.
    fn card_modal(&self, _id: &str) -> Res<Option<crate::catalog::DetailModal>> {
        Ok(None)
    }
    /// The person page of person `id` (UX-DETAIL-LINKS, REQ-UX-087 (1)): the name and the titles.
    /// Asked for only when the user opens the link. Default: `Unsupported` (the service has no
    /// person pages and its names are no links). A wrapper of another `Source` must pass this on.
    fn person(&self, _id: u64) -> Result<crate::catalog::PersonPage, PageError> {
        Err(PageError::Unsupported)
    }
    /// The genre page of genre `id` (a genre or a trait of the details page, REQ-UX-087 (2)): its
    /// first `rows` rows with `per_row` titles each, and where the next rows are. Default:
    /// `Unsupported`. A wrapper of another `Source` must pass this on.
    fn genre(&self, _id: u64, _rows: usize, _per_row: usize) -> Result<crate::catalog::GenrePage, PageError> {
        Err(PageError::Unsupported)
    }
    /// The next rows of a genre page (`FetchMoreSections`, REQ-UX-060 (1)), from `more` of the
    /// page before. Default: `Unsupported`. A wrapper of another `Source` must pass this on.
    fn genre_more(&self, _more: &crate::catalog::GenreMore, _rows: usize, _per_row: usize) -> Result<crate::catalog::GenrePage, PageError> {
        Err(PageError::Unsupported)
    }
    /// The events of the home data now (REQ-UX-089). Sends no request. Default: none (Disney+).
    /// A wrapper of another `Source` must pass this on.
    fn page_events(&self) -> PageEvents {
        PageEvents::default()
    }
    /// The notifications of the home data now (UX-NOTIFY, REQ-UX-061). Sends no request: they are
    /// in the page the home was read from. Default: None (no notifications: Disney+). A wrapper of
    /// another `Source` must pass this on.
    fn notifications(&self) -> Option<Vec<crate::catalog_pinot::Notification>> {
        None
    }
    /// Run page event `event` (REQ-UX-089): `ExitPlayer` sends `UpdatePage`, `Timeout` reads the
    /// page again. Default: nothing changes. A wrapper of another `Source` must pass this on.
    fn update_page(&self, _event: PageEvent, _rows: usize, _per_row: usize) -> Res<PageUpdate> {
        Ok(PageUpdate::Unchanged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[test]
    fn title_key_eq_and_hash() {
        let a = TitleKey::netflix(80_100_172);
        let b = TitleKey::new(ServiceId::Netflix, "80100172");
        assert_eq!(a, b);
        assert_ne!(a, TitleKey::netflix(80_100_173));
        let set: HashSet<TitleKey> = [a.clone(), b.clone(), TitleKey::netflix(1)].into_iter().collect();
        assert_eq!(set.len(), 2);
        let mut map = HashMap::new();
        map.insert(a, "x");
        assert_eq!(map.get(&b), Some(&"x"));
    }

    #[test]
    fn netflix_id_round_trip() {
        for n in [0, 1, 7, 80_100_172, u64::MAX] {
            let k = TitleKey::netflix(n);
            assert_eq!(k.service, ServiceId::Netflix);
            assert_eq!(k.id, n.to_string());
            assert_eq!(k.netflix_id(), Some(n));
            assert_eq!(netflix_id(&k.id), Some(n));
        }
        assert_eq!(TitleKey::netflix(80_100_172).id, "80100172");
    }

    #[test]
    fn netflix_id_rejects_other_forms() {
        for s in ["", "abc", "-1", "+1", "007", " 1", "1 ", "18446744073709551616", "1.0"] {
            assert_eq!(netflix_id(s), None, "{s:?}");
            assert_eq!(TitleKey::new(ServiceId::Netflix, s).netflix_id(), None, "{s:?}");
        }
    }

    struct NoProfiles;

    impl Source for NoProfiles {
        fn home(&self, _: usize, _: usize) -> Res<Home> {
            unreachable!()
        }
        fn row_op(&self, _: &Row, _: u32, _: usize, _: usize) -> Res<RowOutcome> {
            unreachable!()
        }
        fn details(&self, _: &str) -> Res<Details> {
            unreachable!()
        }
        fn seasons(&self, _: &str) -> Res<Vec<Season>> {
            unreachable!()
        }
        fn episodes(&self, _: &str, _: u32) -> Res<Page<Episode>> {
            unreachable!()
        }
        fn search(&self, _: &str, _: u32) -> Res<Page<TitleRef>> {
            unreachable!()
        }
        fn continue_watching(&self) -> Res<Option<Row>> {
            unreachable!()
        }
    }

    #[test]
    fn default_profile_methods_unsupported() {
        assert_eq!(NoProfiles.profiles(), Err(ProfileError::Unsupported));
        assert_eq!(NoProfiles.switch_profile("P", Some(Secret::new("1234".into()))), Err(ProfileError::Unsupported));
    }

    #[test]
    fn default_list_unsupported() {
        assert!(!NoProfiles.list_supported());
        for add in [true, false] {
            assert_eq!(NoProfiles.set_in_list("1", add), Err(CatalogError::Api(LIST_UNSUPPORTED.into())));
        }
    }

    #[test]
    fn default_reminder_unsupported() {
        assert!(!NoProfiles.remind_supported());
        for add in [true, false] {
            assert_eq!(NoProfiles.set_reminder("1", add), Err(CatalogError::Api(REMIND_UNSUPPORTED.into())));
        }
    }

    #[test]
    fn default_current_empty() {
        assert_eq!(NoProfiles.current(&["1".to_string()]), Ok(Vec::new()));
    }

    #[test]
    fn default_detail_more_empty() {
        assert_eq!(NoProfiles.detail_more("1"), Ok(crate::catalog::DetailMore { modal: None, trailer_id: None, similars: Ok(Vec::new()) }));
    }

    #[test]
    fn default_page_methods_unsupported() {
        assert!(NoProfiles.pages().is_empty());
        for k in NavPage::ALL {
            assert_eq!(NoProfiles.page(k, 20, 20), Err(PageError::Unsupported));
        }
        assert_eq!(PageError::from(CatalogError::Network), PageError::Failed(CatalogError::Network));
    }

    #[test]
    fn nav_page_names() {
        let labels: Vec<&str> = NavPage::ALL.iter().map(|k| k.label()).collect();
        assert_eq!(labels, ["節目", "電影", "最新熱門", "我的清單", "按照語言瀏覽"]);
        for k in NavPage::ALL {
            // Plain names only (REQ-UX-050): no service name in a top bar item.
            for s in [ServiceId::Netflix, ServiceId::Disney] {
                assert!(!k.label().contains(s.label()) && !k.label().to_lowercase().contains(s.name()));
            }
        }
        let names: HashSet<&str> = NavPage::ALL.iter().map(|k| k.name()).collect();
        assert_eq!(names.len(), 5);
    }

    #[test]
    fn secret_and_profile_debug_redacted() {
        let s = Secret::new("97531".into());
        assert_eq!(s.expose(), "97531");
        assert_eq!(format!("{s} {s:?}"), "<redacted> <redacted>");
        let p = Profile { id: "FAKEPRF-ID".into(), name: "Name".into(), kids: true, pin: false, avatar: Some("u".into()) };
        let d = format!("{p:?}");
        assert!(!d.contains("FAKEPRF-ID") && !d.contains("Name"), "{d}");
        assert!(d.contains("kids: true"), "{d}");
        for e in [ProfileError::Unsupported, ProfileError::WrongPin, ProfileError::Failed(CatalogError::Network)] {
            assert!(!e.to_string().is_empty());
        }
    }

    #[test]
    fn secret_with_capacity_does_not_move() {
        let mut s = Secret::with_capacity(32);
        let p = s.expose().as_ptr();
        s.push_str("{\"pin\":");
        s.push('1');
        assert_eq!((s.expose().as_ptr(), s.len(), s.is_empty()), (p, 8, false));
    }

    #[test]
    fn service_name() {
        assert_eq!(ServiceId::Netflix.name(), "netflix");
        assert_eq!(ServiceId::Disney.name(), "disney");
        assert_eq!((ServiceId::Netflix.label(), ServiceId::Disney.label()), ("Netflix", "Disney+"));
        // Section order (REQ-MSV-002): Netflix first.
        assert!(ServiceId::Netflix < ServiceId::Disney && ServiceId::Disney < ServiceId::AppleTv);
        assert_eq!((ServiceId::AppleTv.name(), ServiceId::AppleTv.label()), ("appletv", "Apple TV"));
        assert_eq!(TitleKey::new(ServiceId::Disney, "1").netflix_id(), None);
    }
}
