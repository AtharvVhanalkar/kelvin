mod grid;

use std::collections::{BTreeMap, BTreeSet};

use crate::geom::{V2, seg::Seg};
use crate::kiid::Kiid;
use crate::libeval::drc_rule::{ConstraintOption, DrcConstraintType, Severity};
use crate::pcb::board_connected_item::ItemRef;
use crate::pcb::drc::{code::DrcCode, engine::ERROR_LIMIT, job::DrcBoard};
use crate::pcb::expr::item::ItemId;
use crate::pcb::layer::{B_CU, B_MASK, F_CU, F_MASK, PcbLayerId};
use crate::pcb::length_delay::tuning_profiles::{ProfileType, read_tuning_profiles};
use crate::pcb::track::{BoardTrack, Track};
use crate::router::pns_kicad_iface::BoardChange;

use super::super::pcb_route_check::Joins;
use super::super::pcb_route_limits::{CopperIds, written};
use super::super::pcb_route_spec::Beside;
use super::super::pcb_route_verify::violations;
use super::{Board, Checkpoints, Desk, Entry, Mesh, Request, Spec, board_with, couples, lay};

struct Link {
    index: usize,
    net: i32,
    ends: [V2; 2],
    layer: PcbLayerId,
    width: i32,
    rate: i32,
    min: i32,
    max: i32,
}

fn failures(request: &Request<'_>, board: &Board) -> Vec<Vec<Kiid>> {
    let inputs = request.inputs;
    violations(inputs.board_file(), inputs.project_file(), inputs.rules(), board.clone(), Some(&[DrcCode::LengthOutOfRange]), &[], request.job)
        .into_iter()
        .map(|v| v.items)
        .collect()
}

fn links(request: &Request<'_>, board: &Board) -> Vec<Link> {
    let Some(project) = request.inputs.project_file() else { return Vec::new() };
    let profiles = read_tuning_profiles(project);
    if profiles.is_empty() {
        return Vec::new();
    }
    let spec = request.spec.borrow();
    let mut count = BTreeMap::new();
    for pad in board.footprints.iter().flat_map(|fp| &fp.pads) {
        *count.entry(pad.net).or_insert(0) += 1;
    }
    for item in &board.tracks {
        count.remove(&item.net());
    }
    let candidates: Vec<_> = request
        .plan
        .connections
        .iter()
        .enumerate()
        .filter_map(|(index, c)| {
            let net = spec.net(c.net)?;
            if net.counted || net.partner.is_some() || !net.length.is_empty() || count.get(&c.net) != Some(&2) {
                return None;
            }
            let pad = |item| match item {
                ItemRef::Pad { footprint, pad } => Some((ItemId::Pad { footprint, pad }, &board.footprints[footprint as usize].pads[pad as usize])),
                _ => None,
            };
            let (a, from) = pad(c.source)?;
            let (b, to) = pad(c.target)?;
            let layers = &request.plan.layers_for[index];
            let &[layer] = layers.source.as_slice() else { return None };
            if !layers.target.contains(&layer) || !layers.middle.contains(&layer) || !request.plan.allows(c.net, layer) || from.pos == to.pos {
                return None;
            }
            Some((index, a, b, from, to, layer))
        })
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let found = failures(request, board);
    let visible: BTreeSet<_> = found.iter().take(ERROR_LIMIT as usize).flatten().copied().collect();
    let drc = DrcBoard::new(request.inputs.board_file(), board.clone(), Some(project.clone()));
    let expr = drc.expr_board();
    let engine = match request.inputs.rules() {
        Some(rules) => drc.engine_with_rules(&expr, rules.text.as_deref(), &rules.name),
        None => drc.engine(&expr),
    };
    expr.rebuild_from_to_cache();
    let mut result = Vec::new();
    for (index, a, b, from, to, layer) in candidates {
        if found.len() > ERROR_LIMIT as usize && visible.contains(&from.uuid) {
            continue;
        }
        let eval = |item| engine.eval_rules(&expr, DrcConstraintType::Length, Some(item), None, item.layer(&drc.board));
        let limit = eval(a);
        if limit.is_null()
            || limit.severity(&engine) == Severity::Ignore
            || limit.options >> ConstraintOption::TimeDomain as u8 & 1 == 0
            || !limit.value.has_min()
            || !limit.value.has_max()
            || limit.parent_rule != eval(b).parent_rule
        {
            continue;
        }
        let class = expr.effective_net_class(a);
        let Some(profile) = profiles.iter().find(|p| p.type_ == ProfileType::Single && p.profile_name == class.tuning_profile) else { continue };
        let Some(entry) = profile.track_propagation_entries_map.get(&layer) else { continue };
        let rate = entry.get_delay(false);
        let Some(max) = limit.value.max().checked_sub(from.pad_to_die_delay).and_then(|v| v.checked_sub(to.pad_to_die_delay)) else { continue };
        let min = limit.value.min().saturating_sub(from.pad_to_die_delay).saturating_sub(to.pad_to_die_delay);
        let mut ends = [from.pos, to.pos];
        ends.sort_by_key(|p| (p.y, p.x));
        if entry.width > 0
            && request.plan.net_intent(from.net).and_then(|i| i.min_width_nm).is_none_or(|width| entry.width >= width)
            && rate > 0
            && min > 0
            && i64::from((ends[1] - ends[0]).euclidean_norm()) * i64::from(rate) <= i64::from(max) * 1_000_000
        {
            result.push(Link { index, net: from.net, ends, layer, width: entry.width, rate, min, max });
        }
    }
    result.sort_by_key(|link| (link.ends[0].y, link.ends[0].x, link.net));
    result
}

impl Link {
    fn obstacles(&self, board: &Board, spec: &mut Spec) -> Vec<(Seg, i32)> {
        let mut blocked = Vec::new();
        let layer = self.layer;
        let mut tied = BTreeSet::new();
        let mut add = |net, kind, line: Seg, radius| {
            let clearance = spec.clearance_to(self.net, layer, line.a, (net, kind));
            blocked.push((line, radius + self.width / 2 + clearance));
        };
        for (i, fp) in board.footprints.iter().enumerate() {
            for (j, pad) in fp.pads.iter().enumerate() {
                if !pad.is_on_layer(layer) || pad.net == self.net {
                    continue;
                }
                let mask = layer == F_CU && pad.is_on_layer(F_MASK) || layer == B_CU && pad.is_on_layer(B_MASK);
                if !mask && fp.is_net_tie() && self.ends.contains(&pad.pos) && fp.pads.iter().any(|p| p.net == self.net && p.pos == pad.pos) {
                    tied.insert((pad.net, pad.pos));
                    continue;
                }
                let size = pad.size(layer);
                add(pad.net, Beside::Pad { footprint: i as u32, pad: j as u32 }, Seg::new(pad.pos, pad.pos), size.x.max(size.y) / 2);
            }
        }
        for item in &board.tracks {
            match item {
                BoardTrack::Via(v) if v.layer_set(board.copper_layer_count, false, false).contains(layer) => {
                    add(v.net, Beside::Via, Seg::new(v.pos, v.pos), v.width(layer) / 2);
                }
                BoardTrack::Track(t) if t.layer == layer && !tied.contains(&(t.net, t.start)) && !tied.contains(&(t.net, t.end)) => {
                    add(t.net, Beside::Track, Seg::new(t.start, t.end), t.width / 2)
                }
                _ => {}
            }
        }
        blocked
    }
}

pub(super) fn extend(desk: &Desk<'_>, mesh: &Mesh<'_>, checkpoints: &mut Checkpoints) {
    let request = desk.request;
    let Some(snapshot) = mesh.job.latest() else { return };
    if mesh.job.cancelled()
        || request.inputs.project_file().is_none_or(|p| read_tuning_profiles(p).iter().all(|profile| !profile.enable_time_domain_tuning))
    {
        return;
    }
    let mut laid = lay::lay(mesh, desk.base);
    let pairs = couples::entries(desk.couples, &request.plan.connections);
    let prefix = laid.iter().flat_map(|l| &l.changes).chain(pairs.iter().flat_map(|e| &e.changes));
    let start = prefix.clone().count();
    let Some(end) = snapshot.changes.len().checked_sub(request.fixed.iter().map(|e| e.changes.len()).sum()) else { return };
    if start > end || !prefix.eq(&snapshot.changes[..start]) || !request.fixed.iter().flat_map(|e| &e.changes).eq(&snapshot.changes[end..]) {
        return;
    }
    let extra = &snapshot.changes[start..end];
    let mut fixed = Vec::new();
    let mut owners = couples::owners(desk.couples);
    if !extra.is_empty() {
        let mut nets = BTreeSet::new();
        for change in extra {
            let BoardChange::Add { item, .. } = change else { return };
            nets.insert(item.net());
            owners.insert(item.uuid(), desk.couples.len());
        }
        let of = request.plan.connections.iter().enumerate().filter_map(|(i, c)| nets.contains(&c.net).then_some(i)).collect();
        fixed.push(Entry { of, changes: extra.to_vec(), narrowed: None });
    }
    let base = board_with(desk.base, &fixed);
    let judge = desk.judge.over(&base, owners);
    fixed.extend_from_slice(request.fixed);
    let mut board = judge.with_copper(&laid);
    let links = links(request, &board);
    if links.is_empty() {
        return;
    }
    let mut ids = CopperIds::new(&board, []);
    let mut proposed = BTreeMap::new();
    let start = laid.len();
    for link in &links {
        let Some(net) = mesh.nets.iter().position(|n| n.code == link.net) else { continue };
        let blocked = link.obstacles(&board, &mut request.spec.borrow_mut());
        let Some(points) = grid::route(link, &blocked, mesh.job) else { continue };
        let changes = points
            .windows(2)
            .map(|p| {
                let mut item = BoardTrack::Track(Track {
                    start: p[0],
                    end: p[1],
                    mid: None,
                    layer: link.layer,
                    width: link.width,
                    net: link.net,
                    locked: false,
                    has_solder_mask: false,
                    local_solder_mask_margin: None,
                    uuid: Kiid::NIL,
                });
                ids.assign(&mut item);
                board.tracks.push(item.clone());
                BoardChange::Add { item, group: None }
            })
            .collect();
        proposed.insert(net, link.index);
        laid.push(lay::Laid { net, path: usize::MAX, changes });
    }
    if laid.len() == start {
        return;
    }
    let Some(base) = judge.pour(&laid[..start]) else { return };
    let before = Joins::new(&base);
    while laid.len() > start && !mesh.job.cancelled() {
        let mut verdict = judge.placed(mesh, &laid);
        if verdict.faults() == 0 {
            let Some(poured) = judge.pour(&laid) else { return };
            verdict = judge.poured(mesh, &laid, &poured);
            if verdict.faults() == 0 {
                match judge.checked(&laid, desk.couples, &fixed, &poured, mesh) {
                    Ok(mut checked) => {
                        checked.pairs = snapshot.clean_len.saturating_sub(start + request.fixed.len());
                        let after = Joins::new(&poured);
                        let remaining: BTreeSet<_> = failures(request, &poured).into_iter().flatten().collect();
                        let good = laid[start..].iter().all(|l| {
                            let c = &request.plan.connections[proposed[&l.net]];
                            !before.joined(c.source, c.target)
                                && after.joined(c.source, c.target)
                                && !l.changes.iter().filter_map(written).any(|item| remaining.contains(&item.uuid()))
                        });
                        if good && before.lost_pad(&after).is_none() {
                            desk.offer(checked, checkpoints);
                        }
                        return;
                    }
                    Err(rejected) => verdict = rejected,
                }
            }
        }
        let len = laid.len();
        laid.retain(|l| l.path != usize::MAX || !verdict.bad.contains(&(l.net, l.path)));
        if laid.len() == len {
            return;
        }
    }
}
