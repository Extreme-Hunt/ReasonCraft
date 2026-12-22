//! The app's UI tests, one module per area, in one test binary (one
//! binary links and debug-builds much faster than one per file).
//!
//! Tests that switch the UI language live in `tests/ui_language/`, which
//! runs them under a lock (ruling S6-T2-1); everything here runs in
//! English. The other binaries are `tests/e2e/` (end-to-end flows) and
//! `tests/recovery/` (autosave and restore).

#[path = "../common/mod.rs"]
mod common;

mod accessibility;
mod arrange;
mod background_work;
mod backstage_keys;
mod backstage_small;
mod box_group;
mod building;
mod canvas_kept;
mod canvas_scene;
mod check;
mod clipboard;
mod close_request;
mod close_waits;
mod command_search;
mod connector_style;
mod control_sizes;
mod deep_maps;
mod dialog_buttons;
mod dialog_queue;
mod doc_tabs;
mod document;
mod drag_cancel;
mod essay;
mod essay_grouping;
mod essay_words;
mod examples;
mod export;
mod export_fixture;
mod export_formats;
mod export_replace;
mod field_shortcuts;
mod find;
mod find_bar_narrow;
mod help;
mod help_wrap;
mod images;
mod import_argdown;
mod launch;
mod layout_direction;
mod minimap;
mod opening;
mod opening_view;
mod other_scripts;
mod outline;
mod panel_rows;
mod panel_start;
mod personal_dictionary;
mod plus_button;
mod ribbon_collapsed;
mod ribbon_overflow;
mod ribbon_tips;
mod settings_enums;
mod shell_polish;
mod single_instance;
mod small_window_panels;
mod snippet_drag;
mod snippet_fields;
mod snippet_order;
mod snippets;
mod spelling;
mod spelling_edit;
mod spelling_esc;
mod spelling_language;
mod spelling_slices;
mod status_notes;
mod tab_fields;
mod text_limits;
mod text_panel;
mod ui_editing;
mod ui_files;
mod ui_navigation;
mod ui_ribbon;
mod ui_shell;
mod ui_small_window;
mod zoom_view;
