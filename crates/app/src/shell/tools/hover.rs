use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_render::pcb::ItemId as Painted;
use rune::{El, LineCap, Shape, canvas, col, text};

use super::{board, per_point, screen, world};
use kelvin_app::canvas::Touch;
use crate::shell::sheets::box_of;
use crate::shell::{BOARD, SHEET, State, View};
use crate::theme::{motion, radius, space, text as ty};

const HOVER_PIXELS: f64 = 2.0;
const PAD_POINTS: f32 = 3.0;
const HALO_EXTRA_POINTS: f32 = 6.0;

#[derive(Clone, Debug, PartialEq)]
enum Key {
    Board(Painted),
    Sheet(Kiid),
}

#[derive(Clone, Debug, PartialEq)]
enum Probe {
    Board(Painted),
    Sheet(Kiid),
}

#[derive(Clone, Debug)]
pub struct Hovered {
    probe: Probe,
    key: Key,
    bounds: (V2, V2),
    segment: Option<(V2, V2, i32)>,
    overlap: Option<Overlap>,
}

#[derive(Clone, Debug, PartialEq)]
struct Overlap {
    tracks: Vec<(usize, Kiid)>,
    current: usize,
    cycled: bool,
    revision: u64,
}

fn wanted(s: &State) -> bool {
    s.tools.active.is_none() && s.tools.select.at_rest() && !s.tools.select.panning && s.agents.pending.is_none() && matches!(s.ui.view, View::Board | View::Footprint | View::Schematic)
}

fn area((lo, hi): (V2, V2)) -> f64 {
    f64::from(hi.x - lo.x) * f64::from(hi.y - lo.y)
}

fn board_probe(s: &State, at: V2) -> Option<(Painted, Option<Overlap>)> {
    let host = board::host(s)?;
    let pixel = per_point(s);
    let accuracy = super::select::ACCURACY_PIXELS * pixel;
    let under = board::under(s, at, accuracy);
    let mut tracks = Vec::new();
    let nearest = under.iter().filter_map(|&(handle, distance, bounds)| {
        let item = host.pcb.item_of(handle)?;
        if let Painted::Track(i) = item
            && !host.footprint_editor
            && let BoardTrack::Track(track) = host.board.tracks.get(i)?
        {
            if s.tools.select.filter.board_rejects(host.canvas, host.board, board::engine_item(item)?, false).is_some()
                || (s.appearance.high_contrast != kelvin_render::pcb::HighContrastMode::Normal && track.layer.0 != i32::from(s.active_layer().0))
            {
                return None;
            }
            if track.mid.is_none() && !tracks.iter().any(|&(index, _)| index == i) {
                tracks.push((i, track.uuid));
            }
        }
        (distance <= HOVER_PIXELS * pixel).then_some((item, bounds, distance))
    }).filter(|(item, ..)| !matches!(item, Painted::Zone(_) | Painted::FpZone(..) | Painted::BoardOutline))
        .min_by(|a, b| {
            let rank = |(_, bounds, distance): &(Painted, (V2, V2), f64)| ((distance / pixel) as i64, area(*bounds));
            let (a, b) = (rank(a), rank(b));
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
        });
    if tracks.len() >= 2 {
        let picked = board::resolve(s, board::gather_under(s, at, accuracy, super::select::Modifiers::default(), &under));
        let ordered: Option<Vec<_>> = picked.kept.iter().map(|hit| tracks.iter().find(|(_, id)| *id == hit.id).copied()).collect();
        if let Some(tracks) = ordered.filter(|kept| kept.len() > 1) {
            let revision = super::revision(s)?;
            let overlap = match s.tools.select.hover.as_ref().and_then(|h| h.overlap.as_ref()) {
                Some(held) if held.revision == revision && held.tracks.len() == tracks.len() && held.tracks.iter().all(|item| tracks.contains(item)) => held.clone(),
                _ => Overlap { tracks, current: 0, cycled: false, revision },
            };
            return Some((Painted::Track(overlap.tracks[overlap.current].0), Some(overlap)));
        }
    }
    nearest.map(|(item, ..)| (item, None))
}

fn board_target(s: &State, item: Painted) -> Option<Hovered> {
    let host = board::host(s)?;
    let scene = &s.canvases[host.canvas].scene;
    let owner = match item {
        Painted::FpPad(..) if host.free_pads => None,
        Painted::Footprint(f) | Painted::FpPad(f, _) | Painted::FpDrawing(f, _) | Painted::FpField(f, _) | Painted::FpZone(f, _) | Painted::FpPoint(f, _) if !host.footprint_editor => Some(f),
        _ => None,
    };
    let (key, bounds) = match owner {
        Some(f) => (Painted::Footprint(f), host.pcb.footprint_box(f, true)?),
        None => (item, box_of(scene, host.pcb.handles(item))?),
    };
    let segment = match (item, owner) {
        (Painted::Track(i), None) => match host.board.tracks.get(i) {
            Some(BoardTrack::Track(track)) if track.mid.is_none() => Some((board::mirror(s, track.start), board::mirror(s, track.end), track.width)),
            _ => None,
        },
        _ => None,
    };
    Some(Hovered { probe: Probe::Board(item), key: Key::Board(key), bounds, segment, overlap: None })
}

fn sheet_probe(s: &State, at: V2) -> Option<Kiid> {
    let sheets = s.sheets.as_ref()?;
    let scene = &s.canvases[SHEET].scene;
    let pixel = per_point(s);
    let (index, ..) = scene
        .hit_test(at, (HOVER_PIXELS * pixel).round() as i32)
        .into_iter()
        .filter_map(|(handle, distance)| Some((sheets.item_of(handle)?, scene.bounds(handle).map_or(f64::MAX, area), (distance / pixel) as i64)))
        .min_by(|a, b| a.2.cmp(&b.2).then(a.1.total_cmp(&b.1)))?;
    let item = sheets.items.get(index)?;
    (!sheets.groups.is_group(item.uuid)).then_some(item.uuid)
}

fn sheet_target(s: &State, uuid: Kiid) -> Option<Hovered> {
    let sheets = s.sheets.as_ref()?;
    let scene = &s.canvases[SHEET].scene;
    let item = sheets.items.iter().find(|item| item.uuid == uuid)?;
    let bounds = box_of(scene, item.handles.iter().filter(|h| !sheets.is_background(**h)))?;
    Some(Hovered { probe: Probe::Sheet(uuid), key: Key::Sheet(uuid), bounds, segment: None, overlap: None })
}

fn hovered_net(s: &State, item: Option<&Hovered>) -> Option<i32> {
    if s.ui.view != View::Board { return None; }
    let Key::Board(Painted::Track(i)) = &item?.key else { return None };
    let BoardTrack::Track(track) = s.pcb.as_ref()?.board().tracks.get(*i)? else { return None };
    (track.net > 0).then_some(track.net)
}

fn trace(s: &mut State, next: Option<&Hovered>) {
    let net = hovered_net(s, next);
    if net == hovered_net(s, s.tools.select.hover.as_ref()) { return; }
    let emphasis = s.board_emphasis();
    if !emphasis.nets.is_empty() || !emphasis.brightened.is_empty() || s.tour.is_some() { return; }
    let Some(pcb) = &mut s.pcb else { return };
    let scene = &mut s.canvases[BOARD].scene;
    pcb.emphasize(scene, &emphasis.brightened, net.as_slice(), emphasis.dim);
    if net.is_some() {
        scene.dim_override = Some(0.68);
    }
}

fn set(s: &mut State, next: Option<Hovered>) -> bool {
    let same = match (&s.tools.select.hover, &next) {
        (Some(a), Some(b)) => a.key == b.key && a.overlap == b.overlap,
        (None, None) => true,
        _ => false,
    };
    if !same { trace(s, next.as_ref()); }
    if !same || next.is_some() {
        s.tools.select.hover = next;
    }
    !same
}

pub fn clear(s: &mut State) -> bool {
    set(s, None)
}

pub fn update(s: &mut State, point: [f32; 2]) -> bool {
    if !wanted(s) {
        return clear(s);
    }
    let at = world(s, point);
    let (probe, overlap) = match s.ui.view {
        View::Schematic => (sheet_probe(s, at).map(Probe::Sheet), None),
        _ => board_probe(s, at).map_or((None, None), |(kind, overlap)| (Some(Probe::Board(kind)), overlap)),
    };
    if let Some(held) = &s.tools.select.hover && Some(&held.probe) == probe.as_ref() && held.overlap == overlap {
        return matches!(held.key, Key::Board(Painted::Track(_) | Painted::Footprint(_)));
    }
    let next = match probe {
        Some(Probe::Sheet(uuid)) => sheet_target(s, uuid),
        Some(Probe::Board(item)) => board_target(s, item).map(|mut hit| {
            hit.overlap = overlap;
            hit
        }),
        None => None,
    };
    if matches!(&next, Some(Hovered { key: Key::Board(Painted::Footprint(_)), .. })) {
        super::courtyard::warm(s);
    }
    set(s, next)
}

fn overlap(s: &State) -> Option<&Overlap> {
    let stack = s.tools.select.hover.as_ref()?.overlap.as_ref()?;
    (wanted(s) && super::revision(s) == Some(stack.revision) && s.palette.menu.is_none() && s.chooser.is_none()).then_some(stack)
}

pub(crate) fn cycle(s: &mut State) -> bool {
    let Some(mut stack) = overlap(s).cloned() else { return false };
    stack.current = (stack.current + 1) % stack.tracks.len();
    stack.cycled = true;
    let Some(mut next) = board_target(s, Painted::Track(stack.tracks[stack.current].0)) else { return false };
    next.overlap = Some(stack);
    set(s, Some(next))
}

#[derive(Clone, Copy)]
pub(super) enum Pick {
    Ask,
    Chosen(Kiid),
}

pub(super) fn previewed(s: &State) -> Option<Pick> {
    let stack = overlap(s)?;
    Some(if stack.cycled { Pick::Chosen(stack.tracks[stack.current].1) } else { Pick::Ask })
}

pub(super) fn track_label(s: &State, id: Kiid) -> Option<String> {
    use kelvin_engine::pcb::drc::describe::track_length;
    use kelvin_engine::pcb::expr::item::ItemId;
    if s.ui.view != View::Board { return None }
    let ItemId::Track(index) = s.engine.as_ref()?.board_item(&id)? else { return None };
    let board = s.board()?;
    let BoardTrack::Track(track) = board.tracks.get(index as usize)? else { return None };
    let name = crate::shell::net_name::display_net(board.net_name(track.net));
    let net = if name.is_empty() { "No net" } else { &name };
    let length = super::measure::dimension_label("", track_length(track), super::measure::units(s), true);
    Some(format!("{net} · {} · {length}", board.layer_name(track.layer)))
}

pub(super) fn cue(s: &State) -> Option<El> {
    if s.ui.view != View::Board || !wanted(s) || s.tour.is_some() || s.palette.menu.is_some() || s.chooser.is_some() || s.ui.palette_open { return None; }
    let hovered = s.tools.select.hover.as_ref()?;
    let Key::Board(item) = hovered.key else { return None };
    let board = s.pcb.as_ref()?.board();
    let label = match item {
        Painted::Track(i) => {
            let BoardTrack::Track(track) = board.tracks.get(i)? else { return None };
            track_label(s, track.uuid)?
        }
        Painted::Footprint(i) => {
            let fp = board.footprints.get(i)?;
            let detail = if fp.locked { "Locked" } else { fp.value() };
            if detail.is_empty() { fp.reference().to_owned() } else { format!("{} · {detail}", fp.reference()) }
        }
        _ => return None,
    };
    let count = overlap(s).map(|stack| format!("{} of {} · Tab for next", stack.current + 1, stack.tracks.len()));
    let c = &s.theme.c;
    let viewport = super::canvas(s).viewport();
    let w = (label.chars().count() as f32 * 7.0 + 22.0).clamp(if count.is_some() { 164.0 } else { 72.0 }, 320.0).min((viewport[0] as f32 - 16.0).max(1.0));
    let [x, y] = super::hint::place(s, s.ui.pointer?, [w, if count.is_some() { 48.0 } else { 28.0 }], viewport);
    let spoken = count.as_ref().map_or_else(|| label.clone(), |words| format!("{label}. {words}"));
    Some(col().key("pick-preview").pin(Some(x), Some(y), None, None).w(w).px(space::ROW_PAD).py(crate::theme::step::S1H)
        .role("status").label(spoken).radius(radius::ROW).fill(c.ink).transition(motion::at_once())
        .child(crate::shell::chrome::Cut::Head.text(&label).font(ty::LABEL_STRONG.features("'tnum' 1")).color(c.ground).max_lines(1))
        .children(count.map(|words| text(words).font(ty::MICRO).color(c.ground))))
}

pub fn touched(s: &mut State, touch: Touch) -> bool {
    let cleared = clear(s);
    match touch {
        Touch::Zoom => cleared,
        Touch::PanStart | Touch::PanEnd => {
            s.tools.select.panning = touch == Touch::PanStart;
            true
        }
    }
}

pub fn overlay(s: &State) -> Option<El> {
    let hovered = s.tools.select.hover.as_ref()?;
    let c = &s.theme.c;
    let shape = match hovered.segment {
        Some((a, b, width)) => {
            let line = (f64::from(width) / per_point(s)) as f32 + HALO_EXTRA_POINTS;
            Shape::new().line(screen(s, a), screen(s, b), line, LineCap::Round, c.accent.alpha(0.42))
        }
        None => {
            let (lo, hi) = (screen(s, hovered.bounds.0), screen(s, hovered.bounds.1));
            let (x0, x1) = (lo[0].min(hi[0]) - PAD_POINTS, lo[0].max(hi[0]) + PAD_POINTS);
            let (y0, y1) = (lo[1].min(hi[1]) - PAD_POINTS, lo[1].max(hi[1]) + PAD_POINTS);
            Shape::new().stroke_with(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], true, 1.5, LineCap::Butt, c.accent.alpha(0.8))
        }
    };
    Some(canvas(shape).key("hover").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).transition(motion::at_once()))
}
