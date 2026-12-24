//! The "類似影片" section of the details page (UX-DETAIL-SIMILAR, REQ-UX-012). Layout and values:
//! `docs/design/UX-DETAIL-SIMILAR.md`.
//!
//! - Data: `Source::detail_more`, asked for once per details page when its details are there
//!   (Netflix: `DetailModal`, then `VideoDetailsModalSimilars` with the DetailModal
//!   `similars[].videoId` list; DEF-SIMILAR-IDS lead decision 140). In the background; the page
//!   does not wait for it. A failure or no title: no section, no space, one log line.
//! - Cards in a grid of 3 columns, in the service's order. Each card: a 16:9 picture with the
//!   kind text of a show or the length of a movie at its top right, a line with the rating box,
//!   the quality box and the year, then the synopsis (up to 4 rows). No 我的清單 "+" before
//!   UX-MYLIST-NF.
//! - A click anywhere on a card opens that title's details page over this one (`similar_open`);
//!   `Esc` comes back to this one (`Model::back`, `details_prev`).
//! - The section's height depends only on the number of cards and the width
//!   (`section_height`): the whole-page scroll of the details page (UX-DETAIL-EPROWS) adds it to
//!   its content.
//! - Neutral colours and text only (REQ-UX-050). No title in a log line.
//! - The "《系列名》選集" section of a movie (UX-DETAIL-COLLECTION, REQ-UX-081) draws the same
//!   cards with its own heading and icon (`Section::Collection`); its card click plays the title.

use crate::browse::Model;
use crate::browse_details::{draw_facts, length_text, Fact};
use crate::catalog::{CatalogError, Image, Kind, Similar};
use crate::service::{ServiceId, TitleKey};
use crate::theme::similar::{
    CARD_BG, CARD_BG_HOVER, CARD_GAP, CARD_PAD_BOTTOM, COLS, CORNER_BG, CORNER_MARGIN, CORNER_PAD, FACT_ROW_H, FONT_CORNER, FONT_HEADING, FONT_SYNOPSIS, FONT_THUMB_TITLE, GAP_TOP, HEADING_H, HEADING_LINE, INFO_PAD, RADIUS_CARD, RADIUS_CARD_FOCUS, RADIUS_CORNER, SIDE_PAD, SYNOPSIS,
    SYN_GAP, SYN_LINE_H, SYN_ROWS, THUMB_BG,
};
use crate::theme::detail::{FOCUS, FOCUS_W};
use crate::theme::collection::{ICON_CARD_H, ICON_CARD_W, ICON_GAP, ICON_H, ICON_LINE, ICON_RADIUS, ICON_SHIFT, ICON_W};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::time::Instant;

/// The "類似影片" of a details page (`DetailsState::similar`).
#[derive(Clone, Debug, PartialEq)]
pub enum Similars {
    /// Not asked for yet (the details are not there, or a direct play).
    NotAsked,
    /// Asked for at this time.
    Loading(Instant),
    /// The cards, in the service's order. Empty: no section.
    Ready(Vec<Similar>),
    /// The request failed: no section.
    Failed,
}

impl Similars {
    /// The cards of the section: none unless loaded.
    pub fn cards(&self) -> &[Similar] {
        match self {
            Similars::Ready(v) => v,
            _ => &[],
        }
    }

    /// The page comes back (`Model::details_resume`): true when its request must be sent again
    /// (it was on its way; the reply was dropped).
    pub fn resume(&self) -> bool {
        matches!(self, Similars::Loading(_))
    }
}

/// The text at the top right of the picture: the kind text of a show (as given, e.g. "迷你影集"),
/// the length of a movie (REQ-UX-078, e.g. "2 小時 7 分鐘"). None: no data, no box.
pub fn corner_text(s: &Similar) -> Option<String> {
    match s.item.kind {
        Kind::Show => s.facts.kind_text.clone().filter(|t| !t.trim().is_empty()),
        _ => s.item.runtime_s.filter(|&r| r > 0).map(length_text),
    }
}

/// The info line of a card: rating box, quality box, year. A part without data is left out.
pub fn card_facts(s: &Similar) -> Vec<Fact> {
    let f = &s.facts;
    let badge = |x: &Option<String>| x.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(|t| Fact::Badge(t.to_string()));
    [badge(&f.maturity), badge(&f.quality), f.year.map(|y| Fact::Text(y.to_string()))].into_iter().flatten().collect()
}

/// Card width in a section `width` wide.
pub fn card_w(width: f32) -> f32 {
    ((width - (COLS - 1) as f32 * CARD_GAP) / COLS as f32).max(1.0)
}

/// Card height for card width `cw`: the 16:9 picture, the info line and the synopsis rows.
pub fn card_h(cw: f32) -> f32 {
    cw * 9.0 / 16.0 + INFO_PAD + FACT_ROW_H + SYN_GAP + SYN_ROWS as f32 * SYN_LINE_H + CARD_PAD_BOTTOM
}

/// Height of the section with `n` cards, `width` wide, from the end of what is above it to its
/// last card (`docs/design/UX-DETAIL-SIMILAR.md` section 2). 0 with no card: no section.
pub fn section_height(n: usize, width: f32) -> f32 {
    if n == 0 {
        return 0.0;
    }
    let rows = n.div_ceil(COLS);
    GAP_TOP + HEADING_H + rows as f32 * card_h(card_w(width)) + (rows - 1) as f32 * CARD_GAP
}

/// The rectangle of card `i` of a section drawn from (`left`, `top`), `width` wide.
pub fn card_rect(i: usize, left: f32, top: f32, width: f32) -> Rect {
    let (cw, ch) = (card_w(width), card_h(card_w(width)));
    let (row, col) = (i / COLS, i % COLS);
    let min = Pos2::new(left + col as f32 * (cw + CARD_GAP), top + GAP_TOP + HEADING_H + row as f32 * (ch + CARD_GAP));
    Rect::from_min_size(min, Vec2::new(cw, ch))
}

/// The section `draw_section` draws: its heading, its click id and its layout name.
#[derive(Clone, Copy)]
pub enum Section<'a> {
    /// "類似影片" (UX-DETAIL-SIMILAR).
    Similar,
    /// The series heading as the service gives it (Netflix: "《<series name>》選集",
    /// UX-DETAIL-COLLECTION-NF), with the neutral icon left of it (UX-DETAIL-COLLECTION).
    Collection(&'a str),
}

impl Section<'_> {
    /// The name of the section in the layout line and in the click ids.
    pub fn name(self) -> &'static str {
        match self {
            Section::Similar => "similar",
            Section::Collection(_) => "collection",
        }
    }
}

/// The neutral icon of the 選集 heading (design 3.1): 2 card outlines, the back one up and right
/// of the front one, in the box from `min`. The front one is filled with `bg` so it hides the
/// back one's lines.
fn draw_collection_icon(p: &egui::Painter, min: Pos2, bg: Color32) {
    let stroke = Stroke::new(ICON_LINE, Color32::WHITE);
    let front = Rect::from_min_size(Pos2::new(min.x, min.y + ICON_H - ICON_CARD_H), Vec2::new(ICON_CARD_W, ICON_CARD_H));
    let back = front.translate(Vec2::new(ICON_SHIFT, -ICON_SHIFT));
    p.rect_stroke(back, ICON_RADIUS, stroke, StrokeKind::Inside);
    p.rect_filled(front, ICON_RADIUS, bg);
    p.rect_stroke(front, ICON_RADIUS, stroke, StrokeKind::Inside);
}

/// What `draw_section` drew.
pub struct Drawn {
    /// The section's height (`section_height`).
    pub height: f32,
    /// The card clicked in this frame.
    pub clicked: Option<usize>,
    /// The outer edge of the keyboard focus ring drawn (REQ-UX-085 (6)).
    pub ring: Option<Rect>,
    /// The part of the `[ui] layout details` line: `similar=-`, or the number of cards, the grid,
    /// the card size, the top and the corner text kind of each card. No title.
    pub layout: String,
}

/// The section `section` from (`left`, `top`), `width` wide: heading, then the cards of `cards`.
/// Only the part in `clip` is drawn and takes clicks. `focus`: the card with the keyboard focus
/// (REQ-UX-085): a white ring on its edge, the card's radius (`docs/design/UX-DETAIL-FOCUS.md`
/// section 3). `tex`: the texture of a picture (the poster loader).
#[allow(clippy::too_many_arguments)]
pub fn draw_section(
    ui: &mut egui::Ui,
    clip: Rect,
    left: f32,
    top: f32,
    width: f32,
    service: ServiceId,
    section: Section,
    cards: &[Similar],
    focus: Option<usize>,
    tex: &mut dyn FnMut(&egui::Context, &TitleKey, &Image) -> Option<egui::TextureId>,
) -> Drawn {
    let name = section.name();
    if cards.is_empty() {
        return Drawn { height: 0.0, clicked: None, ring: None, layout: format!("{name}=-") };
    }
    let p = ui.painter_at(clip);
    let hy = top + GAP_TOP + HEADING_LINE / 2.0;
    let (heading, tx) = match section {
        Section::Similar => ("類似影片".to_string(), left),
        Section::Collection(series) => {
            draw_collection_icon(&p, Pos2::new(left, hy - ICON_H / 2.0), crate::theme::detail::PANEL_BG);
            (series.to_string(), left + ICON_W + ICON_GAP)
        }
    };
    let mut job = egui::text::LayoutJob::simple_singleline(heading, FontId::proportional(FONT_HEADING), Color32::WHITE);
    job.wrap = egui::text::TextWrapping::truncate_at_width((left + width - tx).max(40.0));
    let g = ui.fonts_mut(|f| f.layout_job(job));
    p.galley(Pos2::new(tx, hy - g.size().y / 2.0), g, Color32::WHITE);
    let cw = card_w(width);
    let th = cw * 9.0 / 16.0;
    let mut clicked = None;
    let mut ring = None;
    let mut corners = Vec::new();
    for (i, s) in cards.iter().enumerate() {
        let r = card_rect(i, left, top, width);
        let corner = corner_text(s);
        corners.push(match (&corner, s.item.kind) {
            (None, _) => "-",
            (Some(_), Kind::Show) => "kind",
            (Some(_), _) => "len",
        });
        if !clip.intersects(r) {
            continue;
        }
        let resp = ui.interact(r.intersect(clip), egui::Id::unique(("details-section", name, i)), Sense::click());
        if resp.clicked() {
            clicked = Some(i);
        }
        p.rect_filled(r, RADIUS_CARD, if resp.hovered() { CARD_BG_HOVER } else { CARD_BG });
        let thumb = Rect::from_min_size(r.min, Vec2::new(cw, th));
        let key = TitleKey::new(service, s.item.id.clone());
        match s.item.poster.as_ref().and_then(|img| tex(ui.ctx(), &key, img)) {
            Some(t) => {
                p.image(t, thumb, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                p.rect_filled(thumb, RADIUS_CARD, THUMB_BG);
                let mut job = egui::text::LayoutJob::simple_singleline(s.item.title.clone(), FontId::proportional(FONT_THUMB_TITLE), Color32::WHITE);
                job.wrap = egui::text::TextWrapping::truncate_at_width((cw - 2.0 * SIDE_PAD).max(20.0));
                let g = ui.fonts_mut(|f| f.layout_job(job));
                p.galley(thumb.center() - g.size() / 2.0, g, Color32::WHITE);
            }
        }
        if let Some(text) = corner {
            let g = p.layout_no_wrap(text, FontId::proportional(FONT_CORNER), Color32::WHITE);
            let size = g.size() + Vec2::new(2.0 * CORNER_PAD, 4.0);
            let b = Rect::from_min_size(Pos2::new(thumb.right() - CORNER_MARGIN - size.x, thumb.top() + CORNER_MARGIN), size);
            p.rect_filled(b, RADIUS_CORNER, CORNER_BG);
            p.galley(b.center() - g.size() / 2.0, g, Color32::WHITE);
        }
        let x = r.left() + SIDE_PAD;
        let fy = thumb.bottom() + INFO_PAD;
        let facts = card_facts(s);
        if !facts.is_empty() {
            let h = draw_facts(&p, x, fy, &facts);
            debug_assert!(h <= FACT_ROW_H + 1.0);
        }
        if let Some(syn) = s.synopsis.as_deref().filter(|t| !t.is_empty()) {
            let mut job = egui::text::LayoutJob::simple(syn.to_string(), FontId::proportional(FONT_SYNOPSIS), SYNOPSIS, (cw - 2.0 * SIDE_PAD).max(20.0));
            job.wrap.max_rows = SYN_ROWS;
            let g = ui.fonts_mut(|f| f.layout_job(job));
            p.galley(Pos2::new(x, fy + FACT_ROW_H + SYN_GAP), g, SYNOPSIS);
        }
        if focus == Some(i) {
            p.rect_stroke(r, RADIUS_CARD_FOCUS, Stroke::new(FOCUS_W, FOCUS), StrokeKind::Outside);
            ring = Some(r.expand(FOCUS_W));
        }
    }
    let rows = cards.len().div_ceil(COLS);
    let layout = format!("{name}={}:{}x{} card={:.0}x{:.0} top={:.0} corners={}", cards.len(), COLS.min(cards.len()), rows, cw, card_h(cw), top, corners.join(","));
    Drawn { height: section_height(cards.len(), width), clicked, ring, layout }
}

// ---------------------------------------------------------------------------------------------
// Page state (no egui: unit tested)

impl Model {
    /// Ask for the "類似影片" of the shown details page once its details are there (not for a
    /// direct play: its page is not shown). Once per page.
    pub(crate) fn similars_request(&mut self, now: Instant) {
        let Some(d) = self.details.as_mut().filter(|d| !d.direct && d.similar == Similars::NotAsked) else { return };
        d.similar = Similars::Loading(now);
        let key = d.key.clone();
        self.log(now, format!("page=details similars request id={}", key.id));
        self.send(crate::browse::Job::Similars(key), false);
    }

    /// The reply of `Source::similars` for the page of `key`. A card without a picture gets the
    /// card picture of the same title from the home or the search results. Logs the count, or
    /// the error (no title).
    pub(crate) fn similars_done(&mut self, key: TitleKey, r: Result<Vec<Similar>, CatalogError>, now: Instant) {
        let pictures: Vec<(String, Image)> = match &r {
            Ok(v) => v.iter().filter(|s| s.item.poster.is_none()).filter_map(|s| Some((s.item.id.clone(), self.card_picture(key.service, &s.item.id)?))).collect(),
            Err(_) => Vec::new(),
        };
        let Some(d) = self.details.as_mut().filter(|d| d.key == key) else { return };
        let since = match d.similar {
            Similars::Loading(t) => t,
            _ => return,
        };
        let line = match r {
            Ok(mut v) => {
                for s in v.iter_mut().filter(|s| s.item.poster.is_none()) {
                    s.item.poster = pictures.iter().find(|(id, _)| *id == s.item.id).map(|(_, img)| img.clone());
                }
                let n = v.len();
                d.similar = Similars::Ready(v);
                format!("page=details similars ready count={n} ms={}", now.saturating_duration_since(since).as_millis())
            }
            Err(e) => {
                d.similar = Similars::Failed;
                format!("error page=details similars ({e})")
            }
        };
        self.log(now, line);
    }

    /// The 選集 part of a `detail_more` reply for the page of `key` (UX-DETAIL-COLLECTION-NF), before
    /// `detail_more_done` keeps its `DetailModal` on the page: a card without a picture gets the
    /// card picture of the same title, as the similar titles. Logs the count, or the error (no
    /// title). Nothing when the reply has no title group answer, or is not for the page asking.
    pub(crate) fn collection_done(&mut self, key: &TitleKey, r: &mut Result<crate::catalog::DetailMore, CatalogError>, now: Instant) {
        if !self.details.as_ref().is_some_and(|d| d.key == *key && matches!(d.similar, Similars::Loading(_))) {
            return;
        }
        let Some(c) = r.as_mut().ok().and_then(|m| m.modal.as_mut()).and_then(|m| m.collection.as_mut()) else { return };
        let line = match c {
            Ok(c) => {
                for s in c.cards.iter_mut().filter(|s| s.item.poster.is_none()) {
                    s.item.poster = self.card_picture(key.service, &s.item.id);
                }
                format!("page=details collection ready count={}", c.cards.len())
            }
            Err(e) => format!("error page=details collection ({e})"),
        };
        self.log(now, line);
    }

    /// The picture of title `id` of `service` on a loaded home row or search result.
    fn card_picture(&self, service: ServiceId, id: &str) -> Option<Image> {
        let home = self.home.rows.iter().filter(|r| r.service == service).flat_map(|r| &r.row.items);
        let search = self.search.groups.iter().filter(|g| g.service == service).flat_map(|g| &g.results);
        home.chain(search).find(|t| t.id == id).and_then(|t| t.poster.clone())
    }

    /// Card `i` of the "類似影片" section: its details page opens over this one, which waits under
    /// it (`details_prev`) for `Esc`.
    pub fn similar_open(&mut self, i: usize, now: Instant) {
        let Some(d) = self.details.as_ref() else { return };
        let Some(item) = d.similar.cards().get(i).map(|s| s.item.clone()) else { return };
        let service = d.key.service;
        self.log(now, format!("page=details similar open index={i} id={}", item.id));
        if let Some(d) = self.details.take() {
            self.details_prev.push(d);
        }
        self.open_details(service, item, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::{run_job, Done, FakeSource, Job, PageKind, Source};
    use crate::catalog::{TitleFacts, TitleRef};
    use std::path::PathBuf;
    use std::time::Duration;

    fn card(kind: Kind, runtime: Option<u32>, facts: TitleFacts) -> Similar {
        Similar { item: TitleRef { id: "1".into(), kind, title: "t".into(), poster: None, runtime_s: runtime, bookmark_s: None, logo: None }, facts, synopsis: None }
    }

    #[test]
    fn corner_and_facts() {
        let f = TitleFacts { year: Some(2024), maturity: Some("16+".into()), maturity_reason: Some("暴力".into()), quality: Some("高畫質".into()), kind_text: Some("迷你影集".into()), runtime_s: None };
        assert_eq!(corner_text(&card(Kind::Show, Some(3000), f.clone())).as_deref(), Some("迷你影集"));
        assert_eq!(corner_text(&card(Kind::Movie, Some(7620), f.clone())).as_deref(), Some("2 小時 7 分鐘"));
        assert_eq!(corner_text(&card(Kind::Movie, Some(2700), TitleFacts::default())).as_deref(), Some("45 分鐘"));
        assert_eq!(corner_text(&card(Kind::Movie, None, f.clone())), None);
        assert_eq!(corner_text(&card(Kind::Show, None, TitleFacts::default())), None);
        assert_eq!(card_facts(&card(Kind::Show, None, f)), [Fact::Badge("16+".into()), Fact::Badge("高畫質".into()), Fact::Text("2024".into())]);
        // No quality: the year moves left; no data: an empty line.
        let f = TitleFacts { year: Some(2023), maturity: Some("13+".into()), ..Default::default() };
        assert_eq!(card_facts(&card(Kind::Movie, None, f)), [Fact::Badge("13+".into()), Fact::Text("2023".into())]);
        assert!(card_facts(&card(Kind::Movie, None, TitleFacts::default())).is_empty());
    }

    fn fake() -> FakeSource {
        let mut f = FakeSource::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")).unwrap();
        f.delay = Duration::ZERO;
        f.fail.clear();
        f
    }

    /// Run the jobs of `m` on `src` until none is left; returns the jobs run.
    fn settle(m: &mut Model, src: &dyn Source, now: Instant) -> Vec<Job> {
        let mut ran = Vec::new();
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(src, &job);
                ran.push(job.clone());
                m.apply(Done { job, pgen, reply }, now);
            }
        }
        ran
    }

    fn title(f: &FakeSource, id: &str) -> TitleRef {
        f.search("類似", 0).unwrap().items.into_iter().find(|t| t.id == id).unwrap()
    }

    fn opened(f: &FakeSource, id: &str) -> (Model, Instant, Vec<Job>) {
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        settle(&mut m, f, t);
        m.open_details(ServiceId::Netflix, title(f, id), t);
        let ran = settle(&mut m, f, t);
        (m, t, ran)
    }

    fn similar_jobs(ran: &[Job]) -> usize {
        ran.iter().filter(|j| matches!(j, Job::Similars(_))).count()
    }

    /// REQ-UX-012 (a): 7 cards in the fake's order, shows with their kind text, movies with
    /// their length; one request, after the details.
    #[test]
    fn seven_cards_one_request() {
        let f = fake();
        let (m, _, ran) = opened(&f, "89701");
        assert_eq!(similar_jobs(&ran), 1);
        let d = ran.iter().position(|j| matches!(j, Job::Details(_))).unwrap();
        assert!(ran.iter().position(|j| matches!(j, Job::Similars(_))).unwrap() > d, "after the details");
        let cards = m.details.as_ref().unwrap().similar.cards();
        let ids: Vec<&str> = cards.iter().map(|s| s.item.id.as_str()).collect();
        assert_eq!(ids, ["89711", "89712", "89713", "89714", "89715", "89716", "89717"]);
        let corners: Vec<Option<String>> = cards.iter().map(corner_text).collect();
        assert_eq!(corners[0].as_deref(), Some("迷你影集"));
        assert_eq!(corners[1].as_deref(), Some("2 小時 7 分鐘"));
        assert_eq!(corners[2].as_deref(), Some("共 16 集"));
        assert_eq!(corners[3].as_deref(), Some("45 分鐘"));
        assert_eq!(card_facts(&cards[0]), [Fact::Badge("16+".into()), Fact::Badge("高畫質".into()), Fact::Text("2024".into())]);
        assert_eq!(card_facts(&cards[3]), [Fact::Badge("普遍級".into()), Fact::Text("2021".into())]);
        assert!(cards.iter().all(|c| c.synopsis.is_some() && c.item.poster.is_some()));
        assert!(m.logs.iter().any(|l| l.contains("page=details similars request id=89701")));
        assert!(m.logs.iter().any(|l| l.contains("page=details similars ready count=7")));
    }

    /// No similar title: an empty section (not drawn). A show gets its own.
    #[test]
    fn none_and_show() {
        let f = fake();
        let (m, _, ran) = opened(&f, "89703");
        assert_eq!(similar_jobs(&ran), 1);
        assert_eq!(m.details.as_ref().unwrap().similar, Similars::Ready(Vec::new()));
        let (m, _, _) = opened(&f, "89702");
        assert_eq!(m.details.as_ref().unwrap().similar.cards().len(), 3);
    }

    /// REQ-UX-012 (c), DEF-SIMILAR-IDS: a failed request (the `DetailModal` here: the fake's
    /// gate fails the whole `detail_more`; then the similars request after a good
    /// `DetailModal`): the page is ready, no section, one log line without a title.
    #[test]
    fn failure_no_section() {
        let mut f = fake();
        f.fail = vec![crate::browse::FakeFail { op: "similars".into(), from: Duration::ZERO, to: Duration::from_secs(600) }];
        let (m, _, _) = opened(&f, "89701");
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.load.clone(), d.similar.clone()), (crate::browse::Load::Ready, Similars::Failed));
        assert!(d.similar.cards().is_empty());
        let errs: Vec<&String> = m.logs.iter().filter(|l| l.contains("error")).collect();
        assert_eq!(errs.len(), 1, "{:?}", m.logs);
        assert!(!m.logs.iter().any(|l| l.contains("類似")), "no title in the log");

        let f = fake();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        settle(&mut m, &f, t);
        m.open_details(ServiceId::Netflix, title(&f, "89701"), t);
        let (job, pgen) = m.out.remove(0);
        let reply = run_job(&f, &job);
        m.apply(Done { job, pgen, reply }, t);
        let key = m.details.as_ref().unwrap().key.clone();
        let more = crate::catalog::DetailMore { modal: None, trailer_id: None, similars: Err(crate::catalog::CatalogError::Network) };
        m.detail_more_done(key, Ok(more), t);
        assert_eq!(m.details.as_ref().unwrap().similar, Similars::Failed);
        let errs: Vec<&String> = m.logs.iter().filter(|l| l.contains("error")).collect();
        assert_eq!(errs.len(), 1, "{:?}", m.logs);
        assert!(errs[0].contains("page=details similars"), "{errs:?}");
    }

    /// Review B1 item 4 (PR #421): the details are read again after a play; the cards stay and
    /// no second request goes out.
    #[test]
    fn cards_kept_after_play() {
        let f = fake();
        let (mut m, t, _) = opened(&f, "89701");
        m.after_play(t);
        let ran = settle(&mut m, &f, t);
        assert!(ran.iter().any(|j| matches!(j, Job::Details(_))), "{ran:?}");
        assert_eq!(similar_jobs(&ran), 0);
        assert_eq!(m.details.as_ref().unwrap().similar.cards().len(), 7);
    }

    /// A card opens its details page over this one; `Esc` brings this one back as it was, with
    /// no new request.
    #[test]
    fn open_card_and_back() {
        let f = fake();
        let (mut m, t, _) = opened(&f, "89701");
        m.similar_open(0, t);
        assert_eq!((m.page(), m.stack.len()), (PageKind::Details, 3));
        let ran = settle(&mut m, &f, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.key.id.as_str(), d.item.kind), ("89711", Kind::Show));
        assert_eq!(d.similar.cards().len(), 2);
        assert_eq!(similar_jobs(&ran), 1);
        assert!(m.logs.iter().any(|l| l.contains("page=details similar open index=0 id=89711")));
        m.escape(t);
        assert!(m.out.is_empty(), "nothing asked again: {:?}", m.out);
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.key.id.as_str(), d.similar.cards().len(), m.stack.len()), ("89701", 7, 2));
        m.escape(t);
        assert_eq!((m.page(), m.details.is_none(), m.details_prev.len()), (PageKind::Home, true, 0));
    }

    /// The page under it was still loading its similar titles: they are asked for again; the
    /// reply of the page over it is dropped.
    #[test]
    fn back_resends_what_was_loading() {
        let f = fake();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        settle(&mut m, &f, t);
        m.open_details(ServiceId::Netflix, title(&f, "89711"), t);
        // The details only: the similar titles of 89711 are on their way.
        let (job, pgen) = m.out.remove(0);
        assert!(matches!(job, Job::Details(_)));
        let reply = run_job(&f, &job);
        m.apply(Done { job, pgen, reply }, t);
        assert!(matches!(m.details.as_ref().unwrap().similar, Similars::Loading(_)));
        m.out.clear();
        // A card cannot be opened before the cards are there; open one by hand as a click does.
        m.details.as_mut().unwrap().similar = Similars::Loading(t);
        let prev = m.details.take().unwrap();
        m.details_prev.push(prev);
        m.open_details(ServiceId::Netflix, title(&f, "89701"), t);
        m.out.clear();
        m.back(t);
        // The seasons of the show and its similar titles were on their way: both again.
        let again: Vec<&Job> = m.out.iter().map(|(j, _)| j).collect();
        assert!(again.iter().any(|j| matches!(j, Job::Similars(k) if k.id == "89711")), "{again:?}");
        assert!(again.iter().any(|j| matches!(j, Job::Seasons(k) if k.id == "89711")), "{again:?}");
        settle(&mut m, &f, t);
        assert_eq!(m.details.as_ref().unwrap().similar.cards().len(), 2);
    }

    /// A direct play (DEF-PLAY-OPENS-DETAIL) does not ask for the similar titles.
    #[test]
    fn direct_play_no_request() {
        let f = fake();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        settle(&mut m, &f, t);
        m.load_details(ServiceId::Netflix, title(&f, "89701"), true, t);
        let ran = settle(&mut m, &f, t);
        assert_eq!(similar_jobs(&ran), 0);
    }

    /// The `NFVIEW_INJECT_NET_ERR` wrapper passes `similars` on (issue #414 AC 1).
    #[test]
    fn injected_passes_similars_on() {
        let w = crate::browse::inject(ServiceId::Netflix, std::sync::Arc::new(fake()));
        assert_eq!(w.detail_more("89701").unwrap().similars.unwrap().len(), 7);
        assert_eq!(w.detail_more("89703").unwrap().similars.unwrap().len(), 0);
    }

    /// The height of `docs/design/UX-DETAIL-SIMILAR.md` section 2.
    #[test]
    fn heights() {
        assert_eq!(section_height(0, 936.0), 0.0);
        let cw = card_w(936.0);
        assert!((cw - 301.333).abs() < 0.01);
        assert!((card_h(cw) - (cw * 9.0 / 16.0 + 138.0)).abs() < 0.001);
        let one = 32.0 + 44.0 + card_h(cw);
        assert!((section_height(1, 936.0) - one).abs() < 0.001);
        assert!((section_height(3, 936.0) - one).abs() < 0.001);
        assert!((section_height(7, 936.0) - (32.0 + 44.0 + 3.0 * card_h(cw) + 2.0 * 16.0)).abs() < 0.001);
        assert!((section_height(7, 936.0) - 1030.5).abs() < 0.01);
        // 7 cards: 3, 3, 1, the last one on the left.
        let r: Vec<Rect> = (0..7).map(|i| card_rect(i, 32.0, 100.0, 936.0)).collect();
        assert_eq!((r[0].top(), r[2].top(), r[3].top(), r[6].left()), (r[1].top(), r[1].top(), r[4].top(), 32.0));
        assert!(r[3].top() > r[0].bottom() && r[6].top() > r[3].bottom());
        assert!((r[2].right() - (32.0 + 936.0)).abs() < 0.01);
        assert!((r[6].bottom() - (100.0 + section_height(7, 936.0))).abs() < 0.01);
    }
}
