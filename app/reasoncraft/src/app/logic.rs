//! What the app does once per frame besides drawing: pick up background
//! work, take files handed over, answer a close request and autosave.
//! eframe calls it (`App::logic`) before each drawn frame, and alone while
//! the window is minimised or hidden: then there is no egui pass, and
//! input, time included, is that of the last drawn frame. Only the
//! window's state, such as a close request, is current.

use std::time::Duration;

use eframe::egui;

use super::ReasonCraftApp;
use crate::actions::{self, Action};

impl ReasonCraftApp {
    /// The work of one frame. Actions it queues run in the next drawn
    /// frame (see [`Self::draw`]).
    pub(super) fn run_logic(&mut self, ctx: &egui::Context) {
        self.egui_ctx = Some(ctx.clone());
        crate::fonts::poll(self, ctx);
        actions::poll_exports(self);
        actions::poll_images(self);
        crate::file_ops::poll_saves(self);
        crate::file_ops::poll_opens(self);
        crate::spell::poll(self);
        crate::instance::poll(self);
        self.answer_close_request(ctx);
        let now = self.clock.now();
        crate::recovery::tick(self, now);
        crate::crash_log::tell(self);
        self.send_close(ctx);
        self.wake_for_work(ctx);
    }

    /// The OS (or the title bar on macOS) asks to close the window. With
    /// nothing to ask about or wait for, eframe closes it after this frame:
    /// a normal exit. Otherwise the window stays and comes to the front,
    /// where [`Action::CloseWindow`] asks.
    fn answer_close_request(&mut self, ctx: &egui::Context) {
        let requested = ctx.input(|i| i.viewport().close_requested());
        if !requested || self.close_confirmed {
            return;
        }
        if !self.close_must_wait() {
            crate::recovery::shutdown(self);
            self.close_confirmed = true;
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        bring_to_front(ctx);
        // A close under way goes on as it is.
        if !crate::file_ops::window_closing(self) {
            self.pending.push(Action::CloseWindow);
        }
    }

    /// Whether closing now could lose something: unsaved work (an image
    /// being prepared included), saves, exports, an open dialog, files
    /// handed over that are not open yet, or actions not carried out.
    fn close_must_wait(&self) -> bool {
        self.tabs.iter().any(|t| t.has_unsaved_work())
            || !self.saves.settled()
            || self.export.busy()
            || !self.export.waiting_errors.is_empty()
            || self.dialog_open()
            || crate::instance::files_to_open(self) > 0
            || !self.pending.is_empty()
    }

    /// A window close needs the user (a question, or an error that stopped
    /// it): show the window, which may have been minimised meanwhile.
    pub(crate) fn close_needs_user(&self) {
        if let Some(ctx) = &self.egui_ctx {
            bring_to_front(ctx);
        }
    }

    /// Close the window if the last question of a close was answered.
    pub(super) fn send_close(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.close_now) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Ask for a frame when the next autosave is due, and soon while
    /// background work runs whose result a frame picks up.
    pub(super) fn wake_for_work(&self, ctx: &egui::Context) {
        if let Some(secs) = crate::recovery::due_in(self, self.clock.now()) {
            ctx.request_repaint_after(Duration::from_secs_f64(secs));
        }
        if self.jobs_busy() {
            // Look for the result again soon, without spinning.
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }
}

/// Show the window, also when it is minimised, and give it the focus where
/// the system allows that.
pub(crate) fn bring_to_front(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
}
