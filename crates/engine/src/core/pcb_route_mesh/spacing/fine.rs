use rustc_hash::FxHashMap;

use super::super::lattice::Lattice;
use super::super::search::{Bounds, Errand, STEP, Scratch, Terrain};
use super::super::walls::{OPEN, SHUT, Walls};
use super::{Desk, RouterTool, Track, V2, net_handle};
use crate::core::pcb_route_field::{CAP, TILE, stamp};
use crate::geom::box2::Box2I;
use crate::router::router_tool::FieldProbe;

const PITCH: i32 = 12_500;
pub(super) const MARGIN: i32 = 600_000;

pub(super) fn clearance(desk: &Desk<'_>, tool: &mut RouterTool, grid: &Lattice, net: i32, layer: super::PcbLayerId, width: i32) -> Option<Vec<u16>> {
    let handle = net_handle(net);
    let mut clear = vec![OPEN; grid.flat];
    let probe = FieldProbe::Track { layer, width };
    let half = TILE * grid.pitch / 2;
    let mut cells = [CAP; (TILE * TILE) as usize];
    for (tile, out) in clear.chunks_exact_mut(cells.len()).enumerate() {
        if desk.request.job.cancelled() {
            return None;
        }
        let corner = grid.at((tile * cells.len()) as u32);
        let centre = corner + V2::new(half, half);
        cells.fill(CAP);
        tool.visit_obstacles(handle, None, None, probe, centre, 2 * half + width / 2 + CAP, &mut |shape, reach, _| {
            stamp(&mut cells, corner, grid.pitch, &shape, reach);
        });
        for (cell, &slack) in out.iter_mut().zip(&cells) {
            if slack < 0 {
                *cell = SHUT;
            }
        }
    }
    Some(clear)
}

pub(super) fn line(desk: &Desk<'_>, tool: &mut RouterTool, track: &Track, margin: i32) -> Option<Vec<V2>> {
    let Track { net, layer, start, end, width, .. } = *track;
    let handle = net_handle(net);
    let delta = end - start;
    if delta.x == 0 || delta.y == 0 || delta.x.abs() == delta.y.abs() {
        if tool.segment_free(start, end, layer, handle, width) {
            return Some(vec![start, end]);
        }
    }
    let area = Box2I::by_corners(start, end).inflated_by(margin);
    if area.size_max() > 8_000_000 {
        return None;
    }
    let phase = V2::new(start.x.rem_euclid(PITCH), start.y.rem_euclid(PITCH));
    let grid = Lattice::over(&area, PITCH, phase, vec![layer]);
    let node = |at| {
        let (x, y) = grid.nearest(at);
        grid.node(0, x, y)
    };
    let (a, b) = (node(start), node(end));
    let snapped = grid.at(b);
    if snapped != end
        && !desk
            .base
            .footprints
            .iter()
            .flat_map(|part| &part.pads)
            .any(|pad| pad.net == net && pad.pos == end && pad.hit_test_on_layer(snapped, 0, layer, super::PAD_ERROR))
    {
        return None;
    }
    let clear = clearance(desk, tool, &grid, net, layer, width)?;
    let walls = Walls { track: clear, neck: None, via: vec![SHUT; grid.flat], small: None };
    if walls.track[a as usize] != OPEN || walls.track[b as usize] != OPEN {
        return None;
    }
    let empty = vec![0; grid.flat * 2];
    let terrain = Terrain {
        lattice: &grid,
        walls: &walls,
        crowd: [&empty; 2],
        history: &vec![0; grid.flat * 2],
        layer_cost: &[STEP],
        allowed: 1,
        net: u16::try_from(net).ok()?,
        present: 0,
        job: desk.request.job,
        via_cost: STEP,
        lone: 0,
        soft: 300,
        beside_mate: None,
    };
    let window = Bounds { low: (0, 0), high: (grid.nx as i32 - 1, grid.ny as i32 - 1) };
    let errand = Errand { sources: &[(a, 0)], goals: &[b], doors: &FxHashMap::default(), pool: &[], window, lands: &|_| false, via_clear: &|_, _| false };
    let nodes = Scratch::new(&grid).find(&terrain, &errand)?;
    let mut points = vec![start];
    let mut last = None;
    for pair in nodes.windows(2) {
        let at = grid.at(pair[0]);
        let step = grid.at(pair[1]) - at;
        if last.is_some_and(|before| before != step) {
            points.push(at);
        }
        last = Some(step);
    }
    points.push(snapped);
    points.windows(2).all(|pair| tool.segment_free(pair[0], pair[1], layer, handle, width)).then_some(points)
}
