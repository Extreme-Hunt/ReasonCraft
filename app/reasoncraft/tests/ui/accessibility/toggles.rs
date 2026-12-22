//! Only what a click turns on and off is announced as a toggle. A tab or a
//! row is selected or not, one of several choices is a radio button, and
//! any other button is just a button.

use super::*;
use accesskit::{Role, Toggled};
use reasoncraft::a11y::in_group;
use reasoncraft::commands;

/// The buttons that are toggles, by name.
fn toggles() -> Vec<String> {
    let mut out: Vec<String> = [
        "view.panel_left",
        "view.panel_right",
        "view.numbers",
        "view.source_icons",
        "evaluate.markers",
        "evaluate.shading",
        // While "Move to…" runs, its button stops it.
        "home.connect",
    ]
    .iter()
    .map(|id| t(commands::get(id).label))
    .collect();
    for key in [
        "find.match_case.tip",
        "find.whole_word.tip",
        "outline.toggle.numbering",
        "outline.toggle.labels",
        "outline.toggle.indent",
        "outline.toggle.colour",
        "outline.toggle.notes",
    ] {
        out.push(t(key));
    }
    // A click on the current rating takes it away.
    for (group, ids) in [
        ("claim", ["accept", "unsure", "reject"]),
        ("card", ["strong", "weak", "card_nil"]),
        ("source", ["solid", "shaky", "source_nil"]),
    ] {
        let group = t(&format!("group.eval_{group}"));
        for id in ids {
            let label = t(commands::get(&format!("evaluate.{id}")).label);
            out.push(in_group(&group, &label));
        }
    }
    out
}

/// The controls shown now that are announced as toggles and are none.
pub(super) fn false_toggles(h: &H) -> Vec<String> {
    let toggles = toggles();
    let mut out = Vec::new();
    for node in h.root().children_recursive() {
        let node = node.accesskit_node();
        let (role, name) = (node.role(), name(&node));
        let real = match role {
            Role::CheckBox | Role::RadioButton => true,
            Role::Button => toggles.contains(&name),
            _ => false,
        };
        if node.toggled().is_some() && !real {
            out.push(format!("not a toggle: {role:?} {name:?}"));
        }
        let item = matches!(role, Role::Tab | Role::ListItem);
        if item && control(&node) && node.is_selected().is_none() {
            out.push(format!("selected or not? {role:?} {name:?}"));
        }
    }
    out
}

/// Whether the tree says that `role` `name` is selected.
fn selected(h: &H, role: Role, name: &str) -> bool {
    let node = h.get_by_role_and_label(role, name);
    node.accesskit_node().is_selected() == Some(true)
}

#[test]
fn tabs_and_rows_say_which_one_is_selected() {
    let (mut h, reason) = sample_harness();
    act(&mut h, Action::Select(Some(Item::Box(reason))));
    let (outline, essay) = (t("text.tab.outline"), t("text.tab.essay"));
    act(&mut h, Action::SetTextTab(TextTab::Outline));
    assert!(selected(&h, Role::Tab, &outline) && !selected(&h, Role::Tab, &essay));
    let (home, view) = (t("ribbon.tab.home"), t("ribbon.tab.view"));
    assert!(selected(&h, Role::Tab, &home) && !selected(&h, Role::Tab, &view));
    let rows: Vec<bool> = h
        .query_all_by_role(Role::ListItem)
        .map(|n| n.accesskit_node().is_selected() == Some(true))
        .collect();
    assert_eq!(rows.iter().filter(|on| **on).count(), 1, "{rows:?}");
}

/// Every menu of the ribbon and the tab row, open.
#[test]
fn a_choice_in_a_menu_is_a_radio_button() {
    let (mut h, _) = sample_harness();
    let card = h.state().tabs[0].doc.cards.keys().next().copied().unwrap();
    act(&mut h, Action::Select(Some(Item::Card(card))));
    // English by choice, not as the system's language ("System" is also a
    // theme).
    h.state_mut().settings.ui_language = Some("en".into());
    let mut all = Vec::new();
    for (ribbon, menu, on, off) in [
        (
            RibbonTab::Home,
            "action.box_type",
            "card_kind.reason",
            "card_kind.objection",
        ),
        (
            RibbonTab::View,
            "action.ui_language",
            "view.language.en",
            "view.language.nl",
        ),
        (
            RibbonTab::View,
            "action.layout_direction",
            "view.direction.top_down",
            "view.direction.left_right",
        ),
        (
            RibbonTab::View,
            "action.connector_style",
            "view.connector.curved",
            "view.connector.elbow",
        ),
        (
            RibbonTab::View,
            "action.minimap",
            "view.minimap.on",
            "view.minimap.off",
        ),
    ] {
        h.state_mut().ribbon_tab = ribbon;
        h.run();
        h.get_by_label(&t(menu)).click();
        h.run();
        all.extend(false_toggles(&h));
        let label = |key: &str| match key.starts_with("view.") {
            true => t(commands::get(key).label),
            false => t(key),
        };
        for (key, chosen) in [(on, Toggled::True), (off, Toggled::False)] {
            let label = label(key);
            let node = h.get_by_role_and_label(Role::RadioButton, &label);
            assert_eq!(node.accesskit_node().toggled(), Some(chosen), "{key}");
        }
        h.key_press(Key::Escape);
        h.run();
    }
    assert!(all.is_empty(), "{all:#?}");
}

/// The choices outside a menu: the theme, a language, a page of the File
/// tab, a comment's verdict.
#[test]
fn choices_and_pages_say_which_one_holds() {
    let (mut h, reason) = sample_harness();
    let chosen = |h: &H, name: &str| {
        let node = h.get_by_role_and_label(Role::RadioButton, name);
        node.accesskit_node().toggled() == Some(Toggled::True)
    };
    act(&mut h, Action::OpenComments(reason));
    assert!(chosen(&h, &t("comment.verdict.none")));
    act(&mut h, Action::CloseComments);
    h.state_mut().ribbon_tab = RibbonTab::View;
    h.run();
    assert!(chosen(&h, &t("theme.system")));
    assert!(!chosen(&h, &t("theme.dark")));
    h.state_mut().ribbon_tab = RibbonTab::File;
    h.run();
    h.get_by_label(&t("backstage.settings")).click();
    h.run();
    assert!(selected(&h, Role::Tab, &t("backstage.settings")));
    assert!(!selected(&h, Role::Tab, &t("backstage.about")));
    let system = in_group(&t("settings.theme"), &t("theme.system"));
    assert!(chosen(&h, &system));
}
