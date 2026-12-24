//! The 提醒我 bell (UX-REMIND, REQ-UX-082, lead decision 175).
//!
//! - Where: the button row of the details page of a title that is not out yet (between the play
//!   button and 我的清單, `browse_details::row_buttons`), and the billboard of such a title (left
//!   of 更多資訊, `browse_home::Head::buttons`).
//! - Not out yet: Falcor `availability.isPlayable` is false (`DetailsExtra::playable`,
//!   `Billboard::playable`). A title with no value is out: no bell. A service whose
//!   `Source::remind_supported` is false has no bell.
//! - State: the text of the button is 提醒我 while no reminder is set and 已設定提醒 while it is
//!   set. The first state is the `inRemindMeList` of the details (`DetailsExtra::in_remind_list`,
//!   none: not set); the answer of a press replaces it. The billboard has no first state (not
//!   set).
//! - A press sends one `Job::Remind` (`Source::set_reminder`); the bell takes no press until the
//!   reply. A failed request leaves the state as it was, shows one line at the bottom and logs
//!   one line. No log line has a title or an id.

use crate::browse::{Job, Model};
use crate::catalog::TitleRef;
use crate::service::{Res, ServiceId, TitleKey};
use std::collections::{BTreeSet, HashMap};
use std::time::Instant;

/// Text of the bell while no reminder is set (also its tooltip and name for a screen reader).
pub const REMIND_ADD: &str = "提醒我";
/// Text of the bell while the reminder is set.
pub const REMIND_ON: &str = "已設定提醒";

/// Reminder state of the browse window (`Model::reminders`).
#[derive(Default)]
pub struct Reminders {
    /// The services whose `Source::remind_supported` is true (set at the start).
    pub supported: BTreeSet<ServiceId>,
    /// Changes sent and not answered yet: the bell takes no press until the reply.
    pub busy: HashMap<TitleKey, Instant>,
    /// The state the last answer gave, by title. It wins over the state of the details.
    pub state: HashMap<TitleKey, bool>,
}

/// The state of the bell of a title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemindButton {
    /// A reminder is set.
    pub on: bool,
    /// A change was sent: the bell waits for the reply.
    pub busy: bool,
}

impl RemindButton {
    /// The text of the button: the state it shows.
    pub fn label(self) -> &'static str {
        if self.on { REMIND_ON } else { REMIND_ADD }
    }

    /// For log lines: `add`, `on` or `busy`.
    pub fn name(self) -> &'static str {
        match (self.busy, self.on) {
            (true, _) => "busy",
            (false, true) => "on",
            (false, false) => "add",
        }
    }
}

impl Model {
    /// The bell of `key` for a title with `playable` and a first state `first`. None: no bell.
    fn remind_of(&self, key: &TitleKey, playable: Option<bool>, first: Option<bool>) -> Option<RemindButton> {
        if playable != Some(false) || !self.reminders.supported.contains(&key.service) {
            return None;
        }
        let on = self.reminders.state.get(key).copied().or(first).unwrap_or(false);
        Some(RemindButton { on, busy: self.reminders.busy.contains_key(key) })
    }

    /// The bell of the details page of `key`. None: the page is not that title, its details are
    /// not there, the title is out, or the service has no reminders.
    pub fn remind_button(&self, key: &TitleKey) -> Option<RemindButton> {
        let d = self.details.as_ref().filter(|d| d.key == *key)?;
        let x = d.data.as_ref()?;
        self.remind_of(key, x.extra.playable, x.extra.in_remind_list)
    }

    /// The bell of the billboard on the page. None: no bell there.
    pub fn billboard_remind(&self) -> Option<RemindButton> {
        let (service, b) = self.home.head.shown()?;
        self.remind_of(&TitleKey::new(service, b.item.id.clone()), b.playable, b.in_remind_list)
    }

    /// A press of the bell of `item` (`via`: `details` or `billboard`): set the reminder, or take
    /// it off when it is set. One request; none while one for the title is in flight.
    pub fn remind_press(&mut self, service: ServiceId, item: &TitleRef, via: &str, now: Instant) {
        let key = TitleKey::new(service, item.id.clone());
        let button = if via == "billboard" { self.billboard_remind() } else { self.remind_button(&key) };
        let Some(b) = button else {
            self.log(now, format!("remind press via={via}: no bell"));
            return;
        };
        if b.busy {
            self.log(now, format!("remind press via={via}: busy"));
            return;
        }
        let add = !b.on;
        self.reminders.busy.insert(key, now);
        self.log(now, format!("remind send add={add} via={via}"));
        self.send(Job::Remind { service, item: item.clone(), add }, false);
    }

    /// `Enter` or a click on the bell of the details page.
    pub(crate) fn details_remind_press(&mut self, now: Instant) {
        let Some((service, item)) = self.details.as_ref().map(|d| (d.key.service, d.item.clone())) else { return };
        self.remind_press(service, &item, "details", now);
    }

    /// The reply of a `Job::Remind`: on success the state of the answer, else one line at the
    /// bottom and the bell as before.
    pub(crate) fn remind_done(&mut self, service: ServiceId, item: TitleRef, add: bool, r: Res<crate::service::Reminder>, now: Instant) {
        let key = TitleKey::new(service, item.id.clone());
        let ms = self.reminders.busy.remove(&key).map_or(0, |t| now.saturating_duration_since(t).as_millis());
        match r {
            Ok(a) => {
                self.log(now, format!("remind done add={add} on={} ms={ms}", a.on));
                self.reminders.state.insert(key, a.on);
                // `isInPlaylist` of the answer sets the 我的清單 button too (lead, issue 549).
                if let Some(in_list) = a.in_list {
                    self.remind_list_rows(service, &item, in_list, now);
                }
            }
            Err(e) => {
                self.log(now, format!("error remind add={add} ms={ms} ({e})"));
                self.notice = Some((format!("提醒沒有更新：{e}"), now));
            }
        }
    }

    /// The list rows take `in_list` of an answer, on the home and the 我的清單 page, as a list
    /// change does. Only when the state differs (`list_button`).
    fn remind_list_rows(&mut self, service: ServiceId, item: &TitleRef, in_list: bool, now: Instant) {
        let key = TitleKey::new(service, item.id.clone());
        if self.list_button(&key).is_some_and(|b| b.in_list != in_list) {
            self.list_answer_rows(service, item, in_list, now);
        }
    }

    /// Drop the reminder state of `service` (a profile switch or a removed service).
    pub(crate) fn drop_reminders(&mut self, service: ServiceId) {
        self.reminders.busy.retain(|k, _| k.service != service);
        self.reminders.state.retain(|k, _| k.service != service);
    }
}
