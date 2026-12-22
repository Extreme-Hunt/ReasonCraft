//! Buttons, toggles and choices are at least 24 points high, everywhere.

use eframe::egui::{Color32, Rect, Role, Shape};
use egui_kittest::kittest::{NodeT, Queryable};
use reasoncraft::ReasonCraftApp;
use reasoncraft::actions::Action;
use reasoncraft::app::RibbonTab;
use reasoncraft::doc_tab::DocTab;
use reasoncraft::export::{ExportFormat, Fit};
use reasoncraft::file_ops::Modal;
use reasoncraft::i18n::t;
use reasoncraft::settings::TextTab;
use reasoncraft::theme::ThemeChoice;
use reasoncraft_core::examples::{Example, example};

use crate::common::{self, H};
use crate::dialog_buttons::fill_of;

/// The controls on show that are lower than 24 points.
fn low(h: &H, place: &str) -> Vec<String> {
    let roles = [Role::Button, Role::RadioButton, Role::CheckBox, Role::Tab];
    let mut found = 0;
    let mut out = Vec::new();
    for n in h.root().children_recursive() {
        let node = n.accesskit_node();
        if !roles.contains(&node.role()) {
            continue;
        }
        found += 1;
        // A twentieth for the rounding to pixels.
        if n.rect().height() < 23.95 {
            let name = node.label().unwrap_or_default();
            out.push(format!("{place}: {name:?} {}", n.rect().height()));
        }
    }
    assert!(found > 5, "{place} has controls");
    out
}

#[test]
fn no_control_is_lower_than_24_points() {
    let doc = example(Example::Reasoning, "en");
    let mut h = common::harness(common::app_with_doc(doc));
    let other = DocTab::new();
    h.state_mut().tabs.push(other);
    h.run();
    let mut all = Vec::new();
    for tab in [
        RibbonTab::Home,
        RibbonTab::Insert,
        RibbonTab::Evaluate,
        RibbonTab::View,
        RibbonTab::Export,
        RibbonTab::Help,
    ] {
        h.state_mut().ribbon_tab = tab;
        h.run();
        all.extend(low(&h, &format!("{tab:?}")));
    }
    for tab in [
        TextTab::Outline,
        TextTab::Essay,
        TextTab::Check,
        TextTab::Snippets,
        TextTab::Help,
    ] {
        h.state_mut().settings.text_tab = tab;
        h.run();
        all.extend(low(&h, &format!("{tab:?}")));
    }
    h.state_mut().push(Action::OpenFind { replace: true });
    h.run();
    all.extend(low(&h, "Find"));
    h.state_mut().push(Action::OpenExport(ExportFormat::Png));
    h.run();
    all.extend(low(&h, "Export"));
    h.state_mut().export_dialog = None;
    h.state_mut().modal = Some(Modal::ResetSettings);
    h.run();
    all.extend(low(&h, "Reset"));
    h.state_mut().modal = None;
    h.state_mut().ribbon_tab = RibbonTab::File;
    h.run();
    for page in [
        "backstage.document",
        "backstage.settings",
        "backstage.about",
    ] {
        h.get_by_label(&t(page)).click();
        h.run();
        all.extend(low(&h, page));
    }
    all.sort();
    all.dedup();
    assert!(all.is_empty(), "{}", all.join("\n"));
}

/// The commands of the File page that ask something first say so.
#[test]
fn file_commands_that_open_a_dialog_end_in_an_ellipsis() {
    let mut app = ReasonCraftApp::new_for_test();
    app.ribbon_tab = RibbonTab::File;
    let h = common::harness(app);
    for id in ["file.open", "file.import_argdown", "file.save_as"] {
        let label = t(reasoncraft::commands::get(id).label);
        assert!(label.ends_with('…'), "{id}: {label}");
        h.get_by_label(&label);
    }
    assert!(t("settings.reset").ends_with('…'));
}

/// In both themes, the text of a switch that is on has the usual text
/// colour, and a switch has an edge whether it is on or off, in the panels
/// and in the ribbon.
#[test]
fn switches_have_readable_text_and_an_edge() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let mut app = ReasonCraftApp::new_for_test();
        app.settings.theme = theme;
        app.settings.outline.labels = true;
        app.settings.outline.notes = false;
        app.settings.show_numbers = false;
        app.ribbon_tab = RibbonTab::View;
        let h = common::harness(app);
        let tk = h.state().tokens;
        assert_eq!(tk.dark, theme == ThemeChoice::Dark);
        let labels = [
            ("outline.toggle.labels", tk.accent),
            ("outline.toggle.notes", tk.edge),
            ("action.numbers", tk.edge),
        ];
        for (key, edge) in labels {
            let name = t(key);
            let node =
                common::buttons(&h).find(|n| n.accesskit_node().label().as_ref() == Some(&name));
            let rect = node.unwrap_or_else(|| panic!("{name}")).rect();
            let (text, stroke) = painted(&h, rect);
            assert_eq!(text, Some(tk.box_text), "{name}: text");
            assert_eq!(stroke, Some(edge), "{name}: edge");
        }
    }
}

/// The colours of the text and of the edge painted for the control at `at`.
fn painted(h: &H, at: Rect) -> (Option<Color32>, Option<Color32>) {
    let (mut text, mut edge) = (None, None);
    let shapes = h.output().shapes.iter().map(|s| &s.shape);
    for shape in shapes {
        match shape {
            Shape::Text(t) if at.contains(t.pos + t.galley.rect.center().to_vec2()) => {
                let own = t.galley.job.sections[0].format.color;
                let own = if own == Color32::PLACEHOLDER {
                    t.fallback_color
                } else {
                    own
                };
                text = Some(t.override_text_color.unwrap_or(own));
            }
            Shape::Rect(r)
                if r.stroke.width > 0.0
                    && (r.rect.center() - at.center()).length() < 1.5
                    && (r.rect.size() - at.size()).length() < 4.0 =>
            {
                edge = Some(r.stroke.color);
            }
            _ => {}
        }
    }
    (text, edge)
}

/// A number field looks like a text field, not like a button: white in the
/// light theme, and with an edge.
#[test]
fn number_fields_look_like_text_fields() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let mut app = ReasonCraftApp::new_for_test();
        app.settings.theme = theme;
        app.settings.page_setup.fit = Fit::Tile { scale: 1.0 };
        let mut h = common::harness(app);
        let field = h.ctx.global_style().visuals.text_edit_bg_color();
        let edge = h.state().tokens.edge;
        if theme == ThemeChoice::Light {
            assert_eq!(field, Color32::WHITE);
        }
        let check = |h: &H, key: &str| {
            let rect = h.get_by_role_and_label(Role::SpinButton, &t(key)).rect();
            assert_eq!(fill_of(h, rect), field, "{key}, {theme:?}");
            assert_eq!(painted(h, rect).1, Some(edge), "{key}, {theme:?}");
        };
        h.state_mut().push(Action::OpenPageSetup);
        h.run();
        check(&h, "export.page.scale_name");
        check(&h, "export.page.margin_name");
        h.state_mut().export_dialog = None;
        h.state_mut().ribbon_tab = RibbonTab::File;
        h.run();
        h.get_by_label(&t("backstage.settings")).click();
        h.run();
        check(&h, "settings.autosave_interval");
    }
}
