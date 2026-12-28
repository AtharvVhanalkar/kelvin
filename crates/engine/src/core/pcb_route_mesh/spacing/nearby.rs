use std::collections::{BTreeMap, VecDeque};

use super::super::{Checkpoints, Inspection, lattice::{DX, DY, Lattice}, walls::OPEN};
use super::{B_CU, BoardTrack, CopperIds, Desk, Draft, F_CU, ItemRef, Joins, Mesh, PcbLayerId, RouterTool, STEP, V2, fine, net_handle, segment};
use crate::geom::box2::Box2I;
use crate::pcb::connectivity::{ConnectivityData, UnconnectedEdge};

const RADIUS: i32 = 3_000_000;
const MAX_GAP: i32 = 5_500_000;
const ATTEMPTS: usize = 14;

fn reachable(desk: &Desk<'_>, tool: &mut RouterTool, grid: &Lattice, layer: PcbLayerId, start: V2, net: i32, width: i32) -> Option<Vec<u32>> {
    let cells = fine::clearance(desk, tool, grid, net, layer, width)?;
    let (x, y) = grid.nearest(start);
    let root = grid.node(0, x, y);
    if cells[root as usize] != OPEN {
        return None;
    }
    let mut steps = vec![u32::MAX; grid.flat];
    steps[root as usize] = 0;
    let mut queue = VecDeque::from([root]);
    while let Some(node) = queue.pop_front() {
        let (_, x, y) = grid.split(node);
        for (dx, dy) in DX.into_iter().zip(DY) {
            let (x, y) = (x + dx, y + dy);
            if !grid.holds(x, y) {
                continue;
            }
            let next = grid.node(0, x, y);
            if steps[next as usize] == u32::MAX && cells[next as usize] == OPEN {
                steps[next as usize] = steps[node as usize] + 1;
                queue.push_back(next);
            }
        }
    }
    Some(steps)
}

impl Draft<'_> {
    fn short_link(&self, desk: &Desk<'_>, tool: &mut RouterTool, edge: &UnconnectedEdge) -> Option<Vec<BoardTrack>> {
        let plan = desk.request.plan;
        let net = edge.net;
        let handle = net_handle(net);
        let (a, b) = (edge.source_pos, edge.target_pos);
        let from = self.board.item_layer_set(edge.source);
        let to = self.board.item_layer_set(edge.target);
        let minimum = tool.board_min_track_width().max(plan.net_intent(net).and_then(|i| i.min_width_nm).unwrap_or_default());
        let mut layers = Vec::new();
        for face in [F_CU, B_CU] {
            if !plan.allows(net, face) {
                continue;
            }
            let [class, _] = self.widths(net, face)?;
            let width = minimum.max((class + 1) / 2)
                .max(tool.width_rule_min(a, handle, face).unwrap_or_default())
                .max(tool.width_rule_min(b, handle, face).unwrap_or_default());
            if width <= 0 {
                continue;
            }
            if from.contains(face) && to.contains(face) && a != b {
                for (start, end) in [(a, b), (b, a)] {
                    let track = segment(net, face, width, start, end);
                    if let Some(links) = self.links(desk, tool, &track, 800_000) {
                        return Some(links);
                    }
                }
            }
            layers.push((face, width));
        }
        if !self.can_drill(desk, net) || layers.len() != 2 {
            return None;
        }
        let (first, last) = if from.contains(F_CU) && to.contains(B_CU) {
            (layers[0], layers[1])
        } else if from.contains(B_CU) && to.contains(F_CU) {
            (layers[1], layers[0])
        } else {
            return None;
        };
        let mid = a + (b - a) / 2.0;
        let phase = if matches!(edge.source, ItemRef::Pad { .. }) { b } else { a };
        let area = Box2I::by_corners(mid, mid).inflated_by(RADIUS);
        let grid = Lattice::over(&area, STEP, phase, vec![first.0]);
        let left = reachable(desk, tool, &grid, first.0, a, net, first.1)?;
        let right = reachable(desk, tool, &grid, last.0, b, net, last.1)?;
        let mut choices = Vec::new();
        for (node, (u, v)) in left.into_iter().zip(right).enumerate() {
            if u == u32::MAX || v == u32::MAX || u == 0 || v == 0 {
                continue;
            }
            let at = grid.at(node as u32);
            choices.push((u + v, (mid - at).squared_euclidean_norm(), at));
        }
        choices.sort_unstable();
        let mut bans = BTreeMap::new();
        let mut tried = Vec::<V2>::new();
        for (_, _, at) in choices {
            if desk.request.job.cancelled() || tried.len() == 4 {
                break;
            }
            if tried.iter().any(|&p| (p - at).euclidean_norm() < 150_000) {
                continue;
            }
            let Some(via) = self.drill(desk, tool, &mut bans, net, at) else { continue };
            tried.push(at);
            let start = segment(net, first.0, first.1, at, a);
            let end = segment(net, last.0, last.1, at, b);
            if let Some(left) = self.links(desk, tool, &start, 900_000)
                && let Some(right) = self.links(desk, tool, &end, 900_000)
            {
                let mut links = vec![via];
                links.extend(left);
                links.extend(right);
                return Some(links);
            }
        }
        None
    }
}

impl Desk<'_> {
    fn proposals(&self, mesh: &Mesh<'_>, pass: &Inspection) -> Option<Vec<Vec<BoardTrack>>> {
        let board = &pass.board;
        let mut draft = Draft { mesh, board: board.clone(), laid: Vec::new(), ids: CopperIds::new(board, []) };
        let mut edges = ConnectivityData::build(&mut draft.board).unconnected_edges();
        edges.sort_by_key(|e| ((e.source_pos - e.target_pos).euclidean_norm(), e.net, e.source_pos, e.target_pos));
        let mut tool = self.request.inputs.build(board).ok()?;
        tool.use_command_settings();
        let mut proposals = Vec::new();
        for edge in edges {
            if self.request.job.cancelled() {
                return None;
            }
            if (edge.source_pos - edge.target_pos).euclidean_norm() > MAX_GAP {
                break;
            }
            if !matches!(edge.source, ItemRef::Track(_) | ItemRef::Pad { .. })
                || !matches!(edge.target, ItemRef::Track(_) | ItemRef::Pad { .. })
                || !mesh.nets.iter().any(|item| item.code == edge.net)
                || !self.can_add(edge.net)
            {
                continue;
            }
            let Some(items) = draft.short_link(self, &mut tool, &edge) else { continue };
            draft.attach(self, items.clone(), &mut tool)?;
            proposals.push(items);
        }
        Some(proposals)
    }

    pub(in super::super) fn close_short_gaps(&self, mesh: &Mesh<'_>, pass: &mut Inspection, checkpoints: &mut Checkpoints) {
        let Some(proposals) = self.proposals(mesh, pass).filter(|items| !items.is_empty()) else { return };
        let mut joins = Joins::new(&pass.board);
        let mut queue = VecDeque::from([&proposals[..]]);
        for _ in 0..ATTEMPTS {
            let Some(batch) = queue.pop_front() else { break };
            if mesh.job.cancelled() {
                return;
            }
            let base = self.judge.with_copper(&pass.laid);
            let mut trial = Draft { mesh, laid: Vec::new(), ids: CopperIds::new(&base, []), board: base };
            for item in batch.iter().flatten() {
                if trial.add(item.clone()).is_none() {
                    return;
                }
            }
            let mut laid = pass.laid.clone();
            laid.append(&mut trial.laid);
            trial.laid = laid;
            if let Some((checked, after, board)) = trial.verify(self, &pass.checked, &joins) {
                if !self.offer(checked.clone(), checkpoints) {
                    return;
                }
                joins = after;
                *pass = Inspection { checked, laid: trial.laid, board };
            } else if batch.len() > 1 {
                let (left, right) = batch.split_at(batch.len() / 2);
                queue.extend([left, right]);
            }
        }
    }
}
