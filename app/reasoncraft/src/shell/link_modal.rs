//! The edit-link modal: a URL field with Save, Remove link and Cancel.
//! Esc or a click outside cancels.

use eframe::egui::{self, Key, Role, WidgetInfo};

use crate::actions::Action;
use crate::app::ReasonCraftApp;
use crate::i18n::t;
use crate::link::normalize_link;
use crate::shell::controls::{DialogButton, dialog_buttons, single_line};

/// Draw the link editor, if open, and queue the user's answer.
pub fn show(ctx: &egui::Context, app: &mut ReasonCraftApp) {
    let tk = app.tokens;
    let has_link = app.link_edit.as_ref().is_some_and(|e| {
        app.active_tab()
            .doc
            .boxes
            .get(&e.node)
            .is_some_and(|n| n.link.is_some())
    });
    let Some(edit) = app.link_edit.as_mut() else {
        return;
    };
    let frame = egui::Frame::popup(&ctx.global_style())
        .fill(tk.panel)
        .inner_margin(egui::Margin::same(20));
    let response = egui::Modal::new(egui::Id::unique("link_modal"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(420.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            crate::a11y::name_dialog(ui, &t("link.title"));
            let heading = egui::RichText::new(t("link.title")).strong().size(16.0);
            ui.label(heading.color(tk.box_text));
            let field_id = egui::Id::unique("link_modal_url");
            let field = single_line(&mut edit.text)
                .id(field_id)
                .hint_text(t("link.hint"))
                .desired_width(f32::INFINITY);
            let resp = ui.add(field);
            let label = t("link.url");
            resp.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &label));
            if std::mem::take(&mut edit.focus) {
                resp.request_focus();
            }
            if resp.changed() {
                edit.error = None;
            }
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if let Some(err) = &edit.error {
                ui.label(egui::RichText::new(err).color(tk.objection));
            }
            let mut answer = None;
            let buttons = vec![
                // A name of its own, so it differs from the title bar's Save.
                DialogButton::new(t("link.save"))
                    .named(t("link.save_link"))
                    .primary(true),
                DialogButton::new(t("link.remove")).enabled(has_link),
                DialogButton::new(t("link.cancel")),
            ];
            let row = dialog_buttons(ui, &tk, buttons);
            if row[0].clicked() || enter {
                match normalize_link(&edit.text) {
                    Ok(link) => answer = Some(Action::SetLink(link)),
                    Err(e) => {
                        edit.error = Some(e.message());
                        // Back to the field, to fix the link.
                        edit.focus = true;
                    }
                }
            } else if row[1].clicked() {
                answer = Some(Action::SetLink(None));
            } else if row[2].clicked() {
                answer = Some(Action::CloseLinkEdit);
            }
            answer
        });
    let close = response.should_close();
    let answer = response
        .inner
        .or_else(|| close.then_some(Action::CloseLinkEdit));
    if let Some(action) = answer {
        app.push(action);
    }
}
