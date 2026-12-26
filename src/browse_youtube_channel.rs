//! The channel page of the YouTube tab (Y-CHANNEL, REQ-YT-170 to 174, `docs/design/Y-CHANNEL.md`).
//!
//! - This file has the state of one open channel and its header: 返回, the picture, the name, the
//!   handle, the subscribers and the number of videos, the 已訂閱 mark and the tabs. The cards under
//!   it are a grid page of `browse_youtube` (`Sec::Channel`), which also sends the requests.
//! - Read only: 已訂閱 is a text, there is no button that changes the account (decision 199).
//! - Not shown: the description, the links and the banner of the channel, and its other tabs.

use crate::browse_home;
use crate::browse_youtube::{EMPTY_FEED, EMPTY_LISTS};
use crate::browse_youtube_watch::SUBSCRIBED;
use crate::theme::youtube as st;
use crate::youtube_catalog::{ChannelInfo, ChannelTab, ChannelTabKind};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureId, Vec2};

/// A channel with neither a videos nor a playlists tab (REQ-YT-170 (c)).
pub const NO_VIDEOS: &str = "這個頻道沒有影片";

/// The line with 返回, the picture, the line with the tabs; the header is all of them.
const BACK_H: f32 = 40.0;
const AVATAR: f32 = 72.0;
const TABS_H: f32 = 56.0;
pub const HEAD_H: f32 = BACK_H + AVATAR + TABS_H;
/// The space between the picture and the texts, between two tabs, above the tabs.
const TEXT_GAP: f32 = 18.0;
const TAB_GAP: f32 = 28.0;
const TAB_TOP: f32 = 8.0;
const TAB_H: f32 = 36.0;
/// The line under the selected tab.
const TAB_LINE_H: f32 = 3.0;
const FONT_NAME: f32 = 26.0;

/// An item of the header that can have the keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    Back,
    /// A tab, by its index in `Channel::tabs`.
    Tab(usize),
}

/// One open channel.
#[derive(Debug)]
pub struct Channel {
    pub id: String,
    /// The name on the link that was pressed, until the answer comes.
    given: String,
    info: Option<ChannelInfo>,
    /// The tab shown.
    pub tab: usize,
}

impl Channel {
    pub fn new(id: String, name: String) -> Channel {
        Channel { id, given: name, info: None, tab: 0 }
    }

    /// The answer came: the videos tab is shown, else the first one there is (REQ-YT-172).
    pub fn set_info(&mut self, info: ChannelInfo) {
        self.tab = info.tabs.iter().position(|t| t.kind == ChannelTabKind::Videos).unwrap_or(0);
        self.info = Some(info);
    }

    pub fn name(&self) -> &str {
        self.info.as_ref().and_then(|i| i.name.as_deref()).unwrap_or(&self.given)
    }

    /// Empty: not known yet, or the channel has none that is shown.
    pub fn tabs(&self) -> &[ChannelTab] {
        self.info.as_ref().map_or(&[], |i| &i.tabs)
    }

    /// The tab to ask for. None: the header is asked for first.
    pub fn shown_tab(&self) -> Option<&ChannelTab> {
        self.tabs().get(self.tab)
    }

    /// The text of a page without an item.
    pub fn empty_text(&self) -> &'static str {
        match self.shown_tab().map(|t| t.kind) {
            None => NO_VIDEOS,
            Some(ChannelTabKind::Videos) => EMPTY_FEED,
            Some(ChannelTabKind::Playlists) => EMPTY_LISTS,
        }
    }

    /// Draw the header in `r`. `ring`: the item with the focus ring. Returns the item that was
    /// pressed.
    pub fn draw(&self, ui: &egui::Ui, r: Rect, ring: Option<Head>, tex: &mut dyn FnMut(&egui::Context, &str, &str) -> Option<TextureId>) -> Option<Head> {
        let p = ui.painter_at(r);
        let mut hit = None;
        let mut item = |h: Head, r: Rect| {
            let resp = ui.interact(r, egui::Id::unique(("yt-channel", matches!(h, Head::Back), if let Head::Tab(i) = h { i } else { 0 })), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                hit = Some(h);
            }
            if ring == Some(h) {
                browse_home::focus_ring(&p, r, 6.0);
            }
            resp.hovered()
        };
        let one_line = |text: &str, size: f32, color: Color32, width: f32| {
            let mut job = egui::text::LayoutJob::simple(text.to_string(), FontId::proportional(size), color, width.max(40.0));
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            p.layout_job(job)
        };
        let (left, right) = (r.left() + st::PAD, r.right() - st::PAD);

        let g = one_line("‹ 返回", st::FONT_NAV - 2.0, Color32::PLACEHOLDER, 200.0);
        let back = Rect::from_min_size(Pos2::new(left, r.top() + (BACK_H - g.size().y) / 2.0), g.size());
        let color = if item(Head::Back, back.expand2(Vec2::new(8.0, 5.0))) { Color32::WHITE } else { st::NAV_TEXT };
        p.galley(back.min, g, color);

        // The picture: grey while it loads. An answer without one: no space for it.
        let top = r.top() + BACK_H;
        let mut x = left;
        let url = self.info.as_ref().map(|i| i.avatar.as_deref());
        if url != Some(None) {
            let pic = Rect::from_min_size(Pos2::new(left, top), Vec2::splat(AVATAR));
            match url.flatten().and_then(|u| tex(ui.ctx(), &format!("avatar {u}"), u)) {
                Some(t) => browse_home::rounded_image(&p, t, pic, AVATAR / 2.0),
                None => {
                    p.circle_filled(pic.center(), AVATAR / 2.0, st::THUMB_BG);
                }
            }
            x = pic.right() + TEXT_GAP;
        }

        // The name with the 已訂閱 mark (a text, not a button), then the handle and the numbers.
        let mark = self.info.as_ref().filter(|i| i.subscribed).map(|_| p.layout_no_wrap(SUBSCRIBED.to_string(), FontId::proportional(st::FONT_BADGE), st::NAV_TEXT));
        let name = one_line(self.name(), FONT_NAME, Color32::WHITE, right - x - mark.as_ref().map_or(0.0, |g| g.size().x + 40.0));
        let facts = self.info.as_ref().map(|i| i.handle.iter().chain(&i.facts).map(String::as_str).collect::<Vec<_>>().join(" · ")).filter(|t| !t.is_empty());
        let facts = facts.map(|t| one_line(&t, st::FONT_META + 1.0, st::TEXT_DIM, right - x));
        let h = name.size().y + facts.as_ref().map_or(0.0, |g| g.size().y + 6.0);
        let y = top + (AVATAR - h) / 2.0;
        let line = Rect::from_min_size(Pos2::new(x, y), name.size());
        p.galley(line.min, name, Color32::WHITE);
        if let Some(g) = mark {
            let m = Rect::from_min_size(Pos2::new(line.right() + 26.0, line.center().y - g.size().y / 2.0), g.size());
            p.rect_stroke(m.expand2(Vec2::new(10.0, 4.0)), 6.0, Stroke::new(1.0, st::CHIP_HOVER), StrokeKind::Inside);
            p.galley(m.min, g, st::NAV_TEXT);
        }
        if let Some(g) = facts {
            p.galley(Pos2::new(x, line.bottom() + 6.0), g, st::TEXT_DIM);
        }

        // The tabs: the selected one is white, with a line under it.
        let mut x = left;
        for (i, t) in self.tabs().iter().enumerate() {
            let w = p.layout_no_wrap(t.title.clone(), FontId::proportional(st::FONT_NAV), Color32::WHITE).size().x;
            let b = Rect::from_min_size(Pos2::new(x, top + AVATAR + TAB_TOP), Vec2::new(w, TAB_H));
            let hover = item(Head::Tab(i), b.expand2(Vec2::new(8.0, 0.0)));
            let on = i == self.tab;
            p.text(b.center(), Align2::CENTER_CENTER, &t.title, FontId::proportional(st::FONT_NAV), if on || hover { Color32::WHITE } else { st::TEXT_DIM });
            if on {
                p.rect_filled(Rect::from_min_max(Pos2::new(b.left(), b.bottom() - TAB_LINE_H), b.max), 0.0, Color32::WHITE);
            }
            x = b.right() + TAB_GAP;
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse_youtube::{FakeYt, Key, ListPage, Page, Res, Sec, Yt, YtPlaylist, YtSource, Zone, END_OF_LIST};
    use crate::browse_youtube_watch::{Item, WatchData};
    use crate::youtube_catalog::Continuation;
    use eframe::egui::{Event, Modifiers, PointerButton, Shape};
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);

    /// The fake with a list of the calls of the channel pages.
    struct Spy {
        inner: FakeYt,
        calls: Mutex<Vec<String>>,
    }

    impl Spy {
        fn note(&self, s: String) {
            self.calls.lock().unwrap().push(s);
        }
        /// The calls since the last time.
        fn calls(&self) -> Vec<String> {
            std::mem::take(&mut self.calls.lock().unwrap())
        }
    }

    impl YtSource for Spy {
        fn home(&self) -> Res<Page> {
            self.inner.home()
        }
        fn subscriptions(&self) -> Res<Page> {
            self.inner.subscriptions()
        }
        fn playlists(&self) -> Res<Vec<YtPlaylist>> {
            self.inner.playlists()
        }
        fn playlist(&self, id: &str) -> Res<Page> {
            self.note(format!("playlist:{id}"));
            self.inner.playlist(id)
        }
        fn search(&self, term: &str) -> Res<Page> {
            self.inner.search(term)
        }
        fn more(&self, next: &Continuation) -> Res<Page> {
            self.note(format!("more:{}", next.token));
            self.inner.more(next)
        }
        fn watch(&self, id: &str) -> Res<WatchData> {
            self.inner.watch(id)
        }
        fn channel(&self, id: &str) -> Res<ChannelInfo> {
            self.note(format!("channel:{id}"));
            self.inner.channel(id)
        }
        fn channel_videos(&self, tab: &ChannelTab) -> Res<Page> {
            self.note(format!("videos:{}:{}", tab.browse_id, tab.params));
            self.inner.channel_videos(tab)
        }
        fn channel_playlists(&self, tab: &ChannelTab) -> Res<ListPage> {
            self.note(format!("lists:{}:{}", tab.browse_id, tab.params));
            self.inner.channel_playlists(tab)
        }
        fn more_playlists(&self, next: &Continuation) -> Res<ListPage> {
            self.note(format!("more-lists:{}", next.token));
            self.inner.more_playlists(next)
        }
        fn channel_playlist(&self, id: &str) -> Res<Page> {
            self.note(format!("channel-playlist:{id}"));
            self.inner.channel_playlist(id)
        }
    }

    /// The YouTube home in a window.
    struct Win {
        y: Yt,
        spy: Arc<Spy>,
        ctx: egui::Context,
        /// The clock of the animations.
        now: Instant,
        texts: Vec<(String, Rect)>,
    }

    impl Win {
        fn new(state: Option<&str>) -> Win {
            let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse");
            let spy = Arc::new(Spy { inner: FakeYt::load(&dir).unwrap().with_state(state), calls: Mutex::default() });
            let mut y = Yt::new(spy.clone(), Arc::new(|| {})).sync();
            y.enter();
            let mut w = Win { y, spy, ctx: egui::Context::default(), now: Instant::now(), texts: Vec::new() };
            w.frames(2);
            w
        }

        /// The page of the channel `id`, opened from the home.
        fn channel(id: &str, state: Option<&str>) -> Win {
            let mut w = Win::new(state);
            w.y.open_channel(id.into(), "連結上的名稱".into(), "card");
            w.frames(3);
            w
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.y.poll();
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), events, ..Default::default() };
            self.now += Duration::from_millis(16);
            let (y, now) = (&mut self.y, self.now);
            let mut out = self.ctx.run_ui(raw, |ui| {
                y.scroll_input(ui.ctx(), now, true, None);
                y.draw(ui, Rect::from_min_size(Pos2::ZERO, SCREEN), now, &mut |_, _, _| None);
            });
            out.textures_delta.clear();
            fn walk(s: &Shape, v: &mut Vec<(String, Rect)>) {
                match s {
                    Shape::Text(t) => v.push((t.galley.text().to_string(), Rect::from_min_size(t.pos, t.galley.size()))),
                    Shape::Vec(l) => l.iter().for_each(|x| walk(x, v)),
                    _ => {}
                }
            }
            self.texts.clear();
            out.shapes.iter().for_each(|c| walk(&c.shape, &mut self.texts));
        }

        fn frames(&mut self, n: usize) {
            (0..n).for_each(|_| self.frame(Vec::new()));
        }

        /// The scrolling came to its end.
        fn settle(&mut self) {
            self.now += Duration::from_secs(1);
            self.frames(3);
        }

        fn find(&self, text: &str) -> Option<Rect> {
            self.texts.iter().find(|(t, _)| t == text).map(|(_, r)| *r)
        }

        fn click(&mut self, text: &str) {
            let pos = self.find(text).unwrap_or_else(|| panic!("no {text}: {:?}", self.texts)).center();
            let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            self.frame(vec![Event::PointerMoved(pos)]);
            self.frame(vec![button(true)]);
            self.frame(vec![button(false)]);
            self.frames(3);
        }

        fn key(&mut self, k: Key) {
            self.y.key(k);
            self.frames(3);
        }

        fn cards(&self) -> usize {
            self.y.cards_of(&self.y.cur).len()
        }

        fn lists(&self) -> usize {
            self.y.lists_of(&self.y.cur).len()
        }

        /// `scroll=` of the layout line: where the scrolling ends.
        fn scroll(&self) -> String {
            let l = self.y.layout_line.as_ref().unwrap();
            l.split(' ').find(|p| p.starts_with("scroll=")).unwrap().to_string()
        }
    }

    /// REQ-YT-170 (1) to (3): the channel first, then its tab with the values of the answer.
    #[test]
    fn requests_and_the_first_tab() {
        let mut w = Win::new(None);
        w.click("夜市料理研究室");
        assert_eq!(w.spy.calls(), ["channel:UCfake1", "videos:UCfake1:channel-videos1"]);
        assert!(w.y.shows_channel() && w.y.take_play().is_none(), "the card was not played");
        assert_eq!((w.cards(), w.lists()), (30, 0));

        let w = Win::channel("UCfake2", None);
        assert_eq!(w.spy.calls(), ["channel:UCfake2", "lists:UCfake2:channel-lists2"]);
        assert_eq!((w.cards(), w.lists()), (0, 3));
        assert!(w.find("影片").is_none() && w.find("播放清單").is_some());

        let w = Win::channel("UCfake3", None);
        assert_eq!(w.spy.calls(), ["channel:UCfake3"], "no second request");
        assert!(w.find(NO_VIDEOS).is_some());
    }

    /// REQ-YT-170 (a): the names of the search rows and of the recommended videos are links too.
    #[test]
    fn other_links() {
        let mut w = Win::new(None);
        w.y.open_search();
        w.y.query = "x".into();
        w.y.submit();
        w.frames(2);
        let c = w.y.cards_of(&Sec::Search)[0].clone();
        let row = w.texts.iter().find(|(t, _)| t.starts_with(&c.channel)).unwrap().1;
        let pos = Pos2::new(row.left() + 8.0, row.center().y);
        let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        for e in [Event::PointerMoved(pos), button(true), button(false)] {
            w.frame(vec![e]);
        }
        assert_eq!(w.y.channel().map(|x| x.id.clone()), c.channel_id);
        w.key(Key::Esc);
        assert_eq!(w.y.cur, Sec::Search);

        let mut w = Win::new(None);
        w.y.open_page(1);
        w.frames(3);
        let c = w.y.watch.as_ref().unwrap().data.as_ref().unwrap().related[0].clone();
        w.click(&c.channel);
        assert_eq!(w.y.channel().map(|x| x.id.clone()), c.channel_id);
        w.key(Key::Esc);
        assert_eq!(w.y.watch.as_ref().unwrap().focus, Item::Related(0));
    }

    /// REQ-YT-171: the texts of the answer, 已訂閱 without a request, and nothing else.
    #[test]
    fn header_texts() {
        let mut w = Win::channel("UCfake1", None);
        assert!(w.find("夜市料理研究室").is_some() && w.find("連結上的名稱").is_none());
        assert!(w.find("@nightmarket-lab · 1.2萬位訂閱者 · 66 部影片").is_some());
        w.spy.calls();
        w.click(SUBSCRIBED);
        assert!(w.spy.calls().is_empty() && w.y.shows_channel());
        for t in ["訂閱這個頻道", "稍後觀看", "加入佇列", "更多動作"] {
            assert!(w.find(t).is_none());
        }
        // No number of videos, no name, no mark.
        let w = Win::channel("UCfake9", None);
        assert!(w.find("連結上的名稱").is_some() && w.find("@fake · 881位訂閱者").is_some() && w.find(SUBSCRIBED).is_none());
        assert_eq!(w.cards(), 4);
        // Without a login the page is the same, without the mark.
        let w = Win::channel("UCfake1", Some("anon"));
        assert!(w.cards() == 30 && w.find(SUBSCRIBED).is_none());
    }

    /// REQ-YT-172 (3): the other tab, its next page, and back: the first tab is as it was.
    #[test]
    fn tabs() {
        let mut w = Win::channel("UCfake1", Some("anon"));
        w.key(Key::Down);
        w.settle();
        let at = w.scroll();
        assert_ne!(at, "scroll=0");
        w.spy.calls();
        w.y.zone = Zone::Head(Head::Tab(0));
        for k in [Key::Right, Key::Enter] {
            w.key(k);
        }
        assert_eq!(w.y.zone, Zone::Head(Head::Tab(1)));
        assert_eq!((w.spy.calls(), w.cards(), w.lists()), (vec!["lists:UCfake1:channel-lists1".to_string()], 0, 30));
        w.key(Key::Page(crate::browse_pagekeys::PageKey::End));
        w.settle();
        assert_eq!((w.spy.calls(), w.lists()), (vec!["more-lists:channellists1b".to_string()], 32));
        // A list of the channel needs no login, and `Esc` comes back to it.
        w.y.activate(0);
        w.frames(2);
        assert_eq!((w.spy.calls(), w.cards(), w.y.nav_index()), (vec!["channel-playlist:PLfake2".to_string()], 5, None));
        assert!(w.y.heading().contains("第 1 輯"));
        w.key(Key::Esc);
        assert_eq!((w.y.shows_channel(), w.lists()), (true, 32));
        w.y.zone = Zone::Head(Head::Tab(0));
        w.key(Key::Enter);
        assert_eq!((w.spy.calls(), w.cards()), (Vec::new(), 30));
        assert_eq!((w.scroll(), w.y.focus_of(&w.y.cur)), (at, 3));
        // The keys between the cards, the tabs, 返回 and the bar.
        w.key(Key::Down);
        assert_eq!(w.y.zone, Zone::Grid);
        w.key(Key::Up);
        assert_eq!(w.y.zone, Zone::Head(Head::Tab(0)));
        w.key(Key::Up);
        assert_eq!((w.y.zone, w.y.key(Key::Up)), (Zone::Head(Head::Back), crate::browse_youtube::KeyOut::Bar));
    }

    /// REQ-YT-173 (1) to (4).
    #[test]
    fn videos_and_the_next_pages() {
        let mut w = Win::channel("UCfake1", None);
        w.spy.calls();
        let c = w.y.cards_of(&w.y.cur)[0].clone();
        assert!(c.channel.is_empty() && w.find(&c.title).is_some());
        assert_eq!(w.y.share(1), Some(0.25));
        for (n, more) in [(60, vec!["more:channel1b"]), (66, vec!["more:channel1c"]), (66, vec![])] {
            w.key(Key::Page(crate::browse_pagekeys::PageKey::End));
            w.settle();
            assert_eq!((w.cards(), w.spy.calls()), (n, more.iter().map(|m| m.to_string()).collect::<Vec<_>>()));
        }
        w.settle();
        assert!(w.find(END_OF_LIST).is_some());
        // It plays at once, with the name of the page; the page stays.
        w.y.activate(0);
        assert_eq!(w.y.take_play().map(|p| p.0), Some("vid-500".to_string()));
        assert_eq!(w.y.playing_card().unwrap().channel, "夜市料理研究室");
        assert!(w.y.shows_channel());
        w.y.open_playing_channel();
        assert!(w.spy.calls().is_empty(), "this channel is shown already");
    }

    /// REQ-YT-174 (1): the position and the focus of the page under it. `Esc` and 返回.
    #[test]
    fn back_to_the_page_as_it_was() {
        for mouse in [false, true] {
            let mut w = Win::new(None);
            w.key(Key::Right);
            for _ in 0..3 {
                w.key(Key::Down);
            }
            w.settle();
            let was = (w.scroll(), w.y.zone, w.y.focus_of(&Sec::Home));
            assert!(was.0 != "scroll=0" && was.2 > 8);
            w.y.open_channel("UCfake1".into(), "x".into(), "card");
            w.frames(3);
            if mouse { w.click("‹ 返回") } else { w.key(Key::Esc) }
            assert_eq!((w.y.cur.clone(), w.scroll(), w.y.zone, w.y.focus_of(&Sec::Home)), (Sec::Home, was.0, was.1, was.2));
            assert!(w.y.channel().is_none());
        }
    }

    /// REQ-YT-174 (2): from the watch page with a key and back to it. The video that plays keeps its
    /// page under the channel page, and 展開 shows it.
    #[test]
    fn from_the_watch_page_and_back() {
        let mut w = Win::new(None);
        w.y.open_page(0);
        w.frames(3);
        w.key(Key::Down);
        assert_eq!(w.y.watch.as_ref().unwrap().focus, Item::Channel);
        w.key(Key::Enter);
        assert!(w.y.shows_channel() && w.y.watch.is_none());
        w.key(Key::Esc);
        let page = w.y.watch.as_ref().unwrap();
        assert_eq!((page.card.video_id.as_str(), page.focus), ("vid-001", Item::Channel));

        w.y.watch.as_mut().unwrap().play_now();
        assert!(w.y.take_play().is_some());
        w.key(Key::Enter);
        assert!(w.y.shows_channel() && !w.y.shows_playing());
        assert_eq!(w.y.playing_card().unwrap().video_id, "vid-001");
        w.y.stopped("vid-001", 40.0, Some(300.0));
        w.y.expand();
        assert!(w.y.shows_playing());
        assert_eq!(w.y.watch.as_ref().unwrap().pos, 40.0);
        // Back goes through the channel page.
        w.key(Key::Esc);
        assert!(w.y.shows_channel());
        assert!(w.y.playing_card().is_some());
        w.key(Key::Esc);
        assert_eq!(w.y.cur, Sec::Home);
    }

    /// `Shift`+`N` while a channel page covers the watch page: the channel page stays.
    #[test]
    fn the_next_video_under_a_channel_page() {
        let mut w = Win::new(None);
        w.y.open_page(0);
        w.frames(2);
        w.y.watch.as_mut().unwrap().play_now();
        w.y.take_play();
        w.y.open_channel("UCfake2".into(), "x".into(), "watch");
        w.frames(2);
        assert!(w.y.can_step(true) && w.y.step_video(true));
        assert!(w.y.shows_channel() && w.y.wants_play());
        w.key(Key::Esc);
        assert_eq!(w.y.watch.as_ref().unwrap().card.video_id, "vid-001");
        // The left list closes every channel page.
        w.y.open_channel("UCfake1".into(), "x".into(), "watch");
        w.y.pick_nav(1);
        assert!(w.y.channel().is_none() && w.y.watch.is_none() && w.y.cur == Sec::Subs);
    }
}
