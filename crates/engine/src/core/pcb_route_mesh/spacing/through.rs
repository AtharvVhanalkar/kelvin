use std::collections::BTreeMap;

use super::super::lattice::Lattice;
use super::{B_CU, BoardTrack, Desk, Draft, F_CU, PcbLayerId, RouterTool, STEP, V2, fine, nearby::reachable, segment};
use crate::geom::box2::Box2I;
use crate::pcb::connectivity::UnconnectedEdge;
use crate::router::pns_kicad_iface::net_handle;

const VIA_REACH: i32 = 2_700_000;
const MAX_EXIT: usize = 12;
const MARGIN: i32 = 6_000_000;

struct Exit {
    at: V2,
    copper: Vec<BoardTrack>,
}

impl Draft<'_> {
    pub(super) fn trace_width(&self, desk: &Desk<'_>, tool: &mut RouterTool, net: i32, layer: PcbLayerId, a: V2, b: V2) -> Option<i32> {
        let plan = desk.request.plan;
        if !plan.allows(net, layer) {
            return None;
        }
        let [class, _] = self.widths(net, layer)?;
        let handle = net_handle(net);
        let width = tool
            .board_min_track_width()
            .max((class + 1) / 2)
            .max(plan.net_intent(net).and_then(|i| i.width_nm.or(i.min_width_nm)).unwrap_or_default())
            .max(tool.width_rule_min(a, handle, layer).unwrap_or_default())
            .max(tool.width_rule_min(b, handle, layer).unwrap_or_default());
        (width > 0).then_some(width)
    }

    fn via_exits(&self, desk: &Desk<'_>, tool: &mut RouterTool, net: i32, layer: PcbLayerId, a: V2, b: V2, pitch: i32) -> Option<Vec<Exit>> {
        let width = self.trace_width(desk, tool, net, layer, a, a)?;
        let area = Box2I::by_corners(a, a).inflated_by(VIA_REACH);
        let grid = Lattice::over(&area, STEP, V2::new(0, 0), vec![layer]);
        let steps = reachable(desk, tool, &grid, layer, a, net, width)?;
        let mut choices = Vec::new();
        for (node, count) in steps.into_iter().enumerate() {
            if count == u32::MAX || count == 0 {
                continue;
            }
            let p = grid.at(node as u32);
            if p.x % pitch == 0 && p.y % pitch == 0 && (p - a).euclidean_norm() <= VIA_REACH {
                choices.push((count * STEP as u32 + ((p - b).euclidean_norm() as u32 / 2), p));
            }
        }
        choices.sort_unstable();
        let mut out: Vec<Exit> = Vec::new();
        let mut mask = fine::ViaMask::default();
        let mut bans = BTreeMap::new();
        let mut attempts = 0;
        for (_, at) in choices {
            if desk.request.job.cancelled() {
                return None;
            }
            if out.iter().any(|e| (e.at - at).euclidean_norm() < 250_000) {
                continue;
            }
            if mask.blocked(desk, tool, &grid, net, at) {
                continue;
            }
            let Some(via) = self.drill(desk, tool, &mut bans, net, at) else { continue };
            attempts += 1;
            if attempts > 32 {
                break;
            }
            let Some(mut copper) = self.links(desk, tool, &segment(net, layer, width, at, a), 800_000) else { continue };
            copper.push(via);
            out.push(Exit { at, copper });
            if out.len() == MAX_EXIT {
                break;
            }
        }
        (!out.is_empty()).then_some(out)
    }

    pub(super) fn inner_link(&self, desk: &Desk<'_>, tool: &mut RouterTool, edge: &UnconnectedEdge) -> Option<Vec<BoardTrack>> {
        let net = edge.net;
        if !self.can_drill(desk, net) || desk.request.plan.plane_nets.contains(&net) {
            return None;
        }
        let (a, b) = (edge.source_pos, edge.target_pos);
        let face = |item| [F_CU, B_CU].into_iter().find(|&layer| self.board.item_layer_set(item).contains(layer));
        let (from, to) = (face(edge.source)?, face(edge.target)?);
        self.span(desk, tool, net, (a, Some(from)), (b, to))
    }

    pub(super) fn span(
        &self,
        desk: &Desk<'_>,
        tool: &mut RouterTool,
        net: i32,
        (a, from): (V2, Option<PcbLayerId>),
        (b, to): (V2, PcbLayerId),
    ) -> Option<Vec<BoardTrack>> {
        let fixed = from.is_none();
        let area = Box2I::by_corners(a, b).inflated_by(if fixed { 25_000_000 } else { MARGIN });
        let pitch = if !fixed && area.size_max() > 70_000_000 { 100_000 } else { 50_000 };
        let left = match from {
            Some(layer) => self.via_exits(desk, tool, net, layer, a, b, pitch)?,
            None => vec![Exit { at: a, copper: Vec::new() }],
        };
        let right = self.via_exits(desk, tool, net, to, b, a, if fixed { STEP } else { pitch })?;
        let limit = if fixed { 4_700_000 } else { 3_000_000 };
        let length = i64::from((a - b).euclidean_norm()) * if fixed { 3 } else { 2 };

        for &layer in &self.mesh.lattice.layers {
            if desk.request.job.cancelled() {
                return None;
            }
            if layer == F_CU || layer == B_CU || desk.request.plan.planes().contains(&layer) {
                continue;
            }
            let Some(width) = self.trace_width(desk, tool, net, layer, a, b) else { continue };
            let grid = Lattice::over(&area, pitch, V2::new(0, 0), vec![layer]);
            if grid.flat > limit {
                continue;
            }
            let node = |e: &Exit| {
                let (x, y) = grid.nearest(e.at);
                grid.node(0, x, y)
            };
            let sources: Vec<_> = left.iter().map(|e| (node(e), 0)).collect();
            let goals: Vec<_> = right.iter().map(node).collect();
            let Some(path) = fine::find(desk, tool, &grid, net, layer, width, &sources, &goals) else { continue };
            if path.len() < 2
                || path.windows(2).map(|p| i64::from((p[0] - p[1]).euclidean_norm())).sum::<i64>() > length
            {
                continue;
            }
            let mut spec = desk.request.spec.borrow_mut();
            if !path.iter().all(|&at| spec.permits_track(net, layer, at, width)) {
                continue;
            }
            let source = left.iter().find(|e| grid.at(node(e)) == path[0])?;
            let dest = right.iter().find(|e| grid.at(node(e)) == path[path.len() - 1])?;
            if (source.at - dest.at).euclidean_norm() < 1_000_000 {
                continue;
            }
            let mut copper = source.copper.clone();
            copper.extend(dest.copper.iter().cloned());
            copper.extend(path.windows(2).map(|p| BoardTrack::Track(segment(net, layer, width, p[0], p[1]))));
            if !copper.iter().any(|item| desk.request.plan.protect.kept(&self.board, item)) {
                return Some(copper);
            }
        }
        None
    }
}
