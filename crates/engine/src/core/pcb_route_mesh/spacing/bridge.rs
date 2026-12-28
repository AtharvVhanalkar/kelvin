use std::collections::BTreeMap;

use super::super::Inspection;
use super::{B_CU, Board, BoardTrack, CopperIds, Desk, Draft, F_CU, ItemRef, Joins, Kiid, Laid, Mesh, PcbLayerId, RouterTool, STEP, Seg, V2, ViaBan, fine, lay, net_handle, segment};
use crate::geom::box2::Box2I;
use crate::pcb::track::via_layer_set;

const REACH: i32 = 6_500_000;
const NEAREST: usize = 10;
const SITES: usize = 4;

fn sites(edge: &[V2], end: V2) -> Vec<V2> {
    let area = Box2I::by_corners(end, end).inflated_by(REACH);
    let first = |x: i32, phase: i32| x + (phase - x).rem_euclid(STEP);
    let mut lines = BTreeMap::<i32, Vec<i32>>::new();
    for (&p, &q) in edge.iter().zip(edge.iter().cycle().skip(1)) {
        let (a, b) = if p.x < q.x { (p, q) } else { (q, p) };
        if a.x == b.x || a.x > area.right() || b.x < area.left() {
            continue;
        }
        let mut x = first(a.x.max(area.left()), end.x);
        while x < b.x && x <= area.right() {
            let delta = i64::from(b.y) - i64::from(a.y);
            let y = i64::from(a.y) + delta * (i64::from(x) - i64::from(a.x)) / (i64::from(b.x) - i64::from(a.x));
            lines.entry(x).or_default().push(y as i32);
            x += STEP;
        }
    }
    let mut candidates = Vec::new();
    for (x, mut cuts) in lines {
        cuts.sort_unstable();
        for pair in cuts.chunks_exact(2) {
            let mut y = first((pair[0] + STEP).max(area.top()), end.y);
            while y <= pair[1] - STEP && y <= area.bottom() {
                candidates.push(V2::new(x, y));
                y += STEP;
            }
        }
    }
    candidates.sort_unstable_by_key(|&at| ((end - at).squared_euclidean_norm(), at));
    candidates
}

impl Draft<'_> {
    fn bridge(&self, desk: &Desk<'_>, net: i32, edge: &[V2], layer: PcbLayerId, tool: &mut RouterTool, target: Option<(&Joins, usize)>) -> Option<Vec<BoardTrack>> {
        let plan = desk.request.plan;
        let job = desk.request.job;
        if !plan.vias || !plan.allows(net, layer) || plan.windows.contains_key(&net)
            || plan.net_intent(net).is_some_and(|intent| intent.skip || intent.protect || intent.pair_mate.is_some())
            || plan.connections.iter().zip(&plan.layers_for).any(|(c, layers)| c.net == net && !layers.vias)
            || desk.request.spec.borrow().net(net).is_none_or(|n| n.partner.is_some() || n.counted || !n.length.is_empty() || n.skew.is_some())
        {
            return None;
        }
        self.widths(net, layer)?;
        let mut bounds = Box2I::default();
        bounds.compute(edge);
        let mut targets: Vec<_> = self.board.tracks.iter().enumerate().filter_map(|(index, item)| {
            let BoardTrack::Via(via) = item else { return None };
            (via.net == net && bounds.distance(via.pos) < 8_000_000
                && target.is_none_or(|(joins, group)| joins.group_of(ItemRef::Track(index as u32)) == Some(group))
                && via_layer_set(&self.board, via).contains(layer)).then_some(via.pos)
        }).collect();
        targets.sort_by_cached_key(|&at| {
            let distance = edge.iter().zip(edge.iter().cycle().skip(1)).map(|(&p, &q)| Seg::new(p, q).squared_distance(at)).min();
            (distance, at)
        });
        let mut layers = self.mesh.lattice.layers.clone();
        layers.retain(|&face| face != layer && plan.allows(net, face));
        layers.sort_by_key(|&face| (self.board.zones.iter().any(|z| z.layers.contains(face) && !z.is_rule_area), face == F_CU || face == B_CU));
        let handle = net_handle(net);
        let gap = tool.hole_to_hole_min();
        let mut bans = BTreeMap::new();
        let mut spec = desk.request.spec.borrow_mut();
        for end in targets.into_iter().take(NEAREST) {
            let mut tried = Vec::<V2>::new();
            for at in sites(edge, end) {
                if job.cancelled() {
                    return None;
                }
                let size = spec.sizes(net, F_CU, at);
                let (diameter, drill) = (size.via_diameter, size.via_drill);
                if drill <= 0 || diameter <= drill || tried.iter().any(|&p| (p - at).euclidean_norm() < 200_000)
                    || !bans.entry((diameter, drill)).or_insert_with(|| ViaBan::of(&self.board, &[], diameter, drill, gap)).clear(at)
                    || !tool.via_free(at, handle, diameter, drill) || !spec.fits_via(net, at, diameter, drill) || !spec.permits_via(net, at, diameter, drill)
                {
                    continue;
                }
                tried.push(at);
                for &face in &layers {
                    let width = self.widths(net, face)?[0];
                    if width <= 0 || !spec.permits_track(net, face, at, width) || !spec.permits_track(net, face, end, width) {
                        continue;
                    }
                    let track = segment(net, face, width, at, end);
                    let Some(path) = fine::line(desk, tool, &track, 300_000) else { continue };
                    if !path.iter().all(|&p| spec.permits_track(net, face, p, width)) {
                        continue;
                    }
                    let mut add = vec![lay::through(at, net, (diameter, drill))];
                    add.extend(path.windows(2).map(|p| BoardTrack::Track(segment(net, face, width, p[0], p[1]))));
                    if !add.iter().any(|item| plan.protect.kept(&self.board, item)) {
                        return Some(add);
                    }
                }
                if tried.len() == SITES {
                    break;
                }
            }
        }
        None
    }

    fn attach(&mut self, desk: &Desk<'_>, items: Vec<BoardTrack>, tool: &mut RouterTool) -> Option<()> {
        for item in items {
            self.add(item)?;
        }
        *tool = desk.request.inputs.build(&self.board).ok()?;
        tool.use_command_settings();
        Some(())
    }

    fn reconnect_groups(&mut self, desk: &Desk<'_>, board: &Board, tool: &mut RouterTool) -> Option<()> {
        let before = desk.judge.guard.as_ref()?.joins();
        let joins = Joins::new(board);
        for pads in before.pads().filter(|pads| pads.len() > 1) {
            let ItemRef::Pad { footprint, pad } = pads[0] else { continue };
            let net = board.footprints[footprint as usize].pads[pad as usize].net;
            if !desk.request.plan.plane_nets.contains(&net) {
                continue;
            }
            let mut groups = BTreeMap::new();
            for &pad in &pads {
                *groups.entry(joins.group_of(pad)?).or_insert(0usize) += 1;
            }
            if groups.len() < 2 {
                continue;
            }
            let (&main, _) = groups.iter().max_by_key(|&(_, count)| count)?;
            for &own in groups.keys().filter(|&&group| group != main) {
                let add = [(own, main), (main, own)].into_iter().find_map(|(a, b)| {
                    joins.fills(net).filter(|&(group, _, _)| group == a).find_map(|(_, layer, fill)| {
                        self.bridge(desk, net, fill.outline().cpoints(), layer, tool, Some((&joins, b)))
                    })
                })?;
                self.attach(desk, add, tool)?;
            }
        }
        Some(())
    }
}

impl Desk<'_> {
    pub(in super::super) fn reconnect(&self, mesh: &Mesh<'_>, laid: &[Laid], board: &Board, islands: &[(Kiid, PcbLayerId, V2)]) -> Option<Inspection> {
        if self.request.job.cancelled() {
            return None;
        }
        let mut draft = Draft { mesh, board: board.clone(), laid: Vec::new(), ids: CopperIds::new(board, []) };
        let mut tool = self.request.inputs.build(board).ok()?;
        tool.use_command_settings();
        draft.reconnect_groups(self, board, &mut tool)?;
        for &(id, layer, at) in islands {
            let zone = board.zones.iter().find(|z| z.uuid == id)?;
            let fill = zone.fills.get(&layer)?;
            let edge = fill.outlines.iter().find(|edge| edge.points.first() == Some(&at))?;
            let add = draft.bridge(self, zone.net, &edge.points, layer, &mut tool, None)?;
            draft.attach(self, add, &mut tool)?;
        }
        if draft.laid.is_empty() || self.request.job.cancelled() {
            return None;
        }
        let mut placed = laid.to_vec();
        placed.extend(draft.laid);
        if self.judge.placed(mesh, &placed).faults() != 0 {
            return None;
        }
        let board = self.judge.pour(&placed)?;
        if self.judge.poured(mesh, &placed, &board).faults() != 0 {
            return None;
        }
        let checked = self.judge.checked(&placed, self.couples, self.request.fixed, &board, mesh).ok()?;
        Some(Inspection { checked, laid: placed, board })
    }
}
