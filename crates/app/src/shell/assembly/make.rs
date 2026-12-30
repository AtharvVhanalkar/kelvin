use super::view::button;
use super::*;
use crate::shell::{feedback::Kind, palette::form_export};
use crate::theme::{space, text as ty};
use rune::{El, ScrollSpec, col, row, spacer, text};

fn export(s: &mut State, tx: &mut Tx, package: bool) {
    let Some(p) = s.product.as_mut() else { return };
    if p.dirty()
        || p.recovery
        || s.workspace.parked().any(|tab| {
            tab.doc.dirty
                && tab.engine.as_ref().and_then(|e| e.design().board.as_ref()).is_some_and(|(path, _)| p.loaded.boards.values().any(|b| b.file == *path))
        })
    {
        p.error = "Save the assembly and its boards before exporting.".into();
        return;
    }
    let file = p.path.clone();
    let title = if package { "Box-build package" } else { "Assembly guide" };
    let options = FileDialogOptions {
        title: if package { "Save box-build package" } else { "Name a new guide folder" }.into(),
        directory: Some(p.loaded.dir.clone()),
        ..Default::default()
    };
    let options = if package { options.filter("ZIP archive", &["zip"]) } else { options };
    tx.save_file(options, move |s: &mut State, result, _| {
        let Ok(Some(path)) = result else { return };
        let output = path.clone();
        let input = file.clone();
        let work = move || kelvin_ax::assembly_guide::export(&input, &[], &output, 1, package, false, false);
        let location = path.display().to_string();
        if let Err(error) = form_export::off_the_frame(s, title, path, work, move |s, result| match result {
            Ok(_) => s.say(Kind::Saved, title, location),
            Err(message) => s.say(Kind::SaveFailed, title, message),
        }) {
            s.say(Kind::SaveFailed, title, error);
        }
    });
}

pub(super) fn view(s: &State, p: &Product) -> El {
    let c = &s.theme.c;
    let mut list = col().w_full().px(space::DIALOG_PAD).gap(space::ROW_PAD).child(text("Parts for one assembly").font(ty::BODY_STRONG).color(c.ink));
    for item in bom::rows(&p.loaded, 1) {
        list = list.child(
            row()
                .items_center()
                .gap(space::ROW_PAD)
                .child(text(item.name).font(ty::BODY).color(c.ink).wrap())
                .child(spacer())
                .child(text(item.per_unit.to_string()).font(ty::FIGURE).color(c.ink)),
        );
    }
    list = list.child(row().flex_wrap().child(button(s, "Assembly guide", |s, tx| export(s, tx, false))).child(button(
        s,
        "Box-build package",
        |s, tx| export(s, tx, true),
    )));
    col().w_full().min_h(0.).shrink().scroll(ScrollSpec { stick_bottom: false }).child(list)
}
