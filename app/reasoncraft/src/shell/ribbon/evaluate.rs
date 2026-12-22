//! The Evaluate ribbon tab: rate the selection, clear ratings and choose how
//! ratings show on the map.

use eframe::egui::Ui;
use reasoncraft_core::{Acceptance, CardStrength, ClearScope, SourceRating};

use super::{State, close_drop_down, command, group, large};
use crate::a11y::{in_group, labelled};
use crate::actions::{Action, Rate, Rated, is_enabled, rated};
use crate::app::ReasonCraftApp;
use crate::canvas::input::{Os, shortcut_for, shortcut_text};
use crate::commands;
use crate::doc_tab::DocTab;
use crate::i18n::{FluentArgs, t, t_args};
use crate::shell::icons::Icon;
use crate::theme::Tokens;

pub(super) fn show(ui: &mut Ui, app: &mut ReasonCraftApp) {
    let tk = app.tokens;
    let tab = app.active_tab();
    let (mut acceptance, mut strength, mut source) = (None, None, None);
    match rated(tab) {
        Some(Rated::Acceptance(b)) => acceptance = tab.doc.boxes[&b].acceptance,
        Some(Rated::Strength(c)) => strength = tab.doc.cards[&c].strength,
        Some(Rated::Source(b)) => source = tab.doc.boxes[&b].source_rating,
        None => {}
    }
    let mut out = Vec::new();
    let keys = rating_keys(app.os);
    let tip = |key: &str| t_args(key, &keys);

    use Acceptance as A;
    use CardStrength as C;
    use SourceRating as S;
    let claim = [
        ("evaluate.accept", A::Accept),
        ("evaluate.unsure", A::Unsure),
        ("evaluate.reject", A::Reject),
    ];
    let card = [
        ("evaluate.strong", C::Strong),
        ("evaluate.weak", C::Weak),
        ("evaluate.card_nil", C::Nil),
    ];
    let src = [
        ("evaluate.solid", S::Solid),
        ("evaluate.shaky", S::Shaky),
        ("evaluate.source_nil", S::Nil),
    ];
    let name = t("group.eval_claim");
    group(ui, &tk, Icon::Accept, &name, |ui| {
        let tip = tip("eval.tip.claim");
        out.extend(scale(
            ui,
            &tk,
            tab,
            (&name, &tip),
            acceptance,
            claim,
            Action::SetAcceptance,
        ));
    });
    let name = t("group.eval_card");
    group(ui, &tk, Icon::Strong, &name, |ui| {
        let tip = tip("eval.tip.card");
        out.extend(scale(
            ui,
            &tk,
            tab,
            (&name, &tip),
            strength,
            card,
            Action::SetStrength,
        ));
    });
    let name = t("group.eval_source");
    group(ui, &tk, Icon::Source, &name, |ui| {
        let tip = tip("eval.tip.source");
        out.extend(scale(
            ui,
            &tk,
            tab,
            (&name, &tip),
            source,
            src,
            Action::SetSourceRating,
        ));
    });
    group(ui, &tk, Icon::Clear, &t("group.eval_clear"), |ui| {
        let selection = tab
            .selection
            .map(|item| Action::ClearEvaluation(ClearScope::Item(item)));
        let enabled = selection.as_ref().is_some_and(|a| is_enabled(tab, a));
        if large(
            ui,
            &tk,
            Icon::Clear,
            &t("eval.clear_selection"),
            enabled,
            State::Plain,
        )
        .on_hover_text(tip("eval.tip.clear_selection"))
        .clicked()
        {
            if let Some(clear) = &selection {
                close_drop_down(ui, clear);
            }
            out.extend(selection);
        }
        // Not `command`, whose own tooltip would come on top of this one.
        let map = commands::get("evaluate.clear_map");
        let on = is_enabled(tab, &map.action);
        if large(ui, &tk, map.ribbon_icon(), &t(map.label), on, State::Plain)
            .on_hover_text(tip("eval.tip.clear_map"))
            .clicked()
        {
            close_drop_down(ui, &map.action);
            out.push(map.action.clone());
        }
    });
    group(ui, &tk, Icon::Markers, &t("group.eval_view"), |ui| {
        display_toggles(ui, app, &mut out);
    });
    app.pending.extend(out);
}

/// One rating scale: a button per value (a registry command id), "on" for
/// the current value, named with the `group` it is in (Strong, Weak and
/// Nil of a card; Solid, Shaky and Nil of a source). Clicking the current
/// value clears it. Returns the clicked button's action.
fn scale<T: Copy + PartialEq>(
    ui: &mut Ui,
    tk: &Tokens,
    tab: &DocTab,
    (group, tip): (&str, &str),
    current: Option<T>,
    values: [(&str, T); 3],
    set: fn(Option<T>) -> Action,
) -> Option<Action> {
    let mut clicked = None;
    for (id, value) in values {
        let on = current == Some(value);
        let cmd = commands::get(id);
        let action = cmd.action.clone();
        let enabled = is_enabled(tab, &action);
        let label = t(cmd.label);
        let button = large(
            ui,
            tk,
            cmd.ribbon_icon(),
            &label,
            enabled,
            State::Toggle(on),
        );
        if labelled(button, in_group(group, &label))
            .on_hover_text(tip)
            .clicked()
        {
            clicked = Some(if on { set(None) } else { action });
        }
    }
    clicked
}

/// The "show markers" and "evaluation shading" toggles (Evaluate and View tabs).
pub(super) fn display_toggles(ui: &mut Ui, app: &ReasonCraftApp, out: &mut Vec<Action>) {
    let tk = app.tokens;
    let toggles = [
        ("evaluate.markers", app.settings.show_markers),
        ("evaluate.shading", app.settings.eval_shading),
    ];
    for (id, on) in toggles {
        command(ui, &tk, id, true, State::Toggle(on), out);
    }
}

/// The rating keys of `os`, for the tooltips: `high`, `mid`, `low`,
/// `clear` and `clear_map`.
fn rating_keys(os: Os) -> FluentArgs<'static> {
    let mut args = FluentArgs::new();
    for (name, action) in [
        ("high", Action::Rate(Rate::High)),
        ("mid", Action::Rate(Rate::Mid)),
        ("low", Action::Rate(Rate::Low)),
        ("clear", Action::Rate(Rate::Clear)),
        ("clear_map", Action::ClearEvaluation(ClearScope::Map)),
    ] {
        let keys = shortcut_for(&action, os).map(|s| shortcut_text(s, os));
        args.set(name, keys.unwrap_or_default());
    }
    args
}
