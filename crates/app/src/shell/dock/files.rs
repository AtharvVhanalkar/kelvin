use rune::{El, col, row, spacer};
use serde_json::Value;

use super::super::chrome::icon_button;
use super::super::frame::Frame;
use super::super::keymap::Action;
use super::super::{State, View, icons, layers_panel};
use super::{Side, set_open, via_of};
use crate::theme::{space, step};

const SETTING: &str = "files";

pub(crate) fn available(s: &State) -> bool {
    matches!(s.ui.view, View::Board | View::Schematic) && s.manager.files.is_some() && !s.manager.shown
}

fn offered(s: &State) -> bool {
    available(s) && s.tour.is_none() && !s.vcs.open
}

pub(super) fn chosen(s: &State) -> bool {
    s.ui.files_tab && offered(s)
}

pub(crate) fn shown(s: &State) -> bool {
    chosen(s) && Frame::of(s, s.ui.window_size).sidebar > 0.0
}

pub(super) fn strip_height(s: &State) -> f32 {
    if offered(s) { space::HEADER_H } else { 0.0 }
}

fn choose(s: &mut State, files: bool) {
    s.ui.files_tab = files;
    if files {
        if let Some(files) = s.manager.files.as_mut() {
            files.refresh();
        }
        s.vcs_refresh();
    }
    if let Some(dir) = kelvin_engine::project::user_settings_dir().filter(|_| !crate::dialogs::session_only()) {
        crate::update_notice::remember_in(&dir, "docks", SETTING, Value::Bool(files));
    }
}

pub(super) fn restore(s: &mut State, section: &serde_json::Map<String, Value>) {
    s.ui.files_tab = section.get(SETTING).and_then(Value::as_bool).unwrap_or(false);
}

pub(crate) fn toggle(s: &mut State) {
    if shown(s) {
        return choose(s, false);
    }
    if !available(s) {
        return;
    }
    s.vcs.open = false;
    choose(s, true);
    if !shown(s) {
        let via = via_of(s);
        set_open(s, Side::Left, true, via);
    }
}

pub(crate) fn in_design(s: &mut State, open: bool, toggle: impl FnOnce(&mut State)) {
    let covered = shown(s);
    if s.ui.files_tab {
        choose(s, false);
    }
    if !(covered && open) {
        toggle(s);
    }
}

pub(super) fn tabs(s: &State) -> Option<El> {
    if !offered(s) {
        return None;
    }
    let c = &s.theme.c;
    let tab = |label: &'static str, files: bool| {
        let on = s.ui.files_tab == files;
        layers_panel::tab_button(s, s.tr(label), on, move |s| {
            if !on {
                choose(s, files);
            }
        })
        .preserve_focus_on_press(true)
    };
    let hide = s.ui.files_tab.then(|| {
        icon_button(c, "files-hide".into(), &icons::PANEL_HIDE, space::ICON_BUTTON, false)
            .label("Hide Files")
            .help("Hide Files")
            .help_keys(s.keymap.caps(Action::ToggleLeftDock))
            .on_press_tx(|s: &mut State, tx| super::run_by_key(s, tx.by_keys(), Action::ToggleLeftDock))
    });
    Some(row().key("left-tabs").h(space::HEADER_H).px(step::S2).gap(step::HALF).items_center().child(tab("Design", false)).child(tab("Files", true)).child(spacer()).children(hide))
}

pub(super) fn pane(s: &State, room: f32) -> El {
    col().key("sidebar-files").h(room).min_h(0.0).min_w(0.0).children(s.manager.files.as_ref().map(|files| crate::project_manager::tree(s, files)))
}

pub(crate) fn scene(s: &mut State, view: View) {
    s.set_view(view);
    toggle(s);
}
