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

pub(super) fn shifted(ends: &[End; 2], width: i32, pitch: i32) -> Vec<[Vec<V2>; 2]> {
    let mut candidates = Vec::new();
    if ends[0].layers & ends[1].layers == 0 || pitch < width || width <= 0 {
        return candidates;
    }
    let middle = ends.each_ref().map(|end| {
        let [a, b] = end.at;
        V2::new(a.x + (b.x - a.x) / 2, a.y + (b.y - a.y) / 2)
    });
    let delta = middle[1] - middle[0];
    let axes = |p: V2| if delta.x.abs() >= delta.y.abs() { p } else { V2::new(p.y, p.x) };
    let [a, b] = middle.map(axes);
    let order = axes(ends[0].at[1] - ends[0].at[0]).y.signum();
    if order == 0 {
        return candidates;
    }
    let mut half = (pitch + 1) / 2;
    let mut limit = i32::MAX;
    for (end, centre) in ends.iter().zip([a, b]) {
        for (side, sign) in [-order, order].into_iter().enumerate() {
            let Some(size) = end.half_pad[side].map(axes) else { return candidates };
            let offset = axes(end.at[side]) - centre;
            let radius = size.x.min(size.y);
            let dx = (offset.x.abs() - (size.x - radius)).max(0);
            if dx >= radius || offset.y * sign < 0 {
                return candidates;
            }
            let chord = (f64::from(radius).powi(2) - f64::from(dx).powi(2)).sqrt() as i32;
            let reach = size.y - radius + chord - (width / 16).max(1);
            half = half.max(offset.y.abs() - reach);
            limit = limit.min(offset.y.abs() + reach);
        }
    }
    if half > limit {
        return candidates;
    }
    let run = b.x - a.x;
    let rise = b.y - a.y;
    let stagger = (f64::from(half) * (std::f64::consts::SQRT_2 - 1.0)).ceil() as i32;
    let slack = run.abs() - rise.abs() - 2 * stagger;
    if run == 0 || (rise != 0 && slack < 0) {
        return candidates;
    }
    for eighth in [4, 2, 6, 1, 7, 3, 5, 0, 8] {
        let slide = (i64::from(slack) * eighth / 8) as i32;
        let lines = [-order, order].map(|sign| {
            let y = a.y + sign * half;
            let z = b.y + sign * half;
            let mut line = vec![axes(V2::new(a.x, y))];
            if rise != 0 {
                let x = a.x + run.signum() * (slide + stagger * (1 - sign * rise.signum()));
                let end = x + run.signum() * rise.abs();
                if x != a.x {
                    line.push(axes(V2::new(x, y)));
                }
                if end != b.x {
                    line.push(axes(V2::new(end, z)));
                }
            }
            line.push(axes(V2::new(b.x, z)));
            line
        });
        if !candidates.contains(&lines) {
            candidates.push(lines);
        }
        if rise == 0 {
            break;
        }
    }
    candidates
}
