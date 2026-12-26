use rune::{El, col, el, row, spacer, text};

use super::{Catalog, Menu, State, draft, form};
use crate::shell::agentbar::{agents::Like, list_models, menus, models::Choice, view::mark_icon};
use crate::shell::chrome::{Weight, button, scrolled};
use crate::theme::{step, text as ty};

fn selected(s: &State) -> Option<usize> {
    let key = form(s).item.account.as_deref()?;
    s.agent_bar.agents.iter().position(|a| a.key() == key)
}

fn toggle(s: &mut State, menu: Menu) {
    if form(s).picker == Some(menu) {
        draft(s).picker = None;
        return;
    }
    if menu != Menu::Provider && let Some(index) = selected(s) {
        let catalog = Catalog::read(&s.agent_bar.agents[index]);
        draft(s).catalog = catalog;
        list_models(s, index);
    }
    draft(s).picker = Some(menu);
}

fn choose(s: &mut State, field: Menu, value: &str) {
    let f = draft(s);
    match field {
        Menu::Provider => {
            let key = (!value.is_empty()).then(|| value.to_owned());
            if f.item.account != key {
                f.item.account = key;
                f.item.model.clear();
                f.item.effort.clear();
            }
        }
        Menu::Model if f.item.model != value => {
            f.item.model = value.into();
            f.item.effort.clear();
        }
        Menu::Effort => f.item.effort = value.into(),
        _ => {}
    }
    f.picker = None;
}

fn options(s: &State, field: Menu) -> El {
    let bar = &s.agent_bar;
    let c = &s.theme.c;
    let f = form(s);
    let list = scrolled(col().key("bot-options").max_h(210.0).gap(step::HALF));
    if field == Menu::Provider {
        return list.child(menus::item(c, "bot-session-account", el().w(16.0), "Choose in chat", None, f.item.account.is_none())
            .on_press(move |s: &mut State| choose(s, field, "")))
            .children(bar.agents.iter().enumerate().map(|(index, a)| {
                let key = a.key();
                menus::item(c, format!("bot-account-{index}"), mark_icon(c, Some(a.like), 16.0), &a.name, None, f.item.account.as_ref() == Some(&key))
                    .on_press(move |s: &mut State| choose(s, field, &key))
            }));
    }
    let Some(agent) = selected(s).and_then(|i| bar.agents.get(i)) else { return list };
    let catalog = bar.listed.get(&agent.key()).and_then(|item| item.as_ref().ok()).unwrap_or(&f.catalog);
    let (current, entries) = if field == Menu::Model {
        (&f.item.model, catalog.names(agent.like))
    } else {
        (&f.item.effort, catalog.efforts(agent.like, &f.item.model))
    };
    let message = match (agent.like, field) {
        (Like::OpenCode, _) => "OpenCode has no choices available for this setting.",
        (_, Menu::Model) => "Run the agent once to load its model list.",
        _ => "This model uses its default effort.",
    };
    list.children(std::iter::once(("", "Default")).chain(entries.iter().copied()).enumerate().map(|(i, (id, name))| {
        let value = id.to_owned();
        menus::item(c, format!("bot-choice-{i}"), el().w(2.0), name, None, current == id)
            .on_press(move |s: &mut State| choose(s, field, &value))
    })).children(entries.is_empty().then(|| text(message).font(ty::LABEL).color(c.ink_muted).wrap()))
}

pub(super) fn view(s: &State) -> El {
    let c = &s.theme.c;
    let f = form(s);
    let agent = selected(s).and_then(|index| s.agent_bar.agents.get(index));
    let account = agent.map(|a| a.name.as_str()).unwrap_or(if f.item.account.is_none() { "Choose in chat" } else { "Unavailable" });
    let choice = Choice { model: f.item.model.clone(), effort: f.item.effort.clone() };
    let action = |field, key, label: &str| {
        button(&s.theme.kit, key, label, Weight::of(f.picker == Some(field)))
            .on_press(move |s: &mut State| toggle(s, field))
    };
    let models = agent.is_some_and(|a| a.like != Like::Droid);
    col().gap(step::S2)
        .child(row().items_center().gap(step::S2).flex_wrap()
            .child(text("Default account").font(ty::BODY_MEDIUM).color(c.ink))
            .child(spacer()).child(action(Menu::Provider, "bot-account", account)))
        .children(models.then(|| row().items_center().gap(step::S2).flex_wrap()
            .child(text("Model").font(ty::BODY_MEDIUM).color(c.ink))
            .child(spacer())
            .child(action(Menu::Model, "bot-model", &choice.title(Menu::Model)))
            .child(action(Menu::Effort, "bot-effort", &format!("Effort · {}", choice.title(Menu::Effort))))))
        .children(f.picker.map(|field| options(s, field)))
}
