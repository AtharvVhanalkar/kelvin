use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::track::{BoardTrack, ViaType};

use super::super::CommandError;
use super::super::job::Job;
use super::super::pcb_escape::chip::signal_stack;
use super::super::pcb_escape::frame::Frame;
use super::super::pcb_escape::laid::{push_track, refused};
use super::super::pcb_escape::outline::{Bounds, Outline};
use super::super::pcb_escape::problem::apart;
use super::super::pcb_escape::walls::Walls;
use super::super::pcb_route::RouterInputs;
use super::super::pcb_route_couple::{length_of, share_of};
use super::super::pcb_route_spec::Spec;
use super::super::pcb_route_verify::{PAIRED, violations};
use super::grid::Grid;
use super::pace::{POLLED, Pace};
use super::plan::{clearance_near, couples, sizes_of};

pub(in crate::core) struct Patch {
    pub(in crate::core) remove: BTreeSet<Kiid>,
    pub(in crate::core) add: Vec<BoardTrack>,
}

struct Span {
    ends: [V2; 2],
    layer: PcbLayerId,
    width: i32,
    remove: BTreeSet<Kiid>,
}

fn spans(board: &Board, net: i32, movable: &BTreeSet<Kiid>, layers: &[PcbLayerId]) -> Vec<Span> {
    let mut edges = BTreeMap::<_, Vec<_>>::new();
    let mut vias = BTreeSet::new();
    for item in board.tracks.iter().filter(|t| t.net() == net) {
        match item {
            BoardTrack::Via(v) if v.via_type == ViaType::Through => {
                vias.insert(v.pos);
            }
            BoardTrack::Track(t) if t.mid.is_none() => {
                for (a, b) in [(t.start, t.end), (t.end, t.start)] {
                    edges.entry(a).or_default().push((t, b));
                }
            }
            _ => return Vec::new(),
        }
    }
    let mut spans = Vec::new();
    for &start in &vias {
        let Some(first) = edges.get(&start).filter(|es| es.len() == 2) else { continue };
        for &(t, mut at) in first {
            if first[0].0.layer == first[1].0.layer || !layers.contains(&t.layer) || t.locked || !movable.contains(&t.uuid) {
                continue;
            }
            let mut remove = BTreeSet::from([t.uuid]);
            while let Some(es) = edges.get(&at).filter(|es| es.len() == 2) {
                let Some(&(next, to)) = es.iter().find(|(track, _)| !remove.contains(&track.uuid)) else { break };
                if vias.contains(&at) {
                    if start < at && next.layer != t.layer && apart(start, at) > 1_000_000.0 {
                        spans.push(Span { ends: [start, at], layer: t.layer, width: t.width, remove });
                    }
                    break;
                }
                if next.layer != t.layer || next.width != t.width || next.locked || !movable.contains(&next.uuid) {
                    break;
                }
                remove.insert(next.uuid);
                at = to;
            }
        }
    }
    spans
}

fn route(grid: Grid, ends: [V2; 2], walls: &[(Outline, i32)], guide: &[(V2, V2)], reach: i32, pace: &Pace) -> Option<Vec<V2>> {
    let [a, b] = ends;
    let [Some(start), Some(goal)] = ends.map(|at| grid.nearest(at)) else { return None };
    let mut closed = vec![false; grid.cells()];
    let mut near = vec![false; grid.cells()];
    for &(u, v) in guide {
        grid.near(&Outline::Capsule { a: u, b: v, radius: 0 }, f64::from(reach), |c| near[c] = true);
    }
    for (wall, d) in walls {
        grid.near(wall, f64::from(*d + 2000), |c| closed[c] = true);
    }
    if closed[start] || closed[goal] {
        return None;
    }
    let mut best = vec![u32::MAX; grid.cells()];
    let mut prev = vec![usize::MAX; grid.cells()];
    let mut queue = BinaryHeap::new();
    best[start] = 0;
    queue.push(Reverse((0, 0, start)));
    let (gx, gy) = grid.split(goal);
    let mut steps = 0;
    while let Some(Reverse((_, cost, c))) = queue.pop() {
        steps += 1;
        if steps % POLLED == 0 && pace.is_over() {
            return None;
        }
        if c == goal {
            break;
        }
        if closed[c] || best[c] != cost {
            continue;
        }
        closed[c] = true;
        for dir in 0..8 {
            let Some(n) = grid.ahead(c, dir, 1) else { continue };
            if closed[n] {
                continue;
            }
            let bend = if prev[c] != usize::MAX && prev[c] + n != 2 * c { 32 } else { 0 };
            let next = cost + bend + if dir % 2 == 0 { 10 } else { 14 } * if near[n] { 1 } else { 4 };
            if best[n] <= next {
                continue;
            }
            best[n] = next;
            prev[n] = c;
            let (x, y) = grid.split(n);
            let (dx, dy) = (x.abs_diff(gx), y.abs_diff(gy));
            queue.push(Reverse((next + 10 * dx.max(dy) + 4 * dx.min(dy), next, n)));
        }
    }
    if best[goal] == u32::MAX {
        return None;
    }
    let mut line = vec![b];
    let mut c = goal;
    while c != start {
        let p = prev[c];
        if p == start || prev[p] + c != 2 * p {
            line.push(grid.at(p));
        }
        c = p;
    }
    *line.last_mut()? = a;
    line.reverse();
    Some(line)
}

pub(in crate::core) fn recover(board: &Board, inputs: &RouterInputs, movable: &BTreeSet<Kiid>, job: &Job) -> Result<Vec<Patch>, CommandError> {
    let pace = Pace::new(job, 1);
    let layers: Vec<_> = signal_stack(board).into_iter().filter(|&l| !l.is_external_copper() && !board.zones.iter().any(|z| !z.is_rule_area && z.layers.contains(l))).collect();
    if layers.is_empty() || movable.is_empty() || pace.is_over() {
        return Ok(Vec::new());
    }
    let every = (1..board.nets.len() as i32).collect();
    let mut spec = Spec::read(board, inputs.board_file(), inputs.project_file(), inputs.rules(), &every, Some(job));
    let design = BoardDesignSettings::load(inputs.project_file(), board);
    let mut options = Vec::new();
    for nets in couples(board, &spec) {
        if pace.is_over() {
            break;
        }
        if nets.iter().any(|&n| {
            spec.net(n).is_none_or(|s| !s.length.is_empty() || s.skew.is_some() || s.uncoupled_max.is_some())
                || board.footprints.iter().flat_map(|fp| &fp.pads).filter(|pad| pad.net == n).count() != 2
        }) {
            continue;
        }
        for [net, mate] in [nets, [nets[1], nets[0]]] {
            for span in spans(board, net, movable, &layers) {
                let size = spec.sizes(net, span.layer, span.ends[0]);
                let pitch = i64::from(span.width) + i64::from(size.pair_gap.unwrap_or(size.clearance));
                let Ok(reach) = i32::try_from(pitch * 13 / 10) else { continue };
                let share = share_of(board, &[], nets, reach / 2);
                if share < 0.75 {
                    options.push((share, [net, mate], span, reach));
                }
            }
        }
    }
    options.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut winner = None;
    let mut best = 0.01;
    for (before, [net, mate], span, reach) in options.into_iter().take(24) {
        if pace.is_over() {
            break;
        }
        let layer = span.layer;
        let guide: Vec<_> = board
            .tracks
            .iter()
            .filter_map(|t| match t {
                BoardTrack::Track(t) if t.net == mate && t.layer == layer && t.mid.is_none() => Some((t.start, t.end)),
                _ => None,
            })
            .collect();
        if guide.is_empty() {
            continue;
        }
        let area = Bounds::of(span.ends).expect("a span has two ends").grown(5_000_000);
        let grid = Grid::over(area, 50_000);
        if grid.cells() > 4_000_000 {
            continue;
        }
        let mut bare = board.clone();
        bare.tracks.retain(|t| !span.remove.contains(&t.uuid()));
        let style = sizes_of(&mut spec, &design, &[layer], [net, mate], span.ends, (0, Vec::new()));
        let gap = |near| clearance_near(&mut spec, &[layer], net, near);
        let walls = Walls::new(&bare, &design, Frame::whole_board(), area, &[layer], style.rules).collect(|_, _| false, gap);
        let obstacles: Vec<_> = walls
            .into_iter()
            .filter(|w| w.layers != 0)
            .filter_map(|w| {
                let block = w.block;
                if block.net == net
                    && match &block.outline {
                        Outline::Disc { at, .. } => span.ends.contains(at),
                        Outline::Capsule { a, b, .. } => a == b && span.ends.contains(a),
                        _ => false,
                    }
                {
                    return None;
                }
                Some((block.outline, block.gap + span.width / 2))
            })
            .collect();
        let Some(path) = route(grid, span.ends, &obstacles, &guide, reach, &pace) else { continue };
        if path.windows(2).any(|ab| obstacles.iter().any(|(wall, gap)| wall.distance(ab[0], ab[1]) < f64::from(*gap))) {
            continue;
        }
        let mut add = Vec::new();
        for ab in path.windows(2) {
            push_track(&mut add, ab[0], ab[1], layer, span.width, net);
        }
        let skew = |b| length_of(b, &[], net).abs_diff(length_of(b, &[], mate));
        let mut trial = bare.clone();
        trial.tracks.extend(add.iter().cloned());
        let gain = share_of(&trial, &[], [net, mate], reach / 2) - before;
        if gain <= best || skew(&trial) > skew(board) || pace.is_over() {
            continue;
        }
        let proposed: Vec<_> = add.iter().map(|t| (0, t)).collect();
        if !refused(&bare, inputs, &proposed, job)?.is_empty() {
            continue;
        }
        let affected: BTreeSet<_> = trial.tracks.iter().filter(|item| [net, mate].contains(&item.net())).map(BoardTrack::uuid).collect();
        let codes = [PAIRED[0], PAIRED[1], DrcCode::DanglingTrack, DrcCode::DanglingVia, DrcCode::UnconnectedItems];
        let faults = violations(inputs.board_file(), inputs.project_file(), inputs.rules(), trial, Some(&codes), &[], job);
        if pace.is_over() || faults.iter().any(|fault| fault.items.iter().any(|id| affected.contains(id))) {
            continue;
        }
        best = gain;
        winner = Some(Patch { remove: span.remove, add });
    }
    Ok(winner.into_iter().collect())
}
