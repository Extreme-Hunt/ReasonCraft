//! Roles and ratings in words, for screen readers and for the Text panel:
//! the map shows them by colour, dots and marks.

use reasoncraft_core::{Acceptance, BoxNode, CardStrength, Role, SourceRating, SourceType};

use crate::i18n::{FluentArgs, t, t_args, t_lang, t_lang_args};

/// "Reason", "Objection" or "Rebuttal", in `lang`.
pub(crate) fn role_name(lang: &str, role: Role) -> String {
    let key = match role {
        Role::Supports => "a11y.map.supports",
        Role::Opposes => "a11y.map.opposes",
        Role::Rebuts => "a11y.map.rebuts",
    };
    t_lang(lang, key)
}

/// "Source: Data" and the like.
pub(crate) fn source_name(source_type: &SourceType) -> String {
    let mut args = FluentArgs::new();
    args.set("type", t(&format!("source.{}", source_type.key())));
    t_args("a11y.map.source", &args)
}

/// "accepted", "rated Solid" and the like in `lang`, if `node` is rated.
pub(crate) fn box_rating(lang: &str, node: &BoxNode) -> Option<String> {
    if let Some(a) = node.acceptance {
        let key = match a {
            Acceptance::Accept => "a11y.map.accept",
            Acceptance::Unsure => "a11y.map.unsure",
            Acceptance::Reject => "a11y.map.reject",
        };
        return Some(t_lang(lang, key));
    }
    let key = match node.source_rating? {
        SourceRating::Solid => "eval.solid",
        SourceRating::Shaky => "eval.shaky",
        SourceRating::Nil => "eval.nil",
    };
    let mut args = FluentArgs::new();
    args.set("rating", t_lang(lang, key));
    Some(t_lang_args(lang, "a11y.map.rated", &args))
}

/// "strongly supports" and the like in `lang`, as the card's label on the
/// map says.
pub(crate) fn card_rating(lang: &str, strength: CardStrength, role: Role) -> String {
    let strength = match strength {
        CardStrength::Strong => "strong",
        CardStrength::Weak => "weak",
        CardStrength::Nil => "nil",
    };
    let role = match role {
        Role::Supports => "supports",
        Role::Opposes => "opposes",
        Role::Rebuts => "rebuts",
    };
    t_lang(lang, &format!("rating.{strength}.{role}"))
}
