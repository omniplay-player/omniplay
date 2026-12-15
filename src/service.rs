//! Multi-service identifiers: ServiceId, TitleKey (TD-MULTISRC, docs/multiservice/plan.md section 4).
//!
//! - `ServiceId`: the streaming service a title comes from: Netflix, Disney+ (M1). The order of
//!   the variants is the order of the home page sections (REQ-MSV-002).
//! - `TitleKey`: a title (or a season) of one service. The id is the service's own id as a
//!   string. Netflix ids are `u64` in the catalog; they become strings only at the `Source`
//!   boundary (`TitleKey::netflix`, `netflix_id`).
//! - `Source`: the catalog calls the browse pages use. Each service has one. Ids in the calls
//!   are the service's own ids (`TitleKey::id`); the data types are those of `catalog`.

use crate::catalog::{CatalogError, Details, Episode, Home, Page, Row, RowOutcome, Season, TitleRef};

pub type Res<T> = Result<T, CatalogError>;

/// A streaming service.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ServiceId {
    Netflix,
    Disney,
}

impl ServiceId {
    /// Lower-case name (for logs and file names; never shown in the UI as a brand).
    pub fn name(self) -> &'static str {
        match self {
            ServiceId::Netflix => "netflix",
            ServiceId::Disney => "disney",
        }
    }

    /// Plain-text service name for the source label of a home section and for login prompts
    /// only (REQ-MSV-004, 062, lead decision 73). Drawn in the normal text colour.
    pub fn label(self) -> &'static str {
        match self {
            ServiceId::Netflix => "Netflix",
            ServiceId::Disney => "Disney+",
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

    #[test]
    fn service_name() {
        assert_eq!(ServiceId::Netflix.name(), "netflix");
        assert_eq!(ServiceId::Disney.name(), "disney");
        assert_eq!((ServiceId::Netflix.label(), ServiceId::Disney.label()), ("Netflix", "Disney+"));
        // Section order (REQ-MSV-002): Netflix first.
        assert!(ServiceId::Netflix < ServiceId::Disney);
        assert_eq!(TitleKey::new(ServiceId::Disney, "1").netflix_id(), None);
    }
}
