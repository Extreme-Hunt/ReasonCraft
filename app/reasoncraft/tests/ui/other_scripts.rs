//! Text in scripts egui's fonts lack: a font of the computer (here a test
//! font) is found for it while the user works on, and everything measured
//! or drawn follows without the map counting as changed.

use eframe::egui::{Pos2, Shape};
use reasoncraft::ReasonCraftApp;
use reasoncraft::doc_tab::DocTab;
use reasoncraft::export::{ExportFormat, ExportOptions};
use reasoncraft::fonts::Finder;
use reasoncraft::jobs::Hold;
use reasoncraft::settings::MinimapMode;
use reasoncraft_core::fixtures::sample_iot_like;
use reasoncraft_core::{CardKind, ConnectorStyle, Document, Item, NodeId, Parent};

use crate::common::{self, H, settle, step_until};
use crate::export_fixture::request;

const FONT: &[u8] = include_bytes!("../fonts/scripts.ttf");
/// Wraps to more rows with the test font than with egui's empty boxes.
const HAN: &str =
    "中文字日本語漢人東京大学生活的是不在有我中文字日本語漢人東京大学生活的是不在有我";

/// A computer whose only font is the test font.
fn computer() -> Finder {
    Finder::new(|db| db.load_font_data(FONT.to_vec()))
}

fn app(doc: Document) -> ReasonCraftApp {
    let mut app = ReasonCraftApp::new_for_test_with_fonts(computer());
    app.tabs[0] = DocTab::from_document(doc);
    app
}

/// `app` in the usual window. Other tests stop at a character no font has;
/// here, as in the app itself, egui draws an empty box for it.
fn build(app: ReasonCraftApp) -> H {
    common::builder()
        .allow_missing_glyphs()
        .build_ui_state(|ui, app: &mut ReasonCraftApp| app.show(ui), app)
}

fn harness(app: ReasonCraftApp) -> H {
    let mut h = build(app);
    settle(&mut h);
    h
}

/// A window whose font search waits for the returned hold.
fn held(doc: Document) -> (H, Hold) {
    let mut app = app(doc);
    let hold = Hold::default();
    app.fonts.hold = Some(hold.clone());
    let mut h = build(app);
    for _ in 0..8 {
        h.step();
    }
    assert!(h.state().fonts.busy(), "a search waits");
    assert!(h.state().fonts.system().is_empty());
    (h, hold)
}

fn arrive(h: &mut H, hold: &Hold) {
    hold.release();
    step_until(h, |app| !app.fonts.system().is_empty(), "the font");
    settle(h);
}

/// A map with Han text in the claim and in some reasons.
fn map() -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(HAN);
    let root = doc.root;
    let boxes = (0..4)
        .map(|_| {
            doc.add_card(Parent::Box(root), CardKind::Reason, HAN)
                .unwrap()
                .1
        })
        .collect();
    (doc, boxes)
}

/// The place of box `id` on screen.
fn on_screen(h: &H, id: NodeId) -> Pos2 {
    let tab = &h.state().tabs[0];
    let layout = tab.layout_cache.last().expect("laid out");
    tab.camera.world_rect_to_screen(layout.boxes[&id]).center()
}

#[test]
fn text_the_fonts_have_is_never_searched_for() {
    let mut h = harness(app(sample_iot_like(60)));
    settle(&mut h);
    assert_eq!(h.state().fonts.searches(), 0);
}

#[test]
fn a_missing_script_is_searched_for_once() {
    let (doc, _) = map();
    let mut h = harness(app(doc));
    settle(&mut h);
    assert_eq!(h.state().fonts.searches(), 1);
    assert_eq!(h.state().fonts.system().len(), 1);
    // More of the same text starts no other search.
    let root = h.state().tabs[0].doc.root;
    let text = format!("{HAN} {HAN}");
    h.state_mut().tabs[0]
        .edit(|d| d.set_text(root, &text))
        .unwrap();
    settle(&mut h);
    assert_eq!(h.state().fonts.searches(), 1);
}

/// New fonts make egui ask again about a character none of them has.
#[test]
fn a_character_no_font_has_is_not_searched_for_again() {
    let h = harness(app(Document::new("\u{1780} and 中")));
    let fonts = &h.state().fonts;
    assert_eq!(fonts.system().len(), 1, "for the other character");
    assert_eq!(fonts.searches(), 1);
}

/// Without a font for the text nothing changes, and it is not searched for
/// at every frame.
#[test]
fn a_computer_without_the_font_shows_what_it_did() {
    let (doc, _) = map();
    let mut a = ReasonCraftApp::new_for_test_with_fonts(Finder::none());
    a.tabs[0] = DocTab::from_document(doc);
    let mut h = harness(a);
    settle(&mut h);
    for _ in 0..5 {
        h.step();
    }
    assert_eq!(h.state().fonts.searches(), 1);
    assert!(h.state().fonts.system().is_empty());
}

/// Text only a panel or a tab shows counts too.
#[test]
fn text_outside_the_map_gets_the_font() {
    let mut doc = Document::new("Claim");
    doc.meta.title = "中文".to_owned();
    let mut h = harness(app(doc));
    settle(&mut h);
    assert_eq!(h.state().fonts.system().len(), 1);
}

#[test]
fn a_font_that_arrives_is_no_edit() {
    let (doc, _) = map();
    let (mut h, hold) = held(doc);
    let before = h.state().tabs[0].revision();
    arrive(&mut h, &hold);
    let tab = &h.state().tabs[0];
    assert_eq!(tab.revision(), before);
    assert!(!tab.is_dirty());
    let doc = tab.doc.clone();
    h.state_mut().tabs[0].undo();
    assert!(h.state().tabs[0].doc == doc, "nothing to undo");
}

/// The layout, the turns of elbow connectors, the minimap and the measured
/// texts kept from before the font arrived are not used after it.
#[test]
fn everything_measured_follows_the_font() {
    let (doc, boxes) = map();
    let window = |doc: Document| {
        let mut a = app(doc);
        a.left_panel = false;
        a.settings.connector_style = ConnectorStyle::Elbow;
        a.settings.minimap = MinimapMode::On;
        a
    };
    let hold = Hold::default();
    let mut a = window(doc.clone());
    a.fonts.hold = Some(hold.clone());
    let mut h = build(a);
    for _ in 0..8 {
        h.step();
    }
    let height = |h: &H| h.state().tabs[0].layout_cache.last().unwrap().boxes[&boxes[0]].height();
    let small = height(&h);
    arrive(&mut h, &hold);
    assert!(height(&h) > small, "{} after {small}", height(&h));

    // What a window draws that had the font all along.
    let mut a = window(doc);
    // Opened in a tab after the font was in use, so nothing was kept.
    let shown = std::mem::replace(&mut a.tabs[0], DocTab::from_document(Document::new("中")));
    let mut fresh = harness(a);
    settle(&mut fresh);
    assert_eq!(fresh.state().fonts.system().len(), 1);
    fresh.state_mut().tabs[0] = shown;
    fresh.run();
    fresh.state_mut().tabs[0].camera = h.state().tabs[0].camera;
    fresh.run();
    h.run();
    assert_eq!(lines(&h), lines(&fresh));
}

/// The lines and meshes the map drew: connectors, and the minimap.
fn lines(h: &H) -> Vec<Shape> {
    let view = h.state().tabs[0].viewport.expect("the map shows");
    let shapes = h.output().shapes.iter();
    shapes
        .filter(|s| view.contains_rect(s.clip_rect))
        .filter(|s| {
            matches!(
                s.shape,
                Shape::Mesh(_) | Shape::Path(_) | Shape::LineSegment { .. }
            )
        })
        .map(|s| s.shape.clone())
        .collect()
}

/// Boxes above grow and push the others down; the one the user looks at
/// stays where it is on screen.
#[test]
fn the_view_stays_on_the_same_box() {
    let (mut doc, boxes) = map();
    let deep = doc
        .add_card(Parent::Box(boxes[2]), CardKind::Reason, HAN)
        .unwrap()
        .1;
    for selected in [true, false] {
        let (mut h, hold) = held(doc.clone());
        let tab = &mut h.state_mut().tabs[0];
        tab.selection = selected.then_some(Item::Box(deep));
        // The user looks at the deep box.
        let at = tab.layout_cache.last().unwrap().boxes[&deep].center();
        let middle = tab.viewport.unwrap().center();
        tab.camera.offset += middle - tab.camera.world_to_screen(at);
        h.step();
        let world = |h: &H| h.state().tabs[0].layout_cache.last().unwrap().boxes[&deep].center();
        let (was, seen) = (world(&h), on_screen(&h, deep));
        arrive(&mut h, &hold);
        assert!((world(&h) - was).length() > 5.0, "it moved on the map");
        let off = (on_screen(&h, deep) - seen).length();
        assert!(off < 0.5, "selected {selected}: moved {off}");
    }
}

/// A view nobody touched becomes the one the map would have opened with.
#[test]
fn an_untouched_opening_view_is_made_again() {
    let (mut doc, boxes) = map();
    let mut under = boxes[0];
    for _ in 0..3 {
        let added = doc.add_card(Parent::Box(under), CardKind::Reason, HAN);
        under = added.unwrap().1;
    }
    let (mut h, hold) = held(doc.clone());
    let first = h.state().tabs[0].camera;
    arrive(&mut h, &hold);
    let now = h.state().tabs[0].camera;
    assert!(now != first, "the map is taller");
    let mut with_font = harness(app(Document::new("中")));
    with_font.state_mut().tabs[0] = DocTab::from_document(doc);
    settle(&mut with_font);
    assert!(now == with_font.state().tabs[0].camera);
}

/// Typing goes on in the same place when the font for it arrives.
#[test]
fn a_field_keeps_its_text_and_cursor() {
    let (mut h, hold) = held(Document::new("中"));
    let root = h.state().tabs[0].doc.root;
    h.state_mut().tabs[0].begin_edit(root, false);
    for _ in 0..4 {
        h.step();
    }
    let typed = |h: &mut H, text: &str| {
        h.event(eframe::egui::Event::Text(text.to_owned()));
        h.step();
        h.step();
    };
    h.key_press(eframe::egui::Key::End);
    h.step();
    typed(&mut h, "文字");
    h.key_press(eframe::egui::Key::ArrowLeft);
    h.step();
    let focus = h.ctx.memory(|m| m.focused()).expect("the field has focus");
    arrive(&mut h, &hold);
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(focus));
    assert_eq!(h.state().tabs[0].editing(), Some(root));
    typed(&mut h, "x");
    let tab = &h.state().tabs[0];
    assert_eq!(tab.doc.boxes[&root].text, "中文x字");
}

/// An export has the fonts the window showed when it started.
#[test]
fn an_export_draws_with_the_fonts_of_its_start() {
    let (mut h, hold) = held(Document::new("中文"));
    let bundled = h.state().fonts.for_export().families().count();
    let early = h.state().fonts.for_export();
    arrive(&mut h, &hold);
    assert_eq!(early.families().count(), bundled);
    let now = h.state().fonts.for_export();
    assert_eq!(now.families().last(), Some("ReasonCraft Test Scripts"));

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("map.svg");
    let dialogs = reasoncraft::file_ops::FakeDialogs::default();
    dialogs.set_export(path.clone());
    h.state_mut().dialogs = Box::new(dialogs);
    let options = ExportOptions {
        svg_outlines: false,
        ..Default::default()
    };
    h.state_mut().push(request(ExportFormat::Svg, options));
    h.step();
    settle(&mut h);
    let svg = std::fs::read_to_string(path).unwrap();
    assert!(svg.contains("ReasonCraft Test Scripts"), "{svg}");
}

/// A search that never ends is given up, so the window can rest again.
#[test]
fn a_search_that_hangs_is_given_up() {
    let (mut h, hold) = held(Document::new("中文"));
    h.state_mut().clock.skip(std::time::Duration::from_secs(20));
    h.step();
    assert!(h.state().fonts.busy(), "a slow disk gets time");
    h.state_mut().clock.skip(std::time::Duration::from_secs(20));
    h.step();
    assert!(!h.state().fonts.busy());
    let root = h.state().tabs[0].doc.root;
    h.state_mut().tabs[0]
        .edit(|d| d.set_text(root, "한국"))
        .unwrap();
    settle(&mut h);
    assert_eq!(h.state().fonts.searches(), 1, "no other thread to hang");
    hold.release();
}

/// Characters that show nothing start no search, and do not choose the font
/// for the text that follows; that text brings them along.
#[test]
fn a_blank_character_waits_for_the_text_around_it() {
    let mut h = harness(app(Document::new("a\u{3000}b")));
    assert_eq!(h.state().fonts.searches(), 0);
    assert!(!h.state().fonts.busy());
    let root = h.state().tabs[0].doc.root;
    h.state_mut().tabs[0]
        .edit(|d| d.set_text(root, "中\u{3000}文"))
        .unwrap();
    settle(&mut h);
    assert_eq!(h.state().fonts.system().len(), 1);
}

/// The window has the fonts exports have, also before any search.
#[test]
fn the_window_shows_signs_of_the_bundled_fonts() {
    let mut h = harness(app(Document::new("a → b ∀x")));
    settle(&mut h);
    assert_eq!(h.state().fonts.searches(), 0);
    let families = h.ctx.fonts(|f| f.definitions().families.clone());
    let window = families[&eframe::egui::FontFamily::Proportional].len();
    assert_eq!(window, h.state().fonts.for_export().families().count());
}
