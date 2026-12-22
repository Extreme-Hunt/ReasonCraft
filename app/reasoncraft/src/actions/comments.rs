//! Comments on boxes, the comment popover and the author name.

use reasoncraft_core::{Item, NodeId, Uuid, Verdict};

use super::Action;
use crate::app::ReasonCraftApp;
use crate::doc_tab::DocTab;

/// The preset comments: i18n key of the text, and the verdict it carries.
pub const COMMENT_PRESETS: [(&str, Verdict); 12] = [
    ("comment.preset.great_work", Verdict::Positive),
    ("comment.preset.good_structure", Verdict::Positive),
    ("comment.preset.strong_evidence", Verdict::Positive),
    ("comment.preset.excellent_evaluation", Verdict::Positive),
    ("comment.preset.getting_there", Verdict::NeedsWork),
    ("comment.preset.refinement_needed", Verdict::NeedsWork),
    ("comment.preset.more_evidence_needed", Verdict::NeedsWork),
    ("comment.preset.too_accepting", Verdict::NeedsWork),
    ("comment.preset.unclear", Verdict::Problem),
    ("comment.preset.rethink_structure", Verdict::Problem),
    ("comment.preset.source_not_appropriate", Verdict::Problem),
    ("comment.preset.inconsistent_evaluation", Verdict::Problem),
];

/// Whether a comment action applies now; `None` for other actions.
pub(super) fn is_enabled(tab: &DocTab, action: &Action) -> Option<bool> {
    Some(match action {
        Action::AddComment { node, text, .. } => can_add(tab, *node, text),
        Action::RemoveComment { node, comment } => can_remove(tab, *node, *comment),
        Action::OpenComments(node) => tab.doc.boxes.contains_key(node),
        Action::CommentSelected => tab.selected_box().is_some(),
        _ => return None,
    })
}

fn can_add(tab: &DocTab, node: NodeId, text: &str) -> bool {
    tab.doc.boxes.contains_key(&node) && !text.trim().is_empty()
}

fn can_remove(tab: &DocTab, node: NodeId, comment: Uuid) -> bool {
    tab.doc
        .boxes
        .get(&node)
        .is_some_and(|n| n.comments.iter().any(|c| c.id == comment))
}

// A blank comment, or one for a box that does not exist, changes nothing
// and records no history.

/// Comment on box `node` as the author in the settings (no name: stored
/// empty, shown as "Anonymous" in the reader's language).
pub(super) fn add(app: &mut ReasonCraftApp, node: NodeId, text: &str, verdict: Option<Verdict>) {
    let author = app.settings.author.trim().to_owned();
    if let Some(tab) = app.tabs.get_mut(app.active)
        && can_add(tab, node, text)
    {
        tab.edit(|d| d.add_comment(node, &author, text.trim(), verdict));
    }
}

pub(super) fn remove(tab: &mut DocTab, node: NodeId, comment: Uuid) {
    if can_remove(tab, node, comment) {
        tab.edit(|d| d.remove_comment(node, comment));
    }
}

/// Show the comment popover of the selected box (ribbon, Ctrl+Shift+M).
pub(super) fn comment_selected(tab: &mut DocTab) {
    if let Some(b) = tab.selected_box() {
        open(tab, b);
    }
}

/// Show the comment popover of `node`, selecting the box (a box that
/// does not exist is ignored).
pub(super) fn open(tab: &mut DocTab, node: NodeId) {
    if !tab.doc.boxes.contains_key(&node) {
        return;
    }
    tab.selection = Some(Item::Box(node));
    tab.comments_open = Some(node);
}

#[cfg(test)]
mod tests;
