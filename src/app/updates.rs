//! "Check for updates": the Updates part of Settings, the version to announce on the
//! Settings button and the background check (see `crate::update`). Nothing here blocks the
//! window: the check runs on its own thread and wakes the window when GitHub answered.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, Ui};

use super::SlicerApp;
use super::frame::About;
use crate::ui::widgets::{self as w, Kind};
use crate::update::{self, Found, Prefs};

pub(super) type UpdateSlot = Arc<Mutex<Option<update::Checked>>>;

/// After a failed automatic check, the next try waits this long (no retry storm).
const RETRY_AFTER: Duration = Duration::from_secs(3600);

/// The state of the update check in the window.
pub(super) struct Updates {
    pub prefs: Prefs,
    /// The last answer (from this session or the cache of an earlier one).
    pub found: Option<Found>,
    pub job: Option<UpdateSlot>,
    /// The last check the person started by hand failed with this.
    pub error: Option<String>,
    /// The last check the person started finished (shows "newest version" or the news).
    pub manual_done: bool,
    /// No network at all (the `--screenshot` check).
    pub offline: bool,
    /// Asks for the releases; a test puts a stand-in here.
    pub check: fn(&str, bool) -> update::Checked,
    /// The automatic check does not try again before this moment.
    pub next_auto: Instant,
}

impl Updates {
    pub fn new(offline: bool) -> Self {
        let (prefs, found) = if offline { (Prefs::default(), None) } else { (Prefs::load(), update::cached()) };
        Self { prefs, found, job: None, error: None, manual_done: false, offline, check: update::check, next_auto: Instant::now() }
    }

    /// The newer version to announce on Settings (not one the person skipped).
    pub fn announced(&self) -> Option<&update::Release> {
        self.found.as_ref()?.newest().filter(|r| self.prefs.announces(r))
    }
}

impl SlicerApp {
    /// Starts a check on a background thread; `manual` when the person pressed the button.
    pub(super) fn start_update_check(&mut self, ctx: &egui::Context, manual: bool) {
        if self.updates.job.is_some() || self.updates.offline {
            return;
        }
        let slot: UpdateSlot = Arc::new(Mutex::new(None));
        let out = slot.clone();
        let etag = self.updates.prefs.etag.clone();
        let ctx = ctx.clone();
        let check = self.updates.check;
        std::thread::spawn(move || {
            let r = check(&etag, manual);
            *out.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
        if manual {
            self.updates.error = None;
            self.updates.manual_done = false;
        }
        self.updates.job = Some(slot);
    }

    /// Takes the answer of a finished check, and starts the daily automatic one.
    pub(super) fn poll_updates(&mut self, ctx: &egui::Context) {
        let done = self.updates.job.as_ref().and_then(|s| s.lock().unwrap().take());
        if let Some(c) = done {
            self.updates.job = None;
            match c.found {
                Ok(found) => {
                    let before = self.updates.announced().map(|r| r.version);
                    self.updates.found = Some(found);
                    self.updates.prefs.last_check = update::now_s();
                    if let Some(etag) = c.etag {
                        self.updates.prefs.etag = etag;
                    }
                    let _ = self.updates.prefs.save();
                    self.updates.manual_done = c.manual;
                    // A background check that found something new says so once in a
                    // toast too; the dot on Settings stays.
                    if !c.manual {
                        if let Some(r) = self.updates.announced().filter(|r| Some(r.version) != before) {
                            let text = format!("Version {} available", r.version);
                            self.toast(text);
                        }
                    }
                }
                Err(e) => {
                    if c.manual {
                        self.updates.error = Some(e);
                    }
                    // A failed automatic check stays quiet and tries again later.
                    self.updates.next_auto = Instant::now() + RETRY_AFTER;
                }
            }
        }
        let u = &self.updates;
        if !u.offline && u.job.is_none() && Instant::now() >= u.next_auto && u.prefs.due(update::now_s()) {
            self.updates.next_auto = Instant::now() + RETRY_AFTER;
            self.start_update_check(ctx, false);
        }
    }

    /// The Updates part of Settings. `Check now` and `Skip` act at once: they are no
    /// settings of the draft, which holds only `daily`.
    pub(super) fn updates_section(&mut self, ui: &mut Ui, daily: &mut bool) {
        w::value_row(ui, "This version", &format!("v{}", env!("CARGO_PKG_VERSION")), "");
        let newest = self.updates.found.as_ref().and_then(|f| f.newest()).cloned();
        if self.updates.job.is_some() {
            if w::progress(ui, None, "Asking GitHub") {
                // Its answer goes nowhere.
                self.updates.job = None;
            }
        } else if let Some(newest) = newest {
            w::value_row(ui, "New version", &format!("v{}", newest.version), "");
            ui.horizontal(|ui| {
                if w::button(ui, Kind::Secondary, "Download", "Open the release page in your browser", None).clicked() {
                    self.open_link(&newest.url);
                }
                if self.updates.prefs.announces(&newest) {
                    if w::button(ui, Kind::Secondary, "Skip", "Stay quiet until a newer one is out", None).clicked() {
                        self.updates.prefs.skip = newest.version.to_string();
                        let _ = self.updates.prefs.save();
                    }
                } else if w::button(ui, Kind::Secondary, "Remind me", "Announce this version again", None).clicked() {
                    self.updates.prefs.skip.clear();
                    let _ = self.updates.prefs.save();
                }
            });
        } else {
            let state = if self.updates.found.is_some() { "Up to date" } else { "Not checked yet" };
            let last = self.updates.prefs.last_check;
            let last = if last > 0 { format!("Last checked {}", fmt_local(last)) } else { String::new() };
            if w::action_row(ui, state, "", &last, "Check now", "Ask GitHub for a newer version") {
                let ctx = ui.ctx().clone();
                self.start_update_check(&ctx, true);
            }
        }
        if let Some(e) = &self.updates.error {
            w::problem(ui, e, "");
        }
        w::checkbox(ui, daily, "Check daily", "Only the program's version number is sent", None);
    }

    /// Opens a web address in the browser; a failure is a problem.
    pub(super) fn open_link(&mut self, url: &str) {
        // A test never starts a browser; it looks at the address.
        #[cfg(test)]
        if url.starts_with("https://") {
            self.opened.push(url.into());
            return;
        }
        if let Err(e) = update::open_in_browser(url) {
            self.report(About::Browser, "Can't open the browser", "Check the default browser, then try again.").cause = e;
        }
    }
}

/// A made-up answer for the review picture (`VINYL_SLICER_SHOT_STATE=update`): one
/// version newer than this one, with notes.
pub(super) fn demo_found() -> Found {
    let mut v = update::current();
    v.minor += 1;
    v.patch = 0;
    Found {
        newer: vec![update::Release {
            version: v,
            tag: format!("v{v}"),
            url: update::RELEASES_PAGE.into(),
            notes: "### Added\n- Example: a new feature of the next version\n- Example: another improvement\n\n### Fixed\n- Example: a corrected detail".into(),
            date: "2026-12-20".into(),
        }],
        this: None,
    }
}

/// A Unix time as local "YYYY-MM-DD HH:MM".
fn fmt_local(secs: u64) -> String {
    chrono::DateTime::from_timestamp(secs as i64, 0)
        .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}
