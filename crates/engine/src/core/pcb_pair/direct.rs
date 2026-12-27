use crate::geom::V2;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::pad::{Pad, PadAttrib};
use crate::pcb::padstack::PadShape;

use super::gate::End;

pub(super) fn half_pad(pad: &Pad, layers: &[PcbLayerId]) -> Option<V2> {
    let &[layer] = layers else { return None };
    if pad.attribute != PadAttrib::Smd || pad.padstack.drill.size != V2::new(0, 0) || pad.shape_pos(layer) != pad.pos
        || !matches!(pad.shape(layer), PadShape::Rectangle | PadShape::RoundRect | PadShape::Oval | PadShape::Circle)
    {
        return None;
    }
    let size = pad.size(layer);
    match pad.padstack.orientation.degrees().rem_euclid(180.0) {
        0.0 => Some(V2::new(size.x / 2, size.y / 2)),
        90.0 => Some(V2::new(size.y / 2, size.x / 2)),
        _ => None,
    }
}

pub(super) fn parallel(ends: &[End; 2], width: i32, pitch: i32) -> Option<[Vec<V2>; 2]> {
    let delta = ends[1].at[0] - ends[0].at[0];
    let axes = |p: V2| if delta.x.abs() >= delta.y.abs() { p } else { V2::new(p.y, p.x) };
    let span = |end: &End| axes(end.at[1] - end.at[0]).y;
    let reverse = span(&ends[0]).abs() > span(&ends[1]).abs();
    let [near, far] = if reverse { [&ends[1], &ends[0]] } else { [&ends[0], &ends[1]] };
    let sign = span(near).signum();
    if span(near).abs() < pitch || span(far).signum() != sign {
        return None;
    }
    let radius = (width + 1) / 2;
    let mut lines = [Vec::new(), Vec::new()];
    for (side, line) in lines.iter_mut().enumerate() {
        let [a, b] = [near, far].map(|end| axes(end.at[side]));
        let [u, v] = [axes(near.half_pad[side]?), axes(far.half_pad[side]?)];
        if u.x.min(u.y).min(v.x).min(v.y) < radius {
            return None;
        }
        let inward = if side == 0 { sign } else { -sign };
        let y = a.y + inward * (u.y - radius).min((span(near).abs() - pitch) / 2);
        let z = b.y + inward * (v.y - radius).min((span(far).abs() - pitch) / 2);
        let start = z.clamp(a.y.min(y), a.y.max(y));
        let z = start.clamp(b.y.min(z), b.y.max(z));
        let turn = (start - z) * inward;
        if turn < 0 || a.x == b.x {
            return None;
        }
        line.push(axes(V2::new(a.x, start)));
        if turn > 0 {
            let run = b.x - a.x;
            if run.abs() <= v.x + turn {
                return None;
            }
            let edge = b.x - run.signum() * v.x;
            line.push(axes(V2::new(edge - run.signum() * turn, start)));
            line.push(axes(V2::new(edge, z)));
        }
        line.push(axes(V2::new(b.x, z)));
        if reverse {
            line.reverse();
        }
    }
    Some(lines)
}
