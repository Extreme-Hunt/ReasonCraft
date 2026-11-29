//! The words the scene paints, looked up once per language.
//!
//! The Fluent bundles are compiled in and never change, so a table built
//! the first time a language is asked for cannot go stale. Looking the words
//! up through Fluent on every frame is what this avoids.

use std::sync::OnceLock;

use reasoncraft_core::{CardStrength, Role, SourceType};

use crate::i18n::{UI_LANGUAGES, language_of, t_lang};

/// The strength variants of a rating: none (the bare role), then each strength.
const STRENGTHS: [Option<CardStrength>; 4] = [
    None,
    Some(CardStrength::Strong),
    Some(CardStrength::Weak),
    Some(CardStrength::Nil),
];
const ROLES: [(Role, &str); 3] = [
    (Role::Supports, "supports"),
    (Role::Opposes, "opposes"),
    (Role::Rebuts, "rebuts"),
];

/// The scene's words in one language.
pub struct SceneWords {
    pub parking_title: String,
    pub image_missing: String,
    pub empty_claim: String,
    sources: Vec<String>,
    ratings: Vec<String>,
}

impl SceneWords {
    /// The words of the UI language `lang` names (`nl-NL` and `nl` share one
    /// table), built on first use.
    pub fn of(lang: &str) -> &'static SceneWords {
        static TABLES: [OnceLock<SceneWords>; UI_LANGUAGES.len()] =
            [const { OnceLock::new() }; UI_LANGUAGES.len()];
        let lang = language_of(lang);
        let i = UI_LANGUAGES.iter().position(|l| *l == lang).unwrap_or(0);
        TABLES[i].get_or_init(|| SceneWords::build(UI_LANGUAGES[i]))
    }

    fn build(lang: &str) -> SceneWords {
        let sources = SourceType::ALL
            .iter()
            .map(|s| t_lang(lang, &format!("source.{}", s.key())))
            .collect();
        let mut ratings = Vec::new();
        for strength in STRENGTHS {
            let prefix = match strength {
                None => "role",
                Some(CardStrength::Strong) => "rating.strong",
                Some(CardStrength::Weak) => "rating.weak",
                Some(CardStrength::Nil) => "rating.nil",
            };
            for (_, role) in ROLES {
                ratings.push(t_lang(lang, &format!("{prefix}.{role}")));
            }
        }
        SceneWords {
            parking_title: t_lang(lang, "parking.title"),
            image_missing: t_lang(lang, "image.missing"),
            empty_claim: t_lang(lang, "canvas.empty_claim"),
            sources,
            ratings,
        }
    }

    /// The name of a source type; an unknown type reads as a plain source.
    pub fn source_type(&self, source_type: &SourceType) -> &str {
        let found = SourceType::ALL
            .iter()
            .position(|s| s.key() == source_type.key());
        debug_assert!(found.is_some(), "no word for {source_type:?}");
        &self.sources[found.unwrap_or(0)]
    }

    /// The label inside a card frame, e.g. "strongly supports".
    pub fn rating(&self, role: Role, strength: Option<CardStrength>) -> &str {
        let s = STRENGTHS.iter().position(|s| *s == strength);
        let r = ROLES.iter().position(|(r, _)| *r == role);
        debug_assert!(
            s.is_some() && r.is_some(),
            "no word for {role:?} {strength:?}"
        );
        &self.ratings[s.unwrap_or(0) * ROLES.len() + r.unwrap_or(0)]
    }
}
