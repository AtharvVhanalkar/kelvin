use super::super::{Inspection, lattice::Lattice};
use super::{
    B_CU, BoardTrack, CopperIds, Desk, Draft, F_CU, ItemRef, Joins, Mesh, PadAttrib, PcbLayerId, RouterTool, V2, fine, nearby::reachable, segment,
};
use crate::geom::box2::Box2I;
use crate::pcb::connectivity::ConnectivityData;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const REACH: i32 = 4_000_000;

impl Draft<'_> {
    fn tap(
        &self,
        desk: &Desk<'_>,
        tool: &mut RouterTool,
        joins: &Joins,
        net: i32,
        layer: PcbLayerId,
        start: V2,
        target: usize,
        contacts: &[V2],
    ) -> Option<Vec<BoardTrack>> {
        let width = self.trace_width(desk, tool, net, layer, start, start)?;
        let pitch = fine::PITCH;
        let area = Box2I::by_corners(start, start).inflated_by(REACH);
        let grid = Lattice::over(&area, pitch, start, vec![layer]);
        let steps = reachable(desk, tool, &grid, layer, start, net, width)?;
        let (x, y) = grid.nearest(start);
        let origin = grid.node(0, x, y);
        let fills: Vec<_> = joins.fills(net).filter(|&(group, l, _)| group == target && l != layer).map(|(_, _, fill)| fill).collect();
        let route = |tool: &mut RouterTool, ends: &[u32]| {
            let pts = fine::find(desk, tool, &grid, net, layer, width, &[(origin, 0)], ends)?;
            if pts.len() < 2 || pts[0] != start || pts.first() == pts.last() {
                return None;
            }
            let mut spec = desk.request.spec.borrow_mut();
            if !pts.iter().all(|&p| spec.permits_track(net, layer, p, width)) {
                return None;
            }
            let tracks: Vec<_> = pts.windows(2).map(|p| BoardTrack::Track(segment(net, layer, width, p[0], p[1]))).collect();
            (!tracks.iter().any(|t| desk.request.plan.protect.kept(&self.board, t))).then_some(tracks)
        };
        let ends: Vec<_> = contacts
            .iter()
            .filter(|&&p| area.contains(p))
            .filter_map(|&p| {
                let (x, y) = grid.nearest(p);
                let i = grid.node(0, x, y);
                (i != origin && steps[i as usize] != u32::MAX).then_some(i)
            })
            .collect();
        if !ends.is_empty()
            && let Some(tracks) = route(tool, &ends)
        {
            return Some(tracks);
        }
        if fills.is_empty() || !self.can_drill(desk, net) {
            return None;
        }
        let mut sites: Vec<_> = steps
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(i, d)| {
                if d == 0 || d == u32::MAX {
                    return None;
                }
                let p = grid.at(i as u32);
                ((p.x - start.x) % (pitch * 2) == 0 && (p.y - start.y) % (pitch * 2) == 0 && area.contains(p)).then_some((d, i as u32))
            })
            .collect();
        sites.sort_unstable();
        let mut mask = fine::ViaMask::default();
        let mut bans = BTreeMap::new();
        let mut tries = 0;
        for (_, i) in sites {
            if desk.request.job.cancelled() {
                return None;
            }
            let at = grid.at(i);
            if mask.blocked(desk, tool, &grid, net, at) {
                continue;
            }
            let Some(via) = self.drill(desk, tool, &mut bans, net, at) else { continue };
            if !fills.iter().any(|fill| fill.contains_point(at)) {
                continue;
            }
            tries += 1;
            if tries > 8 {
                break;
            }
            let Some(mut tracks) = route(tool, &[i]) else { continue };

            tracks.push(via);
            return Some(tracks);
        }

        None
    }
}
impl Desk<'_> {
    pub(super) fn taps(&self, mesh: &Mesh<'_>, pass: &Inspection) -> Option<Vec<Vec<BoardTrack>>> {
        let board = &pass.board;
        let mut draft = Draft { mesh, board: board.clone(), laid: vec![], ids: CopperIds::new(board, []) };
        let joins = Joins::new(board);
        let edges = ConnectivityData::build(&mut draft.board).unconnected_edges();
        let wanted: BTreeSet<_> = edges
            .iter()
            .map(|e| e.net)
            .filter(|net| self.can_add(*net) && mesh.nets.iter().any(|n| n.code == *net) && joins.fills(*net).next().is_some())
            .collect();
        let mut tool = self.request.inputs.build(board).ok()?;
        tool.use_command_settings();
        let mut proposed = Vec::new();
        for net in wanted {
            if self.request.job.cancelled() {
                return None;
            }
            let fills: BTreeSet<_> = joins.fills(net).map(|(g, _, _)| g).collect();
            let mut pads = BTreeMap::<usize, Vec<_>>::new();
            for (f, fp) in board.footprints.iter().enumerate() {
                for (i, pad) in fp.pads.iter().enumerate().filter(|(_, p)| p.net == net) {
                    let Some(g) = joins.group_of(ItemRef::Pad { footprint: f as u32, pad: i as u32 }) else { continue };
                    pads.entry(g).or_default().push(pad);
                }
            }
            let Some((&target, _)) = pads.iter().filter(|(g, _)| fills.contains(g)).max_by_key(|(_, p)| p.len()) else { continue };
            for layer in [F_CU, B_CU] {
                if !self.request.plan.allows(net, layer) {
                    continue;
                }
                let mut contacts: Vec<_> = pads[&target].iter().filter(|p| p.is_on_layer(layer)).map(|p| p.pos).collect();
                contacts.extend(board.tracks.iter().enumerate().filter_map(|(i, t)| {
                    let BoardTrack::Via(v) = t else { return None };
                    (v.net == net
                        && [v.layer_pair().0, v.layer_pair().1].contains(&layer)
                        && joins.group_of(ItemRef::Track(i as u32)) == Some(target))
                    .then_some(v.pos)
                }));
                for (&group, pads) in &pads {
                    if target == group || fills.contains(&group) {
                        continue;
                    }
                    for pad in pads.iter().filter(|p| p.attribute == PadAttrib::Smd && p.is_on_layer(layer)) {
                        if self.request.job.cancelled() {
                            return None;
                        }
                        let Some(items) = draft.tap(self, &mut tool, &joins, net, layer, pad.pos, target, &contacts) else { continue };
                        draft.attach(self, items.clone(), &mut tool)?;
                        proposed.push(items);
                        break;
                    }
                }
            }
        }
        Some(proposed)
    }
}
