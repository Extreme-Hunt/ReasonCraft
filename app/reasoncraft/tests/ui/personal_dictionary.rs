//! The personal dictionary on the settings page: listed, found and removed
//! from, with the keyboard and by name for screen readers.

use eframe::egui::{Key, accesskit::Role};
use egui_kittest::kittest::{NodeT, Queryable};
use reasoncraft::ReasonCraftApp;
use reasoncraft::i18n::{FluentArgs, t, t_args};

use crate::common::{H, harness};
use crate::spelling::wait_dictionary;

fn remove_name(word: &str) -> String {
    let mut args = FluentArgs::new();
    args.set("word", word);
    t_args("settings.dictionary.remove_name", &args)
}

fn count_text(count: usize) -> String {
    let mut args = FluentArgs::new();
    args.set("count", count);
    t_args("settings.dictionary.count", &args)
}

/// The settings page of an app whose personal dictionary holds `words`.
fn settings_page(words: &[String]) -> H {
    let mut app = ReasonCraftApp::new_for_test();
    app.settings.spell_words = words.to_vec();
    app.spell.set_personal(words);
    let mut h = harness(app);
    h.get_by_label(&t("ribbon.tab.file")).click();
    h.run();
    h.get_by_label(&t("backstage.settings")).click();
    h.run();
    h
}

/// The names of the Remove buttons laid out, from top to bottom.
fn buttons(h: &H) -> Vec<String> {
    let prefix = remove_name("|").split('|').next().unwrap().to_owned();
    h.query_all_by_role(Role::Button)
        .filter_map(|n| n.accesskit_node().label())
        .filter(|l| l.starts_with(&prefix))
        .collect()
}

fn focused(h: &H) -> Option<String> {
    h.query_all_by_role(Role::Button)
        .map(|n| n.accesskit_node())
        .find(|n| n.is_focused())
        .and_then(|n| n.label())
}

fn owned(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

#[test]
fn an_empty_dictionary_says_so() {
    let h = settings_page(&[]);
    assert!(h.query_by_label(&t("settings.dictionary.empty")).is_some());
    assert!(buttons(&h).is_empty());
    assert!(h.query_by_label(&t("settings.dictionary.find")).is_none());
}

#[test]
fn remove_takes_the_word_out_everywhere() {
    let words = owned(&["Snarfle", "blorb", "cafe\u{301}x", "caf\u{e9}x"]);
    let mut h = settings_page(&words);
    wait_dictionary(&mut h, "en");
    let text = "blorb snarfle caf\u{e9}x";
    let bad = |h: &mut H| {
        wait_dictionary(h, "en");
        h.state_mut().spell.misspelled("en", text).unwrap().len()
    };
    assert_eq!(bad(&mut h), 1, "only the lowercase name");
    let names = buttons(&h);
    assert_eq!(names[0], remove_name("blorb"), "in alphabetical order");
    assert_eq!(names[3], remove_name("Snarfle"));
    h.get_by_label(&remove_name("blorb")).click();
    h.run();
    assert_eq!(h.state().settings.spell_words.len(), 3);
    assert!(h.query_by_label(&count_text(3)).is_some());
    assert_eq!(bad(&mut h), 2, "misspelled again");
    // Two ways to write one word go together: either would accept it.
    h.get_by_label(&remove_name("caf\u{e9}x")).click();
    h.run();
    assert_eq!(h.state().settings.spell_words, ["Snarfle"]);
    assert_eq!(bad(&mut h), 3);
}

#[test]
fn the_keyboard_removes_words_one_after_another() {
    let mut h = settings_page(&owned(&["alfa", "bravo", "charlie"]));
    h.get_by_label(&remove_name("bravo")).focus();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().settings.spell_words, ["alfa", "charlie"]);
    assert_eq!(focused(&h), Some(remove_name("charlie")), "the next word");
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(focused(&h), Some(remove_name("alfa")), "the last word left");
    h.key_press(Key::Enter);
    h.run();
    assert!(h.state().settings.spell_words.is_empty());
    let above = t("settings.spellcheck");
    let checkbox = h.get_by_label(&above);
    assert!(checkbox.accesskit_node().is_focused(), "the control above");
}

#[test]
fn thousands_of_words_are_reached_and_found() {
    let words: Vec<String> = (0..5000).map(|i| format!("woord{i:04}")).collect();
    let mut h = settings_page(&words);
    assert!(h.query_by_label(&count_text(5000)).is_some());
    let shown = buttons(&h).len();
    assert!((8..20).contains(&shown), "{shown} rows laid out");
    // Eight rows show, however far down the page the list is.
    let first = h.get_by_label(&remove_name("woord0000")).rect().top();
    let below = h.get_by_label(&t("settings.autosave")).rect().top();
    assert!(below - first > 7.5 * 28.0, "{}", below - first);
    // Tab goes on past the rows in view, and the list scrolls along.
    h.get_by_label(&remove_name("woord0000")).focus();
    h.run();
    for _ in 0..30 {
        h.key_press(Key::Tab);
        h.run();
    }
    assert_eq!(focused(&h), Some(remove_name("woord0030")));
    assert!(buttons(&h).len() < 20);
    h.key_press_modifiers(eframe::egui::Modifiers::SHIFT, Key::Tab);
    h.run();
    assert_eq!(focused(&h), Some(remove_name("woord0029")));
    // The field finds one far down.
    let find = t("settings.dictionary.find");
    h.get_by_role_and_label(Role::TextInput, &find).focus();
    h.run();
    h.get_by_role_and_label(Role::TextInput, &find)
        .type_text("D4321");
    h.run();
    assert_eq!(buttons(&h), [remove_name("woord4321")]);
    h.get_by_label(&remove_name("woord4321")).focus();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().settings.spell_words.len(), 4999);
    assert!(h.query_by_label(&t("settings.dictionary.none")).is_some());
    let field = h.get_by_role_and_label(Role::TextInput, &find);
    assert!(field.accesskit_node().is_focused());
}

/// The field stays while it is used, also when few words are left.
#[test]
fn the_find_field_stays_while_it_has_focus_or_text() {
    let words: Vec<String> = (0..9).map(|i| format!("woord{i}")).collect();
    let mut h = settings_page(&words);
    let find = t("settings.dictionary.find");
    h.get_by_role_and_label(Role::TextInput, &find).focus();
    h.run();
    h.get_by_role_and_label(Role::TextInput, &find)
        .type_text("woord");
    h.run();
    h.get_by_label(&remove_name("woord0")).click();
    h.run();
    assert_eq!(h.state().settings.spell_words.len(), 8);
    h.get_by_role_and_label(Role::TextInput, &find).focus();
    h.run();
    for _ in 0.."woord".len() {
        h.key_press(Key::Backspace);
        h.run();
    }
    let field = h.get_by_role_and_label(Role::TextInput, &find);
    assert!(field.accesskit_node().is_focused(), "emptied, still in use");
    // Left empty, it goes: eight words need no search.
    h.get_by_label(&remove_name("woord1")).focus();
    h.run();
    assert!(h.query_by_role_and_label(Role::TextInput, &find).is_none());
    assert_eq!(buttons(&h).len(), 8);
}
