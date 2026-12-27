//! Pure helpers of the merged view (UX-MERGED-MODE, lead decision 188, REQ-MSV-070..075): no UI,
//! no I/O. Each service keeps the order it gave; the merged list takes them 1:1 in turn.

/// `a1, b1, a2, b2, ...`. When one side runs out, the rest of the other side follows.
pub fn interleave<T>(a: Vec<T>, b: Vec<T>) -> Vec<T> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut a, mut b) = (a.into_iter(), b.into_iter());
    loop {
        match (a.next(), b.next()) {
            (None, None) => break,
            (Some(x), Some(y)) => {
                out.push(x);
                out.push(y);
            }
            (Some(x), None) => {
                out.push(x);
                out.extend(a);
                break;
            }
            (None, Some(y)) => {
                out.push(y);
                out.extend(b);
                break;
            }
        }
    }
    out
}

/// Add new cards after the shown ones (REQ-MSV-072: moving right loads more, or a slow service
/// fills in). The shown positions never change: the new ones from both sides are interleaved
/// and appended.
pub fn append_interleaved<T>(shown: &mut Vec<T>, a_new: Vec<T>, b_new: Vec<T>) {
    shown.extend(interleave(a_new, b_new));
}

/// The cards of a merged list from the cards of Netflix (`a`) and Disney+ (`b`), by what showed
/// before (`prev`, REQ-MSV-074: a slow service fills in, the shown cards keep their place).
/// - Not `settled` (the list showed for a moment only) or nothing shown yet: the cards of both
///   sides are interleaved as if they came together.
/// - Else the cards of `prev` that are still there stay in place, and the new ones follow,
///   interleaved (`append_interleaved`).
pub fn settle<T: PartialEq>(prev: &[T], a: Vec<T>, b: Vec<T>, settled: bool) -> Vec<T> {
    if !settled || prev.is_empty() {
        return interleave(a, b);
    }
    let mut out: Vec<T> = Vec::with_capacity(a.len() + b.len());
    let (mut a, mut b) = (a, b);
    for p in prev {
        if let Some(i) = a.iter().position(|x| x == p) {
            out.push(a.remove(i));
        } else if let Some(i) = b.iter().position(|x| x == p) {
            out.push(b.remove(i));
        }
    }
    append_interleaved(&mut out, a, b);
    out
}

/// The filter of the merged lists of 我的清單 and the search results (UX-MERGED-LIST,
/// REQ-MSV-073, 074): all services, or the cards of one. It changes the view only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListFilter {
    #[default]
    All,
    Netflix,
    Disney,
    /// The search results only (UX-MERGED-FILTER-ATV, REQ-MSV-074).
    AppleTv,
}

impl ListFilter {
    /// The items of the filter of 我的清單, in the order drawn.
    pub const MY: [ListFilter; 3] = [ListFilter::All, ListFilter::Netflix, ListFilter::Disney];

    /// The items of the filter of the search results of `services`, in the order drawn: all,
    /// then one for each service.
    pub fn search_items(services: impl Iterator<Item = crate::service::ServiceId>) -> Vec<ListFilter> {
        use crate::service::ServiceId;
        let item = |s| match s {
            ServiceId::Netflix => Some(ListFilter::Netflix),
            ServiceId::Disney => Some(ListFilter::Disney),
            ServiceId::AppleTv => Some(ListFilter::AppleTv),
            ServiceId::YouTube => None,
        };
        std::iter::once(ListFilter::All).chain(services.filter_map(item)).collect()
    }

    /// The filter of a page that has only `items` (the pages share one filter): all services
    /// when the page does not have this item.
    pub fn within(self, items: &[ListFilter]) -> ListFilter {
        if items.contains(&self) { self } else { ListFilter::All }
    }

    /// A card of `service` shows with this filter.
    pub fn allows(self, service: crate::service::ServiceId) -> bool {
        use crate::service::ServiceId;
        matches!((self, service), (ListFilter::All, _) | (ListFilter::Netflix, ServiceId::Netflix) | (ListFilter::Disney, ServiceId::Disney) | (ListFilter::AppleTv, ServiceId::AppleTv))
    }

    /// For log lines.
    pub fn name(self) -> &'static str {
        match self {
            ListFilter::All => "all",
            ListFilter::Netflix => "netflix",
            ListFilter::Disney => "disney",
            ListFilter::AppleTv => "appletv",
        }
    }

    /// The plain text of the item (REQ-MSV-004: no logo, no brand colour).
    pub fn label(self) -> &'static str {
        use crate::service::ServiceId;
        match self {
            ListFilter::All => "全部",
            ListFilter::Netflix => ServiceId::Netflix.label(),
            ListFilter::Disney => ServiceId::Disney.label(),
            ListFilter::AppleTv => ServiceId::AppleTv.label(),
        }
    }

    /// The item of `items` next to `self` in the direction (`right`); the first and last item stay.
    pub fn neighbour(self, items: &[ListFilter], right: bool) -> ListFilter {
        let i = items.iter().position(|f| *f == self).unwrap_or(0);
        let next = if right { (i + 1).min(items.len().saturating_sub(1)) } else { i.saturating_sub(1) };
        items.get(next).copied().unwrap_or(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_length() {
        assert_eq!(interleave(vec!["n1", "n2"], vec!["d1", "d2"]), ["n1", "d1", "n2", "d2"]);
    }

    #[test]
    fn one_side_longer() {
        assert_eq!(interleave(vec![1, 3, 5, 7], vec![2]), [1, 2, 3, 5, 7]);
        assert_eq!(interleave(vec![1], vec![2, 4, 6]), [1, 2, 4, 6]);
    }

    #[test]
    fn one_side_empty() {
        assert_eq!(interleave(vec![1, 2], vec![]), [1, 2]);
        assert_eq!(interleave(vec![], vec![3, 4]), [3, 4]);
    }

    #[test]
    fn both_empty() {
        assert!(interleave::<u8>(vec![], vec![]).is_empty());
    }

    #[test]
    fn append_keeps_shown() {
        let mut shown = vec![1, 2, 3];
        append_interleaved(&mut shown, vec![10, 11], vec![20]);
        assert_eq!(shown, [1, 2, 3, 10, 20, 11]);
        append_interleaved(&mut shown, vec![], vec![]);
        assert_eq!(shown.len(), 6);
    }

    #[test]
    fn settle_fresh_interleaves_and_settled_appends() {
        assert_eq!(settle(&[], vec!["n1", "n2"], vec!["d1", "d2"], true), ["n1", "d1", "n2", "d2"]);
        assert_eq!(settle(&["n1", "n2"], vec!["n1", "n2"], vec!["d1", "d2"], false), ["n1", "d1", "n2", "d2"], "not settled: as if together");
        assert_eq!(settle(&["n1", "n2"], vec!["n1", "n2"], vec!["d1", "d2"], true), ["n1", "n2", "d1", "d2"], "settled: shown cards stay");
        assert_eq!(settle(&["n1", "gone", "n2"], vec!["n1", "n2"], vec![], true), ["n1", "n2"]);
    }

    #[test]
    fn filter_items() {
        use crate::service::ServiceId::{AppleTv, Disney, Netflix};
        assert!(ListFilter::All.allows(Netflix) && ListFilter::All.allows(Disney));
        assert!(ListFilter::Netflix.allows(Netflix) && !ListFilter::Netflix.allows(Disney));
        assert!(ListFilter::Disney.allows(Disney) && !ListFilter::Disney.allows(Netflix));
        let my = &ListFilter::MY;
        assert_eq!(ListFilter::All.neighbour(my, false), ListFilter::All);
        assert_eq!(ListFilter::All.neighbour(my, true), ListFilter::Netflix);
        assert_eq!(ListFilter::Disney.neighbour(my, true), ListFilter::Disney);
        let two = ListFilter::search_items([Netflix, AppleTv].into_iter());
        assert_eq!(two, [ListFilter::All, ListFilter::Netflix, ListFilter::AppleTv]);
        assert_eq!(ListFilter::Netflix.neighbour(&two, true), ListFilter::AppleTv);
        assert_eq!((ListFilter::AppleTv.within(my), ListFilter::AppleTv.within(&two)), (ListFilter::All, ListFilter::AppleTv));
        assert!(ListFilter::AppleTv.allows(AppleTv) && !ListFilter::AppleTv.allows(Netflix) && !ListFilter::Disney.allows(AppleTv));
        assert_eq!(ListFilter::Disney.label(), "Disney+");
    }
}
