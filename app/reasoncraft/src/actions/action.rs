//! The commands the user can give (see [`super::apply`]).

use std::path::PathBuf;

use reasoncraft_core::checks::{CheckKind, Issue};
use reasoncraft_core::essay::EssaySlot;
use reasoncraft_core::examples::{Example, Template};
use reasoncraft_core::{
    Acceptance, CardKind, CardStrength, ClearScope, ConnectorStyle, FindHit, FindOptions, Item,
    LayoutDirection, NewLoose, NodeId, Parent, SnippetSource, SourceRating, SourceType, Uuid,
    Verdict,
};

use super::{Insertable, Panel, Rate, UnsavedChoice};
use crate::canvas::images::ImageResult;
use crate::export::{ExportFormat, ExportRequest, PageSetup};
use crate::help::HelpPage;
use crate::jobs::JobId;
use crate::recovery::RecoveryChoice;
use crate::settings::{MinimapMode, OutlineToggle, TextTab};
use crate::theme::ThemeChoice;

pub use reasoncraft_core::nav::Dir;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    New,
    Open,
    /// Read an Argdown file into a new, unsaved tab.
    ImportArgdown,
    Save,
    SaveAs,
    /// Close the tab at this index, asking first if it has unsaved changes.
    CloseTab(usize),
    /// Close the window, asking first about each tab with unsaved changes.
    CloseWindow,
    ResolveUnsaved(UnsavedChoice),
    /// The answer to "replace the existing file?" (true: replace).
    ResolveReplace(bool),
    /// Close the error message.
    DismissModal,
    /// Close the link editor without a change (Cancel, Esc).
    CloseLinkEdit,
    Undo,
    Redo,
    AddReason,
    AddObjection,
    AddCoPremise,
    AddCategory,
    AddNote,
    AddLoose(NewLoose),
    /// Add a source of this type under the selected claim or premise, or
    /// loose when nothing is selected.
    AddSource(SourceType),
    /// Change the type of the selected source.
    SetSourceType(SourceType),
    /// Make the selected card (or the card of the selected premise) a
    /// reason or an objection; its strength is kept.
    SetCardKind(CardKind),
    /// Open the link editor for the selected box.
    EditLink,
    /// Set (`None`: remove) the link of the box being edited, or of the
    /// selected box, and close the link editor.
    SetLink(Option<String>),
    /// Open box `node`'s link in the browser (a click on its link glyph).
    OpenLink(NodeId),
    /// Open the selected box's link (Open link, Ctrl+Shift+L).
    OpenSelectedLink,
    /// Pick an image file and put it in the selected box (replacing its image).
    InsertImage,
    /// The image prepared by `job` for box `node` (pushed by the frame
    /// loop when the job ends): put it in the box as one history step if
    /// the box can still hold it. Ignored when a newer insert replaced the
    /// job, or its tab was closed.
    ImagePrepared {
        job: JobId,
        node: NodeId,
        result: ImageResult,
    },
    RemoveImage,
    /// Add a card that targets the whole selected card (or the card of the selected premise).
    TargetWholeCard(CardKind),
    Delete,
    DeleteBranch,
    /// Start editing the selected box's text.
    Edit,
    /// Commit the inline edit (if any).
    StopEditing,
    /// The inline editor of box `node` changed its text: show it live,
    /// without a history step. Ignored unless `node` is still being edited.
    EditText {
        node: NodeId,
        text: String,
    },
    /// Text typed while a box is selected: start editing it (if needed) and append.
    TypeText(String),
    /// Part of what was put in a text field did not fit: say so, under
    /// `snippet` when it was that snippet's text, else in the status bar.
    /// Queued after the field's own live text.
    TextCut {
        snippet: Option<Uuid>,
    },
    /// Add a snippet (an empty one takes focus); text is cut at the limit.
    AddSnippet(String),
    /// Snippet `id`'s text, citation or link field changed: show it live,
    /// without a history step until the snippet's editing session ends
    /// (like [`Action::EditText`]). A typed link that is not valid is not stored.
    EditSnippetText {
        id: Uuid,
        text: String,
    },
    EditSnippetCitation {
        id: Uuid,
        citation: String,
    },
    EditSnippetLink {
        id: Uuid,
        link: String,
    },
    /// Tag snippet `id` with a source (`None` clears). An invalid link is refused.
    SetSnippetSource {
        id: Uuid,
        source: Option<SnippetSource>,
    },
    RemoveSnippet(Uuid),
    /// The paragraph field for `slot` in the Essay tab changed: show it
    /// live, without a history step until the paragraph's editing session
    /// ends (like [`Action::EditText`]). Card slots are refused.
    EditEssayText {
        slot: EssaySlot,
        text: String,
    },
    /// Delete the unplaced essay note at this index.
    RemoveUnplaced(usize),
    /// Move snippet `id` to `index` in the list (with it taken out).
    MoveSnippet {
        id: Uuid,
        index: usize,
    },
    /// Connect, reattach, detach or reorder `item` (drag and drop, "Connect
    /// to…"). `index` counts `to`'s children with `item` taken out; `None`
    /// appends.
    Move {
        item: Item,
        to: Parent,
        index: Option<usize>,
    },
    /// Move the selection (a premise within its card) one place among its
    /// siblings (Alt+arrow). `Dir` is the arrow's on-screen direction, mapped
    /// like [`Action::Navigate`]: Left/Right top-down and bottom-up, Up/Down
    /// left-to-right, where siblings stack vertically.
    Reorder(Dir),
    /// Pick where the selected item goes ("Move to…"; a premise moves
    /// its card).
    StartConnect,
    /// Move the selected item (a premise: its card) to the parking area.
    MoveToParking,
    CancelConnect,
    Select(Option<Item>),
    /// Pan the selection into view on the next canvas frame (after a
    /// selection made outside the canvas, e.g. in the outline).
    RevealSelection,
    /// Move the selection with an arrow key: `Dir` is the key's on-screen
    /// direction, mapped through the document's layout direction.
    Navigate(Dir),
    /// Jump between the main tree's root and the first parked item.
    JumpParking,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    /// Fit the selected item (a card with everything under it) to the view.
    ZoomFitSelection,
    Zoom100,
    /// Set the zoom factor directly (status-bar slider), clamped to the zoom range.
    SetZoom(f32),
    SetTheme(ThemeChoice),
    /// Show the interface in this language, or the OS language for `None`
    /// (a personal setting: no history). A language that is not one of
    /// [`crate::i18n::UI_LANGUAGES`] is refused.
    SetUiLanguage(Option<String>),
    /// Draw connectors in this style (a personal setting: no history).
    SetConnectorStyle(ConnectorStyle),
    /// Lay the document out in this direction (one history step; none
    /// when it already is).
    SetLayoutDirection(LayoutDirection),
    /// Rate the selection, whatever its kind (Alt+1/2/3/0).
    Rate(Rate),
    /// Accept, doubt or reject the selected claim or premise (`None` clears).
    SetAcceptance(Option<Acceptance>),
    /// Rate the selected card's strength (`None` clears).
    SetStrength(Option<CardStrength>),
    /// Rate the selected source (`None` clears).
    SetSourceRating(Option<SourceRating>),
    /// Clear one item's rating or every rating in the map.
    ClearEvaluation(ClearScope),
    /// Show or hide rating markers.
    ToggleMarkers,
    /// When the overview minimap shows (a personal setting).
    SetMinimap(MinimapMode),
    /// Show or hide the outline numbers on the map.
    ToggleNumbers,
    /// Turn evaluation shading on or off.
    ToggleShading,
    /// Comment on box `node` as the author in the settings. Blank text is refused.
    AddComment {
        node: NodeId,
        text: String,
        verdict: Option<Verdict>,
    },
    RemoveComment {
        node: NodeId,
        comment: Uuid,
    },
    /// Show the comment popover of a box (and select it).
    OpenComments(NodeId),
    /// Show the comment popover of the selected box (ribbon, Ctrl+Shift+M).
    CommentSelected,
    CloseComments,
    /// Set the name put on new comments (trimmed).
    SetAuthor(String),
    /// Insert from the building panel: under `to` (cards, categories, notes,
    /// sources), on box `on` (a co-premise joins its card; a comment goes
    /// on it), or at the selection like the ribbon when both are `None`.
    Insert {
        what: Insertable,
        to: Option<Parent>,
        on: Option<NodeId>,
    },
    TogglePanel(Panel),
    /// Open a side panel (it stays open if it already is).
    ShowPanel(Panel),
    /// Show this tab in the Text panel.
    SetTextTab(TextTab),
    /// Turn one of the Outline tab's switches on or off.
    SetOutlineOption(OutlineToggle, bool),
    /// Turn one course-rule check on or off.
    SetCheckEnabled(CheckKind, bool),
    /// Stop reporting this hint in the document (one history step; none
    /// when it already is ignored).
    IgnoreHint(Issue),
    /// Report every ignored hint of the document again (one history step;
    /// none when nothing is ignored).
    RestoreHints,
    /// The Document page's title or author field changed: show it live,
    /// without a history step until the session ends (like
    /// [`Action::EditText`]).
    SetDocMeta {
        title: String,
        author: String,
    },
    /// Set the document language (`"en"` or `"nl"`); anything else is refused.
    SetDocLanguage(String),
    /// Set the language new documents start with (`"en"` or `"nl"`), or
    /// `None` to follow the interface language.
    SetDefaultDocLanguage(Option<String>),
    /// Switch to the tab at this index.
    ActivateTab(usize),
    /// Switch to the next (previous) tab, round from the last to the
    /// first (Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+PgDn, Ctrl+PgUp).
    NextTab,
    PrevTab,
    /// Close the active tab, asking first if it has unsaved changes
    /// (Ctrl+W, Ctrl+F4).
    CloseActiveTab,
    /// Open the export dialog for an image format; a text format asks
    /// for a file right away.
    OpenExport(ExportFormat),
    /// Remember the request's options, ask where to save and start the
    /// export on a worker thread.
    RunExport(ExportRequest),
    /// Close the export or page setup dialog without exporting.
    CloseExportDialog,
    /// Open the page setup dialog.
    OpenPageSetup,
    /// Remember the page setup for PDF export and printing.
    SetPageSetup(PageSetup),
    /// Copy the selected box or card with everything under it (not the
    /// root claim): to the app's clipboard, and as text to the system's.
    Copy,
    /// Copy the selection, then delete it with everything under it.
    Cut,
    /// Paste the copied item under the selection (in the parking area
    /// with nothing selected), or, when the system clipboard holds other
    /// text (`Some` from Ctrl+V; read from the clipboard for `None`), that
    /// text as a new box.
    Paste(Option<String>),
    /// Put the map on the clipboard as an image, in the export scope and
    /// theme like the image exports (2x; the whole map when the scope is
    /// the selection and nothing is selected).
    CopyAsImage,
    /// Make a PDF with the saved page setup and open it to print.
    Print,
    /// Show the folder of the last exported file.
    OpenExportFolder,
    /// The answer to "replace the existing file?" for an export (true:
    /// replace and export).
    ResolveExportReplace(bool),
    /// The answer to "still saving or exporting" while the window closes:
    /// true quits now (the running exports write nothing more, and a map
    /// not saved yet keeps its recovery copy), false keeps the window open.
    ResolveClosingWork(bool),
    /// Put the keyboard focus in the title bar's Search commands box (Alt+Q).
    OpenCommandSearch,
    /// Show the find bar (with the replacement field when `replace`) and
    /// put the keyboard focus in its query field.
    OpenFind {
        replace: bool,
    },
    /// Hide the find bar; the map has the keys again.
    CloseFind,
    /// Select the next (previous) hit's box and reveal it, wrapping
    /// around. With the bar closed it opens first.
    FindNext,
    FindPrev,
    /// Replace the current hit (one history step) and go to the next;
    /// with no current hit, go to the first.
    ReplaceCurrent,
    /// Replace every hit as one history step, with a status note.
    ReplaceAll,
    /// The query changed: go to its first hit.
    SetFindQuery(String),
    SetReplaceText(String),
    /// Match case and whole word changed: go to the first hit.
    SetFindOptions(FindOptions),
    /// Start a spelling pass from the selection and show its panel above
    /// the Text panel. Does nothing with spellcheck off.
    OpenSpelling,
    /// Close the spelling panel.
    CloseSpelling,
    /// Replace the pass's current misspelling `hit` with `with` (one
    /// history step) and go to the next. A stale hit only moves on.
    SpellChange {
        hit: FindHit,
        with: String,
    },
    /// Replace every whole-word, same-case `word` with `with` (one history
    /// step) and go to the next misspelling.
    SpellChangeAll {
        word: String,
        with: String,
    },
    /// Skip the current misspelling.
    SpellIgnore,
    /// Accept this word everywhere until the app closes, and go on.
    SpellIgnoreAll(String),
    /// Add this word to the personal dictionary (kept beside the settings),
    /// and go on.
    SpellAddWord(String),
    /// Turn spellcheck (underlines and the spelling pass) on or off.
    SetSpellcheck(bool),
    /// Set the seconds between autosaves (0: off), clamped to the allowed range.
    SetAutosaveSecs(u32),
    /// Set the interface scale (1.0 for 100 %), rounded to a step of 10 %
    /// within the allowed range. The map's zoom is separate.
    SetUiScale(f32),
    /// Move the keyboard focus to the next (previous) pane: ribbon,
    /// Building panel, map, Text panel, status bar (F6, Shift+F6).
    NextPane,
    PrevPane,
    /// Ask whether to put every setting back to its default.
    ResetSettings,
    /// Put every setting back to its default, but the personal dictionary
    /// and the recent files (the answer Reset to [`Action::ResetSettings`]).
    ConfirmResetSettings,
    /// The answer to the recovery prompt shown after a crash.
    ResolveRecovery(RecoveryChoice),
    /// Show a help page in the Text panel's Help tab, opening the panel.
    OpenHelp(HelpPage),
    /// The help topic for the part of the window that has the keyboard
    /// focus (F1): the Check tab's, the Essay tab's, or Getting started.
    ContextHelp,
    /// Back to the help page shown before.
    HelpBack,
    /// The About page of the File backstage.
    ShowAbout,
    /// Show the folder of the crash log.
    OpenLogFolder,
    /// Open an example map, in the UI language, as a new untitled tab.
    OpenExample(Example),
    /// Open a template, in the UI language, as a new untitled tab.
    OpenTemplate(Template),
    /// Open a map from the recent-files list; one that is gone leaves it.
    OpenRecent(PathBuf),
    /// Open the maps a later launch handed over (see [`crate::instance`]).
    OpenFiles(Vec<PathBuf>),
    /// Open the built-in sample map in a new tab (debug builds only).
    #[cfg(debug_assertions)]
    LoadSampleMap,
    /// Show or hide the source icon preview (debug builds only).
    #[cfg(debug_assertions)]
    ToggleSourceIcons,
}
