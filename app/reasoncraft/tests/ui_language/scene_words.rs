//! The words painted on the map: the empty-claim placeholder is interface
//! text, so it follows the UI language and changes the moment it is switched.

use reasoncraft::i18n::{self, t_lang};
use reasoncraft_core::Document;

use super::lock;
use crate::common::{harness_with_doc, painted_texts};

#[test]
fn empty_claim_follows_ui_language() {
    let _lang = lock();
    let mut h = harness_with_doc(Document::new(""));
    let shown = |h: &crate::common::H, text: &str| painted_texts(h).iter().any(|(s, _)| s == text);
    let en = t_lang("en", "canvas.empty_claim");
    let nl = t_lang("nl", "canvas.empty_claim");
    assert_ne!(en, nl);
    assert!(shown(&h, &en));
    i18n::set_ui_language("nl");
    h.run();
    assert!(shown(&h, &nl), "{:?}", painted_texts(&h));
    assert!(!shown(&h, &en));
}
