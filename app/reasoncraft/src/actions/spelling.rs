//! The commands of the spelling pass (see [`crate::spell`]) and of the
//! personal dictionary.

use reasoncraft_core::FindHit;

use crate::app::ReasonCraftApp;
use crate::spell;

#[derive(Clone, Debug, PartialEq)]
pub enum Spelling {
    /// Start a pass from the selection and show its panel above the Text
    /// panel. Does nothing with spellcheck off.
    Open,
    /// Close the panel.
    Close,
    /// Replace the pass's current misspelling `hit` with `with` (one
    /// history step) and go to the next. A stale hit only moves on.
    Change { hit: FindHit, with: String },
    /// Replace every whole-word, same-case `word` with `with` (one history
    /// step) and go to the next misspelling.
    ChangeAll { word: String, with: String },
    /// Skip the current misspelling.
    Ignore,
    /// Accept this word everywhere until the app closes, and go on.
    IgnoreAll(String),
    /// Add this word to the personal dictionary (kept beside the settings),
    /// and go on.
    AddWord(String),
    /// Take this word out of the personal dictionary, on disk at once.
    RemoveWord(String),
}

pub(super) fn run(app: &mut ReasonCraftApp, command: Spelling) {
    match command {
        Spelling::Open => spell::open(app),
        Spelling::Close => {
            if let Some(tab) = app.tabs.get_mut(app.active) {
                spell::close(tab);
            }
        }
        Spelling::Change { hit, with } => spell::change(app, hit, &with),
        Spelling::ChangeAll { word, with } => spell::change_all(app, &word, &with),
        Spelling::Ignore => spell::ignore(app),
        Spelling::IgnoreAll(word) => spell::ignore_all(app, &word),
        Spelling::AddWord(word) => spell::add_word(app, &word),
        Spelling::RemoveWord(word) => spell::remove_word(app, &word),
    }
}
