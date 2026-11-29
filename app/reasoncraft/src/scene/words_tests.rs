use super::words::SceneWords;
use crate::i18n::{UI_LANGUAGES, t_lang};
use reasoncraft_core::{CardStrength, Role, SourceType};

#[test]
fn scene_words_match_fluent() {
    for lang in UI_LANGUAGES {
        let words = SceneWords::of(lang);
        assert_eq!(words.parking_title, t_lang(lang, "parking.title"));
        assert_eq!(words.image_missing, t_lang(lang, "image.missing"));
        assert_eq!(words.empty_claim, t_lang(lang, "canvas.empty_claim"));
        for source in SourceType::ALL {
            let key = format!("source.{}", source.key());
            assert_eq!(words.source_type(&source), t_lang(lang, &key), "{key}");
        }
        let roles = [
            (Role::Supports, "supports"),
            (Role::Opposes, "opposes"),
            (Role::Rebuts, "rebuts"),
        ];
        let strengths = [
            (None, "role"),
            (Some(CardStrength::Strong), "rating.strong"),
            (Some(CardStrength::Weak), "rating.weak"),
            (Some(CardStrength::Nil), "rating.nil"),
        ];
        for (strength, prefix) in strengths {
            for (role, name) in roles {
                let key = format!("{prefix}.{name}");
                assert_eq!(words.rating(role, strength), t_lang(lang, &key), "{key}");
            }
        }
    }
    let unknown = SourceType::Other("zine".to_owned());
    assert_eq!(
        SceneWords::of("en").source_type(&unknown),
        t_lang("en", "source.source")
    );
    assert!(std::ptr::eq(SceneWords::of("nl-NL"), SceneWords::of("nl")));
    assert!(!std::ptr::eq(SceneWords::of("en"), SceneWords::of("nl")));
}
