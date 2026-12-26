use super::*;
use kelvin_engine::jobs::PcbRender;
use kelvin_engine::pcb::export::BoardFile;
use kelvin_render::model3d::encode_png;
use std::path::Path;

const EDGE: u32 = 1400;

pub fn reply_view(project: &Path, models: Option<&Path>, view: &str, focus: Option<&str>) -> Result<Vec<u8>, String> {
    if !matches!(view, "schematic" | "board" | "3d") {
        return Err("Choose schematic, board or 3d.".into());
    }
    if view == "3d" && focus.is_some() {
        return Err("A 3D view shows the whole board.".into());
    }
    if focus.is_some_and(|name| name.is_empty() || name.contains(['/', '\\', ':']) || name.chars().any(char::is_whitespace)) {
        return Err("Use a reference designator such as R1.".into());
    }
    let engine = Engine::open(project).map_err(|error| error.to_string())?;
    let ax = engine.ax();
    let names = ax.names();
    let (mut scene, frame) = if view == "schematic" {
        let schematic = engine.design().schematic.as_ref().ok_or("This project has no schematic.")?;
        if schematic.hierarchy.is_empty() {
            return Err("The schematic has no sheets.".into());
        }
        let symbol = focus.map(|name| names.symbols(name).map_err(|error| error.to_string())).transpose()?.and_then(|symbols| symbols.first());
        let mut sheet = sheet_scene(&engine, symbol.map_or(0, |symbol| symbol.sheet));
        for handle in sheet.drawing_sheet {
            sheet.scene.remove(handle);
        }
        let mut frame = match symbol {
            Some(symbol) => sheet.items.iter().filter(|item| item.uuid == symbol.uuid).flat_map(|item| &item.handles)
                .filter_map(|&handle| sheet.scene.bounds(handle)).map(|(lo, hi)| Box2I::by_corners(lo, hi)).reduce(|mut a, b| *a.merge(&b)),
            None => sheet.bounds.map(|(lo, hi)| Box2I::by_corners(lo, hi)),
        }.ok_or("Nothing to draw on this sheet.")?;
        pad(&mut frame, focus, SCH_IU_PER_MM, 52.0);
        (sheet.scene, frame)
    } else {
        let (path, board) = engine.design().board.as_ref().ok_or("This project has no board.")?;
        let mut frame = match focus {
            Some(name) => names.part_boxes(board)[names.part(name).map_err(|error| error.to_string())? as usize],
            None => ax.outline().or_else(|| content_box(board, names)).ok_or("The board is empty.")?,
        };
        if view == "3d" {
            return angled(path, models, board, frame.height() > frame.width(), 0.76);
        }
        let inputs = kelvin_plugins::board_inputs(&engine, board);
        pad(&mut frame, focus, 1e6, 24.0);
        let scene = BoardScene::build(board, &inputs, view_options(), camera(frame, EDGE).1.pixels_per_nm);
        (scene.scene, frame)
    };
    let (_, camera, pixels) = camera(frame, EDGE);
    Ok(gpu(&mut None).map_err(|error| error.to_string())?.png(&mut scene, &camera, pixels))
}

fn pad(frame: &mut Box2I, focus: Option<&str>, scale: f64, span: f64) {
    if focus.is_some() {
        pad_frame(frame, scale);
        let width = frame.width().max((span * scale) as i64).max(2 * frame.height());
        let height = width / 2;
        frame.inflate(((width - frame.width()) / 2) as i32, ((height - frame.height()) / 2) as i32);
    } else {
        let margin = (frame.width().max(frame.height()) / 35) as i32;
        frame.inflate(margin, margin);
    }
}

fn angled(path: &Path, models: Option<&Path>, board: &Board, portrait: bool, zoom: f64) -> Result<Vec<u8>, String> {
    let job = PcbRender { zoom, rotation_x: -35.0, rotation_z: if portrait { 105.0 } else { 15.0 }, width: EDGE as i32, height: EDGE as i32, ..PcbRender::default() };
    let picture = crate::cli::pcb_render::trace_reply(&job, board.clone(), &BoardFile::new(path), models).ok_or("Could not render the board in 3D.")?;
    let [w, h] = picture.size;
    let rgba = picture.top_down_rgba();
    let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
    for (i, _) in rgba.chunks_exact(4).enumerate().filter(|(_, pixel)| pixel[3] != 0) {
        let (x, y) = (i as u32 % w, i as u32 / w);
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    if left == w {
        return Err("The board has no visible 3D geometry.".into());
    }
    if zoom > 0.25 && (left == 0 || top == 0 || right + 1 == w || bottom + 1 == h) {
        return angled(path, models, board, portrait, zoom * 0.75);
    }
    let (x, y) = (left.saturating_sub(32), top.saturating_sub(32));
    let (width, height) = ((right + 33).min(w) - x, (bottom + 33).min(h) - y);
    let mut cropped = Vec::with_capacity((width * height * 4) as usize);
    for row in y..y + height {
        let start = ((row * w + x) * 4) as usize;
        cropped.extend_from_slice(&rgba[start..start + width as usize * 4]);
    }
    Ok(encode_png(&cropped, (width, height)))
}
