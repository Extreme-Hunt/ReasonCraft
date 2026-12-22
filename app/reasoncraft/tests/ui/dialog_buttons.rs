//! Every dialog ends in one row of buttons: what confirms first, Cancel
//! last at the right edge, Tab going the same way. The answer Enter gives
//! is the one that stands out, and never the one that loses something.

use eframe::egui::{Color32, Event, Key, Modifiers, PointerButton, Rect, Shape, vec2};
use egui_kittest::Node;
use egui_kittest::kittest::NodeT;
use reasoncraft::ReasonCraftApp;
use reasoncraft::actions::Action;
use reasoncraft::export::{ExportFormat, ExportOptions, ExportRequest, PageSetup};
use reasoncraft::file_ops::{AfterSave, FakeDialogs, Modal};
use reasoncraft::i18n::t;
use reasoncraft::recovery::Orphans;
use reasoncraft_core::Item;

use crate::close_waits::close_while_exporting;
use crate::common::{self, H};

/// The dialog's button called `key`: the window behind, drawn first, may
/// have a control of that name too.
fn button<'h>(h: &'h H, key: &str) -> Node<'h> {
    let name = t(key);
    let nodes: Vec<_> = common::buttons(h).collect();
    let mut all = nodes.into_iter().rev();
    all.find(|n| n.accesskit_node().label() == Some(name.clone()))
        .unwrap_or_else(|| panic!("no {key}"))
}

/// The buttons named `names`, checked to stand in that order in one row,
/// and the fill of each.
fn row(h: &H, names: &[&str], what: &str) -> Vec<Color32> {
    let rects: Vec<Rect> = names.iter().map(|n| button(h, n).rect()).collect();
    for (pair, name) in rects.windows(2).zip(names) {
        assert!(pair[0].right() < pair[1].left(), "{what}: after {name}");
        assert_eq!(pair[0].top(), pair[1].top(), "{what}: {name}");
    }
    rects.iter().map(|r| fill_of(h, *r)).collect()
}

/// The fill painted for the control at `rect`.
pub(crate) fn fill_of(h: &H, rect: Rect) -> Color32 {
    fn walk(s: &Shape, rect: Rect, out: &mut Option<Color32>) {
        match s {
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, rect, out)),
            Shape::Rect(r)
                if r.fill != Color32::TRANSPARENT
                    && (r.rect.center() - rect.center()).length() < 1.5
                    && (r.rect.size() - rect.size()).length() < 4.0 =>
            {
                *out = Some(r.fill);
            }
            _ => {}
        }
    }
    let mut out = None;
    for s in &h.output().shapes {
        walk(&s.shape, rect, &mut out);
    }
    out.unwrap_or_else(|| panic!("nothing painted at {rect:?}"))
}

fn focused_name(h: &H) -> String {
    let nodes = h.root().children_recursive();
    let mut focused = nodes.map(|n| n.accesskit_node()).filter(|n| n.is_focused());
    focused.next().and_then(|n| n.label()).unwrap_or_default()
}

/// Checks the dialog on show: the buttons `names` in order, only `primary`
/// filled with the accent, the last at the dialog's right edge, and Tab
/// from the first to the last.
fn check(h: &mut H, names: &[&str], primary: &str, what: &str) {
    let accent = h.state().tokens.accent;
    for (name, fill) in names.iter().zip(row(h, names, what)) {
        assert_eq!(fill == accent, *name == primary, "{what}: {name} {fill:?}");
    }
    button(h, names[0]).focus();
    h.run_steps(2);
    for name in &names[1..] {
        h.key_press(Key::Tab);
        h.run_steps(2);
        assert_eq!(focused_name(h), t(name), "{what}: Tab");
    }
}

fn request() -> ExportRequest {
    ExportRequest {
        format: ExportFormat::Png,
        options: ExportOptions::default(),
        page: PageSetup::default(),
    }
}

#[test]
fn every_message_has_its_buttons_in_order() {
    let new = || common::harness(ReasonCraftApp::new_for_test());
    let tab = new().state().tabs[0].recovery_key;
    let unsaved = |waiting| Modal::Unsaved {
        tab,
        window: false,
        waiting,
    };
    let save = ["unsaved.save_changes", "unsaved.discard", "unsaved.cancel"];
    let replace = ["replace.confirm", "replace.cancel"];
    let cases: [(&str, Modal, &[&str], &str); 7] = [
        ("unsaved", unsaved(false), &save, save[0]),
        ("waiting", unsaved(true), &save[1..], save[2]),
        (
            "replace",
            Modal::ConfirmReplace {
                tab,
                path: "a.rcraft".into(),
                then: AfterSave::Nothing,
                original_changed: false,
            },
            &replace,
            replace[1],
        ),
        (
            "export replace",
            Modal::ConfirmExportReplace {
                path: "a.png".into(),
                request: request(),
            },
            &replace,
            replace[1],
        ),
        (
            "reset",
            Modal::ResetSettings,
            &["settings.reset.confirm", "settings.reset.cancel"],
            "settings.reset.cancel",
        ),
        (
            "recover",
            Modal::Recover(Orphans::default()),
            &[
                "recovery.restore_all",
                "recovery.discard_all",
                "recovery.later",
            ],
            "recovery.restore_all",
        ),
        (
            "error",
            Modal::Error {
                title: "Title".into(),
                message: "Message".into(),
            },
            &["modal.ok"],
            "modal.ok",
        ),
    ];
    for (what, modal, names, primary) in cases {
        let mut h = new();
        // The prompt is about the tab on show.
        h.state_mut().tabs[0].recovery_key = tab;
        h.state_mut().modal = Some(modal);
        h.run_steps(4);
        check(&mut h, names, primary, what);
    }
    // This one needs work that runs, or it closes itself.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("map.png");
    let (mut h, hold) = close_while_exporting(&FakeDialogs::default(), file);
    let names = ["closing.work.quit", "unsaved.cancel"];
    check(&mut h, &names, names[1], "work running");
    hold.release();
}

/// The default button has the focus as a dialog opens, and still shows the
/// pointer over it and a press.
#[test]
fn a_focused_primary_button_shows_hover_and_press() {
    let mut h = common::harness(ReasonCraftApp::new_for_test());
    h.state_mut().modal = Some(Modal::ResetSettings);
    h.run();
    let name = "settings.reset.cancel";
    assert_eq!(focused_name(&h), t(name));
    let at = button(&h, name).rect();
    let rest = fill_of(&h, at);
    assert_eq!(rest, h.state().tokens.accent);
    h.event(Event::PointerMoved(at.center()));
    h.run();
    let hover = fill_of(&h, at);
    h.event(Event::PointerButton {
        pos: at.center(),
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.run();
    let press = fill_of(&h, at);
    assert!(rest != hover && hover != press && press != rest);
    // Away from it again, it is as before.
    h.event(Event::PointerMoved(at.center() - vec2(0.0, 60.0)));
    h.run();
    assert_eq!(fill_of(&h, at), rest);
}

#[test]
fn export_and_page_setup_end_in_cancel() {
    let cases = [
        (
            Action::OpenExport(ExportFormat::Pdf),
            "export.dialog.export",
        ),
        (Action::OpenPageSetup, "export.dialog.ok"),
    ];
    for (open, confirm) in cases {
        let mut h = common::harness(ReasonCraftApp::new_for_test());
        h.state_mut().push(open);
        h.run();
        check(&mut h, &[confirm, "export.dialog.cancel"], confirm, confirm);
    }
}

#[test]
fn the_link_field_ends_in_cancel() {
    let mut h = common::harness(ReasonCraftApp::new_for_test());
    let root = h.state().tabs[0].doc.root;
    let app = h.state_mut();
    app.push(Action::Select(Some(Item::Box(root))));
    app.push(Action::SetLink(Some("https://example.org".into())));
    h.run();
    h.state_mut().push(Action::EditLink);
    h.run();
    let names = ["link.save_link", "link.remove", "link.cancel"];
    check(&mut h, &names, names[0], "link");
}

/// A long message scrolls: its button stays in the window, however low
/// that is.
#[test]
fn a_long_message_keeps_its_buttons_in_a_low_window() {
    let mut app = ReasonCraftApp::new_for_test();
    let tab = app.tabs[0].recovery_key;
    app.tabs[0]
        .edit(|d| d.set_text(d.root, &"long name ".repeat(30)))
        .unwrap();
    let mut h = common::builder()
        .with_size(vec2(683.0, 384.0))
        .build_ui_state(|ui, app: &mut ReasonCraftApp| app.show(ui), app);
    let cases = [
        (
            Modal::Error {
                title: "A title".into(),
                message: "A long line of the message.\n".repeat(60),
            },
            "modal.ok",
        ),
        (
            Modal::Unsaved {
                tab,
                window: true,
                waiting: true,
            },
            "unsaved.cancel",
        ),
    ];
    for (modal, last) in cases {
        h.state_mut().modal = Some(modal.clone());
        h.run_steps(4);
        let window = h.ctx.content_rect();
        let at = button(&h, last).rect();
        assert!(window.shrink(8.0).contains_rect(at), "{modal:?}: {at:?}");
    }
}
