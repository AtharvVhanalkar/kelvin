use super::view::button;
use super::*;
use crate::theme::space;
use rune::{El, col};

fn add(s: &mut State, role: Role, name: String, shape: Option<Shape>, hole: Option<(PartRef, [f64; 3])>) {
    change(s, move |p| {
        let a = &mut p.loaded.assembly;
        let id = unique(a, &format!("{role:?}").to_lowercase());
        let mut holes = vec![];
        let mut turn = [0.; 3];
        let at = if let Some((part, point)) = hole {
            if let Some(link) = a.boards.iter().find(|b| b.id == part.board) {
                turn = link.pose.turn;
            }
            holes.push(part);
            point
        } else {
            [0.; 3]
        };
        p.selected = a.boards.len() + a.things.iter().map(|t| t.places.len()).sum::<usize>();
        a.things.push(Thing { id, name, role, shape, places: vec![Pose { at, turn }], quantity: None, holes, grips: vec![], supply: None });
        p.mode = Mode::Place;
    });
}

fn step(_s: &mut State, tx: &mut Tx, role: Role) {
    let options = FileDialogOptions { title: "Choose a STEP file".into(), ..Default::default() }.filter("STEP", &["step", "stp"]);
    tx.open_file(options, move |s: &mut State, result, _| {
        let Ok(Some(path)) = result else { return };
        let Some(p) = s.product.as_mut() else { return };
        let Some(file) = relative(&p.loaded.dir, &path) else {
            p.error = "Choose a STEP file on the assembly drive.".into();
            return;
        };
        add(s, role, path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), Some(Shape::Step { file }), None);
    });
}

fn import_case(s: &mut State) {
    change(s, |p| {
        let mut files = kelvin_ax::enclosure::models(&p.loaded.dir);
        let mut pose = Pose { at: [0.; 3], turn: [0.; 3] };
        if files.is_empty()
            && let Some(b) = p.loaded.assembly.boards.get(p.selected)
            && let Some(folder) = p.loaded.boards.get(&b.id).and_then(|board| board.file.parent())
        {
            files = kelvin_ax::enclosure::models(folder);
            pose = b.pose;
        }
        if files.is_empty() {
            p.error = "No saved case here. Add a case from STEP.".into();
            return;
        }
        let a = &mut p.loaded.assembly;
        let first = a.boards.len() + a.things.iter().map(|t| t.places.len()).sum::<usize>();
        let count = a.things.len();
        for path in files {
            let Some(file) = relative(&p.loaded.dir, &path) else { continue };
            let shape = Some(Shape::Step { file });
            if a.things.iter().any(|t| t.shape == shape) {
                continue;
            }
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let id = unique(a, &format!("case-{name}"));
            a.things.push(Thing { id, name, role: Role::Case, shape, places: vec![pose], quantity: None, holes: vec![], grips: vec![], supply: None });
        }
        if a.things.len() == count {
            p.error = "The case pieces are already in this assembly.".into();
            return;
        }
        p.error.clear();
        p.selected = first;
        p.mode = Mode::Place;
    });
}

pub(super) fn menu(s: &State, p: &Product) -> El {
    let screw = Shape::Screw { thread: 2.5, length: 6., head: 4.5, head_height: 1.7 };
    let mut menu = col()
        .w_full()
        .px(space::ROW_PAD)
        .py(space::ROW_PAD)
        .fill(s.theme.c.panel)
        .child(crate::shell::parts::section_heading(&s.theme.c, "Add hardware").px(space::ROW_PAD).py(space::ROW_PAD));
    for (name, role, shape) in [
        ("M2.5 × 6 mm screw", Role::Screw, Some(screw.clone())),
        ("6 mm standoff", Role::Standoff, Some(Shape::Tube { outer: 5., inner: 2.7, length: 6. })),
        ("M2.5 insert", Role::Insert, Some(Shape::Tube { outer: 4., inner: 2.5, length: 4. })),
        ("Cable", Role::Cable, None),
        ("Battery, 40 × 30 × 6 mm", Role::Battery, Some(Shape::Block { size: [40., 30., 6.] })),
        ("Label", Role::Label, None),
    ] {
        menu = menu.child(button(s, name, move |s, _| add(s, role, name.into(), shape.clone(), None)).key(format!("asm-add-{role:?}")));
    }
    menu = menu.child(button(s, "Import saved case", |s, _| import_case(s))).child(button(s, "Add STEP file", |s, tx| step(s, tx, Role::Other))).child(button(
        s,
        "Add case from STEP",
        |s, tx| step(s, tx, Role::Case),
    ));
    if let Some(b) = p.loaded.assembly.boards.get(p.selected)
        && let Some(board) = p.loaded.boards.get(&b.id)
    {
        for fp in board.board.footprints.iter().filter(|f| f.reference().starts_with('H')) {
            let part = PartRef { board: b.id.clone(), reference: fp.reference().into() };
            let post = part.clone();
            let foot = b.world(fp.pos, -6. - f64::from(board.board.design.board_thickness) / 1e6);
            menu = menu.child(button(s, format!("Standoff under {post}"), move |s, _| {
                add(s, Role::Standoff, "6 mm standoff".into(), Some(Shape::Tube { outer: 5., inner: 2.7, length: 6. }), Some((post.clone(), foot)))
            }));
            let point = b.world(fp.pos, 0.);
            let shape = screw.clone();
            menu = menu.child(button(s, format!("Fit screw in {part}"), move |s, _| {
                add(s, Role::Screw, "M2.5 × 6 mm screw".into(), Some(shape.clone()), Some((part.clone(), point)))
            }));
        }
    }
    menu
}
