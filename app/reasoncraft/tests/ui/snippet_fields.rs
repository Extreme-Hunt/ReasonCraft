//! A snippet's link that is not valid stays in its field, with the hint,
//! until it is corrected.

use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use reasoncraft::actions::Action;
use reasoncraft::i18n::t;
use reasoncraft::settings::TextTab;
use reasoncraft_core::{Document, SnippetSource, SourceType};

use crate::common::{H, app_with_doc, build};

fn harness_with(doc: Document) -> H {
    let mut app = app_with_doc(doc);
    app.settings.text_tab = TextTab::Snippets;
    let mut h = build(app);
    h.run();
    h
}

const LINK: &str = "https://example.org/";

/// One snippet with a link, and "javascript:x" typed over it.
fn typed_over() -> H {
    let mut d = Document::new("Claim");
    let id = d.add_snippet("Quote");
    let source = SnippetSource::new(SourceType::Source, "", Some(LINK.into()));
    d.set_snippet_source(id, Some(source)).unwrap();
    let mut h = harness_with(d);
    retype(&mut h, "javascript:x");
    h
}

/// Replace the text of the link field, then leave it.
fn retype(h: &mut H, text: &str) {
    h.get_by_label(&t("snippet.link")).click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_label(&t("snippet.link")).type_text(text);
    h.run();
    h.key_press(Key::Enter);
    h.run();
}

fn shown(h: &H) -> (String, bool) {
    let field = h.get_by_label(&t("snippet.link")).value();
    let hint = h.query_by_label(&t("link.invalid")).is_some();
    (field.unwrap_or_default(), hint)
}

fn stored(h: &H) -> Option<String> {
    let snippet = &h.state().tabs[0].doc.snippets[0];
    snippet.source.as_ref().and_then(|s| s.link.clone())
}

fn act(h: &mut H, action: Action) {
    h.state_mut().pending.push(action);
    h.run();
}

#[test]
fn an_invalid_link_stays_until_it_is_corrected() {
    let mut h = typed_over();
    assert_eq!(shown(&h), ("javascript:x".into(), true));
    assert_eq!(stored(&h).as_deref(), Some(LINK), "the old link is kept");
    // Also through another tab of the panel.
    act(&mut h, Action::SetTextTab(TextTab::Outline));
    act(&mut h, Action::SetTextTab(TextTab::Snippets));
    assert_eq!(shown(&h), ("javascript:x".into(), true));

    // The field goes on from the typed text.
    h.get_by_label(&t("snippet.link")).click();
    h.run();
    assert_eq!(shown(&h).0, "javascript:x");
    retype(&mut h, "example.com/page");
    let (text, hint) = shown(&h);
    assert!(text.contains("example.com/page") && !hint, "{text}");
    assert!(stored(&h).unwrap().contains("example.com/page"));
}

#[test]
fn an_emptied_field_takes_the_link_away() {
    let mut h = typed_over();
    h.get_by_label(&t("snippet.link")).click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.key_press(Key::Delete);
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(shown(&h), (String::new(), false));
    assert_eq!(stored(&h), None);
}

/// A link that changes another way (undo, say) shows, not the text typed
/// over the earlier one.
#[test]
fn a_link_changed_by_undo_shows() {
    let mut h = typed_over();
    retype(&mut h, "https://example.com/new");
    retype(&mut h, "nonsense:");
    assert!(shown(&h).1);
    act(&mut h, Action::Undo);
    assert_eq!(stored(&h).as_deref(), Some(LINK));
    let (text, hint) = shown(&h);
    assert!(text.contains("example.org") && !hint, "{text}");
}
